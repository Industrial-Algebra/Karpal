// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#[cfg(not(feature = "std"))]
use alloc::{
    collections::{BTreeMap, BTreeSet},
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};
#[cfg(feature = "std")]
use std::{
    collections::{BTreeMap, BTreeSet},
    format,
    string::String,
    vec,
    vec::Vec,
};

use crate::{
    Obligation, ObligationBundle, ObligationError, Term,
    obligation::{ArithOp, Declaration},
};

/// Generated Kani proof harness for one obligation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KaniHarness {
    pub obligation_name: String,
    pub harness_name: String,
    pub source: String,
}

/// Marker type for the Kani backend.
pub struct Kani;

/// Export one backend-agnostic obligation as a Kani proof harness.
pub fn export_kani_harness(obligation: &Obligation) -> Result<KaniHarness, ObligationError> {
    obligation.validate()?;
    build_kani_harness(obligation)
}

fn build_kani_harness(obligation: &Obligation) -> Result<KaniHarness, ObligationError> {
    let harness_name = sanitize_ident(&obligation.name);
    let source = render_kani_harness(&harness_name, obligation)?;
    Ok(KaniHarness {
        obligation_name: obligation.name.clone(),
        harness_name,
        source,
    })
}

/// Export every obligation in a bundle as a separate Kani proof harness.
pub fn export_kani_bundle(bundle: &ObligationBundle) -> Vec<KaniHarness> {
    bundle
        .validate()
        .expect("export_kani_bundle: invalid obligation bundle");
    bundle
        .obligations()
        .iter()
        .map(|obligation| {
            build_kani_harness(obligation).expect("validated obligation should render")
        })
        .collect()
}

struct KaniNames {
    definitions: BTreeMap<String, String>,
}

impl KaniNames {
    fn new(harness_name: &str, obligation: &Obligation) -> Self {
        let mut definitions = BTreeMap::new();
        let mut used: BTreeSet<String> = BTreeSet::new();
        for symbol in obligation.symbols() {
            if symbol.body.is_none() {
                continue;
            }
            let base = if symbol.parameters.is_empty() {
                sanitize_ident(&symbol.name)
            } else {
                format!("{}__{}", harness_name, sanitize_ident(&symbol.name))
            };
            let mut chosen = base.clone();
            let mut suffix = 1usize;
            while !used.insert(chosen.clone()) {
                chosen = format!("{base}_{suffix}");
                suffix += 1;
            }
            definitions.insert(symbol.name.clone(), chosen);
        }
        Self { definitions }
    }

    fn resolve(&self, name: &str) -> String {
        self.definitions
            .get(name)
            .cloned()
            .unwrap_or_else(|| sanitize_ident(name))
    }
}

fn render_kani_harness(
    harness_name: &str,
    obligation: &Obligation,
) -> Result<String, ObligationError> {
    let names = KaniNames::new(harness_name, obligation);
    let ordered = obligation.definitions_in_order()?;
    let mut source = String::new();

    for symbol in &ordered {
        if symbol.parameters.is_empty() {
            continue;
        }
        let Some(body) = &symbol.body else {
            continue;
        };
        let name = names.resolve(&symbol.name);
        let params = symbol
            .parameters
            .iter()
            .map(|parameter| format!("{}: i64", sanitize_ident(&parameter.name)))
            .collect::<Vec<_>>()
            .join(", ");
        source.push_str(&format!(
            "fn {name}({params}) -> i64 {{\n    {}\n}}\n\n",
            render_kani_term(body, &names)?
        ));
    }

    source.push_str("#[kani::proof]\n");
    source.push_str(&format!("fn {harness_name}() {{\n"));
    for declaration in &obligation.declarations {
        if let Declaration::Symbol(symbol) = declaration
            && symbol.body.is_none()
        {
            let name = sanitize_ident(&symbol.name);
            source.push_str(&format!(
                "    let {name} = panic!(\"Karpal: symbol `{}` has no definition; a Kani harness needs one\");\n",
                symbol.name
            ));
        }
    }
    for symbol in &ordered {
        if !symbol.parameters.is_empty() {
            continue;
        }
        let Some(body) = &symbol.body else {
            continue;
        };
        let name = names.resolve(&symbol.name);
        let initializer = match body {
            Term::Int(value) => value.to_string(),
            other => render_kani_term(other, &names)?,
        };
        source.push_str(&format!("    let {name}: i64 = {initializer};\n"));
    }
    for declaration in &obligation.declarations {
        if let Declaration::Variable { name, .. } = declaration {
            source.push_str(&format!(
                "    let {} = kani::any();\n",
                sanitize_ident(name)
            ));
        }
    }
    source.push_str("    // Kani backend skeleton generated from Karpal obligation IR.\n");
    source.push_str(&format!("    // property: {}\n", obligation.property));
    source.push_str(&format!(
        "    kani::assert({}, \"{}\");\n",
        render_kani_term(&obligation.conclusion, &names)?,
        obligation.name
    ));
    source.push_str("}\n");
    Ok(source)
}

