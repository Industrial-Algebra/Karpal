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
    obligation::{ArithOp, Declaration, Sort, SymbolDeclaration, Term},
};

/// Marker for the Lean 4 backend.
pub struct Lean4;

/// A Lean module import.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct LeanImport {
    pub module: String,
}

impl LeanImport {
    pub fn new(module: impl Into<String>) -> Self {
        Self {
            module: module.into(),
        }
    }
}

/// A Lean-safe alias for a raw symbol name from the obligation IR.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeanAlias {
    pub alias: String,
    pub target: String,
}

impl LeanAlias {
    pub fn new(alias: impl Into<String>, target: impl Into<String>) -> Self {
        Self {
            alias: alias.into(),
            target: target.into(),
        }
    }
}

/// Prelude metadata emitted ahead of theorem declarations.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LeanPrelude {
    pub imports: Vec<LeanImport>,
    pub aliases: Vec<LeanAlias>,
}

impl LeanPrelude {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_import(mut self, module: impl Into<String>) -> Self {
        let import = LeanImport::new(module);
        if !self.imports.contains(&import) {
            self.imports.push(import);
        }
        self
    }

    pub fn with_alias(mut self, alias: impl Into<String>, target: impl Into<String>) -> Self {
        let alias = LeanAlias::new(alias, target);
        if !self
            .aliases
            .iter()
            .any(|existing| existing.target == alias.target)
        {
            self.aliases.push(alias);
        }
        self
    }

    pub fn for_obligations(obligations: &[Obligation]) -> Self {
        let mut prelude = Self::new();
        let mut symbols = BTreeSet::new();

        for obligation in obligations {
            for symbol in obligation.symbols() {
                if symbol.body.is_none() {
                    symbols.insert(symbol.name.clone());
                }
            }
        }

        for symbol in symbols {
            if !is_lean_identifier(&symbol) {
                prelude = prelude.with_alias(alias_name(&symbol), symbol);
            }
        }

        prelude
    }

    pub fn symbol_name(&self, target: &str) -> String {
        self.aliases
            .iter()
            .find(|alias| alias.target == target)
            .map(|alias| alias.alias.clone())
            .unwrap_or_else(|| render_identifier(target))
    }
}

/// Structured Lean theorem metadata derived from an obligation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeanTheorem {
    pub obligation_name: String,
    pub theorem_name: String,
    pub property: String,
    pub origin_summary: String,
    pub declaration_start_line: usize,
    pub declaration_end_line: usize,
}

impl LeanTheorem {
    pub fn witness_ref(&self, module_name: &str) -> String {
        format!("{module_name}.{}", self.theorem_name)
    }

    pub fn contains_line(&self, line: usize) -> bool {
        (self.declaration_start_line..=self.declaration_end_line).contains(&line)
    }

    pub fn with_line_span(mut self, start_line: usize, end_line: usize) -> Self {
        self.declaration_start_line = start_line;
        self.declaration_end_line = end_line.max(start_line);
        self
    }
}

/// Structured Lean export result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeanExport {
    pub module_name: String,
    pub source: String,
    pub prelude: LeanPrelude,
    pub theorems: Vec<LeanTheorem>,
}

/// Generated Lean package metadata for writing a runnable project scaffold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeanProject {
    pub package_name: String,
    pub toolchain: String,
    pub requires_mathlib: bool,
}

impl LeanProject {
    pub fn new(package_name: impl Into<String>) -> Self {
        Self {
            package_name: package_name.into(),
            toolchain: "leanprover/lean4:stable".into(),
            requires_mathlib: false,
        }
    }

    pub fn for_export(export: &LeanExport) -> Self {
        let mut project = Self::new(sanitize(&export.module_name).to_lowercase());
        project.requires_mathlib = export
            .prelude
            .imports
            .iter()
            .any(|import| import.module == "Mathlib");
        project
    }

    pub fn with_toolchain(mut self, toolchain: impl Into<String>) -> Self {
        self.toolchain = toolchain.into();
        self
    }

    pub fn with_mathlib(mut self, requires_mathlib: bool) -> Self {
        self.requires_mathlib = requires_mathlib;
        self
    }

