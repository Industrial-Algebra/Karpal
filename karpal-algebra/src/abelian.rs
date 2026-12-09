// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use crate::group::Group;

/// A `Group` whose operation is commutative.
///
/// Law: `a.combine(b) == b.combine(a)`
///
/// This is a marker trait — commutativity is verified by property tests,
/// not enforced at the type level.
///
/// The floating-point caveat on `Group` applies to `f32`/`f64` here as well.
pub trait AbelianGroup: Group {}

macro_rules! impl_abelian {
    ($($t:ty),*) => {
        $( impl AbelianGroup for $t {} )*
    };
}

impl_abelian!(i8, i16, i32, i64, i128);

macro_rules! impl_abelian_approx {
    ($($t:ty),*) => {
        $(
            // Approximate instance — see the trait's floating-point caveat (F5).
            impl AbelianGroup for $t {}
        )*
    };
}

impl_abelian_approx!(f32, f64);

impl<A: AbelianGroup, B: AbelianGroup> AbelianGroup for (A, B) {}

#[cfg(test)]
mod law_tests {
    use crate::test_support::{corner_or_any_i16, corner_pairs, int_corners};
    use karpal_core::Semigroup;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn i16_commutativity(a in corner_or_any_i16(), b in corner_or_any_i16()) {
            prop_assert_eq!(a.combine(b), b.combine(a));
        }

        #[test]
        fn f64_commutativity(a in -100.0f64..100.0, b in -100.0f64..100.0) {
            // approximate: exercises the trait's `combine`, not Rust's `+`
            let left = a.combine(b);
            let right = b.combine(a);
            prop_assert!((left - right).abs() < 1e-10);
        }
    }

    #[test]
    fn commutativity_corner_exhaustive() {
        corner_pairs!(i16, a, b, {
            assert_eq!(a.combine(b), b.combine(a), "a={a} b={b}");
        });
    }
}
