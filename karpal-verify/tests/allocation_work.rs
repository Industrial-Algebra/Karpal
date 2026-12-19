// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::env;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use karpal_verify::{
    Declaration, Obligation, ObligationError, Origin, Parameter, Sort, SymbolDeclaration, Term,
    VerificationTier, export_kani_harness,
};

const CHILD_ENV: &str = "KARPAL_U35_ALLOC_CHILD";
const CHILD_ENTRY: &str = "u35_allocation_child_entrypoint";

thread_local! {
    static MEASURE: Cell<bool> = const { Cell::new(false) };
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

struct CountingAllocator;

fn note_allocation() {
    let _ = MEASURE.try_with(|measure| {
        if measure.get() {
            let _ = ALLOCATIONS.try_with(|count| count.set(count.get() + 1));
        }
    });
}

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer = unsafe { System.alloc(layout) };
        if !pointer.is_null() {
            note_allocation();
        }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) };
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let pointer = unsafe { System.alloc_zeroed(layout) };
        if !pointer.is_null() {
            note_allocation();
        }
        pointer
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let new_pointer = unsafe { System.realloc(pointer, layout, new_size) };
        if !new_pointer.is_null() {
            note_allocation();
        }
        new_pointer
    }
}

#[global_allocator]
static GLOBAL: CountingAllocator = CountingAllocator;

struct MeasureGuard;

impl Drop for MeasureGuard {
    fn drop(&mut self) {
        MEASURE.with(|measure| measure.set(false));
    }
}

fn measure<T>(work: impl FnOnce() -> T) -> (T, usize) {
    ALLOCATIONS.with(|count| count.set(0));
    MEASURE.with(|measure| measure.set(true));
    let guard = MeasureGuard;
    let value = work();
    drop(guard);
    let allocations = ALLOCATIONS.with(Cell::get);
    (value, allocations)
}

fn origin() -> Origin {
    Origin::new("karpal-verify-tests", "allocation_work")
}

fn work_bound(n: usize) -> usize {
    let ceil_log = (usize::BITS - n.leading_zeros()) as usize;
    32 * n * ceil_log + 1024
}

fn allocation_floor(kind: &str, n: usize) -> usize {
    match kind {
        "plain" => 4 * n + 64,
        "wide" => 4 * n + 128,
        "kani" => 12 * n + 256,
        "param" => 24 * n + 256,
        "zero" => 12 * n + 256,
        other => panic!("unknown workload kind `{other}`"),
    }
}

fn plain_obligation(n: usize) -> Obligation {
    let declarations = (0..n)
        .map(|index| {
            Declaration::Symbol(SymbolDeclaration::constant_defined(
                format!("v{index}"),
                Sort::Bool,
                Term::bool(true),
            ))
        })
        .collect();
    Obligation {
        name: "law".to_string(),
        property: "p",
        declarations,
        assumptions: Vec::new(),
        conclusion: Term::bool(true),
        origin: origin(),
        tier: VerificationTier::External,
    }
}

fn wide_obligation(n: usize) -> Obligation {
    let mut obligation = plain_obligation(n);
    let body = Term::And(
        (0..n)
            .map(|index| Term::app(format!("v{index}"), []))
            .collect(),
    );
    obligation
        .declarations
        .push(Declaration::Symbol(SymbolDeclaration::constant_defined(
            "wide",
            Sort::Bool,
            body,
        )));
    obligation
}

fn int_param(name: &str) -> Parameter {
    Parameter {
        name: name.to_string(),
        sort: Sort::Int,
    }
}

fn parameterized_obligation(n: usize) -> Obligation {
    let declarations = (0..n)
        .map(|index| {
            Declaration::Symbol(SymbolDeclaration::function_defined(
                format!("f{index}"),
                vec![int_param("x")],
                Sort::Int,
                Term::var("x"),
            ))
        })
        .collect();
    Obligation {
        name: "law".to_string(),
        property: "p",
        declarations,
        assumptions: Vec::new(),
        conclusion: Term::bool(true),
        origin: origin(),
        tier: VerificationTier::External,
    }
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn log_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("karpal-verify has a workspace parent")
        .join("target")
        .join("gates")
        .join("u35-allocation_work.log")
}

