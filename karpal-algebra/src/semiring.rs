// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

/// A type with two operations (add, mul), where add forms a commutative monoid,
/// mul forms a monoid, mul distributes over add, and zero annihilates under mul.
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
pub trait Semiring: Sized + Clone + PartialEq {
    /// The additive identity (`0`).
    fn zero() -> Self;
    /// The multiplicative identity (`1`).
    fn one() -> Self;
    /// Addition. Integer instances wrap on overflow; float instances are
    /// approximate — see the trait caveat.
    fn add(self, other: Self) -> Self;
    /// Multiplication. Integer instances wrap on overflow; float instances are
    /// approximate — see the trait caveat.
    fn mul(self, other: Self) -> Self;
}

// Integer types add and multiply with **wrapping** arithmetic. `+`/`*` panic
// in debug builds on overflow (`MAX.add(1)`) and silently wrap in release;
// the wrapping operations are total and keep the semiring laws exact over the
// full domain, corners included.
macro_rules! impl_numeric_semiring {
    ($($t:ty => ($zero:expr, $one:expr)),*) => {
        $(
            impl Semiring for $t {
                fn zero() -> Self { $zero }
                fn one() -> Self { $one }
                fn add(self, other: Self) -> Self { self.wrapping_add(other) }
                fn mul(self, other: Self) -> Self { self.wrapping_mul(other) }
            }
        )*
    };
}

impl_numeric_semiring!(
    i8 => (0, 1), i16 => (0, 1), i32 => (0, 1), i64 => (0, 1), i128 => (0, 1),
    u8 => (0, 1), u16 => (0, 1), u32 => (0, 1), u64 => (0, 1), u128 => (0, 1)
);

macro_rules! impl_numeric_semiring_approx {
    ($($t:ty => ($zero:expr, $one:expr)),*) => {
        $(
            // Approximate instance — see the trait's floating-point caveat (F5).
            impl Semiring for $t {
                fn zero() -> Self { $zero }
                fn one() -> Self { $one }
                fn add(self, other: Self) -> Self { self + other }
                fn mul(self, other: Self) -> Self { self * other }
            }
        )*
    };
}

impl_numeric_semiring_approx!(f32 => (0.0, 1.0), f64 => (0.0, 1.0));

impl Semiring for bool {
    fn zero() -> Self {
        false
    }
    fn one() -> Self {
        true
    }
    fn add(self, other: Self) -> Self {
        self || other
    }
    fn mul(self, other: Self) -> Self {
        self && other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn i32_semiring() {
        assert_eq!(i32::zero(), 0);
        assert_eq!(i32::one(), 1);
        assert_eq!(3i32.add(4), 7);
        assert_eq!(3i32.mul(4), 12);
    }

    #[test]
    fn bool_semiring() {
        assert!(!bool::zero());
        assert!(bool::one());
        assert!(false.add(true)); // OR
        assert!(!true.mul(false)); // AND
    }

    #[test]
    fn max_add_one_wraps() {
        // `MAX.add(1)` panicked here in debug builds before the wrapping split.
        assert_eq!(i16::MAX.add(1), i16::MIN);
        assert_eq!(u8::MAX.add(1), 0);
    }

    #[test]
    fn max_mul_two_wraps() {
        assert_eq!(i16::MAX.mul(2), -2);
        assert_eq!(u8::MAX.mul(2), 254);
    }
}

#[cfg(test)]
mod law_tests {
    use super::*;
    use crate::test_support::{corner_or_any_i16, corner_pairs, corner_triples, int_corners};
    use proptest::prelude::*;

