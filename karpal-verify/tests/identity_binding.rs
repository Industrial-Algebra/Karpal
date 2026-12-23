// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]

mod common;
#[cfg(unix)]
use common::sh;

#[cfg(unix)]
fn legacy_tool(script: &str) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = sh::fixture_tool_path("legacy_tool");
    std::fs::write(&path, format!("#!/bin/sh\n{script}")).expect("legacy tool write");
    let mut permissions = std::fs::metadata(&path)
        .expect("legacy tool metadata")
        .permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&path, permissions).expect("legacy tool chmod");
    path
}

use std::fs;

#[cfg(unix)]
use std::path::{Path, PathBuf};

use karpal_verify::{
    ArtifactError, ArtifactKind, ArtifactLayout, Certificate, CommandKind, HasIdentity, LeanConfig,
    Obligation, ObligationBundle, ObligationError, Origin, ProofBridge, ProofEvidence,
    SmtCertificate, SmtConfig, Sort, Term, TrustError, VerificationTier, dry_run_bundle_artifacts,
    hash::sha256_hex, write_bundle_artifacts,
};
#[cfg(unix)]
use karpal_verify::{
    ExecutionResult, ExecutionResultFields, ExecutionStatus, InvocationPlan, LocalProcessRunner,
    SymbolDeclaration, VerifierRunner, execute_report, export_lean_bundle, parse_smt_output,
};

fn origin() -> Origin {
    Origin::new("karpal-verify-tests", "identity_binding")
}

fn goal(value: bool) -> Obligation {
    Obligation::for_property::<HasIdentity>(
        "same",
        origin(),
        VerificationTier::External,
        Term::bool(value),
    )
}

fn named_goal(name: &str, value: bool) -> Obligation {
    Obligation::for_property::<HasIdentity>(
        name,
        origin(),
        VerificationTier::External,
        Term::bool(value),
    )
}

fn bundle_of(obligation: Obligation) -> ObligationBundle {
    ObligationBundle::new("bundle", origin()).with(obligation)
}

fn wide(value: bool, leaves: usize) -> Obligation {
    let mut terms = Vec::with_capacity(leaves);
    terms.resize(leaves, Term::bool(value));
    goal(value).with_conclusion(Term::and(terms))
}

trait WithConclusion {
    fn with_conclusion(self, term: Term) -> Self;
}

impl WithConclusion for Obligation {
    fn with_conclusion(mut self, term: Term) -> Self {
        self.conclusion = term;
        self
    }
}

fn temp_dir(name: &str) -> common::fixture::OwnedFixtureDir {
    let pid = std::process::id();
    common::fixture::claim_unique("identity_binding", |id| {
        let base = format!("karpal-verify-u10-{name}-{pid}");
        std::env::temp_dir().join(common::fixture::candidate_name(&base, id))
    })
}

#[cfg(unix)]
#[test]
fn fixture_root_preserves_preexisting_sentinel() {
    if std::env::var_os("KARPAL_FIXTURE_SENTINEL_CHILD").is_some() {
        let label = std::env::var("KARPAL_FIXTURE_SENTINEL_LABEL").expect("sentinel child label");
        let root = temp_dir(&label);
        let owned = root.to_path_buf();
        fs::write(root.join("owned-marker"), b"owned").expect("owned marker should write");
        println!("KARPAL_SENTINEL_OWNED_ROOT={}", owned.display());
        drop(root);
        if common::fixture::cleanup_supported() {
            assert!(
                !owned.exists(),
                "owned fixture root should be removed on drop"
            );
        } else {
            assert!(
                owned.is_dir(),
                "unsupported platforms must preserve the claimed root"
            );
        }
        return;
    }
    common::fixture::verify_preexisting_sentinel_survives(
        "fixture_root_preserves_preexisting_sentinel",
        "sentinel",
        "karpal-verify-u10-sentinel-$$",
    );
}

#[test]
fn fixture_root_claims_and_cleans_owned_root() {
    let root = temp_dir("control");
    let path = root.to_path_buf();
    assert!(path.is_dir(), "owned root should be created");
    let marker = root.marker_path().to_path_buf();
    assert!(marker.is_file(), "ownership marker should exist");
    assert_eq!(
        fs::read_to_string(&marker).expect("ownership marker readable"),
        root.token()
    );
    fs::write(root.join("owned-file"), b"owned").expect("owned file should write");
    drop(root);
    if common::fixture::cleanup_supported() {
        assert!(!path.exists(), "owned root should be removed on drop");
        assert!(
            !marker.exists(),
            "ownership marker should be removed on drop"
        );
    } else {
        assert!(path.is_dir(), "unsupported platforms must fail closed");
        assert!(marker.is_file(), "ownership marker must be preserved");
    }
}

#[cfg(unix)]
fn marker_for_root(root: &Path) -> PathBuf {
    let name = root
        .file_name()
        .expect("fixture root should have a file name")
        .to_string_lossy();
    root.with_file_name(format!(".{name}.karpal-owner"))
}

#[cfg(unix)]
fn claimed_child(parent: &Path, label: &str) -> common::fixture::OwnedFixtureDir {
    let pid = std::process::id();
    let mut first_attempt = true;
    common::fixture::claim_unique("identity_binding", move |id| {
        let base = format!("{label}-{pid}");
        if id == 0 || first_attempt {
            first_attempt = false;
            parent.join(base)
        } else {
            parent.join(format!("{base}-{id}"))
        }
    })
}

#[cfg(unix)]
#[test]
fn fixture_root_rejects_empty_replacement_directory() {
    let parent = temp_dir("guard_empty_replacement_parent");
    let root = claimed_child(parent.path(), "guard_empty_replacement");
    let path = root.path().to_path_buf();
    let moved = parent.path().join("moved-original");
    let marker = root.marker_path().to_path_buf();
    assert!(
        !moved.exists(),
        "claimed parent must have no pre-existing sibling"
    );
    fs::rename(&path, &moved).expect("claimed root should move");
    fs::create_dir(&path).expect("empty replacement directory should be created");
    drop(root);
    assert!(
        path.is_dir(),
        "empty replacement directory must survive a rejected cleanup"
    );
    assert_eq!(
        fs::read_dir(&path)
            .expect("empty replacement directory should be readable")
            .count(),
        0,
        "empty replacement directory must remain empty"
    );
    assert!(moved.is_dir(), "renamed original root must also survive");
    assert!(
        marker.is_file(),
        "ownership marker survives a rejected cleanup"
    );
}

#[cfg(unix)]
#[test]
fn fixture_root_preserves_unowned_marker() {
    let parent = temp_dir("guard_unowned_marker_parent");
    let label = "guard_unowned_marker";
    let pid = std::process::id();
    let first_root = parent.path().join(format!("{label}-{pid}"));
    let foreign_marker = marker_for_root(&first_root);
    let foreign_content = b"foreign-owner\n";
    fs::write(&foreign_marker, foreign_content).expect("foreign marker should write");
    let root = claimed_child(parent.path(), label);
    let claimed = root.path().to_path_buf();
    assert!(
        !first_root.exists(),
        "id-0 root must never remain created when its marker is unowned"
    );
    assert_eq!(
        fs::read(&foreign_marker).expect("foreign marker should remain readable"),
        foreign_content,
        "foreign marker content must be unchanged after claim"
    );
    assert_ne!(
        claimed.as_path(),
        first_root.as_path(),
        "claim must skip the candidate with a pre-existing marker"
    );
    drop(root);
    assert_eq!(
        fs::read(&foreign_marker).expect("foreign marker should remain readable after drop"),
        foreign_content,
        "foreign marker content must be unchanged after drop"
    );
    assert!(
        !first_root.exists(),
        "id-0 root must never be created when its marker is unowned"
    );
}

