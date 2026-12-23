// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "alloc")]

#[cfg(feature = "std")]
mod common;

#[cfg(feature = "std")]
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, OnceLock},
};

use karpal_verify::{
    AlgebraicSignature, Obligation, Origin, Sort, export_lean_module, export_smt_obligation,
};
#[cfg(feature = "std")]
use karpal_verify::{
    ArtifactLayout, DryRunner, LeanManifest, LeanManifestReportFiles, LeanProject,
    ObligationBundle, VerificationSession,
};
#[cfg(feature = "amari")]
use karpal_verify::{StatisticalBound, verify_rare_event};

#[derive(Clone, Copy)]
enum GoldenFixture {
    GroupLeftInverseSmt,
    LeftDistributivityLean,
    #[cfg(feature = "std")]
    LeanManifestJson,
    #[cfg(feature = "std")]
    VerificationReportJson,
    #[cfg(feature = "std")]
    VerificationReportMarkdown,
    #[cfg(feature = "std")]
    LeanDiagnosticsJson,
    #[cfg(feature = "std")]
    #[cfg(feature = "amari")]
    ThreeTierReportJson,
    #[cfg(feature = "std")]
    #[cfg(feature = "amari")]
    ThreeTierReportMarkdown,
}

fn golden(fixture: GoldenFixture) -> &'static str {
    match fixture {
        GoldenFixture::GroupLeftInverseSmt => include_str!("golden/group_left_inverse.smt2"),
        GoldenFixture::LeftDistributivityLean => {
            include_str!("golden/left_distributivity.lean")
        }
        #[cfg(feature = "std")]
        GoldenFixture::LeanManifestJson => include_str!("golden/lean_manifest.json"),
        #[cfg(feature = "std")]
        GoldenFixture::VerificationReportJson => {
            include_str!("golden/verification_report.json")
        }
        #[cfg(feature = "std")]
        GoldenFixture::VerificationReportMarkdown => {
            include_str!("golden/verification_report.md")
        }
        #[cfg(feature = "std")]
        GoldenFixture::LeanDiagnosticsJson => include_str!("golden/lean_diagnostics.json"),
        #[cfg(feature = "std")]
        #[cfg(feature = "amari")]
        GoldenFixture::ThreeTierReportJson => include_str!("golden/three_tier_report.json"),
        #[cfg(feature = "std")]
        #[cfg(feature = "amari")]
        GoldenFixture::ThreeTierReportMarkdown => include_str!("golden/three_tier_report.md"),
    }
}

#[cfg(feature = "std")]
fn golden_root_guard() -> MutexGuard<'static, ()> {
    static GOLDEN_ROOT_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    GOLDEN_ROOT_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .expect("golden root lock should not be poisoned")
}

#[cfg(feature = "std")]
const LEGACY_GOLDEN_ROOT: &str = "target/karpal-verify-golden";

/// The production Markdown renderer escapes the legacy root's hyphens as
/// `&#45;`; the owned root appends digits to the same legacy leaf, so the
/// rendered form differs only by those digits.
#[cfg(feature = "std")]
const MARKDOWN_LEGACY_GOLDEN_ROOT: &str = "target/karpal&#45;verify&#45;golden";

#[cfg(feature = "std")]
fn golden_root() -> common::fixture::OwnedFixtureDir {
    fs::create_dir_all("target").expect("golden parent target directory should exist");
    let pid = std::process::id();
    common::fixture::claim_unique("golden", |id| {
        PathBuf::from(format!("{LEGACY_GOLDEN_ROOT}{pid}{id}"))
    })
}

#[cfg(feature = "std")]
fn golden_suffix(root: &Path) -> &str {
    let actual = root
        .to_str()
        .expect("golden fixture root path should be UTF-8");
    let suffix = actual
        .strip_prefix(LEGACY_GOLDEN_ROOT)
        .expect("golden root must keep the legacy leaf as its prefix");
    assert!(
        !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit()),
        "golden root suffix must be one or more digits: {actual}"
    );
    suffix
}

#[cfg(feature = "std")]
fn expected_golden(golden: &str, root: &Path, markdown: bool) -> String {
    let suffix = golden_suffix(root);
    if markdown {
        golden
            .replace(
                MARKDOWN_LEGACY_GOLDEN_ROOT,
                &format!("{MARKDOWN_LEGACY_GOLDEN_ROOT}{suffix}"),
            )
            .replace(LEGACY_GOLDEN_ROOT, &format!("{LEGACY_GOLDEN_ROOT}{suffix}"))
    } else {
        let actual = root
            .to_str()
            .expect("golden fixture root path should be UTF-8");
        let escaped_actual = karpal_verify::json::escape_string(actual);
        golden.replace(LEGACY_GOLDEN_ROOT, &escaped_actual)
    }
}

#[test]
fn smt_export_for_group_left_inverse_matches_expected_shape() {
    let sig = AlgebraicSignature::group(Sort::Int, "combine", "e", "inv");
    let obligation = Obligation::left_inverse_in(
        "group_left_inverse",
        Origin::new("karpal-algebra", "Group for i32"),
        &sig,
    )
    .expect("roles should resolve");

    let rendered = export_smt_obligation(&obligation).expect("valid obligation should export");

    assert_eq!(rendered, golden(GoldenFixture::GroupLeftInverseSmt));
}

