// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(any(feature = "std", feature = "alloc"))]

use karpal_proof::IsAssociative;
#[cfg(feature = "std")]
use karpal_verify::LeanManifest;
use karpal_verify::{
    ArithOp, Lean4, LeanExport, LeanPrelude, Obligation, ObligationError, Origin, Parameter, Sort,
    SymbolDeclaration, Term, VerificationTier, export, export_lean_module,
    export_module_with_prelude, export_with_prelude,
};

fn origin() -> Origin {
    Origin::new("karpal-verify-tests", "lean_soundness")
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

fn unsupported_lean(result: Result<impl core::fmt::Debug, ObligationError>) -> bool {
    matches!(
        result,
        Err(ObligationError::UnsupportedExport {
            backend: "lean",
            ..
        })
    )
}

fn theorem_lines(source: &str) -> Vec<&str> {
    source
        .lines()
        .filter(|line| line.trim_start().starts_with("theorem "))
        .collect()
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

fn assert_metadata(exported: &LeanExport, expected: &[(&str, &str, &str)]) {
    assert_eq!(
        exported.theorems.len(),
        expected.len(),
        "{}",
        exported.source
    );
    let lines: Vec<&str> = exported.source.lines().collect();
    let physical_headers: Vec<(usize, &str)> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.starts_with("theorem "))
        .map(|(index, line)| (index + 1, *line))
        .collect();
    assert_eq!(
        physical_headers.len(),
        expected.len(),
        "{}",
        exported.source
    );
    for (index, (obligation_name, theorem_name, witness_ref)) in expected.iter().enumerate() {
        let theorem = &exported.theorems[index];
        assert_eq!(theorem.obligation_name, *obligation_name);
        assert_eq!(theorem.theorem_name, *theorem_name);
        assert_eq!(theorem.witness_ref("M"), *witness_ref);
        assert_eq!(
            exported
                .theorem_for_obligation(obligation_name)
                .map(|found| found.theorem_name.as_str()),
            Some(*theorem_name)
        );
        let (header_line, header_text) = physical_headers[index];
        assert_eq!(theorem.declaration_start_line, header_line);
        assert_eq!(theorem.declaration_end_line, header_line + 1);
        assert!(
            header_text.starts_with(&format!("theorem «{theorem_name}» ")),
            "unexpected header {header_text:?} for {obligation_name}"
        );
        assert_eq!(
            lines[theorem.declaration_end_line - 1].trim(),
            "sorry",
            "proof line for {obligation_name}"
        );
        assert!(theorem.contains_line(header_line));
        assert!(theorem.contains_line(theorem.declaration_end_line));
        assert!(!theorem.contains_line(theorem.declaration_end_line + 1));
    }
    for pair in exported.theorems.windows(2) {
        assert!(
            pair[0].declaration_end_line < pair[1].declaration_start_line,
            "spans not separated: {:?} then {:?}",
            pair[0],
            pair[1]
        );
    }
}

fn single_conclusion(term: Term) -> String {
    let obligation = goal("t", term);
    let exported = export("M", std::slice::from_ref(&obligation)).expect("valid Lean exported");
    let line = theorem_lines(&exported.source)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("missing theorem line:\n{}", exported.source));
    let conclusion = line
        .strip_prefix("theorem «t» : ")
        .unwrap_or_else(|| panic!("unexpected theorem header: {line}"))
        .strip_suffix(" := by")
        .unwrap_or_else(|| panic!("missing proof suffix: {line}"));
    conclusion.to_string()
}

#[test]
fn opaque_names_do_not_collapse_or_capture_through_automatic_aliases() {
    let pair = goal("alpha", Term::eq(sym("a-b"), sym("a+b")))
        .with_symbol(SymbolDeclaration::constant("a-b", Sort::Int))
        .with_symbol(SymbolDeclaration::constant("a+b", Sort::Int));
    assert_eq!(pair.validate(), Ok(()));
    let exported = export("M", std::slice::from_ref(&pair)).expect("valid opaque pair");
    assert!(
        exported.prelude.aliases.is_empty(),
        "{:?}",
        exported.prelude
    );
    assert!(!exported.source.contains("abbrev "), "{}", exported.source);
    assert!(
        exported.source.contains("opaque «a-b» : Int"),
        "{}",
        exported.source
    );
    assert!(
        exported.source.contains("opaque «a+b» : Int"),
        "{}",
        exported.source
    );
    assert!(
        exported
            .source
            .contains("theorem «alpha» : («a-b» = «a+b») := by"),
        "{}",
        exported.source
    );

    let captured = goal("beta", Term::eq(sym("a-b"), Term::var("sym_a_b")))
        .with_symbol(SymbolDeclaration::constant("a-b", Sort::Int))
        .with_variable("sym_a_b", Sort::Int);
    assert_eq!(captured.validate(), Ok(()));
    let exported = export("M", std::slice::from_ref(&captured)).expect("valid capture fixture");
    assert!(exported.prelude.aliases.is_empty());
    assert!(!exported.source.contains("abbrev "), "{}", exported.source);
    let line = theorem_lines(&exported.source)[0];
    assert!(line.contains("(«sym_a_b» : Int)"), "{line}");
    assert!(line.contains("(«a-b» = «sym_a_b»)"), "{line}");
    assert!(!line.contains("(«sym_a_b» = «sym_a_b»)"), "{line}");
}

