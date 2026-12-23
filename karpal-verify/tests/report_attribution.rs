// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]

mod common;

#[cfg(unix)]
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

#[cfg(unix)]
use karpal_verify::{
    ArtifactLayout, CommandKind, DryRunner, ExecutionAuthority, ExecutionResult, ExecutionStatus,
    HasIdentity, InvocationPlan, LeanConfig, LocalProcessRunner, OUTPUT_CAP, Obligation,
    ObligationBundle, Origin, SlotCheck, SmtConfig, Term, VerificationReport, VerificationSession,
    VerificationTier, VerifierRunner, dry_run_bundle_artifacts, dry_run_report, execute_report,
    export_lean_bundle_structured, write_bundle_artifacts,
};

#[cfg(unix)]
struct SentinelAlloc;

#[cfg(unix)]
static SENTINEL_ALLOCS: AtomicUsize = AtomicUsize::new(0);

#[cfg(unix)]
unsafe impl std::alloc::GlobalAlloc for SentinelAlloc {
    unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
        if layout.size() == 65437 {
            SENTINEL_ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        unsafe { std::alloc::System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: std::alloc::Layout) {
        unsafe { std::alloc::System.dealloc(ptr, layout) }
    }
}

#[cfg(unix)]
#[global_allocator]
static ATTRIBUTION_ALLOCATOR: SentinelAlloc = SentinelAlloc;

#[cfg(unix)]
fn temp_dir(label: &str) -> common::fixture::OwnedFixtureDir {
    let pid = std::process::id();
    common::fixture::claim_unique("report-attribution", |id| {
        let base = format!("karpal-verify-attribution-{label}-{pid}");
        std::env::temp_dir().join(common::fixture::candidate_name(&base, id))
    })
}

#[cfg(unix)]
fn two_row_bundle() -> ObligationBundle {
    let origin = Origin::new("karpal-verify-tests", "u34");
    let law = |name: &str| {
        Obligation::for_property::<HasIdentity>(
            name,
            origin.clone(),
            VerificationTier::External,
            Term::bool(true),
        )
    };
    ObligationBundle::new("u34", origin.clone())
        .with(law("alpha"))
        .with(law("beta"))
}

#[cfg(unix)]
fn reverse_bundle() -> ObligationBundle {
    let pair = two_row_bundle();
    let obligations = pair.obligations();
    ObligationBundle::new("u34", Origin::new("karpal-verify-tests", "u34"))
        .with(obligations[1].clone())
        .with(obligations[0].clone())
}

#[cfg(unix)]
fn write_tool(root: &Path, name: &str, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = root.join(name);
    fs::write(
        &path,
        format!(
            "#!/bin/sh\nset -e\ncase \"$1\" in --version|-version) echo 'fixture 1'; exit 0;; esac\n{body}"
        ),
    )
    .expect("fixture tool write");
    let mut permissions = fs::metadata(&path).expect("metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&path, permissions).expect("chmod");
    path
}

#[cfg(unix)]
struct Fixture {
    _root: common::fixture::OwnedFixtureDir,
    report: VerificationReport,
    alpha_line: usize,
    beta_line: usize,
    alpha_span: (usize, usize),
    beta_span: (usize, usize),
    alpha_witness: String,
    beta_witness: String,
}

#[cfg(unix)]
fn fixture_for_bundle<F>(label: &str, bundle: ObligationBundle, make_output: F) -> Fixture
where
    F: FnOnce(usize, usize) -> String,
{
    let root = temp_dir(label);
    let export = export_lean_bundle_structured("M", &bundle).expect("canonical export");
    let alpha = export
        .theorem_for_obligation("alpha")
        .expect("alpha theorem");
    let beta = export.theorem_for_obligation("beta").expect("beta theorem");
    let alpha_line = alpha.declaration_start_line;
    let beta_line = beta.declaration_start_line;
    let alpha_span = (alpha.declaration_start_line, alpha.declaration_end_line);
    let beta_span = (beta.declaration_start_line, beta.declaration_end_line);
    let alpha_witness = alpha.witness_ref("M");
    let beta_witness = beta.witness_ref("M");
    let lean_stdout = make_output(alpha_line, beta_line);

    let smt_tool = write_tool(
        root.path(),
        "smt-tool.sh",
        "cat \"$1\" >/dev/null || exit $?\nprintf 'unsat\\n'\nexit 0\n",
    );
    fs::write(root.path().join("lean-output"), format!("{lean_stdout}\n"))
        .expect("lean fixture output should be written");
    let lean_tool = write_tool(
        root.path(),
        "lean-tool.sh",
        "cat \"$1\" >/dev/null || exit $?\ncat \"${0%/*}/lean-output\" || exit $?\nexit 0\n",
    );
    let kani_tool = write_tool(
        root.path(),
        "kani-tool.sh",
        "cat \"$3\" >/dev/null || exit $?\nprintf 'VERIFICATION:- SUCCESSFUL\\n'\nexit 0\n",
    );
    let mut artifacts = write_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(root.path().join("artifacts")),
        "M",
        &SmtConfig::new(smt_tool.to_str().expect("utf8")),
        &LeanConfig::new(lean_tool.to_str().expect("utf8")),
    )
    .expect("write artifacts");
    for plan in &mut artifacts.plans {
        if plan.kind == CommandKind::Kani {
            plan.executable = kani_tool.to_str().expect("utf8").into();
        }
    }
    let report = execute_report(&bundle, &artifacts, &LocalProcessRunner::new());
    common::execution::assert_fixture_report_controls(
        &report,
        &lean_stdout,
        "fixture report controls",
    );
    Fixture {
        _root: root,
        report,
        alpha_line,
        beta_line,
        alpha_span,
        beta_span,
        alpha_witness,
        beta_witness,
    }
}

#[cfg(unix)]
fn fixture_with<F>(label: &str, make_output: F) -> Fixture
where
    F: FnOnce(usize, usize) -> String,
{
    let fixture = fixture_for_bundle(label, two_row_bundle(), make_output);
    assert_eq!(fixture.alpha_line, 5, "contract alpha line");
    assert_eq!(fixture.alpha_span, (5, 6), "contract alpha span");
    assert_eq!(fixture.beta_line, 10, "contract beta line");
    assert_eq!(fixture.beta_span, (10, 11), "contract beta span");
    fixture
}

#[cfg(unix)]
fn reverse_fixture<F>(label: &str, make_output: F) -> Fixture
where
    F: FnOnce(usize, usize) -> String,
{
    fixture_for_bundle(label, reverse_bundle(), make_output)
}

#[cfg(unix)]
fn alpha_message() -> &'static str {
    "theorem «M».«alpha» failed"
}

#[cfg(unix)]
fn alpha_warning(alpha_line: usize) -> String {
    format!("M.lean:{alpha_line}:1: warning: {}", alpha_message())
}

#[cfg(unix)]
fn warning_fixture(label: &str) -> Fixture {
    fixture_with(label, |alpha_line, _| alpha_warning(alpha_line))
}

#[cfg(unix)]
fn parsed_json(value: &str) -> serde_json::Value {
    serde_json::from_str(value).expect("valid report json")
}

#[cfg(unix)]
fn row_tuple(report: &VerificationReport) -> (usize, usize, usize, usize, bool) {
    (
        report.executed_count(),
        report.success_count(),
        report.failure_count(),
        report.unrun_count(),
        report.is_success(),
    )
}

#[cfg(unix)]
fn theorem_mapping_refusal() -> SlotCheck {
    SlotCheck::WrongSlot("theorem mapping".into())
}

