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

#[test]
fn no_nullary_constructor_mints_a_witness() {
    // `Proven<P, T>` implements `Semigroup` (binary) but deliberately not
    // `Monoid`, `Semiring`, `Ring`, `Group`, or `BoundedLattice`: each has a
    // nullary constructor that would mint `Proven<P, T>` with no input
    // witness for arbitrary `P`. The trait solver enforces this — the
    // following would be E0277:
    //
    //     let _: Proven<IsAssociative, i32> = <Proven<_, _> as Monoid>::empty();
    fn is_semigroup<T: Semigroup>() {}
    is_semigroup::<Proven<IsAssociative, i32>>();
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
