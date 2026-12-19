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
    Obligation, ObligationBundle, ObligationError,
    obligation::{ArithOp, Declaration, Sort, Term},
};

/// Marker for the SMT-LIB2 backend.
pub struct SmtLib2;

impl SmtLib2 {
    /// Export a single obligation as an SMT-LIB2 script.
    pub fn export(obligation: &Obligation) -> Result<String, ObligationError> {
        export_obligation(obligation)
    }

    /// Export a bundle as one SMT-LIB2 script per obligation.
    pub fn export_bundle(
        bundle: &ObligationBundle,
    ) -> Result<Vec<(String, String)>, ObligationError> {
        bundle.validate()?;
        bundle
            .obligations()
            .iter()
            .map(|obligation| {
                Ok((
                    obligation.name.clone(),
                    render_validated_obligation(obligation)?,
                ))
            })
            .collect()
    }
}

pub fn export_obligation(obligation: &Obligation) -> Result<String, ObligationError> {
    obligation.validate()?;
    render_validated_obligation(obligation)
}

pub(crate) fn render_validated_obligation(
    obligation: &Obligation,
) -> Result<String, ObligationError> {
    check_identifier_collisions(obligation)?;
    let mut lines = vec![
        render_metadata_comment("obligation", &obligation.name),
        render_metadata_comment("property", obligation.property),
        render_metadata_comment("origin", &obligation.summary()),
        "(set-logic ALL)".to_string(),
    ];

    let mut seen_sort_names = BTreeSet::new();
    let mut named_sorts = Vec::new();
    collect_named_sorts(obligation, &mut seen_sort_names, &mut named_sorts);
    for name in named_sorts {
        lines.push(format!("(declare-sort {} 0)", render_named_sort(name)));
    }

    for declaration in &obligation.declarations {
        match declaration {
            Declaration::Variable { name, sort } => {
                lines.push(format!(
                    "(declare-const {} {})",
                    render_identifier(name),
                    render_sort(sort)
                ));
            }
            Declaration::Symbol(symbol) if symbol.body.is_none() => {
                let name = render_identifier(&symbol.name);
                if symbol.parameters.is_empty() {
                    lines.push(format!(
                        "(declare-const {} {})",
                        name,
                        render_sort(&symbol.result)
                    ));
                } else {
                    let sorts = symbol
                        .parameters
                        .iter()
                        .map(|parameter| render_sort(&parameter.sort))
                        .collect::<Vec<_>>()
                        .join(" ");
                    lines.push(format!(
                        "(declare-fun {} ({}) {})",
                        name,
                        sorts,
                        render_sort(&symbol.result)
                    ));
                }
            }
            Declaration::Symbol(_) => {}
        }
    }

    for symbol in obligation.definitions_in_order()? {
        let name = render_identifier(&symbol.name);
        let body = symbol.body.as_ref().ok_or(ObligationError::EmptyName)?;
        if symbol.parameters.is_empty() {
            lines.push(format!(
                "(define-const {} {} {})",
                name,
                render_sort(&symbol.result),
                render_term(body)
            ));
        } else {
            let params = symbol
                .parameters
                .iter()
                .map(|parameter| {
                    format!(
                        "({} {})",
                        render_identifier(&parameter.name),
                        render_sort(&parameter.sort)
                    )
                })
                .collect::<Vec<_>>()
                .join(" ");
            lines.push(format!(
                "(define-fun {} ({}) {} {})",
                name,
                params,
                render_sort(&symbol.result),
                render_term(body)
            ));
        }
    }

    for assumption in &obligation.assumptions {
        lines.push(format!("(assert {})", render_term(assumption)));
    }

    lines.push("; ask the solver for a counterexample to the law".to_string());
    lines.push(format!(
        "(assert (not {}))",
        render_term(&obligation.conclusion)
    ));
    lines.push("(check-sat)".to_string());
    lines.push("(get-model)".to_string());
    Ok(lines.join("\n"))
}

/// Whether a character is prohibited in single-line metadata comments and
/// generated source comments: CR/LF/NEL, DEL and all C0/C1 controls,
/// U+2028/U+2029, and every Unicode `Bidi_Control` scalar.
pub(crate) fn is_prohibited_text_control(ch: char) -> bool {
    matches!(
        ch,
        '\u{0000}'..='\u{001F}'
            | '\u{007F}'..='\u{009F}'
            | '\u{061C}'
            | '\u{200E}'
            | '\u{200F}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2066}'..='\u{2069}'
    )
}

