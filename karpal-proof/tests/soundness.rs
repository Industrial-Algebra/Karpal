// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Soundness regressions for the `karpal-proof` trust boundary (audit Round 1,
//! F1–F5). These tests pin that:
//!
//! - nullary identity constructors cannot mint `Proven<P, T>` for arbitrary `P`
//!   (the `Monoid`/`Semiring`/`BoundedLattice` forwarding impls are absent);
//! - `Implies` and `Justifies` are `unsafe` traits: orphan rules let any
//!   downstream crate add implications for its own marker types, so that
//!   extension must be an explicit trust decision;
//! - `Positive::reciprocal` is fallible and rejects subnormal inputs whose
//!   reciprocal is not representable;
//!
//! and, for its own machinery (Round 6 R6-3/R6-4), that concurrent invocations
//! each compile the source they were given, and that none leaves a package
//! directory behind — on success or on a failed assertion.

use common::Scratch;
use karpal_core::Semigroup;
use std::process::{Command, Stdio};

mod common;

/// Where this guard's packages and cache live, under `target/`.
const AREA: &str = "karpal-proof-compile-fail";
use karpal_proof::{Implies, IsAssociative, IsField, Justifies, Proven};

// F2 (the reviewer's fixture, now requiring `unsafe`): a downstream crate can
// write `impl Implies<False> for IsMonoid {}` for its own `False` type under
// the orphan rule — so the trait is `unsafe` and the impl is a trust decision.
pub struct False;
// SAFETY: deliberately unsound; this test never uses the witness it derives.
unsafe impl Implies<False> for IsField {}

// F3 (the reviewer's fixture, now requiring `unsafe`).
pub struct FalseRule;
// SAFETY: deliberately unsound; this test never uses the rewrite it mints.
unsafe impl Justifies<u8, String> for FalseRule {}

#[test]
fn binary_operations_preserve_witnesses() {
    let a = Proven::<IsAssociative, i32>::assume_semigroup(3);
    let b = Proven::<IsAssociative, i32>::assume_semigroup(4);
    assert_eq!(*a.combine(b).value(), 7);
}

/// `cargo check` a throwaway crate, depending on this crate and its neighbours
/// by path, with `src/lib.rs` set to `source`: the package lives in this
/// invocation's directory and its name ends in a hash of the source
/// (`common`). Returns (success, output).
fn check_scratch(scratch: &Scratch, name: &str, source: &str) -> (bool, String) {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .canonicalize()
        .unwrap();
    let workspace = manifest.parent().unwrap();
    let deps = [
        ("karpal-core", workspace.join("karpal-core")),
        ("karpal-algebra", workspace.join("karpal-algebra")),
        ("karpal-proof", manifest.clone()),
    ];
    let dir = scratch.package(
        name,
        &format!("karpal-proof-soundness-{name}"),
        "2024",
        &deps,
        &[],
        source,
        "",
    );
    let out = scratch.cargo(&dir, &["check", "--offline"]);
    (out.success, out.output())
}

/// Shared by every consumer below, negative and positive alike, so that a
/// negative case differs from the control by exactly its one expression.
const PREAMBLE: &str = "struct False;\nuse karpal_proof::Proven;\n";