    pub fn render_lakefile(&self) -> String {
        let mut lines = vec![
            format!("package {}", render_identifier(&self.package_name)),
            String::new(),
        ];

        if self.requires_mathlib {
            lines.push("require mathlib from git".into());
            lines.push("  \"https://github.com/leanprover-community/mathlib4.git\"".into());
            lines.push(String::new());
        }

        lines.push(format!(
            "@[default_target]\nlean_lib {}",
            render_identifier(&self.package_name)
        ));
        lines.join("\n")
    }

    pub fn render_toolchain(&self) -> String {
        self.toolchain.clone()
    }
}

impl LeanExport {
    pub fn theorem_for_obligation(&self, obligation_name: &str) -> Option<&LeanTheorem> {
        self.theorems
            .iter()
            .find(|theorem| theorem.obligation_name == obligation_name)
    }

    pub fn theorem_names(&self) -> Vec<String> {
        self.theorems
            .iter()
            .map(|theorem| theorem.theorem_name.clone())
            .collect()
    }

    pub fn project(&self) -> LeanProject {
        LeanProject::for_export(self)
    }
}

impl Lean4 {
    /// Export a list of obligations as a Lean 4 module skeleton.
    pub fn export_module(
        module_name: &str,
        obligations: &[Obligation],
    ) -> Result<String, ObligationError> {
        export_module(module_name, obligations)
    }

    /// Export a list of obligations as a Lean 4 module skeleton with explicit prelude metadata.
    pub fn export_module_with_prelude(
        module_name: &str,
        obligations: &[Obligation],
        prelude: LeanPrelude,
    ) -> Result<String, ObligationError> {
        export_with_prelude(module_name, obligations, prelude).map(|export| export.source)
    }

    /// Export a list of obligations as structured Lean metadata plus source.
    pub fn export(
        module_name: &str,
        obligations: &[Obligation],
    ) -> Result<LeanExport, ObligationError> {
        export(module_name, obligations)
    }

    /// Export a list of obligations as structured Lean metadata plus source with explicit prelude metadata.
    pub fn export_with_prelude(
        module_name: &str,
        obligations: &[Obligation],
        prelude: LeanPrelude,
    ) -> Result<LeanExport, ObligationError> {
        export_with_prelude(module_name, obligations, prelude)
    }

    /// Export a bundle of obligations as a Lean 4 module skeleton.
    pub fn export_bundle(
        module_name: &str,
        bundle: &ObligationBundle,
    ) -> Result<String, ObligationError> {
        bundle.validate()?;
        export_module(module_name, bundle.obligations())
    }

    /// Export a bundle of obligations as structured Lean metadata plus source.
    pub fn export_bundle_structured(
        module_name: &str,
        bundle: &ObligationBundle,
    ) -> Result<LeanExport, ObligationError> {
        bundle.validate()?;
        export(module_name, bundle.obligations())
    }

    /// Derive Lean package metadata from a structured export.
    pub fn project(export: &LeanExport) -> LeanProject {
        LeanProject::for_export(export)
    }
}

pub fn export(
    module_name: &str,
    obligations: &[Obligation],
) -> Result<LeanExport, ObligationError> {
    export_with_prelude(
        module_name,
        obligations,
        LeanPrelude::for_obligations(obligations),
    )
}

pub fn export_with_prelude(
    module_name: &str,
    obligations: &[Obligation],
    prelude: LeanPrelude,
) -> Result<LeanExport, ObligationError> {
    for obligation in obligations {
        obligation.validate()?;
    }
    render_export(module_name, obligations, prelude)
}

struct NameAllocator {
    reserved: BTreeSet<String>,
    allocated: BTreeSet<String>,
}

impl NameAllocator {
    fn new(reserved: BTreeSet<String>) -> Self {
        Self {
            reserved,
            allocated: BTreeSet::new(),
        }
    }

    fn allocate(&mut self, prefix: &str) -> String {
        let mut index = 0usize;
        loop {
            let candidate = format!("{prefix}__d{index}");
            if !self.reserved.contains(&candidate) && !self.allocated.contains(&candidate) {
                self.allocated.insert(candidate.clone());
                return candidate;
            }
            index += 1;
        }
    }
}

