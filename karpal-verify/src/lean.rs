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
    string::{String, ToString},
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

    pub fn for_obligations(_obligations: &[Obligation]) -> Self {
        Self::new()
    }

    pub fn symbol_name(&self, target: &str) -> String {
        self.aliases
            .iter()
            .find(|alias| alias.target == target)
            .map(|alias| render_identifier(&alias.alias))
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
        format!(
            "{}.{}",
            render_identifier(module_name),
            render_identifier(&self.theorem_name)
        )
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

fn lean_unsupported(reason: impl Into<String>) -> ObligationError {
    ObligationError::UnsupportedExport {
        backend: "lean",
        reason: reason.into(),
    }
}

fn is_refused_builtin(name: &str) -> bool {
    matches!(
        name,
        "True"
            | "False"
            | "Bool"
            | "Int"
            | "Rat"
            | "Prop"
            | "Type"
            | "Sort"
            | "true"
            | "false"
            | "_root_"
    )
}

fn validate_import_path(path: &str) -> Result<(), ObligationError> {
    if path.is_empty() {
        return Err(lean_unsupported("import path is empty"));
    }
    for component in path.split('.') {
        if component.is_empty() || component == "_" || component == "_root_" {
            return Err(lean_unsupported(format!(
                "import path `{path}` has an invalid component `{component}`"
            )));
        }
        let mut chars = component.chars();
        let Some(first) = chars.next() else {
            return Err(lean_unsupported(format!(
                "import path `{path}` has an empty component"
            )));
        };
        let valid_start = first.is_ascii_alphabetic() || first == '_';
        let valid_rest = chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '\'');
        if !valid_start || !valid_rest {
            return Err(lean_unsupported(format!(
                "import path `{path}` has an invalid component `{component}`"
            )));
        }
    }
    Ok(())
}

fn check_source_name(name: &str, role: &str) -> Result<(), ObligationError> {
    if name.is_empty()
        || name == "_"
        || name.contains('»')
        || name.chars().any(|ch| ch.is_control())
    {
        return Err(lean_unsupported(format!(
            "{role} `{name}` is not an admitted Lean source name"
        )));
    }
    if is_refused_builtin(name) {
        return Err(lean_unsupported(format!(
            "{role} `{name}` collides with an emitted Lean built-in"
        )));
    }
    Ok(())
}

fn check_sort(sort: &Sort) -> Result<(), ObligationError> {
    match sort {
        Sort::Bool | Sort::Int => Ok(()),
        Sort::Real => Err(lean_unsupported(
            "sort Real has no supported Lean rendering",
        )),
        Sort::Named(name) => Err(lean_unsupported(format!(
            "named sort `{name}` has no declared Lean rendering"
        ))),
    }
}

fn theorem_base(name: &str) -> String {
    let base = sanitize(name);
    if base.is_empty() || base == "_" {
        "theorem".to_string()
    } else {
        base
    }
}

fn check_symbol_consistency(obligations: &[Obligation]) -> Result<(), ObligationError> {
    enum Use {
        Opaque(Vec<Sort>, Sort),
        Defined,
    }

    let mut seen: BTreeMap<String, Use> = BTreeMap::new();
    for obligation in obligations {
        for symbol in obligation.symbols() {
            let signature = (
                symbol
                    .parameters
                    .iter()
                    .map(|parameter| parameter.sort.clone())
                    .collect::<Vec<_>>(),
                symbol.result.clone(),
            );
            let defined = symbol.body.is_some();
            match seen.get(&symbol.name) {
                None => {
                    seen.insert(
                        symbol.name.clone(),
                        if defined {
                            Use::Defined
                        } else {
                            Use::Opaque(signature.0, signature.1)
                        },
                    );
                }
                Some(Use::Defined) => {
                    if !defined {
                        return Err(ObligationError::InconsistentSymbol {
                            name: symbol.name.clone(),
                        });
                    }
                }
                Some(Use::Opaque(previous_params, previous_result)) => {
                    if defined || *previous_params != signature.0 || *previous_result != signature.1
                    {
                        return Err(ObligationError::InconsistentSymbol {
                            name: symbol.name.clone(),
                        });
                    }
                }
            }
        }
    }
    Ok(())
}

