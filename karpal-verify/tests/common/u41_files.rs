// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use crate::effects::{Failure, Reader, Writer};
#[cfg(test)]
use crate::file_controls::ControlKey;

#[cfg(test)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Phase {
    Vacant,
    Directory,
    Staged,
    Written,
    Sealed,
    Checked,
    Published,
}
use crate::fixture::OwnedFixtureDir;
use std::ffi::{OsStr, OsString};
use std::fs::{Dir, File, Metadata, OpenOptions, Permissions};
use std::io::{self, ErrorKind, Read};
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{FileExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Role {
    Ordinary,
    Evidence,
    Program,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Reject {
    Syntax,
    Outside,
    Claim,
    Role,
    Foreign,
    Missing,
    Symlink,
    NotDirectory,
    NotRegular,
    Linked,
    Replaced,
    Duplicate,
    Mode,
    Content,
    Unbound,
    Occupied,
    Io(ErrorKind),
    Stream(Failure),
}

impl From<io::Error> for Reject {
    fn from(error: io::Error) -> Self {
        Self::Io(error.kind())
    }
}

impl Role {
    fn namespace(self) -> &'static OsStr {
        OsStr::new(match self {
            Self::Ordinary => "data",
            Self::Evidence => "evidence",
            Self::Program => "programs",
        })
    }

    fn mode(self) -> u32 {
        match self {
            Self::Ordinary | Self::Evidence => 0o600,
            Self::Program => 0o500,
        }
    }
}

// Do not let Path discard separators or dot components before validation.
fn spelling(path: &Path) -> Result<Vec<OsString>, Reject> {
    let bytes = path.as_os_str().as_bytes();
    let rest = bytes.strip_prefix(b"/").ok_or(Reject::Syntax)?;
    rest.split(|&b| b == b'/')
        .map(|part| {
            if matches!(part, b"" | b"." | b"..") || part.contains(&0) {
                return Err(Reject::Syntax);
            }
            Ok(OsStr::from_bytes(part).to_owned())
        })
        .collect()
}

type Identity = (u64, u64);

fn identity(metadata: &Metadata) -> Identity {
    (metadata.dev(), metadata.ino())
}

// One open protocol for the claim, its ancestors and every payload. Only
// single names returned by spelling() reach these Dir operations.
trait Node: Sized {
    fn inspect(metadata: &Metadata) -> Result<(), Reject>;
    fn open_at(parent: &Dir, name: &OsStr, options: &OpenOptions) -> io::Result<Self>;
    fn stat(&self) -> io::Result<Metadata>;
}

impl Node for Dir {
    fn inspect(metadata: &Metadata) -> Result<(), Reject> {
        if !metadata.is_dir() {
            return Err(Reject::NotDirectory);
        }
        Ok(())
    }

    fn open_at(parent: &Dir, name: &OsStr, options: &OpenOptions) -> io::Result<Self> {
        parent.open_dir_with(name, options)
    }

    fn stat(&self) -> io::Result<Metadata> {
        self.self_metadata()
    }
}

impl Node for File {
    fn inspect(metadata: &Metadata) -> Result<(), Reject> {
        if metadata.is_file() && metadata.nlink() != 1 {
            return Err(Reject::Linked);
        }
        if !metadata.is_file() {
            return Err(Reject::NotRegular);
        }
        Ok(())
    }

    fn open_at(parent: &Dir, name: &OsStr, options: &OpenOptions) -> io::Result<Self> {
        parent.open_file_with(name, options)
    }

    fn stat(&self) -> io::Result<Metadata> {
        self.metadata()
    }
}

struct Pin<T> {
    handle: T,
    id: Identity,
}

impl<T: Node> Pin<T> {
    fn observe(parent: &Dir, name: &OsStr) -> Result<Identity, Reject> {
        let metadata = parent.symlink_metadata(name).map_err(|e| match e.kind() {
            ErrorKind::NotFound => Reject::Missing,
            kind => Reject::Io(kind),
        })?;
        if metadata.is_symlink() {
            return Err(Reject::Symlink);
        }
        T::inspect(&metadata)?;
        Ok(identity(&metadata))
    }

    fn acquire(
        parent: &Dir,
        name: &OsStr,
        id: Identity,
        before_open: impl FnOnce(),
    ) -> Result<Self, Reject> {
        let mut options = OpenOptions::new();
        options.read(true).nofollow(true).nonblocking(true);
        before_open();
        let opened = T::open_at(parent, name, &options);
        // Reinspect even on an open error. An observable change across the
        // window wins over the OS error, including a failed no-follow open.
        let live = match Self::observe(parent, name) {
            Ok(now) if now == id => Ok(()),
            Err(error @ Reject::Io(_)) => Err(error),
            _ => return Err(Reject::Replaced),
        };
        let handle = opened?;
        let metadata = handle.stat()?;
        if T::inspect(&metadata).is_err() || identity(&metadata) != id {
            return Err(Reject::Replaced);
        }
        live?;
        Ok(Self { handle, id })
    }

    fn open(parent: &Dir, name: &OsStr) -> Result<Self, Reject> {
        let id = Self::observe(parent, name)?;
        Self::acquire(parent, name, id, || {})
    }

    fn compare(&self, live: Identity) -> Result<Metadata, Reject> {
        if live != self.id {
            return Err(Reject::Replaced);
        }
        let metadata = self.handle.stat()?;
        T::inspect(&metadata)?;
        if identity(&metadata) != self.id {
            return Err(Reject::Replaced);
        }
        Ok(metadata)
    }

    fn check(&self, parent: &Dir, name: &OsStr) -> Result<Metadata, Reject> {
        self.compare(Self::observe(parent, name)?)
    }
}

// No shared file position, even between a failed call and its retry.
struct Cursor<'a> {
    file: &'a File,
    offset: u64,
}

