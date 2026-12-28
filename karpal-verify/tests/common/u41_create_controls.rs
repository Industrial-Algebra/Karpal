// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use super::*;
use crate::effects::{Fault, Frequency};
use crate::files::Phase::{self, Checked, Directory, Published, Sealed, Staged, Vacant, Written};
use crate::files::Reject::{Occupied, Unbound};
use crate::{AfterOutput, Every, Fields, P, WriteError, event, site};
use std::fs::{File, OpenOptions};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::fs::{FileExt, OpenOptionsExt};

const R: Fields = [C[0], C[1], C[2], b"x\0\n"];
const RAW: &[u8] = b"' @CR@\r\n\xff";
const XYZ: &[u8] = b"xyz";
const EMPTY_DIGEST: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
const ORDER: [Phase; 6] = [Vacant, Staged, Written, Sealed, Checked, Published];
type Id = (u64, u64);

fn through(phase: Phase) -> &'static [Phase] {
    &ORDER[..=ORDER.iter().position(|p| *p == phase).unwrap()]
}

fn absent(path: &Path) {
    assert_eq!(
        fs::symlink_metadata(path).unwrap_err().kind(),
        ErrorKind::NotFound,
        "{path:?}"
    );
}

fn directory(path: &Path, identity: Id, bits: u32) {
    let m = fs::symlink_metadata(path).unwrap();
    assert!(m.is_dir());
    assert_eq!((m.dev(), m.ino()), identity);
    assert_eq!(m.mode() & 0o7777, bits);
}

fn regular(path: &Path, identity: Id, bytes: &[u8], bits: u32, links: u64) {
    let m = fs::symlink_metadata(path).unwrap();
    assert!(m.is_file());
    assert_eq!((m.dev(), m.ino()), identity);
    assert_eq!(m.mode() & 0o7777, bits);
    assert_eq!(m.nlink(), links);
    assert_eq!(fs::read(path).unwrap(), bytes);
}

fn held(pin: &File, identity: Id, bytes: &[u8], bits: u32, links: u64) {
    let m = pin.metadata().unwrap();
    assert!(m.is_file());
    assert_eq!((m.dev(), m.ino()), identity);
    assert_eq!(m.mode() & 0o7777, bits);
    assert_eq!(m.nlink(), links);
    assert_eq!(m.len(), bytes.len() as u64);
    let mut actual = vec![0; bytes.len()];
    pin.read_exact_at(&mut actual, 0).unwrap();
    assert_eq!(actual, bytes);
}

fn stage(path: &Path) -> PathBuf {
    path.with_file_name(if path.file_name() == Some(OsStr::new(".u41-part")) {
        ".u41-part-2"
    } else {
        ".u41-part"
    })
}

fn namespace(role: Role) -> &'static str {
    match role {
        Ordinary => "data",
        Evidence => "evidence",
        Program => "programs",
    }
}

// A failed policy check and a failed stream are different observations.
#[derive(Clone, Copy)]
enum Work {
    Neither,
    Output,
    Both,
    Long,
}
use Work::*;

fn reports(w: Lane, r: Lane, work: Work) -> (Report, Report) {
    let write = match work {
        Neither => check(w.finish(), &[], &[], Ok(())),
        _ => single(w, Kind::Write, &[(1, None, Ok(()))], Ok(())),
    };
    let read = match work {
        Neither | Output => check(r.finish(), &[], &[], Ok(())),
        Both | Long => {
            let status = if matches!(work, Long) {
                Err(LONG)
            } else {
                Ok(())
            };
            let s = site(R, 1, Kind::Read);
            let e = event(&s, 1, None, status);
            check(r.finish(), &[s], &[e], status)
        }
    };
    (write, read)
}

impl Case {
    fn blank(label: &str) -> Self {
        let guard = claim(&parent(), label);
        let paths = Paths::save(&guard);
        let vault = Vault::attach(guard).unwrap();
        assert_eq!(vault.outcome(), Ok(()));
        Self {
            vault,
            cleanup: Cleanup(paths),
            first: Ok(()),
        }
    }

    fn latch(&mut self, error: Option<Reject>) {
        if let Some(e) = error {
            self.first = self.first.and(Err(e));
        }
        assert_eq!(self.vault.outcome(), self.first);
    }

    fn mkdir(&mut self, p: &Path, role: Role, expected: Result<(), Reject>) {
        assert_eq!(self.vault.mkdir(p, role), expected);
        self.latch(expected.err());
        if expected.is_ok() {
            directory(p, id(p), 0o700);
        }
    }

    fn mkdir_at(
        &mut self,
        p: &Path,
        role: Role,
        expected: Result<(), Reject>,
        phases: &[Phase],
        mut observe: impl FnMut(Phase),
    ) {
        let mut seen = Vec::new();
        let result = self.vault.mkdir_observed(ControlKey(()), p, role, |phase| {
            seen.push(phase);
            observe(phase);
        });
        assert_eq!(result, expected);
        self.latch(expected.err());
        assert_eq!(seen, phases);
    }

    fn provision(&mut self, role: Role, child: &str) -> PathBuf {
        let ns = self.paths().root.join(namespace(role));
        self.mkdir(&ns, role, Ok(()));
        let dir = ns.join(child);
        self.mkdir(&dir, role, Ok(()));
        dir.join("x")
    }

    fn ready(role: Role) -> (Self, PathBuf) {
        let mut a = Self::blank("ready");
        let p = a.provision(role, "sub");
        (a, p)
    }

    fn uses(&mut self, g: &Grant, role: Role, bytes: &[u8]) {
        for _ in 0..2 {
            let _ = if role == Program {
                let digest = match bytes {
                    b"" => EMPTY_DIGEST,
                    b"abc" => DIGEST,
                    _ => panic!("no reference digest"),
                };
                self.replay(Success, Ok(digest.to_owned()), |v, r| {
                    v.verify_program(g, r)
                })
            } else {
                self.read(g, role, bytes)
            };
        }
    }

    fn installation(
        &mut self,
        p: &Path,
        role: Role,
        bytes: &[u8],
        observer: Option<&mut dyn FnMut(Phase)>,
    ) -> (Grant, Report, Report) {
        let mut w = Lane::new(C, None).unwrap();
        let mut r = Lane::new(R, None).unwrap();
        let mut phases = Vec::new();
        let observed = observer.is_some();
        let grant = if let Some(observe) = observer {
            self.vault.create_observed(
                ControlKey(()),
                p,
                role,
                bytes,
                (&mut w.writer(), &mut r.reader()),
                |phase| {
                    phases.push(phase);
                    observe(phase);
                },
            )
        } else {
            self.vault
                .create(p, role, bytes, &mut w.writer(), &mut r.reader())
        }
        .unwrap();
        self.latch(None);
        if observed {
            assert_eq!(phases, ORDER);
        }
        let (write, read) = reports(w, r, Both);
        regular(p, id(p), bytes, mode(role), 1);
        absent(&stage(p));
        (grant, write, read)
    }

