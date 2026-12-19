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
    obligation::{ArithOp, Declaration, Sort},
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

pub(crate) fn build_kani_harness(obligation: &Obligation) -> Result<KaniHarness, ObligationError> {
    ensure_supported_sorts(obligation)?;
    ensure_defined_symbols(obligation)?;
    let mut used = BTreeSet::new();
    let harness_name = allocate_ident(&guarded_ident(sanitize_ident(&obligation.name)), &mut used);
    let source = render_kani_harness(&harness_name, obligation)?;
    Ok(KaniHarness {
        obligation_name: obligation.name.clone(),
        harness_name,
        source,
    })
}

fn unsupported_export(reason: impl Into<String>) -> ObligationError {
    ObligationError::UnsupportedExport {
        backend: "kani",
        reason: reason.into(),
    }
}

fn kani_type(sort: &Sort) -> Result<&'static str, ObligationError> {
    match sort {
        Sort::Bool => Ok("bool"),
        Sort::Int => Ok("i64"),
        Sort::Real => Err(unsupported_export("sort Real has no Rust/Kani rendering")),
        Sort::Named(name) => Err(unsupported_export(format!(
            "sort `{name}` has no Rust/Kani rendering"
        ))),
    }
}

fn ensure_supported_sorts(obligation: &Obligation) -> Result<(), ObligationError> {
    for declaration in &obligation.declarations {
        match declaration {
            Declaration::Variable { name, sort } => {
                kani_type(sort).map_err(|_| {
                    unsupported_export(format!(
                        "variable `{name}` has a sort the Kani backend cannot render: {sort:?}"
                    ))
                })?;
            }
            Declaration::Symbol(symbol) => {
                kani_type(&symbol.result).map_err(|_| {
                    unsupported_export(format!(
                        "symbol `{}` has a result sort the Kani backend cannot render: {:?}",
                        symbol.name, symbol.result
                    ))
                })?;
                for parameter in &symbol.parameters {
                    kani_type(&parameter.sort).map_err(|_| {
                        unsupported_export(format!(
                            "symbol `{}` parameter `{}` has a sort the Kani backend cannot render: {:?}",
                            symbol.name, parameter.name, parameter.sort
                        ))
                    })?;
                }
            }
        }
    }
    Ok(())
}

fn ensure_defined_symbols(obligation: &Obligation) -> Result<(), ObligationError> {
    for symbol in obligation.symbols() {
        if symbol.body.is_none() {
            return Err(unsupported_export(format!(
                "symbol `{}` is opaque; a Kani harness requires a definition",
                symbol.name
            )));
        }
    }
    Ok(())
}

/// Export every obligation in a bundle as a separate Kani proof harness.
pub fn export_kani_bundle(bundle: &ObligationBundle) -> Result<Vec<KaniHarness>, ObligationError> {
    bundle.validate()?;
    bundle
        .obligations()
        .iter()
        .map(build_kani_harness)
        .collect()
}

struct KaniNames {
    definitions: BTreeMap<String, String>,
}

impl KaniNames {
    fn new(harness_name: &str, obligation: &Obligation) -> Self {
        let mut definitions = BTreeMap::new();
        let mut used: BTreeSet<String> = BTreeSet::new();
        used.insert(harness_name.to_string());
        for symbol in obligation.symbols() {
            let base = if symbol.parameters.is_empty() {
                guarded_ident(sanitize_ident(&symbol.name))
            } else {
                guarded_ident(format!(
                    "{}__{}",
                    harness_name,
                    sanitize_ident(&symbol.name)
                ))
            };
            let chosen = allocate_ident(&base, &mut used);
            definitions.insert(symbol.name.clone(), chosen);
        }
        Self { definitions }
    }

    fn resolve(&self, name: &str) -> String {
        self.definitions
            .get(name)
            .cloned()
            .unwrap_or_else(|| guarded_ident(sanitize_ident(name)))
    }

