// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(any(feature = "std", feature = "alloc"))]

//! Law semantics through the strict reference evaluator.
//!
//! The test-only evaluator never short-circuits around an unknown, interprets
//! the comparison predicates (`le`/`lt`/`ge`/`gt`), treats an empty quantified
//! domain and a vacuous assumption set as errors, and all model-table
//! interpretations use checked arithmetic (overflow is `None`/unevaluable).

mod common;

use std::collections::BTreeMap;

use common::{Value, eval_term, law_holds};
use karpal_proof::{IsAssociative, Property};
use karpal_verify::{
    AlgebraicSignature, ArithOp, Certificate, Declaration, Obligation, ObligationBundle,
    ObligationError, Origin, Parameter, SignatureError, SmtCertificate, Sort, SymbolDeclaration,
    Term, VerificationTier, export_kani_harness, hash::sha256_hex,
};

fn int_domains() -> BTreeMap<Sort, Vec<Value>> {
    let mut domains = BTreeMap::new();
    domains.insert(
        Sort::Int,
        vec![-3, -2, -1, 0, 1, 2, 3]
            .into_iter()
            .map(Value::Int)
            .collect(),
    );
    domains
}

fn bool_domains() -> BTreeMap<Sort, Vec<Value>> {
    let mut domains = BTreeMap::new();
    domains.insert(Sort::Bool, vec![Value::Bool(false), Value::Bool(true)]);
    domains
}

fn origin() -> Origin {
    Origin::new("karpal-verify-tests", "law_semantics")
}

fn z_model(name: &str, args: &[Value]) -> Option<Value> {
    match (name, args) {
        ("+" | "add", [Value::Int(a), Value::Int(b)]) => a.checked_add(*b).map(Value::Int),
        ("-" | "sub", [Value::Int(a), Value::Int(b)]) => a.checked_sub(*b).map(Value::Int),
        ("*" | "mul", [Value::Int(a), Value::Int(b)]) => a.checked_mul(*b).map(Value::Int),
        ("neg" | "inv", [Value::Int(a)]) => a.checked_neg().map(Value::Int),
        ("0" | "zero", []) => Some(Value::Int(0)),
        ("1" | "one", []) => Some(Value::Int(1)),
        _ => None,
    }
}

#[test]
fn associativity_holds_for_z_and_fails_for_subtraction() {
    let domains = int_domains();
    let add = Obligation::associativity("assoc_add", origin(), Sort::Int, "+");
    assert_eq!(law_holds(&add, &domains, &z_model), Ok(true));

    let sub = Obligation::associativity("assoc_sub", origin(), Sort::Int, "-");
    assert!(law_holds(&sub, &domains, &z_model).is_err());
}

#[test]
fn commutativity_holds_for_z_and_fails_for_subtraction() {
    let domains = int_domains();
    let add = Obligation::commutativity("comm_add", origin(), Sort::Int, "+");
    assert_eq!(law_holds(&add, &domains, &z_model), Ok(true));

    let sub = Obligation::commutativity("comm_sub", origin(), Sort::Int, "-");
    assert!(law_holds(&sub, &domains, &z_model).is_err());
}

#[test]
fn identity_is_a_symbol_not_a_variable() {
    let domains = int_domains();
    let obligation = Obligation::left_identity("left_id", origin(), Sort::Int, "+", "e");
    assert!(obligation.validate().is_ok());

    let variables: Vec<_> = obligation.variables().collect();
    assert_eq!(variables.len(), 1);
    assert_eq!(variables[0].name(), "x0");
    assert!(variables.iter().all(|variable| variable.name() != "e"));

    let symbols: Vec<_> = obligation.symbols().collect();
    assert_eq!(symbols.len(), 2);
    let op = symbols
        .iter()
        .find(|symbol| symbol.name == "+")
        .expect("binary operator symbol should be declared");
    assert_eq!(op.arity(), 2);
    let e = symbols
        .iter()
        .find(|symbol| symbol.name == "e")
        .expect("identity constant symbol should be declared");
    assert_eq!(e.arity(), 0);
    assert_eq!(e.result, Sort::Int);
    assert!(e.parameters.is_empty());

    let e_zero = |name: &str, args: &[Value]| -> Option<Value> {
        if name == "e" && args.is_empty() {
            Some(Value::Int(0))
        } else {
            z_model(name, args)
        }
    };
    assert_eq!(law_holds(&obligation, &domains, &e_zero), Ok(true));

    let e_one = |name: &str, args: &[Value]| -> Option<Value> {
        if name == "e" && args.is_empty() {
            Some(Value::Int(1))
        } else {
            z_model(name, args)
        }
    };
    assert!(law_holds(&obligation, &domains, &e_one).is_err());

    let numeral = Obligation::left_identity("left_id_zero", origin(), Sort::Int, "+", "0");
    assert_eq!(
        numeral.validate(),
        Err(ObligationError::ReservedName {
            name: "0".to_string()
        })
    );
}

#[test]
fn right_identity_is_a_symbol_not_a_variable() {
    let domains = int_domains();
    let obligation = Obligation::right_identity("right_id", origin(), Sort::Int, "+", "e");
    assert!(obligation.validate().is_ok());

    let variables: Vec<_> = obligation.variables().collect();
    assert_eq!(variables.len(), 1);
    assert_eq!(variables[0].name(), "x0");
    assert!(variables.iter().all(|variable| variable.name() != "e"));

    let symbols: Vec<_> = obligation.symbols().collect();
    assert_eq!(symbols.len(), 2);
    assert_eq!(
        symbols
            .iter()
            .find(|symbol| symbol.name == "+")
            .expect("binary operator symbol should be declared")
            .arity(),
        2
    );
    let e = symbols
        .iter()
        .find(|symbol| symbol.name == "e")
        .expect("identity constant symbol should be declared");
    assert_eq!(e.arity(), 0);
    assert_eq!(e.result, Sort::Int);

    let e_zero = |name: &str, args: &[Value]| -> Option<Value> {
        if name == "e" && args.is_empty() {
            Some(Value::Int(0))
        } else {
            z_model(name, args)
        }
    };
    assert_eq!(law_holds(&obligation, &domains, &e_zero), Ok(true));

    let e_one = |name: &str, args: &[Value]| -> Option<Value> {
        if name == "e" && args.is_empty() {
            Some(Value::Int(1))
        } else {
            z_model(name, args)
        }
    };
    assert!(law_holds(&obligation, &domains, &e_one).is_err());

    let numeral = Obligation::right_identity("right_id_zero", origin(), Sort::Int, "+", "0");
    assert_eq!(
        numeral.validate(),
        Err(ObligationError::ReservedName {
            name: "0".to_string()
        })
    );
}

#[test]
fn monoid_identity_states_both_sides() {
    let domains = int_domains();
    let obligation = Obligation::monoid_identity("monoid_id", origin(), Sort::Int, "+", "e");
    assert!(obligation.validate().is_ok());
    match &obligation.conclusion {
        Term::And(terms) => {
            assert_eq!(terms.len(), 2);
            assert_eq!(
                terms[0],
                Term::eq(
                    Term::app("+", [Term::app("e", Vec::new()), Term::var("x0")]),
                    Term::var("x0")
                )
            );
            assert_eq!(
                terms[1],
                Term::eq(
                    Term::app("+", [Term::var("x0"), Term::app("e", Vec::new())]),
                    Term::var("x0")
                )
            );
        }
        other => panic!("expected conjunction, got {other:?}"),
    }
    assert_eq!(obligation.variables().count(), 1);
    assert_eq!(obligation.symbols().count(), 2);

    let e_zero = |name: &str, args: &[Value]| -> Option<Value> {
        if name == "e" && args.is_empty() {
            Some(Value::Int(0))
        } else {
            z_model(name, args)
        }
    };
    assert_eq!(law_holds(&obligation, &domains, &e_zero), Ok(true));

    let e_one = |name: &str, args: &[Value]| -> Option<Value> {
        if name == "e" && args.is_empty() {
            Some(Value::Int(1))
        } else {
            z_model(name, args)
        }
    };
    assert!(law_holds(&obligation, &domains, &e_one).is_err());
}

#[test]
fn left_inverse_holds_for_z_and_fails_when_inverse_is_the_identity_function() {
    let domains = int_domains();
    let obligation = Obligation::left_inverse("left_inv", origin(), Sort::Int, "+", "inv", "zero");
    assert!(obligation.validate().is_ok());
    assert_eq!(law_holds(&obligation, &domains, &z_model), Ok(true));

    let identity_inverse = |name: &str, args: &[Value]| -> Option<Value> {
        match (name, args) {
            ("inv", [Value::Int(a)]) => Some(Value::Int(*a)),
            _ => z_model(name, args),
        }
    };
    assert!(law_holds(&obligation, &domains, &identity_inverse).is_err());

    let right = Obligation::right_inverse("right_inv", origin(), Sort::Int, "+", "inv", "zero");
    assert!(right.validate().is_ok());
    assert_eq!(law_holds(&right, &domains, &z_model), Ok(true));
    assert!(law_holds(&right, &domains, &identity_inverse).is_err());
}

#[test]
fn left_distributivity_holds_for_z_and_fails_for_projection_multiplication() {
    let domains = int_domains();
    let left = Obligation::left_distributivity("ld", origin(), Sort::Int, "+", "*");
    assert!(left.validate().is_ok());
    assert_eq!(law_holds(&left, &domains, &z_model), Ok(true));

    let projection_left = |name: &str, args: &[Value]| -> Option<Value> {
        match (name, args) {
            ("*", [Value::Int(a), _]) => Some(Value::Int(*a)),
            _ => z_model(name, args),
        }
    };
    assert!(law_holds(&left, &domains, &projection_left).is_err());
    let mut witness = BTreeMap::new();
    witness.insert("x0".to_string(), Value::Int(1));
    witness.insert("x1".to_string(), Value::Int(0));
    witness.insert("x2".to_string(), Value::Int(0));
    assert_eq!(
        eval_term(
            &left.conclusion,
            &witness,
            &left.declarations,
            &projection_left
        ),
        Some(Value::Bool(false))
    );

    let right = Obligation::right_distributivity("rd", origin(), Sort::Int, "+", "*");
    assert!(right.validate().is_ok());
    assert_eq!(law_holds(&right, &domains, &z_model), Ok(true));

    let projection_right = |name: &str, args: &[Value]| -> Option<Value> {
        match (name, args) {
            ("*", [_, Value::Int(b)]) => Some(Value::Int(*b)),
            _ => z_model(name, args),
        }
    };
    assert!(law_holds(&right, &domains, &projection_right).is_err());
    let mut right_witness = BTreeMap::new();
    right_witness.insert("x0".to_string(), Value::Int(0));
    right_witness.insert("x1".to_string(), Value::Int(0));
    right_witness.insert("x2".to_string(), Value::Int(1));
    assert_eq!(
        eval_term(
            &right.conclusion,
            &right_witness,
            &right.declarations,
            &projection_right
        ),
        Some(Value::Bool(false))
    );
}

