// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![allow(dead_code)]

use std::{
    fs,
    io::Write,
    ops::Deref,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

#[cfg(unix)]
use std::os::unix::fs::MetadataExt;
#[cfg(all(unix, target_os = "linux"))]
use std::os::unix::io::AsRawFd;

#[cfg(unix)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct NodeIdentity {
    dev: u64,
    ino: u64,
}

#[cfg(unix)]
fn node_identity(path: &Path, want_dir: bool) -> Option<NodeIdentity> {
    let metadata = fs::symlink_metadata(path).ok()?;
    let kind = metadata.file_type();
    if want_dir {
        if !kind.is_dir() {
            return None;
        }
    } else if !kind.is_file() {
        return None;
    }
    Some(NodeIdentity {
        dev: metadata.dev(),
        ino: metadata.ino(),
    })
}

#[cfg(unix)]
fn handle_identity(handle: &fs::File) -> Option<NodeIdentity> {
    let metadata = handle.metadata().ok()?;
    Some(NodeIdentity {
        dev: metadata.dev(),
        ino: metadata.ino(),
    })
}

#[cfg(unix)]
fn handle_relative_entry(handle: &fs::File) -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        Some(PathBuf::from(format!(
            "/proc/self/fd/{}",
            handle.as_raw_fd()
        )))
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = handle;
        None
    }
}

#[cfg(unix)]
fn handle_link_target(handle: &fs::File) -> Option<PathBuf> {
    let entry = handle_relative_entry(handle)?;
    fs::read_link(entry).ok()
}

/// Whether this platform provides the verified handle-relative identity
/// required before recursive cleanup is allowed.
#[allow(unused_mut, unused_assignments)]
pub fn handle_identity_supported() -> bool {
    let mut supported = false;
    #[cfg(unix)]
    {
        #[cfg(target_os = "linux")]
        {
            supported = Path::new("/proc/self/fd").is_dir();
        }
    }
    supported
}

/// Whether ordinary claimed fixture roots are actually cleaned on drop on
/// this platform. When false the guard fails closed and preserves the root
/// and its ownership marker.
pub fn cleanup_supported() -> bool {
    handle_identity_supported()
}

/// Per-call cleanup hooks. Kept as explicit arguments with no global or
/// process-wide state so controls can observe cleanup windows directly.
pub struct CleanupHooks<'a> {
    pub after_clear: Option<&'a mut dyn FnMut(&Path)>,
    pub before_marker_removal: Option<&'a mut dyn FnMut(&Path)>,
}

pub struct OwnedFixtureDir {
    root: PathBuf,
    marker: PathBuf,
    token: String,
    #[cfg(unix)]
    root_handle: fs::File,
    #[cfg(unix)]
    marker_handle: fs::File,
    #[cfg(unix)]
    root_identity: NodeIdentity,
    #[cfg(unix)]
    marker_identity: NodeIdentity,
    #[cfg(unix)]
    canonical_root: PathBuf,
    #[cfg(unix)]
    canonical_marker: PathBuf,
    #[cfg(unix)]
    handle_policy_enabled: bool,
}

impl OwnedFixtureDir {
    pub fn path(&self) -> &Path {
        &self.root
    }