    fn reserved_value_names(&self, harness_name: &str) -> BTreeSet<String> {
        let mut reserved: BTreeSet<String> = self.definitions.values().cloned().collect();
        reserved.insert(harness_name.to_string());
        reserved
    }
}

fn allocate_ident(base: &str, used: &mut BTreeSet<String>) -> String {
    let mut chosen = base.to_string();
    let mut suffix = 1usize;
    while !used.insert(chosen.clone()) {
        chosen = format!("{base}_{suffix}");
        suffix += 1;
    }
    chosen
}

fn allocate_ident_scoped(
    base: &str,
    reserved: &BTreeSet<String>,
    local: &mut BTreeSet<String>,
) -> String {
    let mut chosen = base.to_string();
    let mut suffix = 1usize;
    while reserved.contains(&chosen) || !local.insert(chosen.clone()) {
        chosen = format!("{base}_{suffix}");
        suffix += 1;
    }
    chosen
}

fn render_parameters(
    symbol: &crate::obligation::SymbolDeclaration,
    reserved: &BTreeSet<String>,
) -> Result<(String, BTreeMap<String, String>), ObligationError> {
    let mut local = BTreeSet::new();
    let mut env = BTreeMap::new();
    let mut rendered = Vec::new();
    for parameter in &symbol.parameters {
        let ty = kani_type(&parameter.sort)?;
        let ident = allocate_ident_scoped(
            &guarded_ident(sanitize_ident(&parameter.name)),
            reserved,
            &mut local,
        );
        env.insert(parameter.name.clone(), ident.clone());
        rendered.push(format!("{ident}: {ty}"));
    }
    Ok((rendered.join(", "), env))
}

fn escape_rust_string(value: &str) -> String {
    let mut out = String::new();
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other if crate::smt::is_prohibited_text_control(other) => {
                out.push_str(&format!("\\u{{{:x}}}", other as u32));
            }
            other => out.push(other),
        }
    }
    out
}

fn sanitize_kani_comment(value: &str) -> String {
    value
        .chars()
        .map(|ch| {
            if crate::smt::is_prohibited_text_control(ch) {
                '?'
            } else {
                ch
            }
        })
        .collect()
}

