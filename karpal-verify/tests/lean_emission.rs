// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(any(feature = "std", feature = "alloc"))]

use karpal_proof::IsAssociative;
use karpal_verify::{
    Lean4, LeanPrelude, Obligation, ObligationBundle, ObligationError, Origin, Sort,
    SymbolDeclaration, Term, VerificationTier, export_lean_bundle, export_lean_module,
    export_with_prelude,
};

fn origin() -> Origin {
    Origin::new("karpal-verify-tests", "lean_emission")
}

fn goal(name: &str, conclusion: Term) -> Obligation {
    Obligation::for_property::<IsAssociative>(
        name,
        origin(),
        VerificationTier::External,
        conclusion,
    )
}

fn sym(name: &str) -> Term {
    Term::app(name, [])
}

fn consti(name: &str, value: i64) -> SymbolDeclaration {
    SymbolDeclaration::constant_defined(name, Sort::Int, Term::int(value))
}

fn private_def_names(source: &str) -> Vec<String> {
    source
        .lines()
        .filter_map(|line| {
            line.trim_start()
                .strip_prefix("private def ")
                .map(|rest| rest.split_whitespace().next().unwrap().to_string())
        })
        .collect()
}

#[test]
fn a_binder_cannot_shadow_a_generated_definition() {
    let obligation = goal("demo", Term::eq(sym("k"), Term::var("demo__k")))
        .with_variable("demo__k", Sort::Int)
        .with_symbol(consti("k", 1));
    assert_eq!(obligation.validate(), Ok(()));

    let source =
        export_lean_module("M", std::slice::from_ref(&obligation)).expect("valid Lean export");

    let def_names = private_def_names(&source);
    assert_eq!(def_names.len(), 1, "expected one definition:\n{source}");
    let def_name = &def_names[0];
    assert_ne!(def_name, "«demo__k»");

    let theorem_line = source
        .lines()
        .find(|line| line.trim_start().starts_with("theorem «demo» "))
        .unwrap_or_else(|| panic!("missing theorem line:\n{source}"));
    assert!(
        theorem_line.contains("(«demo__k» : Int)"),
        "binder must stay in the theorem header:\n{source}"
    );
    let conclusion = theorem_line
        .split(") : ")
        .nth(1)
        .unwrap_or_else(|| panic!("missing theorem conclusion:\n{source}"))
        .strip_suffix(" := by")
        .unwrap_or_else(|| panic!("missing proof header:\n{source}"));
    // The renderer now gives the root equality exactly one outer pair;
    // strip that one pair before the existing distinct-side assertions.
    let conclusion = if conclusion.starts_with('(') && conclusion.ends_with(')') {
        &conclusion[1..conclusion.len() - 1]
    } else {
        conclusion
    };
    let (lhs, rhs) = conclusion
        .split_once(" = ")
        .unwrap_or_else(|| panic!("conclusion must be an equation:\n{source}"));
    assert_eq!(lhs, def_name, "{source}");
    assert_eq!(rhs, "«demo__k»", "{source}");
    assert_ne!(
        lhs, rhs,
        "the two sides of the theorem must be distinct identifiers:\n{source}"
    );
    let binder = "«demo__k»";
    assert!(
        !def_names.iter().any(|name| name == binder),
        "generated definition `{binder}` shadows binder:\n{source}"
    );
    let def_position = source
        .find(&format!("private def {def_name}"))
        .expect("definition line");
    let theorem_position = source.find("theorem «demo»").expect("theorem line");
    assert!(def_position < theorem_position, "{source}");
}

#[test]
fn generated_definition_names_are_injective() {
    // (theorem a, symbol b__c) and (theorem a__b, symbol c) used to mangle to
    // the same `a__b__c`.
    let first = goal("a", Term::eq(sym("b__c"), Term::int(1))).with_symbol(consti("b__c", 1));
    let second = goal("a__b", Term::eq(sym("c"), Term::int(1))).with_symbol(consti("c", 1));
    let bundle = ObligationBundle::new("injective", origin())
        .with(first)
        .with(second);
    assert_eq!(bundle.validate(), Ok(()));
    let source = export_lean_bundle("M", &bundle).expect("bundle exports");
    let def_names = private_def_names(&source);
    assert_eq!(def_names.len(), 2, "{source}");
    assert_ne!(def_names[0], def_names[1], "{source}");

    // Two definitions in one theorem must also get distinct indices.
    let two_in_one = goal("demo", Term::eq(sym("first"), sym("second")))
        .with_symbol(consti("first", 1))
        .with_symbol(consti("second", 2));
    assert_eq!(two_in_one.validate(), Ok(()));
    let source =
        export_lean_module("M", std::slice::from_ref(&two_in_one)).expect("valid Lean export");
    let def_names = private_def_names(&source);
    assert_eq!(def_names.len(), 2, "{source}");
    assert_ne!(def_names[0], def_names[1], "{source}");
    for name in &def_names {
        let suffix = name
            .strip_prefix("«demo__d")
            .and_then(|rest| rest.strip_suffix("»"))
            .unwrap_or_else(|| panic!("definition `{name}` lacks «demo__d<N>»:\n{source}"));
        assert!(
            suffix.chars().all(|ch| ch.is_ascii_digit()) && !suffix.is_empty(),
            "definition `{name}` lacks a numeric index:\n{source}"
        );
    }

    // The same (theorem, symbol) definition declared twice is interned once.
    let repeated = goal("a", Term::eq(sym("b"), Term::int(1)))
        .with_symbol(consti("b", 1))
        .with_symbol(consti("b", 1));
    assert_eq!(repeated.validate(), Ok(()));
    let source =
        export_lean_module("M", std::slice::from_ref(&repeated)).expect("valid Lean export");
    let def_names = private_def_names(&source);
    assert_eq!(def_names.len(), 1, "{source}");
}