fn retain_log(line: &str) {
    let path = log_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{line}");
    }
}

fn emit_marker(line: &str) {
    // Start on a fresh line: libtest writes `test <name> ... ` without a
    // trailing newline, even in serial runs, before captured output appears.
    println!("\n{line}");
    retain_log(&format!("child: {line}"));
}

fn child_field<'a>(marker: &'a str, key: &str) -> Option<&'a str> {
    marker.split('|').find_map(|part| {
        let (name, value) = part.split_once('=')?;
        (name == key).then_some(value)
    })
}

fn run_alloc_child(workload: &str) {
    let (kind, n_text) = workload
        .split_once(':')
        .unwrap_or_else(|| panic!("bad workload `{workload}`"));
    let n: usize = n_text.parse().expect("workload n must be an integer");
    match kind {
        "plain" => {
            let obligation = plain_obligation(n);
            let (result, allocations) = measure(|| obligation.validate());
            assert_eq!(result, Ok(()));
            emit_marker(&format!(
                "U35|kind=plain|n={n}|allocations={allocations}|status=ok"
            ));
        }
        "wide" => {
            let obligation = wide_obligation(n);
            let (result, allocations) = measure(|| obligation.validate());
            assert_eq!(result, Ok(()));
            emit_marker(&format!(
                "U35|kind=wide|n={n}|allocations={allocations}|status=ok"
            ));
        }
        "kani" | "zero" => {
            let obligation = plain_obligation(n);
            let (result, allocations) = measure(|| export_kani_harness(&obligation));
            let harness = result.expect("plain Kani export succeeds");
            let hash = fnv1a(harness.source.as_bytes());
            emit_marker(&format!(
                "U35|kind={kind}|n={n}|allocations={allocations}|status=ok|len={}|hash={hash:016x}",
                harness.source.len()
            ));
        }
        "param" => {
            let obligation = parameterized_obligation(n);
            let (result, allocations) = measure(|| export_kani_harness(&obligation));
            let harness = result.expect("parameterized Kani export succeeds");
            let hash = fnv1a(harness.source.as_bytes());
            emit_marker(&format!(
                "U35|kind=param|n={n}|allocations={allocations}|status=ok|len={}|hash={hash:016x}",
                harness.source.len()
            ));
        }
        "alloc" | "alloc_zeroed" | "realloc" => {
            assert!(n > 0, "allocator calibration workload requires n > 0");
            let layout = Layout::from_size_align(8, 8).expect("calibration layout");
            let grown = Layout::from_size_align(16, 8).expect("grown calibration layout");
            let mut pointers = Vec::new();
            if kind == "realloc" {
                for _ in 0..n {
                    let pointer = unsafe { GLOBAL.alloc(layout) };
                    assert!(!pointer.is_null(), "calibration realloc base alloc failed");
                    unsafe { pointer.write(0xAB) };
                    pointers.push(pointer);
                }
            }
            let ((), allocations) = measure(|| match kind {
                "alloc" => {
                    for _ in 0..n {
                        unsafe {
                            let pointer = GLOBAL.alloc(layout);
                            assert!(!pointer.is_null(), "calibration alloc failed");
                            pointer.write(0x5A);
                            GLOBAL.dealloc(pointer, layout);
                        }
                    }
                }
                "alloc_zeroed" => {
                    for _ in 0..n {
                        unsafe {
                            let pointer = GLOBAL.alloc_zeroed(layout);
                            assert!(!pointer.is_null(), "calibration alloc_zeroed failed");
                            assert_eq!(pointer.read(), 0, "alloc_zeroed must return zeroed memory");
                            GLOBAL.dealloc(pointer, layout);
                        }
                    }
                }
                "realloc" => {
                    for pointer in &mut pointers {
                        unsafe {
                            let grown_pointer = GLOBAL.realloc(*pointer, layout, grown.size());
                            assert!(!grown_pointer.is_null(), "calibration realloc failed");
                            assert_eq!(
                                grown_pointer.read(),
                                0xAB,
                                "realloc must preserve existing bytes"
                            );
                            *pointer = grown_pointer;
                        }
                    }
                }
                _ => unreachable!("calibration kind matched above"),
            });
            if kind == "realloc" {
                for pointer in pointers {
                    unsafe { GLOBAL.dealloc(pointer, grown) };
                }
            }
            emit_marker(&format!(
                "U35|kind={kind}|n={n}|allocations={allocations}|status=ok"
            ));
        }
        other => panic!("unknown workload kind `{other}`"),
    }
}