    pub fn marker_path(&self) -> &Path {
        &self.marker
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    #[cfg(unix)]
    fn verified_root_entry(&self) -> Option<PathBuf> {
        if !self.handle_policy_enabled || !handle_identity_supported() {
            return None;
        }
        // Both root comparisons are independently load-bearing and each has a
        // named control: the fd link-target check guards a moved root observed
        // through a retargeted alias, and the node-identity check guards an
        // empty replacement at the lexical root path.
        if handle_link_target(&self.root_handle).as_deref() != Some(self.canonical_root.as_path()) {
            return None;
        }
        if handle_link_target(&self.marker_handle).as_deref()
            != Some(self.canonical_marker.as_path())
        {
            return None;
        }
        if handle_identity(&self.root_handle) != Some(self.root_identity)
            || handle_identity(&self.marker_handle) != Some(self.marker_identity)
        {
            return None;
        }
        if node_identity(&self.root, true) != Some(self.root_identity)
            || node_identity(&self.marker, false) != Some(self.marker_identity)
        {
            return None;
        }
        if fs::read_to_string(&self.marker).ok().as_deref() != Some(self.token.as_str()) {
            return None;
        }
        handle_relative_entry(&self.root_handle)
    }

    #[cfg(unix)]
    fn clear_handle_contents(entry: &Path) -> std::io::Result<()> {
        for child in fs::read_dir(entry)? {
            let child = child?;
            let path = entry.join(child.file_name());
            let metadata = fs::symlink_metadata(&path)?;
            if metadata.file_type().is_dir() {
                Self::clear_handle_contents(&path)?;
                fs::remove_dir(&path)?;
            } else {
                fs::remove_file(&path)?;
            }
        }
        Ok(())
    }

    /// Remove this claimed root with optional per-call observers at the two
    /// post-clear/pre-marker windows. No process-wide state is involved.
    pub fn cleanup_with(&self, hooks: CleanupHooks<'_>) -> bool {
        #[cfg(unix)]
        {
            self.cleanup_owned_unix_with(hooks)
        }
        #[cfg(not(unix))]
        {
            let _ = hooks;
            false
        }
    }

    #[cfg(unix)]
    fn cleanup_owned_unix(&self) -> bool {
        self.cleanup_owned_unix_with(CleanupHooks {
            after_clear: None,
            before_marker_removal: None,
        })
    }

    #[cfg(unix)]
    fn cleanup_owned_unix_with(&self, mut hooks: CleanupHooks<'_>) -> bool {
        if !self.handle_policy_enabled {
            return false;
        }
        let Some(root_entry) = self.verified_root_entry() else {
            return false;
        };
        if Self::clear_handle_contents(&root_entry).is_err() {
            return false;
        }
        if let Some(hook) = hooks.after_clear.as_mut() {
            hook(&self.canonical_root);
        }
        // Re-verify after clearing: if the path was swapped while
        // clearing, stop and preserve whatever sits there now.
        if self.verified_root_entry().is_none() {
            return false;
        }
        if fs::remove_dir(&self.canonical_root).is_err() {
            return false;
        }
        if let Some(hook) = hooks.before_marker_removal.as_mut() {
            hook(&self.canonical_marker);
        }
        if handle_link_target(&self.marker_handle).as_deref()
            != Some(self.canonical_marker.as_path())
        {
            return false;
        }
        if node_identity(&self.marker, false) != Some(self.marker_identity)
            || fs::read_to_string(&self.marker).ok().as_deref() != Some(self.token.as_str())
        {
            return false;
        }
        fs::remove_file(&self.canonical_marker).is_ok()
    }

    #[allow(unused_mut, unused_assignments)]
    fn cleanup_owned(&self) -> bool {
        let mut cleaned = false;
        #[cfg(unix)]
        {
            cleaned = self.cleanup_owned_unix();
        }
        cleaned
    }
}

impl Deref for OwnedFixtureDir {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.root
    }
}

impl AsRef<Path> for OwnedFixtureDir {
    fn as_ref(&self) -> &Path {
        &self.root
    }
}

impl Drop for OwnedFixtureDir {
    fn drop(&mut self) {
        let _ = self.cleanup_owned();
    }
}

/// Candidate name for a claim attempt: the base name at attempt 0 and a
/// hyphen-suffixed name (`{base}-{attempt}`) for subsequent attempts.
pub fn candidate_name(base: &str, attempt: usize) -> String {
    if attempt == 0 {
        base.to_string()
    } else {
        format!("{base}-{attempt}")
    }
}

/// Atomically claim a fresh directory chosen by `candidate`. An existing
/// path is skipped, never removed; a fresh root gets a sibling marker file
/// created with `create_new` so an unowned marker is never overwritten.
pub fn claim_unique(name: &str, candidate: impl FnMut(usize) -> PathBuf) -> OwnedFixtureDir {
    claim_unique_with_cleanup_policy(name, candidate, handle_identity_supported())
}

/// Claim a guarded directory whose cleanup is deliberately disabled, to
/// prove the guard fails closed when handle-relative identity is absent.
#[doc(hidden)]
pub fn claim_unique_without_handle_identity(
    name: &str,
    candidate: impl FnMut(usize) -> PathBuf,
) -> OwnedFixtureDir {
    claim_unique_with_cleanup_policy(name, candidate, false)
}