fn insert_identity(set: &mut BTreeSet<String>, name: &str) {
    set.insert(name.to_string());
    set.insert(render_identifier(name));
}

fn validate_aliases(
    module_name: &str,
    obligations: &[Obligation],
    prelude: &LeanPrelude,
) -> Result<(), ObligationError> {
    let mut user_keys = BTreeSet::new();
    insert_identity(&mut user_keys, module_name);
    for obligation in obligations {
        for declaration in &obligation.declarations {
            match declaration {
                Declaration::Variable { name, .. } => insert_identity(&mut user_keys, name),
                Declaration::Symbol(symbol) => {
                    insert_identity(&mut user_keys, &symbol.name);
                    for parameter in &symbol.parameters {
                        insert_identity(&mut user_keys, &parameter.name);
                    }
                }
            }
        }
    }

    let mut declared_symbols = BTreeSet::new();
    for obligation in obligations {
        for symbol in obligation.symbols() {
            declared_symbols.insert(symbol.name.clone());
        }
    }

    let mut alias_targets: BTreeMap<String, String> = BTreeMap::new();
    for alias in &prelude.aliases {
        check_source_name(&alias.alias, "alias")?;
        if alias.alias.contains('«') || alias.alias.contains('»') {
            return Err(lean_unsupported(format!(
                "alias `{}` must be a raw name, not quoted Lean syntax",
                alias.alias
            )));
        }
        if alias.alias == alias.target {
            return Err(ObligationError::DuplicateDeclaration {
                name: alias.alias.clone(),
            });
        }
        if let Some(previous) = alias_targets.get(&alias.alias) {
            if previous != &alias.target {
                return Err(ObligationError::DuplicateDeclaration {
                    name: alias.alias.clone(),
                });
            }
        } else {
            alias_targets.insert(alias.alias.clone(), alias.target.clone());
        }
        if !declared_symbols.contains(&alias.target) {
            return Err(lean_unsupported(format!(
                "alias `{}` targets absent symbol `{}`",
                alias.alias, alias.target
            )));
        }
        let rendered = render_identifier(&alias.alias);
        if user_keys.contains(&alias.alias) || user_keys.contains(&rendered) {
            return Err(ObligationError::DuplicateDeclaration {
                name: alias.alias.clone(),
            });
        }
    }
    Ok(())
}

fn preflight(
    module_name: &str,
    obligations: &[Obligation],
    prelude: &LeanPrelude,
) -> Result<(), ObligationError> {
    check_source_name(module_name, "module")?;
    for import in &prelude.imports {
        validate_import_path(&import.module)?;
    }
    for obligation in obligations {
        if obligation.property.contains('\r') || obligation.property.contains('\n') {
            return Err(lean_unsupported("property contains a line break"));
        }
        if obligation.origin.crate_name.contains('\r')
            || obligation.origin.crate_name.contains('\n')
            || obligation.origin.item_path.contains('\r')
            || obligation.origin.item_path.contains('\n')
        {
            return Err(lean_unsupported("origin summary contains a line break"));
        }
        if obligation.name.contains('»') {
            return Err(lean_unsupported(format!(
                "obligation name `{}` is not an admitted theorem base",
                obligation.name
            )));
        }
        let base = theorem_base(&obligation.name);
        if is_refused_builtin(&base) {
            return Err(lean_unsupported(format!(
                "theorem base `{base}` collides with an emitted Lean built-in"
            )));
        }
        for declaration in &obligation.declarations {
            match declaration {
                Declaration::Variable { name, sort } => {
                    check_source_name(name, "variable")?;
                    check_sort(sort)?;
                }
                Declaration::Symbol(symbol) => {
                    check_source_name(&symbol.name, "symbol")?;
                    check_sort(&symbol.result)?;
                    for parameter in &symbol.parameters {
                        check_source_name(&parameter.name, "parameter")?;
                        check_sort(&parameter.sort)?;
                    }
                }
            }
        }
    }
    check_symbol_consistency(obligations)?;
    validate_aliases(module_name, obligations, prelude)?;
    Ok(())
}