#[cfg(all(unix, target_os = "linux"))]
#[test]
fn fixture_root_rejects_swap_during_clearing() {
    if !common::fixture::cleanup_supported() {
        println!(
            "fixture_root_rejects_swap_during_clearing skipped: fixture cleanup requires verified handle identity"
        );
        return;
    }
    let parent = temp_dir("guard_swap_clear_parent");
    let root = claimed_child(parent.path(), "guard_swap_clear");
    let canonical_root = fs::canonicalize(root.path()).expect("claimed root should canonicalize");
    let marker = root.marker_path().to_path_buf();
    let moved = canonical_root
        .parent()
        .expect("claimed root should have a parent")
        .join("moved-original");
    assert!(
        !moved.exists(),
        "claimed parent must have no pre-existing sibling"
    );
    fs::write(root.join("owned-file"), b"owned").expect("owned file should write");
    let mut after_clear = |canonical: &Path| {
        fs::rename(canonical, &moved).expect("claimed root should move during clearing");
        fs::create_dir(canonical).expect("empty replacement should be created during clearing");
    };
    let cleaned = root.cleanup_with(common::fixture::CleanupHooks {
        after_clear: Some(&mut after_clear),
        before_marker_removal: None,
    });
    drop(root);
    assert!(
        !cleaned,
        "cleanup must reject a root swapped during clearing"
    );
    assert!(
        canonical_root.is_dir(),
        "empty replacement directory must survive rejected cleanup"
    );
    assert_eq!(
        fs::read_dir(&canonical_root)
            .expect("empty replacement directory should be readable")
            .count(),
        0,
        "empty replacement directory must remain empty"
    );
    assert!(moved.is_dir(), "renamed original root must also survive");
    assert!(
        marker.is_file(),
        "ownership marker survives a rejected cleanup"
    );
}

#[cfg(all(unix, target_os = "linux"))]
#[test]
fn fixture_root_preserves_swapped_marker_before_removal() {
    if !common::fixture::cleanup_supported() {
        println!(
            "fixture_root_preserves_swapped_marker_before_removal skipped: fixture cleanup requires verified handle identity"
        );
        return;
    }
    let parent = temp_dir("guard_swap_marker_parent");
    let root = claimed_child(parent.path(), "guard_swap_marker");
    let canonical_marker =
        fs::canonicalize(root.marker_path()).expect("marker should canonicalize");
    // This control overwrites the marker in place, so it demonstrates the
    // token comparison, not the identity comparison (in-place writes keep the
    // inode). The node-identity comparison is exercised by the retargeted-alias
    // controls.
    let mut before_marker_removal = |marker_path: &Path| {
        fs::write(marker_path, b"foreign-marker")
            .expect("foreign marker content should be written");
    };
    let cleaned = root.cleanup_with(common::fixture::CleanupHooks {
        after_clear: None,
        before_marker_removal: Some(&mut before_marker_removal),
    });
    drop(root);
    assert!(
        !cleaned,
        "cleanup must reject a marker swapped before removal"
    );
    assert_eq!(
        fs::read(&canonical_marker).expect("foreign marker must survive rejected cleanup"),
        b"foreign-marker",
        "foreign marker content must be preserved"
    );
}

#[cfg(unix)]
#[test]
fn fixture_root_preserves_root_after_alias_retarget_empty_replacement() {
    use std::os::unix::fs::symlink;

    if !common::fixture::cleanup_supported() {
        println!(
            "fixture_root_preserves_root_after_alias_retarget_empty_replacement skipped: fixture cleanup requires verified handle identity"
        );
        return;
    }
    let parent = temp_dir("alias_empty_parent");
    let a = parent.path().join("a");
    let b = parent.path().join("b");
    let alias = parent.path().join("alias");
    fs::create_dir(&a).expect("directory a");
    fs::create_dir(&b).expect("directory b");
    symlink(&a, &alias).expect("alias symlink to a");
    let root = common::fixture::claim_unique("identity_binding", |_| alias.join("root"));
    fs::write(root.join("owned"), b"untouched").expect("owned data should write");
    let token = root.token().to_string();
    let b_marker = b.join(".root.karpal-owner");
    fs::hard_link(root.marker_path(), &b_marker).expect("marker hard link into b");
    fs::create_dir(b.join("root")).expect("empty replacement b/root");
    fs::remove_file(&alias).expect("remove alias to a");
    symlink(&b, &alias).expect("retarget alias to b");
    drop(root);
    assert_eq!(
        fs::read(a.join("root").join("owned")).expect("original data must survive"),
        b"untouched",
        "duplicate original data must be preserved in a/root"
    );
    assert_eq!(
        fs::read_to_string(a.join(".root.karpal-owner")).expect("original marker must survive"),
        token,
        "original marker in a must be preserved"
    );
    assert!(
        b.join("root").is_dir(),
        "replacement b/root must survive rejected cleanup"
    );
    assert_eq!(
        fs::read_dir(b.join("root"))
            .expect("replacement directory readable")
            .count(),
        0,
        "replacement b/root must remain empty"
    );
}

#[cfg(unix)]
#[test]
fn fixture_root_preserves_moved_root_after_alias_retarget() {
    use std::os::unix::fs::symlink;

    if !common::fixture::cleanup_supported() {
        println!(
            "fixture_root_preserves_moved_root_after_alias_retarget skipped: fixture cleanup requires verified handle identity"
        );
        return;
    }
    let parent = temp_dir("alias_moved_parent");
    let a = parent.path().join("a");
    let b = parent.path().join("b");
    let alias = parent.path().join("alias");
    fs::create_dir(&a).expect("directory a");
    fs::create_dir(&b).expect("directory b");
    symlink(&a, &alias).expect("alias symlink to a");
    let root = common::fixture::claim_unique("identity_binding", |_| alias.join("root"));
    fs::write(root.join("owned"), b"untouched").expect("owned data should write");
    let token = root.token().to_string();
    let b_marker = b.join(".root.karpal-owner");
    fs::hard_link(root.marker_path(), &b_marker).expect("marker hard link into b");
    fs::rename(a.join("root"), b.join("root")).expect("move original root to b");
    fs::create_dir(a.join("root")).expect("empty replacement a/root");
    fs::remove_file(&alias).expect("remove alias to a");
    symlink(&b, &alias).expect("retarget alias to b");
    drop(root);
    assert_eq!(
        fs::read(b.join("root").join("owned")).expect("moved original data must survive"),
        b"untouched",
        "original data now at b/root must remain intact"
    );
    assert_eq!(
        fs::read_to_string(a.join(".root.karpal-owner")).expect("original marker must survive"),
        token,
        "original marker in a must be preserved"
    );
    assert!(
        a.join("root").is_dir(),
        "replacement a/root must survive rejected cleanup"
    );
    assert_eq!(
        fs::read_dir(a.join("root"))
            .expect("replacement directory readable")
            .count(),
        0,
        "replacement a/root must remain empty"
    );
}

#[cfg(unix)]
#[test]
fn fixture_root_rejects_replacement_identity() {
    let parent = temp_dir("guard_replacement_parent");
    let root = claimed_child(parent.path(), "guard_replacement");
    let path = root.path().to_path_buf();
    let moved = parent.path().join("moved-original");
    let marker = root.marker_path().to_path_buf();
    assert!(
        !moved.exists(),
        "claimed parent must have no pre-existing sibling"
    );
    fs::rename(&path, &moved).expect("claimed root should move");
    fs::create_dir(&path).expect("replacement directory should be created");
    fs::write(path.join("not-owned"), b"keep").expect("replacement sentinel should be written");
    drop(root);
    assert_eq!(
        fs::read(path.join("not-owned")).expect("replacement sentinel must survive drop"),
        b"keep"
    );
    assert!(moved.is_dir(), "renamed original root must also survive");
    assert!(
        marker.is_file(),
        "ownership marker survives a rejected cleanup"
    );
}