struct ChildMeasurement {
    allocations: usize,
    len: Option<usize>,
    hash: Option<u64>,
}

fn single_marker<'a>(workload: &str, stdout: &'a str, stderr: &str) -> &'a str {
    let mut occurrences = stdout.match_indices("U35|");
    let (start, _) = occurrences.next().unwrap_or_else(|| {
        panic!("child `{workload}` produced no marker\nstdout:\n{stdout}\nstderr:\n{stderr}")
    });
    if occurrences.next().is_some() {
        panic!(
            "child `{workload}` produced multiple markers\nstdout:\n{stdout}\nstderr:\n{stderr}"
        );
    }
    stdout[start..]
        .lines()
        .next()
        .expect("marker occurrence starts a line fragment")
}

fn spawn_alloc_child(workload: &str) -> ChildMeasurement {
    let executable = env::current_exe().expect("current test executable");
    let output = Command::new(executable)
        .arg("--exact")
        .arg(CHILD_ENTRY)
        .arg("--ignored")
        .arg("--nocapture")
        .env(CHILD_ENV, workload)
        .output()
        .unwrap_or_else(|error| panic!("spawn child `{workload}`: {error}"));
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    if !output.status.success() {
        panic!(
            "allocation child `{workload}` failed status={:?}\nstdout:\n{stdout}\nstderr:\n{stderr}",
            output.status
        );
    }
    let marker = single_marker(workload, &stdout, &stderr);
    println!("child[{workload}]: {marker}");
    retain_log(&format!("parent saw child: {marker}"));
    let kind = child_field(marker, "kind").expect("marker kind");
    let n: usize = child_field(marker, "n")
        .expect("marker n")
        .parse()
        .expect("marker n integer");
    assert_eq!(format!("{kind}:{n}"), workload);
    assert_eq!(child_field(marker, "status"), Some("ok"));
    ChildMeasurement {
        allocations: child_field(marker, "allocations")
            .expect("marker allocations")
            .parse()
            .expect("marker allocations integer"),
        len: child_field(marker, "len").map(|value| value.parse().expect("marker len integer")),
        hash: child_field(marker, "hash")
            .map(|value| u64::from_str_radix(value, 16).expect("marker hash is hexadecimal")),
    }
}

#[test]
#[ignore = "child-only allocation workload entrypoint; parent tests invoke it with --ignored"]
fn u35_allocation_child_entrypoint() {
    let Ok(workload) = env::var(CHILD_ENV) else {
        return;
    };
    run_alloc_child(&workload);
}

struct AllocRow {
    kind: &'static str,
    n: usize,
    allocations: usize,
    bound: usize,
    len: Option<usize>,
    hash: Option<u64>,
    expected_len: Option<usize>,
    expected_hash: Option<u64>,
}

#[test]
fn validation_and_kani_work_is_bounded_by_n_log_n() {
    let mut rows = Vec::new();
    for n in [128usize, 512, 2048] {
        for kind in ["plain", "wide", "kani"] {
            let workload = format!("{kind}:{n}");
            let measured = spawn_alloc_child(&workload);
            let (expected_len, expected_hash) = if kind == "kani" {
                let expected = export_kani_harness(&plain_obligation(n))
                    .expect("parent plain Kani export succeeds");
                (
                    Some(expected.source.len()),
                    Some(fnv1a(expected.source.as_bytes())),
                )
            } else {
                (None, None)
            };
            let bound = work_bound(n);
            let line = format!(
                "U35-ALLOC-PARENT|kind={kind}|n={n}|allocations={}|bound={bound}|len={:?}|hash={:?}",
                measured.allocations, measured.len, measured.hash
            );
            println!("{line}");
            retain_log(&format!("parent: {line}"));
            rows.push(AllocRow {
                kind,
                n,
                allocations: measured.allocations,
                bound,
                len: measured.len,
                hash: measured.hash,
                expected_len,
                expected_hash,
            });
        }
    }
    for row in &rows {
        if row.kind == "kani" {
            assert_eq!(row.len, row.expected_len);
            assert_eq!(row.hash, row.expected_hash);
            if row.n == 2048 {
                assert_eq!(row.len, Some(66_618));
            }
        }
        let floor = allocation_floor(row.kind, row.n);
        assert!(
            row.allocations >= floor,
            "{} n={} allocations={} below required minimum {}",
            row.kind,
            row.n,
            row.allocations,
            floor
        );
        assert!(
            row.allocations <= row.bound,
            "{} n={} allocations={} exceeds {}",
            row.kind,
            row.n,
            row.allocations,
            row.bound
        );
    }
}

