// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use crate::hkt::{EnvF, HKT, IdentityF, OptionF, ResultF};
#[cfg(any(feature = "std", feature = "alloc"))]
use crate::hkt::{NonEmptyVec, NonEmptyVecF};
#[cfg(all(not(feature = "std"), feature = "alloc"))]
use alloc::vec::Vec;

/// Covariant functor: lifts a function `A -> B` into `F<A> -> F<B>`.
///
/// # Laws
///
/// - **Identity:** `fmap(fa, |a| a) == fa`
/// - **Composition:** `fmap(fa, |a| g(f(a))) == fmap(fmap(fa, f), g)`
///
/// Two function-valued results are equal when they agree on every
/// argument (extensional equality) — the instances here wrap closures, so
/// structural equality is not available for them.
pub trait Functor: HKT {
    /// Map `f` over the contents of `fa`, preserving the shape.
    ///
    /// Returns the same container with every `A` replaced by its image
    /// under `f`.
    fn fmap<A, B>(fa: Self::Of<A>, f: impl Fn(A) -> B) -> Self::Of<B>;
}

impl Functor for OptionF {
    fn fmap<A, B>(fa: Option<A>, f: impl Fn(A) -> B) -> Option<B> {
        fa.map(f)
    }
}

impl<E> Functor for ResultF<E> {
    fn fmap<A, B>(fa: Result<A, E>, f: impl Fn(A) -> B) -> Result<B, E> {
        fa.map(f)
    }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl Functor for crate::hkt::VecF {
    fn fmap<A, B>(fa: Vec<A>, f: impl Fn(A) -> B) -> Vec<B> {
        fa.into_iter().map(f).collect()
    }
}

impl Functor for IdentityF {
    fn fmap<A, B>(fa: A, f: impl Fn(A) -> B) -> B {
        f(fa)
    }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl Functor for NonEmptyVecF {
    fn fmap<A, B>(fa: NonEmptyVec<A>, f: impl Fn(A) -> B) -> NonEmptyVec<B> {
        NonEmptyVec::new(f(fa.head), fa.tail.into_iter().map(&f).collect())
    }
}

impl<E> Functor for EnvF<E> {
    fn fmap<A, B>(fa: (E, A), f: impl Fn(A) -> B) -> (E, B) {
        (fa.0, f(fa.1))
    }
}

// Note: StoreF and TracedF cannot implement the generic Functor trait because
// Box<dyn Fn> requires 'static bounds that the trait signature doesn't allow.
// They get their own fmap via the Extend/Comonad implementation.

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(all(not(feature = "std"), feature = "alloc"))]
    use alloc::{string::String, string::ToString, vec};

    #[test]
    fn option_fmap_some() {
        let result = OptionF::fmap(Some(2), |x| x * 3);
        assert_eq!(result, Some(6));
    }

    #[test]
    fn option_fmap_none() {
        let result = OptionF::fmap(None::<i32>, |x| x * 3);
        assert_eq!(result, None);
    }

    #[cfg(any(feature = "std", feature = "alloc"))]
    #[test]
    fn result_fmap_ok() {
        let result = ResultF::<String>::fmap(Ok(5), |x| x + 1);
        assert_eq!(result, Ok(6));
    }

    #[cfg(any(feature = "std", feature = "alloc"))]
    #[test]
    fn result_fmap_err() {
        let result = ResultF::<String>::fmap(Err("bad".to_string()), |x: i32| x + 1);
        assert_eq!(result, Err("bad".to_string()));
    }

    #[cfg(any(feature = "std", feature = "alloc"))]
    #[test]
    fn vec_fmap() {
        let result = crate::hkt::VecF::fmap(vec![1, 2, 3], |x| x * 2);
        assert_eq!(result, vec![2, 4, 6]);
    }
}

#[cfg(test)]
mod law_tests {
    use super::*;
    use proptest::prelude::*;

    // Identity law: fmap(id, fa) == fa
    // Composition law: fmap(g . f, fa) == fmap(g, fmap(f, fa))