#[cfg(unix)]
#[test]
fn fixture_root_rejects_symlink_identity() {
    use std::os::unix::fs::symlink;

    let parent = temp_dir("guard_symlink_parent");
    let root = claimed_child(parent.path(), "guard_symlink");
    let path = root.path().to_path_buf();
    let moved = parent.path().join("moved-original");
    let target = parent.path().join("target");
    assert!(
        !moved.exists(),
        "claimed parent must have no pre-existing sibling"
    );
    assert!(
        !target.exists(),
        "claimed parent must have no pre-existing target"
    );
    fs::rename(&path, &moved).expect("claimed root should move");
    fs::create_dir(&target).expect("symlink target should be created");
    fs::write(target.join("not-owned"), b"keep").expect("target sentinel should be written");
    symlink(&target, &path).expect("replacement symlink should be created");
    drop(root);
    assert_eq!(
        fs::read(target.join("not-owned")).expect("symlink target sentinel must survive drop"),
        b"keep"
    );
    assert!(
        fs::symlink_metadata(&path)
            .expect("planted symlink should remain")
            .file_type()
            .is_symlink(),
        "replacement symlink must not be treated as owned"
    );
    assert!(moved.is_dir(), "renamed original root must also survive");
}

#[cfg(unix)]
#[test]
fn fixture_root_rejects_reused_inode_replacement() {
    let parent = temp_dir("guard_inode_reuse_parent");
    let root = claimed_child(parent.path(), "guard_inode_reuse");
    let path = root.path().to_path_buf();
    fs::remove_dir(&path).expect("claimed empty root should be removed");
    // Recreating at the same path may reuse the old inode. The open handle
    // must still detect that the original directory is gone.
    fs::create_dir(&path).expect("replacement at same path should be created");
    fs::write(path.join("not-owned"), b"keep").expect("replacement sentinel should be written");
    drop(root);
    assert_eq!(
        fs::read(path.join("not-owned")).expect("replacement sentinel must survive drop"),
        b"keep"
    );
}

#[cfg(unix)]
#[test]
fn fixture_root_fails_closed_without_handle_identity() {
    let parent = temp_dir("guard_fail_closed_parent");
    let root = common::fixture::claim_unique_without_handle_identity("fail-closed", |id| {
        parent
            .path()
            .join(format!("node-{}-{id}", std::process::id()))
    });
    let path = root.path().to_path_buf();
    let marker = root.marker_path().to_path_buf();
    fs::write(root.join("owned-file"), b"owned").expect("owned file should write");
    drop(root);
    assert!(
        path.is_dir(),
        "without handle-relative identity cleanup must fail closed"
    );
    assert_eq!(
        fs::read(path.join("owned-file")).expect("owned data must survive fail-closed drop"),
        b"owned"
    );
    assert!(
        marker.is_file(),
        "ownership marker must survive fail-closed drop"
    );
}

#[cfg(not(unix))]
#[test]
fn fixture_root_fails_closed_on_non_unix() {
    let root = temp_dir("guard_non_unix");
    let path = root.to_path_buf();
    let marker = root.marker_path().to_path_buf();
    fs::write(root.join("owned-file"), b"owned").expect("owned file should write");
    drop(root);
    assert!(path.is_dir(), "non-Unix must not recursively clean up");
    assert_eq!(
        fs::read(path.join("owned-file")).expect("owned data must survive non-Unix drop"),
        b"owned"
    );
    assert!(
        marker.is_file(),
        "ownership marker must survive non-Unix drop"
    );
}

#[cfg(unix)]
#[test]
fn fixture_root_rejects_tampered_marker() {
    let root = temp_dir("guard_marker");
    let path = root.path().to_path_buf();
    let marker = root.marker_path().to_path_buf();
    fs::write(root.join("owned-file"), b"owned").expect("owned file should write");
    fs::write(&marker, b"replaced-marker").expect("marker tamper should write");
    drop(root);
    assert_eq!(
        fs::read(path.join("owned-file")).expect("owned data must survive marker tamper"),
        b"owned"
    );
    assert!(path.is_dir(), "root must not be removed on marker mismatch");
    fs::remove_file(path.join("owned-file")).expect("test-owned file should be removable");
    fs::remove_dir(&path).expect("test-created empty root should be removable");
    fs::remove_file(&marker).expect("test-created marker should be removable");
}

#[cfg(unix)]
#[test]
fn sh_fixture_rejects_replacement_and_symlink_identity() {
    use std::os::unix::fs::symlink;

    {
        let _data = sh::acquire();
        let parent = temp_dir("sh_replacement_parent");
        let tool = legacy_tool("printf 'unsat\\n'\nexit 0\n");
        let root = tool
            .parent()
            .expect("sh tool should live in claimed root")
            .to_path_buf();
        let marker = marker_for_root(&root);
        let moved = parent.path().join("moved-original");
        assert!(
            !moved.exists(),
            "claimed parent must have no pre-existing sibling"
        );
        fs::rename(&root, &moved).expect("sh root should move");
        fs::create_dir(&root).expect("replacement directory should be created");
        fs::write(root.join("not-owned"), b"keep").expect("replacement sentinel should be written");
        sh::cleanup();
        assert_eq!(
            fs::read(root.join("not-owned")).expect("sh replacement sentinel must survive cleanup"),
            b"keep"
        );
        assert!(moved.is_dir(), "renamed original sh root must survive");
        fs::remove_file(root.join("not-owned")).expect("test replacement sentinel removable");
        fs::remove_dir(&root).expect("test replacement root removable");
        fs::remove_file(&marker).expect("test replacement marker removable");
    }
    {
        let _data = sh::acquire();
        let parent = temp_dir("sh_symlink_parent");
        let tool = legacy_tool("printf 'unsat\\n'\nexit 0\n");
        let root = tool
            .parent()
            .expect("sh tool should live in claimed root")
            .to_path_buf();
        let marker = marker_for_root(&root);
        let moved = parent.path().join("moved-original");
        let target = parent.path().join("target");
        assert!(
            !moved.exists(),
            "claimed parent must have no pre-existing sibling"
        );
        assert!(
            !target.exists(),
            "claimed parent must have no pre-existing target"
        );
        fs::rename(&root, &moved).expect("sh root should move");
        fs::create_dir(&target).expect("symlink target should be created");
        fs::write(target.join("not-owned"), b"keep").expect("target sentinel should be written");
        symlink(&target, &root).expect("replacement symlink should be created");
        sh::cleanup();
        assert_eq!(
            fs::read(target.join("not-owned"))
                .expect("symlink target sentinel must survive cleanup"),
            b"keep"
        );
        assert!(
            fs::symlink_metadata(&root)
                .expect("planted symlink should remain")
                .file_type()
                .is_symlink(),
            "sh cleanup must reject a symlink identity"
        );
        assert!(moved.is_dir(), "renamed original sh root must survive");
        let _ = fs::remove_file(&root);
        let _ = fs::remove_file(&marker);
    }
}

#[cfg(unix)]
#[test]
fn sh_cleanup_before_setup_does_not_initialize_root() {
    let _data = sh::acquire();
    sh::cleanup();
    let tmp = std::env::temp_dir();
    let prefix = format!("karpal-verify-sh-{}-", std::process::id());
    let owned_roots = || {
        fs::read_dir(&tmp)
            .expect("temp dir readable")
            .filter_map(|entry| entry.ok())
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                name.starts_with(&prefix).then_some(name)
            })
            .collect::<Vec<_>>()
    };
    let before = owned_roots();
    sh::cleanup();
    let after = owned_roots();
    assert_eq!(
        before, after,
        "cleanup must never initialize or claim a fixture root"
    );
}

