// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "alloc")]

#[path = "common/fixture.rs"]
mod fixture;

use karpal_proof::IsAssociative;
use karpal_verify::{
    Obligation, ObligationBundle, ObligationError, Origin, Parameter, Sort, SymbolDeclaration,
    Term, VerificationTier, export_kani_bundle, export_kani_harness,
};

mod kani_shim_2024 {
    use std::{
        fs,
        path::{Path, PathBuf},
        process::Command,
        sync::atomic::{AtomicUsize, Ordering},
    };

    const SHIM: &str = r#"
mod kani {
    pub trait AnyKani: Sized {
        fn any_value() -> Self;
    }
    impl AnyKani for bool {
        fn any_value() -> Self {
            match std::env::var("KARPAL_KANI_BOOL").ok().as_deref() {
                Some("true") => true,
                Some("false") | None => false,
                Some(other) => panic!("invalid KARPAL_KANI_BOOL={other}"),
            }
        }
    }
    impl AnyKani for i64 {
        fn any_value() -> Self {
            0
        }
    }
    pub fn any<T: AnyKani>() -> T {
        T::any_value()
    }
    pub fn assume(condition: bool) {
        if !condition {
            println!("PRUNED");
            std::process::exit(0);
        }
    }
    pub fn assert(condition: bool, message: &str) {
        println!("ASSERT_REACHED");
        let hex = message
            .as_bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        println!("ASSERT_MESSAGE_HEX:{hex}");
        assert!(condition, "{}", message);
    }
}
"#;

    fn artifact_paths(label: &str) -> (super::fixture::OwnedFixtureDir, PathBuf, PathBuf) {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let dir = super::fixture::claim_unique("kani-soundness", |attempt| {
            std::env::temp_dir().join(format!(
                "karpal_kani_2024_{}_{}_{}-{attempt}",
                pid, label, id
            ))
        });
        let stem = format!("karpal_kani_2024_{}_{}_{}", std::process::id(), label, id);
        let source_path = dir.join(format!("{stem}.rs"));
        let binary_path = dir.join(format!("{stem}.bin"));
        (dir, source_path, binary_path)
    }

    fn build(
        source: &str,
        harness_name: &str,
        label: &str,
    ) -> Result<(super::fixture::OwnedFixtureDir, PathBuf), String> {
        let (dir, source_path, binary_path) = artifact_paths(label);
        let body = source
            .lines()
            .filter(|line| line.trim() != "#[kani::proof]")
            .collect::<Vec<_>>()
            .join("\n");
        let complete = format!("{SHIM}{body}\nfn main() {{ {harness_name}(); }}\n");
        fs::write(&source_path, complete)
            .map_err(|error| format!("write {}: {error}", source_path.display()))?;
        let output = Command::new("rustc")
            .args(["--edition=2024"])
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
        Ok((dir, binary_path))
    }

    pub fn compile(source: &str, harness_name: &str, label: &str) -> Result<(), String> {
        let (_dir, _binary) = build(source, harness_name, label)?;
        Ok(())
    }

    pub fn compile_and_run(
        source: &str,
        harness_name: &str,
        label: &str,
        bool_value: Option<bool>,
    ) -> Result<(Option<i32>, String, String), String> {
        let (_dir, binary) = build(source, harness_name, label)?;
        run_binary(&binary, bool_value)
    }

    fn run_binary(
        binary: &Path,
        bool_value: Option<bool>,
    ) -> Result<(Option<i32>, String, String), String> {
        let mut command = Command::new(binary);
        match bool_value {
            Some(true) => {
                command.env("KARPAL_KANI_BOOL", "true");
            }
            Some(false) => {
                command.env("KARPAL_KANI_BOOL", "false");
            }
            None => {
                command.env_remove("KARPAL_KANI_BOOL");
            }
        }
        let output = command
            .output()
            .map_err(|error| format!("run {}: {error}", binary.display()))?;
        Ok((
            output.status.code(),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ))
    }
}

fn origin() -> Origin {
    Origin::new("karpal-verify-tests", "kani_soundness")
}

fn goal(name: &str, conclusion: Term) -> Obligation {
    Obligation::for_property::<IsAssociative>(
        name,
        origin(),
        VerificationTier::External,
        conclusion,
    )
}

fn int_param(name: &str) -> Parameter {
    Parameter {
        name: name.to_string(),
        sort: Sort::Int,
    }
}