/// Every constructor that would mint a `Proven<False, _>` with no input
/// witness: the nullary ones `Proven<P, T>` forwarded at 0.9.1 (the reviewer's
/// Round 1 `arbitrary_witnesses`), the unary ones reached from an *axiom*, and
/// the two Round 3 reviewer mutations (`Default`, `From`), which are not
/// implemented and must never be. Each entry is (name, expression, fragments
/// the rejection must name: the diagnostic, the receiver, the trait).
const FORGERIES: &[(&str, &str, &[&str])] = &[
    (
        "monoid_empty",
        "let _: Proven<False, i32> = karpal_core::Monoid::empty();",
        &["E0277", "Proven<False, i32>", "Monoid"],
    ),
    (
        "semiring_zero",
        "let _: Proven<False, i32> = karpal_algebra::Semiring::zero();",
        &["E0277", "Proven<False, i32>", "Semiring"],
    ),
    (
        "semiring_one",
        "let _: Proven<False, i32> = karpal_algebra::Semiring::one();",
        &["E0277", "Proven<False, i32>", "Semiring"],
    ),
    (
        "bounded_top",
        "let _: Proven<False, bool> = karpal_algebra::BoundedLattice::top();",
        &["E0277", "Proven<False, bool>", "BoundedLattice"],
    ),
    (
        "bounded_bottom",
        "let _: Proven<False, bool> = karpal_algebra::BoundedLattice::bottom();",
        &["E0277", "Proven<False, bool>", "BoundedLattice"],
    ),
    (
        "group_invert",
        "let p: Proven<False, i32> = unsafe { Proven::axiom(1) };\nlet _ = <Proven<False, i32> as karpal_algebra::Group>::invert(p);",
        &["E0277", "Proven<False, i32>", "Group"],
    ),
    (
        "ring_negate",
        "let p: Proven<False, i32> = unsafe { Proven::axiom(1) };\nlet _ = <Proven<False, i32> as karpal_algebra::Ring>::negate(p);",
        &["E0277", "Proven<False, i32>", "Ring"],
    ),
    (
        "field_reciprocal",
        "let p: Proven<False, f64> = unsafe { Proven::axiom(1.0) };\nlet _ = <Proven<False, f64> as karpal_algebra::Field>::reciprocal(p);",
        &["E0277", "Proven<False, f64>", "Field"],
    ),
    (
        "default",
        "let _: Proven<False, i32> = core::default::Default::default();",
        &["E0277", "Proven<False, i32>", "Default"],
    ),
    (
        "from",
        "let _: Proven<False, i32> = core::convert::From::from(0i32);",
        &["E0277", "Proven<False, i32>", "From<i32>"],
    ),
    (
        // An inherent safe constructor would be the most natural way to
        // reintroduce the hole (Round 4 named it as an unpinned future case).
        "inherent_new",
        "let _: Proven<False, i32> = Proven::<False, i32>::new(1);",
        &["E0599", "Proven<False, i32>", "`new`"],
    ),
    (
        // Round 5 named these two as unpinned future cases: an unrestricted
        // `assume` (the `assume_*` constructors are bounded by a trait), and
        // a conversion minting a *specific* marker for any `T`.
        "inherent_assume",
        "let _: Proven<False, i32> = Proven::<False, i32>::assume(1);",
        &["E0599", "Proven<False, i32>", "`assume`"],
    ),
    (
        "from_into_marker",
        "let _: Proven<karpal_proof::IsAssociative, i32> = 0i32.into();",
        &["E0277", "Proven<IsAssociative, i32>", "From<i32>"],
    ),
];

/// Errors that mean the *fixture* is broken — a typo, a missing import, an
/// undeclared dependency — never that the expression was rejected for the
/// pinned reason (Round 3 R3-5: `cannot find` was accepted as a rejection).
const UNRELATED: &[&str] = &[
    "cannot find",
    "unresolved",
    "failed to resolve",
    "E0412",
    "E0425",
    "E0426",
    "E0432",
    "E0433",
    "E0463",
];

#[test]
fn no_nullary_constructor_mints_a_witness() {
    // Round 1 F1, as a compile-fail: each expression below was accepted at
    // 0.9.1. A `Proven<False, T>` must only ever come from an input witness.
    let scratch = Scratch::new(AREA);
    let mut problems = Vec::new();
    for (name, expr, expected) in FORGERIES {
        let (ok, out) = check_scratch(
            &scratch,
            name,
            &format!("{PREAMBLE}fn forge() {{\n{expr}\n}}\n"),
        );
        if ok {
            problems.push(format!(
                "{name}: FORGED — a constructor minted Proven<False, _>"
            ));
            continue;
        }
        let missing: Vec<_> = expected.iter().filter(|f| !out.contains(**f)).collect();
        let unrelated: Vec<_> = UNRELATED.iter().filter(|c| out.contains(**c)).collect();
        if !missing.is_empty() {
            problems.push(format!(
                "{name}: rejected, but not naming {missing:?} (is the fixture intact?):\n{out}"
            ));
        } else if !unrelated.is_empty() {
            problems.push(format!(
                "{name}: rejected only for an unrelated reason {unrelated:?}:\n{out}"
            ));
        }
    }
    // Positive control, from the SAME preamble: the binary `Semigroup` impl is
    // what preserves an existing witness, and still compiles.
    let (ok, out) = check_scratch(
        &scratch,
        "positive_control",
        &format!(
            "{PREAMBLE}pub fn keep(a: Proven<False, i32>, b: Proven<False, i32>) -> Proven<False, i32> {{\n    <Proven<False, i32> as karpal_core::Semigroup>::combine(a, b)\n}}\n"
        ),
    );
    if !ok {
        problems.push(format!("positive_control did not compile:\n{out}"));
    }
    assert!(
        problems.is_empty(),
        "nullary / unary / added constructors:\n{}",
        problems.join("\n")
    );
}