#[cfg(unix)]
#[test]
fn sh_fixture_preserves_legacy_pid_sentinel() {
    if std::env::var_os("KARPAL_SH_SENTINEL_CHILD").is_some() {
        let _data = sh::acquire();
        let tool = legacy_tool("printf 'unsat\\n'\nexit 0\n");
        let root = tool
            .parent()
            .expect("sh tool should live in claimed root")
            .to_path_buf();
        assert!(
            root.file_name()
                .expect("sh root name")
                .to_string_lossy()
                .starts_with("karpal-verify-sh-"),
            "sh fixture must use a unique claimed root: {}",
            root.display()
        );
        println!("KARPAL_SH_OWNED_ROOT={}", root.display());
        sh::cleanup();
        if common::fixture::cleanup_supported() {
            assert!(!root.exists(), "claimed sh root should be removed");
        } else {
            assert!(
                root.is_dir(),
                "unsupported platforms must preserve the claimed sh root"
            );
        }
        return;
    }

    let parent = common::fixture::claim_unique("sh-sentinel-parent", |id| {
        std::env::temp_dir().join(format!(
            "karpal-verify-u39-sh-sentinel-{}-{id}",
            std::process::id()
        ))
    });
    let parent_path =
        fs::canonicalize(parent.path()).unwrap_or_else(|_| parent.path().to_path_buf());
    let script = "set -eu\n\
                  p=\"$TMPDIR/karpal-verify-$$\"\n\
                  mkdir \"$p\"\n\
                  printf 'keep\\n' > \"$p/not-owned\"\n\
                  printf '%s\\n' \"$p\" > \"$TMPDIR/sentinel-path\"\n\
                  exec \"$1\" --exact \"$2\" --nocapture\n";
    let exe = std::env::current_exe().expect("current test binary");
    let output = std::process::Command::new("/bin/sh")
        .arg("-c")
        .arg(script)
        .arg("sh")
        .arg(exe)
        .arg("sh_fixture_preserves_legacy_pid_sentinel")
        .env("TMPDIR", &parent_path)
        .env("KARPAL_SH_SENTINEL_CHILD", "1")
        .output()
        .expect("sh sentinel child should spawn");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "sh sentinel child failed:\nstdout={stdout}\nstderr={stderr}"
    );
    let sentinel = fs::read_to_string(parent.path().join("sentinel-path"))
        .expect("child should record legacy sentinel path");
    let sentinel = PathBuf::from(sentinel.trim());
    assert_eq!(
        fs::read(sentinel.join("not-owned")).expect("legacy PID sentinel must survive"),
        b"keep\n"
    );
    let owned = stdout
        .lines()
        .find_map(|line| line.strip_prefix("KARPAL_SH_OWNED_ROOT="))
        .expect("child should report its claimed root");
    let owned = PathBuf::from(owned.trim());
    assert_ne!(owned.as_path(), sentinel.as_path());
    if common::fixture::cleanup_supported() {
        assert!(!owned.exists(), "child's claimed root must be cleaned");
    } else {
        assert!(
            owned.is_dir(),
            "child's claimed root must be preserved when cleanup is unsupported"
        );
    }
}

