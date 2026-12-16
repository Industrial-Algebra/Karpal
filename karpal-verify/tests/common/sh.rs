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
        OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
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

/// Write `script` to a unique executable file under the per-process temp root
/// and return its path; the file runs the script and exits with its status.
/// Caller removes nothing (the directory name embeds the pid).
pub fn sh_tool(script: &str) -> PathBuf {
    static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let path = fixture_root().join(format!("tool_{id}.sh"));
    fs::write(&path, format!("#!/bin/sh\n{script}")).expect("sh fixture should be written");
    #[cfg(unix)]
    {
        let mut permissions = fs::metadata(&path)
            .expect("sh fixture metadata should be readable")
            .permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&path, permissions).expect("sh fixture should be executable");
    }
    path
}

/// Write `content` to a unique non-executable data file under the per-process
/// temp root and return its path together with the SHA-256 of the bytes: an
/// artifact a plan can bind and pass to its tool.
pub fn data_file(content: &str) -> (PathBuf, String) {
    static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let path = fixture_root().join(format!("data_{id}.smt2"));
    fs::write(&path, content).expect("sh fixture data file should be written");
    (
        path.clone(),
        karpal_verify::hash::sha256_hex(content.as_bytes()),
    )
}

pub fn plan_on(kind: CommandKind, tool: &Path) -> InvocationPlan {
    InvocationPlan {
        kind,
        executable: tool
            .to_str()
            .expect("sh fixture path must be UTF-8")
            .to_string(),
        args: Vec::new(),
        working_directory: None,
        input_files: Vec::new(),
        obligation_id: None,
        statement_digest: None,
        artifact_digest: None,
        theorem_digests: Vec::new(),
    }
}
