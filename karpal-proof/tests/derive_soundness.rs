// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! The derive macros must test the **annotated** type's **trait** operation
//! (audit Round 1, F6–F8).
//!
//! - The lawful `Sum` type's generated tests run here and must pass.
//! - The unlawful `Subtract` / `Shadowed` / `CloneShadow` / `EpsilonBad` types
//!   live in `derive_soundness_must_fail.rs`; this binary spawns that one and
//!   asserts EACH of its generated tests FAILS. If the derive tested `i32` (the
//!   strategy's element type), a same-named inherent `combine`, duplicated
//!   operands through an inherent `clone`, or skipped the epsilon comparison,
//!   one of them would pass instead.
//! - Strategy/annotated-type mismatches and generic inputs are compile-time
//!   guarantees (see the bottom of this file).

#![cfg(feature = "derive")]

use std::process::Command;

use karpal_core::{Monoid, Semigroup};
use karpal_proof::VerifyMonoid;

/// Positive control: a lawful monoid newtype.
#[derive(Clone, Debug, PartialEq, Eq, VerifyMonoid)]
#[verify(strategy = "(-50i32..50).prop_map(Sum)")]
struct Sum(i32);

impl Semigroup for Sum {
    fn combine(self, other: Self) -> Self {
        Sum(self.0 + other.0)
    }
}

impl Monoid for Sum {
    fn empty() -> Self {
        Sum(0)
    }
}

#[test]
fn generated_test_passes_for_a_lawful_monoid() {
    for a in -50i32..50 {
        assert_eq!(Sum(0).combine(Sum(a)), Sum(a));
        assert_eq!(Sum(a).combine(Sum(0)), Sum(a));
    }
}

