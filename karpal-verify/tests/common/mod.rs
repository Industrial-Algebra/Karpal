// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![allow(dead_code)]

use std::collections::BTreeMap;

use karpal_verify::{ArithOp, Declaration, Obligation, Sort, Term};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Bool(bool),
    Int(i64),
}

pub type Uninterpreted<'a> = dyn Fn(&str, &[Value]) -> Option<Value> + 'a;

pub fn eval_term(
    term: &Term,
    env: &BTreeMap<String, Value>,
    decls: &[Declaration],
    uninterpreted: &Uninterpreted<'_>,
) -> Option<Value> {
    match term {
        Term::Var(name) => env.get(name).cloned(),
        Term::Bool(value) => Some(Value::Bool(*value)),
        Term::Int(value) => Some(Value::Int(*value)),
        Term::App { function, args } => {
            let values = args
                .iter()
                .map(|arg| eval_term(arg, env, decls, uninterpreted))
                .collect::<Option<Vec<_>>>()?;
            let defined = decls.iter().find_map(|declaration| match declaration {
                Declaration::Symbol(symbol) if symbol.name == *function => {
                    symbol.body.as_ref().map(|body| (symbol, body))
                }
                _ => None,
            });
            if let Some((symbol, body)) = defined {
                let mut local = env.clone();
                for (parameter, value) in symbol.parameters.iter().zip(&values) {
                    local.insert(parameter.name.clone(), value.clone());
                }
                return eval_term(body, &local, decls, uninterpreted);
            }
            uninterpreted(function, &values)
        }
        Term::Arith { op, args } => {
            let values = args
                .iter()
                .map(|arg| eval_term(arg, env, decls, uninterpreted))
                .collect::<Option<Vec<_>>>()?;
            let ints = values
                .iter()
                .map(|value| match value {
                    Value::Int(value) => Some(*value),
                    Value::Bool(_) => None,
                })
                .collect::<Option<Vec<_>>>()?;
            match (op, ints.as_slice()) {
                (ArithOp::Add, [a, b]) => a.checked_add(*b).map(Value::Int),
                (ArithOp::Sub, [a, b]) => a.checked_sub(*b).map(Value::Int),
                (ArithOp::Mul, [a, b]) => a.checked_mul(*b).map(Value::Int),
                (ArithOp::Neg, [a]) => a.checked_neg().map(Value::Int),
                _ => None,
            }
        }
        Term::Eq(left, right) => {
            let left = eval_term(left, env, decls, uninterpreted)?;
            let right = eval_term(right, env, decls, uninterpreted)?;
            Some(Value::Bool(left == right))
        }
        Term::And(terms) => {
            let mut unknown = false;
            for item in terms {
                match eval_term(item, env, decls, uninterpreted) {
                    Some(Value::Bool(false)) => return Some(Value::Bool(false)),
                    Some(Value::Bool(true)) => {}
                    Some(_) => return None,
                    None => unknown = true,
                }
            }
            if unknown {
                None
            } else {
                Some(Value::Bool(true))
            }
        }
        Term::Or(terms) => {
            let mut unknown = false;
            for item in terms {
                match eval_term(item, env, decls, uninterpreted) {
                    Some(Value::Bool(true)) => return Some(Value::Bool(true)),
                    Some(Value::Bool(false)) => {}
                    Some(_) => return None,
                    None => unknown = true,
                }
            }
            if unknown {
                None
            } else {
                Some(Value::Bool(false))
            }
        }
        Term::Not(inner) => match eval_term(inner, env, decls, uninterpreted) {
            Some(Value::Bool(value)) => Some(Value::Bool(!value)),
            _ => None,
        },
        Term::Implies(lhs, rhs) => {
            let left = eval_term(lhs, env, decls, uninterpreted);
            let right = eval_term(rhs, env, decls, uninterpreted);
            match left {
                Some(Value::Bool(false)) => Some(Value::Bool(true)),
                Some(Value::Bool(true)) => match right {
                    Some(Value::Bool(value)) => Some(Value::Bool(value)),
                    _ => None,
                },
                None => match right {
                    Some(Value::Bool(true)) => Some(Value::Bool(true)),
                    _ => None,
                },
                Some(_) => None,
            }
        }
    }
}