fn module_reserved_names(
    module_name: &str,
    obligations: &[Obligation],
    prelude: &LeanPrelude,
) -> BTreeSet<String> {
    let mut reserved = BTreeSet::new();
    reserved.insert(module_name.to_string());
    for alias in &prelude.aliases {
        reserved.insert(alias.alias.clone());
        reserved.insert(render_identifier(&alias.target));
        reserved.insert(alias.target.clone());
    }
    for obligation in obligations {
        let theorem_name = LeanTheorem::from(obligation).theorem_name;
        reserved.insert(theorem_name);
        for declaration in &obligation.declarations {
            match declaration {
                Declaration::Variable { name, .. } => {
                    reserved.insert(render_identifier(name));
                    reserved.insert(name.clone());
                }
                Declaration::Symbol(symbol) => {
                    reserved.insert(render_identifier(&symbol.name));
                    reserved.insert(symbol.name.clone());
                    reserved.insert(sanitize(&symbol.name));
                    reserved.insert(prelude.symbol_name(&symbol.name));
                    for parameter in &symbol.parameters {
                        reserved.insert(render_identifier(&parameter.name));
                        reserved.insert(parameter.name.clone());
                    }
                }
            }
        }
        for index in 1..=obligation.assumptions.len() {
            reserved.insert(format!("h{index}"));
        }
    }
    reserved
}

pub(crate) fn render_export(
    module_name: &str,
    obligations: &[Obligation],
    prelude: LeanPrelude,
) -> Result<LeanExport, ObligationError> {
    let mut theorems = Vec::new();
    let mut lines = Vec::new();

    for import in &prelude.imports {
        lines.push(format!("import {}", import.module));
    }
    if !prelude.imports.is_empty() {
        lines.push(String::new());
    }

    lines.push(format!("namespace {}", module_name));
    lines.push(String::new());

    let reserved = module_reserved_names(module_name, obligations, &prelude);
    let mut allocator = NameAllocator::new(reserved);
    let mut allocated_definitions = Vec::with_capacity(obligations.len());
    for obligation in obligations {
        let theorem = LeanTheorem::from(obligation);
        let mut defined_names = BTreeMap::new();
        for symbol in obligation.symbols() {
            if symbol.body.is_none() {
                continue;
            }
            let chosen = allocator.allocate(&theorem.theorem_name);
            defined_names.insert(symbol.name.clone(), chosen);
        }
        allocated_definitions.push(defined_names);
    }

    let mut emitted_symbols = BTreeSet::new();
    let mut emitted_aliases = BTreeSet::new();
    for (obligation_index, obligation) in obligations.iter().enumerate() {
        for symbol in obligation.symbols() {
            if symbol.body.is_some() {
                continue;
            }
            if !emitted_symbols.insert(symbol.name.clone()) {
                continue;
            }
            if let Some(declaration) = render_symbol_declaration(symbol, &prelude) {
                lines.push(declaration);
            }
            for alias in &prelude.aliases {
                if alias.target == symbol.name && emitted_aliases.insert(alias.alias.clone()) {
                    lines.push(format!(
                        "abbrev {} := {}",
                        alias.alias,
                        render_identifier(&alias.target)
                    ));
                }
            }
        }
        let theorem = LeanTheorem::from(obligation);
        let defined_names = &allocated_definitions[obligation_index];
        let names = LeanNames {
            prelude: &prelude,
            defined: defined_names,
        };
        let ordered = obligation.definitions_in_order()?;
        let mut definition_lines = Vec::new();
        for symbol in ordered {
            let Some(body) = &symbol.body else {
                continue;
            };
            let Some(mangled) = names.defined.get(&symbol.name) else {
                continue;
            };
            let mut line = format!("private def {mangled}");
            for parameter in &symbol.parameters {
                line.push_str(&format!(
                    " ({} : {})",
                    render_identifier(&parameter.name),
                    render_sort(&parameter.sort)
                ));
            }
            line.push_str(&format!(
                " : {} := {}",
                render_sort(&symbol.result),
                render_term(body, &names)?
            ));
            line.push_str(&format!(" -- {mangled} = {}", symbol.name));
            definition_lines.push(line);
        }
        let definition_start_line = if definition_lines.is_empty() {
            None
        } else {
            Some(lines.len() + 1)
        };
        lines.extend(definition_lines);

        let theorem_text = render_theorem(obligation, &theorem, &names)?;
        lines.push(format!("-- property: {}", obligation.property));
        lines.push(format!("-- origin: {}", obligation.summary()));
        let theorem_start_line = lines.len() + 1;
        let theorem_line_count = theorem_text.lines().count();
        let theorem_end_line = theorem_start_line + theorem_line_count.saturating_sub(1);
        lines.push(theorem_text);
        lines.push(String::new());

        let start_line = definition_start_line.unwrap_or(theorem_start_line);
        theorems.push(theorem.with_line_span(start_line, theorem_end_line));
    }

    lines.push(format!("end {}", module_name));

    Ok(LeanExport {
        module_name: module_name.into(),
        source: lines.join("\n"),
        prelude,
        theorems,
    })
}