#[test]
fn lean_identifier_domain_is_non_lossy_and_keyword_safe() {
    // Variables.
    for bad in ["x»", "_"] {
        let obligation = goal("bad_var", Term::bool(true)).with_variable(bad, Sort::Int);
        assert_eq!(obligation.validate(), Ok(()));
        assert!(
            unsupported_lean(export_lean_module("M", &[obligation])),
            "variable `{bad}` must be refused"
        );
    }
    let accepted =
        goal("var_ok", Term::eq(Term::var("x_"), Term::int(0))).with_variable("x_", Sort::Int);
    let source = export_lean_module("M", &[accepted]).expect("x_ is admitted");
    assert!(source.contains("(«x_» : Int)"), "{source}");
    assert!(source.contains("(«x_» = (0 : Int))"), "{source}");

    // Positive leading-digit and keyword theorem variables, with exact
    // binder and reference forms.
    let keyword_variables = goal(
        "keyword_variables",
        Term::eq(Term::var("1law"), Term::var("match")),
    )
    .with_variable("1law", Sort::Int)
    .with_variable("match", Sort::Int);
    assert_eq!(keyword_variables.validate(), Ok(()));
    let exported = export("M", &[keyword_variables]).expect("quoted theorem variables");
    let line = theorem_lines(&exported.source)[0].trim();
    assert_eq!(
        line,
        "theorem «keyword_variables» («1law» : Int) («match» : Int) : («1law» = «match») := by"
    );
    assert!(
        !exported.source.contains("(1law : Int)"),
        "{}",
        exported.source
    );
    assert!(
        !exported.source.contains("(match : Int)"),
        "{}",
        exported.source
    );
    assert!(
        !exported.source.contains("(1law = «match»)"),
        "{}",
        exported.source
    );

    // Missing Lean keywords are quoted in bindings and references alike.
    for keyword in [
        "have",
        "show",
        "from",
        "suffices",
        "unsafe",
        "noncomputable",
        "nomatch",
        "haveI",
        "letI",
        "initialize",
        "include",
        "omit",
        "try",
        "catch",
        "finally",
        "break",
        "continue",
    ] {
        let rendered = format!("«{keyword}»");
        let variable = goal("keyword_var", Term::eq(Term::var(keyword), Term::int(0)))
            .with_variable(keyword, Sort::Int);
        assert_eq!(variable.validate(), Ok(()));
        let exported = export("M", &[variable]).expect("quoted keyword variable");
        let line = theorem_lines(&exported.source)[0].trim();
        assert_eq!(
            line,
            format!("theorem «keyword_var» ({rendered} : Int) : ({rendered} = (0 : Int)) := by")
        );
        assert!(
            !line.contains(&format!("({keyword} : Int)")),
            "bare keyword binding: {line}"
        );
        assert!(
            !line.contains(&format!("({keyword} =")),
            "bare keyword reference: {line}"
        );

        let parameter = goal("keyword_param", Term::eq(sym("k"), Term::int(0)))
            .with_symbol(SymbolDeclaration::function_defined(
                "f",
                vec![Parameter {
                    name: keyword.into(),
                    sort: Sort::Int,
                }],
                Sort::Int,
                Term::var(keyword),
            ))
            .with_symbol(SymbolDeclaration::constant("k", Sort::Int));
        assert_eq!(parameter.validate(), Ok(()));
        let source = export_lean_module("M", &[parameter]).expect("quoted keyword parameter");
        assert!(
            source.contains(&format!(
                "private def «keyword_param__d0» ({rendered} : Int) : Int := {rendered}"
            )),
            "{source}"
        );
        assert!(!source.contains(&format!("({keyword} : Int)")), "{source}");

        let opaque = goal("keyword_opaque", Term::eq(sym(keyword), Term::int(0)))
            .with_symbol(SymbolDeclaration::constant(keyword, Sort::Int));
        assert_eq!(opaque.validate(), Ok(()));
        let source = export_lean_module("M", &[opaque]).expect("quoted keyword opaque");
        assert!(
            source.contains(&format!("opaque {rendered} : Int")),
            "{source}"
        );
        assert!(
            source.contains(&format!("({rendered} = (0 : Int))")),
            "{source}"
        );
        assert!(
            !source.contains(&format!("opaque {keyword} : Int")),
            "{source}"
        );

        let theorem =
            export("M", &[goal(keyword, Term::bool(true))]).expect("quoted keyword theorem");
        assert!(
            theorem
                .source
                .contains(&format!("theorem {rendered} : True := by")),
            "{}",
            theorem.source
        );
        assert_eq!(
            theorem.theorems[0].witness_ref("M"),
            format!("«M».{rendered}")
        );
    }

    // Definition parameters.
    for bad in ["x»", "_"] {
        let obligation =
            goal("bad_param", Term::bool(true)).with_symbol(SymbolDeclaration::function_defined(
                "f",
                vec![Parameter {
                    name: bad.into(),
                    sort: Sort::Int,
                }],
                Sort::Int,
                Term::var(bad),
            ));
        assert_eq!(obligation.validate(), Ok(()));
        assert!(
            unsupported_lean(export_lean_module("M", &[obligation])),
            "parameter `{bad}` must be refused"
        );
    }
    let param = goal("param_ok", Term::eq(sym("k"), Term::int(0)))
        .with_symbol(SymbolDeclaration::function_defined(
            "f",
            vec![Parameter {
                name: "x_".into(),
                sort: Sort::Int,
            }],
            Sort::Int,
            Term::var("x_"),
        ))
        .with_symbol(SymbolDeclaration::constant("k", Sort::Int));
    let source = export_lean_module("M", &[param]).expect("definition parameter x_ admitted");
    assert!(
        source.contains("private def «param_ok__d0» («x_» : Int) : Int := «x_»"),
        "{source}"
    );

    let quoted_param =
        goal("param_quoted", Term::bool(true)).with_symbol(SymbolDeclaration::function_defined(
            "f",
            vec![
                Parameter {
                    name: "1law".into(),
                    sort: Sort::Int,
                },
                Parameter {
                    name: "match".into(),
                    sort: Sort::Int,
                },
            ],
            Sort::Int,
            Term::var("1law"),
        ));
    let source = export_lean_module("M", &[quoted_param]).expect("quoted parameters");
    assert!(
        source.contains(
            "private def «param_quoted__d0» («1law» : Int) («match» : Int) : Int := «1law»"
        ),
        "{source}"
    );

    // Opaque names.
    for bad in ["x»", "_"] {
        let obligation = goal("bad_opaque", Term::eq(sym(bad), Term::int(0)))
            .with_symbol(SymbolDeclaration::constant(bad, Sort::Int));
        assert_eq!(obligation.validate(), Ok(()));
        assert!(
            unsupported_lean(export_lean_module("M", &[obligation])),
            "opaque `{bad}` must be refused"
        );
    }
    let opaque_ok = goal("opaque_ok", Term::eq(sym("x_"), Term::int(0)))
        .with_symbol(SymbolDeclaration::constant("x_", Sort::Int));
    let source = export_lean_module("M", &[opaque_ok]).expect("x_ opaque admitted");
    assert!(source.contains("opaque «x_» : Int"), "{source}");
    for (name, rendered) in [("1law", "«1law»"), ("match", "«match»")] {
        let obligation = goal("opaque_quoted", Term::eq(sym(name), Term::int(0)))
            .with_symbol(SymbolDeclaration::constant(name, Sort::Int));
        let source = export_lean_module("M", &[obligation]).expect("quoted opaque name");
        assert!(
            source.contains(&format!("opaque {rendered} : Int")),
            "{source}"
        );
        assert!(
            !source.contains(&format!("opaque {name} : Int")),
            "{source}"
        );
    }

    // Explicit aliases.
    let alias_target = |alias: &str| {
        let obligation = goal("alias_case", Term::eq(sym("k"), Term::int(0)))
            .with_symbol(SymbolDeclaration::constant("k", Sort::Int));
        let prelude = LeanPrelude::new().with_alias(alias, "k");
        export_with_prelude("M", std::slice::from_ref(&obligation), prelude)
    };
    for bad in [
        "x»", "_", "_root_", "False", "True", "Bool", "Int", "Prop", "«s»",
    ] {
        assert!(
            unsupported_lean(alias_target(bad)),
            "alias `{bad}` must be refused"
        );
    }
    for (alias, rendered) in [("1law", "«1law»"), ("match", "«match»"), ("x_", "«x_»")] {
        let exported = alias_target(alias).expect("quoted alias admitted");
        assert!(
            exported
                .source
                .contains(&format!("abbrev {rendered} := «k»")),
            "{}",
            exported.source
        );
        assert!(
            exported
                .source
                .contains(&format!("({rendered} = (0 : Int))")),
            "{}",
            exported.source
        );
    }

    // Theorem names.
    assert!(
        unsupported_lean(export("M", &[goal("x»", Term::bool(true))])),
        "theorem base x» must be refused"
    );
    let underscore =
        export("M", &[goal("_", Term::bool(true))]).expect("_ theorem base falls back");
    assert_eq!(underscore.theorems[0].theorem_name, "theorem");
    assert!(
        underscore.source.contains("theorem «theorem»"),
        "{}",
        underscore.source
    );
    for (name, rendered) in [("1law", "«1law»"), ("match", "«match»")] {
        let exported = export("M", &[goal(name, Term::bool(true))]).expect("quoted theorem name");
        assert_eq!(exported.theorems[0].theorem_name, name);
        assert!(
            exported.source.contains(&format!("theorem {rendered} ")),
            "{}",
            exported.source
        );
        assert!(
            !exported.source.contains(&format!("theorem {name} ")),
            "{}",
            exported.source
        );
        assert_eq!(
            exported.theorems[0].witness_ref("M"),
            format!("«M».{rendered}")
        );
    }
    let x_control = export("M", &[goal("x_", Term::bool(true))]).expect("x_ theorem name admitted");
    assert_eq!(x_control.theorems[0].theorem_name, "x_");
    assert_eq!(x_control.theorems[0].witness_ref("M"), "«M».«x_»");
    assert!(
        x_control.source.contains("theorem «x_» : True := by"),
        "{}",
        x_control.source
    );
    assert!(
        !x_control.source.contains("theorem x_ :"),
        "{}",
        x_control.source
    );

    // Built-ins are refused at every binding position, not merely quoted.
    for builtin in [
        "True", "False", "Bool", "Int", "Rat", "Prop", "Type", "Sort", "_root_",
    ] {
        let variable = goal("builtin_var", Term::var(builtin)).with_variable(builtin, Sort::Bool);
        assert_eq!(variable.validate(), Ok(()));
        assert!(
            unsupported_lean(export_lean_module("M", &[variable])),
            "builtin variable `{builtin}` must be refused"
        );
        let opaque = goal("builtin_symbol", Term::bool(true))
            .with_symbol(SymbolDeclaration::constant(builtin, Sort::Int));
        assert!(
            unsupported_lean(export_lean_module("M", &[opaque])),
            "builtin symbol `{builtin}` must be refused"
        );
        let parameter = goal("builtin_param", Term::bool(true)).with_symbol(
            SymbolDeclaration::function_defined(
                "f",
                vec![Parameter {
                    name: builtin.into(),
                    sort: Sort::Int,
                }],
                Sort::Int,
                Term::var(builtin),
            ),
        );
        assert!(
            unsupported_lean(export_lean_module("M", &[parameter])),
            "builtin parameter `{builtin}` must be refused"
        );
        assert!(
            unsupported_lean(export("M", &[goal(builtin, Term::bool(true))])),
            "builtin theorem base `{builtin}` must be refused"
        );
        assert!(
            unsupported_lean(export_lean_module(builtin, &[goal("ok", Term::bool(true))])),
            "builtin module `{builtin}` must be refused"
        );
    }
    let false_binder = goal("false_binder", Term::bool(false)).with_variable("False", Sort::Bool);
    assert_eq!(false_binder.validate(), Ok(()));
    let false_result = export_lean_module("M", &[false_binder]);
    assert!(
        matches!(
            false_result,
            Err(ObligationError::UnsupportedExport {
                backend: "lean",
                ..
            })
        ),
        "False : Bool must be a typed refusal, not quoted: {false_result:?}"
    );

    // Keyword theorem prefixes with definitions and quoted module witnesses/manifests.
    for (prefix, rendered_theorem, rendered_def) in [
        ("1law", "«1law»", "«1law__d0»"),
        ("match", "«match»", "«match__d0»"),
    ] {
        let obligation = goal(prefix, Term::eq(sym("k"), Term::int(0))).with_symbol(
            SymbolDeclaration::constant_defined("k", Sort::Int, Term::int(1)),
        );
        let exported = export("M", std::slice::from_ref(&obligation)).expect("keyword prefix");
        assert!(
            exported
                .source
                .contains(&format!("private def {rendered_def} : Int := (1 : Int)")),
            "{}",
            exported.source
        );
        assert!(
            exported
                .source
                .contains(&format!("theorem {rendered_theorem} ")),
            "{}",
            exported.source
        );
        assert!(
            exported
                .source
                .contains(&format!("({rendered_def} = (0 : Int))")),
            "{}",
            exported.source
        );
        assert_eq!(
            exported.theorems[0].witness_ref("M"),
            format!("«M».{rendered_theorem}")
        );
    }

    let module_export = export("1law", &[goal("foo", Term::bool(true))]).expect("quoted module");
    assert_eq!(module_export.module_name, "1law");
    assert!(
        module_export.source.contains("namespace «1law»"),
        "{}",
        module_export.source
    );
    assert!(
        module_export.source.contains("end «1law»"),
        "{}",
        module_export.source
    );
    assert_eq!(
        module_export.theorems[0].witness_ref("1law"),
        "«1law».«foo»"
    );
    assert_ne!(module_export.theorems[0].witness_ref("1law"), "1law.foo");
    #[cfg(feature = "std")]
    let manifest = LeanManifest::from_export(&module_export, &module_export.project());
    #[cfg(feature = "std")]
    let json = manifest.to_json();
    #[cfg(feature = "std")]
    assert!(json.contains("\"module_name\":\"1law\""), "{json}");
    #[cfg(feature = "std")]
    assert!(json.contains("\"witness_ref\":\"«1law».«foo»\""), "{json}");
    #[cfg(feature = "std")]
    assert!(!json.contains("\"witness_ref\":\"1law.foo\""), "{json}");

    // Module-name controls: x» refused; x_ accepted with raw metadata and quoted witness.
    assert!(unsupported_lean(export(
        "x»",
        &[goal("foo", Term::bool(true))]
    )));
    assert!(unsupported_lean(export_lean_module(
        "x»",
        &[goal("foo", Term::bool(true))]
    )));
    let module_x_ = export("x_", &[goal("foo", Term::bool(true))]).expect("x_ module admitted");
    assert_eq!(module_x_.module_name, "x_");
    assert_eq!(module_x_.theorems[0].theorem_name, "foo");
    assert!(
        module_x_.source.contains("namespace «x_»"),
        "{}",
        module_x_.source
    );
    assert!(
        module_x_.source.contains("end «x_»"),
        "{}",
        module_x_.source
    );
    assert_eq!(module_x_.theorems[0].witness_ref("x_"), "«x_».«foo»");
    #[cfg(feature = "std")]
    let manifest_x_ = LeanManifest::from_export(&module_x_, &module_x_.project());
    #[cfg(feature = "std")]
    let json_x_ = manifest_x_.to_json();
    #[cfg(feature = "std")]
    assert!(json_x_.contains("\"module_name\":\"x_\""), "{json_x_}");
    #[cfg(feature = "std")]
    assert!(json_x_.contains("\"theorem_name\":\"foo\""), "{json_x_}");
    #[cfg(feature = "std")]
    assert!(
        json_x_.contains("\"witness_ref\":\"«x_».«foo»\""),
        "{json_x_}"
    );

    // _root_ is refused in theorem bases, opaque declarations, explicit aliases and modules.
    assert!(unsupported_lean(export(
        "M",
        &[goal("_root_", Term::bool(true))]
    )));
    assert!(unsupported_lean(export_lean_module(
        "M",
        &[goal("root_symbol", Term::bool(true))
            .with_symbol(SymbolDeclaration::constant("_root_", Sort::Int))]
    )));
    let root_alias = LeanPrelude::new().with_alias("_root_", "k");
    let alias_fixture = goal("alias_root", Term::eq(sym("k"), Term::int(0)))
        .with_symbol(SymbolDeclaration::constant("k", Sort::Int));
    assert!(unsupported_lean(export_with_prelude(
        "M",
        &[alias_fixture],
        root_alias
    )));
    assert!(unsupported_lean(export_lean_module(
        "_root_",
        &[goal("ok", Term::bool(true))]
    )));

    // Imports use a separate external dotted-path grammar and emit the raw path.
    let import_prelude = LeanPrelude::new()
        .with_import("Mathlib")
        .with_import("Init.Data.List.Basic");
    let imported = export_with_prelude("M", &[goal("foo", Term::bool(true))], import_prelude)
        .expect("valid dotted imports");
    assert_eq!(
        imported
            .prelude
            .imports
            .iter()
            .map(|import| import.module.as_str())
            .collect::<Vec<_>>(),
        vec!["Mathlib", "Init.Data.List.Basic"]
    );
    assert!(
        imported
            .source
            .starts_with("import Mathlib\nimport Init.Data.List.Basic\n\nnamespace «M»"),
        "{}",
        imported.source
    );
    assert!(!imported.source.contains("import «"), "{}", imported.source);
    #[cfg(feature = "std")]
    let imported_json = LeanManifest::from_export(&imported, &imported.project()).to_json();
    #[cfg(feature = "std")]
    assert!(
        imported_json.contains("\"imports\":[\"Mathlib\",\"Init.Data.List.Basic\"]"),
        "{imported_json}"
    );
    for bad_import in [
        "",
        ".Foo",
        "Foo.",
        "Foo..Bar",
        "_root_",
        "Foo._root_.Bar",
        "Foo._.Bar",
        "«Foo».Bar",
        "\"Foo\".Bar",
        "Foo\"Bar.Baz",
        "Foo Bar",
        "Foo\nBar",
        "Foo\tBar",
        "Foo\rBar",
        "Foo/Bar",
        "1Foo.Bar",
        "Foo.1Bar",
    ] {
        let prelude = LeanPrelude::new().with_import(bad_import);
        assert!(
            unsupported_lean(export_with_prelude(
                "M",
                &[goal("foo", Term::bool(true))],
                prelude
            )),
            "invalid import {bad_import:?} must be refused"
        );
    }
}