#[cfg(unix)]
fn assert_swap_refusal(report: &VerificationReport, warning: &str) {
    let refusal = theorem_mapping_refusal();
    assert_eq!(report.module_check(), refusal);
    for row in &report.obligations {
        assert_eq!(report.lean_check_for(row), refusal);
    }
    assert_eq!(row_tuple(report), (2, 0, 2, 0, false));

    let details = report.failed_backend_details();
    assert_eq!(
        details.len(),
        2,
        "exactly two row Lean detail entries: {details:?}"
    );
    for (index, failure) in details.iter().enumerate() {
        let expected_name = if index == 0 { "alpha" } else { "beta" };
        assert_eq!(failure.backend, "lean");
        assert_eq!(failure.obligation_id, Some(index));
        assert_eq!(failure.name, expected_name);
        assert_eq!(failure.reason, "theorem mapping");
    }

    let json = parsed_json(&report.to_json());
    assert_eq!(json["is_success"], false);
    assert_eq!(json["success_count"], 0);
    assert_eq!(json["failure_count"], 2);
    assert_eq!(json["executed_count"], 2);
    assert_eq!(json["unrun_count"], 0);
    for index in 0..2 {
        let row = &json["obligations"][index];
        assert_eq!(row["lean"]["reason"], "theorem mapping");
        assert_eq!(row["lean"]["outcome"], "failed");
        assert_eq!(row["lean"]["trusted"], false);
        assert_eq!(row["lean_certificate"], serde_json::Value::Null);
        assert_eq!(row["lean_theorem_ref"], serde_json::Value::Null);
        assert_eq!(row["lean_diagnostic_count"], 0);
        assert!(
            row["lean_diagnostics"]
                .as_array()
                .expect("diagnostic array")
                .is_empty()
        );
    }
    assert_eq!(json["lean_module"]["certificate"], serde_json::Value::Null);
    assert_eq!(json["lean_module"]["theorem_failure_count"], 0);
    assert!(
        json["lean_module"]["theorem_failures"]
            .as_array()
            .expect("theorem failures array")
            .is_empty()
    );
    assert_eq!(json["lean_module"]["reason"], "theorem mapping");
    assert_eq!(json["lean_module"]["diagnostic_count"], 1);
    assert_eq!(json["lean_module"]["diagnostics"][0], warning);
    assert_eq!(json["lean"]["reason"], "theorem mapping");
    assert_eq!(json["lean"]["outcome"], "failed");
    assert_eq!(json["lean"]["trusted"], false);

    let markdown = report.to_markdown();
    assert!(markdown.contains("- Failures: 2"));
    assert!(markdown.contains("- is_success=false"));
    assert!(markdown.contains("Lean diagnostics: 1"));
    assert!(markdown.contains("Lean theorem failures: 0"));
    assert!(markdown.contains("Lean certificate: &#45;"));
    assert!(!markdown.contains("reason=not checking"));
    assert!(markdown.matches("reason=theorem mapping").count() >= 2);
}

#[cfg(unix)]
fn assert_row_mutation_refusal(report: &VerificationReport) {
    let refusal = theorem_mapping_refusal();
    assert_eq!(report.module_check(), refusal);
    for row in &report.obligations {
        assert_eq!(report.lean_check_for(row), refusal);
    }
    assert_eq!(row_tuple(report), (2, 0, 2, 0, false));
    let json = parsed_json(&report.to_json());
    assert_eq!(json["is_success"], false);
    for index in 0..2 {
        let row = &json["obligations"][index];
        assert_eq!(row["lean"]["reason"], "theorem mapping");
        assert_eq!(row["lean_certificate"], serde_json::Value::Null);
        assert_eq!(row["lean_theorem_ref"], serde_json::Value::Null);
        assert_eq!(row["lean_diagnostic_count"], 0);
        assert!(
            row["lean_diagnostics"]
                .as_array()
                .expect("diagnostic array")
                .is_empty()
        );
    }
    assert_eq!(json["lean_module"]["theorem_failure_count"], 0);
    assert!(
        json["lean_module"]["theorem_failures"]
            .as_array()
            .expect("theorem failures array")
            .is_empty()
    );
}

#[cfg(unix)]
#[test]
fn swapped_theorem_map_fails_closed_without_reattribution() {
    let fixture = warning_fixture("swap");
    let warning = alpha_message().to_string();
    assert_eq!(fixture.alpha_line, 5, "contract alpha physical line");
    assert_eq!(fixture.beta_line, 10, "contract beta physical line");
    assert_eq!(fixture.alpha_span, (5, 6), "contract alpha span");
    assert_eq!(fixture.beta_span, (10, 11), "contract beta span");
    assert_eq!(
        fixture
            .report
            .lean_module
            .as_ref()
            .and_then(|module| module.result.as_ref())
            .expect("module result")
            .stdout,
        format!("M.lean:5:1: warning: {warning}\n"),
        "exact contract diagnostic oracle"
    );
    assert!(fixture.report.is_success());
    assert_eq!(row_tuple(&fixture.report), (2, 2, 0, 0, true));
    let baseline_json = parsed_json(&fixture.report.to_json());
    assert_eq!(
        baseline_json["obligations"][0]["lean_diagnostics"][0],
        warning
    );
    assert_eq!(
        baseline_json["lean_module"]["theorem_failures"][0],
        fixture.alpha_witness
    );

    let mut report = fixture.report.clone();
    let canonical = report
        .lean_module
        .as_ref()
        .expect("module")
        .theorems
        .clone();
    report
        .lean_module
        .as_mut()
        .expect("module")
        .theorems
        .swap(0, 1);

    assert_swap_refusal(&report, &warning);

    report.lean_module.as_mut().expect("module").theorems = canonical;
    assert_eq!(row_tuple(&report), (2, 2, 0, 0, true));
    assert!(matches!(report.module_check(), SlotCheck::Certified(_)));
    for row in &report.obligations {
        assert!(matches!(
            report.lean_check_for(row),
            SlotCheck::Certified(_)
        ));
    }
    let restored = parsed_json(&report.to_json());
    assert_eq!(restored["is_success"], true);
    assert_eq!(restored["obligations"][0]["lean_diagnostics"][0], warning);
    assert_eq!(
        restored["obligations"][0]["lean_theorem_ref"],
        fixture.alpha_witness
    );
    assert_eq!(
        restored["lean_module"]["theorem_failures"][0],
        fixture.alpha_witness
    );
    assert_eq!(restored["lean_module"]["certificate"]["backend"], "lean4");
}

#[cfg(unix)]
#[test]
fn row_identity_and_witness_substitution_fails() {
    let fixture = warning_fixture("row-identity");
    let beta_witness = fixture.beta_witness.clone();
    assert!(fixture.report.is_success());
    assert_eq!(
        fixture.report.to_json().matches(&beta_witness).count(),
        1,
        "beta witness appears only on beta row/module baseline"
    );

    // Duplicate beta's public row ID to alpha's canonical position 0.
    let mut duplicate_id = fixture.report.clone();
    duplicate_id.obligations[1].obligation_id = 0;
    assert_row_mutation_refusal(&duplicate_id);
    let json = parsed_json(&duplicate_id.to_json());
    assert_eq!(
        json["obligations"][1]["lean_theorem_ref"],
        serde_json::Value::Null,
        "duplicate row ID must not redirect alpha's witness/diagnostics to beta"
    );

    // Rename alpha's public obligation name to beta while canonical vector
    // equality is still true.
    let mut renamed = fixture.report.clone();
    renamed.obligations[0].obligation_name = "beta".into();
    assert_row_mutation_refusal(&renamed);
    let json = parsed_json(&renamed.to_json());
    assert_eq!(
        json["obligations"][0]["lean_theorem_ref"],
        serde_json::Value::Null
    );
    assert_ne!(
        json["obligations"][0]["lean_theorem_ref"],
        fixture.alpha_witness
    );

    // Replace alpha's displayed witness with beta's witness.
    let mut witness = fixture.report.clone();
    witness.obligations[0].lean_theorem_ref = Some(beta_witness.clone());
    assert_row_mutation_refusal(&witness);
    let json = parsed_json(&witness.to_json());
    assert_eq!(
        json["obligations"][0]["lean_theorem_ref"],
        serde_json::Value::Null,
        "substituted witness must not display beta under alpha"
    );
    assert_ne!(
        json["obligations"][0]["lean_theorem_ref"],
        fixture.beta_witness
    );
}