fn sanitize_comment_text(value: &str) -> String {
    value
        .chars()
        .map(|ch| {
            if is_prohibited_text_control(ch) {
                '?'
            } else {
                ch
            }
        })
        .collect()
}

fn render_metadata_comment(label: &str, value: &str) -> String {
    format!("; {label}: {}", sanitize_comment_text(value))
}

fn is_plain_identifier(name: &str) -> bool {
    name.chars()
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

fn symbol_payload(name: &str) -> String {
    if is_plain_identifier(name) {
        name.to_string()
    } else {
        name.replace('|', "_")
    }
}

fn smt_unsupported(reason: impl Into<String>) -> ObligationError {
    ObligationError::UnsupportedExport {
        backend: "smt",
        reason: reason.into(),
    }
}

fn insert_distinct_payload(
    seen: &mut BTreeMap<String, String>,
    source_name: &str,
) -> Result<(), ObligationError> {
    let payload = symbol_payload(source_name);
    if let Some(previous) = seen.get(&payload) {
        if previous != source_name {
            return Err(smt_unsupported(format!(
                "identifier payload `{payload}` is shared by `{previous}` and `{source_name}`"
            )));
        }
    } else {
        seen.insert(payload, source_name.to_string());
    }
    Ok(())
}

fn check_identifier_collisions(obligation: &Obligation) -> Result<(), ObligationError> {
    let mut globals = BTreeMap::new();
    for declaration in &obligation.declarations {
        insert_distinct_payload(&mut globals, declaration.name())?;
    }
    for symbol in obligation.symbols() {
        if symbol.body.is_none() {
            continue;
        }
        let mut parameters = BTreeMap::new();
        for parameter in &symbol.parameters {
            insert_distinct_payload(&mut parameters, &parameter.name)?;
            let payload = symbol_payload(&parameter.name);
            if let Some(global) = globals.get(&payload)
                && global != &parameter.name
            {
                return Err(smt_unsupported(format!(
                    "parameter `{}` of `{}` shares identifier payload `{payload}` with global `{global}`",
                    parameter.name, symbol.name
                )));
            }
        }
    }
    Ok(())
}

fn collect_named_sorts<'a>(
    obligation: &'a Obligation,
    seen: &mut BTreeSet<&'a str>,
    named: &mut Vec<&'a str>,
) {
    for declaration in &obligation.declarations {
        match declaration {
            Declaration::Variable { sort, .. } => record_named_sort(seen, named, sort),
            Declaration::Symbol(symbol) => {
                for parameter in &symbol.parameters {
                    record_named_sort(seen, named, &parameter.sort);
                }
                record_named_sort(seen, named, &symbol.result);
            }
        }
    }
}

fn record_named_sort<'a>(seen: &mut BTreeSet<&'a str>, named: &mut Vec<&'a str>, sort: &'a Sort) {
    if let Sort::Named(name) = sort {
        let name = name.as_str();
        if seen.insert(name) {
            named.push(name);
        }
    }
}

fn render_identifier(name: &str) -> String {
    if is_plain_identifier(name) {
        name.to_string()
    } else {
        format!("|{}|", symbol_payload(name))
    }
}

fn allocated_named_sort_name(name: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut allocated = String::with_capacity("karpal_sort__".len() + name.len() * 2);
    allocated.push_str("karpal_sort__");
    for byte in name.as_bytes() {
        allocated.push(HEX[(byte >> 4) as usize] as char);
        allocated.push(HEX[(byte & 0x0f) as usize] as char);
    }
    allocated
}

fn render_named_sort(name: &str) -> String {
    allocated_named_sort_name(name)
}

fn render_sort(sort: &Sort) -> String {
    match sort {
        Sort::Bool => "Bool".to_string(),
        Sort::Int => "Int".to_string(),
        Sort::Real => "Real".to_string(),
        Sort::Named(name) => render_named_sort(name),
    }
}