struct NameAllocator {
    reserved: BTreeSet<String>,
    allocated: BTreeSet<String>,
    next_suffix: BTreeMap<String, usize>,
}

impl NameAllocator {
    fn new(reserved: BTreeSet<String>) -> Self {
        Self {
            reserved,
            allocated: BTreeSet::new(),
            next_suffix: BTreeMap::new(),
        }
    }

    fn is_free(&self, candidate: &str) -> bool {
        let rendered = render_identifier(candidate);
        !self.reserved.contains(candidate)
            && !self.reserved.contains(&rendered)
            && !self.allocated.contains(candidate)
            && !self.allocated.contains(&rendered)
    }

    fn commit(&mut self, candidate: &str) {
        self.allocated.insert(candidate.to_string());
        self.allocated.insert(render_identifier(candidate));
    }

    fn allocate_suffixed(&mut self, prefix: &str) -> String {
        let mut index = self.next_suffix.get(prefix).copied().unwrap_or(0);
        loop {
            let candidate = format!("{prefix}__d{index}");
            if self.is_free(&candidate) {
                self.commit(&candidate);
                self.next_suffix.insert(prefix.to_string(), index + 1);
                return candidate;
            }
            index += 1;
        }
    }

    fn allocate_definition(&mut self, prefix: &str) -> String {
        self.allocate_suffixed(prefix)
    }

    fn allocate_base(&mut self, base: &str) -> String {
        if self.is_free(base) {
            self.commit(base);
            return base.to_string();
        }
        self.allocate_suffixed(base)
    }
}

fn reserved_names(
    module_name: &str,
    obligations: &[Obligation],
    prelude: &LeanPrelude,
) -> BTreeSet<String> {
    let mut reserved = BTreeSet::new();
    insert_identity(&mut reserved, module_name);
    for obligation in obligations {
        for declaration in &obligation.declarations {
            match declaration {
                Declaration::Variable { name, .. } => insert_identity(&mut reserved, name),
                Declaration::Symbol(symbol) => {
                    insert_identity(&mut reserved, &symbol.name);
                    for parameter in &symbol.parameters {
                        insert_identity(&mut reserved, &parameter.name);
                    }
                }
            }
        }
    }
    for alias in &prelude.aliases {
        insert_identity(&mut reserved, &alias.alias);
        insert_identity(&mut reserved, &alias.target);
    }
    reserved
}