impl Read for Cursor<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.file.read_at(buf, self.offset)?;
        self.offset = self
            .offset
            .checked_add(n as u64)
            .ok_or(ErrorKind::InvalidData)?;
        Ok(n)
    }
}

struct Claim {
    owner: OwnedFixtureDir,
    slash: Pin<Dir>,
    parents: Vec<(OsString, Pin<Dir>)>,
    root: Pin<Dir>,
    marker: Pin<File>,
    root_name: OsString,
    marker_name: OsString,
}

impl Claim {
    fn open(owner: OwnedFixtureDir) -> Result<Self, Reject> {
        let mut names = spelling(owner.path())?;
        let mut marker_names = spelling(owner.marker_path())?;
        let root_name = names.pop().ok_or(Reject::Claim)?;
        let marker_name = marker_names.pop().ok_or(Reject::Claim)?;
        if names != marker_names
            || marker_name.as_bytes()
                != [b".".as_slice(), root_name.as_bytes(), b".karpal-owner"].concat()
        {
            return Err(Reject::Claim);
        }
        let handle = Dir::open("/")?;
        let slash = Pin {
            id: identity(&handle.self_metadata()?),
            handle,
        };
        let mut parents = Vec::new();
        let mut parent = &slash.handle;
        for name in names {
            let pin = Pin::<Dir>::open(parent, &name)?;
            parents.push((name, pin));
            parent = &parents.last().unwrap().1.handle;
        }
        let root = Pin::<Dir>::open(parent, &root_name)?;
        let marker = Pin::<File>::open(parent, &marker_name)?;
        let claim = Self {
            owner,
            slash,
            parents,
            root,
            marker,
            root_name,
            marker_name,
        };
        claim.check()?;
        Ok(claim)
    }

    fn names(&self) -> Result<(), Reject> {
        self.slash.compare(self.slash.id)?;
        let mut parent = &self.slash.handle;
        for (name, pin) in &self.parents {
            pin.check(parent, name)?;
            parent = &pin.handle;
        }
        let root = self.root.check(parent, &self.root_name)?;
        let marker = self.marker.check(parent, &self.marker_name)?;
        if !self.owner.matches_open_claim(&root, &marker) {
            return Err(Reject::Claim);
        }
        Ok(())
    }

