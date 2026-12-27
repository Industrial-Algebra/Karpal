// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(any(feature = "std", feature = "alloc"))]

use std::{
    panic::AssertUnwindSafe,
    time::{Duration, Instant},
};

use karpal_proof::IsAssociative;
use karpal_verify::{
    ArithOp, HasIdentity, LeanPrelude, Obligation, ObligationBundle, ObligationError, Origin,
    Parameter, Sort, SymbolDeclaration, Term, VerificationTier, export_kani_bundle,
    export_kani_harness, export_lean_bundle, export_module_with_prelude, export_smt_bundle,
    export_smt_obligation, export_with_prelude,
};

fn origin() -> Origin {
    Origin::new("karpal-verify-tests", "export_ordering")
}

fn base(name: &str, conclusion: Term) -> Obligation {
    Obligation::for_property::<IsAssociative>(
        name,
        origin(),
        VerificationTier::External,
        conclusion,
    )
}

fn first_identifier_position(text: &str, name: &str) -> Option<usize> {
    for (position, _) in text.match_indices(name) {
        let before = text[..position].chars().next_back();
        let after = text[position + name.len()..].chars().next();
        let boundary =
            |ch: Option<char>| ch.is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'));
        if boundary(before) && boundary(after) {
            return Some(position);
        }
    }
    None
}

#[test]
fn smt_definitions_are_emitted_in_dependency_order() {
    let obligation = base("forward", Term::eq(Term::app("a", []), Term::int(1)))
        .with_symbol(SymbolDeclaration::constant_defined(
            "a",
            Sort::Int,
            Term::app("b", []),
        ))
        .with_symbol(SymbolDeclaration::constant_defined(
            "b",
            Sort::Int,
            Term::int(1),
        ));
    assert_eq!(obligation.validate(), Ok(()));
    let smt = export_smt_obligation(&obligation).expect("valid obligation should export");
    let b_decl = smt
        .find("(define-const b Int 1)")
        .expect("b definition should be emitted");
    let a_decl = smt
        .find("(define-const a Int b)")
        .expect("a definition should be emitted");
    assert!(b_decl < a_decl, "b must be defined before a:\n{smt}");

    let set_logic = "(set-logic ALL)\n";
    let region_start = smt.find(set_logic).expect("set-logic line") + set_logic.len();
    let region_end = smt.find("(check-sat)").expect("check-sat line");
    let region = &smt[region_start..region_end];
    for (name, declaration) in [
        ("a", "(define-const a Int b)"),
        ("b", "(define-const b Int 1)"),
    ] {
        let declaration_position = region
            .find(declaration)
            .expect("definition should be in the declaration region");
        let first_use = first_identifier_position(region, name)
            .expect("defined symbol should appear in the declaration region");
        assert!(
            first_use >= declaration_position,
            "`{name}` is referenced before it is declared\n{region}"
        );
    }
}

#[test]
fn lean_definitions_scope_over_the_statement() {
    let obligation = base(
        "demo",
        Term::eq(Term::app("id", [Term::int(0)]), Term::int(0)),
    )
    .with_symbol(SymbolDeclaration::function_defined(
        "id",
        vec![Parameter {
            name: "p".into(),
            sort: Sort::Int,
        }],
        Sort::Int,
        Term::int(1),
    ));
    assert_eq!(obligation.validate(), Ok(()));
    let source = export_module_with_prelude("KarpalVerify", &[obligation], LeanPrelude::new())
        .expect("valid obligation should export");
    let lines: Vec<&str> = source.lines().collect();
    let def_line = lines
        .iter()
        .position(|line| {
            line.trim()
                == "private def «demo__d0» («p» : Int) : Int := (1 : Int) -- «demo__d0» = id"
        })
        .unwrap_or_else(|| panic!("missing private def line:\n{source}"));
    let theorem_line = lines
        .iter()
        .position(|line| line.trim_start().starts_with("theorem «demo»"))
        .unwrap_or_else(|| panic!("missing theorem line:\n{source}"));
    assert!(
        def_line < theorem_line,
        "definition must precede the theorem:\n{source}"
    );
    assert_eq!(
        lines[theorem_line].trim(),
        "theorem «demo» : ((«demo__d0» (0 : Int)) = (0 : Int)) := by"
    );
    assert!(
        lines[theorem_line].contains("«demo__d0»"),
        "theorem statement must use the allocated definition name:\n{source}"
    );
    let proof_start = source.find(":= by").expect("theorem proof header");
    let proof_tail = &source[proof_start..];
    assert!(
        !proof_tail.contains("have"),
        "definitions must not be have-lines inside the proof:\n{source}"
    );
    assert!(
        !proof_tail.contains("let"),
        "definitions must not be let-lines inside the proof:\n{source}"
    );
}