#[test]
fn parameterized_definition_work_is_bounded() {
    let mut rows = Vec::new();
    for workload in ["param:512", "param:2048", "zero:512"] {
        let (kind, n_text) = workload.split_once(':').expect("workload has kind and n");
        let n: usize = n_text.parse().expect("workload n integer");
        let measured = spawn_alloc_child(workload);
        let bound = work_bound(n);
        let line = format!(
            "U35-PARAM-PARENT|workload={workload}|n={n}|allocations={}|bound={bound}",
            measured.allocations
        );
        println!("{line}");
        retain_log(&format!("parent: {line}"));
        rows.push(AllocRow {
            kind,
            n,
            allocations: measured.allocations,
            bound,
            len: measured.len,
            hash: measured.hash,
            expected_len: None,
            expected_hash: None,
        });
    }
    for row in &rows {
        let floor = allocation_floor(row.kind, row.n);
        assert!(
            row.allocations >= floor,
            "{} n={} allocations={} below required minimum {}",
            row.kind,
            row.n,
            row.allocations,
            floor
        );
        assert!(
            row.allocations <= row.bound,
            "{} n={} allocations={} exceeds {}",
            row.kind,
            row.n,
            row.allocations,
            row.bound
        );
    }
}

#[test]
fn allocator_accounting_is_calibrated_in_child_protocol() {
    for kind in ["alloc", "alloc_zeroed", "realloc"] {
        for n in [1usize, 3] {
            let workload = format!("{kind}:{n}");
            let measured = spawn_alloc_child(&workload);
            assert_eq!(
                measured.allocations, n,
                "{kind} n={n} must count exactly one allocation per call"
            );
            assert_eq!(measured.len, None);
            assert_eq!(measured.hash, None);
        }
    }
}

fn symbol_obligation(symbols: Vec<SymbolDeclaration>) -> Obligation {
    Obligation {
        name: "semantics".to_string(),
        property: "p",
        declarations: symbols.into_iter().map(Declaration::Symbol).collect(),
        assumptions: Vec::new(),
        conclusion: Term::bool(true),
        origin: origin(),
        tier: VerificationTier::External,
    }
}

fn definition_names(obligation: &Obligation) -> Vec<String> {
    obligation
        .definitions_in_order()
        .expect("acyclic definitions order")
        .into_iter()
        .map(|symbol| symbol.name.clone())
        .collect()
}