pub(crate) fn render_export(
    module_name: &str,
    obligations: &[Obligation],
    prelude: LeanPrelude,
) -> Result<LeanExport, ObligationError> {
    preflight(module_name, obligations, &prelude)?;

    let mut lines = Vec::new();
    for import in &prelude.imports {
        lines.push(format!("import {}", import.module));
    }
    if !prelude.imports.is_empty() {
        lines.push(String::new());
    }
    lines.push(format!("namespace {}", render_identifier(module_name)));
    lines.push(String::new());

    let reserved = reserved_names(module_name, obligations, &prelude);
    let mut allocator = NameAllocator::new(reserved);

    // Phase 2: allocate raw theorem bases in obligation order.
    let mut allocated_theorem_names = Vec::with_capacity(obligations.len());
    for obligation in obligations {
        let allocated = allocator.allocate_base(&theorem_base(&obligation.name));
        allocated_theorem_names.push(allocated);
    }

    // Phase 3: allocate private definitions as `<allocated theorem>__d<N>`.
    let mut allocated_definitions = Vec::with_capacity(obligations.len());
    for (obligation, theorem_name) in obligations.iter().zip(&allocated_theorem_names) {
        let mut defined_names = BTreeMap::new();
        for symbol in obligation.symbols() {
            if symbol.body.is_none() {
                continue;
            }
            let allocated = allocator.allocate_definition(theorem_name);
            defined_names.insert(symbol.name.clone(), allocated);
        }
        allocated_definitions.push(defined_names);
    }

    let mut emitted_symbols = BTreeSet::new();
    let mut emitted_aliases = BTreeSet::new();
    let mut theorems = Vec::with_capacity(obligations.len());
    for (obligation_index, obligation) in obligations.iter().enumerate() {
        let symbol_signatures = obligation
            .symbols()
            .map(|symbol| {
                (
                    symbol.name.clone(),
                    (
                        symbol
                            .parameters
                            .iter()
                            .map(|parameter| parameter.sort.clone())
                            .collect::<Vec<_>>(),
                        symbol.result.clone(),
                    ),
                )
            })
            .collect::<BTreeMap<String, (Vec<Sort>, Sort)>>();

        for symbol in obligation.symbols() {
            if symbol.body.is_some() {
                continue;
            }
            if !emitted_symbols.insert(symbol.name.clone()) {
                continue;
            }
            if let Some(declaration) = render_symbol_declaration(symbol)? {
                lines.push(declaration);
            }
            for alias in &prelude.aliases {
                if alias.target == symbol.name && emitted_aliases.insert(alias.alias.clone()) {
                    lines.push(format!(
                        "abbrev {} := {}",
                        render_identifier(&alias.alias),
                        render_identifier(&alias.target)
                    ));
                }
            }
        }

        let defined_names = &allocated_definitions[obligation_index];
        let ordered = obligation.definitions_in_order()?;
        let mut definition_lines = Vec::new();
        for symbol in ordered {
            let Some(body) = &symbol.body else {
                continue;
            };
            let Some(mangled) = defined_names.get(&symbol.name) else {
                continue;
            };
            let rendered_mangled = render_identifier(mangled);
            let mut line = format!("private def {rendered_mangled}");
            for parameter in &symbol.parameters {
                line.push_str(&format!(
                    " ({} : {})",
                    render_identifier(&parameter.name),
                    render_sort(&parameter.sort)?
                ));
            }
            let parameter_variables = symbol
                .parameters
                .iter()
                .map(|parameter| (parameter.name.clone(), parameter.sort.clone()))
                .collect::<BTreeMap<String, Sort>>();
            let body_names = LeanNames {
                prelude: &prelude,
                defined: defined_names,
                variables: &parameter_variables,
                symbols: &symbol_signatures,
            };
            let body_context = context_for_sort(&symbol.result)?;
            line.push_str(&format!(
                " : {} := {}",
                render_sort(&symbol.result)?,
                render_term(body, body_context, &body_names)?
            ));
            line.push_str(&format!(" -- {rendered_mangled} = {}", symbol.name));
            definition_lines.push(line);
        }
        lines.extend(definition_lines);

        let theorem_variables = obligation
            .variables()
            .filter_map(|declaration| match declaration {
                Declaration::Variable { name, sort } => Some((name.clone(), sort.clone())),
                Declaration::Symbol(_) => None,
            })
            .collect::<BTreeMap<String, Sort>>();
        let theorem_names = LeanNames {
            prelude: &prelude,
            defined: defined_names,
            variables: &theorem_variables,
            symbols: &symbol_signatures,
        };
        let theorem = LeanTheorem {
            obligation_name: obligation.name.clone(),
            theorem_name: allocated_theorem_names[obligation_index].clone(),
            property: obligation.property.into(),
            origin_summary: obligation.summary(),
            declaration_start_line: 0,
            declaration_end_line: 0,
        };
        let theorem_text = render_theorem(obligation, &theorem, &theorem_names, &mut allocator)?;

        lines.push(format!("-- property: {}", obligation.property));
        lines.push(format!("-- origin: {}", obligation.summary()));
        let theorem_start_line = lines.len() + 1;
        let theorem_line_count = theorem_text.lines().count();
        let theorem_end_line = theorem_start_line + theorem_line_count.saturating_sub(1);
        lines.extend(theorem_text.lines().map(str::to_string));
        lines.push(String::new());
        theorems.push(theorem.with_line_span(theorem_start_line, theorem_end_line));
    }

    lines.push(format!("end {}", render_identifier(module_name)));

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

fn render_symbol_declaration(
    symbol: &SymbolDeclaration,
) -> Result<Option<String>, ObligationError> {
    if symbol.body.is_some() {
        return Ok(None);
    }
    let name = render_identifier(&symbol.name);
    if symbol.parameters.is_empty() {
        return Ok(Some(format!(
            "opaque {} : {}",
            name,
            render_sort(&symbol.result)?
        )));
    }
    let mut parts = Vec::with_capacity(symbol.parameters.len() + 1);
    for parameter in &symbol.parameters {
        parts.push(render_sort(&parameter.sort)?.to_string());
    }
    parts.push(render_sort(&symbol.result)?.to_string());
    Ok(Some(format!("opaque {} : {}", name, parts.join(" → "))))
}

fn render_sort(sort: &Sort) -> Result<&'static str, ObligationError> {
    match sort {
        Sort::Bool => Ok("Bool"),
        Sort::Int => Ok("Int"),
        Sort::Real => Err(lean_unsupported(
            "sort Real has no supported Lean rendering",
        )),
        Sort::Named(name) => Err(lean_unsupported(format!(
            "named sort `{name}` has no declared Lean rendering"
        ))),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LeanContext {
    Prop,
    DataBool,
    DataInt,
}

fn context_for_sort(sort: &Sort) -> Result<LeanContext, ObligationError> {
    match sort {
        Sort::Bool => Ok(LeanContext::DataBool),
        Sort::Int => Ok(LeanContext::DataInt),
        Sort::Real => Err(lean_unsupported(
            "sort Real has no supported Lean rendering",
        )),
        Sort::Named(name) => Err(lean_unsupported(format!(
            "named sort `{name}` has no declared Lean rendering"
        ))),
    }
}

struct LeanNames<'a> {
    prelude: &'a LeanPrelude,
    defined: &'a BTreeMap<String, String>,
    variables: &'a BTreeMap<String, Sort>,
    symbols: &'a BTreeMap<String, (Vec<Sort>, Sort)>,
}

impl LeanNames<'_> {
    fn function_name(&self, name: &str) -> String {
        if let Some(mangled) = self.defined.get(name) {
            render_identifier(mangled)
        } else {
            self.prelude.symbol_name(name)
        }
    }

    fn variable_sort(&self, name: &str) -> Result<&Sort, ObligationError> {
        self.variables.get(name).ok_or_else(|| {
            lean_unsupported(format!(
                "variable `{name}` has no declared sort in this rendering environment"
            ))
        })
    }

    fn symbol_signature(&self, name: &str) -> Result<&(Vec<Sort>, Sort), ObligationError> {
        self.symbols
            .get(name)
            .ok_or_else(|| lean_unsupported(format!("symbol `{name}` has no declared signature")))
    }
}

