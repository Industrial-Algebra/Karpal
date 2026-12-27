// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(any(feature = "std", feature = "alloc"))]

use std::collections::BTreeSet;

use karpal_proof::IsAssociative;
use karpal_verify::{
    Certificate, Obligation, Origin, SmtCertificate, Sort, SymbolDeclaration, Term,
    VerificationTier,
};

fn origin() -> Origin {
    Origin::new("karpal-verify-tests", "canonical_encoding")
}

#[test]
fn literal_true_and_variable_true_have_different_canonical_bytes_and_digests() {
    let literal = Obligation::for_property::<IsAssociative>(
        "true_statement",
        origin(),
        VerificationTier::External,
        Term::bool(true),
    )
    .with_variable("val", Sort::Bool);
    let variable = Obligation::for_property::<IsAssociative>(
        "true_statement",
        origin(),
        VerificationTier::External,
        Term::var("val"),
    )
    .with_variable("val", Sort::Bool);

    let literal_canonical = literal.canonical();
    let variable_canonical = variable.canonical();
    assert!(literal_canonical.contains("(bool true)"));
    assert!(variable_canonical.contains("(var 3:val)"));
    assert_ne!(literal_canonical, variable_canonical);

    let literal_digest = Certificate::from_obligation::<SmtCertificate>(&literal, "w")
        .unwrap_or_else(|error| panic!("valid obligation: {error}"))
        .obligation_digest
        .expect("digest should be present");
    let variable_digest = Certificate::from_obligation::<SmtCertificate>(&variable, "w")
        .unwrap_or_else(|error| panic!("valid obligation: {error}"))
        .obligation_digest
        .expect("digest should be present");
    assert_ne!(literal_digest, variable_digest);
}

#[test]
fn every_name_is_length_prefixed_and_round_trips() {
    let names = ["a", "ab", "a b", "4:x", ":"];
    let mut canonicals = BTreeSet::new();
    for name in names {
        let obligation = Obligation::for_property::<IsAssociative>(
            "name_encoding",
            origin(),
            VerificationTier::External,
            Term::eq(Term::var(name), Term::var(name)),
        )
        .with_variable(name, Sort::Int);
        let canonical = obligation.canonical();
        let prefixed = format!("{}:{}", name.len(), name);
        assert!(
            canonical.contains(&format!("variable {prefixed} : Int")),
            "missing length-prefixed variable `{prefixed}` in:\n{canonical}"
        );
        assert!(
            canonical.contains(&format!("(var {prefixed})")),
            "missing length-prefixed term variable `{prefixed}` in:\n{canonical}"
        );
        canonicals.insert(canonical);
    }
    assert_eq!(canonicals.len(), names.len());
}

#[test]
fn version_line_is_first() {
    let obligation = Obligation::associativity("version_check", origin(), Sort::Int, "combine");
    assert!(obligation.canonical().starts_with("karpal-obligation 2\n"));
}

#[test]
fn arity_is_explicit_for_empty_and_nested_applications() {
    let obligation = Obligation::for_property::<IsAssociative>(
        "applications",
        origin(),
        VerificationTier::External,
        Term::and(vec![
            Term::eq(Term::app("f", []), Term::int(0)),
            Term::eq(
                Term::app("g", [Term::app("g", [Term::int(0)])]),
                Term::int(0),
            ),
        ]),
    )
    .with_symbol(SymbolDeclaration::constant("f", Sort::Int))
    .with_symbol(SymbolDeclaration::function(
        "g",
        vec![karpal_verify::Parameter {
            name: "x".into(),
            sort: Sort::Int,
        }],
        Sort::Int,
    ));
    assert_eq!(obligation.validate(), Ok(()));
    let canonical = obligation.canonical();
    assert!(canonical.contains("(app 1:f 0)"));
    assert!(canonical.contains("(app 1:g 1 (app 1:g 1 (int 0)))"));
    assert!(canonical.contains("(and 2 "));
}