fn assert_expression(source: &str) -> String {
    let line = source
        .lines()
        .find(|line| line.trim_start().starts_with("kani::assert("))
        .unwrap_or_else(|| panic!("harness lacks kani::assert:\n{source}"));
    let inner = line
        .trim()
        .strip_prefix("kani::assert(")
        .and_then(|rest| rest.strip_suffix(");"))
        .unwrap_or_else(|| panic!("malformed kani::assert line: {line}"));
    let split = inner
        .rfind(", \"")
        .unwrap_or_else(|| panic!("kani::assert line lacks message separator: {line}"));
    inner[..split].to_string()
}

fn assumption_lines(source: &str) -> Vec<String> {
    source
        .lines()
        .filter(|line| line.trim_start().starts_with("kani::assume("))
        .map(|line| line.trim().to_string())
        .collect()
}

fn identifier_tokens(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut tokens = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index].is_ascii_alphabetic() || bytes[index] == b'_' {
            let start = index;
            index += 1;
            while index < bytes.len()
                && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'_')
            {
                index += 1;
            }
            tokens.push(text[start..index].to_string());
        } else {
            index += 1;
        }
    }
    tokens
}

fn call_tokens(expression: &str) -> Vec<String> {
    let bytes = expression.as_bytes();
    let mut tokens = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index].is_ascii_alphabetic() || bytes[index] == b'_' {
            let start = index;
            index += 1;
            while index < bytes.len()
                && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'_')
            {
                index += 1;
            }
            if index < bytes.len() && bytes[index] == b'(' {
                tokens.push(expression[start..index].to_string());
            }
        } else {
            index += 1;
        }
    }
    tokens
}

fn assert_true_run(source: &str, harness_name: &str, label: &str) {
    let (code, stdout, stderr) = kani_shim_2024::compile_and_run(source, harness_name, label, None)
        .unwrap_or_else(|error| panic!("{label} must compile and run:\n{source}\n{error}"));
    assert_eq!(
        code,
        Some(0),
        "{label}: expected success, stdout={stdout:?} stderr={stderr:?}\n{source}"
    );
    assert!(
        stdout.contains("ASSERT_REACHED"),
        "{label}: assertion must be reached, stdout={stdout:?}"
    );
    assert!(
        !stdout.contains("PRUNED"),
        "{label}: true goal must not be pruned, stdout={stdout:?}"
    );
}

