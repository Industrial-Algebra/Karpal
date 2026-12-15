// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use karpal_proof::IsAssociative;
use karpal_verify::{
    Obligation, ObligationBundle, ObligationError, Origin, Parameter, Sort, SymbolDeclaration,
    Term, VerificationTier, export_kani_harness, export_lean_bundle, export_smt_obligation,
};

fn origin() -> Origin {
    Origin::new("karpal-verify-tests", "scoping")
}

fn base(conclusion: Term) -> Obligation {
    Obligation::for_property::<IsAssociative>(
        "scoping_case",
        origin(),
        VerificationTier::External,
        conclusion,
    )
}

#[test]
fn a_parameter_cannot_shadow_a_declaration() {
    let obligation = base(Term::bool(true))
        .with_symbol(SymbolDeclaration::constant_defined(
            "k",
            Sort::Int,
            Term::int(1),
        ))
        .with_symbol(SymbolDeclaration::function_defined(
            "f",
            vec![Parameter {
                name: "k".into(),
                sort: Sort::Int,
            }],
            Sort::Int,
            Term::app("k", []),
        ));
    assert_eq!(
        obligation.validate(),
        Err(ObligationError::ParameterShadowsDeclaration {
            parameter: "k".to_string(),
            declaration: "k".to_string(),
        })
    );
}

#[test]
fn numeric_and_boolean_literal_names_are_rejected() {
    for name in ["0", "true"] {
        let obligation =
            base(Term::bool(true)).with_symbol(SymbolDeclaration::constant(name, Sort::Int));
        assert_eq!(
            obligation.validate(),
            Err(ObligationError::ReservedName {
                name: name.to_string(),
            })
        );
    }
    let smt_source = include_str!("../src/smt.rs");
    let lean_source = include_str!("../src/lean.rs");
    assert_eq!(smt_source.matches("parse::<i64>").count(), 0);
    assert_eq!(lean_source.matches("parse::<i64>").count(), 0);
}

#[test]
fn exporters_agree_with_the_checker_on_function_position() {
    let obligation = base(Term::eq(Term::app("f", [Term::int(0)]), Term::app("k", [])))
        .with_symbol(SymbolDeclaration::constant("k", Sort::Int))
        .with_symbol(SymbolDeclaration::function_defined(
            "f",
            vec![Parameter {
                name: "x".into(),
                sort: Sort::Int,
            }],
            Sort::Int,
            Term::app("k", []),
        ));
    assert_eq!(obligation.validate(), Ok(()));

    let smt = export_smt_obligation(&obligation);
    let lean_bundle = ObligationBundle::new("scoping", origin()).with(obligation.clone());
    let lean = export_lean_bundle("KarpalVerify", &lean_bundle);
    let kani = export_kani_harness(&obligation);
    assert!(smt.contains("k"), "SMT export should name the symbol k");
    assert!(
        smt.contains("(define-fun f"),
        "SMT should keep the definition of f"
    );
    assert!(lean.contains("k"), "Lean export should name the symbol k");
    assert!(
        lean.contains("let f : Int → Int := fun (x : Int) => k;"),
        "Lean should place the definition inside the theorem:\n{lean}"
    );
    assert!(
        !lean.contains("\ndef f"),
        "Lean must not emit a module-level def"
    );
    assert!(
        kani.source.contains('k'),
        "Kani export should name the symbol k"
    );
}

#[test]
fn definition_cycles_are_rejected() {
    let self_cycle = base(Term::bool(true)).with_symbol(SymbolDeclaration::constant_defined(
        "k",
        Sort::Int,
        Term::add(Term::app("k", []), Term::int(1)),
    ));
    assert_eq!(
        self_cycle.validate(),
        Err(ObligationError::DefinitionCycle {
            names: vec!["k".to_string()],
        })
    );

    let mutual = base(Term::bool(true))
        .with_symbol(SymbolDeclaration::constant_defined(
            "k",
            Sort::Int,
            Term::app("j", []),
        ))
        .with_symbol(SymbolDeclaration::constant_defined(
            "j",
            Sort::Int,
            Term::add(Term::app("k", []), Term::int(1)),
        ));
    assert_eq!(
        mutual.validate(),
        Err(ObligationError::DefinitionCycle {
            names: vec!["j".to_string(), "k".to_string()],
        })
    );
}

#[test]
fn named_empty_sort_is_rejected() {
    let obligation = base(Term::bool(true)).with_variable("x", Sort::Named(String::new()));
    assert_eq!(obligation.validate(), Err(ObligationError::EmptyName));
}
