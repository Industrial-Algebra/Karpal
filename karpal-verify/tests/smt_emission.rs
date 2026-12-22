// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "alloc")]

#[cfg(feature = "std")]
mod common;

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

fn named(name: &str) -> Sort {
    Sort::Named(name.to_string())
}

fn sort_param(name: &str, sort: Sort) -> Parameter {
    Parameter {
        name: name.to_string(),
        sort,
    }
}

fn pigeonhole(obligation_name: &str, sort: Sort) -> Obligation {
    goal(
        obligation_name,
        Term::or([
            Term::eq(Term::var("x"), Term::var("y")),
            Term::eq(Term::var("y"), Term::var("z")),
            Term::eq(Term::var("z"), Term::var("x")),
        ]),
    )
    .with_variable("x", sort.clone())
    .with_variable("y", sort.clone())
    .with_variable("z", sort)
}

fn sort_declarations(script: &str) -> Vec<&str> {
    script
        .lines()
        .filter(|line| line.starts_with("(declare-sort "))
        .collect()
}

fn allocated_sort(name: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut allocated = String::from("karpal_sort__");
    for byte in name.as_bytes() {
        allocated.push(HEX[(byte >> 4) as usize] as char);
        allocated.push(HEX[(byte & 0x0f) as usize] as char);
    }
    allocated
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
        let pid = std::process::id();
        let root = common::fixture::claim_unique("smt-collision-writer", |id| {
            let base = format!("karpal_verify_smt_collision_writer_{pid}");
            std::env::temp_dir().join(common::fixture::candidate_name(&base, id))
        });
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
    }
}

#[test]
fn named_bool_script_is_distinct_from_builtin_bool() {
    let built_in = pigeonhole("r7_pigeonhole", Sort::Bool);
    let named_bool = pigeonhole("r7_pigeonhole", named("Bool"));
    assert_eq!(built_in.validate(), Ok(()));
    assert_eq!(named_bool.validate(), Ok(()));

    let built_in_script = export_smt_obligation(&built_in).expect("built-in Bool exports");
    let named_script = export_smt_obligation(&named_bool).expect("named Bool exports");

    let expected_built_in = "; obligation: r7_pigeonhole\n\
; property: associativity\n\
; origin: karpal-verify-tests::smt_emission [associativity]\n\
(set-logic ALL)\n\
(declare-const x Bool)\n\
(declare-const y Bool)\n\
(declare-const z Bool)\n\
; ask the solver for a counterexample to the law\n\
(assert (not (or (= x y) (= y z) (= z x))))\n\
(check-sat)\n\
(get-model)";
    let expected_named = "; obligation: r7_pigeonhole\n\
; property: associativity\n\
; origin: karpal-verify-tests::smt_emission [associativity]\n\
(set-logic ALL)\n\
(declare-sort karpal_sort__426f6f6c 0)\n\
(declare-const x karpal_sort__426f6f6c)\n\
(declare-const y karpal_sort__426f6f6c)\n\
(declare-const z karpal_sort__426f6f6c)\n\
; ask the solver for a counterexample to the law\n\
(assert (not (or (= x y) (= y z) (= z x))))\n\
(check-sat)\n\
(get-model)";

    assert_eq!(built_in_script, expected_built_in);
    assert_eq!(named_script, expected_named);
    assert_ne!(named_script, built_in_script);
    assert!(
        !named_script.contains(" Bool)"),
        "named carrier must not use the built-in Bool sort:\n{named_script}"
    );
    assert!(
        !named_script.contains("(Bool)"),
        "named carrier parameters must not use the built-in Bool sort:\n{named_script}"
    );
}

#[cfg(feature = "std")]
#[test]
fn r7_reference_semantics_distinguish_named_bool_from_bool() {
    use std::collections::BTreeMap;

    use common::{Value, law_holds};

    let named_bool = pigeonhole("r7_named_semantics", named("Bool"));
    let built_in = pigeonhole("r7_builtin_semantics", Sort::Bool);
    assert_eq!(named_bool.validate(), Ok(()));
    assert_eq!(built_in.validate(), Ok(()));

    let mut domains = BTreeMap::new();
    domains.insert(Sort::Bool, vec![Value::Bool(false), Value::Bool(true)]);
    domains.insert(
        named("Bool"),
        vec![Value::Int(0), Value::Int(1), Value::Int(2)],
    );

    assert_eq!(
        law_holds(&built_in, &domains, &|_, _| None),
        Ok(true),
        "the three-variable pigeonhole disjunction holds on two-element Bool"
    );
    let named_result = law_holds(&named_bool, &domains, &|_, _| None);
    match named_result {
        Err(message) => assert!(
            message.contains("violates conclusion"),
            "unexpected named-carrier refusal: {message}"
        ),
        Ok(true) => panic!("named carrier must not inherit Bool's two-value truth semantics"),
        Ok(false) => panic!("law_holds returns Err on a counterexample, not Ok(false)"),
    }
}

