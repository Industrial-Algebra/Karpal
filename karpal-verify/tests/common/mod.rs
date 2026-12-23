// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Strict reference evaluator for obligation semantics.
//!
//! The evaluator never short-circuits around an unknown operand: every child
//! of a boolean connective is evaluated before the connective is applied and
//! any unevaluable child makes the whole term unevaluable. Built-in comparison
//! predicates `le`, `lt`, `ge` and `gt` apply only when the name is undeclared
//! or declared with exactly the predicate signature `Int x Int -> Bool`; a
//! declaration with any other signature is an ordinary interpreted symbol.
//! Every interpretation result is checked against its declared return sort and
//! every argument against its parameter sort; a mismatch is a sort error.
//! `law_holds` rejects vacuous laws: an empty quantified domain and an
//! assignment set with no model satisfying the assumptions are errors, never
//! passes.

#![allow(dead_code)]

#[cfg(any(feature = "std", feature = "alloc"))]
use std::collections::BTreeMap;

#[cfg(any(feature = "std", feature = "alloc"))]
use karpal_verify::{ArithOp, Declaration, Obligation, Sort, SymbolDeclaration, Term};

#[cfg(any(feature = "std", feature = "alloc"))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Bool(bool),
    Int(i64),
}

#[cfg(any(feature = "std", feature = "alloc"))]
pub type Uninterpreted<'a> = dyn Fn(&str, &[Value]) -> Option<Value> + 'a;

#[cfg(any(feature = "std", feature = "alloc"))]
fn sort_name(sort: &Sort) -> String {
    match sort {
        Sort::Bool => "Bool".to_string(),
        Sort::Int => "Int".to_string(),
        Sort::Real => "Real".to_string(),
        Sort::Named(name) => format!("Named({name})"),
    }
}

#[cfg(any(feature = "std", feature = "alloc"))]
fn value_sort_name(value: &Value) -> &'static str {
    match value {
        Value::Bool(_) => "Bool",
        Value::Int(_) => "Int",
    }
}

#[cfg(any(feature = "std", feature = "alloc"))]
fn sort_accepts(sort: &Sort, value: &Value) -> bool {
    matches!(
        (sort, value),
        (Sort::Bool, Value::Bool(_))
            | (Sort::Int, Value::Int(_))
            | (Sort::Real, Value::Int(_))
            | (Sort::Named(_), _)
    )
}

#[cfg(any(feature = "std", feature = "alloc"))]
fn require_sort(value: &Value, sort: &Sort, context: &str) -> Result<(), String> {
    if sort_accepts(sort, value) {
        Ok(())
    } else {
        Err(format!(
            "sort mismatch in {context}: expected {}, found {}",
            sort_name(sort),
            value_sort_name(value)
        ))
    }
}

#[cfg(any(feature = "std", feature = "alloc"))]
fn builtin_comparison(function: &str, values: &[Value]) -> Option<Result<bool, String>> {
    if !is_comparison_name(function) {
        return None;
    }
    match values {
        [Value::Int(a), Value::Int(b)] => Some(Ok(match function {
            "le" => a <= b,
            "lt" => a < b,
            "ge" => a >= b,
            "gt" => a > b,
            _ => unreachable!(),
        })),
        _ => Some(Err(format!(
            "sort mismatch in comparison `{function}`: expected two Int arguments, found {} value(s) {}",
            values.len(),
            values
                .iter()
                .map(value_sort_name)
                .collect::<Vec<_>>()
                .join(", ")
        ))),
    }
}

#[cfg(any(feature = "std", feature = "alloc"))]
fn is_comparison_name(function: &str) -> bool {
    matches!(function, "le" | "lt" | "ge" | "gt")
}

#[cfg(any(feature = "std", feature = "alloc"))]
fn has_predicate_signature(symbol: &SymbolDeclaration) -> bool {
    matches!(symbol.result, Sort::Bool)
        && symbol.parameters.len() == 2
        && symbol
            .parameters
            .iter()
            .all(|parameter| parameter.sort == Sort::Int)
}

#[cfg(any(feature = "std", feature = "alloc"))]
fn declared_symbol<'a>(decls: &'a [Declaration], function: &str) -> Option<&'a SymbolDeclaration> {
    decls.iter().find_map(|declaration| match declaration {
        Declaration::Symbol(symbol) if symbol.name == function => Some(symbol),
        _ => None,
    })
}

#[cfg(any(feature = "std", feature = "alloc"))]
fn declared_variable_sort<'a>(decls: &'a [Declaration], name: &str) -> Option<&'a Sort> {
    decls.iter().find_map(|declaration| match declaration {
        Declaration::Variable {
            name: declared,
            sort,
        } if declared == name => Some(sort),
        _ => None,
    })
}