#[test]
fn idempotency_holds_for_max_and_fails_for_addition() {
    let domains = int_domains();
    let max_model = |name: &str, args: &[Value]| -> Option<Value> {
        match (name, args) {
            ("max", [Value::Int(a), Value::Int(b)]) => Some(Value::Int((*a).max(*b))),
            _ => None,
        }
    };
    let max_obligation = Obligation::idempotency("idem_max", origin(), Sort::Int, "max");
    assert!(max_obligation.validate().is_ok());
    assert_eq!(law_holds(&max_obligation, &domains, &max_model), Ok(true));

    let add_obligation = Obligation::idempotency("idem_add", origin(), Sort::Int, "+");
    assert!(law_holds(&add_obligation, &domains, &z_model).is_err());
}

#[test]
fn absorption_holds_for_m3_and_fails_for_z_with_meet_add_join_mul() {
    fn meet(a: i64, b: i64) -> i64 {
        if a == b {
            a
        } else if a == 0 || b == 0 {
            0
        } else if a == 4 {
            b
        } else if b == 4 {
            a
        } else {
            0
        }
    }
    fn join(a: i64, b: i64) -> i64 {
        if a == b {
            a
        } else if a == 4 || b == 4 {
            4
        } else if a == 0 {
            b
        } else if b == 0 {
            a
        } else {
            4
        }
    }
    let m3_obligation =
        Obligation::absorption("absorb_m3", origin(), Sort::named("M3"), "meet", "join");
    assert!(m3_obligation.validate().is_ok());
    let m3_model = |name: &str, args: &[Value]| -> Option<Value> {
        match (name, args) {
            ("meet", [Value::Int(a), Value::Int(b)]) => Some(Value::Int(meet(*a, *b))),
            ("join", [Value::Int(a), Value::Int(b)]) => Some(Value::Int(join(*a, *b))),
            _ => None,
        }
    };
    let mut m3_domains = BTreeMap::new();
    m3_domains.insert(
        Sort::named("M3"),
        (0..=4).map(Value::Int).collect::<Vec<_>>(),
    );
    assert_eq!(law_holds(&m3_obligation, &m3_domains, &m3_model), Ok(true));

    let z_obligation = Obligation::absorption("absorb_z", origin(), Sort::Int, "+", "*");
    assert!(z_obligation.validate().is_ok());
    assert!(law_holds(&z_obligation, &int_domains(), &z_model).is_err());
    let mut witness = BTreeMap::new();
    witness.insert("x0".to_string(), Value::Int(1));
    witness.insert("x1".to_string(), Value::Int(1));
    assert_eq!(
        eval_term(
            &z_obligation.conclusion,
            &witness,
            &z_obligation.declarations,
            &z_model
        ),
        Some(Value::Bool(false))
    );
}

#[test]
fn zero_annihilation_holds_for_z_and_fails_for_the_boolean_or_semiring() {
    let domains = int_domains();
    let left = Obligation::left_annihilator("ann_l", origin(), Sort::Int, "*", "zero");
    let right = Obligation::right_annihilator("ann_r", origin(), Sort::Int, "*", "zero");
    assert!(left.validate().is_ok());
    assert!(right.validate().is_ok());
    assert_eq!(law_holds(&left, &domains, &z_model), Ok(true));
    assert_eq!(law_holds(&right, &domains, &z_model), Ok(true));

    let boolean_or = |name: &str, args: &[Value]| -> Option<Value> {
        match (name, args) {
            ("mul", [Value::Bool(a), Value::Bool(b)]) => Some(Value::Bool(*a || *b)),
            ("zero", []) => Some(Value::Bool(false)),
            _ => None,
        }
    };
    let bool_left = Obligation::left_annihilator("ann_bool_l", origin(), Sort::Bool, "mul", "zero");
    let bool_right =
        Obligation::right_annihilator("ann_bool_r", origin(), Sort::Bool, "mul", "zero");
    assert!(law_holds(&bool_left, &bool_domains(), &boolean_or).is_err());
    assert!(law_holds(&bool_right, &bool_domains(), &boolean_or).is_err());
}

#[test]
fn assumptions_restrict_the_quantified_domain() {
    let inv_model = |name: &str, args: &[Value]| -> Option<Value> {
        match (name, args) {
            ("inv", [Value::Int(a)]) => match *a {
                1 => Some(Value::Int(1)),
                -1 => Some(Value::Int(-1)),
                0 => Some(Value::Int(0)),
                _ => None,
            },
            _ => None,
        }
    };
    // The only non-zero integers in the `Int` domain that have a multiplicative
    // inverse in `Int` are -1 and 1.
    let mut domains = BTreeMap::new();
    domains.insert(
        Sort::Int,
        vec![Value::Int(-1), Value::Int(0), Value::Int(1)],
    );

    let make = |with_assumption: bool| {
        let obligation = Obligation::for_property::<IsAssociative>(
            "inverse_nonzero",
            origin(),
            VerificationTier::External,
            Term::eq(
                Term::mul(Term::var("a"), Term::app("inv", [Term::var("a")])),
                Term::int(1),
            ),
        )
        .with_symbol(SymbolDeclaration::function(
            "inv",
            vec![Parameter {
                name: "x".into(),
                sort: Sort::Int,
            }],
            Sort::Int,
        ))
        .with_variable("a", Sort::Int);
        if with_assumption {
            obligation.with_assumption(Term::negate(Term::eq(Term::var("a"), Term::int(0))))
        } else {
            obligation
        }
    };

    let restricted = make(true);
    assert!(restricted.validate().is_ok());
    assert_eq!(law_holds(&restricted, &domains, &inv_model), Ok(true));

    let unrestricted = make(false);
    assert!(unrestricted.validate().is_ok());
    assert!(law_holds(&unrestricted, &domains, &inv_model).is_err());
}

#[test]
fn arithmetic_primitives_are_unevaluable_on_overflow() {
    let env = BTreeMap::new();
    let decls: Vec<karpal_verify::Declaration> = Vec::new();
    let none = |_name: &str, _args: &[Value]| -> Option<Value> { None };

    let sum = Term::arith(ArithOp::Add, [Term::int(i64::MAX), Term::int(1)]);
    assert_eq!(eval_term(&sum, &env, &decls, &none), None);
    let difference = Term::arith(ArithOp::Sub, [Term::int(i64::MIN), Term::int(1)]);
    assert_eq!(eval_term(&difference, &env, &decls, &none), None);
    let product = Term::arith(ArithOp::Mul, [Term::int(i64::MAX), Term::int(2)]);
    assert_eq!(eval_term(&product, &env, &decls, &none), None);
    let negation = Term::arith(ArithOp::Neg, [Term::int(i64::MIN)]);
    assert_eq!(eval_term(&negation, &env, &decls, &none), None);
    let ordinary = Term::arith(ArithOp::Add, [Term::int(2), Term::int(3)]);
    assert_eq!(
        eval_term(&ordinary, &env, &decls, &none),
        Some(Value::Int(5))
    );
}

#[test]
fn every_builder_obligation_validates() {
    let obligations = vec![
        Obligation::associativity("assoc", origin(), Sort::Int, "combine"),
        Obligation::commutativity("comm", origin(), Sort::Int, "combine"),
        Obligation::additive_commutativity("add_comm", origin(), Sort::Int, "add"),
        Obligation::monoid_identity("monoid", origin(), Sort::Int, "combine", "e"),
        Obligation::left_identity("left_id", origin(), Sort::Int, "combine", "e"),
        Obligation::right_identity("right_id", origin(), Sort::Int, "combine", "e"),
        Obligation::left_inverse("left_inv", origin(), Sort::Int, "combine", "inv", "e"),
        Obligation::right_inverse("right_inv", origin(), Sort::Int, "combine", "inv", "e"),
        Obligation::left_distributivity("left_dist", origin(), Sort::Int, "add", "mul"),
        Obligation::right_distributivity("right_dist", origin(), Sort::Int, "add", "mul"),
        Obligation::left_annihilator("left_ann", origin(), Sort::Int, "mul", "zero"),
        Obligation::right_annihilator("right_ann", origin(), Sort::Int, "mul", "zero"),
        Obligation::idempotency("idem", origin(), Sort::Int, "op"),
        Obligation::absorption("absorb", origin(), Sort::Int, "meet", "join"),
    ];
    for obligation in obligations {
        assert!(
            obligation.validate().is_ok(),
            "{} failed validation: {:?}",
            obligation.name,
            obligation.validate()
        );
    }
}

#[test]
fn bundles_state_every_law_and_validate() {
    let semiring =
        ObligationBundle::semiring("semiring", origin(), Sort::Int, "add", "mul", "zero", "one");
    assert_eq!(semiring.obligations().len(), 11);
    for obligation in semiring.obligations() {
        assert!(
            obligation.validate().is_ok(),
            "semiring obligation {} failed validation",
            obligation.name
        );
    }
    let semiring_names: Vec<&str> = semiring
        .obligations()
        .iter()
        .map(|obligation| obligation.name.as_str())
        .collect();
    assert_eq!(
        semiring_names,
        vec![
            "add_associativity",
            "add_commutativity",
            "zero_left_identity",
            "zero_right_identity",
            "mul_associativity",
            "one_left_identity",
            "one_right_identity",
            "left_distributivity",
            "right_distributivity",
            "left_annihilation",
            "right_annihilation",
        ]
    );

    let ring = ObligationBundle::ring(
        "ring",
        origin(),
        Sort::Int,
        "add",
        "mul",
        "zero",
        "one",
        "neg",
    );
    assert_eq!(ring.obligations().len(), 13);
    for obligation in ring.obligations() {
        assert!(
            obligation.validate().is_ok(),
            "ring obligation {} failed validation",
            obligation.name
        );
    }
    let ring_names: Vec<&str> = ring
        .obligations()
        .iter()
        .map(|obligation| obligation.name.as_str())
        .collect();
    assert!(ring_names.contains(&"left_annihilation"));
    assert!(ring_names.contains(&"right_annihilation"));
    assert!(ring_names.contains(&"additive_left_inverse"));
    assert!(ring_names.contains(&"additive_right_inverse"));

    let group = ObligationBundle::group("group", origin(), Sort::Int, "combine", "e", "inv");
    assert_eq!(group.obligations().len(), 5);
    for obligation in group.obligations() {
        assert!(
            obligation.validate().is_ok(),
            "group obligation {} failed validation",
            obligation.name
        );
    }

    let domains = int_domains();
    for obligation in semiring.obligations() {
        assert_eq!(
            law_holds(obligation, &domains, &z_model),
            Ok(true),
            "semiring law {} should hold in Z",
            obligation.name
        );
    }
    for obligation in group.obligations() {
        let renamed = |name: &str, args: &[Value]| -> Option<Value> {
            match (name, args) {
                ("combine", [Value::Int(a), Value::Int(b)]) => a.checked_add(*b).map(Value::Int),
                ("e", []) => Some(Value::Int(0)),
                ("inv", [Value::Int(a)]) => a.checked_neg().map(Value::Int),
                _ => None,
            }
        };
        assert_eq!(
            law_holds(obligation, &domains, &renamed),
            Ok(true),
            "group law {} should hold in Z",
            obligation.name
        );
    }

    let boolean_or = |name: &str, args: &[Value]| -> Option<Value> {
        match (name, args) {
            ("add", [Value::Bool(a), Value::Bool(b)]) => Some(Value::Bool(*a || *b)),
            ("mul", [Value::Bool(a), Value::Bool(b)]) => Some(Value::Bool(*a || *b)),
            ("zero", []) => Some(Value::Bool(false)),
            ("one", []) => Some(Value::Bool(false)),
            _ => None,
        }
    };
    let boolean_semiring = ObligationBundle::semiring(
        "boolean_or",
        origin(),
        Sort::Bool,
        "add",
        "mul",
        "zero",
        "one",
    );
    let mut bool_domains = BTreeMap::new();
    bool_domains.insert(Sort::Bool, vec![Value::Bool(false), Value::Bool(true)]);
    let mut failing = Vec::new();
    for obligation in boolean_semiring.obligations() {
        if law_holds(obligation, &bool_domains, &boolean_or).is_err() {
            failing.push(obligation.name.as_str());
        }
    }
    assert_eq!(failing, vec!["left_annihilation", "right_annihilation"]);
}

