// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(all(feature = "std", unix))]

use std::{
    ffi::OsString,
    fs,
    os::unix::ffi::OsStringExt,
    path::{Path, PathBuf},
};

use karpal_verify::{
    ArtifactError, ArtifactLayout, HasIdentity, InvocationError, InvocationPlan, KaniConfig,
    LeanConfig, LeanDriver, Obligation, ObligationBundle, Origin, SmtConfig, Term,
    VerificationSession, VerificationTier, dry_run_bundle_artifacts, write_bundle_artifacts,
};

fn temp_root(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("karpal-verify-paths-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp root should be created");
    dir
}

fn one_obligation() -> ObligationBundle {
    ObligationBundle::new("demo", Origin::new("demo", "paths")).with(Obligation::for_property::<
        HasIdentity,
    >(
        "law",
        Origin::new("demo", "law"),
        VerificationTier::External,
        Term::bool(true),
    ))
}

fn bad_component() -> OsString {
    OsString::from_vec(vec![0xff])
}

fn assert_session_error(bundle: &ObligationBundle, layout: ArtifactLayout) {
    let session = VerificationSession::new(bundle.clone(), layout, "Demo");
    let error = session
        .dry_run_report()
        .expect_err("a non-UTF-8 layout must be a session error");
    assert!(
        error.to_string().contains("not valid UTF-8"),
        "unexpected session error: {error}"
    );
}

#[test]
fn a_non_utf8_root_is_a_typed_error_from_every_entry_point() {
    let base = temp_root("root");
    let bad_root = base.join(bad_component());
    let layout = ArtifactLayout::new(&bad_root);
    let bundle = one_obligation();

    assert_eq!(
        dry_run_bundle_artifacts(
            &bundle,
            &layout,
            "Demo",
            &SmtConfig::default(),
            &LeanConfig::default(),
        ),
        Err(ArtifactError::NonUtf8Root)
    );
    assert_eq!(
        write_bundle_artifacts(
            &bundle,
            &layout,
            "Demo",
            &SmtConfig::default(),
            &LeanConfig::default(),
        ),
        Err(ArtifactError::NonUtf8Root)
    );
    assert_session_error(&bundle, layout);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn a_non_utf8_subdirectory_is_a_typed_error() {
    let base = temp_root("subdir");
    let bundle = one_obligation();

    for field in ["smt_dir", "lean_dir", "kani_dir"] {
        let root = base.join(field);
        fs::create_dir_all(&root).expect("field root should be created");
        let mut layout = ArtifactLayout::new(&root);
        let bad = root.join(bad_component());
        match field {
            "smt_dir" => layout.smt_dir = bad,
            "lean_dir" => layout.lean_dir = bad,
            "kani_dir" => layout.kani_dir = bad,
            _ => unreachable!(),
        }
        let expected = Err(ArtifactError::NonUtf8Dir { field });
        let dry = dry_run_bundle_artifacts(
            &bundle,
            &layout,
            "Demo",
            &SmtConfig::default(),
            &LeanConfig::default(),
        );
        assert_eq!(dry, expected, "dry run for {field}");
        let written = write_bundle_artifacts(
            &bundle,
            &layout,
            "Demo",
            &SmtConfig::default(),
            &LeanConfig::default(),
        );
        assert_eq!(written, expected, "write for {field}");
        let session = VerificationSession::new(bundle.clone(), layout, "Demo");
        assert!(session.dry_run_report().is_err(), "session for {field}");
    }
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn plan_builders_reject_non_utf8_paths() {
    let base = temp_root("plans");
    let bad_path = base.join(bad_component());
    let bad_file = bad_path.join("script.smt2");

    assert!(matches!(
        InvocationPlan::smt(&SmtConfig::default(), &bad_path),
        Err(InvocationError::NonUtf8Path { role: "script", .. })
    ));
    assert!(matches!(
        InvocationPlan::lean(&LeanConfig::default(), &bad_path),
        Err(InvocationError::NonUtf8Path { role: "module", .. })
    ));
    assert!(matches!(
        InvocationPlan::kani(&KaniConfig::default(), &bad_path, "harness"),
        Err(InvocationError::NonUtf8Path {
            role: "harness",
            ..
        })
    ));

    assert!(matches!(
        InvocationPlan::smt(&SmtConfig::default(), &bad_file),
        Err(InvocationError::NonUtf8Path {
            role: "working directory",
            ..
        })
    ));
    assert!(matches!(
        InvocationPlan::lean(&LeanConfig::default(), &bad_file),
        Err(InvocationError::NonUtf8Path {
            role: "working directory",
            ..
        })
    ));
    assert!(matches!(
        InvocationPlan::kani(&KaniConfig::default(), &bad_file, "harness"),
        Err(InvocationError::NonUtf8Path {
            role: "working directory",
            ..
        })
    ));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn lake_env_and_invalid_config_constructors_preserve_non_utf8_path_errors() {
    let base = temp_root("lake_non_utf8_constructor");
    let bad_path = base.join(bad_component());
    let bad_module = bad_path.join("K.lean");
    let lake = LeanConfig::default()
        .with_driver(LeanDriver::LakeEnv)
        .with_lake_executable("/bin/true");
    assert!(matches!(
        InvocationPlan::lean(&lake, &bad_module),
        Err(InvocationError::NonUtf8Path { role: "module", .. })
    ));
    assert!(matches!(
        InvocationPlan::lean_in_project(&lake, &bad_module, &base),
        Err(InvocationError::NonUtf8Path { role: "module", .. })
    ));
    let invalid_smt = SmtConfig::new("z3").with_arg("--unsupported");
    assert!(matches!(
        InvocationPlan::smt(&invalid_smt, &bad_path),
        Err(InvocationError::NonUtf8Path { role: "script", .. })
    ));
    let invalid_kani = KaniConfig::new("kani").with_arg("--unsupported");
    assert!(matches!(
        InvocationPlan::kani(&invalid_kani, &bad_path, "harness"),
        Err(InvocationError::NonUtf8Path {
            role: "harness",
            ..
        })
    ));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn artifact_plans_propagate_invocation_errors() {
    let base = temp_root("propagate");
    let bundle = one_obligation();
    let mut layout = ArtifactLayout::new(&base);
    layout.kani_dir = base.join(bad_component());

    // Layout validation rejects the non-UTF-8 directory before plan building.
    let written = write_bundle_artifacts(
        &bundle,
        &layout,
        "Demo",
        &SmtConfig::default(),
        &LeanConfig::default(),
    );
    assert_eq!(
        written,
        Err(ArtifactError::NonUtf8Dir { field: "kani_dir" })
    );

    // The Invocation variant carries a plan-builder path error through the
    // public conversion.
    let invocation = InvocationPlan::kani(
        &KaniConfig::default(),
        base.join(bad_component()).join("harness.rs"),
        "harness",
    )
    .expect_err("non-UTF-8 harness path must fail");
    let artifact_error: ArtifactError = invocation.into();
    assert!(matches!(
        artifact_error,
        ArtifactError::Invocation(InvocationError::NonUtf8Path {
            role: "working directory",
            ..
        })
    ));
    let _ = fs::remove_dir_all(&base);
}

#[allow(dead_code)]
fn _path_marker(_: &Path) {}
