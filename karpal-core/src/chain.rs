// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use crate::apply::Apply;
use crate::hkt::OptionF;
use crate::hkt::ResultF;
#[cfg(any(feature = "std", feature = "alloc"))]
use crate::hkt::VecF;
#[cfg(all(not(feature = "std"), feature = "alloc"))]
use alloc::vec::Vec;

/// Chain (FlatMap): an Apply with monadic bind.
///
/// Laws:
/// - Associativity: `chain(chain(m, f), g) == chain(m, |x| chain(f(x), g))`
pub trait Chain: Apply {
    /// Sequence `fa` into `f`, letting each produced value choose the next
    /// computation.
    ///
    /// Returns the final `Self::Of<B>`.
    fn chain<A, B>(fa: Self::Of<A>, f: impl Fn(A) -> Self::Of<B>) -> Self::Of<B>;
}

impl Chain for OptionF {
    fn chain<A, B>(fa: Option<A>, f: impl Fn(A) -> Option<B>) -> Option<B> {
        fa.and_then(f)
    }
}

impl<E> Chain for ResultF<E> {
    fn chain<A, B>(fa: Result<A, E>, f: impl Fn(A) -> Result<B, E>) -> Result<B, E> {
        fa.and_then(f)
    }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl Chain for VecF {
    fn chain<A, B>(fa: Vec<A>, f: impl Fn(A) -> Vec<B>) -> Vec<B> {
        fa.into_iter().flat_map(f).collect()
    }
}

impl Chain for crate::hkt::IdentityF {
    fn chain<A, B>(fa: A, f: impl Fn(A) -> B) -> B {
        f(fa)
    }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl Chain for crate::hkt::NonEmptyVecF {
    fn chain<A, B>(
        fa: crate::hkt::NonEmptyVec<A>,
        f: impl Fn(A) -> crate::hkt::NonEmptyVec<B>,
    ) -> crate::hkt::NonEmptyVec<B> {
        let first = f(fa.head);
        let mut tail = first.tail;
        for a in fa.tail {
            let result = f(a);
            tail.push(result.head);
            tail.extend(result.tail);
        }
        crate::hkt::NonEmptyVec::new(first.head, tail)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(all(not(feature = "std"), feature = "alloc"))]
    use alloc::vec;

    #[test]
    fn option_chain_some() {
        let result = OptionF::chain(Some(3), |x| if x > 0 { Some(x * 2) } else { None });
        assert_eq!(result, Some(6));
    }

    #[test]
    fn option_chain_none() {
        let result = OptionF::chain(None::<i32>, |x| Some(x * 2));
        assert_eq!(result, None);
    }

    #[test]
    fn result_chain_ok() {
        let result = ResultF::<&str>::chain(Ok(3), |x| Ok(x + 1));
        assert_eq!(result, Ok(4));
    }

    #[test]
    fn result_chain_err() {
        let result = ResultF::<&str>::chain(Err("bad"), |x: i32| Ok(x + 1));
        assert_eq!(result, Err("bad"));
    }

    #[cfg(any(feature = "std", feature = "alloc"))]
    #[test]
    fn vec_chain() {
        let result = VecF::chain(vec![1, 2, 3], |x| vec![x, x * 10]);
        assert_eq!(result, vec![1, 10, 2, 20, 3, 30]);
    }
}

#[cfg(test)]
mod law_tests {
    use super::*;
    use crate::hkt::IdentityF;
    #[cfg(any(feature = "std", feature = "alloc"))]
    use crate::hkt::{NonEmptyVec, NonEmptyVecF};
    #[cfg(all(not(feature = "std"), feature = "alloc"))]
    use alloc::vec;
    use proptest::prelude::*;