    fn check(&self) -> Result<(), Reject> {
        self.names().map_err(|_| Reject::Claim)?;
        let expected = self.owner.token().as_bytes();
        let mut bytes = Vec::new();
        let cursor = Cursor {
            file: &self.marker.handle,
            offset: 0,
        };
        cursor
            .take(expected.len() as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| Reject::Claim)?;
        if bytes != expected {
            return Err(Reject::Claim);
        }
        self.names().map_err(|_| Reject::Claim)
    }

    fn relative(&self, path: &Path, role: Role, directory: bool) -> Result<Vec<OsString>, Reject> {
        let mut names = spelling(path)?;
        let bytes = path.as_os_str().as_bytes();
        let root = self.owner.path().as_os_str().as_bytes();
        if !bytes
            .strip_prefix(root)
            .is_some_and(|suffix| suffix.starts_with(b"/"))
        {
            return Err(Reject::Outside);
        }
        let relative = names.split_off(self.parents.len() + 1);
        if (!directory && relative.len() < 2) || relative[0] != role.namespace() {
            return Err(Reject::Role);
        }
        Ok(relative)
    }
}

struct Binding {
    path: PathBuf,
    names: Vec<OsString>,
    dirs: Vec<Rc<Pin<Dir>>>,
    leaf: Pin<File>,
    role: Role,
    mode: u32,
}

impl Binding {
    fn check(&self, claim: &Claim) -> Result<(), Reject> {
        let mut parent = &claim.root.handle;
        for (name, dir) in self.names.iter().zip(&self.dirs) {
            dir.check(parent, name)?;
            parent = &dir.handle;
        }
        let metadata = self.leaf.check(parent, &self.names[self.dirs.len()])?;
        if self.names[0] != self.role.namespace() {
            return Err(Reject::Role);
        }
        if metadata.mode() & 0o7777 != self.mode {
            return Err(Reject::Mode);
        }
        Ok(())
    }

    fn transfer(
        &self,
        claim: &Claim,
        reader: &mut Reader<'_>,
        length: usize,
        before_read: impl FnOnce(),
        after_read: impl FnOnce(),
    ) -> Result<Vec<u8>, Reject> {
        claim.check()?;
        self.check(claim)?;
        let mut cursor = Cursor {
            file: &self.leaf.handle,
            offset: 0,
        };
        before_read();
        let bytes = reader.read(&mut cursor, length).map_err(Reject::Stream)?;
        after_read();
        claim.check()?;
        self.check(claim)?;
        Ok(bytes)
    }
}

struct Program {
    length: usize,
    digest: String,
}

fn program_for(role: Role, bytes: &[u8]) -> Option<Program> {
    (role == Role::Program).then(|| Program {
        length: bytes.len(),
        digest: karpal_verify::hash::sha256_hex(bytes),
    })
}

fn require_mode(metadata: &Metadata, bits: u32) -> Result<(), Reject> {
    if metadata.mode() & 0o7777 != bits {
        return Err(Reject::Mode);
    }
    Ok(())
}

fn collision(error: io::Error) -> Reject {
    match error.kind() {
        ErrorKind::AlreadyExists => Reject::Occupied,
        other => Reject::Io(other),
    }
}

fn new_stage(parent: &Dir, stage: &OsStr) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options
        .write(true)
        .create_new(true)
        .mode(0o600)
        .nofollow(true)
        .nonblocking(true);
    parent.open_file_with(stage, &options)
}

struct Entry {
    binding: Binding,
    program: Option<Program>,
}

pub struct Vault {
    claim: Claim,
    owner: Rc<()>,
    entries: Vec<Entry>,
    directories: Vec<(Vec<OsString>, Rc<Pin<Dir>>)>,
    outcome: Result<(), Reject>,
}

#[must_use]
pub struct Grant {
    owner: Rc<()>,
    slot: usize,
}

