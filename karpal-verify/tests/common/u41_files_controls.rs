// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use crate::effects::{Failure, Reader};
use crate::files::Reject::{
    self, Claim, Content, Duplicate, Foreign, Io, Linked, Missing, Mode, NotDirectory, NotRegular,
    Outside, Replaced, Stream, Symlink, Syntax,
};
use crate::files::Role::{self, Evidence, Ordinary, Program};
use crate::files::{Grant, Vault, diagnostic};
use crate::fixture::{self, OwnedFixtureDir};
use crate::{C, First, Kind, Lane, ReadError, Report, check, single};
use std::cell::RefCell;
use std::ffi::OsStr;
use std::fmt::Debug;
use std::fs::{self, Permissions};
use std::io::{ErrorKind, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::Barrier;
use std::thread;

pub(super) struct ControlKey(());

#[path = "u41_create_controls.rs"]
mod creation;

const ABC: &[u8] = b"abc";
const DIGEST: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
const ROLES: [Role; 3] = [Ordinary, Evidence, Program];
const LONG: Failure = Failure::Length {
    expected: 3,
    actual: 4,
};
const FAULT: Failure = Failure::Io(ErrorKind::Other);

fn mode(role: Role) -> u32 {
    if role == Program { 0o500 } else { 0o600 }
}

fn chmod(path: &Path, bits: u32) {
    fs::set_permissions(path, Permissions::from_mode(bits)).unwrap();
    assert_eq!(fs::symlink_metadata(path).unwrap().mode() & 0o7777, bits);
}

fn install(path: &Path, bytes: &[u8], bits: u32) {
    fs::File::create_new(path)
        .unwrap()
        .write_all(bytes)
        .unwrap();
    chmod(path, bits);
    assert_eq!(fs::symlink_metadata(path).unwrap().nlink(), 1);
}

fn id(path: &Path) -> (u64, u64) {
    let m = fs::symlink_metadata(path).unwrap();
    (m.dev(), m.ino())
}

fn parent() -> PathBuf {
    fs::canonicalize(std::env::temp_dir()).unwrap()
}

fn claim(base: &Path, name: &str) -> OwnedFixtureDir {
    fixture::claim_unique(name, |i| {
        base.join(format!("u41-{name}-{}-{i}", std::process::id()))
    })
}

struct Paths {
    root: PathBuf,
    marker: PathBuf,
    token: Vec<u8>,
}

impl Paths {
    fn save(owner: &OwnedFixtureDir) -> Self {
        Self {
            root: owner.path().to_owned(),
            marker: owner.marker_path().to_owned(),
            token: owner.token().as_bytes().to_vec(),
        }
    }

    fn leaf(&self, role: Role) -> PathBuf {
        self.root.join(match role {
            Ordinary => "data/sub/x",
            Evidence => "evidence/sub/x",
            Program => "programs/sub/x",
        })
    }

    fn populate(&self) {
        for role in ROLES {
            let path = self.leaf(role);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            install(&path, ABC, mode(role));
        }
    }

    fn gone(&self) {
        for path in [&self.root, &self.marker] {
            assert_eq!(
                fs::symlink_metadata(path).unwrap_err().kind(),
                ErrorKind::NotFound
            );
        }
    }
}

// Declared after the vault, so the checks run after the real guard's Drop.
struct Cleanup(Paths);
impl Drop for Cleanup {
    fn drop(&mut self) {
        if !thread::panicking() {
            self.0.gone();
        }
    }
}

// Undo completed setup helpers in reverse order, including on assertion
// unwind. A helper that panics mid-setup may not yet have recorded its undo.
#[derive(Default)]
struct Restore(Vec<Box<dyn FnOnce()>>);
impl Drop for Restore {
    fn drop(&mut self) {
        while let Some(undo) = self.0.pop() {
            undo();
        }
    }
}

impl Restore {
    fn rename(&mut self, from: &Path, to: &Path) {
        let (from, to) = (from.to_owned(), to.to_owned());
        fs::rename(&from, &to).unwrap();
        self.0.push(Box::new(move || fs::rename(to, from).unwrap()));
    }

    fn aside(&mut self, path: &Path) -> PathBuf {
        let saved = path.with_file_name("saved");
        self.rename(path, &saved);
        saved
    }

    fn remove_later(&mut self, path: &Path) {
        let path = path.to_owned();
        self.0
            .push(Box::new(move || fs::remove_file(path).unwrap()));
    }

    fn file(&mut self, path: &Path, bytes: &[u8], bits: u32) {
        install(path, bytes, bits);
        self.remove_later(path);
    }

    fn directory(&mut self, path: &Path) {
        let path = path.to_owned();
        fs::create_dir(&path).unwrap();
        self.0.push(Box::new(move || fs::remove_dir(path).unwrap()));
    }

    fn link(&mut self, target: &Path, path: &Path) {
        symlink(target, path).unwrap();
        self.remove_later(path);
    }

    fn hard_link(&mut self, path: &Path, alias: &Path) {
        fs::hard_link(path, alias).unwrap();
        self.remove_later(alias);
    }

    fn alias(&mut self, path: &Path) {
        self.hard_link(path, &path.with_file_name("alias"));
    }

    fn permissions(&mut self, path: &Path, bits: u32) {
        let path = path.to_owned();
        let old = fs::symlink_metadata(&path).unwrap().mode() & 0o7777;
        chmod(&path, bits);
        self.0.push(Box::new(move || chmod(&path, old)));
    }

    fn rewrite(&mut self, path: &Path, data: &[u8]) {
        let path = path.to_owned();
        let original = id(&path);
        let bits = fs::symlink_metadata(&path).unwrap().mode() & 0o7777;
        let old = fs::read(&path).unwrap();
        let write = move |p: &Path, bytes: &[u8]| {
            chmod(p, 0o600);
            fs::write(p, bytes).unwrap();
            chmod(p, bits);
            assert_eq!(id(p), original);
        };
        write(&path, data);
        self.0.push(Box::new(move || write(&path, &old)));
    }

    fn append(&mut self, paths: &Paths) {
        let (path, token) = (paths.marker.clone(), paths.token.clone());
        let original = id(&path);
        fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap()
            .write_all(b"!")
            .unwrap();
        self.0.push(Box::new(move || {
            fs::write(&path, &token).unwrap();
            assert_eq!(id(&path), original);
            assert_eq!(fs::read(path).unwrap(), token);
        }));
    }
}

enum Trace<'a> {
    Empty,
    Success,
    Length(Failure),
    Inject(&'a [u8]),
}
use Trace::{Empty, Inject, Success};

struct Case {
    vault: Vault,
    cleanup: Cleanup,
    first: Result<(), Reject>,
}

impl Case {
    fn new() -> Self {
        Self::at(&parent(), "case")
    }

    fn at(base: &Path, name: &str) -> Self {
        let owner = claim(base, name);
        let paths = Paths::save(&owner);
        paths.populate();
        let vault = Vault::attach(owner).unwrap();
        assert_eq!(vault.outcome(), Ok(()));
        Self {
            vault,
            cleanup: Cleanup(paths),
            first: Ok(()),
        }
    }

    fn paths(&self) -> &Paths {
        &self.cleanup.0
    }

    fn leaf(&self, role: Role) -> PathBuf {
        self.paths().leaf(role)
    }

    // The expected method result, stream trace and latch are separate oracles.
    #[track_caller]
    fn replay<T: Debug + PartialEq>(
        &mut self,
        trace: Trace<'_>,
        expected: Result<T, Reject>,
        call: impl FnOnce(&mut Vault, &mut Reader<'_>) -> Result<T, Reject>,
    ) -> Report {
        let plan = match trace {
            Inject(plan) => Some(plan),
            _ => None,
        };
        let mut lane = Lane::new(C, plan).unwrap();
        let result = call(&mut self.vault, &mut lane.reader());
        assert_eq!(result, expected);
        self.first = self.first.and(expected.map(|_| ()));
        assert_eq!(self.vault.outcome(), self.first);
        let (delivery, status) = match trace {
            Empty => return check(lane.finish(), &[], &[], Ok(())),
            Success => (None, Ok(())),
            Trace::Length(failure) => (None, Err(failure)),
            Inject(_) => (Some(ReadError), Err(FAULT)),
        };
        single(lane, Kind::Read, &[(1, delivery, status)], status)
    }

    fn register(&mut self, path: &Path, role: Role) -> Grant {
        self.register_bytes(path, role, ABC)
    }

    fn register_bytes(&mut self, path: &Path, role: Role, expected: &[u8]) -> Grant {
        let mut grant = None;
        let _ = self.replay(Success, Ok(()), |v, r| {
            v.register(path, role, expected, r).map(|g| grant = Some(g))
        });
        grant.unwrap()
    }

    fn bind(&mut self, role: Role) -> Grant {
        self.register(&self.leaf(role), role)
    }

    #[track_caller]
    fn refuse(&mut self, path: &Path, role: Role, error: Reject) {
        let _ = self.replay(Empty, Err(error), |v, r| {
            let refusal = v.register(path, role, ABC, r).err();
            assert_eq!(refusal, Some(error));
            refusal.map_or(Ok(()), Err)
        });
    }

    fn read(&mut self, grant: &Grant, role: Role, bytes: &[u8]) -> Report {
        self.replay(Success, Ok(bytes.to_vec()), |v, r| {
            v.read(grant, role, bytes, r)
        })
    }

    fn healthy(&mut self, grant: &Grant, role: Role) -> Report {
        if role == Program {
            self.replay(Success, Ok(DIGEST.to_owned()), |v, r| {
                v.verify_program(grant, r)
            })
        } else {
            self.read(grant, role, ABC)
        }
    }

    #[track_caller]
    fn reject(&mut self, grant: &Grant, role: Role, error: Reject, trace: Trace<'_>) {
        let _ = if role == Program {
            self.replay(trace, Err(error), |v, r| v.verify_program(grant, r))
        } else {
            self.replay(trace, Err(error), |v, r| v.read(grant, role, ABC, r))
        };
    }
}

// Structural only, not a behavioural witness. Audit each link-count site:
// the sole payload check is in the regular-file branch; the claim predicate
// checks the regular marker. In particular no directory count is sampled.
fn structural_leaf_links_only() {
    let files = include_str!("u41_files.rs");
    let fixture = include_str!("fixture.rs");
    let predicate = section(fixture, "fn matches_open_claim", "\n    }");
    for (source, condition) in [
        (files, "metadata.is_file() && metadata.nlink() != 1"),
        (predicate, "marker.is_file() && marker.nlink() == 1"),
    ] {
        let code = structural_code(source);
        assert_eq!(tokens(&code, "nlink"), 1, "structural: nlink sites");
        assert_eq!(
            compact(&code).matches(&compact(condition)).count(),
            1,
            "structural: {condition}"
        );
    }
}

fn parallel_claims() {
    let base = parent();
    let mut main = Case::at(&base, "main");
    let g = main.bind(Evidence);
    let sibling = Case::at(&base, "sibling");
    let _ = main.healthy(&g, Evidence);
    drop(sibling);
    let _ = main.healthy(&g, Evidence);

    let start = Barrier::new(4);
    thread::scope(|scope| {
        let workers = [0, 1, 2, 3].map(|n| {
            let (start, base) = (&start, &base);
            scope.spawn(move || {
                let mut count = 0;
                start.wait();
                for i in 0..8 {
                    let mut a = Case::at(base, &format!("worker-{n}-{i}"));
                    let g = a.bind(Evidence);
                    let _ = a.healthy(&g, Evidence);
                    creation::worker(&format!("new-{n}-{i}"));
                    drop(a);
                    count += 1;
                }
                count
            })
        });
        let joins = workers.map(|worker| worker.join());
        let counts = joins.map(|join| join.unwrap());
        assert_eq!(counts, [8; 4]);
        assert_eq!(counts.iter().sum::<usize>(), 32);
    });
}

#[test]
fn owns_three_roles_and_rewinds() {
    let mut a = Case::new();
    let [ordinary, evidence, program] = ROLES.map(|role| a.bind(role));
    for (grant, role) in [
        (&ordinary, Ordinary),
        (&evidence, Evidence),
        (&program, Program),
    ] {
        for _ in 0..2 {
            let _ = a.healthy(grant, role);
        }
    }
    let mut restore = Restore::default();
    restore.rewrite(&a.leaf(Ordinary), b"a\0\n");
    for _ in 0..2 {
        let _ = a.read(&ordinary, Ordinary, b"a\0\n");
    }
    let _ = a.healthy(&evidence, Evidence);
    let _ = a.healthy(&program, Program);
    drop(restore);
    drop(a);

    let mut a = Case::new();
    let g = a.bind(Evidence);
    let mut restore = Restore::default();
    restore.rewrite(&a.leaf(Evidence), b"a");
    let _ = a.read(&g, Evidence, b"a");
    drop(restore);
    let _ = a.healthy(&g, Evidence);

    for (data, error, trace) in [
        (b"abd".as_slice(), Content, Success),
        (b"abc\n", Stream(LONG), Trace::Length(LONG)),
    ] {
        let mut a = Case::new();
        let g = a.bind(Evidence);
        let mut restore = Restore::default();
        restore.rewrite(&a.leaf(Evidence), data);
        a.reject(&g, Evidence, error, trace);
        drop(restore);
        let _ = a.healthy(&g, Evidence);
    }
    parallel_claims();
    structural_leaf_links_only();
}

// Construct the same raw inputs for registration and creation. Path::join
// would discard the root for absolute suffixes or hide separator mistakes.
fn invalid_paths(a: &Case, b: &Case) -> ([PathBuf; 9], [PathBuf; 4]) {
    let root = a.paths().root.as_os_str().as_bytes();
    let raw = |bytes: &[u8]| PathBuf::from(OsStr::from_bytes(bytes));
    let suffix = |bytes: &[u8]| raw(&[root, bytes].concat());
    let malformed = [
        raw(b""),
        raw(b"data/sub/x"),
        raw(&[b"/".as_slice(), root, b"/data/sub/x"].concat()),
        suffix(b"/data/sub/x\0"),
        suffix(b"/data//sub/x"),
        suffix(b"/data/sub/x/"),
        suffix(b"/data/./sub/x"),
        suffix(b"/data/../x"),
        suffix(b"/data/sub/../sub/x"),
    ];
    let outside = [
        a.paths().root.clone(),
        b.leaf(Ordinary),
        a.paths().marker.clone(),
        suffix(b"-extra/data/sub/x"),
    ];
    (malformed, outside)
}

#[test]
fn spelling_is_checked_before_resolution() {
    let mut a = Case::new();
    let b = Case::new();
    let (malformed, outside) = invalid_paths(&a, &b);
    for path in malformed {
        a.refuse(&path, Ordinary, Syntax);
    }
    for path in outside {
        a.refuse(&path, Ordinary, Outside);
    }
    for relative in ["data", "other/x", "evidence/sub/x"] {
        a.refuse(&a.paths().root.join(relative), Ordinary, Reject::Role);
    }
    let path = a
        .leaf(Ordinary)
        .with_file_name(OsStr::from_bytes(b"' \"&@CR@\\\r\n\xff"));
    install(&path, ABC, 0o600);
    let g = a.register(&path, Ordinary);
    let _ = a.healthy(&g, Ordinary);

    let mut a = Case::new();
    let mut restore = Restore::default();
    restore.append(a.paths());
    let malformed = Path::new("data/sub/x");
    a.refuse(malformed, Ordinary, Claim);
    drop(restore);
    a.refuse(malformed, Ordinary, Syntax);
    let g = a.bind(Ordinary);
    let _ = a.healthy(&g, Ordinary);
}

#[test]
fn rejects_wrong_types_and_links_on_bind() {
    for error in [Missing, NotDirectory, NotRegular, Symlink, Linked, Mode] {
        for &role in if matches!(error, Linked | Mode) {
            &ROLES[..]
        } else {
            &[Ordinary][..]
        } {
            let variants = if error == Symlink { 4 } else { 1 };
            for variant in 0..variants {
                let mut a = Case::new();
                let b = Case::new();
                let path = a.leaf(role);
                let dir = path.parent().unwrap();
                let peer = if variant < 2 {
                    a.leaf(Evidence)
                } else {
                    b.leaf(Ordinary)
                };
                let mut restore = Restore::default();
                match error {
                    Missing => {
                        restore.aside(&path);
                    }
                    NotDirectory => {
                        restore.aside(dir);
                        restore.file(dir, ABC, 0o600);
                    }
                    NotRegular => {
                        restore.aside(&path);
                        restore.directory(&path);
                    }
                    Symlink if variant % 2 == 0 => {
                        restore.aside(dir);
                        restore.link(peer.parent().unwrap(), dir);
                    }
                    Symlink => {
                        restore.aside(&path);
                        restore.link(&peer, &path);
                    }
                    Linked => restore.alias(&path),
                    Mode => restore.permissions(&path, if role == Program { 0o700 } else { 0o500 }),
                    _ => unreachable!(),
                }
                a.refuse(&path, role, error);
                assert_eq!(fs::read(peer).unwrap(), ABC);
                drop(restore);
                let g = a.bind(role);
                let _ = a.healthy(&g, role);
            }
        }
    }
    for bits in [0o1600, 0o4600] {
        let mut a = Case::new();
        let path = a.leaf(Ordinary);
        let mut restore = Restore::default();
        restore.permissions(&path, bits);
        a.refuse(&path, Ordinary, Mode);
        drop(restore);
        let g = a.bind(Ordinary);
        let _ = a.healthy(&g, Ordinary);
    }

    let mut a = Case::new();
    let path = a.leaf(Ordinary);
    let length = Failure::Length {
        expected: 2,
        actual: 3,
    };
    let _ = a.replay(Trace::Length(length), Err(Stream(length)), |v, r| {
        v.register(&path, Ordinary, b"ab", r).map(drop)
    });
    let g = a.bind(Ordinary);
    let _ = a.healthy(&g, Ordinary);

    let mut a = Case::new();
    let path = a.leaf(Ordinary);
    let _ = a.replay(Success, Err(Content), |v, r| {
        v.register(&path, Ordinary, b"abd", r).map(drop)
    });
    let g = a.bind(Ordinary);
    let _ = a.healthy(&g, Ordinary);
}

#[test]
fn claim_is_original_not_reacquired() {
    let base = parent();
    let owner = fixture::claim_unique_without_handle_identity("disabled", |i| {
        base.join(format!("disabled-{}-{i}", std::process::id()))
    });
    let paths = Paths::save(&owner);
    let root = id(&paths.root);
    assert_eq!(Vault::attach(owner).err(), Some(Claim));
    assert_eq!(id(&paths.root), root);
    assert_eq!(fs::read(&paths.marker).unwrap(), paths.token);
    fs::remove_dir(&paths.root).unwrap();
    fs::remove_file(&paths.marker).unwrap();
    paths.gone();

    // Refresh the metadata each time: linking the marker changes neither
    // the stored handle target nor the identity of the original name.
    {
        let owner = claim(&base, "marker-links");
        let paths = Paths::save(&owner);
        paths.populate();
        let check_marker = |links, expected| {
            let root = fs::symlink_metadata(&paths.root).unwrap();
            let marker = fs::symlink_metadata(&paths.marker).unwrap();
            assert_eq!(marker.nlink(), links);
            assert_eq!(owner.matches_open_claim(&root, &marker), expected);
        };
        check_marker(1, true);
        let mut restore = Restore::default();
        restore.hard_link(&paths.marker, &paths.root.join("alias"));
        check_marker(2, false);
        drop(restore);
        check_marker(1, true);
        drop(owner);
        paths.gone();
    }
    {
        let mut a = Case::new();
        let g = a.bind(Evidence);
        let mut restore = Restore::default();
        restore.hard_link(&a.paths().marker, &a.paths().root.join("alias"));
        assert_eq!(fs::symlink_metadata(&a.paths().marker).unwrap().nlink(), 2);
        a.reject(&g, Evidence, Claim, Empty);
        drop(restore);
        let _ = a.healthy(&g, Evidence);
    }

    // Keep both metadata arguments fixed. Only one stored handle target
    // changes; a fresh lookup would also test the live name's identity.
    for move_root in [true, false] {
        let b = Case::new();
        let owner = claim(&base, "target");
        let paths = Paths::save(&owner);
        paths.populate();
        let root = fs::symlink_metadata(&paths.root).unwrap();
        let marker = fs::symlink_metadata(&paths.marker).unwrap();
        let check_target = |expected| {
            assert_eq!(owner.matches_open_claim(&root, &marker), expected);
        };
        check_target(true);
        let target = if move_root {
            &paths.root
        } else {
            &paths.marker
        };
        let saved = b.paths().root.join("original");
        let mut restore = Restore::default();
        restore.rename(target, &saved);
        check_target(false);
        assert_eq!(fs::read(b.leaf(Evidence)).unwrap(), ABC);
        drop(restore);
        check_target(true);
        drop(owner);
        paths.gone();
    }

    for swap_root in [true, false] {
        let b = Case::new();
        let owner = claim(&base, "before");
        let paths = Paths::save(&owner);
        paths.populate();
        let target = if swap_root {
            &paths.root
        } else {
            &paths.marker
        };
        let original = id(target);
        let saved = b.paths().root.join("original");
        let mut restore = Restore::default();
        restore.rename(target, &saved);
        if swap_root {
            restore.directory(target);
        } else {
            restore.file(target, &paths.token, 0o600);
        }
        let replacement = id(target);
        assert_ne!(replacement, original);
        assert_eq!(Vault::attach(owner).err(), Some(Claim));
        assert_eq!(id(target), replacement);
        assert_eq!(id(&saved), original);
        assert_eq!(fs::read(&paths.marker).unwrap(), paths.token);
        if swap_root {
            assert!(fs::read_dir(target).unwrap().next().is_none());
            assert_eq!(fs::read(saved.join("evidence/sub/x")).unwrap(), ABC);
        } else {
            assert_eq!(fs::read(&saved).unwrap(), paths.token);
            assert_eq!(fs::read(paths.leaf(Evidence)).unwrap(), ABC);
        }
        assert_eq!(fs::read(b.leaf(Evidence)).unwrap(), ABC);
        drop(restore);
        assert_eq!(id(target), original);
        fs::remove_dir_all(&paths.root).unwrap();
        fs::remove_file(&paths.marker).unwrap();
        paths.gone();
    }

    for first in [true, false] {
        let mut a = Case::new();
        let g = a.bind(Evidence);
        let mut changed = a.paths().token.clone();
        if first {
            changed[0] ^= 1;
        } else {
            *changed.last_mut().unwrap() ^= 1;
        }
        assert_eq!(changed.len(), a.paths().token.len());
        let mut restore = Restore::default();
        restore.rewrite(&a.paths().marker, &changed);
        assert_eq!(fs::read(&a.paths().marker).unwrap(), changed);
        a.reject(&g, Evidence, Claim, Empty);
        drop(restore);
        let _ = a.healthy(&g, Evidence);
    }

    for change in [0, 1, 2] {
        let mut a = Case::new();
        let b = Case::new();
        let g = a.bind(Evidence);
        let paths = a.paths();
        let saved = b.paths().root.join("original");
        let mut restore = Restore::default();
        match change {
            0 => {
                restore.rename(&paths.root, &saved);
                restore.directory(&paths.root);
                restore.directory(&paths.root.join("evidence"));
                restore.directory(&paths.root.join("evidence/sub"));
                restore.file(&paths.leaf(Evidence), ABC, 0o600);
            }
            1 => {
                restore.rename(&paths.marker, &saved);
                restore.file(&paths.marker, &paths.token, 0o600);
            }
            _ => restore.append(paths),
        }
        a.reject(&g, Evidence, Claim, Empty);
        assert_eq!(fs::read(b.leaf(Evidence)).unwrap(), ABC);
        assert_eq!(fs::read(a.leaf(Evidence)).unwrap(), ABC);
        match change {
            0 => assert_eq!(fs::read(saved.join("evidence/sub/x")).unwrap(), ABC),
            1 => assert_eq!(fs::read(saved).unwrap(), a.paths().token),
            _ => assert_eq!(
                fs::read(&a.paths().marker).unwrap(),
                [a.paths().token.as_slice(), b"!"].concat()
            ),
        }
        drop(restore);
        let _ = a.healthy(&g, Evidence);
    }
}

#[test]
fn role_owner_and_registration_are_exclusive() {
    creation::exclusive_grants();
    let mut a = Case::new();
    let mut b = Case::new();
    let grants = ROLES.map(|role| a.bind(role));
    let peers = ROLES.map(|role| b.bind(role));
    for ((g, peer), role) in grants.iter().zip(&peers).zip(ROLES) {
        b.reject(g, role, Foreign, Empty);
        assert_eq!(a.vault.outcome(), Ok(()));
        let _ = a.healthy(g, role);
        let _ = b.healthy(peer, role);
    }
    for (g, role) in grants.iter().zip(ROLES) {
        for requested in ROLES {
            if requested != role || role == Program {
                let _ = a.replay(Empty, Err(Reject::Role), |v, r| {
                    v.read(g, requested, ABC, r)
                });
            }
        }
        if role != Program {
            let _ = a.replay(Empty, Err(Reject::Role), |v, r| v.verify_program(g, r));
        }
        let _ = a.healthy(g, role);
        a.refuse(&a.leaf(role), role, Duplicate);
    }
    drop(grants);
    for role in ROLES {
        a.refuse(&a.leaf(role), role, Duplicate);
    }

    let mut a = Case::new();
    let g = a.bind(Evidence);
    let mut restore = Restore::default();
    restore.append(a.paths());
    a.reject(&g, Ordinary, Reject::Role, Empty);
    a.reject(&g, Evidence, Claim, Empty);
    drop(restore);
    let _ = a.healthy(&g, Evidence);

    // No grant survives to keep the original registration alive.
    let mut a = Case::new();
    drop(a.bind(Ordinary));
    let old = a.leaf(Ordinary);
    let new = a.leaf(Evidence).with_file_name("y");
    let original = id(&old);
    let mut restore = Restore::default();
    restore.rename(&old, &new);
    assert_eq!(id(&new), original);
    assert_eq!(fs::symlink_metadata(&new).unwrap().nlink(), 1);
    a.refuse(&new, Evidence, Duplicate);
    assert_eq!(fs::read(&new).unwrap(), ABC);
    assert_eq!(fs::read(a.leaf(Evidence)).unwrap(), ABC);
    drop(restore);
    assert_eq!(id(&old), original);
    install(&new, ABC, 0o600);
    let g = a.register(&new, Evidence);
    let _ = a.healthy(&g, Evidence);

    for role in [Ordinary, Program] {
        let mut a = Case::new();
        let g = a.bind(role);
        let _ = a.healthy(&g, role);
        let old = a.leaf(role);
        let new = a.leaf(Evidence).with_file_name("y");
        let original = id(&old);
        let mut restore = Restore::default();
        restore.rename(&old, &new);
        assert_eq!(id(&new), original);
        let m = fs::symlink_metadata(&new).unwrap();
        assert_eq!(m.nlink(), 1);
        assert_eq!(m.mode() & 0o7777, mode(role));
        a.refuse(&new, Evidence, Duplicate);
        assert_eq!(fs::read(&new).unwrap(), ABC);
        assert_eq!(fs::read(a.leaf(Evidence)).unwrap(), ABC);
        drop(restore);
        let _ = a.healthy(&g, role);

        let mut twin = Case::new();
        let new = twin.leaf(Evidence).with_file_name("y");
        install(&new, ABC, mode(role));
        if role == Program {
            twin.refuse(&new, Evidence, Mode);
        } else {
            let g = twin.register(&new, Evidence);
            let _ = twin.healthy(&g, Evidence);
        }
    }

    for (directory, interleave) in [(false, false), (true, false), (true, true)] {
        for swap in [true, false] {
            let mut a = Case::new();
            let g = a.bind(Evidence);
            let _ = a.healthy(&g, Evidence);
            let unrelated = interleave.then(|| a.bind(Ordinary));
            let x = a.leaf(Evidence);
            let y = x.with_file_name("y");
            let mut restore = Restore::default();
            if swap {
                let target = if directory { x.parent().unwrap() } else { &x };
                let saved = restore.aside(target);
                if directory {
                    restore.directory(target);
                    restore.file(&y, ABC, 0o600);
                } else {
                    restore.file(&x, ABC, 0o600);
                }
                assert_ne!(id(target), id(&saved));
                let candidate = if directory { &y } else { &x };
                a.refuse(candidate, Evidence, Replaced);
                assert_eq!(fs::read(candidate).unwrap(), ABC);
                assert_eq!(
                    fs::read(if directory { saved.join("x") } else { saved }).unwrap(),
                    ABC
                );
                drop(restore);
                let _ = a.healthy(&g, Evidence);
            } else {
                install(&y, ABC, 0o600);
                assert_ne!(id(&x), id(&y));
                let other = a.register(&y, Evidence);
                let _ = a.healthy(&other, Evidence);
                let _ = a.healthy(&g, Evidence);
                restore.rewrite(&y, b"abd");
                let _ = a.read(&other, Evidence, b"abd");
                let _ = a.healthy(&g, Evidence);
                drop(restore);
                let _ = a.healthy(&other, Evidence);
                if !directory {
                    a.refuse(&x, Evidence, Duplicate);
                }
            }
            if let Some(peer) = unrelated {
                let _ = a.healthy(&peer, Ordinary);
            }
        }
    }
}

fn substitute(role: Role, other: Role, remote: bool, directory: bool, link: bool, keep_leaf: bool) {
    let mut a = Case::new();
    let mut b = Case::new();
    let grant = a.bind(role);
    let _ = a.healthy(&grant, role);
    let x = a.leaf(role);
    let peer = if remote { &mut b } else { &mut a };
    let mut y = peer.leaf(other);
    if role == other && !remote {
        y = y.parent().unwrap().with_file_name("peer").join("x");
        fs::create_dir(y.parent().unwrap()).unwrap();
        install(&y, ABC, mode(other));
    }
    let peer_grant = peer.register(&y, other);
    let _ = peer.healthy(&peer_grant, other);
    let (target, source) = if directory {
        (x.parent().unwrap(), y.parent().unwrap())
    } else {
        (x.as_path(), y.as_path())
    };
    let original = id(&x);
    assert_ne!(id(target), id(source));
    let mut restore = Restore::default();
    let saved = restore.aside(target);
    let displaced = if directory { saved.join("x") } else { saved };
    if link {
        restore.link(source, target);
    } else {
        restore.rename(source, target);
        if keep_leaf {
            restore.rename(&x, &x.with_file_name("peer-leaf"));
            restore.rename(&displaced, &x);
            assert_eq!(id(&x), original);
            assert_eq!(fs::symlink_metadata(&x).unwrap().nlink(), 1);
        }
    }
    a.reject(&grant, role, if link { Symlink } else { Replaced }, Empty);
    assert_eq!(fs::read(&x).unwrap(), ABC);
    if keep_leaf {
        assert_eq!(fs::read(x.with_file_name("peer-leaf")).unwrap(), ABC);
    } else {
        assert_eq!(fs::read(&displaced).unwrap(), ABC);
    }
    if link {
        assert_eq!(fs::read(&y).unwrap(), ABC);
    }
    drop(restore);
    let _ = a.healthy(&grant, role);
    let peer = if remote { &mut b } else { &mut a };
    let _ = peer.healthy(&peer_grant, other);
}

#[test]
fn rechecks_every_live_name() {
    for role in ROLES {
        for remote in [false, true] {
            substitute(role, role, remote, true, false, true);
            for link in [false, true] {
                substitute(role, role, remote, true, link, false);
                for other in ROLES {
                    substitute(role, other, remote, false, link, false);
                }
            }
        }
        for error in [Linked, Missing] {
            let mut a = Case::new();
            let g = a.bind(role);
            let _ = a.healthy(&g, role);
            let mut restore = Restore::default();
            if error == Linked {
                restore.alias(&a.leaf(role));
            } else {
                restore.aside(&a.leaf(role));
            }
            a.reject(&g, role, error, Empty);
            drop(restore);
            let _ = a.healthy(&g, role);
        }
    }
}

fn matching_descriptors(identity: (u64, u64)) -> usize {
    let mut matches = 0;
    for entry in fs::read_dir("/proc/self/fd").unwrap() {
        match fs::metadata(entry.unwrap().path()) {
            Ok(m) => matches += usize::from((m.dev(), m.ino()) == identity),
            Err(e) => assert_eq!(e.kind(), ErrorKind::NotFound),
        }
    }
    matches
}

fn identifiers(source: &str) -> impl Iterator<Item = &str> {
    source.split(|c: char| !c.is_alphanumeric() && c != '_')
}

fn tokens(source: &str, name: &str) -> usize {
    identifiers(source).filter(|word| *word == name).count()
}

fn compact(source: &str) -> String {
    source.split_whitespace().collect()
}

// Inputs use ordinary quoted strings (including byte strings), not raw strings.
// Mask literals in the control inventory so the audit's own samples aren't uses.
fn strip(source: &str, mask: bool) -> String {
    let mut chars = source.chars().peekable();
    let mut code = String::new();
    let mut depth = 0;
    while let Some(c) = chars.next() {
        if c == '/' && chars.next_if_eq(&'*').is_some() {
            depth += 1;
            code.push(' ');
        } else if depth > 0 {
            if c == '*' && chars.next_if_eq(&'/').is_some() {
                depth -= 1;
            }
        } else if c == '\u{22}' {
            code.push(c);
            while let Some(ch) = chars.next() {
                if ch == '\u{22}' {
                    code.push(ch);
                    break;
                }
                if !mask {
                    code.push(ch);
                }
                if ch == '\\' {
                    let escaped = chars.next().expect("structural: string escape");
                    if !mask {
                        code.push(escaped);
                    }
                }
            }
        } else if c == '/' && chars.next_if_eq(&'/').is_some() {
            let _ = chars.find(|&c| c == '\n');
            code.push('\n');
        } else {
            code.push(c);
        }
    }
    code
}

fn structural_code(source: &str) -> String {
    strip(source, false)
}

// Structural only: the callback cannot change just the descriptor returned
// by open, and a changed symlink is rejected by reinspection even if followed.
fn structural_open_protocol() {
    // A quoted decoy and nested comments must neither add sites nor hide real ones.
    let sample = "open(); let _ = \"reader write_at open() /* read_to_end */\"; \
                  /* open /* write */ read */ read();";
    assert_eq!(
        compact(&strip(sample, true)),
        "open();let_=\"\";read();",
        "structural: literal and comment masking"
    );
    let files = structural_code(include_str!("u41_files.rs"));
    // Claims and their controlled replacements can all share a device.
    let identity = section(&files, "fn identity(", "\n}")
        .split_once('{')
        .expect("structural: identity body")
        .1;
    assert_eq!(
        identity.trim(),
        "(metadata.dev(), metadata.ino())",
        "structural: device and inode extraction"
    );

    let compact = files.split_whitespace().collect::<String>();
    assert_eq!(
        compact.matches("OpenOptions::new()").count(),
        2,
        "structural: OpenOptions::new()"
    );
    // Pin the known call and declaration forms, then inventory identifiers
    // independently: e.g. a turbofish can separate the name from `(`.
    let sites = [
        ("Dir::open(\"/\")", 1),
        ("parent.open_dir_with(", 1),
        ("parent.open_file_with(", 2),
        ("T::open_at(", 1),
        ("Pin::<Dir>::open(", 2),
        ("Pin::<File>::open(", 1),
        ("Claim::open(", 1),
        ("fnopen_at(", 3),
        ("fnopen(", 2),
    ];
    for (site, count) in sites {
        assert_eq!(compact.matches(site).count(), count, "structural: {site}");
    }
    let code = strip(include_str!("u41_files.rs"), true);
    // The local result in Pin::acquire is the only non-site exception.
    assert_eq!(tokens(&code, "opened"), 2, "structural: opened result");
    let opens = identifiers(&code)
        .filter(|name| name.starts_with("open") && *name != "opened")
        .count();
    assert_eq!(
        opens,
        sites.iter().map(|(_, count)| count).sum::<usize>(),
        "structural: no additional open calls"
    );
    assert!(
        !compact
            .replace("nonblocking(true)", "")
            .contains("blocking(true)"),
        "structural: blocking(true)"
    );
    assert!(
        !compact.contains("nonblocking(false)"),
        "structural: nonblocking(false)"
    );
    assert!(
        !compact.contains("nofollow(false)"),
        "structural: nofollow(false)"
    );
    let acquire = section(&files, "fn acquire(", "\n    }")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    for required in [
        "let mut options = OpenOptions::new(); options.read(true).nofollow(true).nonblocking(true);",
        "let opened = T::open_at(parent, name, &options);",
        "let handle = opened?;",
        "let metadata = handle.stat()?; if T::inspect(&metadata).is_err() || identity(&metadata) != id { return Err(Reject::Replaced); }",
        ", id: Identity,",
        "Ok(now) if now == id => Ok(()),",
        "Ok(Self { handle, id })",
    ] {
        assert_eq!(
            acquire.matches(required).count(),
            1,
            "structural: {required}"
        );
    }
    let occurrences = |token: &str| {
        acquire
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .filter(|word| *word == token)
            .count()
    };
    // No intervening changes to the options; callback timing is behavioural.
    assert_eq!(occurrences("options"), 3, "structural: open options");
    // The parameter and the three uses above exhaust every `id` token:
    // no shadowing (including `let mut id`) or assignment after observation.
    assert_eq!(
        occurrences("id"),
        4,
        "structural: observed identity provenance"
    );
    for (implementation, call) in [
        ("impl Node for Dir {", "parent.open_dir_with(name, options)"),
        (
            "impl Node for File {",
            "parent.open_file_with(name, options)",
        ),
    ] {
        let node = section(&files, implementation, "\n}");
        let body = section(node, "fn open_at(", "\n    }")
            .split_once('{')
            .expect("structural: adapter body")
            .1;
        assert_eq!(body.trim(), call, "structural: options forwarding");
    }
    structural_creation_opens(&files);
}

fn once(source: &str, expected: &str, label: &str) {
    assert_eq!(
        compact(source).matches(&compact(expected)).count(),
        1,
        "structural: {label}"
    );
}

fn section<'a>(code: &'a str, start: &str, end: &str) -> &'a str {
    code.split_once(start)
        .unwrap_or_else(|| panic!("structural: missing {start}"))
        .1
        .split_once(end)
        .unwrap_or_else(|| panic!("structural: missing {end}"))
        .0
}