fn render_theorem(
    obligation: &Obligation,
    theorem: &LeanTheorem,
    names: &LeanNames<'_>,
    allocator: &mut NameAllocator,
) -> Result<String, ObligationError> {
    let mut binders = Vec::new();
    for declaration in obligation.variables() {
        if let Declaration::Variable { name, sort } = declaration {
            binders.push(format!(
                "({} : {})",
                render_identifier(name),
                render_sort(sort)?
            ));
        }
    }
    let binders = binders.join(" ");

    let mut assumptions = Vec::new();
    for (idx, term) in obligation.assumptions.iter().enumerate() {
        let raw = allocator.allocate_base(&format!("h{}", idx + 1));
        let binder = render_identifier(&raw);
        let proposition = render_term(term, LeanContext::Prop, names)?;
        assumptions.push(format!("({binder} : {proposition})"));
    }
    let assumptions = assumptions.join(" ");

    let mut header = format!("theorem {}", render_identifier(&theorem.theorem_name));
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
        render_term(&obligation.conclusion, LeanContext::Prop, names)?
    ));
    header.push_str("\n  sorry");
    Ok(header)
}

enum LeanAction<'a> {
    Term(&'a Term, LeanContext),
    Text(&'static str),
    Owned(String),
}

fn supported_root_sort(sort: &Sort) -> Result<Sort, ObligationError> {
    match sort {
        Sort::Bool => Ok(Sort::Bool),
        Sort::Int => Ok(Sort::Int),
        _ => Err(lean_unsupported(
            "term sort has no supported Lean rendering",
        )),
    }
}

fn infer_term_sort(term: &Term, names: &LeanNames<'_>) -> Result<Sort, ObligationError> {
    match term {
        Term::Var(name) => supported_root_sort(names.variable_sort(name)?),
        Term::Bool(_) => Ok(Sort::Bool),
        Term::Int(_) => Ok(Sort::Int),
        Term::App { function, args } => {
            let (parameters, result) = names.symbol_signature(function)?;
            if parameters.len() != args.len() {
                return Err(lean_unsupported(format!(
                    "symbol `{function}` arity does not match application"
                )));
            }
            supported_root_sort(result)
        }
        Term::Arith { .. } => Ok(Sort::Int),
        Term::Eq(_, _) | Term::And(_) | Term::Or(_) | Term::Not(_) | Term::Implies(_, _) => {
            Ok(Sort::Bool)
        }
    }
}

fn render_term(
    term: &Term,
    root_context: LeanContext,
    names: &LeanNames<'_>,
) -> Result<String, ObligationError> {
    let mut out = String::new();
    let mut stack: Vec<LeanAction<'_>> = vec![LeanAction::Term(term, root_context)];
    while let Some(action) = stack.pop() {
        match action {
            LeanAction::Text(text) => out.push_str(text),
            LeanAction::Owned(text) => out.push_str(&text),
            LeanAction::Term(current, context) => match context {
                LeanContext::Prop => {
                    render_prop_step(current, &mut out, &mut stack, names)?;
                }
                LeanContext::DataBool => {
                    render_bool_data_step(current, &mut out, &mut stack, names)?;
                }
                LeanContext::DataInt => {
                    render_int_data_step(current, &mut out, &mut stack, names)?;
                }
            },
        }
    }
    Ok(out)
}

fn render_prop_step<'a>(
    current: &'a Term,
    out: &mut String,
    stack: &mut Vec<LeanAction<'a>>,
    names: &LeanNames<'_>,
) -> Result<(), ObligationError> {
    match current {
        Term::Bool(true) => out.push_str("True"),
        Term::Bool(false) => out.push_str("False"),
        Term::Eq(left, right) => {
            let operand_sort = infer_term_sort(left, names)?;
            let context = context_for_sort(&operand_sort)?;
            stack.push(LeanAction::Text(")"));
            stack.push(LeanAction::Term(right, context));
            stack.push(LeanAction::Text(" = "));
            stack.push(LeanAction::Term(left, context));
            stack.push(LeanAction::Text("("));
        }
        Term::And(terms) => match terms.as_slice() {
            [] => out.push_str("True"),
            [only] => stack.push(LeanAction::Term(only, LeanContext::Prop)),
            _ => {
                stack.push(LeanAction::Text(")"));
                for (index, item) in terms.iter().enumerate().rev() {
                    stack.push(LeanAction::Term(item, LeanContext::Prop));
                    if index > 0 {
                        stack.push(LeanAction::Text(" ∧ "));
                    }
                }
                stack.push(LeanAction::Text("("));
            }
        },
        Term::Or(terms) => match terms.as_slice() {
            [] => out.push_str("False"),
            [only] => stack.push(LeanAction::Term(only, LeanContext::Prop)),
            _ => {
                stack.push(LeanAction::Text(")"));
                for (index, item) in terms.iter().enumerate().rev() {
                    stack.push(LeanAction::Term(item, LeanContext::Prop));
                    if index > 0 {
                        stack.push(LeanAction::Text(" ∨ "));
                    }
                }
                stack.push(LeanAction::Text("("));
            }
        },
        Term::Not(inner) => {
            stack.push(LeanAction::Text(")"));
            stack.push(LeanAction::Term(inner, LeanContext::Prop));
            stack.push(LeanAction::Text("(¬"));
        }
        Term::Implies(left, right) => {
            stack.push(LeanAction::Text(")"));
            stack.push(LeanAction::Term(right, LeanContext::Prop));
            stack.push(LeanAction::Text(" → "));
            stack.push(LeanAction::Term(left, LeanContext::Prop));
            stack.push(LeanAction::Text("("));
        }
        Term::Var(name) => {
            let sort = names.variable_sort(name)?;
            if *sort == Sort::Bool {
                out.push('(');
                out.push_str(&render_identifier(name));
                out.push_str(" = true)");
            } else {
                return Err(lean_unsupported(format!(
                    "term `{name}` is not a proposition"
                )));
            }
        }
        Term::App { function, args } => {
            let (parameters, result) = names.symbol_signature(function)?;
            if parameters.len() != args.len() {
                return Err(lean_unsupported(format!(
                    "symbol `{function}` arity does not match application"
                )));
            }
            if *result != Sort::Bool {
                return Err(lean_unsupported(format!(
                    "application of `{function}` returns {:?}, not a proposition",
                    result
                )));
            }
            stack.push(LeanAction::Text(" = true)"));
            stack.push(LeanAction::Term(current, LeanContext::DataBool));
            stack.push(LeanAction::Text("("));
        }
        Term::Int(_) | Term::Arith { .. } => {
            return Err(lean_unsupported(
                "integer arithmetic cannot be used directly as a proposition",
            ));
        }
    }
    Ok(())
}