#[test]
fn lean_definitions_of_different_theorems_do_not_collide() {
    let make = |name: &str, value: i64| {
        base(name, Term::eq(Term::app("k", []), Term::int(0))).with_symbol(
            SymbolDeclaration::constant_defined("k", Sort::Int, Term::int(value)),
        )
    };
    let first = make("first", 0);
    let second = make("second", 1);
    assert_eq!(first.validate(), Ok(()));
    assert_eq!(second.validate(), Ok(()));
    let source = export_module_with_prelude("KarpalVerify", &[first, second], LeanPrelude::new())
        .expect("valid obligations should export");
    let definitions: Vec<&str> = source
        .lines()
        .filter(|line| line.trim_start().starts_with("private def "))
        .collect();
    assert_eq!(definitions.len(), 2, "expected two definitions:\n{source}");
    assert_ne!(definitions[0], definitions[1]);
    assert!(
        definitions.iter().any(|line| line.contains("first__d0")),
        "missing first theorem's allocated definition:\n{source}"
    );
    assert!(
        definitions.iter().any(|line| line.contains("second__d0")),
        "missing second theorem's allocated definition:\n{source}"
    );
    let theorem_lines: Vec<&str> = source
        .lines()
        .filter(|line| line.trim_start().starts_with("theorem "))
        .collect();
    assert_eq!(theorem_lines.len(), 2);
    assert!(theorem_lines[0].contains("first__d0"), "{source}");
    assert!(theorem_lines[1].contains("second__d0"), "{source}");
    assert_ne!(
        theorem_lines[0], theorem_lines[1],
        "the two theorems must not expose identical statements:\n{source}"
    );
    assert_ne!(
        definitions[0], definitions[1],
        "the two definitions must not collide"
    );
}

#[test]
fn kani_bindings_follow_dependencies_and_functions_are_emitted_before_the_harness() {
    let obligation = base("kani_order", Term::eq(Term::app("a", []), Term::int(1)))
        .with_symbol(SymbolDeclaration::constant_defined(
            "a",
            Sort::Int,
            Term::app("b", []),
        ))
        .with_symbol(SymbolDeclaration::constant_defined(
            "b",
            Sort::Int,
            Term::int(1),
        ))
        .with_symbol(SymbolDeclaration::function_defined(
            "f",
            vec![Parameter {
                name: "x".into(),
                sort: Sort::Int,
            }],
            Sort::Int,
            Term::var("x"),
        ));
    assert_eq!(obligation.validate(), Ok(()));
    let harness = export_kani_harness(&obligation).expect("valid obligation should export");
    let b_pos = harness
        .source
        .find("fn b() -> i64")
        .unwrap_or_else(|| panic!("missing b definition:\n{}", harness.source));
    let a_pos = harness
        .source
        .find("fn a() -> i64")
        .unwrap_or_else(|| panic!("missing a definition:\n{}", harness.source));
    assert!(
        b_pos < a_pos,
        "b must be defined before a:\n{}",
        harness.source
    );
    let proof_pos = harness
        .source
        .find("#[kani::proof]")
        .expect("harness proof attribute");
    let function_pos = harness
        .source
        .find("fn kani_order__f")
        .unwrap_or_else(|| panic!("missing mangled function item:\n{}", harness.source));
    assert!(
        function_pos < proof_pos,
        "parameterised definition must precede the harness:\n{}",
        harness.source
    );
}

#[test]
fn a_deep_validated_term_renders() {
    let mut sum = Term::int(0);
    for _ in 0..2048 {
        sum = Term::add(sum, Term::int(1));
    }
    let obligation = base("deep_sum", Term::eq(sum, Term::int(2048)));
    assert_eq!(obligation.validate(), Ok(()));
    assert!(
        export_smt_obligation(&obligation).is_ok(),
        "SMT export should render a deep sum"
    );
    assert!(
        export_module_with_prelude(
            "DeepSum",
            std::slice::from_ref(&obligation),
            LeanPrelude::new(),
        )
        .is_ok(),
        "Lean export should render a deep sum"
    );
    assert!(
        export_kani_harness(&obligation).is_ok(),
        "Kani export should render a deep sum"
    );

    let mut negation = Term::bool(true);
    for _ in 0..65_535 {
        negation = Term::negate(negation);
    }
    let deep_negation = Box::leak(Box::new(base("deep_negation", negation)));
    assert_eq!(deep_negation.validate(), Ok(()));
    assert!(
        export_smt_obligation(deep_negation).is_ok(),
        "SMT export should render a deep negation chain"
    );
    assert!(
        export_module_with_prelude(
            "DeepNegation",
            std::slice::from_ref(deep_negation),
            LeanPrelude::new(),
        )
        .is_ok(),
        "Lean export should render a deep negation chain"
    );
    assert!(
        export_kani_harness(deep_negation).is_ok(),
        "Kani export should render a deep negation chain"
    );
}

#[test]
fn lean_arithmetic_renders_each_subterm_once() {
    let mut term = Term::int(0);
    for _ in 0..24 {
        term = Term::add(term, Term::int(1));
    }
    let obligation = base("nested", Term::eq(term, Term::int(24)));
    assert_eq!(obligation.validate(), Ok(()));
    let started = Instant::now();
    let source = export_module_with_prelude(
        "Nested",
        std::slice::from_ref(&obligation),
        LeanPrelude::new(),
    )
    .expect("valid obligation should export");
    let elapsed = started.elapsed();
    assert!(!source.is_empty());
    assert!(
        elapsed < Duration::from_secs(2),
        "depth-24 arithmetic rendering took {elapsed:?}"
    );
}

