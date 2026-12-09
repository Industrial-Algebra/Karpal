// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use karpal_core::Monoid;

/// A `Monoid` where every element has an inverse.
///
/// Law: `a.combine(a.invert()) == empty()`
/// Law: `a.invert().combine(a) == empty()`
///
/// # Floating-point instances (`f32`, `f64`) are approximate
///
/// IEEE 754 floats do not satisfy these laws exactly, and this crate
/// does not pretend they do. The instances are provided because they are
/// useful, with the following **documented exceptions**:
///
/// - **Overflow to infinity** breaks associativity and distributivity:
///   `(f64::MAX * 2.0) * 0.5` is `inf` while `f64::MAX * (2.0 * 0.5)` is
///   `f64::MAX`; `f64::MAX * (2.0 + -2.0)` is `0.0` while
///   `f64::MAX * 2.0 + f64::MAX * -2.0` is `NaN`.
/// - **`inf` and `NaN` have no inverse**: `f64::INFINITY.combine(f64::INFINITY.invert())`
///   is `NaN`, not `0.0`.
/// - **Subnormals** break the inverse law: the reciprocal of
///   `f64::from_bits(1)` is `inf`, so `x * x.reciprocal()` is not `1.0`.
/// - **Signed zero**: the identity law holds under `==` (`0.0 + -0.0 == 0.0`),
///   but the sign bit of `-0.0` is not preserved by addition.
///
/// For finite operands away from overflow **and underflow**, the laws hold to within
/// rounding. Code that needs exact associativity (e.g. parallel
/// reduction with bit-identical results) must not rely on these
/// instances. This mirrors `karpal-core`'s floating-point `Semigroup`
/// caveat; the additional failures here are multiplicative.
pub trait Group: Monoid {
    /// Group inverse. Integer instances wrap (`i16::MIN.invert() == i16::MIN`);
    /// float instances are approximate — see the trait caveat.
    fn invert(self) -> Self;

    /// `self.combine(other.invert())`.
    fn combine_inverse(self, other: Self) -> Self
    where
        Self: Sized,
    {
        self.combine(other.invert())
    }
}

// Integer types invert with **wrapping** negation. `-self` panics in debug
// builds at `MIN` and silently wraps in release; `wrapping_neg` is total and
// makes the inverse laws hold over the full domain (including `MIN`, whose
// inverse is itself).
macro_rules! impl_signed_group {
    ($($t:ty),*) => {
        $(
            impl Group for $t {
                fn invert(self) -> Self {
                    self.wrapping_neg()
                }
            }
        )*
    };
}

impl_signed_group!(i8, i16, i32, i64, i128);

macro_rules! impl_signed_group_approx {
    ($($t:ty),*) => {
        $(
            // Approximate instance — see the trait's floating-point caveat (F5).
            impl Group for $t {
                fn invert(self) -> Self {
                    -self
                }
            }
        )*
    };
}

impl_signed_group_approx!(f32, f64);

impl<A: Group, B: Group> Group for (A, B) {
    fn invert(self) -> Self {
        (self.0.invert(), self.1.invert())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn i32_invert() {
        assert_eq!(5i32.invert(), -5);
        assert_eq!((-3i32).invert(), 3);
    }

    #[test]
    fn i32_combine_inverse() {
        assert_eq!(10i32.combine_inverse(3), 7);
    }

    #[test]
    fn f64_invert() {
        assert!((1.5f64.invert() - (-1.5)).abs() < 1e-10);
    }
}

#[cfg(test)]
mod law_tests {
    use super::*;
    use crate::test_support::{corner_or_any_i16, corner_pairs, int_corners};
    use karpal_core::Semigroup;
    use proptest::prelude::*;

    proptest! {
        // Full width: the law must hold at `MIN` too (whose inverse is itself
        // under wrapping negation).
        #[test]
        fn left_inverse(a in corner_or_any_i16()) {
            prop_assert_eq!(a.invert().combine(a), i16::empty());
        }

        #[test]
        fn right_inverse(a in corner_or_any_i16()) {
            prop_assert_eq!(a.combine(a.invert()), i16::empty());
        }

        #[test]
        fn combine_inverse_is_combine_invert(a in corner_or_any_i16(), b in corner_or_any_i16()) {
            prop_assert_eq!(a.combine_inverse(b), a.combine(b.invert()));
        }
    }

    #[test]
    fn left_inverse_corner_exhaustive() {
        for &a in int_corners!(i16) {
            assert_eq!(a.invert().combine(a), i16::empty(), "a={a}");
        }
    }

    #[test]
    fn right_inverse_corner_exhaustive() {
        for &a in int_corners!(i16) {
            assert_eq!(a.combine(a.invert()), i16::empty(), "a={a}");
        }
    }

    #[test]
    fn combine_inverse_is_combine_invert_corner_exhaustive() {
        corner_pairs!(i16, a, b, {
            assert_eq!(a.combine_inverse(b), a.combine(b.invert()), "a={a} b={b}");
        });
    }

    #[test]
    fn min_invert_is_min_and_lawful() {
        // `MIN.negate()` panicked here in debug builds before wrapping made
        // the inverse total; the inverse of `MIN` is `MIN`.
        assert_eq!(i8::MIN.invert(), i8::MIN);
        assert_eq!(i8::MIN.invert().combine(i8::MIN), i8::empty());

        assert_eq!(i16::MIN.invert(), i16::MIN);
        assert_eq!(i16::MIN.invert().combine(i16::MIN), i16::empty());

        assert_eq!(i32::MIN.invert(), i32::MIN);
        assert_eq!(i32::MIN.invert().combine(i32::MIN), i32::empty());

        assert_eq!(i64::MIN.invert(), i64::MIN);
        assert_eq!(i64::MIN.invert().combine(i64::MIN), i64::empty());

        assert_eq!(i128::MIN.invert(), i128::MIN);
        assert_eq!(i128::MIN.invert().combine(i128::MIN), i128::empty());
    }
}