#[cfg(unix)]
#[test]
fn field_and_span_substitutions_fail() {
    let fixture = warning_fixture("fields");
    let warning = alpha_message().to_string();
    let canonical = fixture
        .report
        .lean_module
        .as_ref()
        .expect("module")
        .theorems
        .clone();

    let assert_control = |report: &VerificationReport| {
        assert_eq!(row_tuple(report), (2, 2, 0, 0, true));
        assert!(matches!(report.module_check(), SlotCheck::Certified(_)));
        let json = parsed_json(&report.to_json());
        assert_eq!(json["obligations"][0]["lean_diagnostics"][0], warning);
        assert_eq!(
            json["lean_module"]["theorem_failures"][0],
            fixture.alpha_witness
        );
    };
    assert_control(&fixture.report);

    type TheoremMutation = (
        &'static str,
        Box<dyn Fn(&mut Vec<karpal_verify::LeanTheorem>)>,
    );
    let mut mutations: Vec<TheoremMutation> = Vec::new();

    mutations.push((
        "obligation_name",
        Box::new(|theorems| {
            assert_eq!(theorems[0].obligation_name.len(), "alpha".len());
            theorems[0].obligation_name = "gamma".into();
        }),
    ));
    mutations.push((
        "property",
        Box::new(|theorems| {
            let original = theorems[0].property.clone();
            let replacement = if original.starts_with('X') { "Y" } else { "X" };
            theorems[0].property = format!("{replacement}{}", &original[1..]);
            assert_eq!(theorems[0].property.len(), original.len());
        }),
    ));
    mutations.push((
        "origin_summary",
        Box::new(|theorems| {
            let original = theorems[0].origin_summary.clone();
            let replacement = if original.starts_with('X') { "Y" } else { "X" };
            theorems[0].origin_summary = format!("{replacement}{}", &original[1..]);
            assert_eq!(theorems[0].origin_summary.len(), original.len());
        }),
    ));
    mutations.push((
        "declaration_start_line",
        Box::new(|theorems| {
            theorems[0].declaration_start_line += 1;
        }),
    ));
    mutations.push((
        "declaration_end_line",
        Box::new(|theorems| {
            theorems[0].declaration_end_line += 1;
        }),
    ));
    mutations.push((
        "theorem_name",
        Box::new(|theorems| {
            let original = theorems[0].theorem_name.clone();
            let replacement = if original.starts_with('X') { "Y" } else { "X" };
            theorems[0].theorem_name = format!("{replacement}{}", &original[1..]);
            assert_eq!(theorems[0].theorem_name.len(), original.len());
        }),
    ));
    mutations.push((
        "truncated_map",
        Box::new(|theorems| {
            theorems.pop();
        }),
    ));

    for (name, mutate) in mutations {
        let mut report = fixture.report.clone();
        let theorems = &mut report.lean_module.as_mut().expect("module").theorems;
        mutate(theorems);
        assert_eq!(
            report.module_check(),
            theorem_mapping_refusal(),
            "{name}: module refusal"
        );
        for row in &report.obligations {
            assert_eq!(
                report.lean_check_for(row),
                theorem_mapping_refusal(),
                "{name}: row refusal"
            );
        }
        assert_eq!(row_tuple(&report), (2, 0, 2, 0, false), "{name}");
        let json = parsed_json(&report.to_json());
        assert_eq!(json["is_success"], false, "{name}");
        for index in 0..2 {
            assert_eq!(
                json["obligations"][index]["lean_diagnostics"]
                    .as_array()
                    .expect("array")
                    .len(),
                0,
                "{name}: row {index} diagnostics"
            );
            assert_eq!(
                json["obligations"][index]["lean_certificate"],
                serde_json::Value::Null,
                "{name}: row {index} certificate"
            );
        }
        assert_eq!(
            json["lean_module"]["theorem_failure_count"], 0,
            "{name}: theorem failures"
        );
        assert_eq!(
            json["lean_module"]["diagnostics"][0], warning,
            "{name}: raw diagnostics stay visible"
        );
    }

    let mut restored = fixture.report.clone();
    restored.lean_module.as_mut().expect("module").theorems = canonical;
    assert_control(&restored);
}