    fn positive(
        &mut self,
        p: &Path,
        role: Role,
        bytes: &[u8],
        observer: Option<&mut dyn FnMut(Phase)>,
    ) -> (Grant, Report, Report) {
        let result = self.installation(p, role, bytes, observer);
        self.uses(&result.0, role, bytes);
        result
    }

    fn created(&mut self, p: &Path, role: Role) -> Grant {
        self.positive(p, role, ABC, None).0
    }

    fn refused(
        &mut self,
        p: &Path,
        role: Role,
        error: Reject,
        work: Work,
        phases: &[Phase],
        mut observe: impl FnMut(Phase),
    ) {
        let mut w = Lane::new(C, None).unwrap();
        let mut r = Lane::new(R, None).unwrap();
        let mut seen = Vec::new();
        let result = self.vault.create_observed(
            ControlKey(()),
            p,
            role,
            ABC,
            (&mut w.writer(), &mut r.reader()),
            |phase| {
                seen.push(phase);
                observe(phase);
            },
        );
        let _ = reports(w, r, work);
        assert_eq!(result.err(), Some(error));
        self.latch(Some(error));
        assert_eq!(seen, phases);
    }

    fn denied(&mut self, p: &Path, role: Role, error: Reject) {
        self.refused(p, role, error, Neither, &[], |_| {});
    }
}

pub(super) fn worker(label: &str) {
    let mut a = Case::blank(label);
    let p = a.provision(Ordinary, "new");
    drop(a.created(&p, Ordinary));
}

pub(super) fn use_faults() {
    for role in ROLES {
        let (mut twin, p) = Case::ready(role);
        let g = twin.created(&p, role);
        let baseline = twin.healthy(&g, role);
        let plan = baseline.sites[0].plan(ReadError, First).unwrap();
        let (mut a, p) = Case::ready(role);
        let g = a.created(&p, role);
        let original = id(&p);
        a.reject(&g, role, Stream(FAULT), Inject(&plan));
        regular(&p, original, ABC, mode(role), 1);
        a.uses(&g, role, ABC);
    }
}

pub(super) fn exclusive_grants() {
    let mut a = Case::blank("exclusive");
    let mut b = Case::blank("foreign");
    let grants = ROLES.map(|role| {
        let p = a.provision(role, "sub");
        let q = b.provision(role, "sub");
        (a.created(&p, role), b.created(&q, role))
    });
    for ((g, peer), role) in grants.iter().zip(ROLES) {
        b.reject(g, role, Foreign, Empty);
        b.uses(peer, role, ABC);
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
        let p = a.leaf(role);
        a.refuse(&p, role, Duplicate);
        a.denied(&p, role, Duplicate);
        moved_duplicate(&mut a, role);
        a.uses(g, role, ABC);
    }
    drop(grants);
    for role in ROLES {
        let p = a.leaf(role);
        a.refuse(&p, role, Duplicate);
        a.denied(&p, role, Duplicate);
        moved_duplicate(&mut a, role);
        for trusted_first in [true, false] {
            shared_directory(role, trusted_first);
        }
    }
}

fn moved_duplicate(a: &mut Case, role: Role) {
    let p = a.leaf(role);
    let original = id(&p);
    for other in ROLES.into_iter().filter(|r| *r != role) {
        let q = a.leaf(other).with_file_name("other");
        let mut undo = Restore::default();
        undo.rename(&p, &q);
        a.refuse(&q, other, Duplicate);
        regular(&q, original, ABC, mode(role), 1);
        absent(&p);
        drop(undo);
        regular(&p, original, ABC, mode(role), 1);
    }
}

fn shared_directory(role: Role, trusted_first: bool) {
    let (mut a, p) = Case::ready(role);
    let dir = p.parent().unwrap();
    let old = id(dir);
    let q = dir.join("trusted");
    let y = dir.join("y");
    let z = dir.join("z");
    install(&q, ABC, mode(role));
    let ns = dir.parent().unwrap();
    let pins = [id(ns), old];
    assert_eq!(pins.map(matching_descriptors), [1, 1]);
    let (g, t) = if trusted_first {
        let t = a.register(&q, role);
        (a.created(&p, role), t)
    } else {
        (a.created(&p, role), a.register(&q, role))
    };
    assert_eq!(
        pins.map(matching_descriptors),
        [1, 1],
        "shared directory pins"
    );
    let original = id(&p);
    let sibling = id(&q);
    // Only the walked prefix matters, not the liveness of a sibling.
    let mut undo = Restore::default();
    let saved = undo.aside(&q);
    a.mkdir(&dir.join("fresh"), role, Ok(()));
    absent(&q);
    regular(&saved, sibling, ABC, mode(role), 1);
    regular(&p, original, ABC, mode(role), 1);
    directory(dir, old, 0o700);
    drop(undo);
    regular(&q, sibling, ABC, mode(role), 1);
    a.uses(&t, role, ABC);

    let mut undo = Restore::default();
    let saved = undo.aside(dir);
    undo.directory(dir);
    chmod(dir, 0o700);
    let replacement = id(dir);
    undo.rename(&saved.join("x"), &p);
    undo.file(&z, ABC, mode(role));
    let fresh = id(&z);
    a.reject(&g, role, Replaced, Empty);
    a.reject(&t, role, Replaced, Empty);
    a.denied(&y, role, Replaced);
    a.refuse(&z, role, Replaced);
    absent(&y);
    absent(&stage(&y));
    regular(&p, original, ABC, mode(role), 1);
    regular(&z, fresh, ABC, mode(role), 1);
    regular(&saved.join("trusted"), sibling, ABC, mode(role), 1);
    directory(dir, replacement, 0o700);
    directory(&saved, old, 0o700);
    drop(undo);
    a.uses(&g, role, ABC);
    a.uses(&t, role, ABC);
    drop(a.created(&y, role));
    install(&z, ABC, mode(role));
    let g = a.register(&z, role);
    a.uses(&g, role, ABC);

    // Creation requires a private chain; trusted registration and use do not.
    for (name, bits) in [("wide", 0o755), ("sticky", 0o1700)] {
        let leaf = dir.join(name);
        install(&leaf, ABC, mode(role));
        let trusted = id(&leaf);
        let mut undo = Restore::default();
        undo.permissions(dir, bits);
        let g = a.register(&leaf, role);
        a.uses(&g, role, ABC);
        assert_eq!(pins.map(matching_descriptors), [1, 1]);
        directory(dir, old, bits);
        regular(&leaf, trusted, ABC, mode(role), 1);
        drop(undo);
        directory(dir, old, 0o700);
        a.uses(&g, role, ABC);
    }
}