#[test]
fn explicit_alias_rules_are_total() {
    let a = goal("alpha", Term::eq(sym("a-b"), Term::int(0)))
        .with_symbol(SymbolDeclaration::constant("a-b", Sort::Int))
        .with_symbol(SymbolDeclaration::constant("a+b", Sort::Int));

    let duplicate = LeanPrelude::new()
        .with_alias("s", "a-b")
        .with_alias("s", "a+b");
    assert_eq!(
        export_with_prelude("M", std::slice::from_ref(&a), duplicate).map(|_| ()),
        Err(ObligationError::DuplicateDeclaration { name: "s".into() })
    );

    let opaque_k = goal("k_case", Term::eq(sym("k"), Term::int(0)))
        .with_symbol(SymbolDeclaration::constant("k", Sort::Int));
    let self_alias = LeanPrelude::new().with_alias("k", "k");
    assert_eq!(
        export_with_prelude("M", std::slice::from_ref(&opaque_k), self_alias).map(|_| ()),
        Err(ObligationError::DuplicateDeclaration { name: "k".into() })
    );

    let absent = LeanPrelude::new().with_alias("s", "missing");
    assert!(unsupported_lean(export_with_prelude(
        "M",
        std::slice::from_ref(&opaque_k),
        absent
    )));

    let binder_collision = LeanPrelude::new().with_alias("s", "a-b");
    let binder_fixture = a.clone().with_variable("s", Sort::Int);
    assert_eq!(
        export_with_prelude("M", std::slice::from_ref(&binder_fixture), binder_collision)
            .map(|_| ()),
        Err(ObligationError::DuplicateDeclaration { name: "s".into() })
    );

    let module_collision = LeanPrelude::new().with_alias("M", "a-b");
    assert_eq!(
        export_with_prelude("M", std::slice::from_ref(&a), module_collision).map(|_| ()),
        Err(ObligationError::DuplicateDeclaration { name: "M".into() })
    );

    for bad in ["«s»", "a\nb", "a\rb"] {
        let prelude = LeanPrelude::new().with_alias(bad, "a-b");
        assert!(
            unsupported_lean(export_with_prelude("M", std::slice::from_ref(&a), prelude)),
            "bad alias `{bad:?}` must be refused"
        );
    }

    // U18 defined-only explicit prelude succeeds with no abbrev.
    let defined = goal("explicit", Term::eq(sym("a-b"), Term::int(1))).with_symbol(
        SymbolDeclaration::constant_defined("a-b", Sort::Int, Term::int(1)),
    );
    let prelude = LeanPrelude::new().with_alias("sym_a_b", "a-b");
    let exported = export_with_prelude("M", std::slice::from_ref(&defined), prelude.clone())
        .expect("defined-only alias accepted");
    assert!(!exported.source.contains("abbrev "), "{}", exported.source);
    assert!(
        exported
            .source
            .contains("private def «explicit__d0» : Int := (1 : Int) -- «explicit__d0» = a-b"),
        "{}",
        exported.source
    );
    assert_eq!(exported.prelude.aliases, prelude.aliases);

    // An opaque alias follows its declaration, with non-simple rendering.
    let opaque = goal("opaque_case", Term::eq(sym("a-b"), Term::int(1)))
        .with_symbol(SymbolDeclaration::constant("a-b", Sort::Int));
    let prelude = LeanPrelude::new().with_alias("s-1", "a-b");
    let exported =
        export_with_prelude("M", std::slice::from_ref(&opaque), prelude).expect("opaque alias");
    let lines: Vec<&str> = exported.source.lines().collect();
    let opaque_line = lines
        .iter()
        .position(|line| line.trim() == "opaque «a-b» : Int")
        .unwrap_or_else(|| panic!("missing opaque:\n{}", exported.source));
    let abbrev_line = lines
        .iter()
        .position(|line| line.trim() == "abbrev «s-1» := «a-b»")
        .unwrap_or_else(|| panic!("missing alias:\n{}", exported.source));
    assert!(opaque_line < abbrev_line, "{}", exported.source);
    assert!(
        exported.source.contains("(«s-1» = (1 : Int))"),
        "{}",
        exported.source
    );
}