#[test]
fn signature_lookup_is_fallible() {
    let sig = AlgebraicSignature::semigroup(Sort::Int, "+");
    assert_eq!(
        sig.try_constant("identity"),
        Err(SignatureError::MissingConstant {
            role: "identity".to_string()
        })
    );

    let monoid_error = ObligationBundle::monoid_in("m", origin(), &sig)
        .expect_err("missing identity role should fail");
    assert_eq!(
        monoid_error,
        ObligationError::MissingRole {
            role: "identity".to_string()
        }
    );

    let monoid_sig = AlgebraicSignature::monoid(Sort::Int, "+", "zero");
    let group_error = ObligationBundle::group_in("g", origin(), &monoid_sig)
        .expect_err("missing inverse role should fail");
    assert_eq!(
        group_error,
        ObligationError::MissingRole {
            role: "inverse".to_string()
        }
    );
}

#[test]
fn validation_rejects_malformed_obligations() {
    let undeclared_variable = Obligation::for_property::<IsAssociative>(
        "undeclared_variable",
        origin(),
        VerificationTier::External,
        Term::eq(Term::var("x"), Term::var("x")),
    );
    assert_eq!(
        undeclared_variable.validate(),
        Err(ObligationError::UndeclaredVariable {
            name: "x".to_string()
        })
    );

    let undeclared_symbol = Obligation::for_property::<IsAssociative>(
        "undeclared_symbol",
        origin(),
        VerificationTier::External,
        Term::eq(Term::app("f", [Term::var("x")]), Term::var("x")),
    )
    .with_variable("x", Sort::Int);
    assert_eq!(
        undeclared_symbol.validate(),
        Err(ObligationError::UndeclaredSymbol {
            name: "f".to_string()
        })
    );

    let arity_mismatch = Obligation::for_property::<IsAssociative>(
        "arity_mismatch",
        origin(),
        VerificationTier::External,
        Term::eq(Term::app("f", [Term::var("x")]), Term::var("x")),
    )
    .with_symbol(SymbolDeclaration::function(
        "f",
        vec![
            Parameter {
                name: "a".into(),
                sort: Sort::Int,
            },
            Parameter {
                name: "b".into(),
                sort: Sort::Int,
            },
        ],
        Sort::Int,
    ))
    .with_variable("x", Sort::Int);
    assert_eq!(
        arity_mismatch.validate(),
        Err(ObligationError::ArityMismatch {
            symbol: "f".to_string(),
            expected: 2,
            found: 1
        })
    );

    let duplicate_variable = Obligation::for_property::<IsAssociative>(
        "duplicate_variable",
        origin(),
        VerificationTier::External,
        Term::bool(true),
    )
    .with_variable("x", Sort::Int)
    .with_variable("x", Sort::Int);
    assert_eq!(
        duplicate_variable.validate(),
        Err(ObligationError::DuplicateDeclaration {
            name: "x".to_string()
        })
    );

    let duplicate_cross_kind = Obligation::for_property::<IsAssociative>(
        "duplicate_cross_kind",
        origin(),
        VerificationTier::External,
        Term::bool(true),
    )
    .with_variable("x", Sort::Int)
    .with_symbol(SymbolDeclaration::constant("x", Sort::Int));
    assert_eq!(
        duplicate_cross_kind.validate(),
        Err(ObligationError::DuplicateDeclaration {
            name: "x".to_string()
        })
    );

    let arithmetic_on_bool = Obligation::for_property::<IsAssociative>(
        "arithmetic_on_bool",
        origin(),
        VerificationTier::External,
        Term::eq(
            Term::arith(ArithOp::Add, [Term::bool(true), Term::bool(false)]),
            Term::int(0),
        ),
    );
    assert_eq!(
        arithmetic_on_bool.validate(),
        Err(ObligationError::ArithmeticOnNonNumeric {
            term: "(arith + (bool true) (bool false))".to_string(),
        })
    );

    let non_bool_conclusion = Obligation::for_property::<IsAssociative>(
        "non_bool_conclusion",
        origin(),
        VerificationTier::External,
        Term::var("x"),
    )
    .with_variable("x", Sort::Int);
    assert!(matches!(
        non_bool_conclusion.validate(),
        Err(ObligationError::SortMismatch {
            expected,
            found,
            ..
        }) if expected == "Bool" && found == "Int"
    ));
}

#[test]
fn digest_distinguishes_statements() {
    let make = |value: bool| {
        Obligation::for_property::<IsAssociative>(
            "digest_statement",
            origin(),
            VerificationTier::External,
            Term::bool(value),
        )
    };
    let true_obligation = make(true);
    let false_obligation = make(false);
    let true_digest = Certificate::from_obligation::<SmtCertificate>(&true_obligation, "w")
        .unwrap_or_else(|error| panic!("valid obligation: {error}"))
        .obligation_digest
        .expect("digest should be present");
    let false_digest = Certificate::from_obligation::<SmtCertificate>(&false_obligation, "w")
        .unwrap_or_else(|error| panic!("valid obligation: {error}"))
        .obligation_digest
        .expect("digest should be present");
    assert_ne!(true_digest, false_digest);

    let identical_digest =
        Certificate::from_obligation::<SmtCertificate>(&true_obligation.clone(), "w")
            .unwrap_or_else(|error| panic!("valid obligation: {error}"))
            .obligation_digest
            .expect("digest should be present");
    assert_eq!(true_digest, identical_digest);

    let expected = sha256_hex(true_obligation.canonical().as_bytes());
    assert_eq!(true_digest, expected);
}

#[test]
fn canonical_encoding_is_total_and_stable() {
    let obligation = Obligation::for_property::<IsAssociative>(
        "canonical_demo",
        Origin::new("karpal-verify", "tests::canonical"),
        VerificationTier::Rare,
        Term::and(vec![
            Term::eq(
                Term::add(Term::var("x"), Term::app("f", [Term::int(1), Term::int(2)])),
                Term::sub(
                    Term::app("g", [Term::var("x")]),
                    Term::mul(Term::var("x"), Term::int(3)),
                ),
            ),
            Term::or(vec![
                Term::eq(Term::app("k", Vec::new()), Term::int(0)),
                Term::eq(Term::neg(Term::var("x")), Term::int(0)),
            ]),
            Term::bool(true),
        ]),
    )
    .with_variable("x", Sort::Int)
    .with_variable("p", Sort::Bool)
    .with_symbol(SymbolDeclaration::function(
        "f",
        vec![
            Parameter {
                name: "u".into(),
                sort: Sort::Int,
            },
            Parameter {
                name: "v".into(),
                sort: Sort::Int,
            },
        ],
        Sort::Int,
    ))
    .with_symbol(SymbolDeclaration::function_defined(
        "g",
        vec![Parameter {
            name: "u".into(),
            sort: Sort::Int,
        }],
        Sort::Int,
        Term::sub(Term::var("u"), Term::mul(Term::var("u"), Term::int(2))),
    ))
    .with_symbol(SymbolDeclaration::constant_defined(
        "k",
        Sort::Int,
        Term::int(5),
    ))
    .with_symbol(SymbolDeclaration::constant("c", Sort::Int))
    .with_assumption(Term::implies(
        Term::var("p"),
        Term::negate(Term::bool(false)),
    ));
    assert_eq!(obligation.validate(), Ok(()));

    let expected = "\
karpal-obligation 2
name 14:canonical_demo
property 13:associativity
origin 13:karpal-verify :: 16:tests::canonical
tier Rare
variable 1:x : Int
variable 1:p : Bool
symbol 1:f ( 1:u : Int , 1:v : Int ) : Int uninterpreted
symbol 1:g ( 1:u : Int ) : Int = (arith - (var 1:u) (arith * (var 1:u) (int 2)))
symbol 1:k () : Int = (int 5)
symbol 1:c () : Int uninterpreted
assume (=> (var 1:p) (not (bool false)))
conclude (and 3 (= (arith + (var 1:x) (app 1:f 2 (int 1) (int 2))) (arith - (app 1:g 1 (var 1:x)) (arith * (var 1:x) (int 3)))) (or 2 (= (app 1:k 0) (int 0)) (= (arith neg (var 1:x)) (int 0))) (bool true))
";
    assert_eq!(obligation.canonical(), expected);
    assert_eq!(obligation.canonical(), obligation.canonical());
}

struct RingNegLaw;
impl Property for RingNegLaw {
    const NAME: &'static str = "RingNegLaw";
}

struct DerivedMultiplication;
impl Property for DerivedMultiplication {
    const NAME: &'static str = "DerivedMultiplication";
}

fn ring_neg_law_obligation() -> Obligation {
    Obligation::for_property::<RingNegLaw>(
        "ring_neg",
        origin(),
        VerificationTier::External,
        Term::eq(
            Term::app("neg", [Term::app("neg", [Term::var("x0")])]),
            Term::var("x0"),
        ),
    )
    .with_symbol(SymbolDeclaration::function(
        "neg",
        vec![Parameter {
            name: "x".into(),
            sort: Sort::Int,
        }],
        Sort::Int,
    ))
    .with_variable("x0", Sort::Int)
}