#[cfg(unix)]
#[test]
fn receipt_statement_and_transcript_precedence_is_preserved() {
    let fixture = warning_fixture("precedence");
    let warning = alpha_message().to_string();

    // 1. Truncated obligations retain valid-prefix row certification while
    // the module refuses `statement`, not `theorem mapping`.
    let mut prefix = fixture.report.clone();
    prefix.obligations.truncate(1);
    assert!(
        matches!(
            prefix.lean_check_for(&prefix.obligations[0]),
            SlotCheck::Certified(_)
        ),
        "valid prefix row 0 remains certified"
    );
    assert_eq!(
        prefix.module_check(),
        SlotCheck::WrongSlot("statement".into())
    );
    let prefix_details = prefix.failed_backend_details();
    assert!(
        prefix_details.iter().any(|failure| {
            failure.backend == "lean"
                && failure.obligation_id.is_none()
                && failure.reason == "statement"
        }),
        "valid-prefix module statement refusal retained: {prefix_details:?}"
    );
    assert!(
        !prefix_details
            .iter()
            .any(|failure| failure.reason == "theorem mapping")
    );
    assert_eq!(row_tuple(&prefix), (1, 1, 0, 0, false));
    let prefix_json = parsed_json(&prefix.to_json());
    assert_eq!(prefix_json["lean_module"]["reason"], "statement");
    assert_eq!(prefix_json["lean_module"]["theorem_failure_count"], 0);

    // 2. Coordinated obligation/map/row replacement: canonical public map and
    // rows agree with the truncated obligations, but the binding anchor fails
    // (module statement) and attribution remains suppressed.
    let mut coordinated = fixture.report.clone();
    coordinated.obligations.truncate(1);
    let module = coordinated.lean_module.as_mut().expect("module");
    module.theorems.truncate(1);
    module.theorem_refs.truncate(1);
    assert_eq!(
        coordinated.module_check(),
        SlotCheck::WrongSlot("statement".into())
    );
    assert!(matches!(
        coordinated.lean_check_for(&coordinated.obligations[0]),
        SlotCheck::Certified(_)
    ));
    let coordinated_json = parsed_json(&coordinated.to_json());
    assert_eq!(coordinated_json["lean_module"]["reason"], "statement");
    assert_eq!(coordinated_json["lean_module"]["theorem_failure_count"], 0);
    assert!(
        coordinated_json["obligations"][0]["lean_diagnostics"]
            .as_array()
            .expect("array")
            .is_empty(),
        "coordinated unverifiable attribution must be suppressed"
    );
    assert_eq!(
        coordinated_json["lean_module"]["diagnostics"][0], warning,
        "raw module diagnostics remain independent"
    );

    // 3. Swapped map plus changed stdout retains `execution changed` and
    // never attributes the changed transcript through the inconsistent map.
    let mut changed_swapped = fixture.report.clone();
    changed_swapped
        .lean_module
        .as_mut()
        .expect("module")
        .theorems
        .swap(0, 1);
    let changed_warning_line = format!(
        "M.lean:{}:1: warning: changed alpha warning",
        fixture.alpha_line
    );
    let changed_warning = "changed alpha warning".to_string();
    changed_swapped
        .lean_module
        .as_mut()
        .expect("module")
        .result
        .as_mut()
        .expect("result")
        .stdout = changed_warning_line.clone();
    assert_eq!(
        changed_swapped.module_check(),
        SlotCheck::WrongSlot("execution changed".into())
    );
    assert_eq!(
        changed_swapped.lean_check_for(&changed_swapped.obligations[0]),
        SlotCheck::WrongSlot("execution changed".into())
    );
    let changed_swapped_json = parsed_json(&changed_swapped.to_json());
    assert_eq!(
        changed_swapped_json["obligations"][0]["lean"]["reason"],
        "execution changed"
    );
    assert!(
        changed_swapped_json["obligations"][0]["lean_diagnostics"]
            .as_array()
            .expect("array")
            .is_empty(),
        "inconsistent map must not attribute changed transcript"
    );
    assert_eq!(
        changed_swapped_json["lean_module"]["theorem_failure_count"],
        0
    );
    assert_eq!(
        changed_swapped_json["lean_module"]["diagnostics"][0], changed_warning,
        "raw changed transcript remains visible"
    );

    // 4. Genuine map still renders changed transcripts and U27 error
    // diagnostics.
    let mut changed_genuine = fixture.report.clone();
    changed_genuine
        .lean_module
        .as_mut()
        .expect("module")
        .result
        .as_mut()
        .expect("result")
        .stdout = changed_warning_line.clone();
    assert_eq!(
        changed_genuine.module_check(),
        SlotCheck::WrongSlot("execution changed".into())
    );
    let changed_genuine_json = parsed_json(&changed_genuine.to_json());
    assert_eq!(
        changed_genuine_json["obligations"][0]["lean_diagnostics"][0],
        changed_warning
    );
    assert!(
        changed_genuine_json["obligations"][1]["lean_diagnostics"]
            .as_array()
            .expect("array")
            .is_empty()
    );
    assert_eq!(
        changed_genuine_json["lean_module"]["theorem_failures"][0],
        fixture.alpha_witness
    );
    assert_eq!(
        changed_genuine_json["lean_module"]["diagnostics"][0],
        changed_warning
    );

    let error_fixture = fixture_with("u27-error", |alpha_line, _| {
        format!("M.lean:{alpha_line}:1: error: theorem «M».«alpha» failed")
    });
    assert_eq!(
        error_fixture.report.obligations[0].lean_diagnostics.len(),
        1
    );
    let error_json = parsed_json(&error_fixture.report.to_json());
    assert_eq!(
        error_json["obligations"][0]["lean_diagnostics"][0],
        alpha_message()
    );
    assert_eq!(
        error_json["lean_module"]["theorem_failures"][0],
        error_fixture.alpha_witness
    );
    assert_eq!(
        error_json["lean_module"]["diagnostics"][0],
        "theorem «M».«alpha» failed"
    );
    assert_eq!(error_json["lean_module"]["reason"], "not checking");
    assert_eq!(error_json["lean_module"]["outcome"], "failed");

    // 5. Failed, untrusted and changed executions keep their higher-priority
    // status even with inconsistent maps; attribution is still suppressed.
    let failed_fixture = fixture_with("failed-map", |alpha_line, _| {
        format!("M.lean:{alpha_line}:1: error: theorem «M».«alpha» failed")
    });
    let mut failed_swapped = failed_fixture.report.clone();
    failed_swapped
        .lean_module
        .as_mut()
        .expect("module")
        .theorems
        .swap(0, 1);
    assert_eq!(
        failed_swapped.module_check(),
        SlotCheck::WrongSlot("not checking".into())
    );
    assert_eq!(
        failed_swapped.lean_check_for(&failed_swapped.obligations[0]),
        SlotCheck::WrongSlot("not checking".into())
    );
    let failed_json = parsed_json(&failed_swapped.to_json());
    assert_eq!(failed_json["lean_module"]["reason"], "not checking");
    assert_eq!(failed_json["lean_module"]["theorem_failure_count"], 0);
    assert_eq!(
        failed_json["lean_module"]["diagnostics"][0],
        "theorem «M».«alpha» failed"
    );
    assert!(
        failed_json["obligations"][0]["lean_diagnostics"]
            .as_array()
            .expect("array")
            .is_empty()
    );

    // Genuine file-reading exit-1 and over-cap outcomes are observed but
    // ObservedOnly (`not checking`); an inconsistent map still suppresses
    // attribution while raw module diagnostics remain independent.
    let base_plan = fixture
        .report
        .lean_module
        .as_ref()
        .expect("module")
        .result
        .as_ref()
        .expect("result")
        .plan
        .clone();
    let warning_line = alpha_warning(fixture.alpha_line);
    for (label, suffix, truncated) in [
        ("exit-1", "exit 1", false),
        ("over-cap", "printf '%4194500s' ' '; exit 0", true),
    ] {
        fs::write(
            fixture._root.path().join("lean-output"),
            format!("{warning_line}\n"),
        )
        .expect("lean fixture output should be written");
        write_tool(
            fixture._root.path(),
            "lean-tool.sh",
            &format!(
                "fx() {{ echo \"fixture-failure: $1\" >&2; exit 97; }}\ncat \"$1\" >/dev/null || fx cat-input\ncat \"${{0%/*}}/lean-output\" || fx cat-output\n{suffix}\n"
            ),
        );
        let raw = LocalProcessRunner::new().run(&base_plan);
        if label == "exit-1" {
            common::execution::assert_process_failure(
                &raw,
                1,
                &format!("{warning_line}\n"),
                ExecutionStatus::Failure,
                "report attribution exit-1 fixture",
            );
        } else {
            let mut expected = format!("{warning_line}\n");
            expected.push_str(&" ".repeat(OUTPUT_CAP - expected.len()));
            common::execution::assert_execution(
                &raw,
                ExecutionStatus::Failure,
                &expected,
                "report attribution over-cap fixture",
            );
        }
        assert_eq!(
            raw.authority(),
            ExecutionAuthority::ObservedOnly,
            "{label}: authority"
        );
        assert!(raw.observation_matches(), "{label}: receipt matches");
        assert_eq!(raw.output_truncated, truncated, "{label}: truncation");
        let mut report = fixture.report.clone();
        {
            let module = report.lean_module.as_mut().expect("module");
            module.result = Some(raw);
            module.theorems.swap(0, 1);
        }
        let refusal = SlotCheck::WrongSlot("not checking".into());
        assert_eq!(report.module_check(), refusal, "{label}: module check");
        assert_eq!(
            report.lean_check_for(&report.obligations[0]),
            refusal,
            "{label}: row check"
        );
        assert_eq!(row_tuple(&report), (2, 0, 2, 0, false), "{label}");
        let json = parsed_json(&report.to_json());
        assert_eq!(json["lean_module"]["reason"], "not checking", "{label}");
        assert_eq!(json["lean_module"]["outcome"], "failed", "{label}");
        assert_eq!(
            json["lean_module"]["theorem_failure_count"], 0,
            "{label}: theorem failures"
        );
        assert!(
            json["lean_module"]["theorem_failures"]
                .as_array()
                .expect("array")
                .is_empty(),
            "{label}: theorem failure list"
        );
        for index in 0..2 {
            assert_eq!(
                json["obligations"][index]["lean"]["reason"], "not checking",
                "{label}: row {index} reason"
            );
            assert!(
                json["obligations"][index]["lean_diagnostics"]
                    .as_array()
                    .expect("array")
                    .is_empty(),
                "{label}: row {index} diagnostics suppressed"
            );
        }
        assert_eq!(json["lean_module"]["diagnostic_count"], 1, "{label}");
        assert_eq!(
            json["lean_module"]["diagnostics"][0], warning,
            "{label}: raw diagnostics retained"
        );
    }
    assert_eq!(
        changed_swapped_json["lean_module"]["diagnostics"][0], changed_warning,
        "changed execution raw transcript remains visible"
    );
}

#[cfg(unix)]
fn assert_transplant_refusal(report: &VerificationReport, raw_diagnostic: &str) {
    let refusal = SlotCheck::WrongSlot("execution changed".into());
    assert_eq!(report.module_check(), refusal);
    for row in &report.obligations {
        assert_eq!(report.lean_check_for(row), refusal);
    }
    assert_eq!(row_tuple(report), (2, 0, 2, 0, false));
    let json = parsed_json(&report.to_json());
    assert_eq!(json["lean_module"]["reason"], "execution changed");
    assert_eq!(json["lean_module"]["diagnostic_count"], 1);
    assert_eq!(json["lean_module"]["diagnostics"][0], raw_diagnostic);
    assert_eq!(json["lean_module"]["theorem_failure_count"], 0);
    assert!(
        json["lean_module"]["theorem_failures"]
            .as_array()
            .expect("array")
            .is_empty()
    );
    for index in 0..2 {
        assert_eq!(
            json["obligations"][index]["lean"]["reason"],
            "execution changed"
        );
        assert_eq!(
            json["obligations"][index]["lean_theorem_ref"],
            serde_json::Value::Null
        );
        assert!(
            json["obligations"][index]["lean_diagnostics"]
                .as_array()
                .expect("array")
                .is_empty()
        );
    }
}