#[cfg(unix)]
fn write_tool(root: &Path, name: &str, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = root.join(name);
    fs::write(
        &path,
        format!(
            "#!/bin/sh\ncase \"$1\" in --version|-version) echo 'fixture 1'; exit 0;; esac\n{body}"
        ),
    )
    .expect("fixture write");
    let mut permissions = fs::metadata(&path).expect("fixture metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&path, permissions).expect("fixture chmod");
    path
}

#[cfg(unix)]
fn fixture_batch(
    bundle: &ObligationBundle,
    root: &Path,
    module_name: &str,
    smt_body: &str,
    lean_body: &str,
    kani_body: &str,
) -> karpal_verify::ArtifactBatch {
    let smt_tool = write_tool(root, "smt-tool.sh", smt_body);
    let lean_tool = write_tool(root, "lean-tool.sh", lean_body);
    let kani_tool = write_tool(root, "kani-tool.sh", kani_body);
    let mut batch = write_bundle_artifacts(
        bundle,
        &ArtifactLayout::new(root.join("artifacts")),
        module_name,
        &SmtConfig::new(smt_tool.to_str().expect("utf8")),
        &LeanConfig::new(lean_tool.to_str().expect("utf8")),
    )
    .expect("fixture artifacts should be written");
    for plan in &mut batch.plans {
        if plan.kind == CommandKind::Kani {
            plan.executable = kani_tool.to_str().expect("utf8").into();
        }
    }
    batch
}

#[cfg(unix)]
const SMT_OK: &str = "cat \"$1\" >/dev/null || exit $?\nprintf 'unsat\\n'\nexit 0\n";
#[cfg(unix)]
const LEAN_OK: &str = "cat \"$1\" >/dev/null || exit $?\nexit 0\n";
#[cfg(unix)]
const KANI_OK: &str =
    "cat \"$3\" >/dev/null || exit $?\nprintf 'VERIFICATION:- SUCCESSFUL\\n'\nexit 0\n";

#[test]
fn distinct_oversized_obligations_have_distinct_canonical_bytes() {
    let true_over = wide(true, 65_536);
    let false_over = wide(false, 65_536);
    let true_canonical = true_over.canonical();
    let false_canonical = false_over.canonical();
    assert_ne!(true_canonical, false_canonical);
    assert!(true_canonical.starts_with("karpal-obligation 2"));
    assert!(false_canonical.starts_with("karpal-obligation 2"));
    assert!(!true_canonical.contains("budget-exceeded"));
    assert!(!false_canonical.contains("budget-exceeded"));
}

#[test]
fn an_invalid_obligation_has_no_digest() {
    let undeclared = Obligation::for_property::<HasIdentity>(
        "invalid",
        origin(),
        VerificationTier::External,
        Term::var("undeclared"),
    );
    assert!(matches!(
        undeclared.digest(),
        Err(ObligationError::UndeclaredVariable { .. })
    ));
    let over_budget = wide(true, 65_536);
    assert_eq!(
        over_budget.digest().map(|_| ()),
        Err(ObligationError::TermBudgetExceeded { nodes: 65_537 })
    );
}

#[test]
fn certificates_require_a_validated_obligation() {
    let invalid = Obligation::for_property::<HasIdentity>(
        "invalid",
        origin(),
        VerificationTier::External,
        Term::var("undeclared"),
    );
    assert!(matches!(
        Certificate::from_obligation::<SmtCertificate>(&invalid, "w"),
        Err(ObligationError::UndeclaredVariable { .. })
    ));
    assert!(matches!(
        ProofBridge::certificate(&invalid, ProofEvidence::passed_tests("t::a", 1)),
        Err(ObligationError::UndeclaredVariable { .. })
    ));

    let valid = goal(true);
    assert!(Certificate::from_obligation::<SmtCertificate>(&valid, "w").is_ok());
    assert!(ProofBridge::certificate(&valid, ProofEvidence::passed_tests("t::a", 1)).is_ok());
}

#[test]
fn a_certificate_cannot_be_matched_to_an_invalid_obligation() {
    let valid = goal(true);
    let cert = Certificate::from_obligation::<SmtCertificate>(&valid, "w")
        .unwrap_or_else(|error| panic!("valid obligation: {error}"));
    assert_eq!(cert.matches_obligation(&valid), Ok(()));

    let invalid = Obligation::for_property::<HasIdentity>(
        "invalid",
        origin(),
        VerificationTier::External,
        Term::var("undeclared"),
    );
    assert!(matches!(
        cert.matches_obligation(&invalid),
        Err(TrustError::Invalid(_))
    ));
}

#[test]
fn artifact_batches_refuse_an_invalid_bundle() {
    let invalid = Obligation::for_property::<HasIdentity>(
        "invalid",
        origin(),
        VerificationTier::External,
        Term::var("undeclared"),
    );
    let invalid_bundle = bundle_of(invalid);
    let root = temp_dir("artifact_invalid");
    let layout = ArtifactLayout::new(&root);

    let dry = dry_run_bundle_artifacts(
        &invalid_bundle,
        &layout,
        "Demo",
        &SmtConfig::default(),
        &LeanConfig::default(),
    );
    assert!(matches!(dry, Err(ArtifactError::Invalid(_))));
    assert_eq!(fs::read_dir(&root).expect("root readable").count(), 0);

    let written = write_bundle_artifacts(
        &invalid_bundle,
        &layout,
        "Demo",
        &SmtConfig::default(),
        &LeanConfig::default(),
    );
    assert!(matches!(written, Err(ArtifactError::Invalid(_))));
    assert_eq!(fs::read_dir(&root).expect("root readable").count(), 0);
}

#[test]
fn a_module_plan_carries_its_module_digest_and_theorem_digests() {
    let first = Obligation::associativity("zeta", origin(), Sort::Int, "combine");
    let second = Obligation::associativity("alpha", origin(), Sort::Int, "combine");
    let mut ordered = [first, second];
    if ordered[0].digest().expect("valid") < ordered[1].digest().expect("valid") {
        ordered.reverse();
    }
    let digests = [
        ordered[0].digest().expect("valid"),
        ordered[1].digest().expect("valid"),
    ];
    assert!(digests[0] > digests[1]);
    let bundle = ObligationBundle::new("two", origin())
        .with(ordered[0].clone())
        .with(ordered[1].clone());
    let root = temp_dir("module_plan");
    let layout = ArtifactLayout::new(&root);
    let batch = dry_run_bundle_artifacts(
        &bundle,
        &layout,
        "TwoObligation",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry run artifacts should be created");

    let lean_plan = batch
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Lean)
        .expect("Lean module plan should exist");
    let source = &batch
        .lean_export
        .as_ref()
        .expect("lean export should exist")
        .source;
    let lean_binding = lean_plan.binding.as_ref().expect("Lean plan is bound");
    assert_eq!(lean_binding.backend(), CommandKind::Lean);
    assert_eq!(lean_binding.position(), None);
    assert_eq!(lean_binding.statement_digests(), digests.as_slice());
    assert_eq!(
        lean_binding.input_digests(),
        [sha256_hex(source.as_bytes())]
    );

    for (index, digest) in digests.iter().enumerate() {
        let smt = batch
            .plan(CommandKind::Smt, index)
            .expect("SMT plan for each row");
        let binding = smt.binding.as_ref().expect("SMT plan is bound");
        assert_eq!(binding.backend(), CommandKind::Smt);
        assert_eq!(binding.position(), Some(index));
        assert_eq!(binding.statement_digests(), std::slice::from_ref(digest));
        assert_eq!(binding.input_digests().len(), 1);
        assert!(
            batch.plan(CommandKind::Kani, index).is_none(),
            "opaque rows leave no Kani plan at original index {index}"
        );
        assert!(
            batch.record(ArtifactKind::Kani, index).is_none(),
            "opaque rows leave no Kani record at original index {index}"
        );
    }
}

#[cfg(unix)]
#[test]
fn defined_module_plan_binds_all_backends_with_stable_positions_and_trust() {
    let defined = |name: &str, symbol: &str, value: i64| {
        Obligation::for_property::<HasIdentity>(
            name,
            origin(),
            VerificationTier::External,
            Term::eq(Term::app(symbol, []), Term::int(value)),
        )
        .with_symbol(SymbolDeclaration::constant_defined(
            symbol,
            Sort::Int,
            Term::int(value),
        ))
    };
    let bundle = ObligationBundle::new("defined_two", origin())
        .with(defined("zeta", "k_zeta", 3))
        .with(defined("alpha", "k_alpha", 4));
    assert_eq!(bundle.validate(), Ok(()));
    let root = temp_dir("defined_module_plan");
    let batch = fixture_batch(&bundle, &root, "TwoObligation", SMT_OK, LEAN_OK, KANI_OK);
    let expected = bundle
        .obligations()
        .iter()
        .map(|obligation| obligation.digest().expect("valid digest"))
        .collect::<Vec<_>>();

    for (index, expected_digest) in expected.iter().enumerate() {
        for kind in [CommandKind::Smt, CommandKind::Kani] {
            let plan = batch
                .plan(kind, index)
                .unwrap_or_else(|| panic!("{kind:?} plan for row {index}"));
            let binding = plan.binding.as_ref().expect("statement plan is bound");
            assert_eq!(binding.backend(), kind);
            assert_eq!(binding.position(), Some(index));
            assert_eq!(
                binding.statement_digests(),
                std::slice::from_ref(expected_digest)
            );
            let bytes = fs::read(&plan.input_files[0]).expect("written artifact readable");
            assert_eq!(binding.input_digests(), [sha256_hex(&bytes)].as_slice());
        }
    }
    let lean_plan = batch
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Lean)
        .expect("Lean module plan exists");
    let lean_binding = lean_plan.binding.as_ref().expect("Lean plan is bound");
    assert_eq!(lean_binding.statement_digests(), expected.as_slice());

    let report = execute_report(&bundle, &batch, &LocalProcessRunner::new());
    common::execution::assert_report_execution(
        &report,
        &common::execution::ReportOracle::fixture_success()
            .require_kani_rows(true)
            .require_lean_module(true)
            .trusted(true),
        "defined module plan report control",
    );
    assert!(
        report.is_success(),
        "defined mixed rows preserve trust: {:?}",
        report.failed_backend_details()
    );
    assert_eq!(report.success_count(), 2);
}

#[cfg(unix)]
#[test]
fn a_module_certificate_is_served_only_for_a_theorem_in_the_plan() {
    let bundle = ObligationBundle::new("two", origin())
        .with(Obligation::associativity(
            "one",
            origin(),
            Sort::Int,
            "combine",
        ))
        .with(Obligation::associativity(
            "two",
            origin(),
            Sort::Int,
            "combine",
        ));
    let root = temp_dir("module_cert");
    let batch = fixture_batch(&bundle, &root, "TwoObligation", SMT_OK, LEAN_OK, KANI_OK);
    let lean_plan = batch
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Lean)
        .expect("Lean plan should exist")
        .clone();
    let result = LocalProcessRunner::new().run(&lean_plan);
    common::execution::assert_lean_stdout(&result, "", "module certificate Lean control");
    common::execution::assert_trusted_success(&result, "module certificate Lean control");
    let first = &bundle.obligations()[0];
    let cert = result
        .certificate_for(0, first)
        .expect("listed theorem should not error")
        .expect("listed theorem should receive a certificate");
    assert_eq!(
        cert.obligation_digest.as_deref(),
        Some(first.digest().expect("valid").as_str())
    );

    let other = Obligation::associativity("other", Origin::new("other", "other"), Sort::Int, "op");
    assert!(matches!(
        result.certificate_for(0, &other),
        Err(TrustError::Mismatch { .. })
    ));
}

