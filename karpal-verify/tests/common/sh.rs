// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Fixture helper for tests that spawn `/bin/sh` scripts.
//!
//! The helper creates files under one per-process temp root
//! (`karpal-verify-<pid>`), and sets executable permission bits only on Unix.
//! Every test that needs a `/bin/sh` fixture must itself be `#[cfg(unix)]`
//! (not `#[ignore]`): on Unix the fixture tests run, and nowhere else do they
//! compile.

#![allow(dead_code)]

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Mutex, MutexGuard, OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use karpal_verify::{CommandKind, InvocationPlan};

fn fixture_root() -> &'static Path {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("karpal-verify-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("sh fixture directory should be created");
        dir
    })
}

fn ensure_fixture_root() -> &'static Path {
    let root = fixture_root();
    fs::create_dir_all(root).expect("sh fixture directory should be created");
    root
}

/// Serialize fixture use in one test process and remove the per-process
/// directory when the guard drops (including on panic).
pub struct DataDir {
    _guard: MutexGuard<'static, ()>,
}

impl Drop for DataDir {
    fn drop(&mut self) {
        cleanup();
    }
}

/// Acquire the fixture lock; the returned guard removes the fixture directory
/// on drop.
pub fn acquire() -> DataDir {
    static LOCK: Mutex<()> = Mutex::new(());
    DataDir {
        _guard: LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner()),
    }
}

/// Remove the per-process fixture directory.
pub fn cleanup() {
    if let Some(dir) = fixture_root_once() {
        let _ = fs::remove_dir_all(dir);
    }
}

fn fixture_root_once() -> Option<&'static Path> {
    static ROOT: OnceLock<Option<PathBuf>> = OnceLock::new();
    ROOT.get_or_init(|| Some(fixture_root().to_path_buf()))
        .as_deref()
}

/// Write `script` once to a unique executable file under the per-process temp
/// root and return its path. The name embeds the pid, process-wide counter, and
/// nanosecond timestamp. The written bytes are re-read and compared, so a torn
/// write is reported as a fixture failure. Callers invoke it as
/// `/bin/sh <path> <args>` (via `plan_on`), so the script file is never executed
/// directly.
pub fn sh_tool(script: &str) -> PathBuf {
    static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock should be after the epoch")
        .as_nanos();
    let path = ensure_fixture_root().join(format!("tool_{}_{id}_{nanos}.sh", std::process::id()));
    let content = format!("#!/bin/sh\n{script}");
    fs::write(&path, &content)
        .unwrap_or_else(|error| panic!("sh fixture write failed for {}: {error}", path.display()));
    #[cfg(unix)]
    {
        let mut permissions = fs::metadata(&path)
            .unwrap_or_else(|error| {
                panic!("sh fixture metadata failed for {}: {error}", path.display())
            })
            .permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&path, permissions).unwrap_or_else(|error| {
            panic!("sh fixture chmod failed for {}: {error}", path.display())
        });
    }
    let read_back = fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!(
            "sh fixture read-back failed for {}: {error}",
            path.display()
        )
    });
    assert_eq!(
        read_back,
        content,
        "sh fixture content verification failed for {}",
        path.display()
    );
    path
}

/// Write `content` to a unique non-executable data file under the per-process
/// temp root and return its path together with the SHA-256 of the bytes: an
/// artifact a plan can bind and pass to its tool.
pub fn data_file(content: &str) -> (PathBuf, String) {
    static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let path = ensure_fixture_root().join(format!("data_{id}.smt2"));
    fs::write(&path, content).expect("sh fixture data file should be written");
    (
        path.clone(),
        karpal_verify::hash::sha256_hex(content.as_bytes()),
    )
}

pub fn plan_on(kind: CommandKind, tool: &Path) -> InvocationPlan {
    InvocationPlan {
        kind,
        executable: "/bin/sh".to_string(),
        args: vec![
            tool.to_str()
                .expect("sh fixture path must be UTF-8")
                .to_string(),
        ],
        working_directory: None,
        input_files: Vec::new(),
        obligation_id: None,
        statement_digest: None,
        artifact_digest: None,
        theorem_digests: Vec::new(),
    }
}