enum SmtRenderAction<'a> {
    Term(&'a Term),
    Static(&'static str),
    Owned(String),
}

fn render_term(term: &Term) -> String {
    let mut out = String::new();
    let mut stack: Vec<SmtRenderAction<'_>> = vec![SmtRenderAction::Term(term)];
    while let Some(action) = stack.pop() {
        match action {
            SmtRenderAction::Static(text) => out.push_str(text),
            SmtRenderAction::Owned(text) => out.push_str(&text),
            SmtRenderAction::Term(current) => match current {
                Term::Var(name) => out.push_str(&render_identifier(name)),
                Term::Bool(true) => out.push_str("true"),
                Term::Bool(false) => out.push_str("false"),
                Term::Int(value) => out.push_str(&value.to_string()),
                Term::App { function, args } => {
                    let function = render_identifier(function);
                    if args.is_empty() {
                        out.push_str(&function);
                    } else {
                        stack.push(SmtRenderAction::Static(")"));
                        for arg in args.iter().rev() {
                            stack.push(SmtRenderAction::Term(arg));
                            stack.push(SmtRenderAction::Static(" "));
                        }
                        stack.push(SmtRenderAction::Owned(format!("({function}")));
                    }
                }
                Term::Arith { op, args } => {
                    let symbol = match op {
                        ArithOp::Add => "+",
                        ArithOp::Sub => "-",
                        ArithOp::Mul => "*",
                        ArithOp::Neg => "-",
                    };
                    stack.push(SmtRenderAction::Static(")"));
                    for (index, arg) in args.iter().enumerate().rev() {
                        stack.push(SmtRenderAction::Term(arg));
                        if index > 0 {
                            stack.push(SmtRenderAction::Static(" "));
                        }
                    }
                    stack.push(SmtRenderAction::Owned(format!("({symbol} ")));
                }
                Term::Eq(left, right) => {
                    stack.push(SmtRenderAction::Static(")"));
                    stack.push(SmtRenderAction::Term(right));
                    stack.push(SmtRenderAction::Static(" "));
                    stack.push(SmtRenderAction::Term(left));
                    stack.push(SmtRenderAction::Static("(= "));
                }
                Term::And(terms) => match terms.as_slice() {
                    [] => out.push_str("true"),
                    [only] => stack.push(SmtRenderAction::Term(only)),
                    _ => {
                        stack.push(SmtRenderAction::Static(")"));
                        for (index, term) in terms.iter().enumerate().rev() {
                            stack.push(SmtRenderAction::Term(term));
                            if index > 0 {
                                stack.push(SmtRenderAction::Static(" "));
                            }
                        }
                        stack.push(SmtRenderAction::Static("(and "));
                    }
                },
                Term::Or(terms) => match terms.as_slice() {
                    [] => out.push_str("false"),
                    [only] => stack.push(SmtRenderAction::Term(only)),
                    _ => {
                        stack.push(SmtRenderAction::Static(")"));
                        for (index, term) in terms.iter().enumerate().rev() {
                            stack.push(SmtRenderAction::Term(term));
                            if index > 0 {
                                stack.push(SmtRenderAction::Static(" "));
                            }
                        }
                        stack.push(SmtRenderAction::Static("(or "));
                    }
                },
                Term::Not(inner) => {
                    stack.push(SmtRenderAction::Static(")"));
                    stack.push(SmtRenderAction::Term(inner));
                    stack.push(SmtRenderAction::Static("(not "));
                }
                Term::Implies(lhs, rhs) => {
                    stack.push(SmtRenderAction::Static(")"));
                    stack.push(SmtRenderAction::Term(rhs));
                    stack.push(SmtRenderAction::Static(" "));
                    stack.push(SmtRenderAction::Term(lhs));
                    stack.push(SmtRenderAction::Static("(=> "));
                }
            },
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::obligation::{Origin, VerificationTier};
    use karpal_proof::IsAssociative;

    #[test]
    fn exports_declarations_and_negated_goal() {
        let obligation = Obligation::for_property::<IsAssociative>(
            "assoc",
            Origin::new("karpal-core", "Semigroup for i32"),
            VerificationTier::External,
            Term::eq(Term::var("x"), Term::var("y")),
        )
        .with_variable("x", Sort::Int)
        .with_variable("y", Sort::Int);

        let text = export_obligation(&obligation).expect("valid obligation should export");
        assert!(text.contains("(declare-const x Int)"));
        assert!(text.contains("(assert (not (= x y)))"));
        assert!(text.contains("(check-sat)"));
    }
}