enum KaniAction<'a> {
    Term(&'a Term),
    Static(&'static str),
    Owned(String),
}

fn arity_error(op: ArithOp, found: usize) -> ObligationError {
    let (symbol, expected) = match op {
        ArithOp::Neg => ("neg", 1),
        ArithOp::Add => ("+", 2),
        ArithOp::Sub => ("-", 2),
        ArithOp::Mul => ("*", 2),
    };
    ObligationError::ArityMismatch {
        symbol: symbol.to_string(),
        expected,
        found,
    }
}

fn render_kani_term(term: &Term, names: &KaniNames) -> Result<String, ObligationError> {
    let mut out = String::new();
    let mut stack: Vec<KaniAction<'_>> = vec![KaniAction::Term(term)];
    while let Some(action) = stack.pop() {
        match action {
            KaniAction::Static(text) => out.push_str(text),
            KaniAction::Owned(text) => out.push_str(&text),
            KaniAction::Term(current) => match current {
                Term::Var(name) => out.push_str(&sanitize_ident(name)),
                Term::Bool(true) => out.push_str("true"),
                Term::Bool(false) => out.push_str("false"),
                Term::Int(value) => out.push_str(&format!("({value}i64)")),
                Term::App { function, args } => {
                    let resolved = names.resolve(function);
                    if args.is_empty() {
                        out.push_str(&resolved);
                    } else {
                        stack.push(KaniAction::Static(")"));
                        for (index, arg) in args.iter().enumerate().rev() {
                            stack.push(KaniAction::Term(arg));
                            if index > 0 {
                                stack.push(KaniAction::Static(", "));
                            }
                        }
                        stack.push(KaniAction::Owned(format!("{resolved}(")));
                    }
                }
                Term::Arith { op, args } => match (op, args.as_slice()) {
                    (ArithOp::Add, [left, right]) => {
                        stack.push(KaniAction::Static(
                            ").expect(\"karpal-verify: integer overflow — the statement is unevaluable\"))",
                        ));
                        stack.push(KaniAction::Term(right));
                        stack.push(KaniAction::Static(".checked_add("));
                        stack.push(KaniAction::Term(left));
                        stack.push(KaniAction::Static("("));
                    }
                    (ArithOp::Sub, [left, right]) => {
                        stack.push(KaniAction::Static(
                            ").expect(\"karpal-verify: integer overflow — the statement is unevaluable\"))",
                        ));
                        stack.push(KaniAction::Term(right));
                        stack.push(KaniAction::Static(".checked_sub("));
                        stack.push(KaniAction::Term(left));
                        stack.push(KaniAction::Static("("));
                    }
                    (ArithOp::Mul, [left, right]) => {
                        stack.push(KaniAction::Static(
                            ").expect(\"karpal-verify: integer overflow — the statement is unevaluable\"))",
                        ));
                        stack.push(KaniAction::Term(right));
                        stack.push(KaniAction::Static(".checked_mul("));
                        stack.push(KaniAction::Term(left));
                        stack.push(KaniAction::Static("("));
                    }
                    (ArithOp::Neg, [inner]) => {
                        stack.push(KaniAction::Static(
                            ".checked_neg().expect(\"karpal-verify: integer overflow — the statement is unevaluable\"))",
                        ));
                        stack.push(KaniAction::Term(inner));
                        stack.push(KaniAction::Static("("));
                    }
                    (op, args) => return Err(arity_error(*op, args.len())),
                },
                Term::Eq(left, right) => {
                    stack.push(KaniAction::Term(right));
                    stack.push(KaniAction::Static(" == "));
                    stack.push(KaniAction::Term(left));
                }
                Term::And(terms) => {
                    if terms.is_empty() {
                        continue;
                    }
                    for (index, item) in terms.iter().enumerate().rev() {
                        stack.push(KaniAction::Static(")"));
                        stack.push(KaniAction::Term(item));
                        stack.push(KaniAction::Static("("));
                        if index > 0 {
                            stack.push(KaniAction::Static(" && "));
                        }
                    }
                }
                Term::Or(terms) => {
                    if terms.is_empty() {
                        continue;
                    }
                    for (index, item) in terms.iter().enumerate().rev() {
                        stack.push(KaniAction::Static(")"));
                        stack.push(KaniAction::Term(item));
                        stack.push(KaniAction::Static("("));
                        if index > 0 {
                            stack.push(KaniAction::Static(" || "));
                        }
                    }
                }
                Term::Not(inner) => {
                    stack.push(KaniAction::Static(")"));
                    stack.push(KaniAction::Term(inner));
                    stack.push(KaniAction::Static("!("));
                }
                Term::Implies(lhs, rhs) => {
                    stack.push(KaniAction::Static(")"));
                    stack.push(KaniAction::Term(rhs));
                    stack.push(KaniAction::Static(") || ("));
                    stack.push(KaniAction::Term(lhs));
                    stack.push(KaniAction::Static("!("));
                }
            },
        }
    }
    Ok(out)
}

fn sanitize_ident(input: &str) -> String {
    let mut out = String::new();
    for ch in input.chars() {
        out.push(if ch.is_ascii_alphanumeric() || ch == '_' {
            ch
        } else {
            '_'
        });
    }
    if out.is_empty() {
        out.push('_');
    }
    if out.chars().next().is_some_and(|ch| ch.is_ascii_digit()) {
        out.insert(0, '_');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AlgebraicSignature, Obligation, ObligationBundle, Origin, Sort};

    #[test]
    fn kani_backend_renders_harness_for_associativity_obligation() {
        let obligation = Obligation::associativity(
            "sum_assoc",
            Origin::new("karpal-core", "Sum<i32>"),
            Sort::Int,
            "combine",
        );

        let harness = export_kani_harness(&obligation).expect("valid obligation should export");

        assert!(harness.source.contains("#[kani::proof]"));
        assert!(harness.source.contains("fn sum_assoc"));
        assert!(harness.source.contains("kani::any"));
        assert!(harness.source.contains("kani::assert"));
        assert_eq!(harness.obligation_name, "sum_assoc");
        assert_eq!(harness.harness_name, "sum_assoc");
    }

    #[test]
    fn kani_backend_exports_one_harness_per_bundle_obligation() {
        let signature = AlgebraicSignature::monoid(Sort::Int, "combine", "empty");
        let bundle =
            ObligationBundle::monoid_in("sum", Origin::new("karpal-core", "Sum<i32>"), &signature)
                .expect("roles should resolve");

        let harnesses = export_kani_bundle(&bundle);

        assert_eq!(harnesses.len(), bundle.obligations().len());
        assert_eq!(harnesses[0].obligation_name, bundle.obligations()[0].name);
    }

    #[test]
    fn kani_backend_sanitizes_invalid_harness_names() {
        let obligation = Obligation::associativity(
            "12 sum-assoc",
            Origin::new("karpal-core", "Sum<i32>"),
            Sort::Int,
            "combine",
        );

        let harness = export_kani_harness(&obligation).expect("valid obligation should export");

        assert_eq!(harness.harness_name, "_12_sum_assoc");
        assert!(harness.source.contains("fn _12_sum_assoc"));
    }
}