#[cfg(unix)]
#[test]
fn reversed_order_transplant_suppresses_attribution() {
    let original = fixture_with("transplant-original", |alpha, _| {
        format!("M.lean:{alpha}:1: warning: diagnostic for first law")
    });
    let reverse = reverse_fixture("transplant-reverse", |_, beta| {
        format!("M.lean:{beta}:1: warning: second fixture")
    });
    let raw_diagnostic = "diagnostic for first law";
    let mut report = reverse.report.clone();
    let replacement = report
        .lean_module
        .as_mut()
        .expect("module")
        .result
        .take()
        .expect("reverse result");
    let mut result = original
        .report
        .lean_module
        .as_ref()
        .expect("module")
        .result
        .as_ref()
        .expect("result")
        .clone();
    {
        let module = report.lean_module.as_mut().expect("module");
        module.artifact_path = original
            .report
            .lean_module
            .as_ref()
            .expect("module")
            .artifact_path
            .clone();
        module.result = Some(result.clone());
    }

    // Transplant the opposite-order public binding while the observation
    // receipt still anchors the original alpha/beta plan.
    result.plan.binding = replacement.plan.binding.clone();
    report.lean_module.as_mut().expect("module").result = Some(result.clone());
    assert_transplant_refusal(&report, raw_diagnostic);

    // Transplanting the public artifact digest as well must not revive
    // attribution through the opposite-order map.
    result.artifact_digest_at_execution = replacement.artifact_digest_at_execution;
    report.lean_module.as_mut().expect("module").result = Some(result);
    assert_transplant_refusal(&report, raw_diagnostic);
}

#[cfg(unix)]
#[test]
fn unobserved_binding_transplant_suppresses_cross_source_attribution() {
    let original = fixture_with("unobserved-source", |alpha, _| {
        format!("M.lean:{alpha}:1: warning: alpha only")
    });
    let original_fields = original
        .report
        .lean_module
        .as_ref()
        .expect("module")
        .result
        .as_ref()
        .expect("result")
        .fields();

    // Positive matched control: the same unobserved receipt with its original
    // binding and artifact digest still attributes alpha's diagnostic to alpha.
    let mut control = original.report.clone();
    control.lean_module.as_mut().expect("module").result =
        Some(ExecutionResult::from_fields(original_fields.clone()));
    let unobserved = SlotCheck::WrongSlot("unobserved".into());
    assert_eq!(control.module_check(), unobserved);
    assert_eq!(control.lean_check_for(&control.obligations[0]), unobserved);
    assert_eq!(row_tuple(&control), (2, 0, 2, 0, false));
    let control_json = parsed_json(&control.to_json());
    assert_eq!(control_json["lean_module"]["reason"], "unobserved");
    assert_eq!(control_json["lean_module"]["diagnostics"][0], "alpha only");
    assert_eq!(
        control_json["obligations"][0]["lean_diagnostics"][0],
        "alpha only"
    );
    assert_eq!(
        control_json["obligations"][0]["lean_theorem_ref"],
        original.alpha_witness
    );

    // Negative: transplant the reverse public binding onto the original
    // execution result while retaining the original execution artifact digest,
    // which contradicts the reverse canonical source.
    let reverse = reverse_fixture("unobserved-reverse", |_, _| String::new());
    let mut report = reverse.report.clone();
    let reverse_binding = report
        .lean_module
        .as_ref()
        .expect("module")
        .result
        .as_ref()
        .expect("result")
        .plan
        .binding
        .clone();
    let mut fields = original_fields;
    fields.plan.binding = reverse_binding;
    {
        let module = report.lean_module.as_mut().expect("module");
        module.artifact_path = fields.plan.input_files.first().cloned();
        module.result = Some(ExecutionResult::from_fields(fields));
    }
    assert_eq!(report.module_check(), unobserved);
    for row in &report.obligations {
        assert_eq!(report.lean_check_for(row), unobserved);
    }
    assert_eq!(row_tuple(&report), (2, 0, 2, 0, false));
    let json = parsed_json(&report.to_json());
    assert_eq!(json["lean_module"]["reason"], "unobserved");
    assert_eq!(json["lean_module"]["diagnostic_count"], 1);
    assert_eq!(json["lean_module"]["diagnostics"][0], "alpha only");
    assert_eq!(json["lean_module"]["theorem_failure_count"], 0);
    assert!(
        json["lean_module"]["theorem_failures"]
            .as_array()
            .expect("array")
            .is_empty()
    );
    for index in 0..2 {
        assert_eq!(json["obligations"][index]["lean"]["reason"], "unobserved");
        assert!(
            json["obligations"][index]["lean_diagnostics"]
                .as_array()
                .expect("array")
                .is_empty()
        );
        assert_eq!(
            json["obligations"][index]["lean_theorem_ref"],
            serde_json::Value::Null
        );
    }
    let details = report.failed_backend_details();
    assert_eq!(details.len(), 2, "row refusals only: {details:?}");
    for failure in details {
        assert_eq!(failure.reason, "unobserved");
    }
}

#[cfg(unix)]
#[test]
fn unobserved_missing_digest_transplant_suppresses_cross_source_attribution() {
    let original = fixture_with("unobserved-no-digest-source", |alpha, _| {
        format!("M.lean:{alpha}:1: warning: alpha only")
    });
    let mut fields = original
        .report
        .lean_module
        .as_ref()
        .expect("module")
        .result
        .as_ref()
        .expect("result")
        .fields();
    let reverse = reverse_fixture("unobserved-no-digest-reverse", |_, _| String::new());
    let mut report = reverse.report.clone();
    let reverse_binding = report
        .lean_module
        .as_ref()
        .expect("module")
        .result
        .as_ref()
        .expect("result")
        .plan
        .binding
        .clone();
    fields.plan.binding = reverse_binding;
    fields.artifact_digest_at_execution = None;
    {
        let module = report.lean_module.as_mut().expect("module");
        module.artifact_path = fields.plan.input_files.first().cloned();
        module.result = Some(ExecutionResult::from_fields(fields));
    }

    // With neither an observation receipt nor an execution artifact digest,
    // the original source cannot be verified, so attribution is suppressed
    // while the unobserved refusal keeps precedence and raw diagnostics stay.
    let unobserved = SlotCheck::WrongSlot("unobserved".into());
    assert_eq!(report.module_check(), unobserved);
    for row in &report.obligations {
        assert_eq!(report.lean_check_for(row), unobserved);
    }
    assert_eq!(row_tuple(&report), (2, 0, 2, 0, false));
    let json = parsed_json(&report.to_json());
    assert_eq!(json["lean_module"]["reason"], "unobserved");
    assert_eq!(json["lean_module"]["diagnostic_count"], 1);
    assert_eq!(json["lean_module"]["diagnostics"][0], "alpha only");
    assert_eq!(json["lean_module"]["theorem_failure_count"], 0);
    assert!(
        json["lean_module"]["theorem_failures"]
            .as_array()
            .expect("array")
            .is_empty()
    );
    for index in 0..2 {
        assert_eq!(json["obligations"][index]["lean"]["reason"], "unobserved");
        assert!(
            json["obligations"][index]["lean_diagnostics"]
                .as_array()
                .expect("array")
                .is_empty()
        );
        assert_eq!(
            json["obligations"][index]["lean_theorem_ref"],
            serde_json::Value::Null
        );
    }
    let details = report.failed_backend_details();
    assert_eq!(details.len(), 2, "row refusals only: {details:?}");
    for failure in details {
        assert_eq!(failure.reason, "unobserved");
    }
}

#[cfg(unix)]
#[test]
fn dry_run_wrong_metadata_statement_precedes_mapping_refusal() {
    let fixture = warning_fixture("dry-metadata-precedence");
    let bundle = two_row_bundle();
    let artifacts = dry_run_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(fixture._root.path().join("dry-metadata")),
        "M",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry artifacts");
    let dry_module = dry_run_report(&bundle, &artifacts).lean_module;
    let mut report = fixture.report.clone();
    let mut metadata = report.obligations[0]
        .lean_certificate
        .clone()
        .expect("metadata");
    metadata.obligation_digest = Some("wrong".into());
    report.obligations[0].lean_certificate = Some(metadata);
    report.lean_module = dry_module;
    report.obligations[1].lean_certificate = None;

    assert_eq!(
        report.lean_check_for(&report.obligations[0]),
        SlotCheck::WrongSlot("statement".into())
    );
    report
        .lean_module
        .as_mut()
        .expect("module")
        .theorems
        .swap(0, 1);
    assert_eq!(report.module_check(), theorem_mapping_refusal());
    assert_eq!(
        report.lean_check_for(&report.obligations[0]),
        SlotCheck::WrongSlot("statement".into())
    );
    let json = parsed_json(&report.to_json());
    assert_eq!(json["obligations"][0]["lean"]["reason"], "statement");
}

