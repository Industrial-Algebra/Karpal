// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "alloc")]

use karpal_proof::IsAssociative;
#[cfg(feature = "std")]
use karpal_verify::{
    ArtifactError, ArtifactLayout, LeanConfig, ObligationBundle, SmtConfig,
    dry_run_bundle_artifacts, write_bundle_artifacts,
};
use karpal_verify::{
    Obligation, ObligationError, Origin, Parameter, Sort, SymbolDeclaration, Term,
    VerificationTier, export_smt_obligation,
};

fn origin() -> Origin {
    Origin::new("karpal-verify-tests", "smt_emission")
}

fn goal(name: &str, conclusion: Term) -> Obligation {
    Obligation::for_property::<IsAssociative>(
        name,
        origin(),
        VerificationTier::External,
        conclusion,
    )
}

fn int_param(name: &str) -> Parameter {
    Parameter {
        name: name.to_string(),
        sort: Sort::Int,
    }
}

fn collision_obligation(name: &str, left: &str, right: &str) -> Obligation {
    goal(name, Term::eq(Term::app(left, []), Term::app(right, [])))
        .with_symbol(SymbolDeclaration::constant(left, Sort::Int))
        .with_symbol(SymbolDeclaration::constant(right, Sort::Int))
}

fn assert_smt_refusal(obligation: &Obligation) {
    match export_smt_obligation(obligation) {
        Err(ObligationError::UnsupportedExport { backend, reason }) => {
            assert_eq!(backend, "smt");
            assert!(!reason.is_empty(), "the refusal must carry a reason");
        }
        other => panic!("expected typed SMT UnsupportedExport, got {other:?}"),
    }
}

#[test]
fn smt_symbol_payloads_capture_quoted_simple_identity() {
    let quoted_vs_simple = collision_obligation("quoted_simple", "k|k", "k_k");
    assert_eq!(quoted_vs_simple.validate(), Ok(()));
    assert_smt_refusal(&quoted_vs_simple);

    let reverse_quoted_vs_simple = collision_obligation("quoted_simple_reverse", "k_k", "k|k");
    assert_eq!(reverse_quoted_vs_simple.validate(), Ok(()));
    assert_smt_refusal(&reverse_quoted_vs_simple);

    let normalized_payloads = collision_obligation("normalized_payload", "a-|", "a-_");
    assert_eq!(normalized_payloads.validate(), Ok(()));
    assert_smt_refusal(&normalized_payloads);

    let distinct = collision_obligation("distinct_payloads", "a-b", "a+b");
    assert_eq!(distinct.validate(), Ok(()));
    let text = export_smt_obligation(&distinct).expect("distinct symbol payloads are accepted");
    assert!(text.contains("(declare-const |a-b| Int)"));
    assert!(text.contains("(declare-const |a+b| Int)"));
    assert!(text.contains("(= |a-b| |a+b|)"));
}