fn push_application<'a>(
    function: &str,
    args: &'a [Term],
    parameters: &[Sort],
    names: &LeanNames<'_>,
    out: &mut String,
    stack: &mut Vec<LeanAction<'a>>,
) -> Result<(), ObligationError> {
    if parameters.len() != args.len() {
        return Err(lean_unsupported(format!(
            "symbol `{function}` arity does not match application"
        )));
    }
    let function_name = names.function_name(function);
    if args.is_empty() {
        out.push_str(&function_name);
        return Ok(());
    }
    stack.push(LeanAction::Text(")"));
    for (arg, parameter_sort) in args.iter().zip(parameters.iter()).rev() {
        let context = context_for_sort(parameter_sort)?;
        stack.push(LeanAction::Term(arg, context));
        stack.push(LeanAction::Text(" "));
    }
    stack.push(LeanAction::Owned(format!("({function_name}")));
    Ok(())
}

fn render_bool_data_step<'a>(
    current: &'a Term,
    out: &mut String,
    stack: &mut Vec<LeanAction<'a>>,
    names: &LeanNames<'_>,
) -> Result<(), ObligationError> {
    match current {
        Term::Bool(true) => out.push_str("true"),
        Term::Bool(false) => out.push_str("false"),
        Term::Var(name) => {
            if *names.variable_sort(name)? != Sort::Bool {
                return Err(lean_unsupported(format!(
                    "variable `{name}` is not Bool data"
                )));
            }
            out.push_str(&render_identifier(name));
        }
        Term::App { function, args } => {
            let (parameters, result) = names.symbol_signature(function)?;
            if *result != Sort::Bool {
                return Err(lean_unsupported(format!(
                    "application of `{function}` does not return Bool data"
                )));
            }
            push_application(function, args, parameters, names, out, stack)?;
        }
        Term::Eq(_, _) | Term::And(_) | Term::Or(_) | Term::Not(_) | Term::Implies(_, _) => {
            return Err(lean_unsupported(
                "proposition forms cannot appear in Bool data",
            ));
        }
        Term::Int(_) | Term::Arith { .. } => {
            return Err(lean_unsupported("integer terms cannot appear in Bool data"));
        }
    }
    Ok(())
}

