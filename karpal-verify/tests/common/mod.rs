// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Strict reference evaluator for obligation semantics.
//!
//! The evaluator never short-circuits around an unknown operand: every child
//! of a boolean connective is evaluated before the connective is applied and
//! any unevaluable child makes the whole term unevaluable. The comparison
//! predicates `le`, `lt`, `ge` and `gt` are interpreted over integer
//! literals/values whatever a per-test interpretation says. `law_holds`
//! rejects vacuous laws: an empty quantified domain and an assignment set
//! with no model satisfying the assumptions are errors, never passes.

#![allow(dead_code)]

use std::collections::BTreeMap;

use karpal_verify::{ArithOp, Declaration, Obligation, Sort, Term};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Bool(bool),
    Int(i64),
}

pub type Uninterpreted<'a> = dyn Fn(&str, &[Value]) -> Option<Value> + 'a;

fn comparison(function: &str, values: &[Value]) -> Option<Result<bool, ()>> {
    if !matches!(function, "le" | "lt" | "ge" | "gt") {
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
        _ => Some(Err(())),
    }
}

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
            if let Some(result) = comparison(function, &values) {
                return result.ok().map(Value::Bool);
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
            let left = eval_term(left, env, decls, uninterpreted);
            let right = eval_term(right, env, decls, uninterpreted);
            match (left, right) {
                (Some(left), Some(right)) => Some(Value::Bool(left == right)),
                _ => None,
            }
        }
        Term::And(terms) => {
            let values = terms
                .iter()
                .map(|item| eval_term(item, env, decls, uninterpreted))
                .collect::<Vec<_>>();
            if values.iter().any(Option::is_none) {
                return None;
            }
            let mut result = true;
            for value in values {
                match value {
                    Some(Value::Bool(value)) => result &= value,
                    _ => return None,
                }
            }
            Some(Value::Bool(result))
        }
        Term::Or(terms) => {
            let values = terms
                .iter()
                .map(|item| eval_term(item, env, decls, uninterpreted))
                .collect::<Vec<_>>();
            if values.iter().any(Option::is_none) {
                return None;
            }
            let mut result = false;
            for value in values {
                match value {
                    Some(Value::Bool(value)) => result |= value,
                    _ => return None,
                }
            }
            Some(Value::Bool(result))
        }
        Term::Not(inner) => match eval_term(inner, env, decls, uninterpreted) {
            Some(Value::Bool(value)) => Some(Value::Bool(!value)),
            _ => None,
        },
        Term::Implies(lhs, rhs) => {
            let left = eval_term(lhs, env, decls, uninterpreted);
            let right = eval_term(rhs, env, decls, uninterpreted);
            match (left, right) {
                (Some(Value::Bool(left)), Some(Value::Bool(right))) => {
                    Some(Value::Bool(!left || right))
                }
                _ => None,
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

#[derive(Default)]
struct Tally {
    model_points: usize,
    skipped: usize,
}

/// True iff for every assignment of the declared variables to values from
/// `domains[sort]` where all assumptions are `Some(true)`, the conclusion is
/// `Some(true)`. `Err` carries the first violating assignment, an unevaluable
/// subterm, an empty quantified domain, or a vacuous assumption set.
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
            match eval_term(assumption, env, &obligation.declarations, uninterpreted) {
                Some(Value::Bool(true)) => {}
                Some(Value::Bool(false)) => assumption_false = true,
                _ => {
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
        match eval_term(
            &obligation.conclusion,
            env,
            &obligation.declarations,
            uninterpreted,
        ) {
            Some(Value::Bool(true)) => Ok(()),
            Some(Value::Bool(false)) => Err(format!(
                "assignment {:?} violates conclusion (evaluates to {:?})",
                env,
                Some(Value::Bool(false))
            )),
            other => Err(format!(
                "assignment {:?} unevaluable conclusion (evaluates to {:?})",
                env, other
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

    fn artifact_paths(label: &str) -> (PathBuf, PathBuf) {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let stem = format!("karpal_kani_{}_{}_{}", std::process::id(), label, id);
        let dir = std::env::temp_dir();
        (
            dir.join(format!("{stem}.rs")),
            dir.join(format!("{stem}.bin")),
        )
    }

    fn build(source: &str, harness_name: &str, label: &str) -> Result<(PathBuf, PathBuf), String> {
        let (source_path, binary_path) = artifact_paths(label);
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
            let _ = fs::remove_file(&source_path);
            let _ = fs::remove_file(&binary_path);
            return Err(format!(
                "rustc failed for {}:\n{stderr}",
                source_path.display()
            ));
        }
        Ok((source_path, binary_path))
    }

    pub fn compile(source: &str, harness_name: &str, label: &str) -> Result<(), String> {
        let (source_path, binary_path) = build(source, harness_name, label)?;
        let _ = fs::remove_file(&source_path);
        let _ = fs::remove_file(&binary_path);
        Ok(())
    }

    pub fn compile_and_run(source: &str, harness_name: &str, label: &str) -> Result<(), String> {
        let (source_path, binary_path) = build(source, harness_name, label)?;
        let output = Command::new(&binary_path).output();
        let _ = fs::remove_file(&source_path);
        let _ = fs::remove_file(&binary_path);
        let output = output.map_err(|error| format!("run {}: {error}", binary_path.display()))?;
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