fn render_kani_harness(
    harness_name: &str,
    obligation: &Obligation,
) -> Result<String, ObligationError> {
    let names = KaniNames::new(harness_name, obligation);
    let reserved_values = names.reserved_value_names(harness_name);
    let ordered = obligation.definitions_in_order()?;
    let mut source = String::new();

    for symbol in &ordered {
        let Some(body) = &symbol.body else {
            continue;
        };
        let name = names.resolve(&symbol.name);
        let (params, env) = render_parameters(symbol, &reserved_values)?;
        let result_type = kani_type(&symbol.result)?;
        source.push_str(&format!(
            "fn {name}({params}) -> {result_type} {{\n    {}\n}}\n\n",
            render_kani_term(body, &names, &env)?
        ));
    }
    let mut variable_names = BTreeMap::new();
    let mut used_variables = BTreeSet::new();
    for declaration in &obligation.declarations {
        if let Declaration::Variable { name, .. } = declaration {
            let ident = allocate_ident_scoped(
                &guarded_ident(sanitize_ident(name)),
                &reserved_values,
                &mut used_variables,
            );
            variable_names.insert(name.clone(), ident);
        }
    }

    source.push_str("#[kani::proof]\n");
    source.push_str(&format!("fn {harness_name}() {{\n"));
    for declaration in &obligation.declarations {
        if let Declaration::Variable { name, sort } = declaration {
            let ident = &variable_names[name];
            let ty = kani_type(sort)?;
            source.push_str(&format!("    let {ident}: {ty} = kani::any();\n"));
        }
    }
    source.push_str("    // Kani backend skeleton generated from Karpal obligation IR.\n");
    source.push_str(&format!(
        "    // property: {}\n",
        sanitize_kani_comment(obligation.property)
    ));
    for assumption in &obligation.assumptions {
        source.push_str(&format!(
            "    kani::assume({});\n",
            render_kani_term(assumption, &names, &variable_names)?
        ));
    }
    source.push_str(&format!(
        "    kani::assert({}, \"{}\");\n",
        render_kani_term(&obligation.conclusion, &names, &variable_names)?,
        escape_rust_string(&obligation.name)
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

fn render_kani_term(
    term: &Term,
    names: &KaniNames,
    env: &BTreeMap<String, String>,
) -> Result<String, ObligationError> {
    let mut out = String::new();
    let mut stack: Vec<KaniAction<'_>> = vec![KaniAction::Term(term)];
    while let Some(action) = stack.pop() {
        match action {
            KaniAction::Static(text) => out.push_str(text),
            KaniAction::Owned(text) => out.push_str(&text),
            KaniAction::Term(current) => match current {
                Term::Var(name) => match env.get(name) {
                    Some(ident) => out.push_str(ident),
                    None => {
                        return Err(unsupported_export(format!(
                            "term variable `{name}` is not bound in this scope"
                        )));
                    }
                },
                Term::Bool(true) => out.push_str("true"),
                Term::Bool(false) => out.push_str("false"),
                Term::Int(value) => out.push_str(&format!("({value}i64)")),
                Term::App { function, args } => {
                    let resolved = names.resolve(function);
                    if args.is_empty() {
                        out.push_str(&format!("{resolved}()"));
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
                    stack.push(KaniAction::Static("))"));
                    stack.push(KaniAction::Term(right));
                    stack.push(KaniAction::Static(") == ("));
                    stack.push(KaniAction::Term(left));
                    stack.push(KaniAction::Static("(("));
                }
                Term::And(terms) => {
                    if terms.is_empty() {
                        out.push_str("true");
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
                        out.push_str("false");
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
                    stack.push(KaniAction::Static("))"));
                    stack.push(KaniAction::Term(rhs));
                    stack.push(KaniAction::Static(")) || ("));
                    stack.push(KaniAction::Term(lhs));
                    stack.push(KaniAction::Static("((!("));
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

fn needs_identifier_guard(base: &str) -> bool {
    matches!(base, "_" | "None" | "Some" | "Ok" | "Err")
        || matches!(
            base,
            "as" | "break"
                | "const"
                | "continue"
                | "crate"
                | "else"
                | "enum"
                | "extern"
                | "false"
                | "fn"
                | "for"
                | "if"
                | "impl"
                | "in"
                | "let"
                | "loop"
                | "match"
                | "mod"
                | "move"
                | "mut"
                | "pub"
                | "ref"
                | "return"
                | "self"
                | "Self"
                | "static"
                | "struct"
                | "super"
                | "trait"
                | "true"
                | "type"
                | "unsafe"
                | "use"
                | "where"
                | "while"
                | "async"
                | "await"
                | "dyn"
                | "abstract"
                | "become"
                | "box"
                | "do"
                | "final"
                | "macro"
                | "override"
                | "priv"
                | "typeof"
                | "unsized"
                | "virtual"
                | "yield"
                | "try"
                | "gen"
        )
}

fn guarded_ident(base: String) -> String {
    if needs_identifier_guard(&base) {
        format!("karpal_{base}")
    } else {
        base
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Obligation, ObligationBundle, Origin, Parameter, Sort, SymbolDeclaration, VerificationTier,
    };
    use karpal_proof::IsAssociative;

    fn int_param(name: &str) -> Parameter {
        Parameter {
            name: name.to_string(),
            sort: Sort::Int,
        }
    }

    fn defined_associativity(name: &str) -> Obligation {
        let combine = |left: Term, right: Term| Term::app("combine", [left, right]);
        Obligation::for_property::<IsAssociative>(
            name,
            Origin::new("karpal-core", "Sum<i32>"),
            VerificationTier::External,
            Term::eq(
                combine(combine(Term::var("x"), Term::var("y")), Term::var("z")),
                combine(Term::var("x"), combine(Term::var("y"), Term::var("z"))),
            ),
        )
        .with_symbol(SymbolDeclaration::function_defined(
            "combine",
            vec![int_param("a"), int_param("b")],
            Sort::Int,
            Term::add(Term::var("a"), Term::var("b")),
        ))
        .with_variable("x", Sort::Int)
        .with_variable("y", Sort::Int)
        .with_variable("z", Sort::Int)
    }

    #[test]
    fn kani_backend_renders_harness_for_associativity_obligation() {
        let obligation = defined_associativity("sum_assoc");
        assert_eq!(obligation.validate(), Ok(()));

        let harness = export_kani_harness(&obligation).expect("defined obligation should export");

        assert!(harness.source.contains("#[kani::proof]"));
        assert!(harness.source.contains("fn sum_assoc"));
        assert!(harness.source.contains("kani::any"));
        assert!(harness.source.contains("kani::assert"));
        assert!(harness.source.contains("checked_add"));
        assert_eq!(harness.obligation_name, "sum_assoc");
        assert_eq!(harness.harness_name, "sum_assoc");
    }

    #[test]
    fn kani_backend_exports_one_harness_per_bundle_obligation() {
        let bundle =
            ObligationBundle::new("defined_bundle", Origin::new("karpal-core", "Sum<i32>"))
                .with(defined_associativity("associativity"))
                .with(
                    Obligation::for_property::<IsAssociative>(
                        "defined_constant",
                        Origin::new("karpal-core", "Sum<i32>"),
                        VerificationTier::External,
                        Term::eq(Term::app("k", []), Term::int(7)),
                    )
                    .with_symbol(SymbolDeclaration::constant_defined(
                        "k",
                        Sort::Int,
                        Term::int(7),
                    )),
                );
        assert_eq!(bundle.validate(), Ok(()));

        let harnesses = export_kani_bundle(&bundle).expect("defined bundle exports");

        assert_eq!(harnesses.len(), bundle.obligations().len());
        assert_eq!(harnesses[0].obligation_name, bundle.obligations()[0].name);
    }

    #[test]
    fn kani_backend_sanitizes_invalid_harness_names() {
        let obligation = defined_associativity("12 sum-assoc");

        let harness = export_kani_harness(&obligation).expect("valid obligation should export");

        assert_eq!(harness.harness_name, "_12_sum_assoc");
        assert!(harness.source.contains("fn _12_sum_assoc"));
    }

    #[test]
    fn kani_backend_refuses_opaque_symbols_typedly() {
        let opaque_operation = Obligation::associativity(
            "opaque_assoc",
            Origin::new("karpal-core", "Sum<i32>"),
            Sort::Int,
            "combine",
        );
        match export_kani_harness(&opaque_operation) {
            Err(ObligationError::UnsupportedExport { backend, reason }) => {
                assert_eq!(backend, "kani");
                assert!(!reason.is_empty());
            }
            other => panic!("expected typed opaque refusal, got {other:?}"),
        }

        let opaque_brace = Obligation::for_property::<IsAssociative>(
            "opaque_brace",
            Origin::new("karpal-core", "Sum<i32>"),
            VerificationTier::External,
            Term::eq(Term::app("a{", []), Term::int(0)),
        )
        .with_symbol(SymbolDeclaration::constant("a{", Sort::Int));
        assert!(matches!(
            export_kani_harness(&opaque_brace),
            Err(ObligationError::UnsupportedExport {
                backend: "kani",
                ..
            })
        ));

        let bundle = ObligationBundle::new("opaque", Origin::new("karpal-core", "Sum<i32>"))
            .with(opaque_operation);
        assert!(matches!(
            export_kani_bundle(&bundle),
            Err(ObligationError::UnsupportedExport {
                backend: "kani",
                ..
            })
        ));
    }
}