fn render_int_data_step<'a>(
    current: &'a Term,
    out: &mut String,
    stack: &mut Vec<LeanAction<'a>>,
    names: &LeanNames<'_>,
) -> Result<(), ObligationError> {
    match current {
        Term::Int(value) => {
            out.push('(');
            out.push_str(&value.to_string());
            out.push_str(" : Int)");
        }
        Term::Var(name) => {
            if *names.variable_sort(name)? != Sort::Int {
                return Err(lean_unsupported(format!(
                    "variable `{name}` is not Int data"
                )));
            }
            out.push_str(&render_identifier(name));
        }
        Term::App { function, args } => {
            let (parameters, result) = names.symbol_signature(function)?;
            if *result != Sort::Int {
                return Err(lean_unsupported(format!(
                    "application of `{function}` does not return Int data"
                )));
            }
            push_application(function, args, parameters, names, out, stack)?;
        }
        Term::Arith { op, args } => match op {
            ArithOp::Add | ArithOp::Sub | ArithOp::Mul => {
                if args.len() != 2 {
                    return Err(lean_unsupported("binary arithmetic arity mismatch"));
                }
                let separator = match op {
                    ArithOp::Add => " + ",
                    ArithOp::Sub => " - ",
                    ArithOp::Mul => " * ",
                    ArithOp::Neg => unreachable!(),
                };
                stack.push(LeanAction::Text(")"));
                stack.push(LeanAction::Term(&args[1], LeanContext::DataInt));
                stack.push(LeanAction::Text(separator));
                stack.push(LeanAction::Term(&args[0], LeanContext::DataInt));
                stack.push(LeanAction::Text("("));
            }
            ArithOp::Neg => {
                if args.len() != 1 {
                    return Err(lean_unsupported("unary arithmetic arity mismatch"));
                }
                stack.push(LeanAction::Text(")"));
                stack.push(LeanAction::Term(&args[0], LeanContext::DataInt));
                stack.push(LeanAction::Text("(- "));
            }
        },
        Term::Bool(_)
        | Term::Eq(_, _)
        | Term::And(_)
        | Term::Or(_)
        | Term::Not(_)
        | Term::Implies(_, _) => {
            return Err(lean_unsupported(
                "propositional terms cannot appear in Int data",
            ));
        }
    }
    Ok(())
}