#[test]
fn directories_are_explicit_and_pinned() {
    for role in ROLES {
        let mut a = Case::blank("directories");
        let b = Case::new();
        let ns = a.paths().root.join(namespace(role));
        let dir = ns.join("sub");
        let raw = dir.join(OsStr::from_bytes(RAW));
        for p in [&ns, &dir, &raw] {
            let mut observed = None;
            a.mkdir_at(p, role, Ok(()), &[Vacant, Directory], |phase| match phase {
                Vacant => absent(p),
                Directory => observed = Some(id(p)),
                _ => panic!("file phase"),
            });
            directory(p, observed.unwrap(), 0o700);
            a.mkdir(p, role, Err(Duplicate));
        }
        let old = id(&dir);
        let p = dir.join("x");
        let y = dir.join("y");
        let mut undo = Restore::default();
        let saved = undo.aside(&dir);
        undo.directory(&dir);
        chmod(&dir, 0o700);
        let other = id(&dir);
        assert_ne!(old, other);
        undo.file(&p, ABC, mode(role));
        let peer = id(&p);
        for bits in [0o700, 0o755] {
            chmod(&dir, bits);
            a.mkdir(&dir, role, Err(Replaced));
            a.mkdir(&y, role, Err(Replaced));
            a.denied(&y, role, Replaced);
            a.refuse(&p, role, Replaced);
            regular(&p, peer, ABC, mode(role), 1);
            directory(&saved, old, 0o700);
            directory(&dir, other, bits);
            absent(&y);
            absent(&stage(&p));
        }
        drop(undo);
        let mut undo = Restore::default();
        let saved = undo.aside(&dir);
        undo.file(&dir, ABC, mode(role));
        let file = id(&dir);
        a.refuse(&dir, role, Replaced);
        a.mkdir(&y, role, Err(NotDirectory));
        regular(&dir, file, ABC, mode(role), 1);
        directory(&saved, old, 0o700);
        drop(undo);
        let outer = id(&ns);
        for (parent, bits) in [(&dir, 0o755), (&dir, 0o1700), (&ns, 0o755)] {
            let mut undo = Restore::default();
            undo.permissions(parent, bits);
            a.denied(&p, role, Mode);
            a.mkdir(parent, role, Err(Duplicate));
            a.mkdir(&y, role, Err(Mode));
            directory(&ns, outer, if parent == &ns { bits } else { 0o700 });
            directory(&dir, old, if parent == &dir { bits } else { 0o700 });
            absent(&p);
            absent(&y);
            absent(&stage(&p));
            drop(undo);
        }
        let intermediate = ns.join("other");
        let child = intermediate.join("child");
        a.mkdir(&child, role, Err(Missing));
        let mut undo = Restore::default();
        undo.link(&b.paths().root, &intermediate);
        a.mkdir(&child, role, Err(Symlink));
        a.denied(&child, role, Symlink);
        absent(&b.paths().root.join("child"));
        absent(&b.paths().root.join(".u41-part"));
        drop(undo);
        fs::create_dir(&intermediate).unwrap();
        chmod(&intermediate, 0o700);
        let unbound = id(&intermediate);
        a.mkdir(&child, role, Err(Unbound));
        a.denied(&child, role, Unbound);
        let trusted = intermediate.join("trusted");
        install(&trusted, ABC, mode(role));
        let trusted_id = id(&trusted);
        let g = a.register(&trusted, role);
        a.mkdir(&child, role, Err(Unbound));
        a.denied(&child, role, Unbound);
        a.mkdir(&intermediate, role, Err(Duplicate));
        directory(&intermediate, unbound, 0o700);
        absent(&child);
        absent(&stage(&child));
        a.uses(&g, role, ABC);
        // A registration-only prefix has identity, not creation authority.
        let mut undo = Restore::default();
        let saved = undo.aside(&intermediate);
        undo.directory(&intermediate);
        chmod(&intermediate, 0o700);
        let replacement = id(&intermediate);
        assert_ne!(replacement, unbound);
        a.mkdir(&child, role, Err(Replaced));
        a.denied(&child, role, Replaced);
        a.reject(&g, role, Replaced, Empty);
        directory(&intermediate, replacement, 0o700);
        directory(&saved, unbound, 0o700);
        regular(&saved.join("trusted"), trusted_id, ABC, mode(role), 1);
        absent(&child);
        absent(&stage(&child));
        drop(undo);
        a.uses(&g, role, ABC);
        for window in [Vacant, Directory] {
            let dest = dir.join(format!("{window:?}"));
            let mut undo = Restore::default();
            let mut replacement = None;
            let mut original = None;
            let error = if window == Vacant { Occupied } else { Replaced };
            let phases = if window == Vacant {
                &[Vacant][..]
            } else {
                &[Vacant, Directory][..]
            };
            a.mkdir_at(&dest, role, Err(error), phases, |phase| {
                if phase == window {
                    if phase == Directory {
                        let m = fs::symlink_metadata(&dest).unwrap();
                        original = Some((id(&dest), m.mode() & 0o7777, undo.aside(&dest)));
                    }
                    undo.directory(&dest);
                    chmod(&dest, 0o755);
                    replacement = Some(id(&dest));
                }
            });
            directory(&dest, replacement.unwrap(), 0o755);
            if let Some((identity, bits, saved)) = &original {
                directory(saved, *identity, *bits);
            }
            drop(undo);
            if let Some((identity, bits, _)) = original {
                a.mkdir(&dest.join("x"), role, Err(Unbound));
                directory(&dest, identity, bits);
                fs::remove_dir(&dest).unwrap();
            }
            a.mkdir(&dest, role, Ok(()));
        }
        let mut undo = Restore::default();
        undo.append(a.paths());
        a.mkdir(Path::new("bad"), role, Err(Claim));
        drop(undo);
        a.mkdir(Path::new("bad"), role, Err(Syntax));
        a.mkdir(&y, role, Ok(()));
        drop(a.created(&p, role));
        directory(&dir, old, 0o700);

        // A registered leaf replaced by a directory is not a new, unbound prefix.
        let leaf = y.join("registered");
        install(&leaf, ABC, mode(role));
        let original = id(&leaf);
        let g = a.register(&leaf, role);
        let mut undo = Restore::default();
        let saved = undo.aside(&leaf);
        undo.directory(&leaf);
        chmod(&leaf, 0o700);
        let replacement = id(&leaf);
        let child = leaf.join("child");
        a.mkdir_at(&child, role, Err(Replaced), &[], |_| {});
        a.denied(&child, role, Replaced);
        absent(&child);
        absent(&stage(&child));
        directory(&leaf, replacement, 0o700);
        regular(&saved, original, ABC, mode(role), 1);
        drop(undo);
        regular(&leaf, original, ABC, mode(role), 1);
        a.uses(&g, role, ABC);
    }
}