#[cfg(any(feature = "std", feature = "alloc"))]
fn eval_connective(
    terms: &[Term],
    is_and: bool,
    env: &BTreeMap<String, Value>,
    decls: &[Declaration],
    uninterpreted: &Uninterpreted<'_>,
) -> Result<Option<Value>, String> {
    let mut evaluated = Vec::with_capacity(terms.len());
    for item in terms {
        evaluated.push(eval_term_checked(item, env, decls, uninterpreted));
    }
    let mut bools = Vec::with_capacity(evaluated.len());
    let mut unknown = false;
    for result in evaluated {
        match result? {
            Some(Value::Bool(value)) => bools.push(value),
            Some(other) => {
                return Err(format!(
                    "sort mismatch in boolean connective: expected Bool, found {}",
                    value_sort_name(&other)
                ));
            }
            None => unknown = true,
        }
    }
    if unknown {
        return Ok(None);
    }
    let result = if is_and {
        bools.into_iter().all(|value| value)
    } else {
        bools.into_iter().any(|value| value)
    };
    Ok(Some(Value::Bool(result)))
}

#[cfg(any(feature = "std", feature = "alloc"))]
fn eval_term_checked(
    term: &Term,
    env: &BTreeMap<String, Value>,
    decls: &[Declaration],
    uninterpreted: &Uninterpreted<'_>,
) -> Result<Option<Value>, String> {
    match term {
        Term::Var(name) => {
            let Some(value) = env.get(name).cloned() else {
                return Ok(None);
            };
            if let Some(sort) = declared_variable_sort(decls, name) {
                require_sort(&value, sort, &format!("variable `{name}`"))?;
            }
            Ok(Some(value))
        }
        Term::Bool(value) => Ok(Some(Value::Bool(*value))),
        Term::Int(value) => Ok(Some(Value::Int(*value))),
        Term::App { function, args } => {
            let mut evaluated = Vec::with_capacity(args.len());
            for arg in args {
                evaluated.push(eval_term_checked(arg, env, decls, uninterpreted));
            }
            let mut values = Vec::with_capacity(evaluated.len());
            let mut unknown = false;
            for result in evaluated {
                match result? {
                    Some(value) => values.push(value),
                    None => unknown = true,
                }
            }
            if unknown {
                return Ok(None);
            }
            if let Some(symbol) = declared_symbol(decls, function) {
                if values.len() != symbol.parameters.len() {
                    return Err(format!(
                        "sort mismatch in `{function}`: expected {} arguments, found {}",
                        symbol.parameters.len(),
                        values.len()
                    ));
                }
                for (parameter, value) in symbol.parameters.iter().zip(&values) {
                    require_sort(
                        value,
                        &parameter.sort,
                        &format!("argument `{}` of `{function}`", parameter.name),
                    )?;
                }
                if let Some(body) = &symbol.body {
                    let mut local = env.clone();
                    for (parameter, value) in symbol.parameters.iter().zip(&values) {
                        local.insert(parameter.name.clone(), value.clone());
                    }
                    let Some(result) = eval_term_checked(body, &local, decls, uninterpreted)?
                    else {
                        return Ok(None);
                    };
                    require_sort(
                        &result,
                        &symbol.result,
                        &format!("definition of `{function}`"),
                    )?;
                    return Ok(Some(result));
                }
                if is_comparison_name(function) && has_predicate_signature(symbol) {
                    let result = match builtin_comparison(function, &values) {
                        Some(Ok(result)) => result,
                        Some(Err(error)) => return Err(error),
                        None => unreachable!("comparison name checked above"),
                    };
                    return Ok(Some(Value::Bool(result)));
                }
                let Some(value) = uninterpreted(function, &values) else {
                    return Ok(None);
                };
                require_sort(
                    &value,
                    &symbol.result,
                    &format!("interpretation of `{function}`"),
                )?;
                return Ok(Some(value));
            }
            if is_comparison_name(function) {
                if values.len() != 2 {
                    return Err(format!(
                        "sort mismatch in comparison `{function}`: expected two Int arguments, found {}",
                        values.len()
                    ));
                }
                for value in &values {
                    require_sort(value, &Sort::Int, &format!("argument of `{function}`"))?;
                }
                let result = match builtin_comparison(function, &values) {
                    Some(Ok(result)) => result,
                    Some(Err(error)) => return Err(error),
                    None => unreachable!("comparison name checked above"),
                };
                return Ok(Some(Value::Bool(result)));
            }
            let Some(value) = uninterpreted(function, &values) else {
                return Ok(None);
            };
            Ok(Some(value))
        }
        Term::Arith { op, args } => {
            let mut evaluated = Vec::with_capacity(args.len());
            for arg in args {
                evaluated.push(eval_term_checked(arg, env, decls, uninterpreted));
            }
            let mut values = Vec::with_capacity(evaluated.len());
            let mut unknown = false;
            for result in evaluated {
                match result? {
                    Some(value) => values.push(value),
                    None => unknown = true,
                }
            }
            if unknown {
                return Ok(None);
            }
            let mut ints = Vec::with_capacity(values.len());
            for value in &values {
                match value {
                    Value::Int(value) => ints.push(*value),
                    Value::Bool(_) => {
                        return Err(format!(
                            "sort mismatch in arithmetic `{op:?}`: expected Int, found Bool"
                        ));
                    }
                }
            }
            match (op, ints.as_slice()) {
                (ArithOp::Add, [a, b]) => Ok(a.checked_add(*b).map(Value::Int)),
                (ArithOp::Sub, [a, b]) => Ok(a.checked_sub(*b).map(Value::Int)),
                (ArithOp::Mul, [a, b]) => Ok(a.checked_mul(*b).map(Value::Int)),
                (ArithOp::Neg, [a]) => Ok(a.checked_neg().map(Value::Int)),
                _ => Ok(None),
            }
        }
        Term::Eq(left, right) => {
            let left = eval_term_checked(left, env, decls, uninterpreted)?;
            let right = eval_term_checked(right, env, decls, uninterpreted)?;
            match (left, right) {
                (Some(left), Some(right)) => {
                    if matches!(
                        (&left, &right),
                        (Value::Bool(_), Value::Int(_)) | (Value::Int(_), Value::Bool(_))
                    ) {
                        return Err(format!(
                            "sort mismatch in equality: {} vs {}",
                            value_sort_name(&left),
                            value_sort_name(&right)
                        ));
                    }
                    Ok(Some(Value::Bool(left == right)))
                }
                _ => Ok(None),
            }
        }
        Term::And(terms) => eval_connective(terms, true, env, decls, uninterpreted),
        Term::Or(terms) => eval_connective(terms, false, env, decls, uninterpreted),
        Term::Not(inner) => match eval_term_checked(inner, env, decls, uninterpreted)? {
            Some(Value::Bool(value)) => Ok(Some(Value::Bool(!value))),
            Some(other) => Err(format!(
                "sort mismatch in negation: expected Bool, found {}",
                value_sort_name(&other)
            )),
            None => Ok(None),
        },
        Term::Implies(lhs, rhs) => {
            let left = eval_term_checked(lhs, env, decls, uninterpreted)?;
            let right = eval_term_checked(rhs, env, decls, uninterpreted)?;
            match (left, right) {
                (Some(Value::Bool(left)), Some(Value::Bool(right))) => {
                    Ok(Some(Value::Bool(!left || right)))
                }
                (Some(other), Some(Value::Bool(_))) | (Some(Value::Bool(_)), Some(other)) => {
                    Err(format!(
                        "sort mismatch in implication: expected Bool, found {}",
                        value_sort_name(&other)
                    ))
                }
                _ => Ok(None),
            }
        }
    }
}