fn render_identifier(name: &str) -> String {
    format!("«{}»", name)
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
            theorem_name: theorem_base(&obligation.name),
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
        assert!(text.contains("namespace «KarpalVerify»"));
        assert!(text.contains("theorem «sum_commutative»"));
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
            "«KarpalVerify».«sum_assoc»"
        );
        assert!(export.theorems[0].declaration_start_line > 0);
        assert!(
            export.theorems[0].declaration_end_line >= export.theorems[0].declaration_start_line
        );
        assert!(export.source.contains("theorem «sum_assoc»"));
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

        let prelude = LeanPrelude::new().with_alias("sym_combine_op", "combine-op");
        let export =
            export_with_prelude("KarpalVerify", &[obligation], prelude).expect("valid obligation");
        assert_eq!(export.prelude.aliases.len(), 1);
        assert_eq!(export.prelude.aliases[0].alias, "sym_combine_op");
        assert_eq!(export.prelude.aliases[0].target, "combine-op");
        let opaque = export
            .source
            .find("opaque «combine-op» : Int → Int → Int")
            .expect("opaque declaration");
        let abbrev = export
            .source
            .find("abbrev «sym_combine_op» := «combine-op»")
            .expect("alias declaration");
        assert!(opaque < abbrev);
        assert!(
            export
                .source
                .contains("((«sym_combine_op» «a» «b») = («sym_combine_op» «b» «a»))")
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
        assert!(text.starts_with("import Mathlib\n\nnamespace «KarpalVerify»"));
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