#[test]
fn named_sort_declarations_cover_builtin_like_and_ordinary_names() {
    for name in ["Bool", "Int", "Real", "T"] {
        let sort = named(name);
        let allocated = allocated_sort(name);
        let obligation_name = format!("named_{name}");
        let obligation = goal(
            &obligation_name,
            Term::eq(Term::var("v"), Term::app("c", [])),
        )
        .with_variable("v", sort.clone())
        .with_symbol(SymbolDeclaration::constant("c", sort.clone()))
        .with_symbol(SymbolDeclaration::function(
            "f",
            vec![sort_param("p", sort.clone())],
            sort.clone(),
        ))
        .with_symbol(SymbolDeclaration::constant_defined(
            "dc",
            sort.clone(),
            Term::app("c", []),
        ))
        .with_symbol(SymbolDeclaration::function_defined(
            "g",
            vec![sort_param("p", sort.clone())],
            sort.clone(),
            Term::var("p"),
        ));
        assert_eq!(obligation.validate(), Ok(()), "{name} fixture validates");

        let script = export_smt_obligation(&obligation)
            .unwrap_or_else(|error| panic!("{name} named sort exports: {error:?}"));
        let declarations = sort_declarations(&script);
        let expected_declaration = format!("(declare-sort {allocated} 0)");
        assert_eq!(
            declarations,
            vec![expected_declaration.as_str()],
            "{name}: exactly one declaration:\n{script}"
        );
        for expected in [
            format!("(declare-const v {allocated})"),
            format!("(declare-const c {allocated})"),
            format!("(declare-fun f ({allocated}) {allocated})"),
            format!("(define-const dc {allocated} c)"),
            format!("(define-fun g ((p {allocated})) {allocated} p)"),
        ] {
            assert_eq!(
                script.matches(&expected).count(),
                1,
                "{name}: expected `{expected}` once:\n{script}"
            );
        }
        assert!(
            !script.contains(&format!(" {name})")) && !script.contains(&format!("({name})")),
            "{name}: no use may fall back to the built-in sort name:\n{script}"
        );
        let declaration_position = script
            .find(&format!("(declare-sort {allocated} 0)"))
            .expect("declaration present");
        let first_variable = script
            .find(&format!("(declare-const v {allocated})"))
            .expect("variable present");
        assert!(
            declaration_position < first_variable,
            "{name}: sort declaration must precede variable/function declarations"
        );
    }
}

#[test]
fn named_sort_declarations_follow_first_use_without_duplicates() {
    let obligation = goal("named_sort_order", Term::bool(true))
        .with_variable("first", named("VarFirst"))
        .with_symbol(SymbolDeclaration::function(
            "f",
            vec![
                sort_param("p1", named("ParamFirst")),
                sort_param("p2", named("VarFirst")),
            ],
            named("ResultFirst"),
        ))
        .with_symbol(SymbolDeclaration::constant("constant", named("ConstAfter")))
        .with_symbol(SymbolDeclaration::function_defined(
            "g",
            vec![
                sort_param("q", named("DefParam")),
                sort_param("r", named("DefResult")),
            ],
            named("DefResult"),
            Term::var("r"),
        ))
        .with_symbol(SymbolDeclaration::constant_defined(
            "h",
            named("ConstAfter"),
            Term::app("constant", []),
        ));
    assert_eq!(obligation.validate(), Ok(()));

    let script = export_smt_obligation(&obligation).expect("named sort order fixture exports");
    let var_first = allocated_sort("VarFirst");
    let param_first = allocated_sort("ParamFirst");
    let result_first = allocated_sort("ResultFirst");
    let const_after = allocated_sort("ConstAfter");
    let def_param = allocated_sort("DefParam");
    let def_result = allocated_sort("DefResult");
    let expected_declarations = [
        format!("(declare-sort {var_first} 0)"),
        format!("(declare-sort {param_first} 0)"),
        format!("(declare-sort {result_first} 0)"),
        format!("(declare-sort {const_after} 0)"),
        format!("(declare-sort {def_param} 0)"),
        format!("(declare-sort {def_result} 0)"),
    ];
    assert_eq!(
        sort_declarations(&script),
        expected_declarations
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
    );
    for expected in [
        format!("(declare-fun f ({param_first} {var_first}) {result_first})"),
        format!("(declare-const constant {const_after})"),
        format!("(define-fun g ((q {def_param}) (r {def_result})) {def_result} r)"),
        format!("(define-const h {const_after} constant)"),
    ] {
        assert_eq!(
            script.matches(&expected).count(),
            1,
            "expected `{expected}` once:\n{script}"
        );
    }
}