fn derived_multiplication_obligation() -> Obligation {
    Obligation::for_property::<DerivedMultiplication>(
        "derived_mul",
        origin(),
        VerificationTier::External,
        Term::eq(
            Term::app(
                "mul",
                [Term::var("x0"), Term::app("neg", [Term::var("x1")])],
            ),
            Term::app(
                "neg",
                [Term::app("mul", [Term::var("x0"), Term::var("x1")])],
            ),
        ),
    )
    .with_symbol(SymbolDeclaration::function(
        "mul",
        vec![
            Parameter {
                name: "a".into(),
                sort: Sort::Int,
            },
            Parameter {
                name: "b".into(),
                sort: Sort::Int,
            },
        ],
        Sort::Int,
    ))
    .with_symbol(SymbolDeclaration::function(
        "neg",
        vec![Parameter {
            name: "x".into(),
            sort: Sort::Int,
        }],
        Sort::Int,
    ))
    .with_variable("x0", Sort::Int)
    .with_variable("x1", Sort::Int)
}

fn finite_domain(values: &[i64]) -> BTreeMap<Sort, Vec<Value>> {
    let mut domains = BTreeMap::new();
    domains.insert(
        Sort::Int,
        values.iter().copied().map(Value::Int).collect::<Vec<_>>(),
    );
    domains
}

#[test]
fn associativity_states_exactly_its_law() {
    let obligation = Obligation::associativity("assoc", origin(), Sort::Int, "op");
    let expected = "karpal-obligation 2\nname 5:assoc\nproperty 13:associativity\norigin 19:karpal-verify-tests :: 13:law_semantics\ntier External\nvariable 2:x0 : Int\nvariable 2:x1 : Int\nvariable 2:x2 : Int\nsymbol 2:op ( 1:a : Int , 1:b : Int ) : Int uninterpreted\nconclude (= (app 2:op 2 (app 2:op 2 (var 2:x0) (var 2:x1)) (var 2:x2)) (app 2:op 2 (var 2:x0) (app 2:op 2 (var 2:x1) (var 2:x2))))\n";
    assert_eq!(obligation.canonical(), expected);
}

#[test]
fn commutativity_states_exactly_its_law() {
    let obligation = Obligation::commutativity("comm", origin(), Sort::Int, "op");
    let expected = "karpal-obligation 2\nname 4:comm\nproperty 13:commutativity\norigin 19:karpal-verify-tests :: 13:law_semantics\ntier External\nvariable 2:x0 : Int\nvariable 2:x1 : Int\nsymbol 2:op ( 1:a : Int , 1:b : Int ) : Int uninterpreted\nconclude (= (app 2:op 2 (var 2:x0) (var 2:x1)) (app 2:op 2 (var 2:x1) (var 2:x0)))\n";
    assert_eq!(obligation.canonical(), expected);
}

#[test]
fn monoid_identity_states_exactly_its_law() {
    let obligation = Obligation::monoid_identity("monoid_id", origin(), Sort::Int, "op", "e");
    let expected = "karpal-obligation 2\nname 9:monoid_id\nproperty 11:HasIdentity\norigin 19:karpal-verify-tests :: 13:law_semantics\ntier External\nvariable 2:x0 : Int\nsymbol 2:op ( 1:a : Int , 1:b : Int ) : Int uninterpreted\nsymbol 1:e () : Int uninterpreted\nconclude (and 2 (= (app 2:op 2 (app 1:e 0) (var 2:x0)) (var 2:x0)) (= (app 2:op 2 (var 2:x0) (app 1:e 0)) (var 2:x0)))\n";
    assert_eq!(obligation.canonical(), expected);
}

#[test]
fn left_identity_states_exactly_its_law() {
    let obligation = Obligation::left_identity("left_id", origin(), Sort::Int, "op", "e");
    let expected = "karpal-obligation 2\nname 7:left_id\nproperty 15:HasLeftIdentity\norigin 19:karpal-verify-tests :: 13:law_semantics\ntier External\nvariable 2:x0 : Int\nsymbol 2:op ( 1:a : Int , 1:b : Int ) : Int uninterpreted\nsymbol 1:e () : Int uninterpreted\nconclude (= (app 2:op 2 (app 1:e 0) (var 2:x0)) (var 2:x0))\n";
    assert_eq!(obligation.canonical(), expected);
}

#[test]
fn right_identity_states_exactly_its_law() {
    let obligation = Obligation::right_identity("right_id", origin(), Sort::Int, "op", "e");
    let expected = "karpal-obligation 2\nname 8:right_id\nproperty 16:HasRightIdentity\norigin 19:karpal-verify-tests :: 13:law_semantics\ntier External\nvariable 2:x0 : Int\nsymbol 2:op ( 1:a : Int , 1:b : Int ) : Int uninterpreted\nsymbol 1:e () : Int uninterpreted\nconclude (= (app 2:op 2 (var 2:x0) (app 1:e 0)) (var 2:x0))\n";
    assert_eq!(obligation.canonical(), expected);
}

#[test]
fn left_inverse_states_exactly_its_law() {
    let obligation = Obligation::left_inverse("left_inv", origin(), Sort::Int, "op", "inv", "e");
    let expected = "karpal-obligation 2\nname 8:left_inv\nproperty 12:left inverse\norigin 19:karpal-verify-tests :: 13:law_semantics\ntier External\nvariable 2:x0 : Int\nsymbol 2:op ( 1:a : Int , 1:b : Int ) : Int uninterpreted\nsymbol 1:e () : Int uninterpreted\nsymbol 3:inv ( 1:a : Int ) : Int uninterpreted\nconclude (= (app 2:op 2 (app 3:inv 1 (var 2:x0)) (var 2:x0)) (app 1:e 0))\n";
    assert_eq!(obligation.canonical(), expected);
}

#[test]
fn right_inverse_states_exactly_its_law() {
    let obligation = Obligation::right_inverse("right_inv", origin(), Sort::Int, "op", "inv", "e");
    let expected = "karpal-obligation 2\nname 9:right_inv\nproperty 13:right inverse\norigin 19:karpal-verify-tests :: 13:law_semantics\ntier External\nvariable 2:x0 : Int\nsymbol 2:op ( 1:a : Int , 1:b : Int ) : Int uninterpreted\nsymbol 1:e () : Int uninterpreted\nsymbol 3:inv ( 1:a : Int ) : Int uninterpreted\nconclude (= (app 2:op 2 (var 2:x0) (app 3:inv 1 (var 2:x0))) (app 1:e 0))\n";
    assert_eq!(obligation.canonical(), expected);
}

#[test]
fn left_distributivity_states_exactly_its_law() {
    let obligation =
        Obligation::left_distributivity("left_dist", origin(), Sort::Int, "add", "mul");
    let expected = "karpal-obligation 2\nname 9:left_dist\nproperty 15:LeftDistributes\norigin 19:karpal-verify-tests :: 13:law_semantics\ntier External\nvariable 2:x0 : Int\nvariable 2:x1 : Int\nvariable 2:x2 : Int\nsymbol 3:add ( 1:a : Int , 1:b : Int ) : Int uninterpreted\nsymbol 3:mul ( 1:a : Int , 1:b : Int ) : Int uninterpreted\nconclude (= (app 3:mul 2 (var 2:x0) (app 3:add 2 (var 2:x1) (var 2:x2))) (app 3:add 2 (app 3:mul 2 (var 2:x0) (var 2:x1)) (app 3:mul 2 (var 2:x0) (var 2:x2))))\n";
    assert_eq!(obligation.canonical(), expected);
}

#[test]
fn right_distributivity_states_exactly_its_law() {
    let obligation =
        Obligation::right_distributivity("right_dist", origin(), Sort::Int, "add", "mul");
    let expected = "karpal-obligation 2\nname 10:right_dist\nproperty 16:RightDistributes\norigin 19:karpal-verify-tests :: 13:law_semantics\ntier External\nvariable 2:x0 : Int\nvariable 2:x1 : Int\nvariable 2:x2 : Int\nsymbol 3:add ( 1:a : Int , 1:b : Int ) : Int uninterpreted\nsymbol 3:mul ( 1:a : Int , 1:b : Int ) : Int uninterpreted\nconclude (= (app 3:mul 2 (app 3:add 2 (var 2:x0) (var 2:x1)) (var 2:x2)) (app 3:add 2 (app 3:mul 2 (var 2:x0) (var 2:x2)) (app 3:mul 2 (var 2:x1) (var 2:x2))))\n";
    assert_eq!(obligation.canonical(), expected);
}

#[test]
fn left_annihilator_states_exactly_its_law() {
    let obligation = Obligation::left_annihilator("left_ann", origin(), Sort::Int, "mul", "zero");
    let expected = "karpal-obligation 2\nname 8:left_ann\nproperty 15:LeftAnnihilates\norigin 19:karpal-verify-tests :: 13:law_semantics\ntier External\nvariable 2:x0 : Int\nsymbol 3:mul ( 1:a : Int , 1:b : Int ) : Int uninterpreted\nsymbol 4:zero () : Int uninterpreted\nconclude (= (app 3:mul 2 (app 4:zero 0) (var 2:x0)) (app 4:zero 0))\n";
    assert_eq!(obligation.canonical(), expected);
}

#[test]
fn right_annihilator_states_exactly_its_law() {
    let obligation = Obligation::right_annihilator("right_ann", origin(), Sort::Int, "mul", "zero");
    let expected = "karpal-obligation 2\nname 9:right_ann\nproperty 16:RightAnnihilates\norigin 19:karpal-verify-tests :: 13:law_semantics\ntier External\nvariable 2:x0 : Int\nsymbol 3:mul ( 1:a : Int , 1:b : Int ) : Int uninterpreted\nsymbol 4:zero () : Int uninterpreted\nconclude (= (app 3:mul 2 (var 2:x0) (app 4:zero 0)) (app 4:zero 0))\n";
    assert_eq!(obligation.canonical(), expected);
}

#[test]
fn absorption_states_exactly_its_law() {
    let obligation = Obligation::absorption("absorb", origin(), Sort::Int, "meet", "join");
    let expected = "karpal-obligation 2\nname 6:absorb\nproperty 10:absorptive\norigin 19:karpal-verify-tests :: 13:law_semantics\ntier External\nvariable 2:x0 : Int\nvariable 2:x1 : Int\nsymbol 4:meet ( 1:a : Int , 1:b : Int ) : Int uninterpreted\nsymbol 4:join ( 1:a : Int , 1:b : Int ) : Int uninterpreted\nconclude (and 2 (= (app 4:meet 2 (var 2:x0) (app 4:join 2 (var 2:x0) (var 2:x1))) (var 2:x0)) (= (app 4:join 2 (var 2:x0) (app 4:meet 2 (var 2:x0) (var 2:x1))) (var 2:x0)))\n";
    assert_eq!(obligation.canonical(), expected);
}

