// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use crate::extend::Extend;
use crate::hkt::{EnvF, IdentityF};
#[cfg(any(feature = "std", feature = "alloc"))]
use crate::hkt::{NonEmptyVec, NonEmptyVecF};

/// Comonad: the categorical dual of Monad.
///
/// A Comonad can `extract` a value from a context, and `extend` a
/// context-aware function over the entire structure.
///
/// Laws:
/// - Left identity: `extract(&extend(w, f)) == f(&w)`
/// - Right identity: `extend(w, |w| extract(w)) == w`
/// - Associativity (inherited from Extend)
pub trait Comonad: Extend {
    /// Extract the focused value from the context.
    ///
    /// Returns the single `A` that `wa` surrounds; this operation must be
    /// total for every `Self::Of<A>`.
    fn extract<A: Clone>(wa: &Self::Of<A>) -> A;
}

impl Comonad for IdentityF {
    fn extract<A: Clone>(wa: &A) -> A {
        wa.clone()
    }
}

// Note: OptionF does NOT implement Comonad.
//
// `Comonad::extract` must be total: `extract: F<A> -> A` must work for
// every value of type `F<A>`. `Option<A>` violates this because `None`
// has no `A` to extract. A previous implementation panicked on `None`,
// which silently violates the Comonad laws.
//
// `OptionF` still implements `Extend` (which is valid: `extend(None, f) = None`),
// but the full `Comonad` (with `extract`) is correctly omitted.
//
// For a non-empty container that IS a valid Comonad, use `NonEmptyVecF`.

#[cfg(any(feature = "std", feature = "alloc"))]
impl Comonad for NonEmptyVecF {
    fn extract<A: Clone>(wa: &NonEmptyVec<A>) -> A {
        wa.head.clone()
    }
}

impl<E> Comonad for EnvF<E> {
    fn extract<A: Clone>(wa: &(E, A)) -> A {
        wa.1.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(all(not(feature = "std"), feature = "alloc"))]
    use alloc::vec;

    #[test]
    fn identity_extract() {
        assert_eq!(IdentityF::extract(&42), 42);
    }

    // Note: OptionF::extract tests removed — OptionF is not a Comonad.
    // The previous implementation panicked on None, violating totality.

    #[cfg(any(feature = "std", feature = "alloc"))]
    #[test]
    fn nonemptyvec_extract() {
        let nev = NonEmptyVec::new(1, vec![2, 3]);
        assert_eq!(NonEmptyVecF::extract(&nev), 1);
    }

    #[test]
    fn env_extract() {
        assert_eq!(EnvF::<&str>::extract(&("hello", 42)), 42);
    }
}

#[cfg(test)]
mod law_tests {
    use super::*;
    use proptest::prelude::*;

    #[cfg(any(feature = "std", feature = "alloc"))]
    fn nonemptyvec_strategy<T: core::fmt::Debug + Clone + 'static>(
        elem: impl Strategy<Value = T> + Clone + 'static,
    ) -> impl Strategy<Value = NonEmptyVec<T>> {
        (elem.clone(), prop::collection::vec(elem, 0..5))
            .prop_map(|(head, tail)| NonEmptyVec::new(head, tail))
    }

    proptest! {
        // Left identity: extract(&extend(w, f)) == f(&w)
        #[test]
        fn identity_left_identity(x in any::<i32>()) {
            let f = |w: &i32| w.wrapping_add(1);
            let left = IdentityF::extract(&IdentityF::extend(x, f));
            let right = f(&x);
            prop_assert_eq!(left, right);
        }

        // Right identity: extend(w, |w| extract(w)) == w
        #[test]
        fn identity_right_identity(x in any::<i32>()) {
            let result = IdentityF::extend(x, IdentityF::extract);
            prop_assert_eq!(result, x);
        }

        #[cfg(any(feature = "std", feature = "alloc"))]
        #[test]
        fn nonemptyvec_left_identity(w in nonemptyvec_strategy(any::<i16>())) {
            let f = |nev: &NonEmptyVec<i16>| nev.head.wrapping_add(1);
            let left = NonEmptyVecF::extract(&NonEmptyVecF::extend(w.clone(), f));
            let right = f(&w);
            prop_assert_eq!(left, right);
        }

        #[cfg(any(feature = "std", feature = "alloc"))]
        #[test]
        fn nonemptyvec_right_identity(w in nonemptyvec_strategy(any::<i16>())) {
            let result = NonEmptyVecF::extend(w.clone(), NonEmptyVecF::extract);
            prop_assert_eq!(result, w);
        }

        #[test]
        fn env_left_identity(e in any::<i8>(), a in any::<i16>()) {
            let w = (e, a);
            let f = |wa: &(i8, i16)| wa.1.wrapping_add(1);
            let left = EnvF::<i8>::extract(&EnvF::<i8>::extend(w, f));
            let right = f(&(e, a));
            prop_assert_eq!(left, right);
        }

        #[test]
        fn env_right_identity(e in any::<i8>(), a in any::<i16>()) {
            let w = (e, a);
            let result = EnvF::<i8>::extend(w, EnvF::<i8>::extract);
            prop_assert_eq!(result, (e, a));
        }

        // extend(w, extract) == w, for IdentityF.
        #[test]
        fn identity_left_identity_law(x in any::<i32>(), _k in any::<i32>()) {
            let result = IdentityF::extend(x, IdentityF::extract);
            prop_assert_eq!(result, x);
        }

        // extract(extend(w, f)) == f(&w), for IdentityF.
        #[test]
        fn identity_right_identity_law(x in any::<i32>(), k in any::<i32>()) {
            let f = move |w: &i32| w.wrapping_add(k);
            let left = IdentityF::extract(&IdentityF::extend(x, f));
            let right = f(&x);
            prop_assert_eq!(left, right);
        }

        // extend(w, extract) == w, for EnvF<i32>.
        #[test]
        fn env_left_identity_law(e in any::<i32>(), a in any::<i32>()) {
            let w = (e, a);
            let result = EnvF::<i32>::extend(w, |w: &(i32, i32)| EnvF::<i32>::extract(w));
            prop_assert_eq!(result, w);
        }

        // extract(extend(w, f)) == f(&w), for EnvF<i32>.
        #[test]
        fn env_right_identity_law(e in any::<i32>(), a in any::<i32>(), k in any::<i32>()) {
            let w = (e, a);
            let f = move |w: &(i32, i32)| w.1.wrapping_add(k);
            let left = EnvF::<i32>::extract(&EnvF::<i32>::extend(w, f));
            let right = f(&w);
            prop_assert_eq!(left, right);
        }
    }
}