#[cfg(unix)]
#[test]
fn an_observed_digest_change_invalidates_the_receipt() {
    let bundle = bundle_of(named_goal("same", true));
    let root = temp_dir("observed_digest");
    let batch = fixture_batch(&bundle, &root, "OneObligation", SMT_OK, LEAN_OK, KANI_OK);
    let lean_plan = batch
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Lean)
        .expect("Lean plan should exist")
        .clone();
    let mut result = LocalProcessRunner::new().run(&lean_plan);
    common::execution::assert_lean_stdout(&result, "", "observed digest Lean control");
    common::execution::assert_trusted_success(&result, "observed digest Lean control");
    assert_eq!(
        result.status,
        ExecutionStatus::Success,
        "fixture Lean control must execute successfully: {}",
        result.stderr
    );
    assert_eq!(result.exit_code, Some(0));
    assert!(result.is_trusted_success());
    assert!(
        result
            .certificate_for(0, &bundle.obligations()[0])
            .expect("listed theorem should not error")
            .is_some(),
        "intended checking control must certify before mutation"
    );
    let altered = sha256_hex(b"not the module bytes");
    result.artifact_digest_at_execution = Some(altered.clone());
    assert!(!result.is_trusted_success());
    // Under the public receipt invariant an intact checking invocation always
    // carries the bound artifact digest; a pre-spawn mismatch is refused
    // before checking authority (NotChecking). Post-observation edits are
    // ExecutionChanged before any downstream digest comparison.
    assert_eq!(
        result.certificate_for(0, &bundle.obligations()[0]),
        Err(TrustError::ExecutionChanged)
    );
}

#[cfg(unix)]
#[test]
fn a_statement_mismatch_is_a_wrong_subject_failure() {
    let true_bundle = ObligationBundle::new("pair", origin())
        .with(named_goal("first", true))
        .with(named_goal("second", true));
    let false_bundle = ObligationBundle::new("pair", origin())
        .with(named_goal("first", false))
        .with(named_goal("second", false));
    let root = temp_dir("statement_mismatch");
    let artifacts = fixture_batch(&true_bundle, &root, "Pair", SMT_OK, LEAN_OK, KANI_OK);

    let report = execute_report(&false_bundle, &artifacts, &LocalProcessRunner::new());
    for (row, false_obligation) in report.obligations.iter().zip(false_bundle.obligations()) {
        assert!(!row.succeeded());
        assert!(row.certificate.is_none());
        assert!(row.kani_certificate.is_none());
        assert!(row.lean_certificate.is_none());
        let result = row.result.as_ref().expect("row should carry a result");
        // Preflight refuses the wrong-statement plan before invocation.
        assert!(!result.is_observed());
        assert_eq!(result.status, ExecutionStatus::Failure);
        assert_eq!(result.exit_code, None);
        assert_eq!(result.rejection_reason(), Some("statement"));
        assert_eq!(
            result.certificate_for(0, false_obligation),
            Err(TrustError::Rejected {
                reason: "statement".into()
            })
        );
        let kani = row.kani_result.as_ref().expect("Kani result");
        assert_eq!(kani.status, ExecutionStatus::Failure);
        assert_eq!(kani.exit_code, None);
        assert_eq!(kani.stdout, "");
        assert_eq!(kani.rejection_reason(), Some("statement"));
    }
    assert!(!report.is_success());
}

#[cfg(unix)]
#[test]
fn a_result_of_another_kind_in_a_slot_is_a_failure() {
    let bundle = bundle_of(named_goal("same", true));
    let root = temp_dir("kind_slot");
    let artifacts = fixture_batch(&bundle, &root, "OneObligation", SMT_OK, LEAN_OK, KANI_OK);
    let mut artifacts = artifacts;
    let smt_index = artifacts
        .plans
        .iter()
        .position(|plan| plan.kind == CommandKind::Smt && plan.obligation_id == Some(0))
        .expect("SMT slot should exist");
    // Keep the sealed SMT binding but change the current plan kind.
    artifacts.plans[smt_index].kind = CommandKind::Kani;

    let report = execute_report(&bundle, &artifacts, &LocalProcessRunner::new());
    let row = &report.obligations[0];
    let first_kani = row
        .kani_result
        .as_ref()
        .expect("first Kani control result must exist");
    common::execution::assert_kani(
        first_kani,
        ExecutionStatus::Success,
        common::execution::KANI_SUCCESS,
        "first Kani control in kind-slot report",
    );
    assert_eq!(
        first_kani.status,
        ExecutionStatus::Success,
        "first Kani control must execute successfully: {}",
        first_kani.stderr
    );
    assert_eq!(first_kani.exit_code, Some(0), "first Kani control exit");
    assert_eq!(
        first_kani.stdout, "VERIFICATION:- SUCCESSFUL\n",
        "first Kani control stdout"
    );
    assert!(first_kani.is_trusted_success(), "first Kani control trust");
    let first_lean = report
        .lean_module
        .as_ref()
        .and_then(|module| module.result.as_ref())
        .expect("first Lean control result must exist");
    common::execution::assert_lean_stdout(first_lean, "", "first Lean control in kind-slot report");
    common::execution::assert_trusted_success(first_lean, "first Lean control in kind-slot report");
    assert_eq!(
        first_lean.status,
        ExecutionStatus::Success,
        "first Lean control must execute successfully: {}",
        first_lean.stderr
    );
    assert_eq!(first_lean.exit_code, Some(0), "first Lean control exit");
    assert_eq!(first_lean.stdout, "", "first Lean control stdout");
    assert!(first_lean.is_trusted_success(), "first Lean control trust");
    let result = row.result.as_ref().expect("row should carry a result");
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert!(!row.succeeded());
    assert_eq!(result.rejection_reason(), Some("kind"));
    assert!(result.certificate_for(0, &bundle.obligations()[0]).is_err());
    assert!(row.certificate.is_none());
    assert!(!report.is_success());

    // Public report consumption rejects a Kani-kind result sitting in the SMT slot.
    let normal_root = temp_dir("kind_report");
    let batch = fixture_batch(
        &bundle,
        &normal_root,
        "OneObligation",
        SMT_OK,
        LEAN_OK,
        KANI_OK,
    );
    let kani_plan = batch
        .plan(CommandKind::Kani, 0)
        .expect("Kani plan should exist")
        .clone();
    let kani_result = LocalProcessRunner::new().run(&kani_plan);
    common::execution::assert_kani(
        &kani_result,
        ExecutionStatus::Success,
        common::execution::KANI_SUCCESS,
        "kind report Kani control",
    );
    assert_eq!(
        kani_result.status,
        ExecutionStatus::Success,
        "fixture Kani control must execute successfully: {}",
        kani_result.stderr
    );
    assert_eq!(kani_result.exit_code, Some(0));
    assert_eq!(
        kani_result.stdout, "VERIFICATION:- SUCCESSFUL\n",
        "Kani control stdout"
    );
    assert!(kani_result.is_trusted_success());
    let mut report = execute_report(&bundle, &batch, &LocalProcessRunner::new());
    common::execution::assert_report_execution(
        &report,
        &common::execution::ReportOracle::fixture_success()
            .require_kani_rows(true)
            .require_lean_module(true)
            .trusted(true),
        "kind slot baseline report control",
    );
    assert!(
        report.is_success(),
        "baseline fixture must succeed before slot substitution: {:?}",
        report.failed_backend_details()
    );
    report.obligations[0].result = Some(kani_result);
    report.obligations[0].kani_result = None;
    report.lean_module = None;
    assert_eq!(
        report.obligations[0].smt_check(),
        karpal_verify::report::SlotCheck::WrongSlot("kind".into())
    );
    assert!(!report.obligations[0].succeeded());
    assert!(!report.is_success());
}