#[test]
fn module_names_and_every_list_facade_use_the_same_identity_rules() {
    let colliding_theorem = goal("same", Term::bool(true));
    let auto_mod = Lean4::export_module("same", std::slice::from_ref(&colliding_theorem))
        .expect("automatic module facade");
    let auto_exp =
        Lean4::export("same", std::slice::from_ref(&colliding_theorem)).expect("automatic export");
    let explicit_mod = Lean4::export_module_with_prelude(
        "same",
        std::slice::from_ref(&colliding_theorem),
        LeanPrelude::new(),
    )
    .expect("explicit module facade");
    let explicit_exp = Lean4::export_with_prelude(
        "same",
        std::slice::from_ref(&colliding_theorem),
        LeanPrelude::new(),
    )
    .expect("explicit export");
    assert_eq!(auto_exp.theorem_names(), vec!["same__d0".to_string()]);
    assert_eq!(explicit_exp.theorem_names(), auto_exp.theorem_names());
    assert_eq!(auto_mod, auto_exp.source);
    assert_eq!(explicit_mod, auto_exp.source);
    assert_eq!(explicit_exp.source, auto_exp.source);
    assert_eq!(
        auto_exp.theorems[0].witness_ref("same"),
        "«same».«same__d0»"
    );

    // A module name matching an old automatic alias cannot capture anything.
    let opaque = goal("alpha", Term::eq(sym("a-b"), Term::int(0)))
        .with_symbol(SymbolDeclaration::constant("a-b", Sort::Int));
    let auto_mod = export_lean_module("sym_a_b", std::slice::from_ref(&opaque)).expect("auto");
    let auto_exp = export("sym_a_b", std::slice::from_ref(&opaque)).expect("auto exp");
    let explicit_mod =
        export_module_with_prelude("sym_a_b", std::slice::from_ref(&opaque), LeanPrelude::new())
            .expect("explicit mod");
    let explicit_exp =
        export_with_prelude("sym_a_b", std::slice::from_ref(&opaque), LeanPrelude::new())
            .expect("explicit exp");
    assert_eq!(auto_mod, auto_exp.source);
    assert_eq!(auto_mod, explicit_mod);
    assert_eq!(auto_mod, explicit_exp.source);
    assert!(auto_mod.contains("namespace «sym_a_b»"), "{auto_mod}");
    assert!(auto_mod.contains("opaque «a-b» : Int"), "{auto_mod}");
    assert!(auto_mod.contains("(«a-b» = (0 : Int))"), "{auto_mod}");
    assert!(!auto_mod.contains("abbrev "), "{auto_mod}");

    for module_name in ["1mod", "match"] {
        let exported =
            export(module_name, &[goal("foo", Term::bool(true))]).expect("quoted module name");
        let rendered = format!("«{module_name}»");
        assert!(
            exported.source.contains(&format!("namespace {rendered}")),
            "{}",
            exported.source
        );
        assert!(
            exported.source.contains(&format!("end {rendered}")),
            "{}",
            exported.source
        );
        assert_eq!(
            exported.theorems[0].witness_ref(module_name),
            format!("{rendered}.«foo»")
        );
        assert_eq!(
            export_lean_module(module_name, &[goal("foo", Term::bool(true))]).expect("auto"),
            exported.source
        );
    }

    // Explicit alias colliding with the module is refused on both explicit facades.
    let k = goal("k", Term::eq(sym("k"), Term::int(0)))
        .with_symbol(SymbolDeclaration::constant("k", Sort::Int));
    let alias_prelude = LeanPrelude::new().with_alias("M", "k");
    let expected = ObligationError::DuplicateDeclaration { name: "M".into() };
    assert_eq!(
        export_with_prelude("M", std::slice::from_ref(&k), alias_prelude.clone()).map(|_| ()),
        Err(expected.clone())
    );
    assert_eq!(
        export_module_with_prelude("M", std::slice::from_ref(&k), alias_prelude).map(|_| ()),
        Err(expected)
    );

    for module_name in ["False", "_", "_root_", "a\nb"] {
        let obligations = [goal("foo", Term::bool(true))];
        assert!(unsupported_lean(export(module_name, &obligations)));
        assert!(unsupported_lean(export_lean_module(
            module_name,
            &obligations
        )));
        assert!(unsupported_lean(export_with_prelude(
            module_name,
            &obligations,
            LeanPrelude::new()
        )));
        assert!(unsupported_lean(export_module_with_prelude(
            module_name,
            &obligations,
            LeanPrelude::new()
        )));
    }
}