impl Vault {
    pub fn attach(owner: OwnedFixtureDir) -> Result<Self, Reject> {
        Ok(Self {
            claim: Claim::open(owner).map_err(|_| Reject::Claim)?,
            owner: Rc::new(()),
            entries: Vec::new(),
            directories: Vec::new(),
            outcome: Ok(()),
        })
    }

    pub fn outcome(&self) -> Result<(), Reject> {
        self.outcome
    }

    fn attempt<T>(
        &mut self,
        operation: impl FnOnce(&mut Self) -> Result<T, Reject>,
    ) -> Result<T, Reject> {
        let result = operation(self);
        if let Err(error) = &result {
            self.outcome = self.outcome.and(Err(*error));
        }
        result
    }

    fn entry(&self, grant: &Grant) -> Result<&Entry, Reject> {
        if !Rc::ptr_eq(&self.owner, &grant.owner) {
            return Err(Reject::Foreign);
        }
        self.entries.get(grant.slot).ok_or(Reject::Foreign)
    }

    // Every published occurrence of a directory prefix shares one pin. The
    // first matching entry therefore covers the whole prefix, not just the
    // last path registered. Unrelated live names are never consulted.
    fn prior(&self, prefix: &[OsString]) -> Option<&Binding> {
        self.entries
            .iter()
            .map(|entry| &entry.binding)
            .find(|b| b.names.starts_with(prefix))
    }

    fn provisioned(&self, names: &[OsString]) -> Option<&Rc<Pin<Dir>>> {
        self.directories
            .iter()
            .find(|(path, _)| path == names)
            .map(|(_, pin)| pin)
    }

    // A trusted registration may cross a previously unbound directory, but
    // doesn't thereby confer authority to create another child there.
    fn walk(&self, names: &[OsString], creating: bool) -> Result<Vec<Rc<Pin<Dir>>>, Reject> {
        let (_, ancestors) = names.split_last().ok_or(Reject::Role)?;
        let mut dirs = Vec::new();
        let mut parent = &self.claim.root.handle;
        for (i, component) in ancestors.iter().enumerate() {
            let id = Pin::<Dir>::observe(parent, component)?;
            let prefix = &names[..=i];
            let issued = self.provisioned(prefix);
            let dir = if let Some(pin) = issued {
                let metadata = pin.compare(id)?;
                if creating {
                    require_mode(&metadata, 0o700)?;
                }
                Rc::clone(pin)
            } else if let Some(prior) = self.prior(prefix) {
                let pin = prior.dirs.get(i).ok_or(Reject::Replaced)?;
                pin.compare(id)?;
                if creating {
                    return Err(Reject::Unbound);
                }
                Rc::clone(pin)
            } else if creating {
                return Err(Reject::Unbound);
            } else {
                Rc::new(Pin::<Dir>::acquire(parent, component, id, || {})?)
            };
            dirs.push(dir);
            parent = &dirs.last().unwrap().handle;
        }
        Ok(dirs)
    }

    fn parent<'a>(&'a self, dirs: &'a [Rc<Pin<Dir>>]) -> &'a Dir {
        dirs.last()
            .map_or(&self.claim.root.handle, |pin| &pin.handle)
    }

    fn recheck(&self, names: &[OsString]) -> Result<(), Reject> {
        self.claim.check()?;
        self.walk(names, true)?;
        Ok(())
    }

    fn vacant(&self, parent: &Dir, names: &[OsString]) -> Result<(), Reject> {
        let pin = self.provisioned(names);
        let prior = self.prior(names);
        let bound = pin.is_some() || prior.is_some();
        let metadata = match parent.symlink_metadata(names.last().unwrap()) {
            Err(e) if e.kind() == ErrorKind::NotFound => {
                return if bound { Err(Reject::Missing) } else { Ok(()) };
            }
            result => result?,
        };
        let same =
            if let Some(dir) = pin.or_else(|| prior.and_then(|b| b.dirs.get(names.len() - 1))) {
                metadata.is_dir()
                    && identity(&metadata) == dir.id
                    && identity(&dir.handle.stat()?) == dir.id
            } else if let Some(binding) = prior {
                metadata.is_file()
                    && identity(&metadata) == binding.leaf.id
                    && identity(&binding.leaf.handle.stat()?) == binding.leaf.id
            } else {
                return Err(Reject::Occupied);
            };
        Err(if same {
            Reject::Duplicate
        } else {
            Reject::Replaced
        })
    }