#[cfg(unix)]
#[test]
fn dry_run_metadata_uses_canonical_witnesses() {
    let fixture = warning_fixture("dry-canonical");
    let bundle = two_row_bundle();
    let artifacts = dry_run_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(fixture._root.path().join("dry-canonical")),
        "M",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry artifacts");
    let dry_report = dry_run_report(&bundle, &artifacts);
    let mut report = fixture.report.clone();
    report.lean_module = dry_report.lean_module;
    for row in &mut report.obligations {
        row.lean_certificate = None;
    }

    let canonical_certificate = karpal_verify::Certificate::from_obligation::<
        karpal_verify::LeanCertificate,
    >(&report.obligations[0].obligation, &fixture.alpha_witness)
    .expect("canonical certificate");
    let mut control = report.clone();
    control.obligations[0].lean_certificate = Some(canonical_certificate.clone());
    assert_eq!(
        control.lean_check_for(&control.obligations[0]),
        SlotCheck::DryRun
    );
    assert!(matches!(control.module_check(), SlotCheck::DryRun));
    assert!(control.is_success());

    let beta_certificate = karpal_verify::Certificate::from_obligation::<
        karpal_verify::LeanCertificate,
    >(&report.obligations[0].obligation, &fixture.beta_witness)
    .expect("beta certificate");
    let mut wrong = report.clone();
    wrong.obligations[0].lean_certificate = Some(beta_certificate);
    assert_eq!(
        wrong.lean_check_for(&wrong.obligations[0]),
        SlotCheck::WrongSlot("bare certificate".into())
    );
    assert!(!wrong.is_success());

    let mut swapped = wrong.clone();
    swapped
        .lean_module
        .as_mut()
        .expect("module")
        .theorems
        .swap(0, 1);
    assert_eq!(swapped.module_check(), theorem_mapping_refusal());
    for row in &swapped.obligations {
        assert_eq!(swapped.lean_check_for(row), theorem_mapping_refusal());
    }
    assert_eq!(row_tuple(&swapped), (2, 0, 2, 0, false));
    assert!(!swapped.is_success());
    let json = parsed_json(&swapped.to_json());
    assert_eq!(json["is_success"], false);
    assert_eq!(json["lean_module"]["reason"], "theorem mapping");
    assert_eq!(json["lean_module"]["theorem_failure_count"], 0);
}

#[cfg(unix)]
#[test]
fn construction_time_sidecar_uses_mapping_guard() {
    struct Foreign(ExecutionResult);
    impl VerifierRunner for Foreign {
        fn run(&self, plan: &InvocationPlan) -> ExecutionResult {
            if plan.kind == CommandKind::Lean {
                self.0.clone()
            } else {
                DryRunner.run(plan)
            }
        }
    }

    let fixture = fixture_with("foreign-sidecar", |alpha, _| {
        format!("M.lean:{alpha}:1: warning: {}", alpha_message())
    });
    let old = fixture
        .report
        .lean_module
        .as_ref()
        .expect("module")
        .result
        .as_ref()
        .expect("result")
        .clone();
    let session = VerificationSession::new(
        reverse_bundle(),
        ArtifactLayout::new(fixture._root.path().join("foreign-sidecar")),
        "M",
    );
    let output = session
        .verify_with_ci_outputs(&Foreign(old))
        .expect("foreign verification session");
    assert_eq!(
        output.report.module_check(),
        SlotCheck::WrongSlot("foreign plan".into())
    );
    for row in &output.report.obligations {
        assert!(row.lean_diagnostics.is_empty());
        assert!(row.lean_theorem_ref.is_none());
    }
    assert!(
        output
            .report
            .lean_module
            .as_ref()
            .expect("module")
            .theorem_failures
            .is_empty()
    );
    let json = parsed_json(&output.report.to_json());
    assert!(
        json["obligations"][0]["lean_diagnostics"]
            .as_array()
            .expect("array")
            .is_empty()
    );
    assert_eq!(
        json["obligations"][0]["lean_theorem_ref"],
        serde_json::Value::Null
    );
    assert_eq!(json["lean_module"]["diagnostic_count"], 1);
    assert_eq!(
        json["lean_module"]["diagnostics"][0],
        alpha_message(),
        "raw module diagnostics remain independent"
    );

    let sidecar_path = output
        .report_files
        .lean_diagnostics_json_path
        .as_deref()
        .expect("sidecar path");
    let sidecar = parsed_json(&fs::read_to_string(sidecar_path).expect("sidecar readable"));
    assert_eq!(sidecar["module_diagnostics"][0], alpha_message());
    assert!(
        sidecar["theorem_failures"]
            .as_array()
            .expect("array")
            .is_empty()
    );
    assert!(sidecar["obligations"].as_array().expect("array").is_empty());
}

#[cfg(unix)]
#[test]
fn missing_result_suppresses_substituted_witness() {
    let fixture = warning_fixture("missing-result");
    let mut report = fixture.report.clone();
    report.lean_module.as_mut().expect("module").result = None;
    for row in &mut report.obligations {
        row.lean_certificate = None;
    }
    report.obligations[0].lean_theorem_ref = Some(fixture.beta_witness.clone());
    assert_eq!(report.module_check(), SlotCheck::Absent);
    assert_eq!(
        report.lean_check_for(&report.obligations[0]),
        SlotCheck::Absent
    );
    let json = parsed_json(&report.to_json());
    assert_eq!(
        json["obligations"][0]["lean_theorem_ref"],
        serde_json::Value::Null
    );
    assert_eq!(json["lean_module"]["theorem_failure_count"], 0);
    assert_eq!(json["lean_module"]["reason"], serde_json::Value::Null);

    // Genuine canonical witness remains a valid U25 control.
    let mut control = report.clone();
    control.obligations[0].lean_theorem_ref = Some(fixture.alpha_witness.clone());
    let json = parsed_json(&control.to_json());
    assert_eq!(
        json["obligations"][0]["lean_theorem_ref"],
        fixture.alpha_witness
    );
    assert_eq!(control.module_check(), SlotCheck::Absent);

    // Stored certificate metadata still receives the U25 bare-certificate
    // refusal when the result is absent.
    let mut stored = fixture.report.clone();
    stored.lean_module.as_mut().expect("module").result = None;
    assert_eq!(
        stored.lean_check_for(&stored.obligations[0]),
        SlotCheck::WrongSlot("bare certificate".into())
    );
    assert_eq!(stored.module_check(), SlotCheck::Absent);
}

