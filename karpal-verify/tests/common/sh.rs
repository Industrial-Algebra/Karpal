// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Fixture helper for tests that spawn `/bin/sh` scripts.
//!
//! Each fixture process lazily claims one unique temp root atomically (never
//! the predictable `karpal-verify-<pid>` name), writes ahead of time only
//! under that claimed root, and removes it through the shared ownership guard
//! on drop. Cleanup never creates or adopts a root: a pre-existing legacy path
//! survives both setup and drop untouched. After cleanup, a later acquisition
//! re-establishes a fresh root. On platforms without reliable handle identity,
//! cleanup is deliberately disabled and the claimed root is retained (fail
//! closed).
//!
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

use crate::common::fixture::{self, OwnedFixtureDir};
use karpal_verify::{CommandKind, InvocationPlan};

fn root_state() -> &'static Mutex<Option<OwnedFixtureDir>> {
    static STATE: OnceLock<Mutex<Option<OwnedFixtureDir>>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(None))
}

fn claim_fixture_root() -> OwnedFixtureDir {
    let pid = std::process::id();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock should be after the epoch")
        .as_nanos();
    fixture::claim_unique("sh", |attempt| {
        std::env::temp_dir().join(format!("karpal-verify-sh-{pid}-{nanos}-{attempt}"))
    })
}

fn ensure_fixture_root() -> PathBuf {
    let mut state = root_state()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if state.is_none() {
        *state = Some(claim_fixture_root());
    }
    state
        .as_ref()
        .expect("fixture root should have been claimed")
        .path()
        .to_path_buf()
}

/// Serialize fixture use in one test process. When the guard drops (including
/// on panic), cleanup releases the currently claimed fixture directory where
/// ownership cleanup is supported; on platforms without reliable handle
/// identity the owned root is deliberately retained. A later acquisition
/// re-establishes a fresh root.
pub struct DataDir {
    _guard: MutexGuard<'static, ()>,
}

impl Drop for DataDir {
    fn drop(&mut self) {
        cleanup();
    }
}

/// Acquire the fixture lock; the returned guard runs cleanup on drop.
pub fn acquire() -> DataDir {
    static LOCK: Mutex<()> = Mutex::new(());
    DataDir {
        _guard: LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner()),
    }
}

/// Release the currently claimed fixture directory, if any. This never
/// creates or initializes a root; a call before setup (or after cleanup) is a
/// no-op that leaves the next acquisition to establish a fresh root. On
/// platforms without reliable handle identity the owned root is deliberately
/// retained rather than removed.
pub fn cleanup() {
    let taken = {
        let mut state = root_state()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.take()
    };
    drop(taken);
}

/// Write `script` once to a unique executable file under the claimed temp root
/// and return its path. The name embeds the pid, process-wide counter, and
/// nanosecond timestamp. The written bytes are re-read and compared, so a torn
/// write is reported as a fixture failure. Most callers invoke it as
/// `/bin/sh <path> <args>` (via `plan_on`); some bind it directly as a tool
/// executable (for example the identity-binding version probe), so the file is
/// written executable as well as readable.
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
        binding: None,
    }
}
