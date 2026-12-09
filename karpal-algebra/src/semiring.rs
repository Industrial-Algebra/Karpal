// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

/// A type with two operations (add, mul), where add forms a commutative monoid,
/// mul forms a monoid, mul distributes over add, and zero annihilates under mul.
pub trait Semiring: Sized + Clone + PartialEq {
    fn zero() -> Self;
    fn one() -> Self;
    fn add(self, other: Self) -> Self;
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
        assert_eq!(bool::zero(), false);
        assert_eq!(bool::one(), true);
        assert_eq!(false.add(true), true); // OR
        assert_eq!(true.mul(false), false); // AND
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
    use proptest::prelude::*;

    proptest! {
        // Full width: associativity, distributivity and annihilation must hold
        // at the corners too, under wrapping arithmetic.
        // Additive commutative monoid
        #[test]
        fn add_associativity(a in any::<i16>(), b in any::<i16>(), c in any::<i16>()) {
            prop_assert_eq!(a.add(b).add(c), a.add(b.add(c)));
        }

        #[test]
        fn add_commutativity(a in any::<i16>(), b in any::<i16>()) {
            prop_assert_eq!(a.add(b), b.add(a));
        }

        #[test]
        fn add_identity(a in any::<i16>()) {
            prop_assert_eq!(i16::zero().add(a), a);
            prop_assert_eq!(a.add(i16::zero()), a);
        }

        // Multiplicative monoid
        #[test]
        fn mul_associativity(a in any::<i16>(), b in any::<i16>(), c in any::<i16>()) {
            prop_assert_eq!(a.mul(b).mul(c), a.mul(b.mul(c)));
        }

        #[test]
        fn mul_identity(a in any::<i16>()) {
            prop_assert_eq!(i16::one().mul(a), a);
            prop_assert_eq!(a.mul(i16::one()), a);
        }

        // Distribution
        #[test]
        fn left_distribution(a in any::<i16>(), b in any::<i16>(), c in any::<i16>()) {
            prop_assert_eq!(a.mul(b.add(c)), a.mul(b).add(a.mul(c)));
        }

        #[test]
        fn right_distribution(a in any::<i16>(), b in any::<i16>(), c in any::<i16>()) {
            prop_assert_eq!(a.add(b).mul(c), a.mul(c).add(b.mul(c)));
        }

        // Annihilation
        #[test]
        fn zero_annihilation(a in any::<i16>()) {
            prop_assert_eq!(i16::zero().mul(a), i16::zero());
            prop_assert_eq!(a.mul(i16::zero()), i16::zero());
        }
    }
}