#[test]
fn ring_neg_law_states_exactly_its_law() {
    let obligation = ring_neg_law_obligation();
    let expected = "karpal-obligation 2\nname 8:ring_neg\nproperty 10:RingNegLaw\norigin 19:karpal-verify-tests :: 13:law_semantics\ntier External\nvariable 2:x0 : Int\nsymbol 3:neg ( 1:x : Int ) : Int uninterpreted\nconclude (= (app 3:neg 1 (app 3:neg 1 (var 2:x0))) (var 2:x0))\n";
    assert_eq!(obligation.canonical(), expected);
}

#[test]
fn derived_multiplication_states_exactly_its_law() {
    let obligation = derived_multiplication_obligation();
    let expected = "karpal-obligation 2\nname 11:derived_mul\nproperty 21:DerivedMultiplication\norigin 19:karpal-verify-tests :: 13:law_semantics\ntier External\nvariable 2:x0 : Int\nvariable 2:x1 : Int\nsymbol 3:mul ( 1:a : Int , 1:b : Int ) : Int uninterpreted\nsymbol 3:neg ( 1:x : Int ) : Int uninterpreted\nconclude (= (app 3:mul 2 (var 2:x0) (app 3:neg 1 (var 2:x1))) (app 3:neg 1 (app 3:mul 2 (var 2:x0) (var 2:x1))))\n";
    assert_eq!(obligation.canonical(), expected);
}

fn assert_violating_assignment(result: Result<bool, String>) {
    let message = result.expect_err("model should violate the law");
    assert!(
        message.contains("violates conclusion") && message.contains("Some(Bool(false))"),
        "error should name a violating assignment with a false conclusion, got: {message}"
    );
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Structure {
    Semigroup,
    Monoid,
    Group,
    Semiring,
    Ring,
    Lattice,
}

impl Structure {
    fn law_count(self) -> usize {
        match self {
            Self::Semigroup => 1,
            Self::Monoid => 3,
            Self::Group => 5,
            Self::Semiring => 11,
            Self::Ring => 13,
            Self::Lattice => 7,
        }
    }
}

#[derive(Clone)]
struct Symbols {
    op: &'static str,
    identity: &'static str,
    inverse: &'static str,
    add: &'static str,
    mul: &'static str,
    zero: &'static str,
    one: &'static str,
    neg: &'static str,
    meet: &'static str,
    join: &'static str,
}

impl Symbols {
    fn canonical() -> Self {
        Self {
            op: "op",
            identity: "e",
            inverse: "inv",
            add: "add",
            mul: "mul",
            zero: "zero",
            one: "one",
            neg: "neg",
            meet: "meet",
            join: "join",
        }
    }

    fn with_op(op: &'static str) -> Self {
        Self {
            op,
            ..Self::canonical()
        }
    }

    fn with_add_mul(add: &'static str, mul: &'static str) -> Self {
        Self {
            add,
            mul,
            ..Self::canonical()
        }
    }
}

fn structure_bundle(structure: Structure, symbols: &Symbols) -> ObligationBundle {
    match structure {
        Structure::Semigroup => {
            ObligationBundle::semigroup("structure", origin(), Sort::Int, symbols.op)
        }
        Structure::Monoid => ObligationBundle::monoid(
            "structure",
            origin(),
            Sort::Int,
            symbols.op,
            symbols.identity,
        ),
        Structure::Group => ObligationBundle::group(
            "structure",
            origin(),
            Sort::Int,
            symbols.op,
            symbols.identity,
            symbols.inverse,
        ),
        Structure::Semiring => ObligationBundle::semiring(
            "structure",
            origin(),
            Sort::Int,
            symbols.add,
            symbols.mul,
            symbols.zero,
            symbols.one,
        ),
        Structure::Ring => ObligationBundle::ring(
            "structure",
            origin(),
            Sort::Int,
            symbols.add,
            symbols.mul,
            symbols.zero,
            symbols.one,
            symbols.neg,
        ),
        Structure::Lattice => {
            ObligationBundle::lattice("structure", origin(), Sort::Int, symbols.meet, symbols.join)
        }
    }
}

struct LawSuite<'a> {
    symbols: &'a Symbols,
}

impl<'a> LawSuite<'a> {
    fn assert_only<F: Fn(&Obligation) -> Result<bool, String>>(
        &self,
        structure: Structure,
        law: fn(&Obligation) -> bool,
        check: F,
    ) {
        let bundle = structure_bundle(structure, self.symbols);
        assert_eq!(
            bundle.obligations().len(),
            structure.law_count(),
            "unexpected law count for {structure:?}"
        );
        for obligation in bundle.obligations() {
            if law(obligation) {
                assert_violating_assignment(check(obligation));
            } else {
                assert_eq!(
                    check(obligation),
                    Ok(true),
                    "companion {} of {structure:?} must hold",
                    obligation.name
                );
            }
        }
    }

    fn assert_only_directional<F: Fn(&Obligation) -> Result<bool, String>>(
        &self,
        structure: Structure,
        law: fn(&Obligation) -> bool,
        check: F,
        expected_undefined: &[&str],
    ) {
        let bundle = structure_bundle(structure, self.symbols);
        assert_eq!(
            bundle.obligations().len(),
            structure.law_count(),
            "unexpected law count for {structure:?}"
        );
        let mut undefined = Vec::new();
        for obligation in bundle.obligations() {
            let result = check(obligation);
            if law(obligation) {
                assert_violating_assignment(result);
            } else {
                match result {
                    Ok(true) => {}
                    Err(message) if message.contains("unevaluable") => {
                        undefined.push(obligation.name.as_str())
                    }
                    other => panic!(
                        "companion {} must hold or be undefined on the partial model, got {other:?}",
                        obligation.name
                    ),
                }
            }
        }
        assert_eq!(
            undefined, expected_undefined,
            "the undefined companions must be the named ones for {structure:?}"
        );
    }
}

#[test]
fn associativity_fails_on_a_model_violating_only_it() {
    let domains = finite_domain(&[0, 1]);
    let model = |name: &str, args: &[Value]| -> Option<Value> {
        match (name, args) {
            ("-", [Value::Int(a), Value::Int(b)]) => {
                Some(Value::Int(if *a == 0 && *b == 0 { 1 } else { 0 }))
            }
            _ => None,
        }
    };
    let obligation = Obligation::associativity("assoc_sub", origin(), Sort::Int, "-");
    assert_violating_assignment(law_holds(&obligation, &domains, &model));
    let symbols = Symbols::with_op("-");
    LawSuite { symbols: &symbols }.assert_only(
        Structure::Semigroup,
        |obligation| obligation.name == "associativity",
        |obligation| law_holds(obligation, &domains, &model),
    );
}

#[test]
fn commutativity_fails_on_a_model_violating_only_it() {
    let domains = finite_domain(&[0, 1]);
    let model = |name: &str, args: &[Value]| -> Option<Value> {
        match (name, args) {
            ("-", [Value::Int(a), Value::Int(_)]) => Some(Value::Int(*a)),
            _ => None,
        }
    };
    let obligation = Obligation::commutativity("comm_sub", origin(), Sort::Int, "-");
    assert_violating_assignment(law_holds(&obligation, &domains, &model));
    let symbols = Symbols::with_op("-");
    LawSuite { symbols: &symbols }.assert_only(
        Structure::Semigroup,
        |_| false,
        |obligation| law_holds(obligation, &domains, &model),
    );
}

#[test]
fn monoid_identity_fails_on_a_directional_model() {
    // Directional: the two-sided identity law is the conjunction of the left
    // and right identities, so it cannot fail while both directional conjuncts
    // hold. The independent semigroup companion (associativity) holds on this
    // constant model; the two conjuncts themselves both fail directionally.
    let domains = finite_domain(&[0, 1]);
    let model = |name: &str, args: &[Value]| -> Option<Value> {
        match (name, args) {
            ("op", [Value::Int(_), Value::Int(_)]) => Some(Value::Int(1)),
            ("e", []) => Some(Value::Int(0)),
            _ => None,
        }
    };
    let obligation = Obligation::monoid_identity("monoid_const", origin(), Sort::Int, "op", "e");
    assert_violating_assignment(law_holds(&obligation, &domains, &model));
    let left = Obligation::left_identity("li_const", origin(), Sort::Int, "op", "e");
    let right = Obligation::right_identity("ri_const", origin(), Sort::Int, "op", "e");
    assert_violating_assignment(law_holds(&left, &domains, &model));
    assert_violating_assignment(law_holds(&right, &domains, &model));
    let symbols = Symbols::canonical();
    LawSuite { symbols: &symbols }.assert_only(
        Structure::Semigroup,
        |_| false,
        |obligation| law_holds(obligation, &domains, &model),
    );
}

#[test]
fn left_identity_fails_on_a_model_violating_only_it() {
    let domains = finite_domain(&[0, 1]);
    let left_projection = |name: &str, args: &[Value]| -> Option<Value> {
        match (name, args) {
            ("op", [Value::Int(a), Value::Int(_)]) => Some(Value::Int(*a)),
            ("e", []) => Some(Value::Int(0)),
            _ => None,
        }
    };
    let left = Obligation::left_identity("li_proj", origin(), Sort::Int, "op", "e");
    assert_violating_assignment(law_holds(&left, &domains, &left_projection));
    let symbols = Symbols::canonical();
    LawSuite { symbols: &symbols }.assert_only(
        Structure::Monoid,
        |obligation| obligation.name == "left_identity",
        |obligation| law_holds(obligation, &domains, &left_projection),
    );
}

#[test]
fn right_identity_fails_on_a_model_violating_only_it() {
    let domains = finite_domain(&[0, 1]);
    let right_projection = |name: &str, args: &[Value]| -> Option<Value> {
        match (name, args) {
            ("op", [Value::Int(_), Value::Int(b)]) => Some(Value::Int(*b)),
            ("e", []) => Some(Value::Int(0)),
            _ => None,
        }
    };
    let right = Obligation::right_identity("ri_rproj", origin(), Sort::Int, "op", "e");
    assert_violating_assignment(law_holds(&right, &domains, &right_projection));
    let symbols = Symbols::canonical();
    LawSuite { symbols: &symbols }.assert_only(
        Structure::Monoid,
        |obligation| obligation.name == "right_identity",
        |obligation| law_holds(obligation, &domains, &right_projection),
    );
}