#[test]
fn list_exports_reject_inconsistent_opaque_signatures() {
    let assert_all_inconsistent = |obligations: &[Obligation], name: &str| {
        let expected = ObligationError::InconsistentSymbol {
            name: name.to_string(),
        };
        assert_eq!(export("M", obligations).map(|_| ()), Err(expected.clone()));
        assert_eq!(
            export_with_prelude("M", obligations, LeanPrelude::new()).map(|_| ()),
            Err(expected.clone())
        );
        assert_eq!(export_lean_module("M", obligations), Err(expected.clone()));
        assert_eq!(
            export_module_with_prelude("M", obligations, LeanPrelude::new()),
            Err(expected)
        );
    };

    let int_result = goal("alpha", Term::eq(sym("k"), Term::int(0)))
        .with_symbol(SymbolDeclaration::constant("k", Sort::Int));
    let bool_result =
        goal("beta", sym("k")).with_symbol(SymbolDeclaration::constant("k", Sort::Bool));
    assert_eq!(int_result.validate(), Ok(()));
    assert_eq!(bool_result.validate(), Ok(()));
    assert_all_inconsistent(&[int_result.clone(), bool_result.clone()], "k");
    assert_all_inconsistent(&[bool_result, int_result.clone()], "k");

    let parameter_int = goal(
        "alpha_param",
        Term::eq(Term::app("f", [Term::var("x")]), Term::int(0)),
    )
    .with_variable("x", Sort::Int)
    .with_symbol(SymbolDeclaration::function(
        "f",
        vec![Parameter {
            name: "p".into(),
            sort: Sort::Int,
        }],
        Sort::Int,
    ));
    let parameter_bool = goal(
        "beta_param",
        Term::eq(Term::app("f", [Term::var("b")]), Term::int(0)),
    )
    .with_variable("b", Sort::Bool)
    .with_symbol(SymbolDeclaration::function(
        "f",
        vec![Parameter {
            name: "p".into(),
            sort: Sort::Bool,
        }],
        Sort::Int,
    ));
    assert_eq!(parameter_int.validate(), Ok(()));
    assert_eq!(parameter_bool.validate(), Ok(()));
    assert_all_inconsistent(&[parameter_int.clone(), parameter_bool], "f");

    let arity_one = goal(
        "alpha_arity",
        Term::eq(Term::app("g", [Term::var("x")]), Term::int(0)),
    )
    .with_variable("x", Sort::Int)
    .with_symbol(SymbolDeclaration::function(
        "g",
        vec![Parameter {
            name: "p".into(),
            sort: Sort::Int,
        }],
        Sort::Int,
    ));
    let arity_two = goal(
        "beta_arity",
        Term::eq(
            Term::app("g", [Term::var("x"), Term::var("y")]),
            Term::int(0),
        ),
    )
    .with_variable("x", Sort::Int)
    .with_variable("y", Sort::Int)
    .with_symbol(SymbolDeclaration::function(
        "g",
        vec![
            Parameter {
                name: "p".into(),
                sort: Sort::Int,
            },
            Parameter {
                name: "q".into(),
                sort: Sort::Int,
            },
        ],
        Sort::Int,
    ));
    assert_eq!(arity_one.validate(), Ok(()));
    assert_eq!(arity_two.validate(), Ok(()));
    assert_all_inconsistent(&[arity_one, arity_two], "g");

    // Compatible repeated opaque declaration remains accepted.
    let repeated_a = goal("repeated_a", Term::eq(sym("k"), Term::int(0)))
        .with_symbol(SymbolDeclaration::constant("k", Sort::Int));
    let repeated_b = goal("repeated_b", Term::eq(sym("k"), Term::int(1)))
        .with_symbol(SymbolDeclaration::constant("k", Sort::Int));
    let source = export_lean_module("M", &[repeated_a.clone(), repeated_b.clone()])
        .expect("compatible repeated opaque accepted");
    assert_eq!(source.matches("opaque «k» : Int").count(), 1, "{source}");
    assert!(export_with_prelude("M", &[repeated_a, repeated_b], LeanPrelude::new()).is_ok());

    // Mixed opaque/defined uses of one raw name are refused in both orders.
    let opaque_k = goal("opaque_use", Term::eq(sym("k"), Term::int(0)))
        .with_symbol(SymbolDeclaration::constant("k", Sort::Int));
    let defined_k = goal("defined_use", Term::eq(sym("k"), Term::int(1))).with_symbol(
        SymbolDeclaration::constant_defined("k", Sort::Int, Term::int(1)),
    );
    assert_eq!(opaque_k.validate(), Ok(()));
    assert_eq!(defined_k.validate(), Ok(()));
    assert_all_inconsistent(&[opaque_k.clone(), defined_k.clone()], "k");
    assert_all_inconsistent(&[defined_k, opaque_k], "k");

    // Per-obligation private definitions stay independent even with different bodies.
    let defined_one = goal("defined_one", Term::eq(sym("k"), Term::int(1))).with_symbol(
        SymbolDeclaration::constant_defined("k", Sort::Int, Term::int(1)),
    );
    let defined_two = goal("defined_two", Term::eq(sym("k"), Term::int(2))).with_symbol(
        SymbolDeclaration::constant_defined("k", Sort::Int, Term::int(2)),
    );
    let exported = export("M", &[defined_one, defined_two]).expect("independent definitions");
    assert!(
        exported
            .source
            .contains("private def «defined_one__d0» : Int := (1 : Int)"),
        "{}",
        exported.source
    );
    assert!(
        exported
            .source
            .contains("private def «defined_two__d0» : Int := (2 : Int)"),
        "{}",
        exported.source
    );
    assert!(
        exported.source.contains("(«defined_one__d0» = (1 : Int))"),
        "{}",
        exported.source
    );
    assert!(
        exported.source.contains("(«defined_two__d0» = (2 : Int))"),
        "{}",
        exported.source
    );
}

#[test]
fn theorem_names_witnesses_and_physical_spans_are_exact() {
    let defined_k = || SymbolDeclaration::constant_defined("k", Sort::Int, Term::int(1));
    let opaque_k0 = || SymbolDeclaration::constant("k0", Sort::Int);
    let first = || goal("a-b", Term::eq(sym("k"), Term::int(1))).with_symbol(defined_k());
    let second = || goal("a+b", Term::bool(true));
    let third = || goal("a*b", Term::bool(true));

    // Two-theorem allocation fixture.
    let two = [first(), second()];
    let exported = export("M", &two).expect("two theorem exported");
    assert_eq!(
        exported.theorem_names(),
        vec!["a_b".to_string(), "a_b__d0".to_string()]
    );
    assert_eq!(
        private_def_names(&exported.source),
        vec!["«a_b__d1»".to_string()]
    );
    assert_metadata(
        &exported,
        &[
            ("a-b", "a_b", "«M».«a_b»"),
            ("a+b", "a_b__d0", "«M».«a_b__d0»"),
        ],
    );
    assert!(
        exported
            .source
            .contains("private def «a_b__d1» : Int := (1 : Int)"),
        "{}",
        exported.source
    );

    // Two-theorem fixture with explicit alias occupying a_b__d1.
    let mut first_alias = first();
    first_alias = first_alias.with_symbol(opaque_k0());
    let mut second_alias = second();
    second_alias = second_alias.with_symbol(opaque_k0());
    let prelude = LeanPrelude::new().with_alias("a_b__d1", "k0");
    let exported = export_with_prelude("M", &[first_alias, second_alias], prelude)
        .expect("two theorem alias exported");
    assert_eq!(
        exported.theorem_names(),
        vec!["a_b".to_string(), "a_b__d0".to_string()]
    );
    assert_eq!(
        private_def_names(&exported.source),
        vec!["«a_b__d2»".to_string()]
    );
    assert_metadata(
        &exported,
        &[
            ("a-b", "a_b", "«M».«a_b»"),
            ("a+b", "a_b__d0", "«M».«a_b__d0»"),
        ],
    );
    assert!(
        exported.source.contains("abbrev «a_b__d1» := «k0»"),
        "{}",
        exported.source
    );
    assert!(
        exported
            .source
            .contains("private def «a_b__d2» : Int := (1 : Int)"),
        "{}",
        exported.source
    );

    // Three-theorem allocation fixture.
    let three = [first(), second(), third()];
    let exported = export("M", &three).expect("three theorem exported");
    assert_eq!(
        exported.theorem_names(),
        vec![
            "a_b".to_string(),
            "a_b__d0".to_string(),
            "a_b__d1".to_string()
        ]
    );
    assert_eq!(
        private_def_names(&exported.source),
        vec!["«a_b__d2»".to_string()]
    );
    assert_metadata(
        &exported,
        &[
            ("a-b", "a_b", "«M».«a_b»"),
            ("a+b", "a_b__d0", "«M».«a_b__d0»"),
            ("a*b", "a_b__d1", "«M».«a_b__d1»"),
        ],
    );

    // Three-theorem fixture with the alias occupying a_b__d1.
    let mut first_alias = first();
    first_alias = first_alias.with_symbol(opaque_k0());
    let mut second_alias = second();
    second_alias = second_alias.with_symbol(opaque_k0());
    let mut third_alias = third();
    third_alias = third_alias.with_symbol(opaque_k0());
    let prelude = LeanPrelude::new().with_alias("a_b__d1", "k0");
    let exported = export_with_prelude("M", &[first_alias, second_alias, third_alias], prelude)
        .expect("three theorem alias exported");
    assert_eq!(
        exported.theorem_names(),
        vec![
            "a_b".to_string(),
            "a_b__d0".to_string(),
            "a_b__d2".to_string()
        ]
    );
    assert_eq!(
        private_def_names(&exported.source),
        vec!["«a_b__d3»".to_string()]
    );
    assert_metadata(
        &exported,
        &[
            ("a-b", "a_b", "«M».«a_b»"),
            ("a+b", "a_b__d0", "«M».«a_b__d0»"),
            ("a*b", "a_b__d2", "«M».«a_b__d2»"),
        ],
    );
    assert_eq!(exported.theorems[2].witness_ref("M"), "«M».«a_b__d2»");
    assert!(
        exported.source.contains("abbrev «a_b__d1» := «k0»"),
        "{}",
        exported.source
    );

    // Metadata fixture independent of the allocation-collision fixtures.
    let metadata_first =
        goal("meta_one", Term::eq(sym("k"), Term::int(1))).with_symbol(defined_k());
    let metadata_second =
        goal("meta_two", Term::eq(Term::var("x"), Term::int(2))).with_variable("x", Sort::Int);
    let metadata_third = goal("meta_three", Term::bool(false));
    let metadata_export = export("M", &[metadata_first, metadata_second, metadata_third])
        .expect("independent metadata fixture");
    assert_eq!(
        private_def_names(&metadata_export.source),
        vec!["«meta_one__d0»".to_string()]
    );
    assert_metadata(
        &metadata_export,
        &[
            ("meta_one", "meta_one", "«M».«meta_one»"),
            ("meta_two", "meta_two", "«M».«meta_two»"),
            ("meta_three", "meta_three", "«M».«meta_three»"),
        ],
    );
    assert_eq!(metadata_export.theorems[0].property, "associativity");
    assert_eq!(
        metadata_export.theorems[0].origin_summary,
        "karpal-verify-tests::lean_soundness [associativity]"
    );

    // Multiline source comments and imports are refused before emission.
    let mut bad_property = goal("p", Term::bool(true));
    bad_property.property = "line one\nline two";
    assert!(unsupported_lean(export("M", &[bad_property])));
    let mut bad_origin = goal("o", Term::bool(true));
    bad_origin.origin = Origin::new("multi\n-- origin", "item");
    assert!(unsupported_lean(export("M", &[bad_origin])));
    let mut bad_origin_cr = goal("o2", Term::bool(true));
    bad_origin_cr.origin = Origin::new("crate", "item\rreturn");
    assert!(unsupported_lean(export("M", &[bad_origin_cr])));
    for module in ["Foo\nimport Bar", "Foo\rBar"] {
        let prelude = LeanPrelude::new().with_import(module);
        assert!(unsupported_lean(export_with_prelude(
            "M",
            &[goal("ok", Term::bool(true))],
            prelude
        )));
    }
}

