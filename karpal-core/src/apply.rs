// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use crate::functor::Functor;
use crate::hkt::OptionF;
use crate::hkt::ResultF;
#[cfg(any(feature = "std", feature = "alloc"))]
use crate::hkt::VecF;
#[cfg(all(not(feature = "std"), feature = "alloc"))]
use alloc::vec::Vec;

/// Apply: a Functor that can apply a wrapped function to a wrapped value.
///
/// Laws:
/// - Composition: `ap(ap(fmap(compose, f), g), x) == ap(f, ap(g, x))`
pub trait Apply: Functor {
    /// Apply the wrapped function `ff` to the wrapped value `fa`.
    ///
    /// Returns the wrapped result, or the short-circuiting absence of one
    /// when either side has no value.
    fn ap<A, B, F>(ff: Self::Of<F>, fa: Self::Of<A>) -> Self::Of<B>
    where
        A: Clone,
        F: Fn(A) -> B;
}

impl Apply for OptionF {
    fn ap<A, B, F>(ff: Option<F>, fa: Option<A>) -> Option<B>
    where
        A: Clone,
        F: Fn(A) -> B,
    {
        match (ff, fa) {
            (Some(f), Some(a)) => Some(f(a)),
            _ => None,
        }
    }
}

impl<E> Apply for ResultF<E> {
    fn ap<A, B, F>(ff: Result<F, E>, fa: Result<A, E>) -> Result<B, E>
    where
        A: Clone,
        F: Fn(A) -> B,
    {
        match (ff, fa) {
            (Ok(f), Ok(a)) => Ok(f(a)),
            (Err(e), _) => Err(e),
            (_, Err(e)) => Err(e),
        }
    }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl Apply for VecF {
    fn ap<A, B, F>(ff: Vec<F>, fa: Vec<A>) -> Vec<B>
    where
        A: Clone,
        F: Fn(A) -> B,
    {
        let mut result = Vec::with_capacity(ff.len() * fa.len());
        for f in &ff {
            for a in &fa {
                result.push(f(a.clone()));
            }
        }
        result
    }
}

impl Apply for crate::hkt::IdentityF {
    fn ap<A, B, F>(ff: F, fa: A) -> B
    where
        A: Clone,
        F: Fn(A) -> B,
    {
        ff(fa)
    }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl Apply for crate::hkt::NonEmptyVecF {
    fn ap<A, B, F>(
        ff: crate::hkt::NonEmptyVec<F>,
        fa: crate::hkt::NonEmptyVec<A>,
    ) -> crate::hkt::NonEmptyVec<B>
    where
        A: Clone,
        F: Fn(A) -> B,
    {
        // Apply each function to each value (cartesian product)
        let head = (ff.head)(fa.head.clone());
        let mut tail = Vec::new();
        for a in &fa.tail {
            tail.push((ff.head)(a.clone()));
        }
        for f in &ff.tail {
            tail.push(f(fa.head.clone()));
            for a in &fa.tail {
                tail.push(f(a.clone()));
            }
        }
        crate::hkt::NonEmptyVec::new(head, tail)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(all(not(feature = "std"), feature = "alloc"))]
    use alloc::vec;

    #[test]
    fn option_ap_some() {
        let f: Option<fn(i32) -> i32> = Some(|x| x * 2);
        assert_eq!(OptionF::ap(f, Some(3)), Some(6));
    }

    #[test]
    fn option_ap_none_fn() {
        let f: Option<fn(i32) -> i32> = None;
        assert_eq!(OptionF::ap(f, Some(3)), None);
    }

    #[test]
    fn option_ap_none_val() {
        let f: Option<fn(i32) -> i32> = Some(|x| x * 2);
        assert_eq!(OptionF::ap(f, None), None);
    }

    #[test]
    fn result_ap_ok() {
        let f: Result<fn(i32) -> i32, &str> = Ok(|x| x + 1);
        assert_eq!(ResultF::<&str>::ap(f, Ok(5)), Ok(6));
    }

    #[test]
    fn result_ap_err() {
        let f: Result<fn(i32) -> i32, &str> = Err("bad");
        assert_eq!(ResultF::<&str>::ap(f, Ok(5)), Err("bad"));
    }

    #[cfg(any(feature = "std", feature = "alloc"))]
    #[test]
    fn vec_ap() {
        let fs: Vec<fn(i32) -> i32> = vec![|x| x + 1, |x| x * 10];
        assert_eq!(VecF::ap(fs, vec![1, 2, 3]), vec![2, 3, 4, 10, 20, 30]);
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

    // Nontrivial function samples selected by a generated int.
    //
    // The composition law applies a container of functions to a container of
    // functions, so the function type inside the container must be a nameable
    // `Clone` type (a bare closure type cannot be named, which `compose` below
    // requires). `k` still selects among distinct, non-identity samples so
    // both sides of the equation can disagree.
    /// Three distinct affine functions, selected by a reduced index in
    /// `0..3`. Successor selection must happen AFTER reduction: at
    /// `k == i32::MAX`, `k.wrapping_add(1)` reduces to the same branch as
    /// `k` (round-2 R2-3), yielding `f == g`.
    fn pick_fn(idx: u8) -> fn(i32) -> i32 {
        match idx % 3 {
            0 => |a| a.wrapping_add(1),
            1 => |a| a.wrapping_mul(3).wrapping_sub(2),
            _ => |a| a.wrapping_sub(7),
        }
    }

    // Composition law: ap(ap(fmap(compose, f), g), x) == ap(f, ap(g, x))
    // Simplified test: ap(fmap(compose, f), g) applied to x
    proptest! {
        #[test]
        fn option_composition(x in any::<i16>()) {
            let f: Option<fn(i16) -> i16> = Some(|a| a.wrapping_add(1));
            let g: Option<fn(i16) -> i16> = Some(|a| a.wrapping_mul(2));

            // ap(f, ap(g, x))
            let right = OptionF::ap(f, OptionF::ap(g, Some(x)));

            // ap(ap(fmap(compose, f), g), x) where compose = |f| |g| |x| f(g(x))
            let composed: Option<fn(i16) -> i16> = Some(|a| a.wrapping_mul(2).wrapping_add(1));
            let left = OptionF::ap(composed, Some(x));

            prop_assert_eq!(left, right);
        }

        #[cfg(any(feature = "std", feature = "alloc"))]
        #[test]
        fn vec_composition(x in prop::collection::vec(any::<i8>(), 0..5)) {
            let f: Vec<fn(i8) -> i8> = vec![|a| a.wrapping_add(1)];
            let g: Vec<fn(i8) -> i8> = vec![|a| a.wrapping_mul(2)];

            let right = VecF::ap(f, VecF::ap(g, x.clone()));

            let composed: Vec<fn(i8) -> i8> = vec![|a| a.wrapping_mul(2).wrapping_add(1)];
            let left = VecF::ap(composed, x);

            prop_assert_eq!(left, right);
        }

        // Composition for IdentityF, through IdentityF::fmap and IdentityF::ap.
        #[test]
        fn identity_composition_law(x in any::<i32>(), k in any::<i32>()) {
            let idx = (k.rem_euclid(3)) as u8;
            let f = pick_fn(idx);
            let g = pick_fn((idx + 1) % 3);

            // compose = |f| |g| |x| f(g(x)), lifted through fmap.
            let composed = IdentityF::fmap(f, move |f: fn(i32) -> i32| {
                move |g: fn(i32) -> i32| move |b: i32| f(g(b))
            });

            let left = IdentityF::ap(IdentityF::ap(composed, g), x);
            let right = IdentityF::ap(f, IdentityF::ap(g, x));
            prop_assert_eq!(left, right);
        }

        // Composition for ResultF<i32, i32>, over both the Ok and Err branches.
        #[test]
        fn result_composition_law(
            x in prop::option::of(any::<i32>()).prop_map(|o| o.ok_or(-1)),
            k in any::<i32>(),
        ) {
            let idx = (k.rem_euclid(3)) as u8;
            let f = pick_fn(idx);
            let g = pick_fn((idx + 1) % 3);

            let composed = ResultF::<i32>::fmap(Ok::<_, i32>(f), move |f: fn(i32) -> i32| {
                move |g: fn(i32) -> i32| move |b: i32| f(g(b))
            });

            let left = ResultF::<i32>::ap(ResultF::<i32>::ap(composed, Ok::<_, i32>(g)), x);
            let right = ResultF::<i32>::ap(Ok::<_, i32>(f), ResultF::<i32>::ap(Ok::<_, i32>(g), x));
            prop_assert_eq!(left, right);
        }

        // Composition for NonEmptyVecF.
        #[cfg(any(feature = "std", feature = "alloc"))]
        #[test]
        fn nonempty_vec_composition_law(
            head in any::<i32>(),
            tail in prop::collection::vec(any::<i32>(), 0..5),
            k in any::<i32>(),
        ) {
            let idx = (k.rem_euclid(3)) as u8;
            let f = pick_fn(idx);
            let g = pick_fn((idx + 1) % 3);
            let x = NonEmptyVec::new(head, tail);
            let ff = NonEmptyVec::singleton(f);
            let fg = NonEmptyVec::singleton(g);

            let composed = NonEmptyVecF::fmap(ff.clone(), move |f: fn(i32) -> i32| {
                move |g: fn(i32) -> i32| move |b: i32| f(g(b))
            });

            let left = NonEmptyVecF::ap(NonEmptyVecF::ap(composed, fg.clone()), x.clone());
            let right = NonEmptyVecF::ap(ff, NonEmptyVecF::ap(fg, x));
            prop_assert_eq!(left, right);
        }
    }

    #[test]
    fn pick_fn_successor_is_distinct_at_i32_max() {
        // The round-2 counterexample: MAX and MAX.wrapping_add(1) share a branch.
        let idx = (i32::MAX.rem_euclid(3)) as u8;
        let f = pick_fn(idx);
        let g = pick_fn((idx + 1) % 3);
        assert_ne!(
            f(0),
            g(0),
            "successor must be a different function at the wraparound boundary"
        );
    }
}
