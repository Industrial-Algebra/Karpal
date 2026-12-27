// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(any(feature = "std", feature = "alloc"))]

use karpal_proof::IsAssociative;
use karpal_verify::{
    AlgebraicSignature, Obligation, ObligationBundle, ObligationError, Origin, Parameter, Sort,
    SymbolDeclaration, Term, VerificationTier, export_kani_harness, export_lean_bundle,
    export_smt_obligation,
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

    let smt = export_smt_obligation(&obligation).expect("valid obligation should export");
    let lean_bundle = ObligationBundle::new("scoping", origin()).with(obligation.clone());
    let lean = export_lean_bundle("KarpalVerify", &lean_bundle).expect("scoping bundle exports");
    let kani = export_kani_harness(&obligation);
    assert!(smt.contains("k"), "SMT export should name the symbol k");
    assert!(
        smt.contains("(define-fun f"),
        "SMT should keep the definition of f"
    );
    assert!(lean.contains("k"), "Lean export should name the symbol k");
    let definition_line =
        "private def «scoping_case__d0» («x» : Int) : Int := «k» -- «scoping_case__d0» = f";
    let definition_position = lean
        .find(definition_line)
        .unwrap_or_else(|| panic!("Lean should emit the allocated definition:\n{lean}"));
    let theorem_position = lean
        .find("theorem «scoping_case»")
        .unwrap_or_else(|| panic!("Lean should emit the theorem:\n{lean}"));
    assert!(
        definition_position < theorem_position,
        "Lean should define the allocated symbol before the theorem:\n{lean}"
    );
    assert!(
        !lean.lines().any(|line| {
            let trimmed = line.trim_start();
            let declaration = trimmed
                .strip_prefix("private def ")
                .or_else(|| trimmed.strip_prefix("protected def "))
                .or_else(|| trimmed.strip_prefix("def "));
            declaration
                .is_some_and(|rest| matches!(rest.split_whitespace().next(), Some("f" | "«f»")))
        }),
        "Lean must not emit a module-level def for f (bare or quoted):\n{lean}"
    );
    match kani {
        Err(ObligationError::UnsupportedExport { backend, reason }) => {
            assert_eq!(backend, "kani");
            assert!(!reason.is_empty());
        }
        other => panic!("opaque k must be refused by Kani typed, got {other:?}"),
    }
}

#[test]
fn exporters_agree_for_defined_symbols_in_function_position() {
    let obligation = base(Term::eq(Term::app("f", [Term::int(0)]), Term::app("k", [])))
        .with_symbol(SymbolDeclaration::constant_defined(
            "k",
            Sort::Int,
            Term::int(1),
        ))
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

    let smt = export_smt_obligation(&obligation).expect("defined-scoping SMT exports");
    let lean_bundle = ObligationBundle::new("defined_scoping", origin()).with(obligation.clone());
    let lean =
        export_lean_bundle("KarpalVerify", &lean_bundle).expect("defined-scoping Lean exports");
    let kani = export_kani_harness(&obligation).expect("defined-scoping Kani exports");
    let kani_bundle = ObligationBundle::new("defined_scoping", origin()).with(obligation);
    assert_eq!(kani_bundle.validate(), Ok(()));
    assert_eq!(
        karpal_verify::export_kani_bundle(&kani_bundle)
            .expect("defined bundle exports Kani")
            .len(),
        1
    );

    assert!(smt.contains("(define-const k Int 1)"));
    assert!(smt.contains("(define-fun f"));
    assert!(lean.contains("theorem «scoping_case»"));
    assert!(lean.contains("private def «scoping_case__d0»"));
    assert!(kani.source.contains("fn scoping_case__f(x: i64) -> i64"));
    assert!(kani.source.contains("fn k() -> i64"));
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

#[test]
fn a_defined_body_cannot_reference_a_quantified_variable() {
    // A symbol's body is closed except for its own parameters: `y` is a
    // quantified variable of the obligation, not a parameter of `f`.
    let obligation = base(Term::eq(Term::app("f", [Term::int(1)]), Term::int(1)))
        .with_variable("y", Sort::Int)
        .with_symbol(SymbolDeclaration::function_defined(
            "f",
            vec![Parameter {
                name: "x".into(),
                sort: Sort::Int,
            }],
            Sort::Int,
            Term::add(Term::var("x"), Term::var("y")),
        ));
    assert_eq!(
        obligation.validate(),
        Err(ObligationError::UndeclaredVariable { name: "y".into() })
    );
}

#[test]
fn bundle_validation_rejects_inconsistent_symbols_and_duplicate_obligations() {
    let int_param = |name: &str| Parameter {
        name: name.into(),
        sort: Sort::Int,
    };
    let op = |arity: usize| {
        let names = ["a", "b"];
        SymbolDeclaration::function(
            "op",
            names[..arity].iter().map(|name| int_param(name)).collect(),
            Sort::Int,
        )
    };
    let law = |name: &str, conclusion: Term, symbol: SymbolDeclaration| {
        Obligation::for_property::<IsAssociative>(
            name,
            origin(),
            VerificationTier::External,
            conclusion,
        )
        .with_symbol(symbol)
    };
    let first = law(
        "first",
        Term::eq(Term::app("op", [Term::int(1), Term::int(2)]), Term::int(3)),
        op(2),
    );
    let consistent = law(
        "second",
        Term::eq(Term::app("op", [Term::int(4), Term::int(5)]), Term::int(6)),
        op(2),
    );
    let inconsistent = law(
        "second",
        Term::eq(Term::app("op", [Term::int(1)]), Term::int(3)),
        op(1),
    );
    assert!(
        ObligationBundle::new("b", origin())
            .with(first.clone())
            .with(consistent)
            .validate()
            .is_ok()
    );
    assert_eq!(
        ObligationBundle::new("b", origin())
            .with(first.clone())
            .with(inconsistent)
            .validate(),
        Err(ObligationError::InconsistentSymbol { name: "op".into() })
    );
    assert_eq!(
        ObligationBundle::new("b", origin())
            .with(first.clone())
            .with(first)
            .validate(),
        Err(ObligationError::DuplicateDeclaration {
            name: "first".into()
        })
    );
}

#[test]
fn identical_shared_role_declarations_are_interned() {
    let signature = AlgebraicSignature::semiring(Sort::Int, "op", "op", "zero", "one");
    let bundle = ObligationBundle::semiring_in("shared", origin(), &signature)
        .expect("shared roles should build");
    assert_eq!(bundle.validate(), Ok(()));
    for obligation in bundle.obligations() {
        assert_eq!(
            obligation.validate(),
            Ok(()),
            "obligation {} should validate",
            obligation.name
        );
    }

    let op = |arity: usize| {
        let names = ["a", "b"];
        SymbolDeclaration::function(
            "op",
            names[..arity]
                .iter()
                .map(|name| Parameter {
                    name: (*name).into(),
                    sort: Sort::Int,
                })
                .collect(),
            Sort::Int,
        )
    };
    let interned = base(Term::bool(true)).with_symbol(op(2)).with_symbol(op(2));
    assert_eq!(interned.validate(), Ok(()));
    assert_eq!(interned.symbols().count(), 1);

    let duplicate = base(Term::bool(true)).with_symbol(op(2)).with_symbol(op(1));
    assert_eq!(
        duplicate.validate(),
        Err(ObligationError::DuplicateDeclaration {
            name: "op".to_string(),
        })
    );
}