    fn bind(&self, path: &Path, role: Role, before_open: impl FnOnce()) -> Result<Binding, Reject> {
        self.claim.check()?;
        let names = self.claim.relative(path, role, false)?;
        let dirs = self.walk(&names, false)?;
        let parent = self.parent(&dirs);
        let name = names.last().unwrap();
        let id = Pin::<File>::observe(parent, name)?;
        if self.provisioned(&names).is_some() {
            return Err(Reject::Replaced);
        }
        if let Some(prior) = self.prior(&names) {
            if prior.path.as_os_str() != path.as_os_str() {
                return Err(Reject::Replaced);
            }
            prior.leaf.compare(id)?;
            return Err(Reject::Duplicate);
        }
        let leaf = Pin::<File>::acquire(parent, name, id, before_open)?;
        self.unique(leaf.id)?;
        Ok(Binding {
            path: path.to_owned(),
            names,
            dirs,
            leaf,
            role,
            mode: role.mode(),
        })
    }

    fn unique(&self, id: Identity) -> Result<(), Reject> {
        if self.entries.iter().any(|e| e.binding.leaf.id == id) {
            return Err(Reject::Duplicate);
        }
        Ok(())
    }

    fn commit(&mut self, binding: Binding, program: Option<Program>) -> Grant {
        let slot = self.entries.len();
        self.entries.push(Entry { binding, program });
        Grant {
            owner: Rc::clone(&self.owner),
            slot,
        }
    }

    pub fn mkdir(&mut self, path: &Path, role: Role) -> Result<(), Reject> {
        self.mkdir_inner(path, role, |_| {})
    }

    #[cfg(test)]
    pub(super) fn mkdir_observed(
        &mut self,
        key: ControlKey,
        path: &Path,
        role: Role,
        observe: impl FnMut(Phase),
    ) -> Result<(), Reject> {
        let _ = key;
        self.mkdir_inner(path, role, observe)
    }

    fn mkdir_inner(
        &mut self,
        path: &Path,
        role: Role,
        mut observe: impl FnMut(Phase),
    ) -> Result<(), Reject> {
        self.attempt(|vault| {
            vault.claim.check()?;
            let names = vault.claim.relative(path, role, true)?;
            let dirs = vault.walk(&names, true)?;
            let parent = vault.parent(&dirs);
            let name = names.last().unwrap();
            vault.vacant(parent, &names)?;
            observe(Phase::Vacant);
            vault.recheck(&names)?;
            parent.create_dir(name).map_err(collision)?;
            let id = Pin::<Dir>::observe(parent, name)?;
            let pin = Pin::<Dir>::acquire(parent, name, id, || {})?;
            observe(Phase::Directory);
            vault.recheck(&names)?;
            pin.check(parent, name)?;
            File::from(OwnedFd::from(pin.handle.try_clone()?))
                .set_permissions(Permissions::from_mode(0o700))?;
            vault.recheck(&names)?;
            require_mode(&pin.check(parent, name)?, 0o700)?;
            vault.directories.push((names, Rc::new(pin)));
            Ok(())
        })
    }

    pub fn create(
        &mut self,
        path: &Path,
        role: Role,
        bytes: &[u8],
        writer: &mut Writer<'_>,
        reader: &mut Reader<'_>,
    ) -> Result<Grant, Reject> {
        self.create_inner(path, role, bytes, (writer, reader), |_| {})
    }

    #[cfg(test)]
    pub(super) fn create_observed(
        &mut self,
        key: ControlKey,
        path: &Path,
        role: Role,
        bytes: &[u8],
        streams: (&mut Writer<'_>, &mut Reader<'_>),
        observe: impl FnMut(Phase),
    ) -> Result<Grant, Reject> {
        let _ = key;
        self.create_inner(path, role, bytes, streams, observe)
    }

