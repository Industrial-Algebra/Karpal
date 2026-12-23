// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Backend-agnostic proof obligations and exporters for external provers.
//!
//! [`Sort::Int`] denotes mathematical integers, unbounded; Lean and SMT encode
//! them so; Kani and the reference evaluator evaluate in `i64` and treat
//! overflow as unevaluable, never as a value.

#![cfg_attr(not(feature = "std"), no_std)]

#[cfg(test)]
extern crate self as karpal_verify;

#[cfg(all(test, feature = "std"))]
#[path = "../tests/common/execution.rs"]
pub(crate) mod execution;
#[cfg(all(test, feature = "std"))]
#[path = "../tests/common/fixture.rs"]
pub(crate) mod fixture;
#[cfg(all(test, feature = "std"))]
#[path = "../tests/common/sh/mod.rs"]
pub(crate) mod sh;

// The shared fixture helper is included from `tests/common/sh/mod.rs` in both
// integration tests and in-crate unit tests; this compatibility module keeps
// its `crate::common::fixture` path working in the latter.
#[cfg(all(test, feature = "std"))]
pub(crate) mod common {
    pub(crate) mod fixture {
        pub(crate) use crate::fixture::*;
    }
}

#[cfg(all(not(feature = "std"), feature = "alloc"))]
extern crate alloc;

#[cfg(feature = "amari")]
pub mod amari;
#[cfg(feature = "std")]
pub mod artifact;
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod bundle;
#[cfg(feature = "std")]
pub mod command;
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod export;
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod gpu;
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod hash;
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod json;
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod kani;
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod lean;
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod obligation;
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod proof_bridge;
#[cfg(feature = "std")]
pub mod report;
#[cfg(feature = "std")]
pub mod runner;
#[cfg(feature = "std")]
pub mod session;
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod signature;
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod smt;
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod trust;

#[cfg(feature = "amari")]
pub use amari::{
    AmariMonteCarloVerifier, AmariObligationKind, AmariSmtProofObligation,
    AmariStatisticalProperty, AmariVerificationResult, StatisticalBound, StatisticalVerification,
    ThreeTierObligationReport, ThreeTierVerificationReport, classify_tier,
    concentration_obligation_for, expected_value_obligation_for, postcondition_obligation_for,
    precondition_obligation_for, three_tier_report, verify_rare_event,
};
#[cfg(feature = "amari")]
pub use amari_flynn::{ensures_expected, prob_ensures, prob_requires};
#[cfg(feature = "std")]
pub use artifact::{
    ArtifactBatch, ArtifactError, ArtifactKind, ArtifactLayout, ArtifactRecord,
    LEAN_MANIFEST_SCHEMA_VERSION, LeanManifest, LeanManifestAlias, LeanManifestPrelude,
    LeanManifestProject, LeanManifestReportFiles, LeanManifestTheorem, dry_run_bundle_artifacts,
    write_bundle_artifacts,
};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use bundle::ObligationBundle;
#[cfg(feature = "std")]
pub use command::{
    CommandKind, InvocationError, InvocationPlan, KaniConfig, LeanConfig, LeanDriver, PlanBinding,
    SmtConfig,
};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use export::{
    export_lean_bundle, export_lean_bundle_structured, export_lean_bundle_structured_with_prelude,
    export_lean_bundle_with_prelude, export_smt_batch, export_smt_bundle,
};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use gpu::{
    GpuObligationBundle, IsBufferAlignedTo16, IsDispatchWithinLimits, IsMSLKernelDeterministic,
    IsNumericallyCorrect, IsWorkgroupSizeDivisible,
};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use json::escape_string as escape_json_string;
#[cfg(any(feature = "std", feature = "alloc"))]
pub use kani::{Kani, KaniHarness, export_kani_bundle, export_kani_harness};
#[cfg(feature = "derive")]
pub use karpal_verify_derive::export_obligations;
#[cfg(any(feature = "std", feature = "alloc"))]
pub use lean::{
    Lean4, LeanAlias, LeanExport, LeanImport, LeanPrelude, LeanProject, LeanTheorem, export,
    export_module as export_lean_module, export_module_with_prelude, export_with_prelude,
};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use obligation::{
    ArithOp, Declaration, HasIdentity, LeftAnnihilates, LeftDistributes, Obligation,
    ObligationError, Origin, Parameter, ProofDialect, RightAnnihilates, RightDistributes, Sort,
    SymbolDeclaration, Term, VerificationTier,
};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use proof_bridge::{ProofBridge, ProofEvidence};
#[cfg(feature = "std")]
pub use report::{
    BackendFailure, ModuleReport, ObligationReport, SlotCheck, VERIFICATION_REPORT_SCHEMA_VERSION,
    VerificationReport, check_slot, dry_run_report, execute_report, module_check,
};
#[cfg(feature = "std")]
pub use runner::{
    DryRunner, ExecutionAuthority, ExecutionResult, ExecutionResultFields, ExecutionStatus,
    LeanDiagnostic, LeanOutput, LocalProcessRunner, OUTPUT_CAP, SmtOutput, SmtVerdict,
    VerificationPolicy, VerifierRunner, parse_lean_output, parse_smt_output, parse_smt_status,
};
#[cfg(feature = "std")]
pub use session::{
    DEFAULT_REPORT_STEM, ReportFiles, VERIFICATION_SIDECAR_SCHEMA_VERSION, VerificationOutput,
    VerificationSession, verify_bundle, verify_bundle_with_ci_outputs,
};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use signature::{
    AlgebraicSignature, BinarySymbol, ConstantSymbol, SignatureError, UnarySymbol,
};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use smt::{SmtLib2, export_obligation as export_smt_obligation};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use trust::{
    Certificate, Certified, ExternalTrust, KaniCertificate, LeanCertificate, ProofTestCertificate,
    SmtCertificate, TrustError, VerificationBackend,
};