#[test]
fn the_public_exporters_validate_first() {
    let bad_arity = base(
        "bad_arity",
        Term::eq(Term::arith(ArithOp::Add, [Term::int(1)]), Term::int(0)),
    );
    let undeclared = base("undeclared", Term::eq(Term::var("x"), Term::var("x")));
    let arity_error = ObligationError::ArityMismatch {
        symbol: "+".to_string(),
        expected: 2,
        found: 1,
    };
    let undeclared_error = ObligationError::UndeclaredVariable {
        name: "x".to_string(),
    };

    let arity_results = std::panic::catch_unwind(AssertUnwindSafe(|| {
        (
            export_smt_obligation(&bad_arity),
            export_module_with_prelude(
                "BadArity",
                std::slice::from_ref(&bad_arity),
                LeanPrelude::new(),
            ),
            export_kani_harness(&bad_arity),
        )
    }))
    .expect("exporters must not panic on invalid arity");
    assert_eq!(arity_results.0, Err(arity_error.clone()));
    assert_eq!(arity_results.1, Err(arity_error.clone()));
    assert_eq!(arity_results.2, Err(arity_error));

    let undeclared_results = std::panic::catch_unwind(AssertUnwindSafe(|| {
        (
            export_smt_obligation(&undeclared),
            export_module_with_prelude(
                "Undeclared",
                std::slice::from_ref(&undeclared),
                LeanPrelude::new(),
            ),
            export_kani_harness(&undeclared),
        )
    }))
    .expect("exporters must not panic on undeclared variables");
    assert_eq!(undeclared_results.0, Err(undeclared_error.clone()));
    assert_eq!(undeclared_results.1, Err(undeclared_error.clone()));
    assert_eq!(undeclared_results.2, Err(undeclared_error));
}

#[test]
fn kani_integer_operands_are_typed_and_parenthesised() {
    let obligation = base(
        "overflow_operands",
        Term::eq(
            Term::add(Term::int(i64::MAX), Term::int(1)),
            Term::int(i64::MIN),
        ),
    );
    assert_eq!(obligation.validate(), Ok(()));
    let harness = export_kani_harness(&obligation).expect("valid obligation should export");
    assert!(
        harness
            .source
            .contains("(9223372036854775807i64).checked_add((1i64))"),
        "expected typed parenthesised operands:\n{}",
        harness.source
    );
}

#[test]
fn lean_line_spans_track_the_new_layout() {
    let first =
        base("first", Term::eq(Term::var("x"), Term::var("x"))).with_variable("x", Sort::Int);
    let second =
        base("second", Term::eq(Term::var("y"), Term::var("y"))).with_variable("y", Sort::Int);
    let export = export_with_prelude("KarpalVerify", &[first, second], LeanPrelude::new())
        .expect("valid obligations should export");
    let theorem_lines: Vec<(usize, &str)> = export
        .source
        .lines()
        .enumerate()
        .filter(|(_, line)| line.trim_start().starts_with("theorem "))
        .map(|(index, line)| (index + 1, line))
        .collect();
    assert_eq!(theorem_lines.len(), 2, "{}", export.source);
    for (line_number, line) in theorem_lines {
        let theorem_name = line
            .trim_start()
            .strip_prefix("theorem ")
            .expect("theorem line prefix")
            .split_whitespace()
            .next()
            .expect("theorem name");
        let theorem_name = theorem_name
            .strip_prefix('«')
            .and_then(|rest| rest.strip_suffix('»'))
            .unwrap_or(theorem_name);
        let theorem = export
            .theorems
            .iter()
            .find(|theorem| theorem.theorem_name == theorem_name)
            .unwrap_or_else(|| panic!("missing theorem metadata for {theorem_name}"));
        assert!(
            theorem.contains_line(line_number),
            "theorem {theorem_name} on line {line_number} outside span {}..={}:\n{}",
            theorem.declaration_start_line,
            theorem.declaration_end_line,
            export.source
        );
    }
}

#[test]
fn bundle_exporters_validate_first_and_never_panic() {
    // The three legacy bundle exporters return the validation error; none of
    // them panics on an invalid bundle.
    let invalid = ObligationBundle::new("invalid", Origin::new("karpal-verify-tests", "ordering"))
        .with(Obligation::for_property::<HasIdentity>(
            "undeclared",
            Origin::new("karpal-verify-tests", "ordering"),
            VerificationTier::External,
            Term::var("nowhere"),
        ));
    let panic = std::panic::catch_unwind(|| {
        let smt = export_smt_bundle(&invalid);
        let lean = export_lean_bundle("M", &invalid);
        let kani = export_kani_bundle(&invalid);
        (smt.is_err(), lean.is_err(), kani.is_err())
    })
    .expect("no bundle exporter may panic");
    assert_eq!(panic, (true, true, true));
}
