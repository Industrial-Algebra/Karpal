// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(any(feature = "std", feature = "alloc"))]

use karpal_verify::{Declaration, Obligation, Origin, Sort, Term};

fn origin() -> Origin {
    Origin::new("karpal-verify-tests", "builder_labels")
}

#[test]
fn labels_name_the_law_stated() {
    assert_eq!(
        Obligation::monoid_identity("m", origin(), Sort::Int, "combine", "e").property,
        "HasIdentity"
    );
    assert_eq!(
        Obligation::left_distributivity("l", origin(), Sort::Int, "add", "mul").property,
        "LeftDistributes"
    );
    assert_eq!(
        Obligation::right_distributivity("r", origin(), Sort::Int, "add", "mul").property,
        "RightDistributes"
    );
    assert_eq!(
        Obligation::left_annihilator("la", origin(), Sort::Int, "mul", "zero").property,
        "LeftAnnihilates"
    );
    assert_eq!(
        Obligation::right_annihilator("ra", origin(), Sort::Int, "mul", "zero").property,
        "RightAnnihilates"
    );
    assert_eq!(
        Obligation::left_identity("li", origin(), Sort::Int, "combine", "e").property,
        "HasLeftIdentity"
    );
    assert_eq!(
        Obligation::right_identity("ri", origin(), Sort::Int, "combine", "e").property,
        "HasRightIdentity"
    );
}

#[test]
fn inverse_builders_take_inverse_then_identity() {
    let left = Obligation::left_inverse("n", origin(), Sort::Int, "plus", "neg", "zero");
    assert_eq!(left.validate(), Ok(()));
    assert!(left.symbols().any(|symbol| {
        symbol.name == "neg" && symbol.result == Sort::Int && symbol.parameters.len() == 1
    }));
    assert!(left.symbols().any(|symbol| {
        symbol.name == "zero" && symbol.result == Sort::Int && symbol.parameters.is_empty()
    }));
    let left_var = match left.variables().next().unwrap() {
        Declaration::Variable { name, .. } => name.clone(),
        Declaration::Symbol(_) => unreachable!(),
    };
    assert_eq!(
        left.conclusion,
        Term::eq(
            Term::app(
                "plus",
                [
                    Term::app("neg", [Term::var(left_var.clone())]),
                    Term::var(left_var.clone()),
                ],
            ),
            Term::app("zero", []),
        )
    );

    let right = Obligation::right_inverse("n", origin(), Sort::Int, "plus", "neg", "zero");
    assert_eq!(right.validate(), Ok(()));
    let right_var = match right.variables().next().unwrap() {
        Declaration::Variable { name, .. } => name.clone(),
        Declaration::Symbol(_) => unreachable!(),
    };
    assert_eq!(
        right.conclusion,
        Term::eq(
            Term::app(
                "plus",
                [
                    Term::var(right_var.clone()),
                    Term::app("neg", [Term::var(right_var.clone())]),
                ],
            ),
            Term::app("zero", []),
        )
    );
}
