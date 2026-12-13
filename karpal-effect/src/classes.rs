// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! The `St` type-class hierarchy: [`FunctorSt`], [`ApplicativeSt`], [`ChainSt`].
//!
//! These mirror `karpal_core`'s [`Functor`], [`Applicative`] and [`Chain`] with
//! `'static` bounds on the element types, which is what closure-backed
//! representations (`Rc<dyn Fn(..) -> _>`, as in `ReaderTF`/`StateTF`) need. Every base instance is a
//! [`Functor`] (etc.), so the blanket impls below bridge it automatically;
//! the closure-backed transformers in this crate implement the `St` traits
//! directly.

use karpal_core::applicative::Applicative;
use karpal_core::chain::Chain;
use karpal_core::functor::Functor;
use karpal_core::hkt::HKT;

// ---------------------------------------------------------------------------
// 'static-bounded typeclass hierarchy (St variants)
// ---------------------------------------------------------------------------

/// Functor with `'static` bounds on type parameters.
///
/// This mirrors [`Functor`] but adds `'static` bounds on the element types.
/// Closure-backed representations — `ReaderTF` and `StateTF`, whose values
/// are `Rc<dyn Fn(..) -> _>` — need those bounds, because a trait object's
/// default lifetime bound is `'static`.
///
/// # Bridge to the base hierarchy
///
/// Any type that implements [`Functor`] automatically implements `FunctorSt`
/// via a blanket impl. You do NOT need to implement both — just implement
/// `Functor`, and `FunctorSt` is provided for free. (A type cannot implement
/// both directly: the compiler rejects the overlap with E0119.)
///
/// Types implement `FunctorSt` *directly* when the blanket route is not
/// available or not sufficient:
///
/// * `ReaderTF`/`StateTF` genuinely cannot implement base [`Functor`]: their
///   `fmap` must return a fresh `Rc<dyn Fn>` closure capturing `f`, so `A`/`B`
///   must be `'static`.
/// * `ExceptTF`/`WriterTF` have direct representations (`M::Of<Result<A, E>>`,
///   `M::Of<(A, W)>`) and *could* be written as base `Functor`s over a base
///   `M: Functor`. They implement the `St` traits directly instead so that
///   they stack on `St`-only inner monads (including `ReaderTF`/`StateTF`),
///   and so that their instances sit on the same level as the transformers
///   they compose with.
///
/// # Laws
///
/// For every `A, B: 'static`, `fa: Self::Of<A>`:
///
/// * **Identity** — `fmap_st(fa, |a| a) == fa`
/// * **Composition** — `fmap_st(fa, |a| g(f(a))) == fmap_st(fmap_st(fa, f), g)`
pub trait FunctorSt: HKT {
    /// Map `f` over the contents of `fa`.
    fn fmap_st<A: 'static, B: 'static>(
        fa: Self::Of<A>,
        f: impl Fn(A) -> B + 'static,
    ) -> Self::Of<B>;
}

/// Applicative with `'static` bounds on type parameters.
///
/// Automatically implemented for any type that implements [`Applicative`].
/// See [`FunctorSt`] for the rationale behind the `St` hierarchy.
///
/// # Laws
///
/// Where `ap` is derived as `ap(ff, fa) = chain_st(ff, |f| fmap_st(fa, f))`:
///
/// * **Identity** — `ap(pure_st(|a| a), fa) == fa`
/// * **Homomorphism** — `ap(pure_st(f), pure_st(a)) == pure_st(f(a))`
pub trait ApplicativeSt: FunctorSt {
    /// Lift a pure value into the functor.
    fn pure_st<A: 'static>(a: A) -> Self::Of<A>;
}

/// Chain (monadic bind) with `'static` bounds on type parameters.
///
/// Automatically implemented for any type that implements [`Chain`].
/// See [`FunctorSt`] for the rationale behind the `St` hierarchy.
///
/// # Laws
///
/// For every `A, B, C: 'static`, with [`ApplicativeSt::pure_st`] as `pure`:
///
/// * **Left identity** — `chain_st(pure_st(a), f) == f(a)`
/// * **Right identity** — `chain_st(fa, |a| pure_st(a)) == fa`
/// * **Associativity** — `chain_st(chain_st(fa, f), g) == chain_st(fa, |a| chain_st(f(a), g))`
pub trait ChainSt: FunctorSt {
    /// Sequence `fa`, feeding each result to `f`.
    fn chain_st<A: 'static, B: 'static>(
        fa: Self::Of<A>,
        f: impl Fn(A) -> Self::Of<B> + 'static,
    ) -> Self::Of<B>;
}

// ---------------------------------------------------------------------------
// Blanket impls: bridge base hierarchy → St hierarchy
// ---------------------------------------------------------------------------

/// Any `Functor` is automatically a `FunctorSt`.
///
/// This eliminates the need for manual `FunctorSt` impls on base types
/// (`OptionF`, `ResultF`, `IdentityF`, `VecF`, etc.). The `'static` bounds
/// in `fmap_st` are strictly stronger than what `fmap` requires, so the
/// delegation is always sound.
impl<F: Functor> FunctorSt for F {
    fn fmap_st<A: 'static, B: 'static>(
        fa: Self::Of<A>,
        f: impl Fn(A) -> B + 'static,
    ) -> Self::Of<B> {
        F::fmap(fa, f)
    }
}