#[test]
fn left_inverse_fails_on_a_directional_model() {
    // Partial model: `op(0, 0)` is undefined, so associativity, left identity
    // and right identity are unevaluable at their first assignment. The
    // right inverse law is defined and holds; the left inverse law fails at
    // x = 0 because inv(0) = 1 and 1 op 0 = 1 ≠ 0.
    let domains = finite_domain(&[0, 1]);
    let model = |name: &str, args: &[Value]| -> Option<Value> {
        match (name, args) {
            ("op", [Value::Int(a), Value::Int(b)]) => match (*a, *b) {
                (0, 0) => None,
                (0, 1) => Some(Value::Int(0)),
                (1, 0) => Some(Value::Int(1)),
                (1, 1) => Some(Value::Int(0)),
                _ => None,
            },
            ("e", []) => Some(Value::Int(0)),
            ("inv", [Value::Int(_)]) => Some(Value::Int(1)),
            _ => None,
        }
    };
    let left = Obligation::left_inverse("li_partial", origin(), Sort::Int, "op", "inv", "e");
    assert_violating_assignment(law_holds(&left, &domains, &model));
    let symbols = Symbols::canonical();
    LawSuite { symbols: &symbols }.assert_only_directional(
        Structure::Group,
        |obligation| obligation.name == "left_inverse",
        |obligation| law_holds(obligation, &domains, &model),
        &["associativity", "left_identity", "right_identity"],
    );
}

#[test]
fn right_inverse_fails_on_a_directional_model() {
    // Partial model: `op(0, 0)` is undefined, so associativity, left identity
    // and right identity are unevaluable at their first assignment. The left
    // inverse law is defined and holds; the right inverse law fails at x = 0
    // because inv(0) = 1 and 0 op 1 = 1 ≠ 0.
    let domains = finite_domain(&[0, 1]);
    let model = |name: &str, args: &[Value]| -> Option<Value> {
        match (name, args) {
            ("op", [Value::Int(a), Value::Int(b)]) => match (*a, *b) {
                (0, 0) => None,
                (0, 1) => Some(Value::Int(1)),
                (1, 0) => Some(Value::Int(0)),
                (1, 1) => Some(Value::Int(0)),
                _ => None,
            },
            ("e", []) => Some(Value::Int(0)),
            ("inv", [Value::Int(_)]) => Some(Value::Int(1)),
            _ => None,
        }
    };
    let right = Obligation::right_inverse("ri_partial", origin(), Sort::Int, "op", "inv", "e");
    assert_violating_assignment(law_holds(&right, &domains, &model));
    let symbols = Symbols::canonical();
    LawSuite { symbols: &symbols }.assert_only_directional(
        Structure::Group,
        |obligation| obligation.name == "right_inverse",
        |obligation| law_holds(obligation, &domains, &model),
        &["associativity", "left_identity", "right_identity"],
    );
}

#[test]
fn left_distributivity_fails_on_a_directional_model() {
    // Partial model: only `+` and `*` are defined. `zero` and `one` are
    // undefined, so the identity and annihilation companions are unevaluable;
    // associativity/commutativity of +, associativity of *, and right
    // distributivity are defined and hold.
    let domains = int_domains();
    let projection_left = |name: &str, args: &[Value]| -> Option<Value> {
        match (name, args) {
            ("*", [Value::Int(a), _]) => Some(Value::Int(*a)),
            ("+", [Value::Int(a), Value::Int(b)]) => a.checked_add(*b).map(Value::Int),
            _ => None,
        }
    };
    let left = Obligation::left_distributivity("ld_fail", origin(), Sort::Int, "+", "*");
    assert_violating_assignment(law_holds(&left, &domains, &projection_left));
    let symbols = Symbols::with_add_mul("+", "*");
    LawSuite { symbols: &symbols }.assert_only_directional(
        Structure::Semiring,
        |obligation| obligation.name == "left_distributivity",
        |obligation| law_holds(obligation, &domains, &projection_left),
        &[
            "zero_left_identity",
            "zero_right_identity",
            "one_left_identity",
            "one_right_identity",
            "left_annihilation",
            "right_annihilation",
        ],
    );
}

#[test]
fn right_distributivity_fails_on_a_directional_model() {
    // Partial model: only `+` and `*` are defined. `zero` and `one` are
    // undefined, so the identity and annihilation companions are unevaluable;
    // associativity/commutativity of +, associativity of *, and left
    // distributivity are defined and hold.
    let domains = int_domains();
    let projection_right = |name: &str, args: &[Value]| -> Option<Value> {
        match (name, args) {
            ("*", [_, Value::Int(b)]) => Some(Value::Int(*b)),
            ("+", [Value::Int(a), Value::Int(b)]) => a.checked_add(*b).map(Value::Int),
            _ => None,
        }
    };
    let right = Obligation::right_distributivity("rd_fail", origin(), Sort::Int, "+", "*");
    assert_violating_assignment(law_holds(&right, &domains, &projection_right));
    let symbols = Symbols::with_add_mul("+", "*");
    LawSuite { symbols: &symbols }.assert_only_directional(
        Structure::Semiring,
        |obligation| obligation.name == "right_distributivity",
        |obligation| law_holds(obligation, &domains, &projection_right),
        &[
            "zero_left_identity",
            "zero_right_identity",
            "one_left_identity",
            "one_right_identity",
            "left_annihilation",
            "right_annihilation",
        ],
    );
}

#[test]
fn left_annihilator_fails_on_a_directional_model() {
    // Partial model: `mul` is right projection and `zero` is 0; `add` and
    // `one` are undefined, so every companion using them is unevaluable.
    // Multiplication associativity and right annihilation are defined and
    // hold; left annihilation fails at x = -3.
    let domains = int_domains();
    let projection_right = |name: &str, args: &[Value]| -> Option<Value> {
        match (name, args) {
            ("mul", [_, Value::Int(b)]) => Some(Value::Int(*b)),
            ("zero", []) => Some(Value::Int(0)),
            _ => None,
        }
    };
    let left = Obligation::left_annihilator("la_fail", origin(), Sort::Int, "mul", "zero");
    assert_violating_assignment(law_holds(&left, &domains, &projection_right));
    let symbols = Symbols::canonical();
    LawSuite { symbols: &symbols }.assert_only_directional(
        Structure::Semiring,
        |obligation| obligation.name == "left_annihilation",
        |obligation| law_holds(obligation, &domains, &projection_right),
        &[
            "add_associativity",
            "add_commutativity",
            "zero_left_identity",
            "zero_right_identity",
            "one_left_identity",
            "one_right_identity",
            "left_distributivity",
            "right_distributivity",
        ],
    );
}

#[test]
fn right_annihilator_fails_on_a_directional_model() {
    // Partial model: `mul` is left projection and `zero` is 0; `add` and
    // `one` are undefined, so every companion using them is unevaluable.
    // Multiplication associativity and left annihilation are defined and
    // hold; right annihilation fails at x = -3.
    let domains = int_domains();
    let projection_left = |name: &str, args: &[Value]| -> Option<Value> {
        match (name, args) {
            ("mul", [Value::Int(a), _]) => Some(Value::Int(*a)),
            ("zero", []) => Some(Value::Int(0)),
            _ => None,
        }
    };
    let right = Obligation::right_annihilator("ra_fail", origin(), Sort::Int, "mul", "zero");
    assert_violating_assignment(law_holds(&right, &domains, &projection_left));
    let symbols = Symbols::canonical();
    LawSuite { symbols: &symbols }.assert_only_directional(
        Structure::Semiring,
        |obligation| obligation.name == "right_annihilation",
        |obligation| law_holds(obligation, &domains, &projection_left),
        &[
            "add_associativity",
            "add_commutativity",
            "zero_left_identity",
            "zero_right_identity",
            "one_left_identity",
            "one_right_identity",
            "left_distributivity",
            "right_distributivity",
        ],
    );
}

#[test]
fn absorption_fails_on_a_model_violating_only_it() {
    let domains = finite_domain(&[0, 1]);
    let model = |name: &str, args: &[Value]| -> Option<Value> {
        match (name, args) {
            ("meet", [Value::Int(a), Value::Int(b)]) | ("join", [Value::Int(a), Value::Int(b)]) => {
                Some(Value::Int((*a).min(*b)))
            }
            _ => None,
        }
    };
    let obligation = Obligation::absorption("abs_fail", origin(), Sort::Int, "meet", "join");
    assert_violating_assignment(law_holds(&obligation, &domains, &model));
    let symbols = Symbols::canonical();
    LawSuite { symbols: &symbols }.assert_only(
        Structure::Lattice,
        |obligation| obligation.name == "absorption",
        |obligation| law_holds(obligation, &domains, &model),
    );
}

#[test]
fn ring_neg_law_fails_on_a_directional_model() {
    // Partial ring model: `mul` is left projection and `neg` is the
    // two-element constant-one map; `add`, `zero` and `one` are undefined, so
    // every ring companion except mul_associativity is unevaluable.
    let domains = finite_domain(&[0, 1]);
    let model = |name: &str, args: &[Value]| -> Option<Value> {
        match (name, args) {
            ("neg", [Value::Int(_)]) => Some(Value::Int(1)),
            ("mul", [Value::Int(a), _]) => Some(Value::Int(*a)),
            _ => None,
        }
    };
    let obligation = ring_neg_law_obligation();
    assert_violating_assignment(law_holds(&obligation, &domains, &model));
    let symbols = Symbols::canonical();
    LawSuite { symbols: &symbols }.assert_only_directional(
        Structure::Ring,
        |_| false,
        |obligation| law_holds(obligation, &domains, &model),
        &[
            "add_associativity",
            "add_commutativity",
            "zero_left_identity",
            "zero_right_identity",
            "one_left_identity",
            "one_right_identity",
            "left_distributivity",
            "right_distributivity",
            "left_annihilation",
            "right_annihilation",
            "additive_left_inverse",
            "additive_right_inverse",
        ],
    );
}

#[test]
fn derived_multiplication_fails_on_a_directional_model() {
    // Partial ring model: `mul` is left projection and `neg` is checked
    // negation; `add`, `zero` and `one` are undefined, so every ring
    // companion except mul_associativity is unevaluable.
    let domains = int_domains();
    let projection_left = |name: &str, args: &[Value]| -> Option<Value> {
        match (name, args) {
            ("mul", [Value::Int(a), _]) => Some(Value::Int(*a)),
            ("neg", [Value::Int(a)]) => a.checked_neg().map(Value::Int),
            _ => None,
        }
    };
    let obligation = derived_multiplication_obligation();
    assert_violating_assignment(law_holds(&obligation, &domains, &projection_left));
    let symbols = Symbols::canonical();
    LawSuite { symbols: &symbols }.assert_only_directional(
        Structure::Ring,
        |_| false,
        |obligation| law_holds(obligation, &domains, &projection_left),
        &[
            "add_associativity",
            "add_commutativity",
            "zero_left_identity",
            "zero_right_identity",
            "one_left_identity",
            "one_right_identity",
            "left_distributivity",
            "right_distributivity",
            "left_annihilation",
            "right_annihilation",
            "additive_left_inverse",
            "additive_right_inverse",
        ],
    );
}