    proptest! {
        // Associativity: chain(chain(m, f), g) == chain(m, |x| chain(f(x), g))
        #[test]
        fn option_associativity(x in any::<i16>()) {
            let m = Some(x);
            let f = |a: i16| Some(a.wrapping_add(1));
            let g = |a: i16| Some(a.wrapping_mul(2));

            let left = OptionF::chain(OptionF::chain(m, f), g);
            let right = OptionF::chain(m, |a| OptionF::chain(f(a), g));
            prop_assert_eq!(left, right);
        }

        #[cfg(any(feature = "std", feature = "alloc"))]
        #[test]
        fn vec_associativity(x in prop::collection::vec(any::<i8>(), 0..5)) {
            let f = |a: i8| vec![a, a.wrapping_add(1)];
            let g = |a: i8| vec![a.wrapping_mul(2)];

            let left = VecF::chain(VecF::chain(x.clone(), f), g);
            let right = VecF::chain(x, |a| VecF::chain(f(a), g));
            prop_assert_eq!(left, right);
        }

        // Associativity for IdentityF.
        #[test]
        fn identity_associativity_law(x in any::<i32>(), k1 in any::<i32>(), k2 in any::<i32>()) {
            let f = move |a: i32| a.wrapping_add(k1);
            let g = move |a: i32| a.wrapping_mul(k2);

            let left = IdentityF::chain(IdentityF::chain(x, f), g);
            let right = IdentityF::chain(x, move |a| IdentityF::chain(f(a), g));
            prop_assert_eq!(left, right);
        }

        // Associativity for ResultF, over both the Ok and Err branches.
        #[test]
        fn result_associativity_law(
            x in prop::option::of(any::<i32>()).prop_map(|o| o.ok_or(-1)),
            k1 in any::<i32>(),
            k2 in any::<i32>(),
            m1 in any::<i32>(),
            m2 in any::<i32>(),
        ) {
            // f fails when a == m1, g fails when a == m2 — so callback-
            // produced Err flows through BOTH nestings (round-3 R3-1: a
            // chain that panics on callback Err survived the whole suite).
            let f = move |a: i32| if a == m1 { Err(a.wrapping_mul(7)) } else { Ok(a.wrapping_add(k1)) };
            let g = move |a: i32| if a == m2 { Err(a.wrapping_mul(5)) } else { Ok(a.wrapping_mul(k2)) };

            let left = ResultF::<i32>::chain(ResultF::<i32>::chain(x, f), g);
            let right = ResultF::<i32>::chain(x, move |a| ResultF::<i32>::chain(f(a), g));
            prop_assert_eq!(left, right);
        }

        // Associativity for NonEmptyVecF.
        #[cfg(any(feature = "std", feature = "alloc"))]
        #[test]
        fn nonempty_vec_associativity_law(
            head in any::<i32>(),
            tail in prop::collection::vec(any::<i32>(), 0..5),
            k1 in any::<i32>(),
            k2 in any::<i32>(),
            n1 in 1usize..4,
            n2 in 1usize..4,
        ) {
            let x = NonEmptyVec::new(head, tail);
            // Callbacks return a head PLUS a nonempty tail of length n, so
            // `chain` must concatenate returned tails (the round-2 mutation
            // discarded them and every test still passed).
            let f = move |a: i32| {
                let t = (0..n1).map(|i| a.wrapping_add(k1).wrapping_add(i as i32)).collect();
                NonEmptyVec::new(a.wrapping_add(k1), t)
            };
            let g = move |a: i32| {
                let t = (0..n2).map(|i| a.wrapping_mul(k2).wrapping_sub(i as i32)).collect();
                NonEmptyVec::new(a.wrapping_mul(k2), t)
            };

            let left = NonEmptyVecF::chain(NonEmptyVecF::chain(x.clone(), f), g);
            let right = NonEmptyVecF::chain(x, move |a| NonEmptyVecF::chain(f(a), g));
            prop_assert_eq!(left, right);
        }
    }

    // NOTE: `proptest!` requires at least one `pat in strategy` binding, so this
    // zero-argument probe is written as a plain `#[test]` (plan R2-1 fallback),
    // gated identically to the `NonEmptyVecF` instance.
    #[cfg(any(feature = "std", feature = "alloc"))]
    #[test]
    fn nonempty_vec_chain_concatenates_returned_tails() {
        // Exact round-2 probe: a singleton input whose callback returns a
        // tail. The tail MUST survive.
        let out = NonEmptyVecF::chain(NonEmptyVec::singleton(1), |a| NonEmptyVec::new(a, vec![2]));
        assert_eq!(out.head, 1);
        assert_eq!(out.tail, vec![2]);
    }

    #[test]
    fn result_chain_propagates_callback_error() {
        // The exact round-3 probe: input is Ok, the callback fails. The
        // callback's Err MUST surface unchanged.
        let out: Result<i32, i32> = ResultF::<i32>::chain(Ok(3), |_| Err::<i32, i32>(7));
        assert_eq!(out, Err(7));
        // And an input Err must bypass the callback entirely.
        // (`Chain::chain` takes an `Fn`, so the flag is a `Cell`, not a
        // `mut` local.)
        let called = core::cell::Cell::new(false);
        let out: Result<i32, i32> = ResultF::<i32>::chain(Err::<i32, i32>(1), |_| {
            called.set(true);
            Ok::<i32, i32>(0)
        });
        assert_eq!(out, Err(1));
        assert!(!called.get(), "callback must not run on an Err input");
    }
}