/// Any `Applicative` is automatically an `ApplicativeSt`.
impl<F: Applicative> ApplicativeSt for F {
    fn pure_st<A: 'static>(a: A) -> Self::Of<A> {
        F::pure(a)
    }
}

/// Any `Chain` is automatically a `ChainSt`.
impl<F: Chain> ChainSt for F {
    fn chain_st<A: 'static, B: 'static>(
        fa: Self::Of<A>,
        f: impl Fn(A) -> Self::Of<B> + 'static,
    ) -> Self::Of<B> {
        F::chain(fa, f)
    }
}

// ---------------------------------------------------------------------------
// Note on transformer types
// ---------------------------------------------------------------------------
//
// All four transformers (ReaderTF, StateTF, WriterTF, ExceptTF) implement
// FunctorSt/ChainSt DIRECTLY; the impls live in each transformer's module.
// They do not conflict with the blanket impls above because none of them
// implements the base Functor/Chain traits. ReaderTF and StateTF cannot
// (closure-backed, 'static bounds needed); ExceptTF and WriterTF could, and
// implement the St traits instead so they stack on St-only inner monads.
// See `FunctorSt`'s documentation.

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(all(not(feature = "std"), feature = "alloc"))]
    use alloc::format;
    #[cfg(all(not(feature = "std"), feature = "alloc"))]
    use alloc::string::{String, ToString};
    use karpal_core::hkt::{IdentityF, OptionF, ResultF};

    #[test]
    fn option_functor_st() {
        assert_eq!(OptionF::fmap_st(Some(3), |x| x + 1), Some(4));
        assert_eq!(OptionF::fmap_st(None::<i32>, |x| x + 1), None);
    }

    #[test]
    fn option_applicative_st() {
        assert_eq!(OptionF::pure_st(42), Some(42));
    }

    #[test]
    fn option_chain_st() {
        assert_eq!(OptionF::chain_st(Some(3), |x| Some(x * 2)), Some(6));
        assert_eq!(OptionF::chain_st(None::<i32>, |x| Some(x * 2)), None);
    }

    #[test]
    fn result_functor_st() {
        assert_eq!(ResultF::<&str>::fmap_st(Ok(3), |x| x + 1), Ok(4));
    }

    #[test]
    fn identity_chain_st() {
        assert_eq!(IdentityF::chain_st(5, |x| x + 1), 6);
    }

    // --- Bridge tests: verify base types work with St bounds via blanket ---

    #[test]
    fn blanket_bridge_option() {
        // OptionF implements Functor (base), so FunctorSt is automatic.
        fn requires_functor_st<F: FunctorSt>(fa: F::Of<i32>) -> F::Of<String> {
            F::fmap_st(fa, move |x| format!("val={}", x))
        }
        assert_eq!(
            requires_functor_st::<OptionF>(Some(42)),
            Some("val=42".to_string())
        );
    }

    #[test]
    fn blanket_bridge_result() {
        fn requires_chain_st<F: ChainSt + ApplicativeSt>(fa: F::Of<i32>) -> F::Of<i32> {
            F::chain_st(fa, |x| {
                F::chain_st(F::pure_st::<i32>(x), |y| F::pure_st(y + 1))
            })
        }
        assert_eq!(requires_chain_st::<ResultF<&str>>(Ok(5)), Ok(6));
    }
}

#[cfg(test)]
mod law_tests {
    use super::*;
    use karpal_core::hkt::OptionF;
    use proptest::prelude::*;

    proptest! {
        // Functor identity: fmap(id, fa) == fa
        #[test]
        fn option_functor_identity(x in any::<Option<i32>>()) {
            prop_assert_eq!(OptionF::fmap_st(x, |a| a), x);
        }

        // Functor composition: fmap(g . f, fa) == fmap(g, fmap(f, fa))
        #[test]
        fn option_functor_composition(x in any::<Option<i16>>()) {
            let f = |a: i16| a.wrapping_add(1);
            let g = |a: i16| a.wrapping_mul(2);
            let left = OptionF::fmap_st(x, move |a| g(f(a)));
            let right = OptionF::fmap_st(OptionF::fmap_st(x, f), g);
            prop_assert_eq!(left, right);
        }

        // Chain associativity
        #[test]
        fn option_chain_associativity(x in any::<Option<i16>>()) {
            let f = |a: i16| Some(a.wrapping_add(1));
            let g = |a: i16| Some(a.wrapping_mul(2));
            let left = OptionF::chain_st(OptionF::chain_st(x, f), g);
            let right = OptionF::chain_st(x, move |a| OptionF::chain_st(f(a), g));
            prop_assert_eq!(left, right);
        }

        // Monad left identity: chain(pure(a), f) == f(a)
        #[test]
        fn option_monad_left_identity(a in any::<i16>()) {
            let f = |x: i16| Some(x.wrapping_add(1));
            let left = OptionF::chain_st(OptionF::pure_st(a), f);
            let right = f(a);
            prop_assert_eq!(left, right);
        }

        // Monad right identity: chain(m, pure) == m
        // (written eta-expanded: the law is about the *function* `pure`)
        #[test]
        fn option_monad_right_identity(x in any::<Option<i32>>()) {
            #[allow(clippy::redundant_closure)]
            let left = OptionF::chain_st(x, |a| OptionF::pure_st(a));
            prop_assert_eq!(left, x);
        }
    }
}