fn claim_unique_with_cleanup_policy(
    name: &str,
    mut candidate: impl FnMut(usize) -> PathBuf,
    allow_cleanup: bool,
) -> OwnedFixtureDir {
    static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
    let _ = allow_cleanup;
    let base = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock should be after the epoch")
        .as_nanos();
    for attempt in 0..65_536usize {
        let id = base.wrapping_add(attempt);
        let root = candidate(id);
        match fs::create_dir(&root) {
            Ok(()) => {
                #[cfg(unix)]
                let root_handle = match fs::File::open(&root) {
                    Ok(handle) => handle,
                    Err(error) => {
                        let _ = fs::remove_dir(&root);
                        panic!(
                            "fixture root handle {} could not be opened: {error}",
                            root.display()
                        );
                    }
                };
                #[cfg(unix)]
                let root_identity = match handle_identity(&root_handle) {
                    Some(identity) if node_identity(&root, true) == Some(identity) => identity,
                    _ => {
                        drop(root_handle);
                        let _ = fs::remove_dir(&root);
                        panic!("fixture root {} lost its identity", root.display());
                    }
                };
                #[cfg(unix)]
                let canonical_root = fs::canonicalize(&root).unwrap_or_else(|_| root.clone());
                let parent = root.parent().expect("fixture root should have a parent");
                let root_name = root
                    .file_name()
                    .expect("fixture root should have a file name")
                    .to_string_lossy()
                    .into_owned();
                let marker = parent.join(format!(".{root_name}.karpal-owner"));
                let token = format!("karpal-verify-owned:{pid}:{id}:{nanos}:{name}");
                let file = match fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&marker)
                {
                    Ok(file) => file,
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                        #[cfg(unix)]
                        drop(root_handle);
                        let _ = fs::remove_dir(&root);
                        continue;
                    }
                    Err(error) => {
                        #[cfg(unix)]
                        drop(root_handle);
                        let _ = fs::remove_dir(&root);
                        panic!(
                            "fixture marker {} could not be claimed: {error}",
                            marker.display()
                        );
                    }
                };
                let mut file = file;
                if let Err(error) = file.write_all(token.as_bytes()) {
                    drop(file);
                    let _ = fs::remove_file(&marker);
                    #[cfg(unix)]
                    drop(root_handle);
                    let _ = fs::remove_dir(&root);
                    panic!(
                        "fixture marker {} could not be written: {error}",
                        marker.display()
                    );
                }
                drop(file);
                #[cfg(unix)]
                let marker_identity = match node_identity(&marker, false) {
                    Some(identity) => identity,
                    None => {
                        let _ = fs::remove_file(&marker);
                        drop(root_handle);
                        let _ = fs::remove_dir(&root);
                        panic!("fixture marker {} disappeared", marker.display());
                    }
                };
                #[cfg(unix)]
                let marker_handle = match fs::File::open(&marker) {
                    Ok(handle) if handle_identity(&handle) == Some(marker_identity) => handle,
                    Ok(handle) => {
                        drop(handle);
                        let _ = fs::remove_file(&marker);
                        drop(root_handle);
                        let _ = fs::remove_dir(&root);
                        panic!("fixture marker {} identity mismatch", marker.display());
                    }
                    Err(error) => {
                        let _ = fs::remove_file(&marker);
                        drop(root_handle);
                        let _ = fs::remove_dir(&root);
                        panic!(
                            "fixture marker handle {} could not be opened: {error}",
                            marker.display()
                        );
                    }
                };
                #[cfg(unix)]
                let canonical_marker = fs::canonicalize(&marker).unwrap_or_else(|_| marker.clone());
                return OwnedFixtureDir {
                    root,
                    marker,
                    token,
                    #[cfg(unix)]
                    root_handle,
                    #[cfg(unix)]
                    marker_handle,
                    #[cfg(unix)]
                    root_identity,
                    #[cfg(unix)]
                    marker_identity,
                    #[cfg(unix)]
                    canonical_root,
                    #[cfg(unix)]
                    canonical_marker,
                    #[cfg(unix)]
                    handle_policy_enabled: allow_cleanup,
                };
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                panic!(
                    "fixture root {} could not be created: {error}",
                    root.display()
                )
            }
        }
    }
    panic!("could not claim a unique fixture root for {name}");
}