    proptest! {
        #[test]
        fn option_identity(x in any::<Option<i32>>()) {
            let result = OptionF::fmap(x, |a| a);
            prop_assert_eq!(result, x);
        }

        #[test]
        fn option_composition(x in any::<Option<i32>>()) {
            let f = |a: i32| a.wrapping_add(1);
            let g = |a: i32| a.wrapping_mul(2);
            let left = OptionF::fmap(x, |a| g(f(a)));
            let right = OptionF::fmap(OptionF::fmap(x, f), g);
            prop_assert_eq!(left, right);
        }

        #[test]
        fn result_identity(x in any::<Result<i32, u8>>()) {
            let result = ResultF::<u8>::fmap(x, |a| a);
            prop_assert_eq!(result, x);
        }

        #[test]
        fn result_composition(x in any::<Result<i32, u8>>()) {
            let f = |a: i32| a.wrapping_add(1);
            let g = |a: i32| a.wrapping_mul(2);
            let left = ResultF::<u8>::fmap(x, |a| g(f(a)));
            let right = ResultF::<u8>::fmap(ResultF::<u8>::fmap(x, f), g);
            prop_assert_eq!(left, right);
        }

        #[cfg(any(feature = "std", feature = "alloc"))]
        #[test]
        fn vec_identity(x in prop::collection::vec(any::<i32>(), 0..20)) {
            let result = crate::hkt::VecF::fmap(x.clone(), |a| a);
            prop_assert_eq!(result, x);
        }

        #[cfg(any(feature = "std", feature = "alloc"))]
        #[test]
        fn vec_composition(x in prop::collection::vec(any::<i32>(), 0..20)) {
            let f = |a: i32| a.wrapping_add(1);
            let g = |a: i32| a.wrapping_mul(2);
            let left = crate::hkt::VecF::fmap(x.clone(), |a| g(f(a)));
            let right = crate::hkt::VecF::fmap(crate::hkt::VecF::fmap(x, f), g);
            prop_assert_eq!(left, right);
        }

        // IdentityF: Of<T> = T
        #[test]
        fn identity_identity_law(x in any::<i32>()) {
            let result = IdentityF::fmap(x, |a: i32| a);
            prop_assert_eq!(result, x);
        }

        #[test]
        fn identity_composition_law(x in any::<i32>(), k in any::<i32>()) {
            let f = move |a: i32| a.wrapping_add(k);
            let g = |a: i32| a.wrapping_mul(2);
            let left = IdentityF::fmap(x, move |a| g(f(a)));
            let right = IdentityF::fmap(IdentityF::fmap(x, f), g);
            prop_assert_eq!(left, right);
        }

        // NonEmptyVecF: Of<T> = NonEmptyVec<T>
        #[cfg(any(feature = "std", feature = "alloc"))]
        #[test]
        fn nonempty_vec_identity_law(
            head in any::<i32>(),
            tail in prop::collection::vec(any::<i32>(), 0..5),
        ) {
            let x = NonEmptyVec::new(head, tail);
            let result = NonEmptyVecF::fmap(x.clone(), |a: i32| a);
            prop_assert_eq!(result, x);
        }

        #[cfg(any(feature = "std", feature = "alloc"))]
        #[test]
        fn nonempty_vec_composition_law(
            head in any::<i32>(),
            tail in prop::collection::vec(any::<i32>(), 0..5),
            k in any::<i32>(),
        ) {
            let x = NonEmptyVec::new(head, tail);
            let f = move |a: i32| a.wrapping_mul(k).wrapping_add(1);
            let g = |a: i32| a.wrapping_sub(3);
            let left = NonEmptyVecF::fmap(x.clone(), move |a| g(f(a)));
            let right = NonEmptyVecF::fmap(NonEmptyVecF::fmap(x, f), g);
            prop_assert_eq!(left, right);
        }

        // EnvF<E>: Of<T> = (E, T)
        #[test]
        fn env_identity_law(e in any::<i32>(), a in any::<i32>()) {
            let x = (e, a);
            let result = EnvF::<i32>::fmap(x, |v: i32| v);
            prop_assert_eq!(result, x);
        }

        #[test]
        fn env_composition_law(e in any::<i32>(), a in any::<i32>(), k in any::<i32>()) {
            let x = (e, a);
            let f = move |v: i32| v.wrapping_add(k);
            let g = |v: i32| v.wrapping_mul(2);
            let left = EnvF::<i32>::fmap(x, move |v| g(f(v)));
            let right = EnvF::<i32>::fmap(EnvF::<i32>::fmap(x, f), g);
            prop_assert_eq!(left, right);
        }
    }
}
