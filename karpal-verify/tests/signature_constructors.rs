// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(any(feature = "std", feature = "alloc"))]

//! Signature-driven direct constructors validate at their fallible boundary.
//!
//! Every direct `_in` constructor resolves its signature roles and then
//! validates the completed obligation before returning it. Cross-law conflicts
//! remain the bundle's `InconsistentSymbol` responsibility at interning.

mod common;

use karpal_verify::{
    AlgebraicSignature, Obligation, ObligationBundle, ObligationError, Origin, Sort,
};

fn origin() -> Origin {
    Origin::new("karpal-verify-tests", "signature_constructors")
}

fn duplicate(name: &str) -> Result<Obligation, ObligationError> {
    Err(ObligationError::DuplicateDeclaration {
        name: name.to_string(),
    })
}

#[test]
fn direct_identity_constructors_reject_conflicting_roles_immediately() {
    let sig = AlgebraicSignature::monoid(Sort::Int, "op", "op");
    assert_eq!(
        Obligation::left_identity_in("left_identity", origin(), &sig, "combine", "identity"),
        duplicate("op")
    );
    assert_eq!(
        Obligation::right_identity_in("right_identity", origin(), &sig, "combine", "identity"),
        duplicate("op")
    );
    assert_eq!(
        Obligation::monoid_identity_in("monoid_identity", origin(), &sig),
        duplicate("op")
    );
    assert_eq!(
        ObligationBundle::monoid_in("monoid", origin(), &sig),
        Err(ObligationError::DuplicateDeclaration {
            name: "op".to_string()
        })
    );
}

#[test]
fn direct_group_constructors_reject_conflicting_roles_immediately() {
    let binary_unary = AlgebraicSignature::group(Sort::Int, "op", "e", "op");
    assert_eq!(
        Obligation::left_inverse_in("left_inverse", origin(), &binary_unary),
        duplicate("op")
    );
    assert_eq!(
        Obligation::right_inverse_in("right_inverse", origin(), &binary_unary),
        duplicate("op")
    );

    let unary_constant = AlgebraicSignature::group(Sort::Int, "op", "inv", "inv");
    assert_eq!(
        Obligation::left_inverse_in("left_inverse", origin(), &unary_constant),
        duplicate("inv")
    );
    assert_eq!(
        Obligation::right_inverse_in("right_inverse", origin(), &unary_constant),
        duplicate("inv")
    );
}

#[test]
fn distributivity_interns_identical_binary_roles_but_annihilators_reject_conflicts() {
    let sig = AlgebraicSignature::semiring(Sort::Int, "op", "op", "op", "op");

    for obligation in [
        Obligation::left_distributivity_in("left_distributivity", origin(), &sig)
            .expect("identical binary roles are interned and valid"),
        Obligation::right_distributivity_in("right_distributivity", origin(), &sig)
            .expect("identical binary roles are interned and valid"),
    ] {
        assert_eq!(obligation.validate(), Ok(()));
        let symbols: Vec<_> = obligation.symbols().collect();
        assert_eq!(symbols.len(), 1, "expected one interned binary symbol");
        assert_eq!(symbols[0].name, "op");
        assert_eq!(symbols[0].arity(), 2);
    }

    assert_eq!(
        Obligation::left_annihilator_in("left_annihilator", origin(), &sig),
        duplicate("op")
    );
    assert_eq!(
        Obligation::right_annihilator_in("right_annihilator", origin(), &sig),
        duplicate("op")
    );
}

#[test]
fn cross_law_conflicts_remain_bundle_inconsistent_symbol_errors() {
    let sig = AlgebraicSignature::semiring(Sort::Int, "op", "mul", "zero", "op");

    let constituents = [
        Obligation::associativity_in("add_associativity", origin(), &sig, "add"),
        Obligation::additive_commutativity_in("add_commutativity", origin(), &sig),
        Obligation::left_identity_in("zero_left_identity", origin(), &sig, "add", "zero"),
        Obligation::right_identity_in("zero_right_identity", origin(), &sig, "add", "zero"),
        Obligation::associativity_in("mul_associativity", origin(), &sig, "mul"),
        Obligation::left_identity_in("one_left_identity", origin(), &sig, "mul", "one"),
        Obligation::right_identity_in("one_right_identity", origin(), &sig, "mul", "one"),
        Obligation::left_distributivity_in("left_distributivity", origin(), &sig),
        Obligation::right_distributivity_in("right_distributivity", origin(), &sig),
        Obligation::left_annihilator_in("left_annihilation", origin(), &sig),
        Obligation::right_annihilator_in("right_annihilation", origin(), &sig),
    ];
    for obligation in constituents {
        let obligation = obligation.expect("constituent law is individually valid");
        assert_eq!(obligation.validate(), Ok(()));
    }

    assert_eq!(
        ObligationBundle::semiring_in("semiring", origin(), &sig),
        Err(ObligationError::InconsistentSymbol {
            name: "op".to_string()
        })
    );
}