#[test]
fn definition_order_and_error_semantics_are_unchanged() {
    let undeclared = symbol_obligation(vec![SymbolDeclaration::constant_defined(
        "a",
        Sort::Int,
        Term::app("missing", []),
    )]);
    assert_eq!(definition_names(&undeclared), vec!["a".to_string()]);
    assert_eq!(
        undeclared.validate(),
        Err(ObligationError::UndeclaredSymbol {
            name: "missing".to_string(),
        })
    );

    let dynamic = symbol_obligation(vec![
        SymbolDeclaration::constant_defined("a", Sort::Int, Term::app("b", [])),
        SymbolDeclaration::constant_defined("b", Sort::Int, Term::int(1)),
        SymbolDeclaration::constant_defined("c", Sort::Int, Term::int(2)),
    ]);
    assert_eq!(
        definition_names(&dynamic),
        vec!["b".to_string(), "a".to_string(), "c".to_string()]
    );
    assert_eq!(dynamic.validate(), Ok(()));

    let blocked = symbol_obligation(vec![
        SymbolDeclaration::constant_defined("d", Sort::Int, Term::app("k", [])),
        SymbolDeclaration::constant_defined("j", Sort::Int, Term::app("k", [])),
        SymbolDeclaration::constant_defined("k", Sort::Int, Term::app("j", [])),
    ]);
    let expected_blocked = Err(ObligationError::DefinitionCycle {
        names: vec!["j".to_string(), "k".to_string()],
    });
    assert_eq!(blocked.validate(), expected_blocked);
    assert_eq!(blocked.definitions_in_order().map(|_| ()), expected_blocked);

    let self_cycle = symbol_obligation(vec![SymbolDeclaration::constant_defined(
        "k",
        Sort::Int,
        Term::app("k", []),
    )]);
    let expected_self = Err(ObligationError::DefinitionCycle {
        names: vec!["k".to_string()],
    });
    assert_eq!(self_cycle.validate(), expected_self);
    assert_eq!(self_cycle.definitions_in_order().map(|_| ()), expected_self);

    let multi_cycle = symbol_obligation(vec![
        SymbolDeclaration::constant_defined("z", Sort::Int, Term::app("a", [])),
        SymbolDeclaration::constant_defined("a", Sort::Int, Term::app("m", [])),
        SymbolDeclaration::constant_defined("m", Sort::Int, Term::app("z", [])),
    ]);
    let expected_multi = Err(ObligationError::DefinitionCycle {
        names: vec!["a".to_string(), "m".to_string(), "z".to_string()],
    });
    assert_eq!(multi_cycle.validate(), expected_multi);
    assert_eq!(
        multi_cycle.definitions_in_order().map(|_| ()),
        expected_multi
    );
}

fn oracle_obligation() -> Obligation {
    let app = |name: &str, args: Vec<Term>| Term::app(name, args);
    let var = |name: &str| Term::var(name);
    Obligation {
        name: "demo".to_string(),
        property: "p",
        declarations: vec![
            Declaration::variable("self", Sort::Int),
            Declaration::variable("a*b", Sort::Int),
            Declaration::variable("None", Sort::Int),
            Declaration::Symbol(SymbolDeclaration::function_defined(
                "fn",
                vec![int_param("Ok"), int_param("x-y")],
                Sort::Int,
                Term::add(var("Ok"), var("x-y")),
            )),
            Declaration::Symbol(SymbolDeclaration::function_defined(
                "type",
                vec![int_param("Some")],
                Sort::Int,
                var("Some"),
            )),
            Declaration::Symbol(SymbolDeclaration::constant_defined(
                "demo",
                Sort::Int,
                app("k", vec![]),
            )),
            Declaration::Symbol(SymbolDeclaration::constant_defined(
                "k",
                Sort::Int,
                Term::int(42),
            )),
            Declaration::Symbol(SymbolDeclaration::constant_defined(
                "a-b",
                Sort::Int,
                Term::int(1),
            )),
            Declaration::Symbol(SymbolDeclaration::constant_defined(
                "a_b",
                Sort::Int,
                Term::int(2),
            )),
        ],
        assumptions: vec![
            Term::eq(var("self"), Term::int(0)),
            Term::eq(app("k", vec![]), Term::int(42)),
            Term::eq(var("a*b"), Term::int(3)),
            Term::eq(var("None"), Term::int(4)),
        ],
        conclusion: Term::and(vec![
            Term::eq(app("demo", vec![]), app("k", vec![])),
            Term::eq(app("fn", vec![Term::int(1), Term::int(2)]), Term::int(3)),
            Term::eq(app("type", vec![Term::int(5)]), Term::int(5)),
        ]),
        origin: origin(),
        tier: VerificationTier::External,
    }
}

fn parameter_global_collision_obligation() -> Obligation {
    Obligation {
        name: "demo".to_string(),
        property: "p",
        declarations: vec![
            Declaration::Symbol(SymbolDeclaration::constant_defined(
                "a-b",
                Sort::Int,
                Term::int(1),
            )),
            Declaration::Symbol(SymbolDeclaration::function_defined(
                "f",
                vec![int_param("a_b")],
                Sort::Int,
                Term::add(Term::var("a_b"), Term::app("a-b", [])),
            )),
        ],
        assumptions: Vec::new(),
        conclusion: Term::bool(true),
        origin: origin(),
        tier: VerificationTier::External,
    }
}