fn flags(fd: &OsStr) -> u64 {
    let text = fs::read_to_string(Path::new("/proc/self/fdinfo").join(fd)).unwrap();
    let mut fields = text.lines().filter_map(|line| line.strip_prefix("flags:"));
    let result = u64::from_str_radix(fields.next().unwrap().trim(), 8).unwrap();
    assert_eq!(fields.next(), None);
    result
}

fn references(root: &Path) -> (u64, u64) {
    let scratch = root.join("reference");
    let w = OpenOptions::new()
        .write(true)
        .create_new(true)
        .nofollow(true)
        .nonblocking(true)
        .open(&scratch)
        .unwrap();
    let r = OpenOptions::new()
        .read(true)
        .nofollow(true)
        .nonblocking(true)
        .open(&scratch)
        .unwrap();
    let values = (
        flags(OsStr::new(&w.as_raw_fd().to_string())),
        flags(OsStr::new(&r.as_raw_fd().to_string())),
    );
    assert_ne!(values.0, values.1);
    values
}

fn descriptor(identity: Id, expected: u64) -> RawFd {
    let mut fds = Vec::new();
    for entry in fs::read_dir("/proc/self/fd").unwrap() {
        let entry = entry.unwrap();
        match fs::metadata(entry.path()) {
            Ok(m) if (m.dev(), m.ino()) == identity => fds.push(entry.file_name()),
            Ok(_) => (),
            Err(e) => assert_eq!(e.kind(), ErrorKind::NotFound),
        }
    }
    assert_eq!(fds.len(), 1, "matching descriptors");
    assert_eq!(flags(&fds[0]), expected);
    fds[0].to_str().unwrap().parse().unwrap()
}

// A control-only edit through a distinct, checked operation, never the vault's writer.
fn edit(p: &Path, identity: Id, bytes: &[u8], bits: u32) {
    assert_eq!(id(p), identity);
    let mut undo = Restore::default();
    if bits != 0o600 {
        undo.permissions(p, 0o600);
    }
    let mut file = OpenOptions::new()
        .write(true)
        .nofollow(true)
        .open(p)
        .unwrap();
    let m = file.metadata().unwrap();
    assert_eq!((m.dev(), m.ino()), identity);
    let mut lane = Lane::new(C, None).unwrap();
    assert_eq!(lane.writer().write(&mut file, bytes), Ok(()));
    drop(file);
    let _ = single(lane, Kind::Write, &[(1, None, Ok(()))], Ok(()));
    drop(undo);
    regular(p, identity, bytes, bits, 1);
}

fn alter(undo: &mut Restore, p: &Path, identity: Id, bytes: &[u8], bits: u32) {
    regular(p, identity, ABC, bits, 1);
    let path = p.to_owned();
    let longer = bytes.len() > ABC.len();
    undo.0
        .push(Box::new(move || match fs::symlink_metadata(&path) {
            Ok(m) => {
                assert_eq!((m.dev(), m.ino()), identity);
                if longer {
                    OpenOptions::new()
                        .write(true)
                        .open(&path)
                        .unwrap()
                        .set_len(3)
                        .unwrap();
                }
                edit(&path, identity, ABC, bits);
            }
            Err(e) => assert_eq!(e.kind(), ErrorKind::NotFound),
        }));
    edit(p, identity, bytes, bits);
}