fn assert_valid(label: &str, result: Result<Obligation, ObligationError>) -> Obligation {
    let obligation = result.unwrap_or_else(|error| panic!("{label} failed: {error:?}"));
    assert_eq!(obligation.validate(), Ok(()), "{label} must validate");
    obligation
}

#[test]
fn all_direct_in_constructors_return_valid_obligations() {
    let semigroup = AlgebraicSignature::semigroup(Sort::Int, "op");
    let monoid = AlgebraicSignature::monoid(Sort::Int, "op", "e");
    let group = AlgebraicSignature::group(Sort::Int, "op", "e", "inv");
    let semiring = AlgebraicSignature::semiring(Sort::Int, "add", "mul", "zero", "one");
    let lattice = AlgebraicSignature::lattice(Sort::Int, "meet", "join");

    assert_valid(
        "associativity_in",
        Obligation::associativity_in("associativity", origin(), &semigroup, "combine"),
    );
    assert_valid(
        "commutativity_in",
        Obligation::commutativity_in("commutativity", origin(), &semigroup, "combine"),
    );
    assert_valid(
        "additive_commutativity_in",
        Obligation::additive_commutativity_in("additive_commutativity", origin(), &semiring),
    );
    assert_valid(
        "monoid_identity_in",
        Obligation::monoid_identity_in("monoid_identity", origin(), &monoid),
    );
    assert_valid(
        "left_identity_in",
        Obligation::left_identity_in("left_identity", origin(), &monoid, "combine", "identity"),
    );
    assert_valid(
        "right_identity_in",
        Obligation::right_identity_in("right_identity", origin(), &monoid, "combine", "identity"),
    );
    assert_valid(
        "left_inverse_in",
        Obligation::left_inverse_in("left_inverse", origin(), &group),
    );
    assert_valid(
        "right_inverse_in",
        Obligation::right_inverse_in("right_inverse", origin(), &group),
    );
    assert_valid(
        "left_distributivity_in",
        Obligation::left_distributivity_in("left_distributivity", origin(), &semiring),
    );
    assert_valid(
        "right_distributivity_in",
        Obligation::right_distributivity_in("right_distributivity", origin(), &semiring),
    );
    assert_valid(
        "left_annihilator_in",
        Obligation::left_annihilator_in("left_annihilator", origin(), &semiring),
    );
    assert_valid(
        "right_annihilator_in",
        Obligation::right_annihilator_in("right_annihilator", origin(), &semiring),
    );
    assert_valid(
        "idempotency_in",
        Obligation::idempotency_in("idempotency", origin(), &lattice, "meet"),
    );
    assert_valid(
        "absorption_in",
        Obligation::absorption_in("absorption", origin(), &lattice),
    );

    // Repeated-identical-binary controls: a lattice whose meet and join share
    // one symbol, and a semiring whose add and mul share one symbol.
    let shared_lattice = AlgebraicSignature::lattice(Sort::Int, "op", "op");
    assert_valid(
        "idempotency_in shared lattice",
        Obligation::idempotency_in("idempotency", origin(), &shared_lattice, "meet"),
    );
    assert_valid(
        "absorption_in shared lattice",
        Obligation::absorption_in("absorption", origin(), &shared_lattice),
    );
    let shared_semiring = AlgebraicSignature::semiring(Sort::Int, "op", "op", "zero", "one");
    assert_valid(
        "left_distributivity_in shared semiring",
        Obligation::left_distributivity_in("left_distributivity", origin(), &shared_semiring),
    );
    assert_valid(
        "right_distributivity_in shared semiring",
        Obligation::right_distributivity_in("right_distributivity", origin(), &shared_semiring),
    );
}