fn format_term(term: &Term) -> String {
    match term {
        Term::Var(name) => name.clone(),
        Term::Bool(value) => value.to_string(),
        Term::Int(value) => value.to_string(),
        Term::App { function, args } => {
            if args.is_empty() {
                function.clone()
            } else {
                format!(
                    "({} {})",
                    function,
                    args.iter().map(format_term).collect::<Vec<_>>().join(" ")
                )
            }
        }
        Term::Arith { op, args } => {
            let symbol = match op {
                ArithOp::Add => "+",
                ArithOp::Sub => "-",
                ArithOp::Mul => "*",
                ArithOp::Neg => "neg",
            };
            format!(
                "({symbol} {})",
                args.iter().map(format_term).collect::<Vec<_>>().join(" ")
            )
        }
        Term::Eq(left, right) => format!("(= {} {})", format_term(left), format_term(right)),
        Term::And(terms) => format!(
            "(and {})",
            terms.iter().map(format_term).collect::<Vec<_>>().join(" ")
        ),
        Term::Or(terms) => format!(
            "(or {})",
            terms.iter().map(format_term).collect::<Vec<_>>().join(" ")
        ),
        Term::Not(inner) => format!("(not {})", format_term(inner)),
        Term::Implies(lhs, rhs) => format!("(=> {} {})", format_term(lhs), format_term(rhs)),
    }
}

/// True iff for every assignment of the declared variables to values from
/// `domains[sort]` where all assumptions are `Some(true)`, the conclusion is
/// `Some(true)`. `Err` carries the first violating assignment.
pub fn law_holds(
    obligation: &Obligation,
    domains: &BTreeMap<Sort, Vec<Value>>,
    uninterpreted: &Uninterpreted<'_>,
) -> Result<bool, String> {
    let variables: Vec<(String, Sort)> = obligation
        .variables()
        .filter_map(|declaration| match declaration {
            Declaration::Variable { name, sort } => Some((name.clone(), sort.clone())),
            Declaration::Symbol(_) => None,
        })
        .collect();
    let mut env = BTreeMap::new();
    check_assignments(obligation, domains, uninterpreted, &variables, 0, &mut env).map(|()| true)
}

fn check_assignments(
    obligation: &Obligation,
    domains: &BTreeMap<Sort, Vec<Value>>,
    uninterpreted: &Uninterpreted<'_>,
    variables: &[(String, Sort)],
    index: usize,
    env: &mut BTreeMap<String, Value>,
) -> Result<(), String> {
    if index == variables.len() {
        for assumption in &obligation.assumptions {
            match eval_term(assumption, env, &obligation.declarations, uninterpreted) {
                Some(Value::Bool(true)) => {}
                Some(Value::Bool(false)) => return Ok(()),
                _ => {
                    return Err(format!(
                        "unevaluable assumption {} under {:?}",
                        format_term(assumption),
                        env
                    ));
                }
            }
        }
        match eval_term(
            &obligation.conclusion,
            env,
            &obligation.declarations,
            uninterpreted,
        ) {
            Some(Value::Bool(true)) => Ok(()),
            other => Err(format!(
                "assignment {:?} violates conclusion (evaluates to {:?})",
                env, other
            )),
        }
    } else {
        let (name, sort) = &variables[index];
        let domain = domains
            .get(sort)
            .ok_or_else(|| format!("missing domain for sort {sort:?}"))?;
        for value in domain {
            env.insert(name.clone(), value.clone());
            check_assignments(
                obligation,
                domains,
                uninterpreted,
                variables,
                index + 1,
                env,
            )?;
        }
        env.remove(name);
        Ok(())
    }
}
