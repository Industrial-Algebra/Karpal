// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use crate::semigroup::Semigroup;
#[cfg(all(not(feature = "std"), feature = "alloc"))]
use alloc::{string::String, vec::Vec};

/// A `Semigroup` with an identity element.
pub trait Monoid: Semigroup {
    /// The identity element for `combine`.
    ///
    /// Returns `e` such that `combine(e, x) == x` and `combine(x, e) == x`.
    fn empty() -> Self;
}

macro_rules! impl_additive_monoid {
    ($($t:ty => $zero:expr),*) => {
        $(
            impl Monoid for $t {
                fn empty() -> Self {
                    $zero
                }
            }
        )*
    };
}

// Identity for the integer instances above is `0`; identity for the
// floating-point instances is `0.0`. See `crate::Semigroup` for the
// associativity caveat that applies to the float rows.
// (Line comments, not `///`: rustdoc cannot attach documentation to a
// macro invocation, and the resulting `unused_doc_comments` lint fails the
// `-D warnings` clippy gate.)
impl_additive_monoid!(
    i8 => 0, i16 => 0, i32 => 0, i64 => 0, i128 => 0,
    u8 => 0, u16 => 0, u32 => 0, u64 => 0, u128 => 0,
    f32 => 0.0, f64 => 0.0
);

#[cfg(any(feature = "std", feature = "alloc"))]
impl Monoid for String {
    fn empty() -> Self {
        String::new()
    }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl<T> Monoid for Vec<T> {
    fn empty() -> Self {
        Vec::new()
    }
}

impl<T: Semigroup> Monoid for Option<T> {
    fn empty() -> Self {
        None
    }
}

impl<A: Monoid, B: Monoid> Monoid for (A, B) {
    fn empty() -> Self {
        (A::empty(), B::empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn i32_empty() {
        assert_eq!(i32::empty(), 0);
    }

    #[cfg(any(feature = "std", feature = "alloc"))]
    #[test]
    fn string_empty() {
        assert_eq!(String::empty(), "");
    }

    #[cfg(any(feature = "std", feature = "alloc"))]
    #[test]
    fn vec_empty() {
        assert_eq!(Vec::<i32>::empty(), Vec::<i32>::new());
    }

    #[test]
    fn option_empty() {
        assert_eq!(Option::<i32>::empty(), None);
    }
}

#[cfg(test)]
mod law_tests {
    use crate::{Monoid, Semigroup};
    #[cfg(all(not(feature = "std"), feature = "alloc"))]
    use alloc::{string::String, vec::Vec};
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn i32_left_identity(a in any::<i32>()) {
            prop_assert_eq!(i32::empty().combine(a), a);
        }

        #[test]
        fn i32_right_identity(a in any::<i32>()) {
            prop_assert_eq!(a.combine(i32::empty()), a);
        }

        #[cfg(any(feature = "std", feature = "alloc"))]
        #[test]
        fn string_left_identity(a in "[a-z]{0,10}") {
            prop_assert_eq!(String::empty().combine(a.clone()), a);
        }

        #[cfg(any(feature = "std", feature = "alloc"))]
        #[test]
        fn string_right_identity(a in "[a-z]{0,10}") {
            prop_assert_eq!(a.clone().combine(String::empty()), a);
        }

        #[cfg(any(feature = "std", feature = "alloc"))]
        #[test]
        fn vec_left_identity(a in prop::collection::vec(any::<i32>(), 0..10)) {
            prop_assert_eq!(Vec::<i32>::empty().combine(a.clone()), a);
        }

        #[cfg(any(feature = "std", feature = "alloc"))]
        #[test]
        fn vec_right_identity(a in prop::collection::vec(any::<i32>(), 0..10)) {
            prop_assert_eq!(a.clone().combine(Vec::<i32>::empty()), a);
        }

        #[test]
        fn option_left_identity(a in any::<Option<u16>>()) {
            prop_assert_eq!(Option::<u16>::empty().combine(a), a);
        }

        #[test]
        fn option_right_identity(a in any::<Option<u16>>()) {
            prop_assert_eq!(a.combine(Option::<u16>::empty()), a);
        }
    }

    #[test]
    fn i32_monoid_identity_through_combine() {
        // Exercises `combine` + `empty`, not a substitute operation.
        for x in [0, 1, -1, i32::MAX, i32::MIN, 42] {
            assert_eq!(i32::combine(x, Monoid::empty()), x);
            assert_eq!(i32::combine(Monoid::empty(), x), x);
        }
    }
}