#[test]
fn all_direct_in_constructors_reject_an_empty_obligation_name() {
    let semigroup = AlgebraicSignature::semigroup(Sort::Int, "op");
    let monoid = AlgebraicSignature::monoid(Sort::Int, "op", "e");
    let group = AlgebraicSignature::group(Sort::Int, "op", "e", "inv");
    let semiring = AlgebraicSignature::semiring(Sort::Int, "add", "mul", "zero", "one");
    let lattice = AlgebraicSignature::lattice(Sort::Int, "meet", "join");

    let results: Vec<(&str, Result<Obligation, ObligationError>)> = vec![
        (
            "associativity_in",
            Obligation::associativity_in("", origin(), &semigroup, "combine"),
        ),
        (
            "commutativity_in",
            Obligation::commutativity_in("", origin(), &semigroup, "combine"),
        ),
        (
            "additive_commutativity_in",
            Obligation::additive_commutativity_in("", origin(), &semiring),
        ),
        (
            "monoid_identity_in",
            Obligation::monoid_identity_in("", origin(), &monoid),
        ),
        (
            "left_identity_in",
            Obligation::left_identity_in("", origin(), &monoid, "combine", "identity"),
        ),
        (
            "right_identity_in",
            Obligation::right_identity_in("", origin(), &monoid, "combine", "identity"),
        ),
        (
            "left_inverse_in",
            Obligation::left_inverse_in("", origin(), &group),
        ),
        (
            "right_inverse_in",
            Obligation::right_inverse_in("", origin(), &group),
        ),
        (
            "left_distributivity_in",
            Obligation::left_distributivity_in("", origin(), &semiring),
        ),
        (
            "right_distributivity_in",
            Obligation::right_distributivity_in("", origin(), &semiring),
        ),
        (
            "left_annihilator_in",
            Obligation::left_annihilator_in("", origin(), &semiring),
        ),
        (
            "right_annihilator_in",
            Obligation::right_annihilator_in("", origin(), &semiring),
        ),
        (
            "idempotency_in",
            Obligation::idempotency_in("", origin(), &lattice, "meet"),
        ),
        (
            "absorption_in",
            Obligation::absorption_in("", origin(), &lattice),
        ),
    ];
    assert_eq!(results.len(), 14);
    for (label, result) in results {
        assert_eq!(result, Err(ObligationError::EmptyName), "{label}");
    }
}

#[test]
fn missing_roles_keep_their_signature_errors() {
    let empty = AlgebraicSignature::new(Sort::Int);
    assert_eq!(
        Obligation::associativity_in("associativity", origin(), &empty, "combine"),
        Err(ObligationError::MissingRole {
            role: "combine".to_string()
        })
    );
    assert_eq!(
        Obligation::idempotency_in("idempotency", origin(), &empty, "meet"),
        Err(ObligationError::MissingRole {
            role: "meet".to_string()
        })
    );

    let monoid = AlgebraicSignature::monoid(Sort::Int, "op", "e");
    assert_eq!(
        Obligation::left_inverse_in("left_inverse", origin(), &monoid),
        Err(ObligationError::MissingRole {
            role: "inverse".to_string()
        })
    );
    assert_eq!(
        Obligation::right_inverse_in("right_inverse", origin(), &monoid),
        Err(ObligationError::MissingRole {
            role: "inverse".to_string()
        })
    );

    let semigroup = AlgebraicSignature::semigroup(Sort::Int, "op");
    assert_eq!(
        Obligation::monoid_identity_in("monoid_identity", origin(), &semigroup),
        Err(ObligationError::MissingRole {
            role: "identity".to_string()
        })
    );
    assert_eq!(
        Obligation::left_identity_in("left_identity", origin(), &semigroup, "combine", "identity"),
        Err(ObligationError::MissingRole {
            role: "identity".to_string()
        })
    );
    assert_eq!(
        Obligation::right_identity_in(
            "right_identity",
            origin(),
            &semigroup,
            "combine",
            "identity",
        ),
        Err(ObligationError::MissingRole {
            role: "identity".to_string()
        })
    );
    assert_eq!(
        Obligation::additive_commutativity_in("additive_commutativity", origin(), &semigroup),
        Err(ObligationError::MissingRole {
            role: "add".to_string()
        })
    );
    let no_zero = AlgebraicSignature::new(Sort::Int)
        .with_binary("add", "+")
        .with_binary("mul", "*")
        .with_constant("one", "1");
    assert_eq!(
        Obligation::left_annihilator_in("left_annihilator", origin(), &no_zero),
        Err(ObligationError::MissingRole {
            role: "zero".to_string()
        })
    );
    assert_eq!(
        Obligation::right_annihilator_in("right_annihilator", origin(), &no_zero),
        Err(ObligationError::MissingRole {
            role: "zero".to_string()
        })
    );

    let meet_only = AlgebraicSignature::new(Sort::Int).with_binary("meet", "meet");
    assert_eq!(
        Obligation::absorption_in("absorption", origin(), &meet_only),
        Err(ObligationError::MissingRole {
            role: "join".to_string()
        })
    );
    assert_eq!(
        Obligation::left_distributivity_in("left_distributivity", origin(), &semigroup),
        Err(ObligationError::MissingRole {
            role: "add".to_string()
        })
    );
}
