// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(any(feature = "std", feature = "alloc"))]

//! Strict two-pass evaluation visits every application and arithmetic child
//! before propagating the first error or returning an unknown.

mod common;

use std::cell::RefCell;
use std::collections::BTreeMap;

use common::{Value, law_holds};
use karpal_proof::IsAssociative;
use karpal_verify::{
    ArithOp, Obligation, Origin, Parameter, Sort, SymbolDeclaration, Term, VerificationTier,
};

const UNEVALUABLE_CONCLUSION: &str = "assignment {} unevaluable conclusion (evaluates to None)";

fn origin() -> Origin {
    Origin::new("karpal-verify-tests", "strict_evaluation")
}

fn no_domains() -> BTreeMap<Sort, Vec<Value>> {
    BTreeMap::new()
}

fn constant_call(name: &str) -> Term {
    Term::app(name, Vec::<Term>::new())
}

fn constant(name: &str) -> SymbolDeclaration {
    SymbolDeclaration::constant(name, Sort::Int)
}

fn function(name: &str, arity: usize) -> SymbolDeclaration {
    SymbolDeclaration::function(
        name,
        (0..arity)
            .map(|index| Parameter {
                name: format!("x{index}"),
                sort: Sort::Int,
            })
            .collect(),
        Sort::Int,
    )
}

fn obligation_with(conclusion: Term, symbols: Vec<SymbolDeclaration>) -> Obligation {
    let mut obligation = Obligation::for_property::<IsAssociative>(
        "strict_evaluation",
        origin(),
        VerificationTier::External,
        conclusion,
    );
    for symbol in symbols {
        obligation = obligation.with_symbol(symbol);
    }
    assert_eq!(obligation.validate(), Ok(()));
    obligation
}

fn log_names(log: &RefCell<Vec<String>>) -> Vec<String> {
    log.borrow().clone()
}

#[test]
fn arithmetic_evaluates_every_child_before_returning_unknown() {
    let obligation = obligation_with(
        Term::eq(
            Term::arith(
                ArithOp::Add,
                [constant_call("first"), constant_call("second")],
            ),
            Term::int(0),
        ),
        vec![constant("first"), constant("second")],
    );
    let log = RefCell::new(Vec::new());
    let model = |name: &str, _args: &[Value]| -> Option<Value> {
        log.borrow_mut().push(name.to_string());
        None
    };
    assert_eq!(
        law_holds(&obligation, &no_domains(), &model),
        Err(UNEVALUABLE_CONCLUSION.to_string())
    );
    assert_eq!(log_names(&log), vec!["first", "second"]);
}

#[test]
fn application_evaluates_arguments_but_not_parent_after_unknown() {
    let obligation = obligation_with(
        Term::eq(
            Term::app("f", [constant_call("first"), constant_call("second")]),
            Term::int(0),
        ),
        vec![constant("first"), constant("second"), function("f", 2)],
    );

    let unknown_log = RefCell::new(Vec::new());
    let unknown_model = |name: &str, _args: &[Value]| -> Option<Value> {
        unknown_log.borrow_mut().push(name.to_string());
        None
    };
    assert_eq!(
        law_holds(&obligation, &no_domains(), &unknown_model),
        Err(UNEVALUABLE_CONCLUSION.to_string())
    );
    assert_eq!(log_names(&unknown_log), vec!["first", "second"]);

    let known_log = RefCell::new(Vec::new());
    let known_model = |name: &str, _args: &[Value]| -> Option<Value> {
        known_log.borrow_mut().push(name.to_string());
        Some(Value::Int(0))
    };
    assert_eq!(
        law_holds(&obligation, &no_domains(), &known_model),
        Ok(true)
    );
    assert_eq!(log_names(&known_log), vec!["first", "second", "f"]);
}

#[test]
fn application_and_arithmetic_errors_keep_source_order_after_full_evaluation() {
    let expected = "sort mismatch in interpretation of `first`: expected Int, found Bool";

    let application = obligation_with(
        Term::eq(
            Term::app("f", [constant_call("first"), constant_call("second")]),
            Term::int(0),
        ),
        vec![constant("first"), constant("second"), function("f", 2)],
    );
    let app_log = RefCell::new(Vec::new());
    let app_model = |name: &str, _args: &[Value]| -> Option<Value> {
        app_log.borrow_mut().push(name.to_string());
        Some(Value::Bool(false))
    };
    assert_eq!(
        law_holds(&application, &no_domains(), &app_model),
        Err(expected.to_string())
    );
    assert_eq!(log_names(&app_log), vec!["first", "second"]);

    let arithmetic = obligation_with(
        Term::eq(
            Term::arith(
                ArithOp::Add,
                [constant_call("first"), constant_call("second")],
            ),
            Term::int(0),
        ),
        vec![constant("first"), constant("second")],
    );
    let arith_log = RefCell::new(Vec::new());
    let arith_model = |name: &str, _args: &[Value]| -> Option<Value> {
        arith_log.borrow_mut().push(name.to_string());
        Some(Value::Bool(false))
    };
    assert_eq!(
        law_holds(&arithmetic, &no_domains(), &arith_model),
        Err(expected.to_string())
    );
    assert_eq!(log_names(&arith_log), vec!["first", "second"]);
}