pub fn export_module(
    module_name: &str,
    obligations: &[Obligation],
) -> Result<String, ObligationError> {
    export(module_name, obligations).map(|export| export.source)
}

pub fn export_module_with_prelude(
    module_name: &str,
    obligations: &[Obligation],
    prelude: LeanPrelude,
) -> Result<String, ObligationError> {
    export_with_prelude(module_name, obligations, prelude).map(|export| export.source)
}

fn render_symbol_declaration(symbol: &SymbolDeclaration, _prelude: &LeanPrelude) -> Option<String> {
    if symbol.body.is_some() {
        return None;
    }
    let name = render_identifier(&symbol.name);
    if symbol.parameters.is_empty() {
        return Some(format!("opaque {} : {}", name, render_sort(&symbol.result)));
    }
    let mut parts = symbol
        .parameters
        .iter()
        .map(|parameter| render_sort(&parameter.sort))
        .collect::<Vec<_>>();
    parts.push(render_sort(&symbol.result));
    Some(format!("opaque {} : {}", name, parts.join(" → ")))
}

struct LeanNames<'a> {
    prelude: &'a LeanPrelude,
    defined: &'a BTreeMap<String, String>,
}

impl LeanNames<'_> {
    fn function_name(&self, name: &str) -> String {
        if let Some(mangled) = self.defined.get(name) {
            mangled.clone()
        } else {
            self.prelude.symbol_name(name)
        }
    }
}

fn render_theorem(
    obligation: &Obligation,
    theorem: &LeanTheorem,
    names: &LeanNames<'_>,
) -> Result<String, ObligationError> {
    let binders = obligation
        .variables()
        .map(|decl| match decl {
            Declaration::Variable { name, sort } => {
                format!("({} : {})", render_identifier(name), render_sort(sort))
            }
            Declaration::Symbol(_) => String::new(),
        })
        .collect::<Vec<_>>()
        .join(" ");

    let mut assumptions = Vec::new();
    for (idx, term) in obligation.assumptions.iter().enumerate() {
        assumptions.push(format!("(h{} : {})", idx + 1, render_term(term, names)?));
    }
    let assumptions = assumptions.join(" ");

    let mut header = format!("theorem {}", theorem.theorem_name);
    if !binders.is_empty() {
        header.push(' ');
        header.push_str(&binders);
    }
    if !assumptions.is_empty() {
        header.push(' ');
        header.push_str(&assumptions);
    }
    header.push_str(&format!(
        " : {} := by",
        render_term(&obligation.conclusion, names)?
    ));
    header.push_str("\n  sorry");
    Ok(header)
}

fn render_sort(sort: &Sort) -> String {
    match sort {
        Sort::Bool => "Bool".to_string(),
        Sort::Int => "Int".to_string(),
        Sort::Real => "Rat".to_string(),
        Sort::Named(name) => render_identifier(name),
    }
}