    proptest! {
        // Full width: associativity, distributivity and annihilation must hold
        // at the corners too, under wrapping arithmetic.
        // Additive commutative monoid
        #[test]
        fn add_associativity(a in corner_or_any_i16(), b in corner_or_any_i16(), c in corner_or_any_i16()) {
            prop_assert_eq!(a.add(b).add(c), a.add(b.add(c)));
        }

        #[test]
        fn add_commutativity(a in corner_or_any_i16(), b in corner_or_any_i16()) {
            prop_assert_eq!(a.add(b), b.add(a));
        }

        #[test]
        fn add_identity(a in corner_or_any_i16()) {
            prop_assert_eq!(i16::zero().add(a), a);
            prop_assert_eq!(a.add(i16::zero()), a);
        }

        // Multiplicative monoid
        #[test]
        fn mul_associativity(a in corner_or_any_i16(), b in corner_or_any_i16(), c in corner_or_any_i16()) {
            prop_assert_eq!(a.mul(b).mul(c), a.mul(b.mul(c)));
        }

        #[test]
        fn mul_identity(a in corner_or_any_i16()) {
            prop_assert_eq!(i16::one().mul(a), a);
            prop_assert_eq!(a.mul(i16::one()), a);
        }

        // Distribution
        #[test]
        fn left_distribution(a in corner_or_any_i16(), b in corner_or_any_i16(), c in corner_or_any_i16()) {
            prop_assert_eq!(a.mul(b.add(c)), a.mul(b).add(a.mul(c)));
        }

        #[test]
        fn right_distribution(a in corner_or_any_i16(), b in corner_or_any_i16(), c in corner_or_any_i16()) {
            prop_assert_eq!(a.add(b).mul(c), a.mul(c).add(b.mul(c)));
        }

        // Annihilation
        #[test]
        fn zero_annihilation(a in corner_or_any_i16()) {
            prop_assert_eq!(i16::zero().mul(a), i16::zero());
            prop_assert_eq!(a.mul(i16::zero()), i16::zero());
        }
    }

    #[test]
    fn add_associativity_corner_exhaustive() {
        corner_triples!(i16, a, b, c, {
            assert_eq!(a.add(b).add(c), a.add(b.add(c)), "a={a} b={b} c={c}");
        });
    }

    #[test]
    fn add_identity_corner_exhaustive() {
        for &a in int_corners!(i16) {
            assert_eq!(i16::zero().add(a), a, "a={a}");
            assert_eq!(a.add(i16::zero()), a, "a={a}");
        }
    }

    #[test]
    fn mul_identity_corner_exhaustive() {
        for &a in int_corners!(i16) {
            assert_eq!(i16::one().mul(a), a, "a={a}");
            assert_eq!(a.mul(i16::one()), a, "a={a}");
        }
    }

    #[test]
    fn zero_annihilation_corner_exhaustive() {
        for &a in int_corners!(i16) {
            assert_eq!(a.mul(i16::zero()), i16::zero(), "a={a}");
            assert_eq!(i16::zero().mul(a), i16::zero(), "a={a}");
        }
    }

    #[test]
    fn add_commutativity_corner_exhaustive() {
        corner_pairs!(i16, a, b, {
            assert_eq!(a.add(b), b.add(a), "a={a} b={b}");
        });
    }

    #[test]
    fn mul_associativity_corner_exhaustive() {
        corner_triples!(i16, a, b, c, {
            assert_eq!(a.mul(b).mul(c), a.mul(b.mul(c)), "a={a} b={b} c={c}");
        });
    }

    #[test]
    fn integer_mul_is_commutative_an_instance_property_not_a_law() {
        // Multiplicative commutativity is NOT a semiring law (matrix
        // semiring doesn't commute). It happens to hold for the integer
        // instances; this pins that instance property so a future
        // non-commutative integer impl is a deliberate change. Do not
        // read this as a law.
        corner_pairs!(i16, a, b, {
            assert_eq!(a.mul(b), b.mul(a), "a={a} b={b}");
        });
    }

    #[test]
    fn left_distribution_corner_exhaustive() {
        corner_triples!(i16, a, b, c, {
            assert_eq!(a.mul(b.add(c)), a.mul(b).add(a.mul(c)), "a={a} b={b} c={c}");
        });
    }

    #[test]
    fn right_distribution_corner_exhaustive() {
        corner_triples!(i16, a, b, c, {
            assert_eq!(a.add(b).mul(c), a.mul(c).add(b.mul(c)), "a={a} b={b} c={c}");
        });
    }
}
