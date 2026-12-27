// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(any(feature = "std", feature = "alloc"))]

mod common;

use karpal_proof::IsAssociative;
use karpal_verify::{
    Obligation, ObligationBundle, ObligationError, Origin, Parameter, Sort, SymbolDeclaration,
    Term, VerificationTier, export_kani_bundle, export_kani_harness,
};

fn origin() -> Origin {
    Origin::new("karpal-verify-tests", "kani_emission")
}

fn goal(name: &str, conclusion: Term) -> Obligation {
    Obligation::for_property::<IsAssociative>(
        name,
        origin(),
        VerificationTier::External,
        conclusion,
    )
}

fn sym(name: &str) -> Term {
    Term::app(name, [])
}

fn int_param(name: &str) -> Parameter {
    Parameter {
        name: name.to_string(),
        sort: Sort::Int,
    }
}

fn consti(name: &str, value: i64) -> SymbolDeclaration {
    SymbolDeclaration::constant_defined(name, Sort::Int, Term::int(value))
}

#[test]
fn functions_see_their_constant_dependencies() {
    let obligation = goal(
        "demo",
        Term::eq(Term::app("f", [Term::int(0)]), Term::int(1)),
    )
    .with_symbol(SymbolDeclaration::function_defined(
        "f",
        vec![int_param("x")],
        Sort::Int,
        sym("k"),
    ))
    .with_symbol(consti("k", 1));
    assert_eq!(obligation.validate(), Ok(()));

    let harness = export_kani_harness(&obligation).expect("valid obligation should export");
    if let Err(error) =
        common::kani_shim::compile(&harness.source, &harness.harness_name, "const_ref")
    {
        panic!(
            "generated harness must compile:\n{}\n{error}",
            harness.source
        );
    }
}

#[test]
fn predicates_and_variables_are_typed() {
    let predicate = goal("demo", Term::app("f", [Term::int(0)])).with_symbol(
        SymbolDeclaration::function_defined(
            "f",
            vec![int_param("x")],
            Sort::Bool,
            Term::eq(Term::var("x"), Term::int(0)),
        ),
    );
    assert_eq!(predicate.validate(), Ok(()));
    let harness = export_kani_harness(&predicate).expect("valid predicate should export");
    if let Err(error) =
        common::kani_shim::compile_and_run(&harness.source, &harness.harness_name, "predicate")
    {
        panic!(
            "predicate harness must compile and run:\n{}\n{error}",
            harness.source
        );
    }

    let arith_var = goal(
        "demo",
        Term::eq(Term::add(Term::var("x"), Term::int(0)), Term::var("x")),
    )
    .with_variable("x", Sort::Int);
    assert_eq!(arith_var.validate(), Ok(()));
    let harness = export_kani_harness(&arith_var).expect("valid obligation should export");
    assert!(
        harness.source.contains("let x: i64 = kani::any();"),
        "quantified variable must be typed:\n{}",
        harness.source
    );
    if let Err(error) =
        common::kani_shim::compile_and_run(&harness.source, &harness.harness_name, "arith_var")
    {
        panic!(
            "arith_var harness must compile and run:\n{}\n{error}",
            harness.source
        );
    }
}

#[test]
fn unsupported_shapes_are_refused_typedly() {
    // Sort::Real has no Rust rendering in the Kani backend.
    let obligation =
        goal("real_var", Term::eq(Term::var("x"), Term::var("x"))).with_variable("x", Sort::Real);
    assert_eq!(obligation.validate(), Ok(()));

    match export_kani_harness(&obligation) {
        Err(ObligationError::UnsupportedExport { backend, reason }) => {
            assert_eq!(backend, "kani");
            assert!(!reason.is_empty(), "the refusal must carry a reason");
        }
        other => panic!("expected typed UnsupportedExport refusal, got {other:?}"),
    }

    let bundle = ObligationBundle::new("unsupported", origin()).with(obligation);
    match export_kani_bundle(&bundle) {
        Err(ObligationError::UnsupportedExport { backend, .. }) => assert_eq!(backend, "kani"),
        other => panic!("expected bundle export to refuse unsupported sort, got {other:?}"),
    }
}

#[test]
fn opaque_symbols_are_refused_typedly_without_panics_or_format_source() {
    let cases = [
        goal("opaque_k", Term::eq(Term::app("k", []), Term::int(1)))
            .with_symbol(SymbolDeclaration::constant("k", Sort::Int)),
        goal(
            "opaque_f",
            Term::eq(Term::app("f", [Term::int(0)]), Term::int(0)),
        )
        .with_symbol(SymbolDeclaration::function(
            "f",
            vec![int_param("x")],
            Sort::Int,
        )),
        goal("opaque_brace", Term::eq(Term::app("a{", []), Term::int(0)))
            .with_symbol(SymbolDeclaration::constant("a{", Sort::Int)),
    ];
    for obligation in cases {
        match export_kani_harness(&obligation) {
            Err(ObligationError::UnsupportedExport { backend, reason }) => {
                assert_eq!(backend, "kani");
                assert!(!reason.is_empty());
            }
            other => panic!(
                "opaque obligation `{}` must refuse typed, got {other:?}",
                obligation.name
            ),
        }
        let bundle = ObligationBundle::new("opaque", origin()).with(obligation);
        assert!(matches!(
            export_kani_bundle(&bundle),
            Err(ObligationError::UnsupportedExport {
                backend: "kani",
                ..
            })
        ));
    }
}

#[test]
fn the_w4_example_still_compiles() {
    // The existing law_semantics::the_generated_kani_expression_compiles owns
    // this assertion; keep the same shape compiling through the shim too.
    let obligation = goal(
        "generated_expression",
        Term::eq(
            Term::add(Term::int(i64::MAX), Term::int(1)),
            Term::int(i64::MIN),
        ),
    );
    assert_eq!(obligation.validate(), Ok(()));
    let harness = export_kani_harness(&obligation).expect("valid obligation should export");
    assert!(
        harness
            .source
            .contains("(9223372036854775807i64).checked_add((1i64))"),
        "expected typed parenthesised operands:\n{}",
        harness.source
    );
    if let Err(error) = common::kani_shim::compile(&harness.source, &harness.harness_name, "w4") {
        panic!(
            "W4 literal harness must compile:\n{}\n{error}",
            harness.source
        );
    }
}