fn structural_creation_opens(files: &str) {
    once(
        files,
        "fn new_stage(parent: &Dir, stage: &OsStr) -> io::Result<File> {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true).mode(0o600).nofollow(true).nonblocking(true);
        parent.open_file_with(stage, &options)
    }",
        "exclusive options and forwarding",
    );
    assert_eq!(
        tokens(files, "new_stage"),
        2,
        "structural: exclusive stage sites"
    );
    let mkdir = section(files, "fn mkdir_inner(", "\n    }");
    once(
        mkdir,
        "let dirs = vault.walk(&names,true)?; let parent = vault.parent(&dirs);
        let name = names.last().unwrap(); vault.vacant(parent,&names)?;
        observe(Phase::Vacant); vault.recheck(&names)?;
        parent.create_dir(name).map_err(collision)?;
        let id = Pin::<Dir>::observe(parent,name)?;
        let pin = Pin::<Dir>::acquire(parent,name,id,|| {})?;
        observe(Phase::Directory);",
        "directory identity acquisition",
    );
    once(mkdir,"vault.recheck(&names)?; pin.check(parent,name)?;
        File::from(OwnedFd::from(pin.handle.try_clone()?)).set_permissions(Permissions::from_mode(0o700))?;
        vault.recheck(&names)?; require_mode(&pin.check(parent,name)?,0o700)?;
        vault.directories.push((names,Rc::new(pin))); Ok(())", "directory identity commit");
    for (token, count) in [("id", 2), ("pin", 5)] {
        assert_eq!(tokens(mkdir, token), count, "structural: mkdir {token}");
    }
    let create = section(files, "fn create_inner(", "\n    }");
    once(
        create,
        "let dirs = vault.walk(&names,true)?; let parent = vault.parent(&dirs);
        let name = names.last().unwrap(); vault.vacant(parent,&names)?;
        let stage = OsStr::new(if name == \".u41-part\" { \".u41-part-2\" } else { \".u41-part\" });
        let mut stage_names = names.clone(); *stage_names.last_mut().unwrap() = stage.to_owned();
        vault.vacant(parent,&stage_names)?; observe(Phase::Vacant);
        vault.recheck(&names)?; vault.vacant(parent,&names)?;
        let handle = new_stage(parent,stage).map_err(collision)?;
        let metadata = handle.metadata()?; let id = identity(&metadata);
        let mut file = Pin { handle,id };
        let acquired = (|| { File::inspect(&metadata)?; file.check(parent,stage)?;",
        "exclusive descriptor identity",
    );
    once(create,"Pin::<File>::acquire(parent,stage,id,|| {}) })(); let leaf = acquired.map_err(|first| vault.cleanup(&names,parent,stage,&file,first))?;
        drop(file); observe(Phase::Sealed);
        let mut binding = Binding { path:path.with_file_name(stage), names:stage_names, dirs:dirs.clone(), leaf, role, mode:role.mode(), };", "provisional read pin");
    once(create,"observe(Phase::Published); binding.path = path.to_owned(); binding.names = names;
        vault.recheck(&binding.names)?; binding.check(&vault.claim)?; vault.unique(binding.leaf.id)?;
        Ok(vault.commit(binding,program))", "unchanged read pin commit");
    for (token, count) in [
        ("id", 4),
        ("handle", 6),
        ("file", 11),
        ("stage", 13),
        ("parent", 21),
        ("names", 23),
        ("stage_names", 4),
        ("writer", 2),
        ("reader", 2),
        ("bytes", 4),
        ("actual", 3),
        ("leaf", 4),
        ("binding", 11),
    ] {
        assert_eq!(
            tokens(create, token),
            count,
            "structural: creation provenance {token}"
        );
    }
}

fn structural_effect_routes() {
    let files = structural_code(include_str!("u41_files.rs"));
    let controls = strip(include_str!("u41_files_controls.rs"), true);
    let child = strip(include_str!("u41_create_controls.rs"), true);
    // Anchor at the preceding import so attributes (including derives) count.
    // Exact ControlKey budgets in all three modules exclude impls and factories.
    once(
        &controls,
        "use std::thread; pub(super) struct ControlKey(()); #[path = \"\"] mod creation;",
        "private key and child",
    );
    once(
        &structural_code(include_str!("u41_files_controls.rs")),
        "#[path = \"u41_create_controls.rs\"] mod creation;",
        "control placement",
    );
    assert_eq!(
        tokens(&controls, "ControlKey"),
        1,
        "structural: key definition"
    );
    once(
        &files,
        "#[cfg(test)] use crate::file_controls::ControlKey;",
        "control key import",
    );
    once(&files,"pub fn mkdir(&mut self,path:&Path,role:Role)->Result<(),Reject> { self.mkdir_inner(path,role,|_| {}) }
        #[cfg(test)] pub(super) fn mkdir_observed(&mut self,key:ControlKey,path:&Path,role:Role,observe:impl FnMut(Phase),)->Result<(),Reject> {
        let _ = key; self.mkdir_inner(path,role,observe) }", "directory wrappers");
    once(&files,"pub fn create(&mut self,path:&Path,role:Role,bytes:&[u8],writer:&mut Writer<'_>,reader:&mut Reader<'_>,)->Result<Grant,Reject> {
        self.create_inner(path,role,bytes,(writer,reader),|_| {}) }
        #[cfg(test)] pub(super) fn create_observed(&mut self,key:ControlKey,path:&Path,role:Role,bytes:&[u8],streams:(&mut Writer<'_>,&mut Reader<'_>),observe:impl FnMut(Phase),)->Result<Grant,Reject> {
        let _ = key; self.create_inner(path,role,bytes,streams,observe) }", "file wrappers");
    let keys = tokens(&child, "ControlKey");
    assert_eq!(keys, 7, "structural: all key uses");
    for (name, count) in [("mkdir_observed", 1), ("create_observed", 6)] {
        assert_eq!(tokens(&child, name), count, "structural: child {name}");
        assert_eq!(tokens(&controls, name), 0, "structural: no parent {name}");
    }
    once(
        &files,
        "#[cfg(test)] #[derive(Clone, Copy, Debug, Eq, PartialEq)] pub(super) enum Phase { Vacant, Directory, Staged, Written, Sealed, Checked, Published, }",
        "phase visibility",
    );
    assert_eq!(
        files.matches("\nfn new_stage(").count(),
        1,
        "structural: stage helper placement"
    );
    for method in ["mkdir_inner", "create_inner"] {
        assert_eq!(
            files.matches(&format!("\n    fn {method}(")).count(),
            1,
            "structural: private {method}"
        );
    }
    assert_eq!(
        compact(&child).matches("ControlKey(())").count(),
        keys,
        "structural: key construction"
    );
    assert_eq!(
        tokens(&child, "mkdir_observed") + tokens(&child, "create_observed"),
        keys,
        "structural: observer callers"
    );
    for (token, count) in [
        ("ControlKey", 3),
        ("mkdir_inner", 3),
        ("create_inner", 3),
        ("mkdir_observed", 1),
        ("create_observed", 1),
        ("FnMut", 4),
        ("commit", 3),
        ("pub", 17),
    ] {
        assert_eq!(
            tokens(&files, token),
            count,
            "structural: authority {token}"
        );
    }
    let code = strip(include_str!("u41_files.rs"), true);
    for (name, count) in [
        ("write", 2),
        ("transfer", 5),
        ("create_dir", 1),
        ("rename", 1),
        ("remove_file", 1),
        ("set_permissions", 3),
        ("try_clone", 1),
        ("read", 4),
        ("read_at", 1),
        ("read_to_end", 1),
        ("create_new", 1),
        ("create", 1),
        ("copy", 0),
        ("append", 0),
        ("set_len", 0),
        ("truncate", 0),
        ("hard_link", 0),
        ("symlink", 0),
        ("write_all", 0),
        ("write_at", 0),
        ("write_vectored", 0),
        ("read_between_checks", 2),
        ("reader", 16),
        ("writer", 4),
    ] {
        assert_eq!(tokens(&code, name), count, "structural: effect {name}");
    }
    // Count entire families, including positional, vectored and generic
    // forms. The exact counts above exhaust the allowed identifiers.
    for (prefix, count) in [("read", 24), ("write", 6)] {
        assert_eq!(
            identifiers(&code)
                .filter(|name| name.starts_with(prefix))
                .count(),
            count,
            "structural: effect {prefix} family"
        );
    }
    once(&files,"fn collision(error: io::Error) -> Reject {
        match error.kind() { ErrorKind::AlreadyExists => Reject::Occupied, other => Reject::Io(other), }
    }", "exclusive error mapping");
    once(&files,"fn program_for(role: Role, bytes: &[u8]) -> Option<Program> {
        (role == Role::Program).then(|| Program { length: bytes.len(), digest: karpal_verify::hash::sha256_hex(bytes), })
    }", "actual program content");
    once(&files,"fn commit(&mut self, binding: Binding, program: Option<Program>) -> Grant {
        let slot = self.entries.len(); self.entries.push(Entry { binding, program }); Grant { owner: Rc::clone(&self.owner), slot, }
    }", "single immutable commitment");
    once(
        &files,
        "File::from(OwnedFd::from(pin.handle.try_clone()?)).set_permissions(Permissions::from_mode(0o700))?;",
        "descriptor directory mode",
    );
    let create = section(&files, "fn create_inner(", "\n    }");
    once(create,"vault.recheck(&names)?; vault.vacant(parent,&names)?; file.check(parent,stage)?;
        file.handle.set_permissions(Permissions::from_mode(0o600))?;
        observe(Phase::Staged);
        vault.recheck(&names)?; vault.vacant(parent,&names)?; require_mode(&file.check(parent,stage)?,0o600)?;
        let result = writer.write(&mut file.handle,bytes); observe(Phase::Written); result.map_err(Reject::Stream)?;
        vault.recheck(&names)?; vault.vacant(parent,&names)?; require_mode(&file.check(parent,stage)?,0o600)?;
        file.handle.set_permissions(Permissions::from_mode(role.mode()))?;
        require_mode(&file.check(parent,stage)?,role.mode())?;
        Pin::<File>::acquire(parent,stage,id,|| {})", "exclusive write through seal");
    once(create,"let published = (|| {
        vault.recheck(&names)?; vault.vacant(parent,&names)?; binding.check(&vault.claim)?;
        let actual = binding.transfer(&vault.claim,reader,bytes.len(),|| {},|| observe(Phase::Checked),)?;
        if actual != bytes { return Err(Reject::Content); }
        let program = program_for(role,&actual);
        vault.recheck(&names)?; binding.check(&vault.claim)?; vault.vacant(parent,&names)?;
        parent.rename(stage,parent,name)?; Ok(program)
        })(); let program = published.map_err(|first| vault.cleanup(&names,parent,stage,&binding.leaf,first))?;", "readback and same-parent publication");
    once(
        &files,
        "fn cleanup(&self, names: &[OsString], parent: &Dir, stage: &OsStr,
            pin: &Pin<File>, first: Reject,) -> Reject {
            let removed = (|| -> Result<(), Reject> {
                self.recheck(names)?; pin.check(parent,stage)?; parent.remove_file(stage)?; Ok(())
            })();
            match removed { Ok(()) => first, Err(_cleanup_failed) => first, }
        }",
        "verified cleanup",
    );
    structural_creation_opens(&files);
}

#[test]
fn rejects_open_window_replacement() {
    let mut a = Case::new();
    let path = a.leaf(Evidence);
    let identity = id(&path);
    let mut calls = 0;
    let mut grant = None;
    let _ = a.replay(Success, Ok(()), |v, r| {
        v.register_at_open(&path, Evidence, ABC, r, || {
            calls += 1;
            assert_eq!(matching_descriptors(identity), 0);
        })
        .map(|g| grant = Some(g))
    });
    assert_eq!(calls, 1);
    assert!(matching_descriptors(identity) >= 1);
    let _ = a.healthy(&grant.unwrap(), Evidence);

    let mut a = Case::new();
    let path = a.leaf(Evidence);
    let mut restore = Restore::default();
    restore.permissions(&path, 0);
    // A privileged owner may still open this leaf. Probe independently
    // without reading any bytes; in that case policy must reject its mode.
    let error = match fs::File::open(&path) {
        Ok(_) => Mode,
        Err(e) => {
            assert_eq!(e.kind(), ErrorKind::PermissionDenied);
            Io(ErrorKind::PermissionDenied)
        }
    };
    a.refuse(&path, Evidence, error);
    drop(restore);
    let g = a.bind(Evidence);
    let _ = a.healthy(&g, Evidence);

    let mut a = Case::new();
    let path = a.leaf(Evidence);
    let mut restore = Restore::default();
    let mut calls = 0;
    let _ = a.replay(Empty, Err(Replaced), |v, r| {
        v.register_at_open(&path, Evidence, ABC, r, || {
            calls += 1;
            restore.alias(&path);
        })
        .map(drop)
    });
    assert_eq!(calls, 1);
    assert_eq!(fs::symlink_metadata(&path).unwrap().nlink(), 2);
    assert_eq!(fs::read(path.with_file_name("alias")).unwrap(), ABC);
    drop(restore);
    let g = a.bind(Evidence);
    let _ = a.healthy(&g, Evidence);

    for link in [false, true] {
        let mut a = Case::new();
        let b = Case::new();
        let path = a.leaf(Evidence);
        let peer = b.leaf(Evidence);
        let mut restore = Restore::default();
        let mut calls = 0;
        let _ = a.replay(Empty, Err(Replaced), |v, r| {
            v.register_at_open(&path, Evidence, ABC, r, || {
                calls += 1;
                let saved = restore.aside(&path);
                if link {
                    restore.link(&peer, &path);
                } else {
                    restore.file(&path, ABC, 0o600);
                }
                assert_ne!(id(&path), id(&saved));
            })
            .map(drop)
        });
        assert_eq!(calls, 1);
        assert_eq!(fs::read(peer).unwrap(), ABC);
        assert_eq!(fs::read(path.with_file_name("saved")).unwrap(), ABC);
        drop(restore);
        let g = a.bind(Evidence);
        let _ = a.healthy(&g, Evidence);
    }
    structural_open_protocol();
}

fn between(
    a: &mut Case,
    grant: &Grant,
    expected: &[u8],
    result: Result<Vec<u8>, Reject>,
    before: impl FnOnce(),
    after: impl FnOnce(),
) {
    let order = RefCell::new(Vec::new());
    let _ = a.replay(Success, result, |v, r| {
        v.read_between_checks(
            grant,
            Evidence,
            expected,
            r,
            || {
                order.borrow_mut().push("before");
                before();
            },
            || {
                order.borrow_mut().push("after");
                after();
            },
        )
    });
    assert_eq!(order.into_inner(), ["before", "after"]);
}

#[test]
fn does_not_publish_after_a_swap() {
    // A sibling directory changes the bound parent's link count, not its
    // identity. Exercise both the preflight and the post-read window.
    for during_read in [false, true] {
        let mut a = Case::new();
        let grant = a.bind(Evidence);
        let sibling = a.leaf(Evidence).with_file_name("sibling");
        let links = || {
            fs::symlink_metadata(sibling.parent().unwrap())
                .unwrap()
                .nlink()
        };
        let original = links();
        let mut restore = Restore::default();
        if during_read {
            between(
                &mut a,
                &grant,
                ABC,
                Ok(ABC.to_vec()),
                || {},
                || {
                    restore.directory(&sibling);
                    assert_eq!(
                        links(),
                        original + 1,
                        "missing prerequisite: parent nlink must grow by one for a sibling directory during read"
                    );
                },
            );
        } else {
            restore.directory(&sibling);
            assert_eq!(
                links(),
                original + 1,
                "missing prerequisite: parent nlink must grow by one for a sibling directory before read"
            );
            let _ = a.healthy(&grant, Evidence);
        }
        drop(restore);
        assert_eq!(links(), original);
        let _ = a.healthy(&grant, Evidence);
    }

    let mut a = Case::new();
    let grant = a.bind(Evidence);
    between(&mut a, &grant, ABC, Ok(ABC.to_vec()), || {}, || {});
    let x = a.leaf(Evidence);
    let y = x.with_file_name("y");
    install(&y, b"xyz", 0o600);
    let swap = || {
        let mut restore = Restore::default();
        restore.aside(&x);
        restore.rename(&y, &x);
        restore
    };
    let transient = RefCell::new(None);
    between(
        &mut a,
        &grant,
        ABC,
        Ok(ABC.to_vec()),
        || *transient.borrow_mut() = Some(swap()),
        || {
            assert_eq!(fs::read(&x).unwrap(), b"xyz");
            drop(transient.borrow_mut().take().unwrap());
        },
    );
    assert_eq!(fs::read(&y).unwrap(), b"xyz");
    let mut persistent = None;
    between(
        &mut a,
        &grant,
        ABC,
        Err(Replaced),
        || {},
        || persistent = Some(swap()),
    );
    assert_eq!(fs::read(&x).unwrap(), b"xyz");
    assert_eq!(fs::read(x.with_file_name("saved")).unwrap(), ABC);
    drop(persistent.unwrap());
    let _ = a.healthy(&grant, Evidence);

    let mut a = Case::new();
    let grant = a.bind(Evidence);
    let path = a.leaf(Evidence);
    let mut restore = Restore::default();
    between(
        &mut a,
        &grant,
        ABC,
        Err(Mode),
        || {},
        || restore.permissions(&path, 0o500),
    );
    drop(restore);
    let _ = a.healthy(&grant, Evidence);

    for expected in [ABC, b"abd"] {
        for damage in [false, true] {
            let mut a = Case::new();
            let grant = a.bind(Evidence);
            let mut restore = Restore::default();
            let order = RefCell::new(Vec::new());
            let result = if damage {
                Err(Claim)
            } else if expected == ABC {
                Ok(ABC.to_vec())
            } else {
                Err(Content)
            };
            let Case {
                cleanup,
                vault,
                first,
            } = &mut a;
            let mut lane = Lane::new(C, None).unwrap();
            let actual = vault.read_between_checks(
                &grant,
                Evidence,
                expected,
                &mut lane.reader(),
                || {
                    order.borrow_mut().push("before");
                },
                || {
                    order.borrow_mut().push("after");
                    if damage {
                        restore.append(&cleanup.0);
                    }
                },
            );
            assert_eq!(order.into_inner(), ["before", "after"]);
            let _ = single(lane, Kind::Read, &[(1, None, Ok(()))], Ok(()));
            assert_eq!(actual, result);
            *first = result.map(drop);
            assert_eq!(vault.outcome(), *first);
            let paths = a.paths();
            let suffix: &[u8] = if damage { b"!" } else { b"" };
            assert_eq!(
                fs::read(&paths.marker).unwrap(),
                [paths.token.as_slice(), suffix].concat()
            );
            drop(restore);
            let _ = a.healthy(&grant, Evidence);
        }
    }
}

#[test]
fn program_digest_is_live() {
    for (change, error, trace) in [
        (Some(b"abd".as_slice()), Content, Success),
        (None, Mode, Empty),
        (Some(b"abcd"), Stream(LONG), Trace::Length(LONG)),
    ] {
        let mut a = Case::new();
        let g = a.bind(Program);
        let _ = a.healthy(&g, Program);
        let path = a.leaf(Program);
        let mut restore = Restore::default();
        if let Some(bytes) = change {
            restore.rewrite(&path, bytes);
        } else {
            restore.permissions(&path, 0o700);
        }
        a.reject(&g, Program, error, trace);
        drop(restore);
        let _ = a.healthy(&g, Program);
    }

    let mut a = Case::new();
    let path = a.leaf(Program);
    let mut restore = Restore::default();
    restore.rewrite(&path, b"");
    let g = a.register_bytes(&path, Program, b"");
    let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    let _ = a.replay(Success, Ok(empty.to_owned()), |v, r| {
        v.verify_program(&g, r)
    });
    drop(restore);
}

#[test]
fn faults_reach_the_file_read() {
    creation::use_faults();
    let mut twin = Case::new();
    let path = twin.leaf(Evidence);
    let mut grant = None;
    let report = twin.replay(Success, Ok(()), |v, r| {
        v.register(&path, Evidence, ABC, r).map(|g| grant = Some(g))
    });
    let _ = twin.healthy(&grant.unwrap(), Evidence);
    let plan = report.sites[0].plan(ReadError, First).unwrap();
    let mut a = Case::new();
    let path = a.leaf(Evidence);
    let _ = a.replay(Inject(&plan), Err(Stream(FAULT)), |v, r| {
        v.register(&path, Evidence, ABC, r).map(drop)
    });
    let g = a.bind(Evidence);
    let _ = a.healthy(&g, Evidence);

    for role in ROLES {
        let mut twin = Case::new();
        let g = twin.bind(role);
        let report = twin.healthy(&g, role);
        let plan = report.sites[0].plan(ReadError, First).unwrap();
        let mut a = Case::new();
        let g = a.bind(role);
        a.reject(&g, role, Stream(FAULT), Inject(&plan));
        let _ = a.healthy(&g, role);
    }

    let short = Failure::Length {
        expected: 3,
        actual: 2,
    };
    for failure in [FAULT, short] {
        let mut a = Case::new();
        let grant = a.bind(Evidence);
        let report = a.healthy(&grant, Evidence);
        let mut restore = Restore::default();
        let plan;
        let trace = if failure == short {
            restore.rewrite(&a.leaf(Evidence), b"ab");
            Trace::Length(short)
        } else {
            plan = report.sites[0].plan(ReadError, First).unwrap();
            Inject(&plan)
        };
        let order = RefCell::new(Vec::new());
        let _ = a.replay(trace, Err(Stream(failure)), |v, r| {
            v.read_between_checks(
                &grant,
                Evidence,
                ABC,
                r,
                || order.borrow_mut().push("before"),
                || order.borrow_mut().push("after"),
            )
        });
        assert_eq!(order.into_inner(), ["before"]);
        drop(restore);
        between(&mut a, &grant, ABC, Ok(ABC.to_vec()), || {}, || {});
    }
}

#[test]
fn diagnostics_are_one_binary_safe_line() {
    for (error, code) in [
        (Syntax, "syntax"),
        (Outside, "outside"),
        (Claim, "claim"),
        (Reject::Role, "role"),
        (Foreign, "foreign"),
        (Missing, "missing"),
        (Symlink, "symlink"),
        (NotDirectory, "not-directory"),
        (NotRegular, "not-regular"),
        (Linked, "linked"),
        (Replaced, "replaced"),
        (Duplicate, "duplicate"),
        (Mode, "mode"),
        (Content, "content"),
        (Reject::Unbound, "unbound"),
        (Reject::Occupied, "occupied"),
        (Io(ErrorKind::Other), "io"),
        (Stream(FAULT), "stream"),
    ] {
        assert_eq!(
            diagnostic(error, b"", b""),
            format!("u41/2 {code} path= detail=\n").as_bytes()
        );
    }
    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }
    fn both(data: &[u8]) {
        for (path, detail) in [(data, b"".as_slice()), (b"".as_slice(), data)] {
            let line = diagnostic(Content, path, detail);
            assert_eq!(line.iter().filter(|&&b| b == b'\n').count(), 1);
            assert_eq!(line.last(), Some(&b'\n'));
            assert!(!line.contains(&b'\r'));
            assert_eq!(
                line[..line.len() - 1]
                    .iter()
                    .copied()
                    .find(|b| !(b' '..=b'~').contains(b)),
                None
            );
            assert_eq!(
                line,
                format!("u41/2 content path={} detail={}\n", hex(path), hex(detail)).as_bytes()
            );
        }
    }
    let all: Vec<u8> = (0..=255).collect();
    for byte in &all {
        both(&[*byte]);
    }
    for bytes in [
        all.as_slice(),
        b"\r",
        b"\n",
        b"\r\n",
        b"\n\r",
        b"\n\n",
        b"\\n\\r",
        b"\0",
        b"\t",
        b"\x0b",
        b"\x0c",
        b"\x1b",
        b"\x7f",
        "\u{85}".as_bytes(),
        "\u{2028}".as_bytes(),
        "\u{2029}".as_bytes(),
        "猫".as_bytes(),
        b"\xff\xc0\x80",
        b" @CR@ @EVIDENCE@ '$()\"&;=",
        b"x\r\ny\0z",
    ] {
        both(bytes);
    }
    assert_eq!(
        diagnostic(Content, b"a\nb", b"\r\0\xff"),
        b"u41/2 content path=610a62 detail=0d00ff\n"
    );
}