/// Replay a pre-existing legacy sentinel at the predictable first root
/// name in a child process, then assert the sentinel survives while the
/// child's own unique root is cleaned. `legacy_pattern` embeds `$$`, which
/// the shell expands to the child pid after `exec`.
pub fn verify_preexisting_sentinel_survives(test_name: &str, label: &str, legacy_pattern: &str) {
    use std::process::Command;

    let parent = claim_unique("sentinel-parent", |id| {
        std::env::temp_dir().join(format!(
            "karpal-verify-u39-sentinel-{}-{id}",
            std::process::id()
        ))
    });
    let parent_path =
        fs::canonicalize(parent.path()).unwrap_or_else(|_| parent.path().to_path_buf());
    let script = format!(
        "set -eu\n\
         p=\"$TMPDIR/{legacy_pattern}\"\n\
         mkdir \"$p\"\n\
         printf 'keep\\n' > \"$p/not-owned\"\n\
         printf '%s\\n' \"$p\" > \"$TMPDIR/sentinel-path\"\n\
         exec \"$1\" --exact \"$2\" --nocapture\n"
    );
    let exe = std::env::current_exe().expect("current test binary");
    let output = Command::new("/bin/sh")
        .arg("-c")
        .arg(script)
        .arg("sh")
        .arg(exe)
        .arg(test_name)
        .env("TMPDIR", &parent_path)
        .env("KARPAL_FIXTURE_SENTINEL_CHILD", "1")
        .env("KARPAL_FIXTURE_SENTINEL_LABEL", label)
        .output()
        .expect("sentinel child should spawn");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "sentinel child failed:\nstdout={stdout}\nstderr={stderr}"
    );
    let sentinel = fs::read_to_string(parent.path().join("sentinel-path"))
        .expect("child should record the sentinel path");
    let sentinel = PathBuf::from(sentinel.trim());
    assert_eq!(
        fs::read(sentinel.join("not-owned")).expect("preexisting sentinel must survive"),
        b"keep\n"
    );
    let owned = stdout
        .lines()
        .find_map(|line| line.strip_prefix("KARPAL_SENTINEL_OWNED_ROOT="))
        .expect("child should report its owned root");
    let owned = PathBuf::from(owned.trim());
    assert_ne!(
        owned.as_path(),
        sentinel.as_path(),
        "fixture must never adopt a pre-existing root path"
    );
    if cleanup_supported() {
        assert!(
            !owned.exists(),
            "owned fixture root should be cleaned: {}",
            owned.display()
        );
    } else {
        assert!(
            owned.is_dir(),
            "fail-closed fixture must preserve its claimed root: {}",
            owned.display()
        );
    }
}

// Appended as a block of its own so that every earlier line of this file keeps
// its number: the Stage A5 discipline inventory in tests/fixture_discipline.rs
// records exempted raw sites by line, and the fields this reads stay private
// to this module.
#[cfg(all(feature = "std", unix, target_os = "linux"))]
impl OwnedFixtureDir {
    #[cfg(all(feature = "std", unix, target_os = "linux"))]
    pub(crate) fn matches_open_claim(&self, root: &fs::Metadata, marker: &fs::Metadata) -> bool {
        self.handle_policy_enabled
            && handle_identity_supported()
            && handle_identity(&self.root_handle) == Some(self.root_identity)
            && handle_identity(&self.marker_handle) == Some(self.marker_identity)
            && handle_link_target(&self.root_handle)
                .as_deref()
                .map(Path::as_os_str)
                == Some(self.canonical_root.as_os_str())
            && handle_link_target(&self.marker_handle)
                .as_deref()
                .map(Path::as_os_str)
                == Some(self.canonical_marker.as_os_str())
            && root.is_dir()
            && root.dev() == self.root_identity.dev
            && root.ino() == self.root_identity.ino
            && marker.is_file()
            && marker.nlink() == 1
            && marker.dev() == self.marker_identity.dev
            && marker.ino() == self.marker_identity.ino
    }
}