#[cfg(unix)]
#[test]
fn mapping_validation_is_lazy_on_execution_changed() {
    let fixture = fixture_with("mapping-allocation", |_, _| " ".repeat(65436));
    let report = fixture.report.clone();
    assert_eq!(
        report
            .lean_module
            .as_ref()
            .expect("module")
            .result
            .as_ref()
            .expect("result")
            .stdout
            .len(),
        65437,
        "validation sentinel buffer length"
    );
    assert!(report.is_success());

    // Genuine validating controls must allocate the sentinel buffer.
    SENTINEL_ALLOCS.store(0, Ordering::Relaxed);
    assert!(matches!(report.module_check(), SlotCheck::Certified(_)));
    let validating_module = SENTINEL_ALLOCS.load(Ordering::Relaxed);
    assert!(
        validating_module > 0,
        "genuine module validation must allocate the sentinel buffer"
    );
    SENTINEL_ALLOCS.store(0, Ordering::Relaxed);
    assert!(matches!(
        report.lean_check_for(&report.obligations[0]),
        SlotCheck::Certified(_)
    ));
    assert!(
        SENTINEL_ALLOCS.load(Ordering::Relaxed) > 0,
        "genuine row validation must allocate the sentinel buffer"
    );

    // A valid prefix preserves its certified row and module statement refusal
    // without initializing theorem-mapping validation.
    let mut prefix = report.clone();
    prefix.obligations.truncate(1);
    SENTINEL_ALLOCS.store(0, Ordering::Relaxed);
    assert_eq!(
        prefix.module_check(),
        SlotCheck::WrongSlot("statement".into())
    );
    assert_eq!(SENTINEL_ALLOCS.load(Ordering::Relaxed), 0);
    SENTINEL_ALLOCS.store(0, Ordering::Relaxed);
    assert!(matches!(
        prefix.lean_check_for(&prefix.obligations[0]),
        SlotCheck::Certified(_)
    ));
    assert_eq!(SENTINEL_ALLOCS.load(Ordering::Relaxed), 0);
    SENTINEL_ALLOCS.store(0, Ordering::Relaxed);
    assert!(!prefix.is_success());
    assert_eq!(SENTINEL_ALLOCS.load(Ordering::Relaxed), 0);
    assert_eq!(row_tuple(&prefix), (1, 1, 0, 0, false));

    // Execution-changed checks preserve their refusal without mapping
    // validation.
    let mut changed = report.clone();
    changed
        .lean_module
        .as_mut()
        .expect("module")
        .result
        .as_mut()
        .expect("result")
        .stdout
        .replace_range(0..1, "z");
    SENTINEL_ALLOCS.store(0, Ordering::Relaxed);
    assert_eq!(
        changed.module_check(),
        SlotCheck::WrongSlot("execution changed".into())
    );
    assert_eq!(SENTINEL_ALLOCS.load(Ordering::Relaxed), 0);
    SENTINEL_ALLOCS.store(0, Ordering::Relaxed);
    assert_eq!(
        changed.lean_check_for(&changed.obligations[0]),
        SlotCheck::WrongSlot("execution changed".into())
    );
    assert_eq!(SENTINEL_ALLOCS.load(Ordering::Relaxed), 0);
    SENTINEL_ALLOCS.store(0, Ordering::Relaxed);
    assert!(!changed.is_success());
    assert_eq!(SENTINEL_ALLOCS.load(Ordering::Relaxed), 0);

    // execute_report must perform one construction validation shared with its
    // evaluation, not the previous explicit plus evaluate duplicate.
    struct Observing;
    impl VerifierRunner for Observing {
        fn run(&self, plan: &InvocationPlan) -> ExecutionResult {
            if plan.kind != CommandKind::Lean {
                return DryRunner.run(plan);
            }
            let result = LocalProcessRunner::new().run(plan);
            common::execution::assert_lean_stdout(
                &result,
                &" ".repeat(65437),
                "mapping-allocation Lean fixture",
            );
            SENTINEL_ALLOCS.store(0, Ordering::Relaxed);
            result
        }
    }
    let root = temp_dir("single-validation");
    let bundle = two_row_bundle();
    let lean_tool = write_tool(
        root.path(),
        "lean-tool.sh",
        "cat \"$1\" >/dev/null || exit $?\nprintf '%65437s' ' '\n",
    );
    let artifacts = write_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(root.path().join("artifacts")),
        "M",
        &SmtConfig::default(),
        &LeanConfig::new(lean_tool.to_str().expect("utf8")),
    )
    .expect("artifacts");
    let constructed = execute_report(&bundle, &artifacts, &Observing);
    let construction_allocs = SENTINEL_ALLOCS.load(Ordering::Relaxed);
    assert!(
        construction_allocs > 0,
        "construction must validate the theorem mapping"
    );
    assert!(constructed.is_success());
    SENTINEL_ALLOCS.store(0, Ordering::Relaxed);
    assert!(matches!(
        constructed.module_check(),
        SlotCheck::Certified(_)
    ));
    let single_operation = SENTINEL_ALLOCS.load(Ordering::Relaxed);
    assert!(single_operation > 0);
    assert_eq!(
        construction_allocs, single_operation,
        "execute_report must validate the mapping once, not twice"
    );
}
#[cfg(unix)]
#[test]
fn mapping_validation_is_per_operation() {
    let fixture = warning_fixture("per-operation");
    let warning = alpha_message().to_string();
    let mut report = fixture.report.clone();
    let canonical = report
        .lean_module
        .as_ref()
        .expect("module")
        .theorems
        .clone();

    // Swap, evaluate, restore, evaluate again, substitute another map, evaluate.
    report
        .lean_module
        .as_mut()
        .expect("module")
        .theorems
        .swap(0, 1);
    assert_eq!(report.module_check(), theorem_mapping_refusal());
    let swapped_json = parsed_json(&report.to_json());
    assert_eq!(swapped_json["is_success"], false);
    assert_eq!(
        swapped_json["obligations"][0]["lean_diagnostics"]
            .as_array()
            .expect("array")
            .len(),
        0
    );

    report.lean_module.as_mut().expect("module").theorems = canonical.clone();
    assert!(matches!(report.module_check(), SlotCheck::Certified(_)));
    let restored_json = parsed_json(&report.to_json());
    assert_eq!(restored_json["is_success"], true);
    assert_eq!(
        restored_json["obligations"][0]["lean_diagnostics"][0],
        warning
    );

    let mut substituted = canonical.clone();
    substituted[0].property = format!("{}X", substituted[0].property);
    report.lean_module.as_mut().expect("module").theorems = substituted;
    assert_eq!(report.module_check(), theorem_mapping_refusal());
    let substituted_json = parsed_json(&report.to_json());
    assert_eq!(substituted_json["is_success"], false);
    assert_eq!(
        substituted_json["obligations"][0]["lean_diagnostics"]
            .as_array()
            .expect("array")
            .len(),
        0
    );

    // Absent module uses stored row diagnostics fallback and never invents a
    // theorem-mapping refusal.
    let mut absent = fixture.report.clone();
    let stored_diagnostics = absent.obligations[0].lean_diagnostics.clone();
    assert_eq!(stored_diagnostics, vec![warning.clone()]);
    absent.lean_module = None;
    assert_eq!(absent.module_check(), SlotCheck::Absent);
    assert_eq!(absent.obligations[0].lean_diagnostics, stored_diagnostics);
    let absent_json = parsed_json(&absent.to_json());
    assert_eq!(
        absent_json["obligations"][0]["lean_diagnostics"][0],
        stored_diagnostics[0]
    );
    assert_eq!(absent_json["lean_module"], serde_json::Value::Null);

    // Present module without result preserves U25 behavior: stored metadata is
    // a bare-certificate refusal, without metadata the contextual slot is
    // Absent, and stored module failures remain stored refusals.
    let mut no_result = fixture.report.clone();
    no_result.lean_module.as_mut().expect("module").result = None;
    assert_eq!(no_result.module_check(), SlotCheck::Absent);
    assert_eq!(
        no_result.lean_check_for(&no_result.obligations[0]),
        SlotCheck::WrongSlot("bare certificate".into())
    );
    let no_result_json = parsed_json(&no_result.to_json());
    assert!(
        no_result_json["obligations"][0]["lean_diagnostics"]
            .as_array()
            .expect("array")
            .is_empty()
    );
    assert_eq!(no_result_json["lean_module"]["theorem_failure_count"], 0);
    assert_eq!(
        no_result_json["lean_module"]["reason"],
        serde_json::Value::Null
    );

    let mut no_result_no_metadata = no_result.clone();
    for row in &mut no_result_no_metadata.obligations {
        row.lean_certificate = None;
    }
    assert_eq!(
        no_result_no_metadata.lean_check_for(&no_result_no_metadata.obligations[0]),
        SlotCheck::Absent
    );

    let mut stored_refusal = no_result_no_metadata.clone();
    stored_refusal
        .lean_module
        .as_mut()
        .expect("module")
        .module_failure = Some("module name".into());
    assert_eq!(
        stored_refusal.module_check(),
        SlotCheck::WrongSlot("module name".into())
    );
}