#[test]
fn unknown_assumption_is_not_a_pass() {
    let domains = finite_domain(&[0, 1]);
    let partial = |_name: &str, _args: &[Value]| -> Option<Value> { None };
    let obligation = Obligation::for_property::<IsAssociative>(
        "partial_model",
        origin(),
        VerificationTier::External,
        Term::bool(true),
    )
    .with_symbol(SymbolDeclaration::function(
        "unknown",
        vec![Parameter {
            name: "x".into(),
            sort: Sort::Int,
        }],
        Sort::Bool,
    ))
    .with_variable("x", Sort::Int)
    .with_assumption(Term::app("unknown", [Term::var("x")]));
    assert!(obligation.validate().is_ok());
    let message = law_holds(&obligation, &domains, &partial)
        .expect_err("unevaluable assumption must not pass");
    assert!(
        message.contains("unevaluable assumption"),
        "unexpected error: {message}"
    );
}

#[test]
fn integer_overflow_is_unevaluable() {
    // `i64::MAX + 1 = i64::MIN` is TRUE under wrapping and FALSE over the
    // integers: it is the case a wrapping oracle would accept. `-1` is false
    // either way and is asserted as the second, weaker witness.
    let domains = BTreeMap::new();
    let none = |_name: &str, _args: &[Value]| -> Option<Value> { None };
    for (index, rhs) in [i64::MIN, -1].into_iter().enumerate() {
        let obligation = Obligation::for_property::<IsAssociative>(
            format!("overflow_{index}"),
            origin(),
            VerificationTier::External,
            Term::eq(Term::add(Term::int(i64::MAX), Term::int(1)), Term::int(rhs)),
        );
        assert!(obligation.validate().is_ok());
        assert!(
            law_holds(&obligation, &domains, &none).is_err(),
            "i64::MAX + 1 = {rhs} must be unevaluable, never decided"
        );
    }
    let obligation = Obligation::for_property::<IsAssociative>(
        "overflow_0",
        origin(),
        VerificationTier::External,
        Term::eq(
            Term::add(Term::int(i64::MAX), Term::int(1)),
            Term::int(i64::MIN),
        ),
    );
    let kani = export_kani_harness(&obligation).expect("valid obligation should export");
    assert!(kani.source.contains("checked_add"));
}

#[test]
fn the_generated_kani_expression_compiles() {
    let obligation = Obligation::for_property::<IsAssociative>(
        "generated_expression",
        origin(),
        VerificationTier::External,
        Term::eq(
            Term::add(Term::int(i64::MAX), Term::int(1)),
            Term::int(i64::MIN),
        ),
    );
    let harness = export_kani_harness(&obligation).expect("valid obligation should export");
    let assert_line = harness
        .source
        .lines()
        .find(|line| line.trim_start().starts_with("kani::assert("))
        .expect("harness should contain a kani::assert line");
    let inner = assert_line
        .trim()
        .strip_prefix("kani::assert(")
        .and_then(|rest| rest.strip_suffix(");"))
        .expect("kani::assert line should be well formed");
    let split = inner
        .rfind(", \"")
        .expect("kani::assert line should carry a message separator");
    let expression = &inner[..split];

    let pid = std::process::id();
    let dir = common::fixture::claim_unique("law-semantics-kani", |id| {
        let base = format!("karpal_verify_kani_expression_{pid}");
        std::env::temp_dir().join(common::fixture::candidate_name(&base, id))
    });
    let stem = format!("karpal_verify_kani_expression_{pid}");
    let source_path = dir.join(format!("{stem}.rs"));
    let output_path = dir.join(format!("lib{stem}.rlib"));
    let source = format!(
        "fn check(_: bool) {{}}\n#[allow(dead_code)]\nfn generated() {{ check({expression}); }}\n"
    );
    std::fs::write(&source_path, source).expect("generated expression source should be written");
    let output = std::process::Command::new("rustc")
        .args(["--edition", "2021", "--crate-type", "lib"])
        .arg(&source_path)
        .arg("-o")
        .arg(&output_path)
        .output()
        .unwrap_or_else(|error| panic!("failed to spawn rustc: {error}"));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "generated Kani expression should compile: {stderr}"
    );
    assert!(
        !stderr.contains("error["),
        "generated Kani expression produced a compile error: {stderr}"
    );
}

#[test]
fn the_evaluator_never_short_circuits_around_an_unknown() {
    let overflow = Term::eq(Term::add(Term::int(i64::MAX), Term::int(1)), Term::int(-1));
    let domains = BTreeMap::new();
    let none = |_name: &str, _args: &[Value]| -> Option<Value> { None };
    for (label, conclusion) in [
        ("or", Term::or([overflow.clone(), Term::bool(true)])),
        ("implies", Term::implies(overflow.clone(), Term::bool(true))),
    ] {
        let obligation = Obligation::for_property::<IsAssociative>(
            format!("no_short_circuit_{label}"),
            origin(),
            VerificationTier::External,
            conclusion,
        );
        assert!(obligation.validate().is_ok());
        let message = law_holds(&obligation, &domains, &none)
            .expect_err("an unknown operand must not be short-circuited");
        assert!(
            message.contains("unevaluable"),
            "{label} should be unevaluable, got: {message}"
        );
    }
    for (label, assumption) in [
        (
            "and_false_left",
            Term::and([Term::bool(false), overflow.clone()]),
        ),
        (
            "and_false_right",
            Term::and([overflow.clone(), Term::bool(false)]),
        ),
    ] {
        let obligation = Obligation::for_property::<IsAssociative>(
            format!("no_short_circuit_{label}"),
            origin(),
            VerificationTier::External,
            Term::bool(false),
        )
        .with_assumption(assumption);
        assert!(obligation.validate().is_ok());
        let message = law_holds(&obligation, &domains, &none)
            .expect_err("an unknown in a false conjunction assumption must not be skipped");
        assert!(
            message.contains("unevaluable"),
            "{label} should be unevaluable, got: {message}"
        );
    }
}

#[test]
fn an_empty_domain_is_an_error() {
    let obligation = Obligation::for_property::<IsAssociative>(
        "empty_domain",
        origin(),
        VerificationTier::External,
        Term::var("x"),
    )
    .with_variable("x", Sort::Bool);
    assert!(obligation.validate().is_ok());
    let mut domains = BTreeMap::new();
    domains.insert(Sort::Bool, Vec::new());
    let none = |_name: &str, _args: &[Value]| -> Option<Value> { None };
    let message = law_holds(&obligation, &domains, &none)
        .expect_err("an empty quantified domain must be an error");
    assert!(
        message.contains("empty domain"),
        "error should name the empty domain, got: {message}"
    );
}

#[test]
fn no_satisfying_assignment_is_an_error() {
    let obligation = Obligation::for_property::<IsAssociative>(
        "vacuous_assumptions",
        origin(),
        VerificationTier::External,
        Term::bool(true),
    )
    .with_variable("x", Sort::Int)
    .with_assumption(Term::eq(Term::var("x"), Term::int(2)));
    assert!(obligation.validate().is_ok());
    let domains = finite_domain(&[0, 1]);
    let none = |_name: &str, _args: &[Value]| -> Option<Value> { None };
    let message = law_holds(&obligation, &domains, &none)
        .expect_err("an assumption no assignment satisfies must be an error");
    assert!(
        message.contains("no assignment satisfies"),
        "error should report the vacuous assumptions, got: {message}"
    );
}

#[test]
fn comparison_predicates_are_interpreted() {
    let symbol = |name: &str| {
        SymbolDeclaration::function(
            name,
            vec![
                Parameter {
                    name: "lhs".into(),
                    sort: Sort::Int,
                },
                Parameter {
                    name: "rhs".into(),
                    sort: Sort::Int,
                },
            ],
            Sort::Bool,
        )
    };
    let decls = vec![
        Declaration::Symbol(symbol("le")),
        Declaration::Symbol(symbol("lt")),
        Declaration::Symbol(symbol("ge")),
        Declaration::Symbol(symbol("gt")),
    ];
    let env = BTreeMap::new();
    let all_true = |_name: &str, _args: &[Value]| -> Option<Value> { Some(Value::Bool(true)) };
    assert_eq!(
        eval_term(
            &Term::app("le", [Term::int(0), Term::int(-1)]),
            &env,
            &decls,
            &all_true
        ),
        Some(Value::Bool(false))
    );
    assert_eq!(
        eval_term(
            &Term::app("lt", [Term::int(1), Term::int(1)]),
            &env,
            &decls,
            &all_true
        ),
        Some(Value::Bool(false))
    );
    assert_eq!(
        eval_term(
            &Term::app("ge", [Term::int(2), Term::int(1)]),
            &env,
            &decls,
            &all_true
        ),
        Some(Value::Bool(true))
    );
    assert_eq!(
        eval_term(
            &Term::app("gt", [Term::int(1), Term::int(2)]),
            &env,
            &decls,
            &all_true
        ),
        Some(Value::Bool(false))
    );

    let false_obligation = Obligation::for_property::<IsAssociative>(
        "le_false",
        origin(),
        VerificationTier::External,
        Term::app("le", [Term::int(0), Term::int(-1)]),
    )
    .with_symbol(symbol("le"));
    assert!(false_obligation.validate().is_ok());
    assert_violating_assignment(law_holds(&false_obligation, &BTreeMap::new(), &all_true));

    let obligation = Obligation::for_property::<IsAssociative>(
        "le_x_one",
        origin(),
        VerificationTier::External,
        Term::app("le", [Term::var("x"), Term::int(1)]),
    )
    .with_symbol(symbol("le"))
    .with_variable("x", Sort::Int);
    assert!(obligation.validate().is_ok());
    let domains = finite_domain(&[0, 1, 2]);
    assert_violating_assignment(law_holds(&obligation, &domains, &all_true));
    assert_eq!(
        law_holds(&obligation, &finite_domain(&[0, 1]), &all_true),
        Ok(true)
    );
    for (value, expected) in [(0, true), (1, true), (2, false)] {
        let mut local = BTreeMap::new();
        local.insert("x".to_string(), Value::Int(value));
        assert_eq!(
            eval_term(
                &obligation.conclusion,
                &local,
                &obligation.declarations,
                &all_true
            ),
            Some(Value::Bool(expected)),
            "le({value}, 1)"
        );
    }
}

#[test]
fn an_undefined_predicate_is_unevaluable() {
    let obligation = Obligation::for_property::<IsAssociative>(
        "mystery_predicate",
        origin(),
        VerificationTier::External,
        Term::app("mystery", [Term::int(0)]),
    )
    .with_symbol(SymbolDeclaration::function(
        "mystery",
        vec![Parameter {
            name: "x".into(),
            sort: Sort::Int,
        }],
        Sort::Bool,
    ));
    assert!(obligation.validate().is_ok());
    let none = |_name: &str, _args: &[Value]| -> Option<Value> { None };
    let message = law_holds(&obligation, &BTreeMap::new(), &none)
        .expect_err("an undefined predicate must be unevaluable");
    assert!(
        message.contains("unevaluable"),
        "error should be unevaluable, got: {message}"
    );
}