#[test]
fn quoted_and_punctuated_named_sorts_are_injective_with_matching_declarations() {
    let obligation = goal("named_sort_quoted", Term::bool(true))
        .with_variable("dash", named("a-b"))
        .with_variable("plus", named("a+b"))
        .with_symbol(SymbolDeclaration::constant("dash_c", named("a-b")))
        .with_symbol(SymbolDeclaration::function(
            "mix",
            vec![sort_param("plus_p", named("a+b"))],
            named("a-b"),
        ));
    assert_eq!(obligation.validate(), Ok(()));

    let script = export_smt_obligation(&obligation).expect("quoted named sorts export");
    assert_eq!(
        sort_declarations(&script),
        vec![
            "(declare-sort karpal_sort__612d62 0)",
            "(declare-sort karpal_sort__612b62 0)",
        ]
    );
    for expected in [
        "(declare-const dash karpal_sort__612d62)",
        "(declare-const plus karpal_sort__612b62)",
        "(declare-const dash_c karpal_sort__612d62)",
        "(declare-fun mix (karpal_sort__612b62) karpal_sort__612d62)",
    ] {
        assert_eq!(
            script.matches(expected).count(),
            1,
            "expected `{expected}` once:\n{script}"
        );
    }

    let formerly_colliding = goal("named_sort_formerly_colliding", Term::bool(true))
        .with_variable("one", named("k|k"))
        .with_variable("two", named("k_k"));
    assert_eq!(formerly_colliding.validate(), Ok(()));
    let script = export_smt_obligation(&formerly_colliding)
        .expect("distinct named sorts must not be refused");
    assert_eq!(
        sort_declarations(&script),
        vec![
            "(declare-sort karpal_sort__6b7c6b 0)",
            "(declare-sort karpal_sort__6b5f6b 0)",
        ]
    );
}