const KANI_PARAMETER_GLOBAL_ORACLE: &str = r#"fn a_b() -> i64 {
    (1i64)
}

fn demo__f(a_b_1: i64) -> i64 {
    (a_b_1.checked_add(a_b()).expect("karpal-verify: integer overflow — the statement is unevaluable"))
}

#[kani::proof]
fn demo() {
    // Kani backend skeleton generated from Karpal obligation IR.
    // property: p
    kani::assert(true, "demo");
}
"#;

const KANI_ORACLE: &str = r#"fn demo__fn(karpal_Ok: i64, x_y: i64) -> i64 {
    (karpal_Ok.checked_add(x_y).expect("karpal-verify: integer overflow — the statement is unevaluable"))
}

fn demo__type(karpal_Some: i64) -> i64 {
    karpal_Some
}

fn k() -> i64 {
    (42i64)
}

fn demo_1() -> i64 {
    k()
}

fn a_b() -> i64 {
    (1i64)
}

fn a_b_1() -> i64 {
    (2i64)
}

#[kani::proof]
fn demo() {
    let karpal_self: i64 = kani::any();
    let a_b_2: i64 = kani::any();
    let karpal_None: i64 = kani::any();
    // Kani backend skeleton generated from Karpal obligation IR.
    // property: p
    kani::assume(((karpal_self) == ((0i64))));
    kani::assume(((k()) == ((42i64))));
    kani::assume(((a_b_2) == ((3i64))));
    kani::assume(((karpal_None) == ((4i64))));
    kani::assert((((demo_1()) == (k()))) && (((demo__fn((1i64), (2i64))) == ((3i64)))) && (((demo__type((5i64))) == ((5i64)))), "demo");
}
"#;

#[test]
fn kani_reserved_scope_is_shared_and_output_stable() {
    let obligation = oracle_obligation();
    assert_eq!(obligation.validate(), Ok(()));
    let first = export_kani_harness(&obligation).expect("oracle obligation exports");
    let second = export_kani_harness(&obligation).expect("second export succeeds");
    assert_eq!(first.harness_name, "demo");
    assert_eq!(first.source, second.source);
    assert_eq!(KANI_ORACLE.len(), 887);
    assert_eq!(first.source, KANI_ORACLE);
    let assumption_lines: Vec<&str> = first
        .source
        .lines()
        .filter(|line| line.trim_start().starts_with("kani::assume"))
        .collect();
    assert_eq!(
        assumption_lines,
        vec![
            "    kani::assume(((karpal_self) == ((0i64))));",
            "    kani::assume(((k()) == ((42i64))));",
            "    kani::assume(((a_b_2) == ((3i64))));",
            "    kani::assume(((karpal_None) == ((4i64))));",
        ]
    );
    for expected in [
        "fn demo__fn(karpal_Ok: i64, x_y: i64) -> i64",
        "fn demo__type(karpal_Some: i64) -> i64",
        "fn k() -> i64",
        "fn demo_1() -> i64",
        "fn a_b() -> i64",
        "fn a_b_1() -> i64",
    ] {
        assert!(first.source.contains(expected), "missing `{expected}`");
    }
}

#[test]
fn kani_parameter_global_collision_output_is_stable() {
    let obligation = parameter_global_collision_obligation();
    assert_eq!(obligation.validate(), Ok(()));
    let harness = export_kani_harness(&obligation).expect("collision obligation exports");
    assert_eq!(harness.harness_name, "demo");
    assert_eq!(KANI_PARAMETER_GLOBAL_ORACLE.len(), 319);
    assert_eq!(harness.source, KANI_PARAMETER_GLOBAL_ORACLE);
    assert!(harness.source.contains("fn demo__f(a_b_1: i64) -> i64"));
    assert!(harness.source.contains("(a_b_1.checked_add(a_b()).expect("));
}