#[test]
fn semiring_additive_commutativity_states_addition_commutativity() {
    let bundle =
        ObligationBundle::semiring("semiring", origin(), Sort::Int, "add", "mul", "zero", "one");
    let obligation = bundle
        .obligations()
        .iter()
        .find(|obligation| obligation.name == "add_commutativity")
        .expect("semiring bundle should state additive commutativity");
    let expected = "karpal-obligation 2\nname 17:add_commutativity\nproperty 22:additively commutative\norigin 19:karpal-verify-tests :: 13:law_semantics\ntier External\nvariable 2:x0 : Int\nvariable 2:x1 : Int\nsymbol 3:add ( 1:a : Int , 1:b : Int ) : Int uninterpreted\nconclude (= (app 3:add 2 (var 2:x0) (var 2:x1)) (app 3:add 2 (var 2:x1) (var 2:x0)))\n";
    assert_eq!(obligation.canonical(), expected);
}

#[test]
fn ring_left_negation_law_uses_the_negation_symbol() {
    let bundle = ObligationBundle::ring(
        "ring",
        origin(),
        Sort::Int,
        "add",
        "mul",
        "zero",
        "one",
        "neg",
    );
    let obligation = bundle
        .obligations()
        .iter()
        .find(|obligation| obligation.name == "additive_left_inverse")
        .expect("ring bundle should state additive left inverse");
    let expected = "karpal-obligation 2\nname 21:additive_left_inverse\nproperty 12:left inverse\norigin 19:karpal-verify-tests :: 13:law_semantics\ntier External\nvariable 2:x0 : Int\nsymbol 3:add ( 1:a : Int , 1:b : Int ) : Int uninterpreted\nsymbol 4:zero () : Int uninterpreted\nsymbol 3:neg ( 1:a : Int ) : Int uninterpreted\nconclude (= (app 3:add 2 (app 3:neg 1 (var 2:x0)) (var 2:x0)) (app 4:zero 0))\n";
    assert_eq!(obligation.canonical(), expected);
}

#[test]
fn ring_right_inverse_uses_the_negation_symbol() {
    let expected = "karpal-obligation 2\nname 22:additive_right_inverse\nproperty 13:right inverse\norigin 19:karpal-verify-tests :: 13:law_semantics\ntier External\nvariable 2:x0 : Int\nsymbol 3:add ( 1:a : Int , 1:b : Int ) : Int uninterpreted\nsymbol 4:zero () : Int uninterpreted\nsymbol 3:neg ( 1:a : Int ) : Int uninterpreted\nconclude (= (app 3:add 2 (var 2:x0) (app 3:neg 1 (var 2:x0))) (app 4:zero 0))\n";

    let ring = ObligationBundle::ring(
        "ring",
        origin(),
        Sort::Int,
        "add",
        "mul",
        "zero",
        "one",
        "neg",
    );
    let ring_right = ring
        .obligations()
        .iter()
        .find(|obligation| obligation.name == "additive_right_inverse")
        .expect("ring bundle should state additive right inverse");
    assert_eq!(ring_right.canonical(), expected);

    let signature = AlgebraicSignature::ring(Sort::Int, "add", "mul", "zero", "one", "neg");
    let ring_in = ObligationBundle::ring_in("ring", origin(), &signature)
        .expect("ring signature should resolve its roles");
    let ring_in_right = ring_in
        .obligations()
        .iter()
        .find(|obligation| obligation.name == "additive_right_inverse")
        .expect("ring_in bundle should state additive right inverse");
    assert_eq!(ring_in_right.canonical(), expected);
}

#[test]
fn a_declared_integer_valued_le_is_not_a_comparison() {
    let find = Obligation::for_property::<IsAssociative>(
        "integer_valued_le",
        origin(),
        VerificationTier::External,
        Term::eq(
            Term::app("le", [Term::int(1), Term::int(2)]),
            Term::app("le", [Term::int(2), Term::int(3)]),
        ),
    )
    .with_symbol(SymbolDeclaration::function(
        "le",
        vec![
            Parameter {
                name: "a".into(),
                sort: Sort::Int,
            },
            Parameter {
                name: "b".into(),
                sort: Sort::Int,
            },
        ],
        Sort::Int,
    ));
    assert_eq!(find.validate(), Ok(()));

    let addition = |name: &str, args: &[Value]| -> Option<Value> {
        match (name, args) {
            ("le", [Value::Int(a), Value::Int(b)]) => a.checked_add(*b).map(Value::Int),
            _ => None,
        }
    };
    let env = BTreeMap::new();
    assert_eq!(
        eval_term(&find.conclusion, &env, &find.declarations, &addition),
        Some(Value::Bool(false)),
        "le(1,2)=le(2,3) evaluates to 3=5 under addition"
    );
    let message = law_holds(&find, &BTreeMap::new(), &addition)
        .expect_err("le(1,2)=le(2,3) is false under addition");
    assert!(
        message.contains("violates conclusion") && message.contains("Bool(false)"),
        "the law must fail as a false conclusion, got: {message}"
    );
}

#[test]
fn ill_sorted_interpretations_are_errors() {
    let none = |_name: &str, _args: &[Value]| -> Option<Value> { None };

    let invalid = Obligation::for_property::<IsAssociative>(
        "wrong_sort",
        origin(),
        VerificationTier::External,
        Term::eq(Term::var("x"), Term::var("x")),
    )
    .with_variable("x", Sort::Int);
    let mut wrong_sort = invalid.clone();
    wrong_sort.conclusion = Term::var("x");
    let mut domains = BTreeMap::new();
    domains.insert(Sort::Int, vec![Value::Bool(true)]);
    let message = law_holds(&wrong_sort, &domains, &none)
        .expect_err("ill-sorted assignment must be an error");
    assert!(
        message.contains("sort"),
        "wrong-sort must report a sort error, got: {message}"
    );

    let incompatible = Obligation::for_property::<IsAssociative>(
        "incompatible",
        origin(),
        VerificationTier::External,
        Term::eq(Term::app("x", []), Term::app("y", [])),
    )
    .with_symbol(SymbolDeclaration::constant("x", Sort::Int))
    .with_symbol(SymbolDeclaration::constant("y", Sort::Bool));
    let always_true = |_name: &str, _args: &[Value]| -> Option<Value> { Some(Value::Bool(true)) };
    let message = law_holds(&incompatible, &BTreeMap::new(), &always_true)
        .expect_err("an interpretation with the wrong return sort must be an error");
    assert!(
        message.contains("sort"),
        "wrong return sort must report a sort error, got: {message}"
    );

    let wrong_argument = Obligation::for_property::<IsAssociative>(
        "wrong_argument_sort",
        origin(),
        VerificationTier::External,
        Term::app("f", [Term::bool(true)]),
    )
    .with_symbol(SymbolDeclaration::function(
        "f",
        vec![Parameter {
            name: "x".into(),
            sort: Sort::Int,
        }],
        Sort::Bool,
    ));
    let message = law_holds(&wrong_argument, &BTreeMap::new(), &always_true)
        .expect_err("an ill-sorted argument must be an error");
    assert!(
        message.contains("sort"),
        "wrong argument sort must report a sort error, got: {message}"
    );
}

#[test]
fn built_in_comparisons_require_the_predicate_signature() {
    let always_true = |_name: &str, _args: &[Value]| -> Option<Value> { Some(Value::Bool(true)) };

    let predicate = Obligation::for_property::<IsAssociative>(
        "predicate_signature",
        origin(),
        VerificationTier::External,
        Term::eq(
            Term::app("le", [Term::int(0), Term::int(-1)]),
            Term::bool(false),
        ),
    )
    .with_symbol(SymbolDeclaration::function(
        "le",
        vec![
            Parameter {
                name: "a".into(),
                sort: Sort::Int,
            },
            Parameter {
                name: "b".into(),
                sort: Sort::Int,
            },
        ],
        Sort::Bool,
    ));
    assert_eq!(predicate.validate(), Ok(()));
    assert_eq!(
        law_holds(&predicate, &BTreeMap::new(), &always_true),
        Ok(true),
        "a Bool-valued Int x Int predicate uses the built-in comparison"
    );

    let undeclared = Obligation::for_property::<IsAssociative>(
        "undeclared_le",
        origin(),
        VerificationTier::External,
        Term::eq(
            Term::app("le", [Term::int(0), Term::int(-1)]),
            Term::bool(false),
        ),
    );
    assert_eq!(
        law_holds(&undeclared, &BTreeMap::new(), &always_true),
        Ok(true)
    );

    let non_predicate = Obligation::for_property::<IsAssociative>(
        "non_predicate_signature",
        origin(),
        VerificationTier::External,
        Term::app("le", [Term::bool(true), Term::bool(false)]),
    )
    .with_symbol(SymbolDeclaration::function(
        "le",
        vec![
            Parameter {
                name: "a".into(),
                sort: Sort::Bool,
            },
            Parameter {
                name: "b".into(),
                sort: Sort::Bool,
            },
        ],
        Sort::Bool,
    ));
    assert_eq!(non_predicate.validate(), Ok(()));
    assert_eq!(
        law_holds(&non_predicate, &BTreeMap::new(), &always_true),
        Ok(true),
        "a non-predicate le goes through the interpretation"
    );

    let integer_valued = Obligation::for_property::<IsAssociative>(
        "integer_valued_return",
        origin(),
        VerificationTier::External,
        Term::eq(Term::app("le", [Term::int(1), Term::int(2)]), Term::int(3)),
    )
    .with_symbol(SymbolDeclaration::function(
        "le",
        vec![
            Parameter {
                name: "a".into(),
                sort: Sort::Int,
            },
            Parameter {
                name: "b".into(),
                sort: Sort::Int,
            },
        ],
        Sort::Int,
    ));
    assert_eq!(integer_valued.validate(), Ok(()));
    let addition = |name: &str, args: &[Value]| -> Option<Value> {
        match (name, args) {
            ("le", [Value::Int(a), Value::Int(b)]) => a.checked_add(*b).map(Value::Int),
            _ => None,
        }
    };
    assert_eq!(
        law_holds(&integer_valued, &BTreeMap::new(), &addition),
        Ok(true)
    );
}

#[test]
fn duplicate_variable_declarations_remain_an_error() {
    let obligation = Obligation::for_property::<IsAssociative>(
        "duplicate_variable",
        origin(),
        VerificationTier::External,
        Term::bool(true),
    )
    .with_decl(Declaration::variable("x", Sort::Int))
    .with_decl(Declaration::variable("x", Sort::Int));
    assert_eq!(
        obligation.declarations.len(),
        2,
        "variable declarations are never interned"
    );
    assert_eq!(
        obligation.validate(),
        Err(ObligationError::DuplicateDeclaration {
            name: "x".to_string(),
        })
    );
}