fn publication(role: Role, leaf: &OsStr, bytes: &[u8], observed: bool) {
    let (mut a, x) = Case::ready(role);
    let p = x.with_file_name(leaf);
    let part = stage(&p);
    let (write, read) = references(&a.paths().root);
    let mut original = None;
    // A changed number disproves continuity. Reuse of a closed descriptor
    // can hide a reopen, so retain the structural pin-provenance checks too.
    let mut read_fd = None;
    let mut observe = |phase| match phase {
        Vacant => {
            absent(&p);
            absent(&part);
        }
        Staged | Written | Sealed | Checked => {
            absent(&p);
            if phase == Staged {
                original = Some(id(&part));
            }
            let identity = original.unwrap();
            let writing = matches!(phase, Staged | Written);
            regular(
                &part,
                identity,
                if phase == Staged { b"" } else { bytes },
                if writing { 0o600 } else { mode(role) },
                1,
            );
            let fd = descriptor(identity, if writing { write } else { read });
            if phase == Sealed {
                read_fd = Some(fd);
            } else if phase == Checked {
                assert_eq!(fd, read_fd.unwrap(), "read pin at Checked");
            }
        }
        Published => {
            assert_eq!(id(&p), original.unwrap(), "Published identity");
            absent(&part);
            regular(&p, original.unwrap(), bytes, mode(role), 1);
            assert_eq!(
                descriptor(original.unwrap(), read),
                read_fd.unwrap(),
                "read pin at Published"
            );
        }
        Directory => panic!("directory phase"),
    };
    let (g, _, _) = a.installation(
        &p,
        role,
        bytes,
        if observed { Some(&mut observe) } else { None },
    );
    let identity = if observed { original.unwrap() } else { id(&p) };
    regular(&p, identity, bytes, mode(role), 1);
    let fd = descriptor(identity, read);
    if observed {
        assert_eq!(fd, read_fd.unwrap(), "read pin after return");
    }
    assert_eq!(
        fs::read_dir(p.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect::<Vec<_>>(),
        [leaf]
    );
    a.uses(&g, role, bytes);
    if role == Program && bytes == ABC {
        let mut undo = Restore::default();
        alter(&mut undo, &p, identity, b"abd", 0o500);
        a.reject(&g, role, Content, Success);
        regular(&p, identity, b"abd", 0o500, 1);
        drop(undo);
        a.uses(&g, role, ABC);
    }
}

#[test]
fn publishes_only_the_checked_inode() {
    for role in ROLES {
        for observed in [true, false] {
            for bytes in [ABC, b""] {
                publication(role, OsStr::new("x"), bytes, observed);
            }
            if role != Program {
                publication(role, OsStr::new("x"), P, observed);
            }
            for leaf in [OsStr::from_bytes(RAW), OsStr::new(".u41-part")] {
                publication(role, leaf, ABC, observed);
            }
        }
    }
    structural_effect_routes();
}

fn spellings() {
    let mut a = Case::blank("spelling");
    let b = Case::new();
    let (paths, outside) = invalid_paths(&a, &b);
    let mut undo = Restore::default();
    undo.append(a.paths());
    a.denied(&paths[0], Ordinary, Claim);
    drop(undo);
    for p in paths {
        a.denied(&p, Ordinary, Syntax);
        a.mkdir(&p, Ordinary, Err(Syntax));
    }
    for p in outside {
        a.denied(&p, Ordinary, Outside);
        a.mkdir(&p, Ordinary, Err(Outside));
    }
    for role in ROLES {
        for other in ROLES.into_iter().filter(|r| *r != role) {
            a.denied(&a.leaf(other), role, Reject::Role);
            a.mkdir(&a.leaf(other), role, Err(Reject::Role));
        }
        let p = a.paths().root.join("other/x");
        a.denied(&p, role, Reject::Role);
        a.mkdir(&p, role, Err(Reject::Role));
        a.denied(&a.paths().root.join(namespace(role)), role, Reject::Role);
    }
    assert_eq!(fs::read_dir(&a.paths().root).unwrap().count(), 0);
}

#[derive(Clone, Copy)]
enum Conflict {
    File,
    Dir,
    Dangling,
    Target,
    Hard(bool, Role),
}

fn peer(a: &Case, b: &Case, role: Role, foreign: bool, other: Role) -> PathBuf {
    let owner = if foreign { b } else { a };
    let p = owner.leaf(other).with_file_name("peer");
    if foreign || role != other {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
    }
    install(&p, XYZ, mode(other));
    p
}

fn collision(role: Role, conflict: Conflict, at_stage: bool, late: bool) {
    let (mut a, p) = Case::ready(role);
    let b = Case::blank("conflict");
    let (foreign, other) = match conflict {
        Conflict::Hard(f, r) => (f, r),
        _ => (true, role),
    };
    let q = peer(&a, &b, role, foreign, other);
    let qid = id(&q);
    let part = stage(&p);
    let (dest, free) = if at_stage { (&part, &p) } else { (&p, &part) };
    let dangling = b.paths().root.join("absent");
    let mut undo = Restore::default();
    let mut before = None;
    let mut insert = || {
        match conflict {
            Conflict::File => undo.file(dest, XYZ, 0o600),
            Conflict::Dir => {
                undo.directory(dest);
                chmod(dest, 0o755);
            }
            Conflict::Dangling => undo.link(&dangling, dest),
            Conflict::Target => undo.link(&q, dest),
            Conflict::Hard(..) => undo.hard_link(&q, dest),
        }
        before = Some(id(dest));
    };
    if late {
        a.refused(&p, role, Occupied, Neither, &[Vacant], |phase| {
            assert_eq!(phase, Vacant);
            insert();
        });
    } else {
        insert();
        a.denied(&p, role, Occupied);
    }
    absent(free);
    let identity = before.unwrap();
    assert_eq!(id(dest), identity);
    let links = match conflict {
        Conflict::File => {
            regular(dest, identity, XYZ, 0o600, 1);
            1
        }
        Conflict::Dir => {
            directory(dest, identity, 0o755);
            1
        }
        Conflict::Dangling | Conflict::Target => {
            link(
                dest,
                if matches!(conflict, Conflict::Target) {
                    &q
                } else {
                    &dangling
                },
            );
            absent(&dangling);
            1
        }
        Conflict::Hard(..) => {
            regular(dest, qid, XYZ, mode(other), 2);
            2
        }
    };
    regular(&q, qid, XYZ, mode(other), links);
    drop(undo);
    absent(dest);
    regular(&q, qid, XYZ, mode(other), 1);
    drop(a.positive(&p, role, ABC, Some(&mut |_| {})));
}

fn link(path: &Path, target: &Path) {
    let m = fs::symlink_metadata(path).unwrap();
    assert!(m.is_symlink());
    assert_eq!(m.nlink(), 1);
    assert_eq!(m.mode() & 0o7777, 0o777);
    assert_eq!(fs::read_link(path).unwrap(), target);
}

fn prior_binding(role: Role, fixed: bool) {
    let (mut a, p) = Case::ready(role);
    let bound = if fixed { stage(&p) } else { p.clone() };
    if fixed {
        drop(a.created(&bound, role));
    } else {
        install(&bound, ABC, mode(role));
        let g = a.register(&bound, role);
        a.uses(&g, role, ABC);
    }
    let original = id(&bound);
    a.denied(&p, role, Duplicate);
    // Vacancy compares identity and type, not the bound leaf's current mode.
    let mut undo = Restore::default();
    undo.permissions(&bound, 0o400);
    a.denied(&p, role, Duplicate);
    a.mkdir_at(&bound, role, Err(Duplicate), &[], |_| {});
    regular(&bound, original, ABC, 0o400, 1);
    if fixed {
        absent(&p);
    }
    absent(&stage(&bound));
    drop(undo);
    regular(&bound, original, ABC, mode(role), 1);

    let mut undo = Restore::default();
    let saved = undo.aside(&bound);
    a.denied(&p, role, Missing);
    absent(&bound);
    undo.file(&bound, XYZ, mode(role));
    let other = id(&bound);
    a.denied(&p, role, Replaced);
    regular(&bound, other, XYZ, mode(role), 1);
    regular(&saved, original, ABC, mode(role), 1);
    drop(undo);
    a.denied(&p, role, Duplicate);
    regular(&bound, original, ABC, mode(role), 1);
    if fixed {
        absent(&p);
        absent(&stage(&bound));
    } else {
        absent(&stage(&p));
    }
    // A fixed stage binding survives unlink and grant drop: only a fresh twin is vacant.
    let (mut twin, p) = Case::ready(role);
    drop(twin.positive(&p, role, ABC, Some(&mut |_| {})));
}

fn long_leaf() {
    let (mut a, p) = Case::ready(Ordinary);
    let long = p.with_file_name("x".repeat(256));
    let kind = fs::symlink_metadata(&long).unwrap_err().kind();
    assert_eq!(
        kind,
        ErrorKind::InvalidFilename,
        "prerequisite: 256-byte leaf exceeds NAME_MAX"
    );
    a.denied(&long, Ordinary, Io(kind));
    a.mkdir(&long, Ordinary, Err(Io(kind)));
    assert_eq!(fs::symlink_metadata(&long).unwrap_err().kind(), kind);
    absent(&stage(&long));
    drop(a.created(&p.with_file_name("x".repeat(255)), Ordinary));
}

// Isolated host replay only: run this binary under `ulimit -Sn 256` with
// U41_NOFILE_PROBE=1 and --test-threads=1. Never change a process limit
// here or consume descriptors concurrently with another harness test.
fn exclusive_open_error() {
    if std::env::var_os("U41_NOFILE_PROBE").as_deref() != Some(OsStr::new("1")) {
        eprintln!(
            "descriptor-exhaustion probe not run: use U41_NOFILE_PROBE=1 and --test-threads=1 \
             with a lowered soft descriptor limit (ulimit -Sn 256)"
        );
        return;
    }
    assert!(std::env::args_os().any(|arg| arg == "--test-threads=1"));
    let (mut a, p) = Case::ready(Ordinary);
    let mut held = Vec::new();
    let exhaust = |held: &mut Vec<File>| {
        for _ in 0..=256 {
            match File::open(p.parent().unwrap()) {
                Ok(file) => held.push(file),
                Err(e) => return e.kind(),
            }
        }
        panic!("prerequisite: isolated low descriptor limit");
    };
    let kind = exhaust(&mut held);
    held.clear();
    // TooManyOpenFiles is not a stable variant to name on this toolchain.
    assert_eq!(format!("{kind:?}"), "TooManyOpenFiles");
    a.refused(&p, Ordinary, Io(kind), Neither, &[Vacant], |phase| {
        assert_eq!(phase, Vacant);
        assert_eq!(exhaust(&mut held), kind);
    });
    drop(held);
    absent(&p);
    absent(&stage(&p));
    drop(a.created(&p, Ordinary));
}

#[test]
fn vacancy_is_not_authority_to_replace() {
    spellings();
    long_leaf();
    exclusive_open_error();
    for role in ROLES {
        for late in [true, false] {
            for at_stage in [true, false] {
                for conflict in [
                    Conflict::File,
                    Conflict::Dir,
                    Conflict::Dangling,
                    Conflict::Target,
                ] {
                    collision(role, conflict, at_stage, late);
                }
                for other in ROLES {
                    for foreign in [false, true] {
                        collision(role, Conflict::Hard(foreign, other), at_stage, late);
                    }
                }
            }
        }
        for fixed in [true, false] {
            prior_binding(role, fixed);
        }
        let (mut a, p) = Case::ready(role);
        let b = Case::new();
        let mut undo = Restore::default();
        let sub = p.parent().unwrap();
        let new = sub.join("new");
        undo.directory(&new);
        chmod(&new, 0o700);
        a.denied(&new.join("x"), role, Unbound);
        absent(&new.join(".u41-part"));
        let alias = sub.join("alias");
        undo.link(&b.paths().root, &alias);
        a.denied(&alias.join("x"), role, Symlink);
        absent(&b.paths().root.join(".u41-part"));
    }
}

// A destructive mutant can lose this expendable peer. Never reverse-rename
// a missing (or different) entry, including on unwind. The original has its
// own undo, and the assertion below observes loss *before* either undo.
fn expendable(undo: &mut Restore, from: &Path, to: &Path) {
    let (from, to, identity) = (from.to_owned(), to.to_owned(), id(from));
    fs::rename(&from, &to).unwrap();
    undo.0
        .push(Box::new(move || match fs::symlink_metadata(&to) {
            Ok(m) if (m.dev(), m.ino()) == identity => fs::rename(to, from).unwrap(),
            Ok(_) => assert!(thread::panicking(), "different peer"),
            Err(e) => {
                assert_eq!(e.kind(), ErrorKind::NotFound);
                assert!(thread::panicking(), "lost peer");
            }
        }));
}

#[derive(Clone, Copy, Debug)]
enum Change {
    Swap(bool, Role),
    Link(bool, Role),
    Alias,
    Permissions,
    Gone,
    Marker,
    Parent(bool),
    ParentLink,
    ParentMode,
    Competitor,
    FinalLink,
}

fn interruption(role: Role, window: Phase, change: Change) {
    use Change::*;
    let (mut a, p) = Case::ready(role);
    let b = Case::blank("other");
    let part = stage(&p);
    let dir = p.parent().unwrap();
    let parent_id = id(dir);
    let (foreign, other) = match change {
        Swap(f, r) | Link(f, r) => (f, r),
        _ => (true, role),
    };
    let q = peer(&a, &b, role, foreign, other);
    let peer_id = id(&q);
    let peer_pin = File::open(&q).unwrap();
    let peer_bits = mode(other);
    let remote = q.parent().unwrap();
    let bytes = if window == Staged {
        b"".as_slice()
    } else {
        ABC
    };
    let bits = if matches!(window, Staged | Written) {
        0o600
    } else {
        mode(role)
    };
    let error = match change {
        Swap(..) | Parent(_) => Replaced,
        Link(..) | ParentLink => Symlink,
        Alias => Linked,
        Permissions | ParentMode => Mode,
        Gone => Missing,
        Marker => Claim,
        Competitor | FinalLink => Occupied,
    };
    let work = match window {
        Staged => Neither,
        Checked => Both,
        Written | Sealed => Output,
        _ => unreachable!(),
    };
    let mut undo = Restore::default();
    let mut original = None;
    let mut replacement = None;
    let mut location = part.clone();
    let mut w = Lane::new(C, None).unwrap();
    let mut r = Lane::new(R, None).unwrap();
    let mut seen = Vec::new();
    let paths = &a.cleanup.0;
    let result = a.vault.create_observed(
        ControlKey(()),
        &p,
        role,
        ABC,
        (&mut w.writer(), &mut r.reader()),
        |phase| {
            seen.push(phase);
            if phase != window {
                return;
            }
            absent(&p);
            let identity = id(&part);
            regular(&part, identity, bytes, bits, 1);
            original = Some((identity, File::open(&part).unwrap()));
            match change {
                Swap(..) | Link(..) | Gone => {
                    location = undo.aside(&part);
                    match change {
                        Swap(..) => expendable(&mut undo, &q, &part),
                        Link(..) => {
                            undo.link(&q, &part);
                            replacement = Some(id(&part));
                        }
                        _ => (),
                    }
                }
                Alias => undo.alias(&part),
                Permissions => chmod(&part, 0o400),
                Marker => undo.append(paths),
                Parent(_) | ParentLink => {
                    let saved = undo.aside(dir);
                    location = saved.join(".u41-part");
                    if matches!(change, ParentLink) {
                        undo.link(remote, dir);
                    } else {
                        undo.directory(dir);
                        chmod(dir, 0o700);
                        if matches!(change, Parent(true)) {
                            undo.rename(&location, &part);
                            location = part.clone();
                        }
                    }
                    replacement = Some(id(dir));
                }
                ParentMode => undo.permissions(dir, 0o755),
                Competitor => expendable(&mut undo, &q, &p),
                FinalLink => {
                    undo.link(&q, &p);
                    replacement = Some(id(&p));
                }
            }
        },
    );
    let _ = reports(w, r, work);
    let (original_id, pin) = original.unwrap();
    let peer_path = match change {
        Swap(..) => &part,
        Competitor => &p,
        _ => &q,
    };
    let name = fs::symlink_metadata(peer_path)
        .map(|m| (m.dev(), m.ino()))
        .map_err(|e| e.kind());
    let links = peer_pin.metadata().unwrap().nlink();
    assert_eq!(
        (name, links),
        (Ok(peer_id), 1),
        "{change:?}: peer identity and held links, expected xyz; refusal {:?} vs {error:?}",
        result.as_ref().err()
    );
    regular(peer_path, peer_id, XYZ, peer_bits, 1);
    held(&peer_pin, peer_id, XYZ, peer_bits, 1);
    if matches!(change, Swap(..) | Competitor) {
        absent(&q);
    }
    assert_eq!(result.err(), Some(error));
    a.latch(Some(error));
    assert_eq!(seen, through(window));
    assert_eq!(matching_descriptors(original_id), 1);
    let cleaned = matches!(change, Competitor | FinalLink | Permissions);
    let links = if cleaned {
        0
    } else if matches!(change, Alias) {
        2
    } else {
        1
    };
    let original_bits = if matches!(change, Permissions) {
        0o400
    } else {
        bits
    };
    held(&pin, original_id, bytes, original_bits, links);
    if cleaned {
        absent(&part);
    } else {
        regular(&location, original_id, bytes, bits, links);
    }
    if !matches!(change, Competitor | FinalLink) {
        absent(&p);
    }
    match change {
        Link(..) => {
            link(&part, &q);
            assert_eq!(id(&part), replacement.unwrap());
        }
        FinalLink => {
            link(&p, &q);
            assert_eq!(id(&p), replacement.unwrap());
        }
        Alias => regular(&dir.join("alias"), original_id, bytes, bits, 2),
        Gone => absent(&part),
        Parent(back) => {
            directory(dir, replacement.unwrap(), 0o700);
            directory(&dir.with_file_name("saved"), parent_id, 0o700);
            absent(&dir.with_file_name("saved").join("x"));
            if !back {
                absent(&part);
            }
        }
        ParentLink => {
            link(dir, remote);
            assert_eq!(id(dir), replacement.unwrap());
            directory(&dir.with_file_name("saved"), parent_id, 0o700);
            absent(&dir.with_file_name("saved").join("x"));
            absent(&remote.join(".u41-part"));
        }
        ParentMode => directory(dir, parent_id, 0o755),
        Marker => appended(a.paths()),
        _ => (),
    }
    drop(undo);
    regular(&q, peer_id, XYZ, peer_bits, 1);
    directory(dir, parent_id, 0o700);
    if !cleaned {
        regular(&part, original_id, bytes, bits, 1);
        fs::remove_file(&part).unwrap();
    }
    absent(&part);
    absent(&p);
    drop(a.positive(&p, role, ABC, Some(&mut |_| {})));
}

fn appended(paths: &Paths) {
    assert_eq!(
        fs::read(&paths.marker).unwrap(),
        [paths.token.as_slice(), b"!"].concat()
    );
}

#[test]
fn revalidates_before_write_and_rename() {
    use Change::*;
    for role in ROLES {
        for window in [Staged, Checked] {
            for change in [
                Alias,
                Permissions,
                Gone,
                Marker,
                Parent(false),
                Parent(true),
                ParentLink,
                ParentMode,
                Competitor,
                FinalLink,
            ] {
                interruption(role, window, change);
            }
            for other in ROLES {
                for foreign in [false, true] {
                    interruption(role, window, Swap(foreign, other));
                    interruption(role, window, Link(foreign, other));
                }
            }
        }
    }
    interruption(Program, Written, Swap(false, Ordinary));
    interruption(Program, Sealed, Marker);
}

fn changed_bytes(data: &[u8], marker: bool, error: Reject, work: Work, last: Phase) {
    let (mut a, p) = Case::ready(Ordinary);
    let part = stage(&p);
    let mut undo = Restore::default();
    let mut original = None;
    let mut w = Lane::new(C, None).unwrap();
    let mut r = Lane::new(R, None).unwrap();
    let mut seen = Vec::new();
    let result = a.vault.create_observed(
        ControlKey(()),
        &p,
        Ordinary,
        ABC,
        (&mut w.writer(), &mut r.reader()),
        |phase| {
            seen.push(phase);
            if phase == Sealed {
                let identity = id(&part);
                original = Some((identity, File::open(&part).unwrap()));
                alter(&mut undo, &part, identity, data, 0o600);
            }
            if marker && phase == Checked {
                undo.append(&a.cleanup.0);
            }
        },
    );
    assert_eq!(result.err(), Some(error));
    a.latch(Some(error));
    let _ = reports(w, r, work);
    assert_eq!(seen, through(last));
    absent(&p);
    let (identity, pin) = original.unwrap();
    assert_eq!(matching_descriptors(identity), 1);
    held(&pin, identity, data, 0o600, u64::from(marker));
    if marker {
        appended(a.paths());
        regular(&part, identity, data, 0o600, 1);
    } else {
        absent(&part);
    }
    drop(undo);
    if marker {
        regular(&part, identity, ABC, 0o600, 1);
        fs::remove_file(&part).unwrap();
    }
    drop(a.positive(&p, Ordinary, ABC, Some(&mut |_| {})));
}

fn after_publication(role: Role, error: Reject) {
    let (mut a, p) = Case::ready(role);
    let part = stage(&p);
    let mut original = None;
    let mut replacement = None;
    let mut location = p.clone();
    let mut undo = Restore::default();
    let mut w = Lane::new(C, None).unwrap();
    let mut r = Lane::new(R, None).unwrap();
    let mut seen = Vec::new();
    let result = a.vault.create_observed(
        ControlKey(()),
        &p,
        role,
        ABC,
        (&mut w.writer(), &mut r.reader()),
        |phase| {
            seen.push(phase);
            if phase == Checked {
                original = Some((id(&part), File::open(&part).unwrap()));
            }
            if phase == Published {
                absent(&part);
                regular(&p, original.as_ref().unwrap().0, ABC, mode(role), 1);
                match error {
                    Replaced => {
                        location = undo.aside(&p);
                        undo.file(&p, ABC, mode(role));
                        replacement = Some(id(&p));
                    }
                    Linked => undo.alias(&p),
                    Mode => undo.permissions(&p, 0o400),
                    Claim => undo.append(&a.cleanup.0),
                    _ => unreachable!(),
                }
            }
        },
    );
    assert_eq!(result.err(), Some(error));
    a.latch(Some(error));
    assert_eq!(seen, ORDER);
    let _ = reports(w, r, Both);
    absent(&part);
    let (identity, pin) = original.unwrap();
    assert_eq!(matching_descriptors(identity), 1);
    let bits = if error == Mode { 0o400 } else { mode(role) };
    let links = if error == Linked { 2 } else { 1 };
    held(&pin, identity, ABC, bits, links);
    regular(&location, identity, ABC, bits, links);
    match error {
        Replaced => {
            assert_ne!(identity, replacement.unwrap());
            regular(&p, replacement.unwrap(), ABC, bits, 1);
        }
        Linked => regular(&p.with_file_name("alias"), identity, ABC, bits, 2),
        Claim => appended(a.paths()),
        _ => (),
    }
    drop(undo);
    regular(&p, identity, ABC, mode(role), 1);
    let g = a.register(&p, role);
    a.uses(&g, role, ABC);
    let (mut twin, p) = Case::ready(role);
    drop(twin.positive(&p, role, ABC, Some(&mut |_| {})));
}

#[test]
fn readback_and_postpublication_are_gates() {
    changed_bytes(b"abd", false, Content, Both, Checked);
    changed_bytes(b"abcd", false, Stream(LONG), Long, Sealed);
    changed_bytes(b"abd", true, Claim, Both, Checked);
    for role in ROLES {
        for error in [Replaced, Linked, Mode, Claim] {
            after_publication(role, error);
        }
    }
}

struct Selection<'a> {
    role: Role,
    bytes: &'a [u8],
    fault: Fault,
    frequency: Frequency,
    plan: &'a [u8],
}