    // Never remove by spelling alone. An uncertain or failed cleanup leaves
    // residue for verified claim teardown, without replacing the first error.
    fn cleanup(
        &self,
        names: &[OsString],
        parent: &Dir,
        stage: &OsStr,
        pin: &Pin<File>,
        first: Reject,
    ) -> Reject {
        let removed = (|| -> Result<(), Reject> {
            self.recheck(names)?;
            pin.check(parent, stage)?;
            parent.remove_file(stage)?;
            Ok(())
        })();
        match removed {
            Ok(()) => first,
            Err(_cleanup_failed) => first,
        }
    }

    fn create_inner(
        &mut self,
        path: &Path,
        role: Role,
        bytes: &[u8],
        (writer, reader): (&mut Writer<'_>, &mut Reader<'_>),
        mut observe: impl FnMut(Phase),
    ) -> Result<Grant, Reject> {
        self.attempt(|vault| {
            vault.claim.check()?;
            let names = vault.claim.relative(path, role, false)?;
            let dirs = vault.walk(&names, true)?;
            let parent = vault.parent(&dirs);
            let name = names.last().unwrap();
            vault.vacant(parent, &names)?;
            let stage = OsStr::new(if name == ".u41-part" {
                ".u41-part-2"
            } else {
                ".u41-part"
            });
            let mut stage_names = names.clone();
            *stage_names.last_mut().unwrap() = stage.to_owned();
            vault.vacant(parent, &stage_names)?;
            observe(Phase::Vacant);
            vault.recheck(&names)?;
            vault.vacant(parent, &names)?;
            let handle = new_stage(parent, stage).map_err(collision)?;
            let metadata = handle.metadata()?;
            let id = identity(&metadata);
            let mut file = Pin { handle, id };
            let acquired = (|| {
                File::inspect(&metadata)?;
                file.check(parent, stage)?;
                vault.recheck(&names)?;
                vault.vacant(parent, &names)?;
                file.check(parent, stage)?;
                file.handle.set_permissions(Permissions::from_mode(0o600))?;
                observe(Phase::Staged);
                vault.recheck(&names)?;
                vault.vacant(parent, &names)?;
                require_mode(&file.check(parent, stage)?, 0o600)?;
                let result = writer.write(&mut file.handle, bytes);
                observe(Phase::Written);
                result.map_err(Reject::Stream)?;
                vault.recheck(&names)?;
                vault.vacant(parent, &names)?;
                require_mode(&file.check(parent, stage)?, 0o600)?;
                file.handle
                    .set_permissions(Permissions::from_mode(role.mode()))?;
                require_mode(&file.check(parent, stage)?, role.mode())?;
                Pin::<File>::acquire(parent, stage, id, || {})
            })();
            let leaf =
                acquired.map_err(|first| vault.cleanup(&names, parent, stage, &file, first))?;
            drop(file);
            observe(Phase::Sealed);
            let mut binding = Binding {
                path: path.with_file_name(stage),
                names: stage_names,
                dirs: dirs.clone(),
                leaf,
                role,
                mode: role.mode(),
            };
            let published = (|| {
                vault.recheck(&names)?;
                vault.vacant(parent, &names)?;
                binding.check(&vault.claim)?;
                let actual = binding.transfer(
                    &vault.claim,
                    reader,
                    bytes.len(),
                    || {},
                    || observe(Phase::Checked),
                )?;
                if actual != bytes {
                    return Err(Reject::Content);
                }
                let program = program_for(role, &actual);
                vault.recheck(&names)?;
                binding.check(&vault.claim)?;
                // Under serialized ownership only: rename itself can replace.
                vault.vacant(parent, &names)?;
                parent.rename(stage, parent, name)?;
                Ok(program)
            })();
            let program = published
                .map_err(|first| vault.cleanup(&names, parent, stage, &binding.leaf, first))?;
            observe(Phase::Published);
            binding.path = path.to_owned();
            binding.names = names;
            vault.recheck(&binding.names)?;
            binding.check(&vault.claim)?;
            vault.unique(binding.leaf.id)?;
            Ok(vault.commit(binding, program))
        })
    }

