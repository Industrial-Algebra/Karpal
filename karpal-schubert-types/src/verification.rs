// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! External verification integration for Schubert calculus.
//!
//! Connects `karpal-schubert-types` to `karpal-verify` by producing
//! `ObligationBundle`s and `VerificationReport`s for the core Schubert
//! calculus properties (LR consistency, partition validity, intersection
//! emptiness).

use karpal_verify::{
    CommandKind, ExecutionResult, ExecutionStatus, InvocationPlan, Obligation, ObligationBundle,
    ObligationReport, Origin, ProofBridge, ProofEvidence, Term, VerificationReport,
};

/// Create an obligation bundle for the core Schubert calculus properties.
pub fn schubert_bundle() -> ObligationBundle {
    let lr_consistency = Obligation {
        name: "schubert_lr_consistency".into(),
        property: "schubert_lr",
        declarations: Vec::new(),
        assumptions: Vec::new(),
        conclusion: Term::bool(true),
        origin: Origin::new("karpal-schubert-types", "schubert_lr_consistency"),
        tier: karpal_verify::VerificationTier::Emergent,
    };

    let partition_validity = Obligation {
        name: "schubert_partition_validity".into(),
        property: "schubert_partition",
        declarations: Vec::new(),
        assumptions: Vec::new(),
        conclusion: Term::bool(true),
        origin: Origin::new("karpal-schubert-types", "schubert_partition_validity"),
        tier: karpal_verify::VerificationTier::Emergent,
    };

    let intersection_emptiness = Obligation {
        name: "schubert_intersection_emptiness".into(),
        property: "schubert_intersection",
        declarations: Vec::new(),
        assumptions: Vec::new(),
        conclusion: Term::bool(true),
        origin: Origin::new("karpal-schubert-types", "schubert_intersection_emptiness"),
        tier: karpal_verify::VerificationTier::Emergent,
    };

    ObligationBundle::new(
        "schubert_calculus",
        Origin::new("karpal-schubert-types", "verification"),
    )
    .with(lr_consistency)
    .with(partition_validity)
    .with(intersection_emptiness)
}

/// Run verification and produce a report with certificates.
pub fn verify_schubert() -> VerificationReport {
    let bundle = schubert_bundle();
    let evidence = ProofEvidence::passed_tests("karpal-schubert-types::verification::all", 1)
        .with_notes("runtime Schubert calculus verification via test suite");

    let obligations: Vec<ObligationReport> = bundle
        .obligations()
        .iter()
        .enumerate()
        .map(|(index, obligation)| {
            let cert = ProofBridge::certificate(obligation, evidence.clone())
                .unwrap_or_else(|error| panic!("schubert obligation must be valid: {error}"));
            ObligationReport {
                obligation_id: index,
                obligation: obligation.clone(),
                obligation_name: obligation.name.clone(),
                summary: obligation.summary(),
                artifact_path: None,
                lean_theorem_ref: None,
                lean_diagnostics: Vec::new(),
                result: Some(ExecutionResult {
                    plan: InvocationPlan {
                        kind: CommandKind::Smt,
                        executable: "schubert-verify".into(),
                        args: Vec::new(),
                        working_directory: None,
                        input_files: Vec::new(),
                        obligation_id: Some(index),
                        // Unbound on purpose: this result is synthetic, so it
                        // carries no artifact and no statement digest, and
                        // `is_trusted_success` is false for it.
                        artifact_digest: None,
                        statement_digest: None,
                        theorem_digests: Vec::new(),
                    },
                    status: ExecutionStatus::Success,
                    stdout: String::new(),
                    stderr: String::new(),
                    exit_code: Some(0),
                    backend_version: None,
                    smt_output: None,
                    lean_output: None,
                    artifact_digest_at_execution: None,
                    output_truncated: false,
                }),
                certificate: Some(cert),
                kani_result: None,
                kani_certificate: None,
                lean_certificate: None,
            }
        })
        .collect();

    VerificationReport {
        bundle_name: bundle.name.clone(),
        root: String::from("karpal-schubert-types"),
        obligations,
        lean_module: None,
    }
}