#[test]
fn named_sort_utf8_hex_encoding_is_lossless_valid_and_agrees_with_uses() {
    let cases = [
        ("a\\b", "karpal_sort__615c62"),
        ("x\0y", "karpal_sort__780079"),
        ("a\u{7f}b", "karpal_sort__617f62"),
        ("a-|", "karpal_sort__612d7c"),
        ("a-_", "karpal_sort__612d5f"),
        ("k|k", "karpal_sort__6b7c6b"),
        ("k_k", "karpal_sort__6b5f6b"),
        ("|_", "karpal_sort__7c5f"),
        ("_|", "karpal_sort__5f7c"),
        ("λ", "karpal_sort__cebb"),
        ("Bool", "karpal_sort__426f6f6c"),
        ("T", "karpal_sort__54"),
    ];
    for (index, (name, expected)) in cases.iter().enumerate() {
        assert_eq!(
            &allocated_sort(name),
            expected,
            "deterministic hex for {name:?}"
        );
        assert!(
            expected.starts_with("karpal_sort__")
                && expected
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '_'),
            "allocated named sort must be a plain identifier: {expected}"
        );
        let sort = named(name);
        let obligation = goal(
            &format!("named_sort_encoded_{index}"),
            Term::eq(Term::var("v"), Term::app("c", [])),
        )
        .with_variable("v", sort.clone())
        .with_symbol(SymbolDeclaration::constant("c", sort.clone()))
        .with_symbol(SymbolDeclaration::function(
            "f",
            vec![sort_param("p", sort.clone())],
            sort.clone(),
        ))
        .with_symbol(SymbolDeclaration::constant_defined(
            "dc",
            sort.clone(),
            Term::app("c", []),
        ))
        .with_symbol(SymbolDeclaration::function_defined(
            "g",
            vec![sort_param("q", sort.clone())],
            sort.clone(),
            Term::var("q"),
        ));
        assert_eq!(obligation.validate(), Ok(()), "{name:?} fixture validates");
        let script = export_smt_obligation(&obligation)
            .unwrap_or_else(|error| panic!("{name:?} must export: {error:?}"));
        assert_eq!(
            sort_declarations(&script),
            vec![format!("(declare-sort {expected} 0)").as_str()],
            "{name:?}: exactly one declaration matching use:\n{script}"
        );
        for expected_use in [
            format!("(declare-const v {expected})"),
            format!("(declare-const c {expected})"),
            format!("(declare-fun f ({expected}) {expected})"),
            format!("(define-const dc {expected} c)"),
            format!("(define-fun g ((q {expected})) {expected} q)"),
        ] {
            assert_eq!(
                script.matches(&expected_use).count(),
                1,
                "{name:?}: expected `{expected_use}` once:\n{script}"
            );
        }
        for forbidden in ['\\', '\0', '\u{7f}'] {
            if name.contains(forbidden) {
                assert!(
                    !script.contains(forbidden),
                    "{name:?}: raw {forbidden:?} must not appear in SMT output:\n{script}"
                );
            }
        }
    }

    let mut together = goal("named_sort_all_distinct", Term::bool(true));
    for (index, (name, _)) in cases.iter().enumerate() {
        together = together.with_variable(format!("v{index}"), named(name));
    }
    assert_eq!(together.validate(), Ok(()));
    let script = export_smt_obligation(&together)
        .expect("all distinct named sorts must export without UnsupportedExport");
    let mut declarations = sort_declarations(&script);
    assert_eq!(declarations.len(), cases.len());
    declarations.sort_unstable();
    declarations.dedup();
    assert_eq!(
        declarations.len(),
        cases.len(),
        "every distinct named sort must have a distinct declaration:\n{script}"
    );
    for (name, expected) in cases {
        assert_eq!(
            script
                .matches(&format!("(declare-sort {expected} 0)"))
                .count(),
            1,
            "{name:?}: declaration for {expected} exactly once:\n{script}"
        );
    }
    let lone_a_delimiter = export_smt_obligation(
        &goal("named_sort_pair", Term::bool(true)).with_variable("x", named("a-|")),
    )
    .expect("a-| exports");
    let lone_a_underscore = export_smt_obligation(
        &goal("named_sort_pair", Term::bool(true)).with_variable("x", named("a-_")),
    )
    .expect("a-_ exports");
    assert_ne!(
        lone_a_delimiter, lone_a_underscore,
        "a-| and a-_ must not collapse to the same script"
    );
}

#[test]
fn built_in_only_scripts_keep_exact_pre_change_bytes() {
    let obligation = goal("builtin_bytes", Term::bool(true))
        .with_variable("b", Sort::Bool)
        .with_variable("i", Sort::Int)
        .with_variable("r", Sort::Real)
        .with_symbol(SymbolDeclaration::function(
            "fb",
            vec![sort_param("p", Sort::Bool)],
            Sort::Bool,
        ))
        .with_symbol(SymbolDeclaration::function(
            "fi",
            vec![int_param("p")],
            Sort::Int,
        ))
        .with_symbol(SymbolDeclaration::function(
            "fr",
            vec![sort_param("p", Sort::Real)],
            Sort::Real,
        ))
        .with_symbol(SymbolDeclaration::constant_defined(
            "d",
            Sort::Int,
            Term::app("fi", [Term::int(1)]),
        ));
    assert_eq!(obligation.validate(), Ok(()));

    let expected = "; obligation: builtin_bytes\n\
; property: associativity\n\
; origin: karpal-verify-tests::smt_emission [associativity]\n\
(set-logic ALL)\n\
(declare-const b Bool)\n\
(declare-const i Int)\n\
(declare-const r Real)\n\
(declare-fun fb (Bool) Bool)\n\
(declare-fun fi (Int) Int)\n\
(declare-fun fr (Real) Real)\n\
(define-const d Int (fi 1))\n\
; ask the solver for a counterexample to the law\n\
(assert (not true))\n\
(check-sat)\n\
(get-model)";
    assert_eq!(
        export_smt_obligation(&obligation).expect("built-in-only fixture exports"),
        expected
    );
    assert!(sort_declarations(expected).is_empty());
}
