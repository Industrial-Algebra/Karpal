// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

mod common;

use std::collections::BTreeMap;

use common::{Value, eval_term, law_holds};
use karpal_proof::IsAssociative;
use karpal_verify::{
    AlgebraicSignature, ArithOp, Certificate, Obligation, ObligationBundle, ObligationError,
    Origin, Parameter, SignatureError, SmtCertificate, Sort, SymbolDeclaration, Term,
    VerificationTier, hash::sha256_hex,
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
        ("+" | "add", [Value::Int(a), Value::Int(b)]) => Some(Value::Int(a.wrapping_add(*b))),
        ("-" | "sub", [Value::Int(a), Value::Int(b)]) => Some(Value::Int(a.wrapping_sub(*b))),
        ("*" | "mul", [Value::Int(a), Value::Int(b)]) => Some(Value::Int(a.wrapping_mul(*b))),
        ("neg" | "inv", [Value::Int(a)]) => Some(Value::Int(a.wrapping_neg())),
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
    assert_eq!(variables[0].name(), "a");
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
    assert!(
        numeral
            .symbols()
            .any(|symbol| symbol.name == "0" && symbol.arity() == 0)
    );
    assert_eq!(law_holds(&numeral, &domains, &z_model), Ok(true));
}

#[test]
fn right_identity_is_a_symbol_not_a_variable() {
    let domains = int_domains();
    let obligation = Obligation::right_identity("right_id", origin(), Sort::Int, "+", "e");
    assert!(obligation.validate().is_ok());

    let variables: Vec<_> = obligation.variables().collect();
    assert_eq!(variables.len(), 1);
    assert_eq!(variables[0].name(), "a");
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
    assert!(
        numeral
            .symbols()
            .any(|symbol| symbol.name == "0" && symbol.arity() == 0)
    );
    assert_eq!(law_holds(&numeral, &domains, &z_model), Ok(true));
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
                    Term::app("+", [Term::app("e", Vec::new()), Term::var("a")]),
                    Term::var("a")
                )
            );
            assert_eq!(
                terms[1],
                Term::eq(
                    Term::app("+", [Term::var("a"), Term::app("e", Vec::new())]),
                    Term::var("a")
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
    let obligation = Obligation::left_inverse("left_inv", origin(), Sort::Int, "+", "0", "inv");
    assert!(obligation.validate().is_ok());
    assert_eq!(law_holds(&obligation, &domains, &z_model), Ok(true));

    let identity_inverse = |name: &str, args: &[Value]| -> Option<Value> {
        match (name, args) {
            ("inv", [Value::Int(a)]) => Some(Value::Int(*a)),
            _ => z_model(name, args),
        }
    };
    assert!(law_holds(&obligation, &domains, &identity_inverse).is_err());

    let right = Obligation::right_inverse("right_inv", origin(), Sort::Int, "+", "0", "inv");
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
    witness.insert("a".to_string(), Value::Int(1));
    witness.insert("b".to_string(), Value::Int(0));
    witness.insert("c".to_string(), Value::Int(0));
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
    right_witness.insert("a".to_string(), Value::Int(0));
    right_witness.insert("b".to_string(), Value::Int(0));
    right_witness.insert("c".to_string(), Value::Int(1));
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
    witness.insert("a".to_string(), Value::Int(1));
    witness.insert("b".to_string(), Value::Int(1));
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
    let left = Obligation::left_annihilator("ann_l", origin(), Sort::Int, "*", "0");
    let right = Obligation::right_annihilator("ann_r", origin(), Sort::Int, "*", "0");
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
fn arithmetic_primitives_evaluate_with_wrapping() {
    let env = BTreeMap::new();
    let decls: Vec<karpal_verify::Declaration> = Vec::new();
    let none = |_name: &str, _args: &[Value]| -> Option<Value> { None };

    let sum = Term::arith(ArithOp::Add, [Term::int(i64::MAX), Term::int(1)]);
    assert_eq!(
        eval_term(&sum, &env, &decls, &none),
        Some(Value::Int(i64::MIN))
    );
    let difference = Term::arith(ArithOp::Sub, [Term::int(i64::MIN), Term::int(1)]);
    assert_eq!(
        eval_term(&difference, &env, &decls, &none),
        Some(Value::Int(i64::MAX))
    );
    let product = Term::arith(ArithOp::Mul, [Term::int(i64::MAX), Term::int(2)]);
    assert_eq!(
        eval_term(&product, &env, &decls, &none),
        Some(Value::Int(i64::MAX.wrapping_mul(2)))
    );
    let negation = Term::arith(ArithOp::Neg, [Term::int(i64::MIN)]);
    assert_eq!(
        eval_term(&negation, &env, &decls, &none),
        Some(Value::Int(i64::MIN))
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
        Obligation::left_inverse("left_inv", origin(), Sort::Int, "combine", "e", "inv"),
        Obligation::right_inverse("right_inv", origin(), Sort::Int, "combine", "e", "inv"),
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
                ("combine", [Value::Int(a), Value::Int(b)]) => Some(Value::Int(a.wrapping_add(*b))),
                ("e", []) => Some(Value::Int(0)),
                ("inv", [Value::Int(a)]) => Some(Value::Int(a.wrapping_neg())),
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
    let mut bool_domains = BTreeMap::new();
    bool_domains.insert(Sort::Int, vec![Value::Bool(false), Value::Bool(true)]);
    let mut failing = Vec::new();
    for obligation in semiring.obligations() {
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

    let monoid_sig = AlgebraicSignature::monoid(Sort::Int, "+", "0");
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
    assert!(matches!(
        arithmetic_on_bool.validate(),
        Err(ObligationError::ArithmeticOnNonNumeric { .. })
    ));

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
        .obligation_digest
        .expect("digest should be present");
    let false_digest = Certificate::from_obligation::<SmtCertificate>(&false_obligation, "w")
        .obligation_digest
        .expect("digest should be present");
    assert_ne!(true_digest, false_digest);

    let identical_digest =
        Certificate::from_obligation::<SmtCertificate>(&true_obligation.clone(), "w")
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
    assert!(obligation.validate().is_ok());

    let expected = "\
obligation canonical_demo
property associativity
origin karpal-verify :: tests::canonical
tier Rare
variable x : Int
variable p : Bool
symbol f ( u : Int , v : Int ) : Int uninterpreted
symbol g ( u : Int ) : Int = (- u (* u 2))
symbol k () : Int = 5
symbol c () : Int uninterpreted
assume (=> p (not false))
conclude (and (= (+ x (app f 1 2)) (- (app g x) (* x 3))) (or (= (app k) 0) (= (neg x) 0)) true)
";
    assert_eq!(obligation.canonical(), expected);
    assert_eq!(obligation.canonical(), obligation.canonical());
}