#[test]
fn premise_binders_are_allocated_against_actual_names() {
    let variable_h1 = goal("prem", Term::eq(Term::var("h1"), Term::int(0)))
        .with_variable("h1", Sort::Int)
        .with_assumption(Term::bool(true))
        .with_assumption(Term::bool(false));
    assert_eq!(variable_h1.validate(), Ok(()));
    let source = export_lean_module("M", &[variable_h1]).expect("variable h1 fixture");
    let line = theorem_lines(&source)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("missing theorem:\n{source}"));
    assert_eq!(
        line.trim(),
        "theorem «prem» («h1» : Int) («h1__d0» : True) («h2» : False) : («h1» = (0 : Int)) := by"
    );
    assert_eq!(line.matches("(«h1» :").count(), 1, "{line}");
    assert!(!line.contains("(«h1» : True)"), "{line}");

    let opaque_h1 = goal("prem2", Term::eq(sym("h1"), Term::int(0)))
        .with_symbol(SymbolDeclaration::constant("h1", Sort::Int))
        .with_assumption(Term::bool(true))
        .with_assumption(Term::bool(false));
    assert_eq!(opaque_h1.validate(), Ok(()));
    let source = export_lean_module("M", &[opaque_h1]).expect("opaque h1 fixture");
    assert!(source.contains("opaque «h1» : Int"), "{source}");
    let line = theorem_lines(&source)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("missing theorem:\n{source}"));
    assert_eq!(
        line.trim(),
        "theorem «prem2» («h1__d0» : True) («h2» : False) : («h1» = (0 : Int)) := by"
    );
    assert!(!line.contains("(«h1» : True)"), "{line}");
}

#[test]
fn compound_terms_have_exactly_one_outer_group() {
    let hash_15 = Term::and([
        Term::bool(false),
        Term::implies(Term::bool(false), Term::bool(false)),
    ]);
    let rendered = single_conclusion(hash_15);
    assert_eq!(rendered, "(False ∧ (False → False))");
    let source = export_lean_module(
        "M",
        &[goal(
            "t",
            Term::and([
                Term::bool(false),
                Term::implies(Term::bool(false), Term::bool(false)),
            ]),
        )],
    )
    .expect("valid");
    assert!(!source.contains("False ∧ False → False"), "{source}");

    assert_eq!(single_conclusion(Term::and([])), "True");
    assert_eq!(single_conclusion(Term::or([])), "False");
    assert_eq!(single_conclusion(Term::and([Term::bool(false)])), "False");
    assert_eq!(
        single_conclusion(Term::and([Term::implies(
            Term::bool(false),
            Term::bool(false)
        )])),
        "(False → False)"
    );
    assert_eq!(single_conclusion(Term::or([Term::bool(true)])), "True");
    assert_eq!(
        single_conclusion(Term::or([Term::and([Term::bool(true), Term::bool(false)])])),
        "(True ∧ False)"
    );

    assert_eq!(
        single_conclusion(Term::eq(Term::int(1), Term::int(2))),
        "((1 : Int) = (2 : Int))"
    );
    assert_eq!(
        single_conclusion(Term::and([
            Term::eq(Term::int(1), Term::int(2)),
            Term::implies(Term::bool(false), Term::bool(false)),
        ])),
        "(((1 : Int) = (2 : Int)) ∧ (False → False))"
    );
    assert_eq!(
        single_conclusion(Term::or([
            Term::and([Term::bool(true), Term::bool(false)]),
            Term::implies(Term::bool(true), Term::bool(false)),
        ])),
        "((True ∧ False) ∨ (True → False))"
    );
    assert_eq!(
        single_conclusion(Term::implies(
            Term::and([Term::bool(true), Term::bool(false)]),
            Term::or([Term::bool(false), Term::bool(true)]),
        )),
        "((True ∧ False) → (False ∨ True))"
    );
    assert_eq!(
        single_conclusion(Term::negate(Term::and([
            Term::bool(true),
            Term::bool(false)
        ]))),
        "(¬(True ∧ False))"
    );
    assert_eq!(
        single_conclusion(Term::negate(Term::eq(Term::int(1), Term::int(2)))),
        "(¬((1 : Int) = (2 : Int)))"
    );
    assert_eq!(
        single_conclusion(Term::negate(Term::bool(false))),
        "(¬False)"
    );

    let bool_var = goal(
        "bv",
        Term::and([Term::var("x"), Term::negate(Term::var("x"))]),
    )
    .with_variable("x", Sort::Bool);
    let exported = export("M", std::slice::from_ref(&bool_var)).expect("bool var grouping");
    let line = theorem_lines(&exported.source)[0];
    assert!(
        line.contains("(«x» : Bool) : ((«x» = true) ∧ (¬(«x» = true))) := by"),
        "{line}"
    );
}