impl Selection<'_> {
    fn lanes(&self) -> (Lane, Lane) {
        let reading = self.fault == ReadError;
        (
            Lane::new(C, (!reading).then_some(self.plan)).unwrap(),
            Lane::new(R, reading.then_some(self.plan)).unwrap(),
        )
    }

    fn finish(&self, w: Lane, r: Lane, attempts: u64) {
        for (lane, scope, kind) in [(w, C, Kind::Write), (r, R, Kind::Read)] {
            let s = site(scope, 1, kind);
            let mut events = Vec::new();
            let mut outcome = Ok(());
            for attempt in 1..=attempts {
                let selected = attempt == 1 || self.frequency == Every;
                if selected && kind == Kind::Read && self.fault != ReadError {
                    continue;
                }
                let delivered = (selected && (kind == Kind::Read) == (self.fault == ReadError))
                    .then_some(self.fault);
                let result = if delivered.is_some() {
                    Err(FAULT)
                } else {
                    Ok(())
                };
                outcome = outcome.and(result);
                events.push(event(&s, events.len() as u64 + 1, delivered, result));
            }
            let sites = if events.is_empty() { vec![] } else { vec![s] };
            let _ = check(lane.finish(), &sites, &events, outcome);
        }
    }

    fn public(&self) {
        let (mut a, p) = Case::ready(self.role);
        let (mut w, mut r) = self.lanes();
        let result = a
            .vault
            .create(&p, self.role, self.bytes, &mut w.writer(), &mut r.reader());
        self.finish(w, r, 1);
        assert_eq!(result.err(), Some(Stream(FAULT)));
        a.latch(Some(Stream(FAULT)));
        absent(&p);
        absent(&stage(&p));
    }

    fn observed(&self, marker: bool) {
        let (mut a, p) = Case::ready(self.role);
        let part = stage(&p);
        let (mut w, mut r) = self.lanes();
        let mut undo = Restore::default();
        let attempts = if marker { 1 } else { 2 };
        let mut success = None;
        {
            let (mut writer, mut reader) = (w.writer(), r.reader());
            for attempt in 1..=attempts {
                let fail = attempt == 1 || self.frequency == Every;
                let last = if !fail {
                    Published
                } else if self.fault == ReadError {
                    Sealed
                } else {
                    Written
                };
                let output = if fail && self.fault == WriteError {
                    b"".as_slice()
                } else {
                    self.bytes
                };
                let mut seen = Vec::new();
                let mut original = None;
                let result = a.vault.create_observed(
                    ControlKey(()),
                    &p,
                    self.role,
                    self.bytes,
                    (&mut writer, &mut reader),
                    |phase| {
                        seen.push(phase);
                        match phase {
                            Vacant => {
                                absent(&p);
                                absent(&part);
                            }
                            Staged => {
                                absent(&p);
                                original = Some((id(&part), File::open(&part).unwrap()));
                                regular(&part, original.as_ref().unwrap().0, b"", 0o600, 1);
                            }
                            Written => {
                                absent(&p);
                                regular(&part, original.as_ref().unwrap().0, output, 0o600, 1);
                                if marker {
                                    undo.append(&a.cleanup.0);
                                }
                            }
                            Sealed | Checked => {
                                absent(&p);
                                regular(
                                    &part,
                                    original.as_ref().unwrap().0,
                                    self.bytes,
                                    mode(self.role),
                                    1,
                                );
                            }
                            Published => {
                                absent(&part);
                                regular(
                                    &p,
                                    original.as_ref().unwrap().0,
                                    self.bytes,
                                    mode(self.role),
                                    1,
                                );
                            }
                            Directory => panic!("directory phase"),
                        }
                    },
                );
                if fail {
                    assert_eq!(result.err(), Some(Stream(FAULT)));
                } else {
                    success = Some(result.unwrap());
                }
                a.latch(fail.then_some(Stream(FAULT)));
                assert_eq!(seen, through(last));
                let (identity, pin) = original.unwrap();
                assert_eq!(matching_descriptors(identity), if fail { 1 } else { 2 });
                let bits = if last == Written {
                    0o600
                } else {
                    mode(self.role)
                };
                held(&pin, identity, output, bits, u64::from(marker || !fail));
                if fail {
                    absent(&p);
                } else {
                    regular(&p, identity, self.bytes, bits, 1);
                }
                if marker {
                    appended(a.paths());
                    regular(&part, identity, self.bytes, 0o600, 1);
                    drop(std::mem::take(&mut undo));
                    regular(&part, identity, self.bytes, 0o600, 1);
                    fs::remove_file(&part).unwrap();
                }
                absent(&part);
            }
        }
        self.finish(w, r, attempts);
        if let Some(g) = success {
            a.uses(&g, self.role, self.bytes);
        } else {
            drop(a.positive(&p, self.role, self.bytes, Some(&mut |_| {})));
        }
    }
}

#[test]
fn file_faults_preserve_dispatch_and_retry() {
    for role in ROLES {
        let inputs = if role == Ordinary {
            &[ABC, b"".as_slice(), XYZ][..]
        } else {
            &[ABC, b"".as_slice()][..]
        };
        for &bytes in inputs {
            let (mut twin, p) = Case::ready(role);
            let (_, write, read) = twin.positive(&p, role, bytes, Some(&mut |_| {}));
            for fault in [AfterOutput, WriteError, ReadError] {
                for frequency in [First, Every] {
                    let baseline = if fault == ReadError { &read } else { &write };
                    let plan = baseline.sites[0].plan(fault, frequency).unwrap();
                    let selected = Selection {
                        role,
                        bytes,
                        fault,
                        frequency,
                        plan: &plan,
                    };
                    selected.observed(false);
                    selected.public();
                    if fault == AfterOutput {
                        selected.observed(true);
                    }
                }
            }
        }
    }
}