#[cfg(unix)]
#[test]
fn the_executed_bytes_are_the_hashed_bytes() {
    let _data = sh::acquire();
    let root = temp_dir("hashed_bytes");
    let input = root.join("input.smt2");
    let alternative = root.join("alternative.smt2");
    let bytes = b"(assert (not true))\n";
    fs::write(&input, bytes).expect("input should be written");
    fs::write(&alternative, b"(assert (not false))\n").expect("alternative should be written");
    let script = "root=${0%/*}; if [ \"$root\" = \"$0\" ]; then root=.; fi; [ -n \"$root\" ] && [ -d \"$root\" ] || exit 43\ntouch \"$root/marker\" || exit $?\nprintf 'unsat\\n'\nexit 0\n";
    let tool = legacy_tool(script);
    let marker = tool.with_file_name("marker");
    let plan = InvocationPlan {
        kind: CommandKind::Smt,
        executable: tool.to_str().expect("fixture path UTF-8").into(),
        args: vec![alternative.to_str().expect("alternative path UTF-8").into()],
        working_directory: None,
        input_files: vec![input.to_str().expect("input path UTF-8").into()],
        obligation_id: Some(0),
        binding: None,
    };
    let result = LocalProcessRunner::new().run(&plan);
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert!(
        result.stderr.contains("plan does not pass its input file"),
        "unexpected stderr: {}",
        result.stderr
    );
    assert!(!marker.exists(), "the fixture must not have been spawned");
}

#[cfg(unix)]
#[test]
fn the_runner_executes_a_snapshot_of_the_hashed_bytes() {
    let _data = sh::acquire();
    let _swappable_root = temp_dir("snapshot");
    let root = temp_dir("snapshot_test");
    let script = "if [ \"$1\" = \"--version\" ]; then echo 'fixture 1'; exit 0; fi\n\
         dir=${0%/*}; if [ \"$dir\" = \"$0\" ]; then dir=.; fi; [ -n \"$dir\" ] && [ -d \"$dir\" ] || exit 43\n\
         printf '%s\\n' \"$1\" > \"$dir/recorded_path\"\n\
         cat \"$1\" > /dev/null || exit $?\n\
         printf 'rewritten by solver\\n' > \"$1\"\n\
         printf 'unsat\\n'\n\
         exit 0\n";
    let tool = legacy_tool(script);
    let record = tool.with_file_name("recorded_path");
    let smt = SmtConfig::new(tool.to_str().expect("fixture path UTF-8"));
    let bundle = bundle_of(named_goal("same", true));
    let batch = write_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(&root),
        "Snapshot",
        &smt,
        &LeanConfig::default(),
    )
    .expect("artifacts should be written");
    let plan = batch
        .plan(CommandKind::Smt, 0)
        .expect("SMT plan should exist")
        .clone();
    let input = PathBuf::from(&plan.input_files[0]);
    let original = fs::read(&input).expect("input should be readable");
    let expected = plan
        .binding
        .as_ref()
        .and_then(|binding| binding.input_digests().first().cloned())
        .expect("plan is bound");
    assert_eq!(expected, sha256_hex(&original));
    let result = LocalProcessRunner::new().run(&plan);
    common::execution::assert_smt(
        &result,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "snapshot hashed bytes control",
    );
    assert_eq!(result.status, ExecutionStatus::Unsat);
    assert!(result.is_trusted_success());
    assert_eq!(
        result.artifact_digest_at_execution.as_deref(),
        Some(expected.as_str())
    );
    assert_eq!(
        result
            .plan
            .binding
            .as_ref()
            .and_then(|binding| binding.input_digests().first()),
        Some(&expected)
    );
    let recorded = fs::read_to_string(&record)
        .expect("solver should record the path it was given")
        .trim()
        .to_string();
    let original_string = input.to_str().expect("input path UTF-8");
    assert_ne!(recorded, original_string);
    assert_eq!(fs::read(&input).expect("original still readable"), original);
    assert!(!PathBuf::from(&recorded).exists());
}

