// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

use karpal_verify::{CommandKind, InvocationPlan};

/// Write `script` to a unique executable file under `std::env::temp_dir()` and
/// return its path; the file prints the script's own output and exits with the
/// script's status. Caller removes nothing (the directory name embeds the pid).
pub fn sh_tool(script: &str) -> PathBuf {
    static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("karpal_verify_sh_{}", std::process::id()));
    fs::create_dir_all(&dir).expect("sh fixture directory should be created");
    let path = dir.join(format!("tool_{id}.sh"));
    fs::write(&path, format!("#!/bin/sh\n{script}")).expect("sh fixture should be written");
    let mut permissions = fs::metadata(&path)
        .expect("sh fixture metadata should be readable")
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&path, permissions).expect("sh fixture should be executable");
    path
}

pub fn plan_on(kind: CommandKind, tool: &Path) -> InvocationPlan {
    InvocationPlan {
        kind,
        executable: tool.to_string_lossy().into_owned(),
        args: Vec::new(),
        working_directory: None,
        input_files: Vec::new(),
        obligation_id: None,
    }
}