#[test]
fn generated_tests_fail_for_unlawful_types() {
    // Build only the must-fail binary, with its broken types compiled in
    // (`cargo rustc --test … -- --cfg karpal_derive_must_fail`), reading the
    // executable's path from that same build's artifact message. It must NOT
    // be rebuilt or relaunched via `cargo test`, which would drop the cfg and
    // see 0 tests — an outcome the assertions below treat as failure.
    let build = Command::new(env!("CARGO"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args([
            "rustc",
            "--features",
            "derive",
            "--test",
            "derive_soundness_must_fail",
            "--message-format=json",
            "--",
            "--cfg",
            "karpal_derive_must_fail",
        ])
        .env("PROPTEST_CASES", "64")
        .output()
        .expect("spawn cargo rustc");
    let build_stdout = String::from_utf8_lossy(&build.stdout);
    let build_stderr = String::from_utf8_lossy(&build.stderr);
    assert!(
        build.status.success(),
        "the must-fail binary must compile:
{build_stdout}
{build_stderr}"
    );
    let exe = build_stdout
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .find(|m| m["reason"] == "compiler-artifact" && m["executable"].is_string())
        .map(|m| m["executable"].as_str().unwrap().to_owned())
        .expect("the must-fail binary's executable path in the build's artifact message");

    let out = Command::new(&exe)
        // These failures are the point, not regressions to persist.
        .env("PROPTEST_DISABLE_FAILURE_PERSISTENCE", "1")
        .env("PROPTEST_CASES", "64")
        .output()
        .expect("run the must-fail binary");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    // Each generated test must fail ON ITS OWN: one broken type passing is
    // the F7 hole (an inherent method shadowing the trait operation), and a
    // single aggregate "nonzero exit" would hide it behind the other failure.
    let ran: Vec<&str> = stdout
        .lines()
        .filter(|l| l.starts_with("test broken::"))
        .collect();
    assert_eq!(
        ran.len(),
        4,
        "exactly the four broken types' generated tests must run:\n{stdout}\n{stderr}"
    );
    for module in [
        "verify_semigroup_subtract",
        "verify_semigroup_shadowed",
        "verify_semigroup_cloneshadow",
        "verify_semigroup_epsilonbad",
    ] {
        let line = stdout
            .lines()
            .find(|l| l.starts_with("test broken::") && l.contains(module))
            .unwrap_or_else(|| panic!("the generated test for {module} did not run:\n{stdout}"));
        assert!(
            line.trim_end().ends_with("FAILED"),
            "the generated test for {module} PASSED — the derive is not testing the trait operation:\n{stdout}"
        );
    }
    assert!(
        !out.status.success(),
        "the must-fail binary exited 0:\n{stdout}\n{stderr}"
    );
}

// F6 (strategy/annotated-type mismatch) and F8 (generic rejection) are
// compile-time guarantees, pinned below by checking throwaway crates.

/// Type-check (`cargo test --no-run`, so `#[cfg(test)]` modules — where the
/// derives emit their law tests — are compiled) a throwaway crate under
/// `target/` that depends on this crate and `karpal-core` by path, with
/// `src/lib.rs` set to `source`. Returns (success, combined output). Isolated
/// from the workspace's feature set, so no `--all-features` build can ever
/// reach a deliberately-broken target.
fn check_scratch(name: &str, source: &str) -> (bool, String) {
    // `CARGO_MANIFEST_DIR` at compile time is this crate's real directory.
    let crate_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .canonicalize()
        .unwrap();
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| crate_dir.join("..").join("target"));
    let dir = target.join("karpal-proof-compile-fail").join(name);
    let src = dir.join("src");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(
        dir.join("Cargo.toml"),
        format!(
            "[package]\nname = \"karpal-proof-cf-{name}\"\nedition = \"2024\"\n\n[workspace]\n\n\
             [dependencies]\nkarpal-core = {{ path = {:?} }}\nkarpal-proof = {{ path = {:?} }}\n\n\
             [dev-dependencies]\nproptest = \"1\"\n",
            crate_dir.join("..").join("karpal-core"),
            crate_dir,
        ),
    )
    .unwrap();
    std::fs::write(src.join("lib.rs"), source).unwrap();
    let out = Command::new(env!("CARGO"))
        .current_dir(&dir)
        // The generated law tests live in `#[cfg(test)]` modules, so a plain
        // `cargo check` would never type-check them.
        .args(["test", "--no-run", "--offline"])
        .output()
        .expect("spawn cargo test --no-run");
    (
        out.status.success(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

#[test]
fn a_strategy_of_the_wrong_type_does_not_compile() {
    // F6 (the reviewer's fixture): `strategy = "0i32..100"` yields `i32`, but
    // the annotated type is `Mismatched`. The fully-qualified trait calls the
    // derive emits demand `Mismatched` operands, so this is E0308 — the
    // generated test cannot silently test `i32` addition instead.
    let (ok, out) = check_scratch(
        "mismatch",
        r#"
use karpal_core::Semigroup;
use karpal_proof::VerifySemigroup;

#[derive(Clone, Debug, PartialEq, VerifySemigroup)]
#[verify(strategy = "0i32..100")]
pub struct Mismatched(i32);

impl Semigroup for Mismatched {
    fn combine(self, other: Self) -> Self { Mismatched(self.0 - other.0) }
}
"#,
    );
    assert!(!ok, "a mismatched strategy must not compile:\n{out}");
    assert!(
        out.contains("mismatched types") && out.contains("Mismatched"),
        "the failure must be the type mismatch on the annotated type:\n{out}"
    );
}

#[test]
fn a_generic_type_is_rejected_by_name() {
    // F8: `struct Wrapper<T>` used to emit `<Wrapper as Monoid>::empty()`
    // (E0107: missing generics). Now it is a targeted `compile_error!`.
    let (ok, out) = check_scratch(
        "generic",
        r#"
use karpal_core::{Monoid, Semigroup};
use karpal_proof::VerifyMonoid;

#[derive(Clone, Debug, PartialEq, VerifyMonoid)]
#[verify(strategy = "any::<Wrapper<i32>>()")]
pub struct Wrapper<T>(T);

impl<T: Semigroup + Clone> Semigroup for Wrapper<T> {
    fn combine(self, other: Self) -> Self { Wrapper(self.0.combine(other.0)) }
}

impl<T: Monoid + Clone> Monoid for Wrapper<T> {
    fn empty() -> Self { Wrapper(T::empty()) }
}
"#,
    );
    assert!(!ok, "a generic type must not derive:\n{out}");
    assert!(
        out.contains("do not support generic types"),
        "the failure must be the documented restriction, not E0107:\n{out}"
    );
    assert!(
        !out.contains("E0107"),
        "no malformed code may be emitted:\n{out}"
    );
}