enum LeanAction<'a> {
    Term(&'a Term),
    Paren(&'a Term),
    Static(&'static str),
    Owned(String),
}

fn render_term(term: &Term, names: &LeanNames<'_>) -> Result<String, ObligationError> {
    let mut out = String::new();
    let mut stack: Vec<LeanAction<'_>> = vec![LeanAction::Term(term)];
    while let Some(action) = stack.pop() {
        match action {
            LeanAction::Static(text) => out.push_str(text),
            LeanAction::Owned(text) => out.push_str(&text),
            LeanAction::Paren(inner) => match inner {
                Term::Var(_)
                | Term::Bool(_)
                | Term::Int(_)
                | Term::App { .. }
                | Term::Arith { .. } => stack.push(LeanAction::Term(inner)),
                _ => {
                    stack.push(LeanAction::Static(")"));
                    stack.push(LeanAction::Term(inner));
                    stack.push(LeanAction::Static("("));
                }
            },
            LeanAction::Term(current) => match current {
                Term::Var(name) => out.push_str(&render_identifier(name)),
                Term::Bool(true) => out.push_str("True"),
                Term::Bool(false) => out.push_str("False"),
                Term::Int(value) => out.push_str(&value.to_string()),
                Term::App { function, args } => {
                    let function = names.function_name(function);
                    if args.is_empty() {
                        out.push_str(&function);
                    } else {
                        stack.push(LeanAction::Static(")"));
                        for arg in args.iter().rev() {
                            stack.push(LeanAction::Term(arg));
                            stack.push(LeanAction::Static(" "));
                        }
                        stack.push(LeanAction::Owned(format!("({function}")));
                    }
                }
                Term::Arith { op, args } => {
                    let separator = match op {
                        ArithOp::Add => Some(" + "),
                        ArithOp::Sub => Some(" - "),
                        ArithOp::Mul => Some(" * "),
                        ArithOp::Neg => None,
                    };
                    stack.push(LeanAction::Static(")"));
                    for (index, arg) in args.iter().enumerate().rev() {
                        stack.push(LeanAction::Term(arg));
                        if index > 0 {
                            stack.push(LeanAction::Static(match separator {
                                Some(text) => text,
                                None => " ",
                            }));
                        }
                    }
                    stack.push(LeanAction::Static(match separator {
                        Some(_) => "(",
                        None => "(- ",
                    }));
                }
                Term::Eq(left, right) => {
                    stack.push(LeanAction::Term(right));
                    stack.push(LeanAction::Static(" = "));
                    stack.push(LeanAction::Term(left));
                }
                Term::And(terms) => match terms.as_slice() {
                    [] => out.push_str("True"),
                    [only] => stack.push(LeanAction::Term(only)),
                    _ => {
                        for (index, item) in terms.iter().enumerate().rev() {
                            stack.push(LeanAction::Term(item));
                            if index > 0 {
                                stack.push(LeanAction::Static(" ∧ "));
                            }
                        }
                    }
                },
                Term::Or(terms) => match terms.as_slice() {
                    [] => out.push_str("False"),
                    [only] => stack.push(LeanAction::Term(only)),
                    _ => {
                        for (index, item) in terms.iter().enumerate().rev() {
                            stack.push(LeanAction::Term(item));
                            if index > 0 {
                                stack.push(LeanAction::Static(" ∨ "));
                            }
                        }
                    }
                },
                Term::Not(inner) => {
                    stack.push(LeanAction::Paren(inner));
                    stack.push(LeanAction::Static("¬"));
                }
                Term::Implies(lhs, rhs) => {
                    stack.push(LeanAction::Term(rhs));
                    stack.push(LeanAction::Static(" → "));
                    stack.push(LeanAction::Paren(lhs));
                }
            },
        }
    }
    Ok(out)
}

fn render_identifier(name: &str) -> String {
    if is_lean_identifier(name) {
        name.to_string()
    } else {
        format!("«{}»", name.replace('»', "_"))
    }
}

fn alias_name(name: &str) -> String {
    let mut alias = String::from("sym_");
    alias.push_str(&sanitize(name));
    alias
}

fn is_lean_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };

    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }

    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '\'')
}