#[cfg(unix)]
#[test]
fn relabelled_dry_run_without_execution_evidence_does_not_attribute_transcript() {
    use karpal_verify::ExecutionStatus;
    let original = fixture_with("relabelled-dry", |alpha, _| {
        format!("M.lean:{alpha}:1: warning: alpha only")
    });
    let mut transcript_fields = original
        .report
        .lean_module
        .as_ref()
        .expect("module")
        .result
        .as_ref()
        .expect("result")
        .fields();
    let reverse = reverse_fixture("relabelled-dry-reverse", |_, _| String::new());
    let mut report = reverse.report.clone();
    let replacement = report
        .lean_module
        .as_mut()
        .expect("module")
        .result
        .take()
        .expect("reverse result");
    transcript_fields.plan.binding = replacement.plan.binding.clone();
    transcript_fields.artifact_digest_at_execution = None;
    transcript_fields.status = ExecutionStatus::DryRun;
    for row in &mut report.obligations {
        row.lean_certificate = None;
    }
    {
        let module = report.lean_module.as_mut().expect("module");
        module.artifact_path = transcript_fields.plan.input_files.first().cloned();
        module.result = Some(ExecutionResult::from_fields(transcript_fields));
    }

    assert_eq!(report.module_check(), SlotCheck::DryRun);
    for row in &report.obligations {
        assert_eq!(report.lean_check_for(row), SlotCheck::DryRun);
    }
    assert_eq!(row_tuple(&report), (2, 2, 0, 0, true));
    let json = parsed_json(&report.to_json());
    assert_eq!(json["lean_module"]["diagnostic_count"], 1);
    assert_eq!(json["lean_module"]["diagnostics"][0], "alpha only");
    assert_eq!(json["lean_module"]["theorem_failure_count"], 0);
    assert!(
        json["lean_module"]["theorem_failures"]
            .as_array()
            .expect("array")
            .is_empty()
    );
    for (index, witness) in [&reverse.beta_witness, &reverse.alpha_witness]
        .iter()
        .enumerate()
    {
        assert_eq!(
            json["obligations"][index]["lean_theorem_ref"],
            witness.as_str()
        );
        assert_eq!(json["obligations"][index]["lean_diagnostic_count"], 0);
        assert!(
            json["obligations"][index]["lean_diagnostics"]
                .as_array()
                .expect("array")
                .is_empty()
        );
    }
    let markdown = report.to_markdown();
    assert!(markdown.contains("Lean diagnostics: 1"));
    assert!(markdown.contains("Lean theorem failures: 0"));
    assert!(markdown.contains(&reverse.beta_witness));
    assert!(markdown.contains(&reverse.alpha_witness));
    assert!(!markdown.contains("alpha only"));
}

#[cfg(unix)]
#[test]
fn genuine_dry_runner_with_transplanted_stdout_and_public_digest_keeps_witnesses_without_attribution()
 {
    let fixture = warning_fixture("dry-transplant-stdout");
    let original = fixture
        .report
        .lean_module
        .as_ref()
        .expect("module")
        .result
        .as_ref()
        .expect("result");
    let plan = original.plan.clone();
    let mut dry = DryRunner.run(&plan);
    dry.artifact_digest_at_execution =
        Some(plan.binding.as_ref().expect("Lean binding").input_digests()[0].clone());
    dry.stdout = original.stdout.clone();
    let mut report = fixture.report.clone();
    report.lean_module.as_mut().expect("module").result = Some(dry);

    assert_eq!(report.module_check(), SlotCheck::DryRun);
    for row in &report.obligations {
        assert_eq!(report.lean_check_for(row), SlotCheck::DryRun);
    }
    assert_eq!(row_tuple(&report), (2, 2, 0, 0, true));
    let json = parsed_json(&report.to_json());
    assert_eq!(json["lean_module"]["diagnostic_count"], 1);
    assert_eq!(json["lean_module"]["diagnostics"][0], alpha_message());
    assert_eq!(json["lean_module"]["theorem_failure_count"], 0);
    assert!(
        json["lean_module"]["theorem_failures"]
            .as_array()
            .expect("array")
            .is_empty()
    );
    for (index, witness) in [&fixture.alpha_witness, &fixture.beta_witness]
        .iter()
        .enumerate()
    {
        assert_eq!(
            json["obligations"][index]["lean_theorem_ref"],
            witness.as_str()
        );
        assert_eq!(json["obligations"][index]["lean_diagnostic_count"], 0);
        assert!(
            json["obligations"][index]["lean_diagnostics"]
                .as_array()
                .expect("array")
                .is_empty()
        );
    }
    let markdown = report.to_markdown();
    assert!(markdown.contains("Lean diagnostics: 1"));
    assert!(markdown.contains("Lean theorem failures: 0"));
    assert!(markdown.contains(&fixture.alpha_witness));
    assert!(markdown.contains(&fixture.beta_witness));
    assert!(!markdown.contains(alpha_message()));
}

#[cfg(unix)]
#[test]
fn genuine_dry_runner_with_transplanted_stderr_suppresses_sidecar_and_rendering_attribution() {
    struct Replay {
        transcript: String,
        to_stdout: bool,
    }
    impl VerifierRunner for Replay {
        fn run(&self, plan: &InvocationPlan) -> ExecutionResult {
            let mut result = DryRunner.run(plan);
            if plan.kind == CommandKind::Lean {
                if self.to_stdout {
                    result.stdout = self.transcript.clone();
                } else {
                    result.stderr = self.transcript.clone();
                }
            }
            result
        }
    }

    let fixture = fixture_with("dry-transplant-sidecar", |alpha, _| {
        format!("M.lean:{alpha}:1: warning: alpha only")
    });
    let transcript = fixture
        .report
        .lean_module
        .as_ref()
        .expect("module")
        .result
        .as_ref()
        .expect("result")
        .stdout
        .clone();

    for (label, to_stdout) in [("stdout", true), ("stderr", false)] {
        let session = VerificationSession::new(
            reverse_bundle(),
            ArtifactLayout::new(fixture._root.path().join(format!("dry-sidecar-{label}"))),
            "M",
        );
        let output = session
            .verify_with_ci_outputs(&Replay {
                transcript: transcript.clone(),
                to_stdout,
            })
            .expect("dry verification session");
        let report = &output.report;
        assert_eq!(report.module_check(), SlotCheck::DryRun, "{label}");
        assert_eq!(row_tuple(report), (0, 0, 0, 2, false), "{label}");
        for row in &report.obligations {
            assert_eq!(report.lean_check_for(row), SlotCheck::DryRun, "{label}");
            assert!(row.lean_diagnostics.is_empty(), "{label}");
        }
        let module = report.lean_module.as_ref().expect("module");
        assert_eq!(
            module.diagnostics,
            vec!["alpha only".to_string()],
            "{label}"
        );
        assert!(module.theorem_failures.is_empty(), "{label}");

        let json = parsed_json(&report.to_json());
        assert_eq!(json["lean_module"]["diagnostic_count"], 1, "{label}");
        assert_eq!(
            json["lean_module"]["diagnostics"][0], "alpha only",
            "{label}"
        );
        assert_eq!(json["lean_module"]["theorem_failure_count"], 0, "{label}");
        assert!(
            json["lean_module"]["theorem_failures"]
                .as_array()
                .expect("array")
                .is_empty(),
            "{label}"
        );
        for (index, witness) in [&fixture.beta_witness, &fixture.alpha_witness]
            .iter()
            .enumerate()
        {
            assert_eq!(
                json["obligations"][index]["lean_theorem_ref"],
                witness.as_str(),
                "{label}"
            );
            assert_eq!(
                json["obligations"][index]["lean_diagnostic_count"], 0,
                "{label}"
            );
            assert!(
                json["obligations"][index]["lean_diagnostics"]
                    .as_array()
                    .expect("array")
                    .is_empty(),
                "{label}"
            );
        }
        let markdown = report.to_markdown();
        assert!(markdown.contains("Lean diagnostics: 1"), "{label}");
        assert!(markdown.contains("Lean theorem failures: 0"), "{label}");
        assert!(markdown.contains(&fixture.beta_witness), "{label}");
        assert!(markdown.contains(&fixture.alpha_witness), "{label}");
        assert!(!markdown.contains("alpha only"), "{label}");

        let sidecar_path = output
            .report_files
            .lean_diagnostics_json_path
            .as_deref()
            .expect("sidecar path");
        let sidecar = parsed_json(&fs::read_to_string(sidecar_path).expect("sidecar readable"));
        assert_eq!(sidecar["module_diagnostics"][0], "alpha only", "{label}");
        assert!(
            sidecar["theorem_failures"]
                .as_array()
                .expect("array")
                .is_empty(),
            "{label}"
        );
        let entries = sidecar["obligations"]
            .as_array()
            .expect("obligations array");
        assert_eq!(entries.len(), 2, "{label}");
        for (index, witness) in [&fixture.beta_witness, &fixture.alpha_witness]
            .iter()
            .enumerate()
        {
            assert_eq!(entries[index]["theorem_ref"], witness.as_str(), "{label}");
            assert!(
                entries[index]["diagnostics"]
                    .as_array()
                    .expect("array")
                    .is_empty(),
                "{label}"
            );
        }
    }
}