#[test]
fn generated_names_skip_every_reserved_name() {
    let obligation = goal("demo", Term::eq(sym("k"), Term::var("demo__d0")))
        .with_variable("demo__d0", Sort::Int)
        .with_variable("demo__d1", Sort::Int)
        .with_symbol(consti("k", 1));
    assert_eq!(obligation.validate(), Ok(()));

    let source =
        export_lean_module("M", std::slice::from_ref(&obligation)).expect("valid Lean export");
    let def_names = private_def_names(&source);
    assert_eq!(def_names.len(), 1, "{source}");
    assert_ne!(def_names[0], "«demo__d0»", "{source}");
    assert_ne!(def_names[0], "«demo__d1»", "{source}");
    assert_eq!(def_names[0], "«demo__d2»", "{source}");
}

#[test]
fn aliases_reference_only_emitted_definitions() {
    // A defined symbol with a non-Lean name is emitted under a generated
    // private definition; no `«a-b»` declaration exists, so no abbrev may name
    // it.
    let special = goal("test", Term::eq(sym("a-b"), Term::int(1))).with_symbol(consti("a-b", 1));
    assert_eq!(special.validate(), Ok(()));
    let source =
        export_lean_module("M", std::slice::from_ref(&special)).expect("valid Lean export");
    assert!(
        !source
            .lines()
            .any(|line| line.trim_start().starts_with("abbrev ")),
        "no alias may be emitted for a generated definition:\n{source}"
    );

    // An opaque non-Lean constant is declared under its rendered name, and the
    // alias must follow that declaration.
    let opaque = goal("opaque_case", Term::eq(sym("a-b"), Term::int(1)))
        .with_symbol(SymbolDeclaration::constant("a-b", Sort::Int));
    assert_eq!(opaque.validate(), Ok(()));
    let prelude = LeanPrelude::new().with_alias("sym_a_b", "a-b");
    let source = export_with_prelude("M", std::slice::from_ref(&opaque), prelude)
        .expect("valid Lean export")
        .source;
    let lines: Vec<&str> = source.lines().collect();
    let opaque_line = lines
        .iter()
        .position(|line| line.trim() == "opaque «a-b» : Int")
        .unwrap_or_else(|| panic!("missing opaque declaration:\n{source}"));
    let abbrev_line = lines
        .iter()
        .position(|line| line.trim() == "abbrev «sym_a_b» := «a-b»")
        .unwrap_or_else(|| panic!("missing opaque alias:\n{source}"));
    assert!(
        opaque_line < abbrev_line,
        "alias must follow the declaration it aliases:\n{source}"
    );
    for (index, line) in lines.iter().enumerate() {
        let Some(target) = line.trim().strip_prefix("abbrev ").and_then(|rest| {
            rest.split_once(" := ")
                .map(|(_, target)| target.to_string())
        }) else {
            continue;
        };
        let declared_before = lines[..index]
            .iter()
            .any(|earlier| earlier.trim().starts_with(&format!("opaque {target} ")));
        assert!(
            declared_before,
            "alias `{line}` names an undeclared or later symbol:\n{source}"
        );
    }
    assert!(
        source.contains("(«sym_a_b» = (1 : Int))"),
        "application must use the explicit alias:\n{source}"
    );

    // An explicit prelude may alias a defined symbol too; the alias must
    // still not be emitted, because the definition is emitted under its
    // generated name and no `«a-b»` declaration exists.
    let explicit =
        goal("explicit", Term::eq(sym("a-b"), Term::int(1))).with_symbol(consti("a-b", 1));
    assert_eq!(explicit.validate(), Ok(()));
    let prelude = LeanPrelude::new().with_alias("sym_a_b", "a-b");
    let source = export_with_prelude("M", std::slice::from_ref(&explicit), prelude)
        .expect("valid Lean export")
        .source;
    assert!(
        !source
            .lines()
            .any(|line| line.trim_start().starts_with("abbrev ")),
        "no alias may be emitted for a generated definition under an explicit prelude:\n{source}"
    );
    assert!(
        source.contains("private def «explicit__d0» : Int := (1 : Int) -- «explicit__d0» = a-b"),
        "{source}"
    );
}

#[test]
fn lean4_bundle_facades_validate() {
    let obligation = goal("demo", Term::bool(true));
    let twice = ObligationBundle::new("set", origin())
        .with(obligation.clone())
        .with(obligation);
    let expected = ObligationError::DuplicateDeclaration {
        name: "demo".to_string(),
    };
    assert_eq!(twice.validate(), Err(expected.clone()));

    assert_eq!(
        Lean4::export_bundle("M", &twice).map(|_| ()),
        Err(expected.clone())
    );
    assert_eq!(
        Lean4::export_bundle_structured("M", &twice).map(|_| ()),
        Err(expected.clone())
    );
    assert_eq!(export_lean_bundle("M", &twice).map(|_| ()), Err(expected));
}
