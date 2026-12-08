// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use crate::applicative::Applicative;
use crate::chain::Chain;

/// Monad: Applicative + Chain with no extra methods (blanket impl).
///
/// Laws:
/// - Left identity: `chain(pure(a), f) == f(a)`
/// - Right identity: `chain(m, pure) == m`
pub trait Monad: Applicative + Chain {}

impl<F: Applicative + Chain> Monad for F {}

#[cfg(test)]
mod law_tests {
    use crate::applicative::Applicative;
    use crate::chain::Chain;
    use crate::hkt::{IdentityF, OptionF, ResultF};
    #[cfg(any(feature = "std", feature = "alloc"))]
    use crate::hkt::{NonEmptyVec, NonEmptyVecF, VecF};
    #[cfg(all(not(feature = "std"), feature = "alloc"))]
    use alloc::vec;
    use proptest::prelude::*;

    proptest! {
        // Left identity: chain(pure(a), f) == f(a)
        #[test]
        fn option_left_identity(a in any::<i32>()) {
            let f = |x: i32| Some(x.wrapping_mul(2));
            let left = OptionF::chain(OptionF::pure(a), f);
            let right = f(a);
            prop_assert_eq!(left, right);
        }

        // Right identity: chain(m, pure) == m
        #[test]
        fn option_right_identity(m in any::<Option<i32>>()) {
            let left = OptionF::chain(m, OptionF::pure);
            prop_assert_eq!(left, m);
        }

        #[cfg(any(feature = "std", feature = "alloc"))]
        #[test]
        fn vec_left_identity(a in any::<i32>()) {
            let f = |x: i32| vec![x, x.wrapping_add(1)];
            let left = VecF::chain(VecF::pure(a), f);
            let right = f(a);
            prop_assert_eq!(left, right);
        }

        #[cfg(any(feature = "std", feature = "alloc"))]
        #[test]
        fn vec_right_identity(m in prop::collection::vec(any::<i32>(), 0..10)) {
            let left = VecF::chain(m.clone(), VecF::pure);
            prop_assert_eq!(left, m);
        }

        // Left identity for IdentityF: chain(pure(a), f) == f(a)
        #[test]
        fn identity_left_identity_law(x in any::<i32>(), k in any::<i32>()) {
            let f = move |a: i32| a.wrapping_add(k);
            let left = IdentityF::chain(IdentityF::pure(x), f);
            let right = f(x);
            prop_assert_eq!(left, right);
        }

        // Right identity for IdentityF: chain(m, pure) == m
        #[test]
        fn identity_right_identity_law(x in any::<i32>()) {
            let left = IdentityF::chain(x, IdentityF::pure);
            prop_assert_eq!(left, x);
        }

        // Left identity for ResultF.
        #[test]
        fn result_left_identity_law(x in any::<i32>(), k in any::<i32>(), m in any::<i32>()) {
            // f fails exactly at a == m, so left identity must hold for a
            // failing callback as well as a succeeding one.
            let f = move |a: i32| if a == m { Err(a.wrapping_sub(1)) } else { Ok(a.wrapping_add(k)) };
            let left = ResultF::<i32>::chain(ResultF::<i32>::pure(x), f);
            let right = f(x);
            prop_assert_eq!(left, right);
        }

        // Right identity for ResultF, over both the Ok and Err branches.
        #[test]
        fn result_right_identity_law(
            x in prop::option::of(any::<i32>()).prop_map(|o| o.ok_or(-1)),
        ) {
            let left = ResultF::<i32>::chain(x, ResultF::<i32>::pure);
            prop_assert_eq!(left, x);
        }

        // Left identity for NonEmptyVecF.
        #[cfg(any(feature = "std", feature = "alloc"))]
        #[test]
        fn nonempty_vec_left_identity_law(x in any::<i32>(), k in any::<i32>(), n in 1usize..4) {
            // f returns a nonempty tail: left identity must preserve it whole.
            let f = move |a: i32| {
                let t = (0..n).map(|i| a.wrapping_add(k).wrapping_mul(i as i32 + 1)).collect();
                NonEmptyVec::new(a.wrapping_add(k), t)
            };
            let left = NonEmptyVecF::chain(NonEmptyVecF::pure(x), f);
            let right = f(x);
            prop_assert_eq!(left, right);
        }

        // Right identity for NonEmptyVecF.
        #[cfg(any(feature = "std", feature = "alloc"))]
        #[test]
        fn nonempty_vec_right_identity_law(
            head in any::<i32>(),
            tail in prop::collection::vec(any::<i32>(), 0..5),
        ) {
            let x = NonEmptyVec::new(head, tail);
            let left = NonEmptyVecF::chain(x.clone(), NonEmptyVecF::pure);
            prop_assert_eq!(left, x);
        }
    }
}