#[cfg(unix)]
#[test]
fn the_version_probe_cannot_change_the_executed_bytes() {
    let _data = sh::acquire();
    let root = temp_dir("version_window");
    let layout = ArtifactLayout::new(&root);
    let true_bundle = bundle_of(named_goal("same", true));
    let false_bundle = bundle_of(named_goal("same", false));

    let true_batch = write_bundle_artifacts(
        &true_bundle,
        &layout,
        "TrueDemo",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("true artifacts should be written");
    let target = true_batch
        .record(ArtifactKind::Smt, 0)
        .expect("true SMT record")
        .path
        .clone();
    let true_copy = layout.smt_dir.join("true_copy.smt2");
    fs::copy(&target, &true_copy).expect("true script copy should succeed");

    let script = "if [ \"$1\" = \"--version\" ]; then\n\
         dir=${0%/*}; if [ \"$dir\" = \"$0\" ]; then dir=.; fi; [ -n \"$dir\" ] && [ -d \"$dir\" ] || exit 43\n\
         { IFS= read -r from; IFS= read -r to; } < \"$dir/version-paths\" || exit $?\n\
         cp \"$from\" \"$to\" || exit $?\n\
         echo fixture; exit 0\n\
         fi\n\
         grep -q '(assert (not true))' \"$1\"\n\
         status=$?\n\
         if [ \"$status\" -eq 0 ]; then echo unsat; elif [ \"$status\" -eq 1 ]; then echo sat; else exit \"$status\"; fi\n";
    let tool = legacy_tool(script);
    let version_paths = tool.with_file_name("version-paths");
    fs::write(
        &version_paths,
        format!("{}\n{}\n", true_copy.display(), target),
    )
    .expect("version probe paths should be written");
    let smt = SmtConfig::new(tool.to_str().expect("fixture path UTF-8"));

    let mut false_batch = write_bundle_artifacts(
        &false_bundle,
        &layout,
        "FalseDemo",
        &smt,
        &LeanConfig::default(),
    )
    .expect("false artifacts should be written");
    false_batch
        .plans
        .retain(|plan| plan.kind == CommandKind::Smt);
    let false_report = execute_report(&false_bundle, &false_batch, &LocalProcessRunner::new());
    let false_row = &false_report.obligations[0];
    let false_result = false_row.result.as_ref().expect("false row result");
    common::execution::assert_smt(
        false_result,
        ExecutionStatus::Sat,
        common::execution::SMT_SAT,
        "version probe false control",
    );
    assert_eq!(
        false_result.backend_version.as_deref(),
        Some("fixture"),
        "the false execution version probe must succeed"
    );
    assert!(!false_result.is_trusted_success());
    assert!(false_row.certificate.is_none());
    assert!(!false_row.succeeded());

    assert_eq!(
        fs::read(&target).expect("target after probe"),
        fs::read(&true_copy).expect("true copy"),
        "the version probe must actually rewrite the target source from true_copy"
    );

    let mut true_artifacts = write_bundle_artifacts(
        &true_bundle,
        &layout,
        "TrueDemo",
        &smt,
        &LeanConfig::default(),
    )
    .expect("true artifacts should be written");
    true_artifacts
        .plans
        .retain(|plan| plan.kind == CommandKind::Smt);
    let true_report = execute_report(&true_bundle, &true_artifacts, &LocalProcessRunner::new());
    let true_row = &true_report.obligations[0];
    let true_result = true_row.result.as_ref().expect("true row result");
    common::execution::assert_smt(
        true_result,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "version probe true control",
    );
    assert_eq!(
        true_result.backend_version.as_deref(),
        Some("fixture"),
        "the true execution version probe must succeed"
    );
    assert!(true_result.is_trusted_success());
    assert_eq!(
        true_result.artifact_digest_at_execution.as_deref(),
        true_result
            .plan
            .binding
            .as_ref()
            .and_then(|binding| binding.input_digests().first())
            .map(String::as_str)
    );
    let cert = true_row
        .certificate
        .as_ref()
        .expect("true statement should receive a certificate");
    assert_eq!(
        cert.obligation_digest.as_deref(),
        Some(
            true_bundle.obligations()[0]
                .digest()
                .expect("valid")
                .as_str()
        )
    );
}

#[cfg(unix)]
#[test]
fn a_missing_input_is_a_failure_not_a_run() {
    let _data = sh::acquire();
    let root = temp_dir("missing_input");
    let missing = root.join("missing.smt2");
    let script = "root=${0%/*}; if [ \"$root\" = \"$0\" ]; then root=.; fi; [ -n \"$root\" ] && [ -d \"$root\" ] || exit 43\ntouch \"$root/marker\" || exit $?\nprintf 'unsat\\n'\nexit 0\n";
    let tool = legacy_tool(script);
    let marker = tool.with_file_name("marker");
    let plan = InvocationPlan {
        kind: CommandKind::Smt,
        executable: tool.to_str().expect("fixture path UTF-8").into(),
        args: vec![missing.to_str().expect("missing path UTF-8").into()],
        working_directory: None,
        input_files: vec![missing.to_str().expect("missing path UTF-8").into()],
        obligation_id: Some(0),
        binding: None,
    };
    let result = LocalProcessRunner::new().run(&plan);
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert!(
        result.stderr.contains("artifact missing"),
        "unexpected stderr: {}",
        result.stderr
    );
    assert!(!marker.exists(), "the fixture must not have been spawned");
}

#[test]
fn a_lean_module_name_is_one_path_component() {
    for (index, name) in ["A/B", "../Other", ".", ""].iter().enumerate() {
        let root = temp_dir(&format!("module_name_{index}"));
        let layout = ArtifactLayout::new(&root);
        let bundle = bundle_of(named_goal("same", true));
        let result = write_bundle_artifacts(
            &bundle,
            &layout,
            name,
            &SmtConfig::default(),
            &LeanConfig::default(),
        );
        assert!(
            matches!(result, Err(ArtifactError::InvalidModuleName(_))),
            "module name {name:?} should be refused, got {result:?}"
        );
        assert!(!root.join("Other.lean").exists());
        assert_eq!(fs::read_dir(&root).expect("root readable").count(), 0);
    }
}

#[cfg(unix)]
#[test]
fn the_report_has_no_module_fallback() {
    let _data = sh::acquire();
    let root = temp_dir("module_fallback");
    let layout = ArtifactLayout::new(&root);
    let false_bundle = bundle_of(named_goal("same", false));
    let true_bundle = bundle_of(named_goal("same", true));
    let tool = legacy_tool(
        "fx() { echo \"fixture-failure: $1\" >&2; exit 97; }\n\
         if [ \"$1\" = \"--version\" ]; then echo fixture || fx echo; exit 0; fi\n\
         grep -q ' : True := by' \"$1\"\n\
         status=$?\n\
         if [ \"$status\" -eq 0 ]; then exit 0; elif [ \"$status\" -eq 1 ]; then echo 'error: false theorem' || fx echo; exit 1; else fx \"grep status $status\"; fi\n",
    );
    let lean = LeanConfig::new(tool.to_str().expect("fixture path UTF-8"));
    let mut batch =
        write_bundle_artifacts(&false_bundle, &layout, "Demo", &SmtConfig::default(), &lean)
            .expect("false artifacts should be written");
    batch.plans.retain(|plan| plan.kind == CommandKind::Lean);
    let module_path = batch
        .records
        .iter()
        .find(|record| record.path.ends_with("Demo.lean"))
        .expect("module record should exist")
        .path
        .clone();

    let first = execute_report(&false_bundle, &batch, &LocalProcessRunner::new());
    let first_lean = first
        .lean_module
        .as_ref()
        .and_then(|module| module.result.as_ref())
        .expect("lean module should have a result");
    common::execution::assert_process_failure(
        first_lean,
        1,
        "error: false theorem\n",
        ExecutionStatus::Failure,
        "no module fallback first control",
    );
    assert_eq!(first_lean.status, ExecutionStatus::Failure);
    assert_eq!(
        first_lean.backend_version.as_deref(),
        Some("fixture"),
        "the Lean control version probe must succeed"
    );
    assert_eq!(
        first_lean.exit_code,
        Some(1),
        "grep no-match must be the intended Lean failure, not grep error"
    );
    assert!(first_lean.stdout.contains("error: false theorem"));
    assert!(!first_lean.is_trusted_success());
    assert!(first.obligations[0].lean_certificate.is_none());
    assert!(
        first
            .lean_module
            .as_ref()
            .and_then(|module| module.certificate.as_ref())
            .is_none()
    );

    let true_source = export_lean_bundle("Demo", &true_bundle).expect("true bundle exports");
    fs::write(&module_path, true_source).expect("module should be rewritten");

    let second = execute_report(&false_bundle, &batch, &LocalProcessRunner::new());
    let second_lean = second
        .lean_module
        .as_ref()
        .and_then(|module| module.result.as_ref())
        .expect("lean module should have a result");
    assert_eq!(second_lean.status, ExecutionStatus::Failure);
    assert_eq!(second_lean.exit_code, None);
    assert_eq!(second_lean.stdout, "");
    assert_eq!(
        second_lean.exit_code, None,
        "changed source must be refused before spawning the checker"
    );
    assert!(!second_lean.is_trusted_success());
    assert_ne!(
        second_lean.artifact_digest_at_execution.as_deref(),
        second_lean
            .plan
            .binding
            .as_ref()
            .and_then(|binding| binding.input_digests().first())
            .map(String::as_str)
    );
    assert!(second.obligations[0].lean_certificate.is_none());
    assert!(
        second
            .lean_module
            .as_ref()
            .and_then(|module| module.certificate.as_ref())
            .is_none()
    );
}

#[cfg(unix)]
#[test]
fn an_unbound_plan_yields_no_certificate() {
    // A synthetic safe unbound result is unobserved and can never certify.
    let obligation = named_goal("unbound", true);
    let plan = InvocationPlan::smt(&SmtConfig::default(), "never-read.smt2")
        .expect("UTF-8 path should build a plan");
    let result = ExecutionResult::from_fields(ExecutionResultFields {
        plan,
        status: ExecutionStatus::Unsat,
        stdout: "unsat".into(),
        stderr: String::new(),
        exit_code: Some(0),
        backend_version: None,
        smt_output: Some(parse_smt_output("unsat", "")),
        lean_output: None,
        artifact_digest_at_execution: None,
        output_truncated: false,
    });
    assert!(result.is_trusted_success());
    assert_eq!(
        result.certificate_for(0, &obligation),
        Err(TrustError::Unobserved)
    );

    // A real unbound local invocation is observed but reaches Unbound.
    let _data = sh::acquire();
    let tool = legacy_tool("printf 'unsat\n'\nexit 0\n");
    let real_plan = InvocationPlan {
        kind: CommandKind::Smt,
        executable: tool.to_str().expect("fixture path UTF-8").into(),
        args: Vec::new(),
        working_directory: None,
        input_files: Vec::new(),
        obligation_id: Some(0),
        binding: None,
    };
    let real = LocalProcessRunner::new().run(&real_plan);
    sh::cleanup();
    common::execution::assert_smt(
        &real,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "unbound local control",
    );
    assert!(real.is_observed());
    assert!(real.is_trusted_success());
    assert_eq!(
        real.certificate_for(0, &obligation),
        Err(TrustError::Unbound)
    );
}