#[test]
fn lean_export_for_semiring_left_distributivity_matches_expected_shape() {
    let sig = AlgebraicSignature::semiring(Sort::Int, "add", "mul", "zero", "one");
    let obligation = Obligation::left_distributivity_in(
        "left/distributivity",
        Origin::new("karpal-algebra", "Semiring for i32"),
        &sig,
    )
    .expect("roles should resolve");

    let rendered =
        export_lean_module("KarpalVerify", &[obligation]).expect("valid obligation should export");

    assert_eq!(rendered, golden(GoldenFixture::LeftDistributivityLean));
}

#[cfg(feature = "std")]
#[test]
fn lean_manifest_json_matches_expected_shape() {
    let obligation = Obligation::associativity(
        "sum_assoc",
        Origin::new("karpal-algebra", "Semigroup for Sum<i32>"),
        Sort::Int,
        "combine",
    );
    let export = karpal_verify::Lean4::export("KarpalVerify", &[obligation])
        .expect("valid obligation should export");
    let project = LeanProject::for_export(&export);
    let manifest = LeanManifest::from_export(&export, &project).with_report_files(
        LeanManifestReportFiles::new("target/verify/report.json", "target/verify/report.md")
            .with_lean_diagnostics_json_path("target/verify/report.lean-diagnostics.json"),
    );

    assert_eq!(manifest.to_json(), golden(GoldenFixture::LeanManifestJson));
}

#[cfg(feature = "std")]
#[test]
fn verification_report_json_files_match_expected_shape() {
    let _guard = golden_root_guard();
    let root = golden_root();
    let sig = AlgebraicSignature::monoid(Sort::Int, "combine", "e");
    let bundle = ObligationBundle::monoid_in(
        "sum_monoid",
        Origin::new("karpal-core", "Monoid for Sum<i32>"),
        &sig,
    )
    .expect("roles should resolve");
    let output = VerificationSession::new(bundle, ArtifactLayout::new(root.path()), "KarpalVerify")
        .with_report_stem("summary")
        .verify_with_ci_outputs(&DryRunner)
        .expect("ci outputs should be written");

    let report_json =
        fs::read_to_string(&output.report_files.json_path).expect("report json should be readable");
    let report_markdown = fs::read_to_string(&output.report_files.markdown_path)
        .expect("report markdown should be readable");
    let diagnostics_json = fs::read_to_string(
        output
            .report_files
            .lean_diagnostics_json_path
            .as_deref()
            .expect("lean diagnostics path should be present"),
    )
    .expect("lean diagnostics json should be readable");

    assert_eq!(
        report_json
            .matches("\"kani\":{\"status\":\"unrun\",\"outcome\":\"unrun\"")
            .count(),
        3,
        "opaque Kani rows must serialize as unrun"
    );
    assert!(
        !report_json.contains("/kani/"),
        "opaque rows must not carry Kani artifact paths"
    );
    assert_eq!(
        report_markdown.matches("| unrun (trusted=false").count(),
        3,
        "opaque Kani cells must render as unrun"
    );
    assert_eq!(
        report_json,
        expected_golden(
            golden(GoldenFixture::VerificationReportJson),
            root.path(),
            false
        )
    );
    assert_eq!(
        report_markdown,
        expected_golden(
            golden(GoldenFixture::VerificationReportMarkdown),
            root.path(),
            true
        )
    );
    assert_eq!(
        diagnostics_json,
        expected_golden(
            golden(GoldenFixture::LeanDiagnosticsJson),
            root.path(),
            false
        )
    );
}

#[cfg(feature = "amari")]
#[test]
fn three_tier_report_sidecars_match_expected_shape() {
    let _guard = golden_root_guard();
    let root = golden_root();
    let sig = AlgebraicSignature::monoid(Sort::Int, "combine", "e");
    let bundle = ObligationBundle::monoid_in(
        "sum_monoid",
        Origin::new("karpal-core", "Monoid for Sum<i32>"),
        &sig,
    )
    .expect("roles should resolve");
    let statistical = verify_rare_event(
        &bundle.obligations()[0],
        &StatisticalBound::new(0.05).with_samples(128),
        || false,
    );
    let output = VerificationSession::new(bundle, ArtifactLayout::new(root.path()), "KarpalVerify")
        .with_report_stem("summary")
        .with_statistical_verification(statistical)
        .verify_with_ci_outputs(&DryRunner)
        .expect("ci outputs should be written");

    let three_tier_json = fs::read_to_string(
        output
            .report_files
            .three_tier_json_path
            .as_deref()
            .expect("three-tier json path should be present"),
    )
    .expect("three-tier json should be readable");
    let three_tier_markdown = fs::read_to_string(
        output
            .report_files
            .three_tier_markdown_path
            .as_deref()
            .expect("three-tier markdown path should be present"),
    )
    .expect("three-tier markdown should be readable");

    assert_eq!(
        three_tier_json,
        expected_golden(
            golden(GoldenFixture::ThreeTierReportJson),
            root.path(),
            false
        )
    );
    assert_eq!(
        three_tier_markdown,
        expected_golden(
            golden(GoldenFixture::ThreeTierReportMarkdown),
            root.path(),
            true
        )
    );
}
