// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use crate::semiring::Semiring;

/// A `Semiring` with additive inverses.
pub trait Ring: Semiring {
    fn negate(self) -> Self;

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
    use karpal_core::Semigroup;
    use proptest::prelude::*;

    proptest! {
        // Full width: the inverse law must hold at `MIN` too, where negation
        // wraps.
        #[test]
        fn additive_inverse(a in any::<i16>()) {
            prop_assert_eq!(a.add(a.negate()), i16::zero());
        }

        #[test]
        fn sub_is_add_negate(a in any::<i16>(), b in any::<i16>()) {
            prop_assert_eq!(a.sub(b), a.add(b.negate()));
        }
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
