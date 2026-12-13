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
//!   reciprocal is not representable.

use karpal_core::Semigroup;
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

/// `cargo check` a throwaway crate under `target/` that depends on this crate
/// by path, with `src/lib.rs` set to `source`. Returns (success, output).
fn check_scratch(name: &str, source: &str) -> (bool, String) {
    let crate_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .canonicalize()
        .unwrap();
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| crate_dir.join("..").join("target"));
    let dir = target.join("karpal-proof-compile-fail").join(name);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("Cargo.toml"),
        format!(
            "[package]\nname = \"karpal-proof-soundness-{name}\"\nedition = \"2024\"\n\n[workspace]\n\n\
             [dependencies]\nkarpal-core = {{ path = {:?} }}\nkarpal-algebra = {{ path = {:?} }}\n\
             karpal-proof = {{ path = {:?} }}\n",
            crate_dir.join("..").join("karpal-core"),
            crate_dir.join("..").join("karpal-algebra"),
            crate_dir,
        ),
    )
    .unwrap();
    std::fs::write(dir.join("src/lib.rs"), source).unwrap();
    let out = std::process::Command::new(env!("CARGO"))
        .current_dir(&dir)
        .args(["check", "--offline"])
        .output()
        .expect("spawn cargo check");
    (
        out.status.success(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

/// Every nullary algebraic constructor that `Proven<P, T>` implemented at
/// 0.9.1, as a source line that mints a `Proven<False, _>` with no input
/// witness. (These are exactly the reviewer's Round 1 `arbitrary_witnesses`.)
const FORGERIES: &[(&str, &str)] = &[
    (
        "monoid_empty",
        "let _: Proven<False, i32> = karpal_core::Monoid::empty();",
    ),
    (
        "semiring_zero",
        "let _: Proven<False, i32> = karpal_algebra::Semiring::zero();",
    ),
    (
        "semiring_one",
        "let _: Proven<False, i32> = karpal_algebra::Semiring::one();",
    ),
    (
        "bounded_top",
        "let _: Proven<False, bool> = karpal_algebra::BoundedLattice::top();",
    ),
    (
        "bounded_bottom",
        "let _: Proven<False, bool> = karpal_algebra::BoundedLattice::bottom();",
    ),
    (
        "group",
        "let _: Proven<False, i32> = karpal_core::Monoid::empty(); let _ = |p: Proven<False, i32>| <Proven<False, i32> as karpal_algebra::Group>::invert(p);",
    ),
    (
        "ring",
        "let _: Proven<False, i32> = karpal_core::Monoid::empty(); let _ = |p: Proven<False, i32>| <Proven<False, i32> as karpal_algebra::Ring>::negate(p);",
    ),
    (
        "field",
        "let _: Proven<False, f64> = karpal_core::Monoid::empty(); let _ = |p: Proven<False, f64>| <Proven<False, f64> as karpal_algebra::Field>::reciprocal(p);",
    ),
];

#[test]
fn no_nullary_constructor_mints_a_witness() {
    // Round 1 F1, as a compile-fail: each line below was accepted at 0.9.1.
    // A `Proven<False, T>` must only ever come from an input witness.
    for (name, line) in FORGERIES {
        let (ok, out) = check_scratch(
            name,
            &format!("struct False;\nuse karpal_proof::Proven;\nfn forge() {{\n{line}\n}}\n"),
        );
        assert!(
            !ok,
            "{name}: a nullary constructor minted Proven<False, _>:\n{out}"
        );
        assert!(
            out.contains("E0277") || out.contains("E0599") || out.contains("cannot find"),
            "{name}: the rejection must be the missing trait impl / method:\n{out}"
        );
    }
    // Positive control: the SAME lines with a genuine witness for `P` do
    // compile — the binary `Semigroup` impl is what preserves it.
    let (ok, out) = check_scratch(
        "positive_control",
        r#"
use karpal_proof::{IsAssociative, Proven};
pub fn f(a: Proven<IsAssociative, i32>, b: Proven<IsAssociative, i32>) -> Proven<IsAssociative, i32> {
    <Proven<IsAssociative, i32> as karpal_core::Semigroup>::combine(a, b)
}
"#,
    );
    assert!(ok, "binary Semigroup on Proven must still compile:\n{out}");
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
