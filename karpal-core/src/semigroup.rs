// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#[cfg(all(not(feature = "std"), feature = "alloc"))]
use alloc::{string::String, vec::Vec};

/// A type with an associative binary operation.
pub trait Semigroup {
    /// Combine `self` with `other`.
    ///
    /// Returns the combined value; the operation must be associative.
    fn combine(self, other: Self) -> Self;
}

/// Integer types combine with **wrapping** arithmetic.
///
/// Wrapping addition is total and associative in every build profile, so
/// these instances satisfy the [`Semigroup`] laws exactly. This is a
/// deliberate choice over checked `+`, which panics on overflow in debug
/// builds and would make the instance partial.
macro_rules! impl_additive_semigroup {
    ($($t:ty),*) => {
        $(
            impl Semigroup for $t {
                fn combine(self, other: Self) -> Self {
                    self.wrapping_add(other)
                }
            }
        )*
    };
}

impl_additive_semigroup!(i8, i16, i32, i64, i128, u8, u16, u32, u64, u128);

/// Floating-point types combine with IEEE-754 addition.
///
/// **Caveat — these instances are only approximately lawful.** IEEE-754
/// addition is *not* associative: `(1e20 + -1e20) + 3.0 == 3.0` while
/// `1e20 + (-1e20 + 3.0) == 0.0`. The instances are provided because
/// floating-point accumulation is ubiquitous and a `Monoid` bound is
/// convenient, but code that depends on associativity (e.g. parallel
/// reduction producing bit-identical results regardless of grouping)
/// must not rely on them. The identity law holds for every finite `x` under
/// `==`, signed zero included (`0.0 + (-0.0) == -0.0` is `true`). Addition
/// does not preserve negative zero's *sign bit* (`0.0 + (-0.0)` is `+0.0`),
/// which matters only for bit-level comparison, not for equality.
macro_rules! impl_additive_semigroup_approx {
    ($($t:ty),*) => {
        $(
            impl Semigroup for $t {
                fn combine(self, other: Self) -> Self {
                    self + other
                }
            }
        )*
    };
}

impl_additive_semigroup_approx!(f32, f64);

#[cfg(any(feature = "std", feature = "alloc"))]
impl Semigroup for String {
    fn combine(mut self, other: Self) -> Self {
        self.push_str(&other);
        self
    }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl<T> Semigroup for Vec<T> {
    fn combine(mut self, other: Self) -> Self {
        self.extend(other);
        self
    }
}

impl<T: Semigroup> Semigroup for Option<T> {
    fn combine(self, other: Self) -> Self {
        match (self, other) {
            (Some(a), Some(b)) => Some(a.combine(b)),
            (a @ Some(_), None) => a,
            (None, b) => b,
        }
    }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl<T> Semigroup for crate::hkt::NonEmptyVec<T> {
    fn combine(mut self, other: Self) -> Self {
        self.tail.push(other.head);
        self.tail.extend(other.tail);
        self
    }
}

impl<A: Semigroup, B: Semigroup> Semigroup for (A, B) {
    fn combine(self, other: Self) -> Self {
        (self.0.combine(other.0), self.1.combine(other.1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(all(not(feature = "std"), feature = "alloc"))]
    use alloc::{string::ToString, vec};

    #[test]
    fn i32_combine() {
        assert_eq!(3i32.combine(4), 7);
    }

    #[cfg(any(feature = "std", feature = "alloc"))]
    #[test]
    fn string_combine() {
        assert_eq!(
            "hello ".to_string().combine("world".to_string()),
            "hello world"
        );
    }

    #[cfg(any(feature = "std", feature = "alloc"))]
    #[test]
    fn vec_combine() {
        assert_eq!(vec![1, 2].combine(vec![3, 4]), vec![1, 2, 3, 4]);
    }

    #[test]
    fn option_combine() {
        assert_eq!(Some(3i32).combine(Some(4)), Some(7));
        assert_eq!(Some(3i32).combine(None), Some(3));
        assert_eq!(None::<i32>.combine(Some(4)), Some(4));
        assert_eq!(None::<i32>.combine(None), None);
    }
}

#[cfg(test)]
mod law_tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn i32_associativity(a in any::<i32>(), b in any::<i32>(), c in any::<i32>()) {
            // Exercises the ACTUAL `combine` implementation (wrapping).
            let left = a.combine(b).combine(c);
            let right = a.combine(b.combine(c));
            prop_assert_eq!(left, right);
        }

        #[test]
        fn f64_identity_holds_for_finite_values(x in any::<f64>().prop_filter("finite", |x| x.is_finite())) {
            prop_assert_eq!(0.0f64.combine(x), x);
            prop_assert_eq!(x.combine(0.0f64), x);
        }

        #[cfg(any(feature = "std", feature = "alloc"))]
        #[test]
        fn string_associativity(
            a in "[a-z]{0,10}",
            b in "[a-z]{0,10}",
            c in "[a-z]{0,10}"
        ) {
            let left = a.clone().combine(b.clone()).combine(c.clone());
            let right = a.combine(b.combine(c));
            prop_assert_eq!(left, right);
        }

        #[cfg(any(feature = "std", feature = "alloc"))]
        #[test]
        fn vec_associativity(
            a in prop::collection::vec(any::<i32>(), 0..5),
            b in prop::collection::vec(any::<i32>(), 0..5),
            c in prop::collection::vec(any::<i32>(), 0..5)
        ) {
            let left = a.clone().combine(b.clone()).combine(c.clone());
            let right = a.combine(b.combine(c));
            prop_assert_eq!(left, right);
        }

        #[test]
        fn option_associativity(
            a in proptest::option::of(0u16..100),
            b in proptest::option::of(0u16..100),
            c in proptest::option::of(0u16..100)
        ) {
            let left = a.combine(b).combine(c);
            let right = a.combine(b.combine(c));
            prop_assert_eq!(left, right);
        }
    }

    // NOTE: no-binding tests are plain `#[test]` fns outside `proptest!`,
    // which rejects a test item without `in` bindings.
    #[test]
    fn i32_combine_is_total_at_the_boundary() {
        // The pre-0.10 instance panicked here in debug builds.
        assert_eq!(i32::MAX.combine(1), i32::MIN);
        assert_eq!(i32::MIN.combine(-1), i32::MAX);
    }

    #[test]
    fn f64_associativity_is_approximate_not_exact() {
        // Documents the caveat concretely: the classic counterexample.
        let (a, b, c) = (1e20_f64, -1e20_f64, 3.0_f64);
        assert_eq!(a.combine(b).combine(c), 3.0);
        assert_eq!(a.combine(b.combine(c)), 0.0);
        // A tolerance-based associativity check that floats DO pass:
        for (a, b, c) in [
            (0.1_f64, 0.2_f64, 0.3_f64),
            (1.0_f64, 2.0_f64, 3.0_f64),
            (-1.5_f64, 2.5_f64, -0.5_f64),
        ] {
            let l = a.combine(b).combine(c);
            let r = a.combine(b.combine(c));
            assert!((l - r).abs() <= f64::EPSILON * (l.abs().max(r.abs())) * 8.0);
        }
    }
}
