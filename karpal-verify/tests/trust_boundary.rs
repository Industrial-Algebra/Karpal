// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(any(feature = "std", feature = "alloc"))]

use core::marker::PhantomData;

use karpal_proof::IsAssociative;
use karpal_verify::{
    Certificate, Certified, Obligation, Origin, ProofBridge, ProofEvidence, SmtCertificate, Sort,
    TrustError,
};

fn origin() -> Origin {
    Origin::new("karpal-verify-tests", "trust_boundary")
}

fn obligation_a() -> Obligation {
    Obligation::associativity("obligation_a", origin(), Sort::Int, "combine")
}

fn obligation_b() -> Obligation {
    Obligation::associativity("obligation_b", origin(), Sort::Int, "combine")
}

#[test]
fn certified_is_invariant_in_its_property_index() {
    struct Assoc<X>(PhantomData<X>);
    type P<'a> = Assoc<&'a str>;

    let obligation = obligation_a();
    let cert = Certificate::from_obligation::<SmtCertificate>(&obligation, "z3:model:1")
        .unwrap_or_else(|error| panic!("valid obligation: {error}"));
    assert!(cert.obligation_digest.is_some());
    let certified: Certified<SmtCertificate, P<'static>, i32> =
        unsafe { Certified::assume(42, cert) };

    assert_eq!(*certified.value(), 42);
    assert_eq!(certified.certificate().backend, "smtlib2");
    let debug = format!("{certified:?}");
    assert!(debug.contains("Certified"));
    assert!(debug.contains("42"));
}

#[test]
fn matches_obligation_rejects_a_digest_mismatch() {
    let a = obligation_a();
    let b = obligation_b();

    let cert_for_a = Certificate::from_obligation::<SmtCertificate>(&a, "w")
        .unwrap_or_else(|error| panic!("valid obligation: {error}"));
    let digest_a = cert_for_a
        .obligation_digest
        .clone()
        .expect("from_obligation sets a digest");
    let digest_b = Certificate::from_obligation::<SmtCertificate>(&b, "w")
        .unwrap_or_else(|error| panic!("valid obligation: {error}"))
        .obligation_digest
        .expect("from_obligation sets a digest");

    assert_eq!(cert_for_a.matches_obligation(&a), Ok(()));
    assert_eq!(
        cert_for_a.matches_obligation(&b),
        Err(TrustError::Mismatch {
            expected: digest_b,
            found: Some(digest_a.clone()),
        })
    );

    let cert_without_digest = Certificate::new("smtlib2", "obligation_a", "w");
    assert_eq!(
        cert_without_digest.matches_obligation(&a),
        Err(TrustError::Mismatch {
            expected: digest_a,
            found: None,
        })
    );
}

#[test]
fn assume_checked_checks_the_statement_correspondence() {
    let a = obligation_a();
    let b = obligation_b();

    let cert_for_b = Certificate::from_obligation::<SmtCertificate>(&b, "w")
        .unwrap_or_else(|error| panic!("valid obligation: {error}"));
    let rejected = unsafe {
        Certified::<SmtCertificate, IsAssociative, i32>::assume_checked(&a, 7, cert_for_b)
    };
    assert!(rejected.is_err());

    let cert_for_a = Certificate::from_obligation::<SmtCertificate>(&a, "w")
        .unwrap_or_else(|error| panic!("valid obligation: {error}"));
    let accepted = unsafe {
        Certified::<SmtCertificate, IsAssociative, i32>::assume_checked(&a, 7, cert_for_a)
    }
    .expect("matching obligation should be accepted");
    assert_eq!(*accepted.value(), 7);
}

fn safety_block(source: &str, function: &str) -> String {
    let fn_marker = format!("pub unsafe fn {function}");
    let fn_pos = source
        .find(&fn_marker)
        .unwrap_or_else(|| panic!("`{fn_marker}` must exist in trust.rs"));
    let before = &source[..fn_pos];
    let safety_pos = before
        .rfind("/// # Safety")
        .unwrap_or_else(|| panic!("`{function}` must have a `# Safety` doc block"));
    let mut block = String::new();
    for line in before[safety_pos..].lines() {
        let trimmed = line.trim_start();
        if let Some(doc) = trimmed.strip_prefix("///") {
            block.push_str(doc.trim_start());
            block.push('\n');
        } else {
            break;
        }
    }
    block
}

#[test]
fn assume_requires_statement_and_assumptions_not_the_proven_condition() {
    let source = include_str!("../src/trust.rs");
    let assume = safety_block(source, "assume");
    for needle in [
        "(1)",
        "(2)",
        "(3)",
        "canonical statement of",
        "obligation_digest",
        "assumption",
        "not required by `assume`",
        "not required here",
        "becomes",
        "into_proven",
    ] {
        assert!(
            assume.contains(needle),
            "assume `# Safety` must contain `{needle}`:\n{assume}"
        );
    }
}

#[test]
fn assume_checked_checks_the_statement_and_requires_the_rest() {
    let source = include_str!("../src/trust.rs");
    let assume_checked = safety_block(source, "assume_checked");
    for needle in [
        "(1)",
        "(2)",
        "(3)",
        "matches_obligation",
        "canonical statement",
        "not required here",
        "becomes required at",
        "cannot check",
        "remains the caller",
        "into_proven",
    ] {
        assert!(
            assume_checked.contains(needle),
            "assume_checked `# Safety` must contain `{needle}`:\n{assume_checked}"
        );
    }
    let lower = assume_checked.to_lowercase();
    assert!(
        !lower.contains("condition (1) is checked"),
        "assume_checked `# Safety` must not claim condition (1) is checked:\n{assume_checked}"
    );
}

#[test]
fn into_proven_requires_all_three() {
    let source = include_str!("../src/trust.rs");
    let into_proven = safety_block(source, "into_proven");
    for needle in [
        "(1)",
        "(2)",
        "(3)",
        "type `T`",
        "assumption",
        "obligation_digest",
        "canonical statement of",
        "type-wide",
    ] {
        assert!(
            into_proven.contains(needle),
            "into_proven `# Safety` must contain `{needle}`:\n{into_proven}"
        );
    }

    let obligation = obligation_a();
    let cert = Certificate::from_obligation::<SmtCertificate>(&obligation, "w")
        .unwrap_or_else(|error| panic!("valid obligation: {error}"));
    assert!(cert.obligation_digest.is_some());
    let certified = unsafe {
        Certified::<SmtCertificate, IsAssociative, i32>::assume_checked(&obligation, 13, cert)
    }
    .expect("matching from_obligation certificate should be accepted");
    let proven = unsafe { certified.into_proven() };
    assert_eq!(*proven.value(), 13);
}

#[test]
fn proof_bridge_mints_only_test_provenance() {
    let obligation = obligation_a();
    let cert = ProofBridge::certificate(&obligation, ProofEvidence::passed_tests("t::a", 8))
        .unwrap_or_else(|error| panic!("valid obligation: {error}"));
    assert_eq!(cert.backend, "karpal-proof");
}