#[test]
fn proposition_forms_are_refused_in_every_bool_data_position() {
    let impossible = Term::eq(
        Term::implies(Term::bool(false), Term::bool(false)),
        Term::bool(false),
    );
    assert_eq!(goal("imp_eq", impossible).validate(), Ok(()));
    assert!(unsupported_lean(export_lean_module(
        "M",
        &[goal(
            "imp_eq",
            Term::eq(
                Term::implies(Term::bool(false), Term::bool(false)),
                Term::bool(false)
            )
        )]
    )));

    let p_symbol = || {
        SymbolDeclaration::function(
            "p",
            vec![Parameter {
                name: "a".into(),
                sort: Sort::Bool,
            }],
            Sort::Bool,
        )
    };
    let nested = goal(
        "arg",
        Term::app("p", [Term::eq(Term::int(0), Term::int(1))]),
    )
    .with_symbol(p_symbol());
    assert_eq!(nested.validate(), Ok(()));
    assert!(unsupported_lean(export_lean_module("M", &[nested])));

    let constructors = [
        ("eq", Term::eq(Term::int(0), Term::int(1))),
        ("and", Term::and([Term::bool(true), Term::bool(false)])),
        ("or", Term::or([Term::bool(true), Term::bool(false)])),
        ("not", Term::negate(Term::bool(false))),
        (
            "implies",
            Term::implies(Term::bool(false), Term::bool(false)),
        ),
    ];
    for (label, form) in &constructors {
        for (side, conclusion) in [
            ("left", Term::eq(form.clone(), Term::bool(true))),
            ("right", Term::eq(Term::bool(true), form.clone())),
        ] {
            let obligation = goal(&format!("<{label}_{side}>"), conclusion);
            assert_eq!(
                obligation.validate(),
                Ok(()),
                "{label} {side} should validate"
            );
            assert!(
                unsupported_lean(export_lean_module("M", &[obligation])),
                "{label} as {side} equality operand must be refused"
            );
        }
        let nested_arg = goal(
            &format!("nested_{label}"),
            Term::app("p", [Term::app("p", [form.clone()])]),
        )
        .with_symbol(p_symbol());
        assert_eq!(nested_arg.validate(), Ok(()));
        assert!(
            unsupported_lean(export_lean_module("M", &[nested_arg])),
            "{label} as nested application argument must be refused"
        );

        let definition = goal("bool_def", sym("f")).with_symbol(
            SymbolDeclaration::constant_defined("f", Sort::Bool, form.clone()),
        );
        assert_eq!(definition.validate(), Ok(()));
        assert!(
            unsupported_lean(export_lean_module("M", &[definition])),
            "{label} in a Bool definition body must be refused"
        );
    }
}

#[test]
fn bool_data_and_prop_boundaries_are_explicit() {
    let pred = goal("pred", Term::app("f", [Term::bool(false)])).with_symbol(
        SymbolDeclaration::function_defined(
            "f",
            vec![Parameter {
                name: "t".into(),
                sort: Sort::Bool,
            }],
            Sort::Bool,
            Term::bool(true),
        ),
    );
    assert_eq!(pred.validate(), Ok(()));
    let exported = export("M", std::slice::from_ref(&pred)).expect("bool definition");
    assert!(
        exported
            .source
            .contains("private def «pred__d0» («t» : Bool) : Bool := true -- «pred__d0» = f",),
        "{}",
        exported.source
    );
    let line = theorem_lines(&exported.source)[0];
    assert!(
        line.trim() == "theorem «pred» : ((«pred__d0» false) = true) := by",
        "{line}"
    );
    assert!(!exported.source.contains(":= True"), "{}", exported.source);
    assert!(!exported.source.contains("False"), "{}", exported.source);
    assert!(!exported.source.contains("True"), "{}", exported.source);

    let bool_var = goal("bvar", Term::var("b")).with_variable("b", Sort::Bool);
    let source = export_lean_module("M", &[bool_var]).expect("bool variable prop");
    let line = theorem_lines(&source)[0].trim();
    assert_eq!(line, "theorem «bvar» («b» : Bool) : («b» = true) := by");

    let zero_app = goal("zapp", sym("z")).with_symbol(SymbolDeclaration::constant("z", Sort::Bool));
    let source = export_lean_module("M", &[zero_app]).expect("zero arity bool app");
    assert!(source.contains("opaque «z» : Bool"), "{source}");
    let line = theorem_lines(&source)[0].trim();
    assert_eq!(line, "theorem «zapp» : («z» = true) := by");

    let parameter_return = goal("paramret", Term::app("f", [Term::var("b")]))
        .with_variable("b", Sort::Bool)
        .with_symbol(SymbolDeclaration::function_defined(
            "f",
            vec![Parameter {
                name: "t".into(),
                sort: Sort::Bool,
            }],
            Sort::Bool,
            Term::var("t"),
        ));
    assert_eq!(parameter_return.validate(), Ok(()));
    let source =
        export_lean_module("M", std::slice::from_ref(&parameter_return)).expect("param return");
    assert!(
        source.contains(
            "private def «paramret__d0» («t» : Bool) : Bool := «t» -- «paramret__d0» = f",
        ),
        "{source}"
    );
    let line = theorem_lines(&source)[0].trim();
    assert_eq!(
        line,
        "theorem «paramret» («b» : Bool) : ((«paramret__d0» «b») = true) := by"
    );

    let nested = goal(
        "nested_app",
        Term::app("p", [Term::app("q", [Term::bool(false)])]),
    )
    .with_symbol(SymbolDeclaration::function(
        "p",
        vec![Parameter {
            name: "a".into(),
            sort: Sort::Bool,
        }],
        Sort::Bool,
    ))
    .with_symbol(SymbolDeclaration::function(
        "q",
        vec![Parameter {
            name: "a".into(),
            sort: Sort::Bool,
        }],
        Sort::Bool,
    ));
    let source = export_lean_module("M", &[nested]).expect("nested bool application");
    let line = theorem_lines(&source)[0].trim();
    assert_eq!(
        line,
        "theorem «nested_app» : ((«p» («q» false)) = true) := by"
    );

    let premises = goal("premises", Term::var("x"))
        .with_variable("x", Sort::Bool)
        .with_assumption(Term::var("x"))
        .with_assumption(Term::bool(false));
    let source = export_lean_module("M", &[premises]).expect("premise controls");
    let line = theorem_lines(&source)[0].trim();
    assert_eq!(
        line,
        "theorem «premises» («x» : Bool) («h1» : («x» = true)) («h2» : False) : («x» = true) := by"
    );
}

#[test]
fn closed_integer_arithmetic_cannot_default_to_nat() {
    let closed = goal(
        "closed",
        Term::eq(Term::sub(Term::int(1), Term::int(2)), Term::int(0)),
    );
    assert_eq!(closed.validate(), Ok(()));
    let source = export_lean_module("M", &[closed]).expect("closed int subtraction");
    assert!(
        source.contains("theorem «closed» : (((1 : Int) - (2 : Int)) = (0 : Int)) := by"),
        "{source}"
    );
    assert!(!source.contains("(1 - 2) = 0"), "{source}");
    assert!(!source.contains("(1 - 2)"), "{source}");

    let open = goal(
        "open_arith",
        Term::eq(
            Term::add(
                Term::sub(
                    Term::mul(Term::var("x"), Term::int(2)),
                    Term::arith(ArithOp::Neg, [Term::var("y")]),
                ),
                Term::int(4),
            ),
            Term::var("y"),
        ),
    )
    .with_variable("x", Sort::Int)
    .with_variable("y", Sort::Int);
    assert_eq!(open.validate(), Ok(()));
    let source = export_lean_module("M", &[open]).expect("open int arithmetic");
    let line = theorem_lines(&source)[0].trim();
    assert_eq!(
        line,
        "theorem «open_arith» («x» : Int) («y» : Int) : ((((«x» * (2 : Int)) - (- «y»)) + (4 : Int)) = «y») := by"
    );
    assert!(!line.contains("x * 2"), "{line}");
    assert!(!line.contains("+ 4"), "{line}");

    let neg_literal = goal(
        "neg_literal",
        Term::eq(Term::arith(ArithOp::Neg, [Term::int(5)]), Term::int(0)),
    );
    let source = export_lean_module("M", &[neg_literal]).expect("neg literal");
    assert!(source.contains("((- (5 : Int)) = (0 : Int))"), "{source}");
}