fn sanitize(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

impl From<&Obligation> for LeanTheorem {
    fn from(obligation: &Obligation) -> Self {
        Self {
            obligation_name: obligation.name.clone(),
            theorem_name: sanitize(&obligation.name),
            property: obligation.property.into(),
            origin_summary: obligation.summary(),
            declaration_start_line: 0,
            declaration_end_line: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::obligation::{Origin, Parameter, VerificationTier};
    use karpal_proof::IsCommutative;

    #[test]
    fn exports_theorem_skeleton() {
        let obligation = Obligation::for_property::<IsCommutative>(
            "sum/commutative",
            Origin::new("karpal-algebra", "AbelianGroup for i16"),
            VerificationTier::External,
            Term::eq(
                Term::app("combine", [Term::var("a"), Term::var("b")]),
                Term::app("combine", [Term::var("b"), Term::var("a")]),
            ),
        )
        .with_symbol(SymbolDeclaration::function(
            "combine",
            vec![
                Parameter {
                    name: "x".into(),
                    sort: Sort::Int,
                },
                Parameter {
                    name: "y".into(),
                    sort: Sort::Int,
                },
            ],
            Sort::Int,
        ))
        .with_variable("a", Sort::Int)
        .with_variable("b", Sort::Int);

        let text = export_module("KarpalVerify", &[obligation]).expect("valid obligation");
        assert!(text.contains("namespace KarpalVerify"));
        assert!(text.contains("theorem sum_commutative"));
        assert!(text.contains("sorry"));
    }

    #[test]
    fn structured_export_tracks_theorem_identity() {
        let obligation = Obligation::associativity(
            "sum-assoc",
            Origin::new("karpal-core", "Semigroup for i32"),
            Sort::Int,
            "combine",
        );

        let export = export("KarpalVerify", &[obligation]).expect("valid obligation");
        assert_eq!(export.module_name, "KarpalVerify");
        assert_eq!(export.theorems.len(), 1);
        assert_eq!(export.theorems[0].theorem_name, "sum_assoc");
        assert_eq!(
            export.theorems[0].witness_ref("KarpalVerify"),
            "KarpalVerify.sum_assoc"
        );
        assert!(export.theorems[0].declaration_start_line > 0);
        assert!(
            export.theorems[0].declaration_end_line >= export.theorems[0].declaration_start_line
        );
        assert!(export.source.contains("theorem sum_assoc"));
    }

    #[test]
    fn derived_prelude_aliases_invalid_symbols() {
        let obligation = Obligation::for_property::<IsCommutative>(
            "sum/commutative",
            Origin::new("karpal-algebra", "AbelianGroup for i16"),
            VerificationTier::External,
            Term::eq(
                Term::app("combine-op", [Term::var("a"), Term::var("b")]),
                Term::app("combine-op", [Term::var("b"), Term::var("a")]),
            ),
        )
        .with_symbol(SymbolDeclaration::function(
            "combine-op",
            vec![
                Parameter {
                    name: "x".into(),
                    sort: Sort::Int,
                },
                Parameter {
                    name: "y".into(),
                    sort: Sort::Int,
                },
            ],
            Sort::Int,
        ))
        .with_variable("a", Sort::Int)
        .with_variable("b", Sort::Int);

        let export = export("KarpalVerify", &[obligation]).expect("valid obligation");
        assert_eq!(export.prelude.aliases.len(), 1);
        assert_eq!(export.prelude.aliases[0].alias, "sym_combine_op");
        assert_eq!(export.prelude.aliases[0].target, "combine-op");
        assert!(
            export
                .source
                .contains("abbrev sym_combine_op := «combine-op»")
        );
        assert!(
            export
                .source
                .contains("(sym_combine_op a b) = (sym_combine_op b a)")
        );
    }

    #[test]
    fn explicit_prelude_renders_imports_before_namespace() {
        let obligation = Obligation::associativity(
            "sum-assoc",
            Origin::new("karpal-core", "Semigroup for i32"),
            Sort::Int,
            "combine",
        );
        let prelude = LeanPrelude::new().with_import("Mathlib");

        let text = export_module_with_prelude("KarpalVerify", &[obligation], prelude)
            .expect("valid obligation");
        assert!(text.starts_with("import Mathlib\n\nnamespace KarpalVerify"));
    }

    #[test]
    fn project_derives_mathlib_requirement_from_prelude() {
        let obligation = Obligation::associativity(
            "sum-assoc",
            Origin::new("karpal-core", "Semigroup for i32"),
            Sort::Int,
            "combine",
        );
        let export = export_with_prelude(
            "KarpalVerify",
            &[obligation],
            LeanPrelude::new().with_import("Mathlib"),
        )
        .expect("valid obligation");
        let project = export.project();

        assert_eq!(project.package_name, "karpalverify");
        assert!(project.requires_mathlib);
        assert!(
            project
                .render_lakefile()
                .contains("require mathlib from git")
        );
        assert_eq!(project.render_toolchain(), "leanprover/lean4:stable");
    }
}