fn is_prohibited_control(ch: char) -> bool {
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

fn decoded_assert_message(stdout: &str) -> Vec<u8> {
    let prefix = "ASSERT_MESSAGE_HEX:";
    let line = stdout
        .lines()
        .find(|line| line.starts_with(prefix))
        .unwrap_or_else(|| panic!("missing assertion message bytes in stdout={stdout:?}"));
    let hex = &line[prefix.len()..];
    assert!(hex.len() % 2 == 0, "malformed hex message: {hex:?}");
    (0..hex.len())
        .step_by(2)
        .map(|index| {
            u8::from_str_radix(&hex[index..index + 2], 16)
                .unwrap_or_else(|error| panic!("invalid hex message {hex:?}: {error}"))
        })
        .collect()
}

fn assert_false_run(source: &str, harness_name: &str, label: &str) {
    let (code, stdout, stderr) = kani_shim_2024::compile_and_run(source, harness_name, label, None)
        .unwrap_or_else(|error| panic!("{label} must compile and run:\n{source}\n{error}"));
    assert!(
        code != Some(0),
        "{label}: expected nonzero assertion failure, stdout={stdout:?} stderr={stderr:?}\n{source}"
    );
    assert!(
        stdout.contains("ASSERT_REACHED"),
        "{label}: assertion must be reached before failing, stdout={stdout:?}"
    );
    assert!(
        !stdout.contains("PRUNED"),
        "{label}: premise-free false must not be pruned, stdout={stdout:?}"
    );
}

#[test]
fn nested_boolean_grouping_is_exact_and_semantic() {
    let simple_eq = goal("simple_eq", Term::eq(Term::bool(true), Term::bool(false)));
    let simple = export_kani_harness(&simple_eq).expect("simple equality exports");
    assert_eq!(assert_expression(&simple.source), "((true) == (false))");
    assert_false_run(&simple.source, &simple.harness_name, "simple_eq");

    // #18 left operand witness: true with the wrapper, false without it.
    let left_witness = goal(
        "left_and_witness",
        Term::eq(
            Term::and([Term::bool(false), Term::bool(true)]),
            Term::bool(false),
        ),
    );
    let left = export_kani_harness(&left_witness).expect("left witness exports");
    assert_eq!(
        assert_expression(&left.source),
        "(((false) && (true)) == (false))"
    );
    assert_true_run(&left.source, &left.harness_name, "left_and_witness");

    // #18 right operand witness: true with the wrapper, false without it.
    let right_witness = goal(
        "right_and_witness",
        Term::eq(
            Term::bool(false),
            Term::and([Term::bool(true), Term::bool(false)]),
        ),
    );
    let right = export_kani_harness(&right_witness).expect("right witness exports");
    assert_eq!(
        assert_expression(&right.source),
        "((false) == ((true) && (false)))"
    );
    assert_true_run(&right.source, &right.harness_name, "right_and_witness");

    let false_implies = goal(
        "false_implies",
        Term::implies(Term::bool(true), Term::bool(false)),
    );
    let implies_false = export_kani_harness(&false_implies).expect("false implication exports");
    assert_eq!(
        assert_expression(&implies_false.source),
        "((!(true)) || (false))"
    );
    assert_false_run(
        &implies_false.source,
        &implies_false.harness_name,
        "false_implies",
    );

    let true_implies = goal(
        "true_implies",
        Term::implies(Term::bool(false), Term::bool(true)),
    );
    let implies_true = export_kani_harness(&true_implies).expect("true implication exports");
    assert_eq!(
        assert_expression(&implies_true.source),
        "((!(false)) || (true))"
    );
    assert_true_run(
        &implies_true.source,
        &implies_true.harness_name,
        "true_implies",
    );

    let nested = goal(
        "nested_or_not_implies",
        Term::or([
            Term::negate(Term::bool(false)),
            Term::implies(Term::bool(false), Term::bool(false)),
        ]),
    );
    let nested_harness = export_kani_harness(&nested).expect("nested boolean exports");
    assert_eq!(
        assert_expression(&nested_harness.source),
        "(!(false)) || (((!(false)) || (false)))"
    );
    assert_true_run(
        &nested_harness.source,
        &nested_harness.harness_name,
        "nested_or_not_implies",
    );

    let nested_eq = goal(
        "nested_eq",
        Term::eq(
            Term::eq(Term::bool(true), Term::bool(false)),
            Term::bool(false),
        ),
    );
    let nested_eq_harness = export_kani_harness(&nested_eq).expect("nested equality exports");
    assert_eq!(
        assert_expression(&nested_eq_harness.source),
        "((((true) == (false))) == (false))"
    );
    assert_true_run(
        &nested_eq_harness.source,
        &nested_eq_harness.harness_name,
        "nested_eq",
    );

    let implies_eq = goal(
        "eq_implies_false_false",
        Term::eq(
            Term::implies(Term::bool(false), Term::bool(false)),
            Term::bool(false),
        ),
    );
    let implies_eq_harness =
        export_kani_harness(&implies_eq).expect("equality over implication exports");
    assert_eq!(
        assert_expression(&implies_eq_harness.source),
        "((((!(false)) || (false))) == (false))"
    );
    assert_false_run(
        &implies_eq_harness.source,
        &implies_eq_harness.harness_name,
        "eq_implies_false_false",
    );

    let true_control = goal("true_control", Term::bool(true));
    let control = export_kani_harness(&true_control).expect("true control exports");
    assert_eq!(assert_expression(&control.source), "true");
    assert_true_run(&control.source, &control.harness_name, "true_control");
}

#[test]
fn assumptions_prune_or_reach_assertion_in_order() {
    let obligation = goal(
        "assumptions",
        Term::and([Term::var("match"), Term::app("is_zero", [Term::int(0)])]),
    )
    .with_variable("match", Sort::Bool)
    .with_symbol(SymbolDeclaration::function_defined(
        "is_zero",
        vec![int_param("x")],
        Sort::Bool,
        Term::eq(Term::var("x"), Term::int(0)),
    ))
    .with_assumption(Term::app("is_zero", [Term::int(0)]))
    .with_assumption(Term::var("match"));
    assert_eq!(obligation.validate(), Ok(()));

    let harness = export_kani_harness(&obligation).expect("defined assumptions export");
    assert_eq!(
        assumption_lines(&harness.source),
        vec![
            "kani::assume(assumptions__is_zero((0i64)));".to_string(),
            "kani::assume(karpal_match);".to_string(),
        ],
        "assumptions must preserve source order and shared environments:\n{}",
        harness.source
    );
    assert!(
        harness
            .source
            .contains("fn assumptions__is_zero(x: i64) -> bool"),
        "defined predicate must be emitted with its parameter environment:\n{}",
        harness.source
    );
    assert!(
        harness.source.contains("((x) == ((0i64)))"),
        "predicate body must use its parameter mapping:\n{}",
        harness.source
    );
    assert!(
        harness.source.contains(
            "kani::assert((karpal_match) && (assumptions__is_zero((0i64))), \"assumptions\");"
        ),
        "conclusion must use both shared environments:\n{}",
        harness.source
    );

    let (false_code, false_stdout, false_stderr) = kani_shim_2024::compile_and_run(
        &harness.source,
        &harness.harness_name,
        "premise_false",
        Some(false),
    )
    .expect("false-premise harness compiles");
    assert_eq!(
        false_code,
        Some(0),
        "assume(false) must prune successfully, stdout={false_stdout:?} stderr={false_stderr:?}"
    );
    assert!(false_stdout.contains("PRUNED"), "stdout={false_stdout:?}");
    assert!(
        !false_stdout.contains("ASSERT_REACHED"),
        "pruned execution must not reach the assertion, stdout={false_stdout:?}"
    );

    let (true_code, true_stdout, true_stderr) = kani_shim_2024::compile_and_run(
        &harness.source,
        &harness.harness_name,
        "premise_true",
        Some(true),
    )
    .expect("true-premise harness compiles");
    assert_eq!(
        true_code,
        Some(0),
        "assume(true) must reach the assertion, stdout={true_stdout:?} stderr={true_stderr:?}"
    );
    assert!(
        true_stdout.contains("ASSERT_REACHED"),
        "stdout={true_stdout:?}"
    );
    assert!(
        !true_stdout.contains("PRUNED"),
        "true premise must not be pruned, stdout={true_stdout:?}"
    );

    let premise_free_false = goal("premise_free_false", Term::bool(false));
    let premise_free =
        export_kani_harness(&premise_free_false).expect("premise-free false exports");
    assert!(
        assumption_lines(&premise_free.source).is_empty(),
        "premise-free harness must emit no assume:\n{}",
        premise_free.source
    );
    assert_false_run(
        &premise_free.source,
        &premise_free.harness_name,
        "premise_free_false",
    );

    let with_premise = goal(
        "premise_pair",
        Term::eq(Term::var("match"), Term::bool(true)),
    )
    .with_variable("match", Sort::Bool)
    .with_assumption(Term::var("match"));
    let without_premise = goal(
        "premise_pair",
        Term::eq(Term::var("match"), Term::bool(true)),
    )
    .with_variable("match", Sort::Bool);
    assert_ne!(
        with_premise.digest().expect("valid digest"),
        without_premise.digest().expect("valid digest")
    );
    let with_harness = export_kani_harness(&with_premise).expect("premise exports");
    let without_harness = export_kani_harness(&without_premise).expect("no premise exports");
    assert_ne!(with_harness.source, without_harness.source);
    assert!(
        with_harness.source.contains("kani::assume(karpal_match);"),
        "with premise must emit the assumption:\n{}",
        with_harness.source
    );
    assert!(
        assumption_lines(&without_harness.source).is_empty(),
        "without premise must emit no assumption:\n{}",
        without_harness.source
    );
}

#[test]
fn rust_2024_identifier_allocation_is_total_and_injective() {
    let harness_cases = [
        ("_", "karpal__"),
        ("!", "karpal__"),
        ("None", "karpal_None"),
        ("Some", "karpal_Some"),
        ("Ok", "karpal_Ok"),
        ("Err", "karpal_Err"),
        ("match", "karpal_match"),
        ("gen", "karpal_gen"),
        ("try", "karpal_try"),
        ("async", "karpal_async"),
        ("await", "karpal_await"),
        ("self", "karpal_self"),
        ("karpal_match", "karpal_match"),
        ("true", "karpal_true"),
    ];
    for (index, (source_name, expected_name)) in harness_cases.iter().enumerate() {
        let obligation = goal(source_name, Term::bool(true));
        let harness = export_kani_harness(&obligation)
            .unwrap_or_else(|error| panic!("harness name `{source_name}`: {error}"));
        assert_eq!(harness.harness_name, *expected_name);
        assert!(
            harness.source.contains(&format!("fn {expected_name}()")),
            "harness `{source_name}` must allocate `{expected_name}`:\n{}",
            harness.source
        );
        assert_true_run(
            &harness.source,
            &harness.harness_name,
            &format!("harness_{index}"),
        );
    }

    let function_names = [
        "_",
        "!",
        "None",
        "Some",
        "Ok",
        "Err",
        "match",
        "karpal_match",
        "gen",
        "try",
        "async",
        "await",
    ];
    let mut function_obligation = goal(
        "function_case",
        Term::and(
            function_names
                .iter()
                .enumerate()
                .map(|(index, name)| Term::eq(Term::app(*name, []), Term::int(index as i64))),
        ),
    );
    for (index, name) in function_names.iter().enumerate() {
        function_obligation = function_obligation.with_symbol(SymbolDeclaration::constant_defined(
            *name,
            Sort::Int,
            Term::int(index as i64),
        ));
    }
    assert_eq!(function_obligation.validate(), Ok(()));
    let function_harness =
        export_kani_harness(&function_obligation).expect("special function names export");
    let function_lines: Vec<&str> = function_harness
        .source
        .lines()
        .filter(|line| line.starts_with("fn ") && line.contains("() -> i64"))
        .collect();
    let mut allocated_functions = Vec::new();
    for line in &function_lines {
        let name = line
            .strip_prefix("fn ")
            .and_then(|rest| rest.split('(').next())
            .expect("function declaration name");
        allocated_functions.push(name.to_string());
    }
    let expected_functions = [
        "karpal__",
        "karpal___1",
        "karpal_None",
        "karpal_Some",
        "karpal_Ok",
        "karpal_Err",
        "karpal_match",
        "karpal_match_1",
        "karpal_gen",
        "karpal_try",
        "karpal_async",
        "karpal_await",
    ];
    assert_eq!(
        allocated_functions, expected_functions,
        "function declaration positions must map exactly:\n{}",
        function_harness.source
    );
    let conclusion = assert_expression(&function_harness.source);
    assert_eq!(
        call_tokens(&conclusion),
        expected_functions,
        "conclusion must reference each original function position exactly: {conclusion}"
    );
    assert_true_run(
        &function_harness.source,
        &function_harness.harness_name,
        "function_case",
    );

    let variable_names = [
        "_",
        "!",
        "None",
        "Some",
        "Ok",
        "Err",
        "gen",
        "try",
        "match",
        "karpal_match",
        "async",
        "await",
    ];
    let mut variable_obligation = goal(
        "variable_case",
        Term::and(
            variable_names
                .iter()
                .map(|name| Term::eq(Term::var(*name), Term::bool(true))),
        ),
    );
    for name in variable_names {
        variable_obligation = variable_obligation.with_variable(name, Sort::Bool);
    }
    assert_eq!(variable_obligation.validate(), Ok(()));
    let variable_harness =
        export_kani_harness(&variable_obligation).expect("special variable names export");
    let mut allocated_variables = Vec::new();
    for line in variable_harness.source.lines() {
        if let Some(rest) = line.trim_start().strip_prefix("let ") {
            let name = rest.split(':').next().expect("let binding name").trim();
            allocated_variables.push(name.to_string());
        }
    }
    let expected_variables = [
        "karpal__",
        "karpal___1",
        "karpal_None",
        "karpal_Some",
        "karpal_Ok",
        "karpal_Err",
        "karpal_gen",
        "karpal_try",
        "karpal_match",
        "karpal_match_1",
        "karpal_async",
        "karpal_await",
    ];
    assert_eq!(
        allocated_variables, expected_variables,
        "variable declaration positions must map exactly:\n{}",
        variable_harness.source
    );
    let variable_conclusion = assert_expression(&variable_harness.source);
    let variable_tokens = identifier_tokens(&variable_conclusion)
        .into_iter()
        .filter(|token| token != "true")
        .collect::<Vec<_>>();
    assert_eq!(
        variable_tokens, expected_variables,
        "conclusion must reference each original variable position exactly: {variable_conclusion}"
    );
    let (code, stdout, stderr) = kani_shim_2024::compile_and_run(
        &variable_harness.source,
        &variable_harness.harness_name,
        "variable_case",
        Some(true),
    )
    .unwrap_or_else(|error| panic!("variable_case must compile:\n{error}"));
    assert_eq!(code, Some(0), "stdout={stdout:?} stderr={stderr:?}");
    assert!(stdout.contains("ASSERT_REACHED"));

    let parameter_names = [
        "_",
        "!",
        "None",
        "Some",
        "Ok",
        "Err",
        "match",
        "karpal_match",
        "gen",
        "try",
        "async",
        "await",
        "self",
        "Self",
        "dyn",
        "abstract",
        "become",
        "box",
        "do",
        "final",
        "macro",
        "override",
        "priv",
        "typeof",
        "unsized",
        "virtual",
        "yield",
        "crate",
        "super",
        "move",
        "ref",
        "type",
        "where",
    ];
    let parameter_obligation = goal(
        "parameter_case",
        Term::app(
            "special_params",
            parameter_names
                .iter()
                .enumerate()
                .map(|(index, _)| Term::int(index as i64)),
        ),
    )
    .with_symbol(SymbolDeclaration::function_defined(
        "special_params",
        parameter_names.iter().map(|name| int_param(name)).collect(),
        Sort::Bool,
        Term::and(
            parameter_names
                .iter()
                .enumerate()
                .map(|(index, name)| Term::eq(Term::var(*name), Term::int(index as i64))),
        ),
    ));
    assert_eq!(parameter_obligation.validate(), Ok(()));
    let parameter_harness =
        export_kani_harness(&parameter_obligation).expect("special parameter names export");
    let signature = parameter_harness
        .source
        .lines()
        .find(|line| line.starts_with("fn parameter_case__special_params("))
        .unwrap_or_else(|| {
            panic!(
                "missing parameterized function:\n{}",
                parameter_harness.source
            )
        });
    let inside = signature
        .strip_prefix("fn parameter_case__special_params(")
        .and_then(|rest| rest.split(") ->").next())
        .expect("parameter list");
    let mut allocated_parameters = Vec::new();
    for parameter in inside.split(',') {
        let name = parameter.split(':').next().expect("parameter name").trim();
        allocated_parameters.push(name.to_string());
    }
    let expected_parameters = [
        "karpal__",
        "karpal___1",
        "karpal_None",
        "karpal_Some",
        "karpal_Ok",
        "karpal_Err",
        "karpal_match",
        "karpal_match_1",
        "karpal_gen",
        "karpal_try",
        "karpal_async",
        "karpal_await",
        "karpal_self",
        "karpal_Self",
        "karpal_dyn",
        "karpal_abstract",
        "karpal_become",
        "karpal_box",
        "karpal_do",
        "karpal_final",
        "karpal_macro",
        "karpal_override",
        "karpal_priv",
        "karpal_typeof",
        "karpal_unsized",
        "karpal_virtual",
        "karpal_yield",
        "karpal_crate",
        "karpal_super",
        "karpal_move",
        "karpal_ref",
        "karpal_type",
        "karpal_where",
    ];
    assert_eq!(
        allocated_parameters, expected_parameters,
        "parameter declaration positions must map exactly:\n{}",
        parameter_harness.source
    );
    let body_line = parameter_harness
        .source
        .lines()
        .skip_while(|line| !line.starts_with("fn parameter_case__special_params("))
        .nth(1)
        .expect("parameter function body line");
    let body_tokens = identifier_tokens(body_line)
        .into_iter()
        .filter(|token| token != "i64")
        .collect::<Vec<_>>();
    assert_eq!(
        body_tokens, expected_parameters,
        "function body must reference each original parameter position exactly: {body_line}"
    );
    assert_true_run(
        &parameter_harness.source,
        &parameter_harness.harness_name,
        "parameter_case",
    );

    for name in ["true", "false"] {
        let symbol = goal("reserved_symbol", Term::bool(true))
            .with_symbol(SymbolDeclaration::constant(name, Sort::Int));
        assert_eq!(
            symbol.validate(),
            Err(ObligationError::ReservedName {
                name: name.to_string(),
            })
        );
        let variable = goal("reserved_variable", Term::bool(true)).with_variable(name, Sort::Int);
        assert_eq!(
            variable.validate(),
            Err(ObligationError::ReservedName {
                name: name.to_string(),
            })
        );
        let parameter = goal("reserved_parameter", Term::bool(true)).with_symbol(
            SymbolDeclaration::function_defined(
                "f",
                vec![int_param(name)],
                Sort::Int,
                Term::int(0),
            ),
        );
        assert_eq!(
            parameter.validate(),
            Err(ObligationError::ReservedName {
                name: name.to_string(),
            })
        );
    }
}

#[test]
fn opaque_symbols_are_refused_typedly() {
    let zero_argument = goal("opaque_k", Term::eq(Term::app("k", []), Term::int(1)))
        .with_symbol(SymbolDeclaration::constant("k", Sort::Int));

    let parameterized = goal(
        "opaque_f",
        Term::eq(Term::app("f", [Term::int(0)]), Term::int(0)),
    )
    .with_symbol(SymbolDeclaration::function(
        "f",
        vec![int_param("x")],
        Sort::Int,
    ));

    let punctuation = goal("opaque_brace", Term::eq(Term::app("a{", []), Term::int(0)))
        .with_symbol(SymbolDeclaration::constant("a{", Sort::Int));

    for obligation in [zero_argument, parameterized, punctuation] {
        assert_eq!(obligation.validate(), Ok(()));
        match export_kani_harness(&obligation) {
            Err(ObligationError::UnsupportedExport { backend, reason }) => {
                assert_eq!(backend, "kani");
                assert!(!reason.is_empty(), "the refusal must carry a reason");
            }
            other => panic!(
                "opaque obligation `{}` must be refused typed, got {other:?}",
                obligation.name
            ),
        }
        let bundle = ObligationBundle::new("opaque", origin()).with(obligation);
        match export_kani_bundle(&bundle) {
            Err(ObligationError::UnsupportedExport { backend, .. }) => assert_eq!(backend, "kani"),
            other => panic!("opaque bundle must be refused typed, got {other:?}"),
        }
    }
}

#[test]
fn defined_dependencies_checked_arithmetic_and_w4_still_compile() {
    let const_ref = goal(
        "const_ref",
        Term::eq(Term::app("f", [Term::int(0)]), Term::int(1)),
    )
    .with_symbol(SymbolDeclaration::function_defined(
        "f",
        vec![int_param("x")],
        Sort::Int,
        Term::app("k", []),
    ))
    .with_symbol(SymbolDeclaration::constant_defined(
        "k",
        Sort::Int,
        Term::int(1),
    ));
    assert_eq!(const_ref.validate(), Ok(()));
    let const_ref_harness = export_kani_harness(&const_ref).expect("const_ref exports");
    assert_true_run(
        &const_ref_harness.source,
        &const_ref_harness.harness_name,
        "const_ref",
    );

    let predicate = goal("predicate", Term::app("f", [Term::int(0)])).with_symbol(
        SymbolDeclaration::function_defined(
            "f",
            vec![int_param("x")],
            Sort::Bool,
            Term::eq(Term::var("x"), Term::int(0)),
        ),
    );
    assert_eq!(predicate.validate(), Ok(()));
    let predicate_harness = export_kani_harness(&predicate).expect("predicate exports");
    assert_true_run(
        &predicate_harness.source,
        &predicate_harness.harness_name,
        "predicate",
    );

    let arith_var = goal(
        "arith_var",
        Term::eq(Term::add(Term::var("x"), Term::int(0)), Term::var("x")),
    )
    .with_variable("x", Sort::Int);
    assert_eq!(arith_var.validate(), Ok(()));
    let arith_var_harness = export_kani_harness(&arith_var).expect("arith_var exports");
    assert!(
        arith_var_harness
            .source
            .contains("let x: i64 = kani::any();"),
        "quantified variable must be typed:\n{}",
        arith_var_harness.source
    );
    assert!(arith_var_harness.source.contains("checked_add"));
    assert_true_run(
        &arith_var_harness.source,
        &arith_var_harness.harness_name,
        "arith_var",
    );

    let arithmetic = goal(
        "arithmetic",
        Term::eq(Term::app("inc", [Term::int(0)]), Term::int(1)),
    )
    .with_symbol(SymbolDeclaration::function_defined(
        "inc",
        vec![int_param("x")],
        Sort::Int,
        Term::add(Term::var("x"), Term::int(1)),
    ));
    assert_eq!(arithmetic.validate(), Ok(()));
    let arithmetic_harness = export_kani_harness(&arithmetic).expect("arithmetic exports");
    assert!(arithmetic_harness.source.contains("checked_add"));
    assert_true_run(
        &arithmetic_harness.source,
        &arithmetic_harness.harness_name,
        "arithmetic",
    );

    // W4: the checked-literal case must still compile, not become a refusal.
    let w4 = goal(
        "generated_expression",
        Term::eq(
            Term::add(Term::int(i64::MAX), Term::int(1)),
            Term::int(i64::MIN),
        ),
    );
    assert_eq!(w4.validate(), Ok(()));
    let w4_harness = export_kani_harness(&w4).expect("W4 must export, not refuse");
    assert!(
        w4_harness
            .source
            .contains("(9223372036854775807i64).checked_add((1i64))"),
        "expected typed checked arithmetic:\n{}",
        w4_harness.source
    );
    kani_shim_2024::compile(&w4_harness.source, &w4_harness.harness_name, "w4")
        .unwrap_or_else(|error| panic!("W4 harness must compile:\n{}\n{error}", w4_harness.source));
}

#[test]
fn kani_direction_controls_are_escaped_in_literals_and_comments() {
    fn check_harness(name: &str, property: &'static str, label: &str) -> String {
        let mut obligation = goal(name, Term::bool(true));
        obligation.property = property;
        let harness = export_kani_harness(&obligation)
            .unwrap_or_else(|error| panic!("{label}: export failed: {error}"));

        let (code, stdout, stderr) =
            kani_shim_2024::compile_and_run(&harness.source, &harness.harness_name, label, None)
                .unwrap_or_else(|error| {
                    panic!(
                        "{label}: harness must compile and run:\n{}\n{error}",
                        harness.source
                    )
                });
        assert_eq!(
            code,
            Some(0),
            "{label}: expected success, stdout={stdout:?} stderr={stderr:?}\n{}",
            harness.source
        );
        assert!(
            stdout.contains("ASSERT_REACHED"),
            "{label}: assertion must be reached, stdout={stdout:?}"
        );
        assert!(
            !stdout.contains("PRUNED"),
            "{label}: true control must not be pruned, stdout={stdout:?}"
        );
        assert_eq!(
            decoded_assert_message(&stdout),
            name.as_bytes(),
            "{label}: assertion message must decode to the original name bytes:\n{}",
            harness.source
        );

        let lines: Vec<&str> = harness.source.split('\n').collect();
        assert_eq!(
            lines.len(),
            7,
            "{label}: metadata must remain on single physical lines:\n{}",
            harness.source
        );
        for line in &lines {
            assert!(
                line.chars().all(|ch| !is_prohibited_control(ch)),
                "{label}: raw control or direction character in line {line:?}:\n{}",
                harness.source
            );
        }
        assert!(
            lines[3].starts_with("    // property: "),
            "{label}: missing property comment:\n{}",
            harness.source
        );
        assert!(
            lines[4].starts_with("    kani::assert(true, "),
            "{label}: missing assertion line:\n{}",
            harness.source
        );
        harness.source
    }

    let name_cases = [
        ("r6_direction", "x\u{202e}".to_string()),
        (
            "bidi_202a_202e",
            "bidi_\u{202a}a\u{202b}b\u{202c}c\u{202d}d\u{202e}e".to_string(),
        ),
        (
            "bidi_2066_2069",
            "bidi_\u{2066}a\u{2067}b\u{2068}c\u{2069}d".to_string(),
        ),
        (
            "quote_backslash_newline",
            "quote\"backslash\\newline\nnext\r\t".to_string(),
        ),
        (
            "controls",
            "ctrl\u{0085}\u{007f}\u{0001}\u{009f}\u{2028}\u{2029}\u{061c}\u{200e}\u{200f}"
                .to_string(),
        ),
        ("attribute_literal", "x#[kani::proof]".to_string()),
        ("ordinary", "law".to_string()),
    ];
    for (label, name) in &name_cases {
        let source = check_harness(name, "associativity", label);
        if *label == "r6_direction" {
            assert!(
                source.contains("\\u{202e}"),
                "exact R6 name must be escaped in the string literal:\n{source}"
            );
            assert!(
                !source.contains('\u{202e}'),
                "raw R6 direction control must not survive:\n{source}"
            );
        }
        if *label == "quote_backslash_newline" {
            assert!(
                source.contains("\\\""),
                "quote must remain escaped:\n{source}"
            );
            assert!(
                source.contains("\\\\"),
                "backslash must remain escaped:\n{source}"
            );
            assert!(
                source.contains("\\n"),
                "newline must remain escaped:\n{source}"
            );
        }
        if *label == "ordinary" {
            assert!(source.contains("kani::assert(true, \"law\");"));
        }
    }

    let property_cases: &[&'static str] = &[
        "associativity\nfn injected() {}\n//",
        "direction \u{202e} \u{202a}\u{2066}\u{2069}",
        "controls \r\t\u{0085}\u{007f}\u{0001}\u{009f}\u{2028}\u{2029}\u{061c}\u{200e}\u{200f}",
        "ordinary λ; π →",
    ];
    for (index, property) in property_cases.iter().enumerate() {
        let source = check_harness(
            "property_case\u{202e}",
            property,
            &format!("property_{index}"),
        );
        if *property == "ordinary λ; π →" {
            assert!(
                source.contains("    // property: ordinary λ; π →\n"),
                "ordinary Unicode and semicolons must remain readable:\n{source}"
            );
        }
    }
}