#[cfg(any(feature = "std", feature = "alloc"))]
pub fn eval_term(
    term: &Term,
    env: &BTreeMap<String, Value>,
    decls: &[Declaration],
    uninterpreted: &Uninterpreted<'_>,
) -> Option<Value> {
    eval_term_checked(term, env, decls, uninterpreted)
        .ok()
        .flatten()
}

#[cfg(any(feature = "std", feature = "alloc"))]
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

#[derive(Default)]
#[cfg(any(feature = "std", feature = "alloc"))]
struct Tally {
    model_points: usize,
    skipped: usize,
}

/// True iff for every assignment of the declared variables to values from
/// `domains[sort]` where all assumptions are `Some(true)`, the conclusion is
/// `Some(true)`. `Err` carries the first violating assignment, an unevaluable
/// subterm, an ill-sorted value, an empty quantified domain, or a vacuous
/// assumption set.
#[cfg(any(feature = "std", feature = "alloc"))]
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
    let mut tally = Tally::default();
    check_assignments(
        obligation,
        domains,
        uninterpreted,
        &variables,
        0,
        &mut env,
        &mut tally,
    )?;
    if tally.model_points == 0 {
        return Err(format!(
            "no assignment satisfies the assumptions (vacuous; {} assignment(s) skipped)",
            tally.skipped
        ));
    }
    Ok(true)
}