#[test]
fn smt_collision_scopes_are_exact() {
    // Parameter `k|k` shares a payload with the global `k_k`; the validated
    // `f(k|k) = k_k`, `f(0) = 0` example must not capture that global.
    let parameter_global = goal(
        "parameter_global",
        Term::and([
            Term::eq(Term::app("f", [Term::app("k_k", [])]), Term::app("k_k", [])),
            Term::eq(Term::app("f", [Term::int(0)]), Term::int(0)),
        ]),
    )
    .with_symbol(SymbolDeclaration::constant("k_k", Sort::Int))
    .with_symbol(SymbolDeclaration::function_defined(
        "f",
        vec![int_param("k|k")],
        Sort::Int,
        Term::app("k_k", []),
    ));
    assert_eq!(parameter_global.validate(), Ok(()));
    assert_smt_refusal(&parameter_global);

    let parameter_parameter = goal(
        "parameter_parameter",
        Term::eq(Term::app("f", [Term::int(1), Term::int(2)]), Term::int(1)),
    )
    .with_symbol(SymbolDeclaration::function_defined(
        "f",
        vec![int_param("a-|"), int_param("a-_")],
        Sort::Int,
        Term::var("a-|"),
    ));
    assert_eq!(parameter_parameter.validate(), Ok(()));
    assert_smt_refusal(&parameter_parameter);

    let global_global = collision_obligation("global_global", "k|k", "k_k");
    assert_eq!(global_global.validate(), Ok(()));
    assert_smt_refusal(&global_global);

    let reuse_across_definitions = goal(
        "reuse_across_definitions",
        Term::and([
            Term::eq(Term::app("f", [Term::int(6)]), Term::int(6)),
            Term::eq(Term::app("g", [Term::int(7)]), Term::int(7)),
        ]),
    )
    .with_symbol(SymbolDeclaration::function_defined(
        "f",
        vec![int_param("p")],
        Sort::Int,
        Term::var("p"),
    ))
    .with_symbol(SymbolDeclaration::function_defined(
        "g",
        vec![int_param("p")],
        Sort::Int,
        Term::var("p"),
    ));
    assert_eq!(reuse_across_definitions.validate(), Ok(()));
    let text = export_smt_obligation(&reuse_across_definitions)
        .expect("reusing a parameter name across definitions is harmless");
    assert_eq!(text.matches("(define-fun ").count(), 2);

    let distinct_parameters_across_definitions = goal(
        "distinct_parameters_across_definitions",
        Term::and([
            Term::eq(Term::app("f1", [Term::int(1)]), Term::int(1)),
            Term::eq(Term::app("f2", [Term::int(2)]), Term::int(2)),
        ]),
    )
    .with_symbol(SymbolDeclaration::function_defined(
        "f1",
        vec![int_param("a-|")],
        Sort::Int,
        Term::var("a-|"),
    ))
    .with_symbol(SymbolDeclaration::function_defined(
        "f2",
        vec![int_param("a-_")],
        Sort::Int,
        Term::var("a-_"),
    ));
    assert_eq!(distinct_parameters_across_definitions.validate(), Ok(()));
    let distinct_parameter_text = export_smt_obligation(&distinct_parameters_across_definitions)
        .expect(
            "payload-colliding parameters in different defined functions have independent scopes",
        );
    assert_eq!(distinct_parameter_text.matches("(define-fun ").count(), 2);

    let opaque_parameters = goal(
        "opaque_parameters",
        Term::eq(
            Term::app("opaque_global", [Term::int(0)]),
            Term::app("k_k", []),
        ),
    )
    .with_symbol(SymbolDeclaration::constant("k_k", Sort::Int))
    .with_symbol(SymbolDeclaration::function(
        "opaque_global",
        vec![int_param("k|k")],
        Sort::Int,
    ))
    .with_symbol(SymbolDeclaration::function(
        "opaque_pair",
        vec![int_param("a-|"), int_param("a-_")],
        Sort::Int,
    ));
    assert_eq!(opaque_parameters.validate(), Ok(()));
    export_smt_obligation(&opaque_parameters)
        .expect("opaque parameters are not emitted and cannot collide");

    let repeated_symbol = SymbolDeclaration::constant("k|k", Sort::Int);
    let repeated = goal("repeated", Term::bool(true))
        .with_symbol(repeated_symbol.clone())
        .with_symbol(repeated_symbol);
    assert_eq!(repeated.validate(), Ok(()));
    assert_eq!(repeated.symbols().count(), 1);
    let repeated_text = export_smt_obligation(&repeated)
        .expect("repeated identical declarations are interned, not collisions");
    assert_eq!(
        repeated_text.matches("(declare-const |k_k| Int)").count(),
        1
    );
}

#[test]
fn ordinary_smt_export_is_unchanged() {
    let ordinary = goal("ordinary", Term::eq(Term::var("x"), Term::var("y")))
        .with_variable("x", Sort::Int)
        .with_variable("y", Sort::Int)
        .with_assumption(Term::bool(true));
    assert_eq!(ordinary.validate(), Ok(()));
    let expected = "; obligation: ordinary\n\
; property: associativity\n\
; origin: karpal-verify-tests::smt_emission [associativity]\n\
(set-logic ALL)\n\
(declare-const x Int)\n\
(declare-const y Int)\n\
(assert true)\n\
; ask the solver for a counterexample to the law\n\
(assert (not (= x y)))\n\
(check-sat)\n\
(get-model)";
    assert_eq!(
        export_smt_obligation(&ordinary).expect("ordinary obligation exports"),
        expected
    );

    #[cfg(feature = "std")]
    {
        let collision = collision_obligation("artifact_collision", "k|k", "k_k");
        let bundle = ObligationBundle::new("smt_collision_bundle", origin()).with(collision);
        assert_eq!(bundle.validate(), Ok(()));
        let root = std::env::temp_dir().join(format!(
            "karpal_verify_smt_collision_writer_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let layout = ArtifactLayout::new(&root);

        let dry = dry_run_bundle_artifacts(
            &bundle,
            &layout,
            "KarpalVerify",
            &SmtConfig::default(),
            &LeanConfig::default(),
        );
        assert!(
            matches!(
                dry,
                Err(ArtifactError::Invalid(ObligationError::UnsupportedExport {
                    backend: "smt",
                    ..
                }))
            ),
            "dry-run writer must propagate the SMT collision typed error: {dry:?}"
        );

        let written = write_bundle_artifacts(
            &bundle,
            &layout,
            "KarpalVerify",
            &SmtConfig::default(),
            &LeanConfig::default(),
        );
        assert!(
            matches!(
                written,
                Err(ArtifactError::Invalid(ObligationError::UnsupportedExport {
                    backend: "smt",
                    ..
                }))
            ),
            "write writer must propagate the SMT collision typed error: {written:?}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