#[test]
fn a_later_error_precedes_an_earlier_unknown_after_full_evaluation() {
    let expected = "sort mismatch in interpretation of `second`: expected Int, found Bool";

    let application = obligation_with(
        Term::eq(
            Term::app("f", [constant_call("first"), constant_call("second")]),
            Term::int(0),
        ),
        vec![constant("first"), constant("second"), function("f", 2)],
    );
    let app_log = RefCell::new(Vec::new());
    let app_model = |name: &str, _args: &[Value]| -> Option<Value> {
        app_log.borrow_mut().push(name.to_string());
        match name {
            "first" => None,
            "second" => Some(Value::Bool(false)),
            _ => None,
        }
    };
    assert_eq!(
        law_holds(&application, &no_domains(), &app_model),
        Err(expected.to_string())
    );
    assert_eq!(log_names(&app_log), vec!["first", "second"]);

    let arithmetic = obligation_with(
        Term::eq(
            Term::arith(
                ArithOp::Add,
                [constant_call("first"), constant_call("second")],
            ),
            Term::int(0),
        ),
        vec![constant("first"), constant("second")],
    );
    let arith_log = RefCell::new(Vec::new());
    let arith_model = |name: &str, _args: &[Value]| -> Option<Value> {
        arith_log.borrow_mut().push(name.to_string());
        match name {
            "first" => None,
            "second" => Some(Value::Bool(false)),
            _ => None,
        }
    };
    assert_eq!(
        law_holds(&arithmetic, &no_domains(), &arith_model),
        Err(expected.to_string())
    );
    assert_eq!(log_names(&arith_log), vec!["first", "second"]);
}

#[test]
fn known_unknown_positions_and_middle_of_three_arguments_are_total() {
    let arithmetic = obligation_with(
        Term::eq(
            Term::arith(
                ArithOp::Add,
                [constant_call("first"), constant_call("second")],
            ),
            Term::int(0),
        ),
        vec![constant("first"), constant("second")],
    );
    let application = obligation_with(
        Term::eq(
            Term::app("f", [constant_call("first"), constant_call("second")]),
            Term::int(0),
        ),
        vec![constant("first"), constant("second"), function("f", 2)],
    );
    let three_argument = obligation_with(
        Term::eq(
            Term::app(
                "g",
                [constant_call("a"), constant_call("b"), constant_call("c")],
            ),
            Term::int(0),
        ),
        vec![
            constant("a"),
            constant("b"),
            constant("c"),
            function("g", 3),
        ],
    );

    // Known first, unknown second.
    for obligation in [&arithmetic, &application] {
        let log = RefCell::new(Vec::new());
        let model = |name: &str, _args: &[Value]| -> Option<Value> {
            log.borrow_mut().push(name.to_string());
            match name {
                "first" => Some(Value::Int(1)),
                _ => None,
            }
        };
        assert_eq!(
            law_holds(obligation, &no_domains(), &model),
            Err(UNEVALUABLE_CONCLUSION.to_string())
        );
        assert_eq!(log_names(&log), vec!["first", "second"]);
    }

    // Unknown first, known second.
    for obligation in [&arithmetic, &application] {
        let log = RefCell::new(Vec::new());
        let model = |name: &str, _args: &[Value]| -> Option<Value> {
            log.borrow_mut().push(name.to_string());
            match name {
                "second" => Some(Value::Int(2)),
                _ => None,
            }
        };
        assert_eq!(
            law_holds(obligation, &no_domains(), &model),
            Err(UNEVALUABLE_CONCLUSION.to_string())
        );
        assert_eq!(log_names(&log), vec!["first", "second"]);
    }

    // Three-argument application: known first, unknown middle, known third.
    let known_third_log = RefCell::new(Vec::new());
    let known_third_model = |name: &str, _args: &[Value]| -> Option<Value> {
        known_third_log.borrow_mut().push(name.to_string());
        match name {
            "a" | "c" => Some(Value::Int(0)),
            _ => None,
        }
    };
    assert_eq!(
        law_holds(&three_argument, &no_domains(), &known_third_model),
        Err(UNEVALUABLE_CONCLUSION.to_string())
    );
    assert_eq!(log_names(&known_third_log), vec!["a", "b", "c"]);

    // Three-argument application: known first, unknown middle, error third.
    let error_third_log = RefCell::new(Vec::new());
    let error_third_model = |name: &str, _args: &[Value]| -> Option<Value> {
        error_third_log.borrow_mut().push(name.to_string());
        match name {
            "a" => Some(Value::Int(0)),
            "b" => None,
            "c" => Some(Value::Bool(false)),
            _ => None,
        }
    };
    assert_eq!(
        law_holds(&three_argument, &no_domains(), &error_third_model),
        Err("sort mismatch in interpretation of `c`: expected Int, found Bool".to_string())
    );
    assert_eq!(log_names(&error_third_log), vec!["a", "b", "c"]);

    // All-known control: the parent is called only after every argument.
    let all_known_log = RefCell::new(Vec::new());
    let all_known_model = |name: &str, _args: &[Value]| -> Option<Value> {
        all_known_log.borrow_mut().push(name.to_string());
        Some(Value::Int(0))
    };
    assert_eq!(
        law_holds(&three_argument, &no_domains(), &all_known_model),
        Ok(true)
    );
    assert_eq!(log_names(&all_known_log), vec!["a", "b", "c", "g"]);
}