    pub fn register(
        &mut self,
        path: &Path,
        role: Role,
        expected: &[u8],
        reader: &mut Reader<'_>,
    ) -> Result<Grant, Reject> {
        self.register_at_open(path, role, expected, reader, || {})
    }

    #[cfg(test)]
    pub(super) fn register_at_open(
        &mut self,
        path: &Path,
        role: Role,
        expected: &[u8],
        reader: &mut Reader<'_>,
        before_open: impl FnOnce(),
    ) -> Result<Grant, Reject> {
        self.attempt(|vault| {
            let binding = vault.bind(path, role, before_open)?;
            let bytes = binding.transfer(&vault.claim, reader, expected.len(), || {}, || {})?;
            if bytes != expected {
                return Err(Reject::Content);
            }
            let program = program_for(role, &bytes);
            Ok(vault.commit(binding, program))
        })
    }

    pub fn read(
        &mut self,
        grant: &Grant,
        role: Role,
        expected: &[u8],
        reader: &mut Reader<'_>,
    ) -> Result<Vec<u8>, Reject> {
        self.read_between_checks(grant, role, expected, reader, || {}, || {})
    }

    #[cfg(test)]
    pub(super) fn read_between_checks(
        &mut self,
        grant: &Grant,
        role: Role,
        expected: &[u8],
        reader: &mut Reader<'_>,
        before_read: impl FnOnce(),
        after_read: impl FnOnce(),
    ) -> Result<Vec<u8>, Reject> {
        self.attempt(|vault| {
            let binding = &vault.entry(grant)?.binding;
            if binding.role != role || role == Role::Program {
                return Err(Reject::Role);
            }
            let bytes = binding.transfer(
                &vault.claim,
                reader,
                expected.len(),
                before_read,
                after_read,
            )?;
            if bytes != expected {
                return Err(Reject::Content);
            }
            Ok(bytes)
        })
    }

    pub fn verify_program(
        &mut self,
        grant: &Grant,
        reader: &mut Reader<'_>,
    ) -> Result<String, Reject> {
        self.attempt(|vault| {
            let entry = vault.entry(grant)?;
            let program = entry.program.as_ref().ok_or(Reject::Role)?;
            let bytes =
                entry
                    .binding
                    .transfer(&vault.claim, reader, program.length, || {}, || {})?;
            let digest = karpal_verify::hash::sha256_hex(&bytes);
            if digest != program.digest {
                return Err(Reject::Content);
            }
            Ok(digest)
        })
    }
}

pub fn diagnostic(error: Reject, operand: &[u8], detail: &[u8]) -> Vec<u8> {
    let code = match error {
        Reject::Syntax => "syntax",
        Reject::Outside => "outside",
        Reject::Claim => "claim",
        Reject::Role => "role",
        Reject::Foreign => "foreign",
        Reject::Missing => "missing",
        Reject::Symlink => "symlink",
        Reject::NotDirectory => "not-directory",
        Reject::NotRegular => "not-regular",
        Reject::Linked => "linked",
        Reject::Replaced => "replaced",
        Reject::Duplicate => "duplicate",
        Reject::Mode => "mode",
        Reject::Content => "content",
        Reject::Unbound => "unbound",
        Reject::Occupied => "occupied",
        Reject::Io(_) => "io",
        Reject::Stream(_) => "stream",
    };
    fn hex(line: &mut Vec<u8>, bytes: &[u8]) {
        const DIGITS: &[u8] = b"0123456789abcdef";
        for &byte in bytes {
            line.push(DIGITS[usize::from(byte >> 4)]);
            line.push(DIGITS[usize::from(byte & 15)]);
        }
    }
    let mut line = b"u41/2 ".to_vec();
    line.extend(code.as_bytes());
    line.extend(b" path=");
    hex(&mut line, operand);
    line.extend(b" detail=");
    hex(&mut line, detail);
    line.push(b'\n');
    line
}