#[test]
fn real_and_named_sorts_are_refused_reachably() {
    let real_arith = goal(
        "real_arith",
        Term::eq(Term::add(Term::var("x"), Term::var("x")), Term::var("x")),
    )
    .with_variable("x", Sort::Real);
    assert_eq!(real_arith.validate(), Ok(()));
    assert!(unsupported_lean(export_lean_module("M", &[real_arith])));

    let unused_real = goal("unused_real", Term::bool(true)).with_variable("r", Sort::Real);
    assert_eq!(unused_real.validate(), Ok(()));
    assert!(unsupported_lean(export_lean_module("M", &[unused_real])));

    let unused_named =
        goal("unused_named", Term::bool(true)).with_variable("n", Sort::named("Missing"));
    assert_eq!(unused_named.validate(), Ok(()));
    assert!(unsupported_lean(export_lean_module("M", &[unused_named])));

    let used_named = goal("used_named", Term::eq(Term::var("n"), Term::var("n")))
        .with_variable("n", Sort::named("Missing"));
    assert_eq!(used_named.validate(), Ok(()));
    assert!(unsupported_lean(export_lean_module("M", &[used_named])));

    let mismatch = goal("real_mismatch", Term::eq(Term::var("x"), Term::int(0)))
        .with_variable("x", Sort::Real);
    let validation = mismatch.validate();
    assert!(
        matches!(validation, Err(ObligationError::SortMismatch { .. })),
        "{validation:?}"
    );
    assert_eq!(
        export_lean_module("M", std::slice::from_ref(&mismatch)),
        validation.map(|_| String::new())
    );
}

#[test]
fn u18_name_and_explicit_prelude_controls_remain_strong() {
    // Binder shadowing control.
    let shadow = goal("demo", Term::eq(sym("k"), Term::var("demo__k")))
        .with_variable("demo__k", Sort::Int)
        .with_symbol(SymbolDeclaration::constant_defined(
            "k",
            Sort::Int,
            Term::int(1),
        ));
    let source = export_lean_module("M", &[shadow]).expect("binder shadow control");
    let defs = private_def_names(&source);
    assert_eq!(defs, vec!["«demo__d0»".to_string()]);
    assert_ne!(defs[0], "«demo__k»");
    let line = theorem_lines(&source)[0];
    assert!(line.contains("(«demo__k» : Int)"), "{line}");
    let conclusion = line
        .strip_prefix("theorem «demo» («demo__k» : Int) : ")
        .unwrap()
        .strip_suffix(" := by")
        .unwrap();
    let mut conclusion = conclusion;
    if conclusion.starts_with('(') && conclusion.ends_with(')') {
        conclusion = &conclusion[1..conclusion.len() - 1];
    }
    let (lhs, rhs) = conclusion.split_once(" = ").expect("equality");
    assert_eq!(lhs, "«demo__d0»");
    assert_eq!(rhs, "«demo__k»");

    // Duplicate mangling control.
    let first = goal("a", Term::eq(sym("b__c"), Term::int(1))).with_symbol(
        SymbolDeclaration::constant_defined("b__c", Sort::Int, Term::int(1)),
    );
    let second = goal("a__b", Term::eq(sym("c"), Term::int(1))).with_symbol(
        SymbolDeclaration::constant_defined("c", Sort::Int, Term::int(1)),
    );
    let source = export_lean_module("M", &[first, second]).expect("duplicate mangling control");
    let defs = private_def_names(&source);
    assert_eq!(defs.len(), 2, "{source}");
    assert_ne!(defs[0], defs[1], "{source}");

    // Reserved-name control.
    let reserved = goal("demo", Term::eq(sym("k"), Term::var("demo__d0")))
        .with_variable("demo__d0", Sort::Int)
        .with_variable("demo__d1", Sort::Int)
        .with_symbol(SymbolDeclaration::constant_defined(
            "k",
            Sort::Int,
            Term::int(1),
        ));
    let source = export_lean_module("M", &[reserved]).expect("reserved control");
    let defs = private_def_names(&source);
    assert_eq!(defs, vec!["«demo__d2»".to_string()]);
    assert!(
        source.contains(":= (1 : Int) -- «demo__d2» = k"),
        "{source}"
    );

    // Automatic exports use direct quoted references and emit zero aliases.
    let automatic = goal("alpha", Term::eq(sym("a-b"), sym("a+b")))
        .with_symbol(SymbolDeclaration::constant("a-b", Sort::Int))
        .with_symbol(SymbolDeclaration::constant("a+b", Sort::Int));
    let exported = export("M", &[automatic]).expect("automatic direct quoted");
    assert!(exported.prelude.aliases.is_empty());
    assert!(!exported.source.contains("abbrev "), "{}", exported.source);
    assert!(
        exported.source.contains("opaque «a-b» : Int"),
        "{}",
        exported.source
    );
    assert!(
        exported.source.contains("opaque «a+b» : Int"),
        "{}",
        exported.source
    );
    assert!(
        exported.source.contains("(«a-b» = «a+b»)"),
        "{}",
        exported.source
    );

    // Explicit-prelude migration of the positive combine-op alias controls.
    let combine = goal(
        "sum/commutative",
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
    let exported = export_with_prelude("M", &[combine], prelude).expect("explicit combine alias");
    assert_eq!(exported.prelude.aliases.len(), 1);
    assert_eq!(exported.prelude.aliases[0].alias, "sym_combine_op");
    assert_eq!(exported.prelude.aliases[0].target, "combine-op");
    let lines: Vec<&str> = exported.source.lines().collect();
    let opaque = lines
        .iter()
        .position(|line| line.trim() == "opaque «combine-op» : Int → Int → Int")
        .unwrap_or_else(|| panic!("missing opaque:\n{}", exported.source));
    let abbrev = lines
        .iter()
        .position(|line| line.trim() == "abbrev «sym_combine_op» := «combine-op»")
        .unwrap_or_else(|| panic!("missing alias:\n{}", exported.source));
    assert!(opaque < abbrev, "{}", exported.source);
    assert!(
        exported
            .source
            .contains("((«sym_combine_op» «a» «b») = («sym_combine_op» «b» «a»))"),
        "{}",
        exported.source
    );

    // Defined-only explicit prelude emits no abbrev and keeps the Int annotation.
    let defined = goal("explicit", Term::eq(sym("a-b"), Term::int(1))).with_symbol(
        SymbolDeclaration::constant_defined("a-b", Sort::Int, Term::int(1)),
    );
    let prelude = LeanPrelude::new().with_alias("sym_a_b", "a-b");
    let exported =
        export_with_prelude("M", std::slice::from_ref(&defined), prelude).expect("defined alias");
    assert!(!exported.source.contains("abbrev "), "{}", exported.source);
    assert!(
        exported
            .source
            .contains("private def «explicit__d0» : Int := (1 : Int) -- «explicit__d0» = a-b"),
        "{}",
        exported.source
    );
}

#[test]
fn deep_renderer_child_entry() {
    if std::env::var("KARPAL_U28_DEEP_CHILD").as_deref() != Ok("1") {
        return;
    }
    let mut sum = Term::int(0);
    for _ in 0..2048 {
        sum = Term::add(sum, Term::int(1));
    }
    let sum_obligation = goal("deep_sum", Term::eq(sum, Term::int(2048)));
    assert_eq!(sum_obligation.validate(), Ok(()));
    let source = export_module_with_prelude("DeepSum", &[sum_obligation], LeanPrelude::new())
        .expect("deep sum renders iteratively");
    assert!(source.contains("theorem «deep_sum»"));

    let mut negation = Term::bool(true);
    for _ in 0..65_535 {
        negation = Term::negate(negation);
    }
    let negation_obligation = goal("deep_negation", negation);
    assert_eq!(negation_obligation.validate(), Ok(()));
    let source =
        export_module_with_prelude("DeepNegation", &[negation_obligation], LeanPrelude::new())
            .expect("deep negation renders iteratively");
    assert!(source.contains("theorem «deep_negation»"));
    println!("\nDEEP_RENDER_COMPLETE");
}

#[test]
fn deep_rendering_is_subprocess_isolated() {
    let executable = std::env::current_exe().expect("current test executable");
    let output = std::process::Command::new(executable)
        .arg("--exact")
        .arg("deep_renderer_child_entry")
        .arg("--nocapture")
        .env("KARPAL_U28_DEEP_CHILD", "1")
        .output()
        .expect("spawn deep child");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "deep renderer child failed or aborted: status={:?}\nstdout:\n{stdout}\nstderr:\n{stderr}",
        output.status
    );
    assert!(
        stdout.lines().any(|line| {
            line == "DEEP_RENDER_COMPLETE" || line.ends_with(" DEEP_RENDER_COMPLETE")
        }),
        "deep renderer child did not report completion: status={:?}\nstdout:\n{stdout}\nstderr:\n{stderr}",
        output.status
    );
}
