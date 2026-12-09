// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use crate::semiring::Semiring;

/// A `Semiring` with additive inverses.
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
/// - **Zero does not annihilate infinities**: `0.0 * f64::INFINITY` is
///   `NaN`, not `0.0`, so the annihilation law fails for non-finite
///   operands.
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
pub trait Ring: Semiring {
    /// Additive inverse. Integer instances wrap (`i16::MIN.negate() == i16::MIN`);
    /// float instances are approximate — see the trait caveat.
    fn negate(self) -> Self;

    /// Subtraction, `self.add(other.negate())`.
    fn sub(self, other: Self) -> Self
    where
        Self: Sized,
    {
        self.add(other.negate())
    }
}

// Integer types negate with **wrapping** negation (`-self` panics at `MIN` in
// debug builds). `sub` is `add ∘ negate`, so once `negate` and `add` wrap the
// subtraction is total as well.
macro_rules! impl_signed_ring {
    ($($t:ty),*) => {
        $(
            impl Ring for $t {
                fn negate(self) -> Self { self.wrapping_neg() }
            }
        )*
    };
}

impl_signed_ring!(i8, i16, i32, i64, i128);

macro_rules! impl_signed_ring_approx {
    ($($t:ty),*) => {
        $(
            // Approximate instance — see the trait's floating-point caveat (F5).
            impl Ring for $t {
                fn negate(self) -> Self { -self }
            }
        )*
    };
}

impl_signed_ring_approx!(f32, f64);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn i32_negate() {
        assert_eq!(5i32.negate(), -5);
    }

    #[test]
    fn i32_sub() {
        assert_eq!(10i32.sub(3), 7);
    }
}

#[cfg(test)]
mod law_tests {
    use super::*;
    use crate::test_support::{corner_or_any_i16, corner_pairs, int_corners};
    use karpal_core::Semigroup;
    use proptest::prelude::*;

    proptest! {
        // Full width: the inverse law must hold at `MIN` too, where negation
        // wraps.
        #[test]
        fn additive_inverse(a in corner_or_any_i16()) {
            prop_assert_eq!(a.add(a.negate()), i16::zero());
        }

        #[test]
        fn sub_is_add_negate(a in corner_or_any_i16(), b in corner_or_any_i16()) {
            prop_assert_eq!(a.sub(b), a.add(b.negate()));
        }
    }

    #[test]
    fn additive_inverse_corner_exhaustive() {
        for &a in int_corners!(i16) {
            assert_eq!(a.add(a.negate()), i16::zero(), "a={a}");
        }
    }

    #[test]
    fn sub_is_add_negate_corner_exhaustive() {
        corner_pairs!(i16, a, b, {
            assert_eq!(a.sub(b), a.add(b.negate()), "a={a} b={b}");
        });
    }

    #[test]
    fn min_negate_is_min() {
        // `MIN.negate()` panicked here in debug builds before the wrapping split.
        assert_eq!(i16::MIN.negate(), i16::MIN);
        assert_eq!(i16::MIN.negate().combine(i16::MIN), 0);
    }

    #[test]
    fn sub_min_is_total() {
        // `0 - MIN` wraps to `MIN`; the pre-0.10 impl panicked in debug builds.
        assert_eq!(0i16.sub(i16::MIN), i16::MIN);
    }
}