#[cfg(any(feature = "std", feature = "alloc"))]
fn check_assignments(
    obligation: &Obligation,
    domains: &BTreeMap<Sort, Vec<Value>>,
    uninterpreted: &Uninterpreted<'_>,
    variables: &[(String, Sort)],
    index: usize,
    env: &mut BTreeMap<String, Value>,
    tally: &mut Tally,
) -> Result<(), String> {
    if index == variables.len() {
        let mut assumption_false = false;
        for assumption in &obligation.assumptions {
            match eval_term_checked(assumption, env, &obligation.declarations, uninterpreted)? {
                Some(Value::Bool(true)) => {}
                Some(Value::Bool(false)) => assumption_false = true,
                Some(other) => {
                    return Err(format!(
                        "sort mismatch in assumption {}: expected Bool, found {}",
                        format_term(assumption),
                        value_sort_name(&other)
                    ));
                }
                None => {
                    return Err(format!(
                        "unevaluable assumption {} under {:?}",
                        format_term(assumption),
                        env
                    ));
                }
            }
        }
        if assumption_false {
            tally.skipped += 1;
            return Ok(());
        }
        tally.model_points += 1;
        match eval_term_checked(
            &obligation.conclusion,
            env,
            &obligation.declarations,
            uninterpreted,
        )? {
            Some(Value::Bool(true)) => Ok(()),
            Some(Value::Bool(false)) => Err(format!(
                "assignment {:?} violates conclusion (evaluates to {:?})",
                env,
                Some(Value::Bool(false))
            )),
            Some(other) => Err(format!(
                "sort mismatch in conclusion: expected Bool, found {}",
                value_sort_name(&other)
            )),
            None => Err(format!(
                "assignment {:?} unevaluable conclusion (evaluates to {:?})",
                env,
                Option::<Value>::None
            )),
        }
    } else {
        let (name, sort) = &variables[index];
        let domain = domains
            .get(sort)
            .ok_or_else(|| format!("missing domain for sort {sort:?}"))?;
        if domain.is_empty() {
            return Err(format!("empty domain for sort {sort:?}"));
        }
        for value in domain {
            require_sort(value, sort, &format!("assignment to variable `{name}`"))?;
            env.insert(name.clone(), value.clone());
            check_assignments(
                obligation,
                domains,
                uninterpreted,
                variables,
                index + 1,
                env,
                tally,
            )?;
        }
        env.remove(name);
        Ok(())
    }
}

// ── Kani shim helper (U18) ──────────────────────────────────────────────
//
// Copied from the reviewer's `probe.sh` shim: it replaces `#[kani::proof]`
// and supplies the `kani::any`/`kani::assert` plumbing so generated Kani
// harnesses can be compiled and run by plain `rustc`.
pub mod kani_shim {
    use std::{
        fs,
        path::PathBuf,
        process::Command,
        sync::atomic::{AtomicUsize, Ordering},
    };

    const SHIM: &str = "mod kani { pub fn any<T: Default>() -> T { T::default() } pub fn assert(x: bool, _: &str) { assert!(x); } }\n";

    fn artifact_paths(label: &str) -> (super::fixture::OwnedFixtureDir, PathBuf, PathBuf) {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let dir = super::fixture::claim_unique("kani-shim", |attempt| {
            std::env::temp_dir().join(format!("karpal_kani_{}_{}_{}-{attempt}", pid, label, id))
        });
        let stem = format!("karpal_kani_{}_{}_{}", std::process::id(), label, id);
        let source_path = dir.join(format!("{stem}.rs"));
        let binary_path = dir.join(format!("{stem}.bin"));
        (dir, source_path, binary_path)
    }

    fn build(
        source: &str,
        harness_name: &str,
        label: &str,
    ) -> Result<(super::fixture::OwnedFixtureDir, PathBuf, PathBuf), String> {
        let (dir, source_path, binary_path) = artifact_paths(label);
        let body = source.replace("#[kani::proof]", "");
        let complete = format!("{SHIM}{body}\nfn main() {{ {harness_name}(); }}\n");
        fs::write(&source_path, complete)
            .map_err(|error| format!("write {}: {error}", source_path.display()))?;
        let output = Command::new("rustc")
            .args(["--edition", "2021"])
            .arg(&source_path)
            .arg("-o")
            .arg(&binary_path)
            .output()
            .map_err(|error| format!("spawn rustc: {error}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
            return Err(format!(
                "rustc failed for {}:\n{stderr}",
                source_path.display()
            ));
        }
        Ok((dir, source_path, binary_path))
    }

    pub fn compile(source: &str, harness_name: &str, label: &str) -> Result<(), String> {
        let (_dir, _source_path, _binary_path) = build(source, harness_name, label)?;
        Ok(())
    }

    pub fn compile_and_run(source: &str, harness_name: &str, label: &str) -> Result<(), String> {
        let (_dir, _source_path, binary_path) = build(source, harness_name, label)?;
        let output = Command::new(&binary_path)
            .output()
            .map_err(|error| format!("run {}: {error}", binary_path.display()))?;
        if !output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!(
                "harness exited {}: stdout={stdout:?} stderr={stderr:?}",
                output.status
            ));
        }
        Ok(())
    }
}

#[path = "fixture.rs"]
pub mod fixture;

#[cfg(feature = "std")]
#[path = "execution.rs"]
pub mod execution;

#[cfg(feature = "std")]
#[path = "sh/mod.rs"]
pub mod sh;