#[test]
fn extending_the_trusted_relations_is_unsafe() {
    // These compile only inside `unsafe` — see the impls above.
    let _: Option<Proven<False, u8>> = None;
    let _: Option<karpal_proof::Rewrite<u8, String, FalseRule>> = None;
}

#[test]
#[cfg(any(feature = "std", feature = "alloc"))]
fn positive_reciprocal_is_fallible_at_the_boundary() {
    use karpal_proof::Positive;
    assert!(
        Positive::<f64>::try_new(f64::from_bits(1))
            .unwrap()
            .reciprocal()
            .is_none()
    );
    assert!(
        Positive::<f32>::try_new(f32::from_bits(1))
            .unwrap()
            .reciprocal()
            .is_none()
    );
    let two = Positive::<f64>::try_new(2.0).unwrap();
    assert_eq!(two.reciprocal().unwrap().get(), 0.5);
}

/// What a child prints first: its invocation directory, for the parent to
/// find gone afterwards.
const DIR_MARKER: &str = "KARPAL_SOUNDNESS_CHILD_DIR=";

/// Child half of `concurrent_invocations_with_opposite_sources_agree`; runs
/// only when the parent sets `KARPAL_SOUNDNESS_CHILD_SOURCE`.
#[test]
fn scratch_child() {
    let Ok(source) = std::env::var("KARPAL_SOUNDNESS_CHILD_SOURCE") else {
        return;
    };
    let expects_ok = std::env::var("KARPAL_SOUNDNESS_CHILD_EXPECTS_OK").as_deref() == Ok("1");
    let scratch = Scratch::new(AREA);
    println!("{}{}", DIR_MARKER, scratch.dir.display());
    let (ok, out) = check_scratch(&scratch, "concurrent_opposite", &source);
    assert_eq!(
        ok, expects_ok,
        "compiled={ok}, expected ok={expects_ok}:\n{out}"
    );
}

/// Round 6 R6-3, as a control. Four copies of the helper run at once with two
/// different sources for the same slot, in one shared cache. Before a package's
/// name carried its source, a second same-named package was reported fresh and
/// ran the first's build, so a child compiled the other's source (the
/// reviewer's reproduction, and its reverse). Each child must report its own
/// source's verdict. A fifth child is then told to expect the impossible — the
/// bad source to compile — so the parent also proves its directory is removed
/// on a failed assertion (R6-4).
#[test]
fn concurrent_invocations_with_opposite_sources_agree() {
    const GOOD: &str = "pub fn good() {}\n";
    const BAD: &str = "compile_error!(\"DELIBERATE_REVIEW_FAILURE\");\n";
    let exe = std::env::current_exe().unwrap();
    let cases = [
        (GOOD, true),
        (BAD, false),
        (GOOD, true),
        (BAD, false),
        (BAD, true),
    ];
    let mut children = Vec::new();
    for (source, expects_ok) in cases {
        children.push((
            expects_ok,
            Command::new(&exe)
                // Without this a passing child's stdout is swallowed by its
                // own harness, marker and all.
                .args(["--exact", "scratch_child", "--nocapture"])
                // `spawn` inherits stdio by default; `wait_with_output`
                // only returns what was piped.
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .env("KARPAL_SOUNDNESS_CHILD_SOURCE", source)
                .env(
                    "KARPAL_SOUNDNESS_CHILD_EXPECTS_OK",
                    if expects_ok { "1" } else { "0" },
                )
                .spawn()
                .unwrap_or_else(|e| panic!("spawn the test binary: {e}")),
        ));
    }
    for (index, (expects_ok, child)) in children.into_iter().enumerate() {
        let output = child.wait_with_output().unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        // The fifth child is the one asked to expect the impossible.
        let should_pass = index != 4;
        assert_eq!(
            output.status.success(),
            should_pass,
            "child {index} (expects ok = {expects_ok}):\n{stdout}\n{stderr}"
        );
        let dir = stdout
            .split(DIR_MARKER)
            .nth(1)
            .and_then(|rest| rest.lines().next())
            .unwrap_or_else(|| {
                panic!("child {index} did not name its directory:\n{stdout}\n{stderr}")
            });
        assert!(
            !std::path::Path::new(dir).exists(),
            "child {index} left {dir} behind"
        );
    }
}
