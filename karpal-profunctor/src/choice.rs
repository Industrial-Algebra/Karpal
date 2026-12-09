// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! [`Choice`]: profunctors that act on a sum focus.

use crate::profunctor::Profunctor;

/// A `Choice` profunctor can lift a `P<A, B>` into `P<Result<A, C>, Result<B, C>>`.
///
/// This is the key ingredient for profunctor-encoded prisms.
/// Uses `Result<L, R>` as the sum type (idiomatic Rust, no custom `Either`).
///
/// # Laws
///
/// `p` is a value of `Self::P<A, B>`; `id` is the identity function;
/// equality of boxed functions is pointwise equality; all functions are pure
/// and total.
///
/// - **Naturality in the focus:** for `f: A' -> A` and `g: B -> B'`,
///   `left(dimap(f, g, p)) == dimap(|r| r.map(f), |r| r.map(g), left(p))`.
/// - **The untouched branch is untouched:** for any `h: C -> C'`, mapping `Err`
///   through `h` before or after `left(p)` gives the same function — **per
///   representation**: `FnP` passes `Err(h(c))` through; `ForgetF` returns
///   `R::empty()` on the `Err` branch (the monoid unit, *not* a sum value —
///   see the instance); `TaggedF` always constructs `Ok`.
/// - **`right` via `left`:** `right(p) == dimap(|r| r.flip(), |r| r.flip(), left(p))`.
/// - **Unit coherence:** adding and removing an uninhabited `Result<A, Infallible>`
///   branch recovers `p`.
/// - **Associativity coherence:** nested `left(left(p))` agrees under sum
///   reassociation.
pub trait Choice: Profunctor {
    /// Lift `pab` to act on the `Ok` branch of a `Result`; the `Err` branch
    /// is representation-dependent — `FnP` passes it through, `ForgetF<R>`
    /// yields `R::empty()`, and `TaggedF` constructs `Ok`.
    fn left<A, B, C>(pab: Self::P<A, B>) -> Self::P<Result<A, C>, Result<B, C>>
    where
        A: 'static,
        B: 'static,
        C: 'static;

    /// Lift `pab` to act on the `Err` branch of a `Result`; the `Ok` branch
    /// is representation-dependent — `FnP` passes it through, `ForgetF<R>`
    /// yields `R::empty()`, and `TaggedF` constructs `Err`.
    fn right<A, B, C>(pab: Self::P<A, B>) -> Self::P<Result<C, A>, Result<C, B>>
    where
        A: 'static,
        B: 'static,
        C: 'static;
}

#[cfg(test)]
mod law_tests {
    use super::*;
    use crate::tagged::TaggedF;
    use proptest::prelude::*;

    fn flip_result<A, C>(r: Result<A, C>) -> Result<C, A> {
        match r {
            Ok(a) => Err(a),
            Err(c) => Ok(c),
        }
    }

    proptest! {
        /// `left` commutes with mapping the focused component. `TaggedF`
        /// needs no allocation, so this runs in every configuration.
        #[test]
        fn tagged_left_naturality(x in any::<i32>()) {
            let f = |x: i32| x.wrapping_add(7);
            let g = |x: i32| x.wrapping_mul(3);

            let lhs: Result<i32, i32> = <TaggedF as Choice>::left::<i32, i32, i32>(
                <TaggedF as Profunctor>::dimap(f, g, x),
            );
            let rhs: Result<i32, i32> = <TaggedF as Profunctor>::dimap(
                move |r: Result<i32, i32>| r.map(f),
                move |r: Result<i32, i32>| r.map(g),
                <TaggedF as Choice>::left::<i32, i32, i32>(x),
            );

            prop_assert_eq!(lhs, rhs);
        }

        /// `right` via `left`.
        #[test]
        fn tagged_right_via_left(x in any::<i32>()) {
            let lhs: Result<i32, i32> = <TaggedF as Choice>::right::<i32, i32, i32>(x);
            let rhs: Result<i32, i32> = <TaggedF as Profunctor>::dimap(
                |r: Result<i32, i32>| -> Result<i32, i32> { flip_result(r) },
                |r: Result<i32, i32>| -> Result<i32, i32> { flip_result(r) },
                <TaggedF as Choice>::left::<i32, i32, i32>(x),
            );

            prop_assert_eq!(lhs, rhs);
        }
    }

    #[cfg(feature = "alloc")]
    mod alloc_laws {
        use super::flip_result;
        use crate::choice::Choice;
        use crate::fn_profunctor::FnP;
        use crate::forget::ForgetF;
        use crate::profunctor::Profunctor;
        use alloc::boxed::Box;
        use proptest::prelude::*;

        fn fnp_p() -> Box<dyn Fn(i32) -> i32> {
            Box::new(|x| x.wrapping_sub(11))
        }

        fn forget_p() -> Box<dyn Fn(i32) -> i32> {
            Box::new(|x| x.wrapping_mul(10).wrapping_add(1))
        }

        fn flatten_sum(r: Result<Result<i32, i32>, i32>) -> Result<i32, Result<i32, i32>> {
            match r {
                Ok(Ok(a)) => Ok(a),
                Ok(Err(c1)) => Err(Ok(c1)),
                Err(c2) => Err(Err(c2)),
            }
        }

        proptest! {
            /// `left` commutes with mapping the focused component.
            #[test]
            fn fnp_left_naturality(a in any::<i32>(), c in -100i32..100) {
                let f = |x: i32| x.wrapping_add(7);
                let g = |x: i32| x.wrapping_mul(3);

                let lhs = FnP::left::<i32, i32, i32>(FnP::dimap(f, g, fnp_p()));
                let rhs = FnP::dimap(
                    move |r: Result<i32, i32>| r.map(f),
                    move |r: Result<i32, i32>| r.map(g),
                    FnP::left::<i32, i32, i32>(fnp_p()),
                );

                prop_assert_eq!(lhs(Ok(a)), rhs(Ok(a)));
                prop_assert_eq!(lhs(Err(c)), rhs(Err(c)));
            }

            /// `left` commutes with mapping the focused component, read-only
            /// form (the covariant side is discarded by `ForgetF`).
            #[test]
            fn forget_left_naturality(a in any::<i32>(), c in -100i32..100) {
                let f = |x: i32| x.wrapping_add(7);
                let g = |x: i32| x.wrapping_mul(3);

                let lhs = <ForgetF<i32> as Choice>::left::<i32, i32, i32>(
                    <ForgetF<i32> as Profunctor>::dimap(f, g, forget_p()),
                );
                let rhs = <ForgetF<i32> as Profunctor>::dimap(
                    move |r: Result<i32, i32>| r.map(f),
                    move |r: Result<i32, i32>| r.map(g),
                    <ForgetF<i32> as Choice>::left::<i32, i32, i32>(forget_p()),
                );

                prop_assert_eq!(lhs(Ok(a)), rhs(Ok(a)));
                prop_assert_eq!(lhs(Err(c)), rhs(Err(c)));
            }

            /// `FnP` passes the untouched `Err` branch through.
            #[test]
            fn fnp_left_untouched_branch(c in -100i32..100) {
                let h = |x: i32| x.wrapping_add(1);
                let f = FnP::left::<i32, i32, i32>(fnp_p());

                prop_assert_eq!(f(Err(h(c))), Err(h(c)));
            }

            /// `ForgetF` returns the monoid unit on the untouched `Err`
            /// branch — `R::empty()`, *not* a sum value.
            #[test]
            fn forget_left_untouched_branch(a in any::<i32>(), c in -100i32..100) {
                let h = |x: i32| x.wrapping_add(1);
                let f = <ForgetF<i32> as Choice>::left::<i32, i32, i32>(forget_p());

                prop_assert_eq!(f(Err(h(c))), 0);
                prop_assert_eq!(f(Ok(a)), forget_p()(a));
            }

            /// `right` via `left`.
            #[test]
            fn fnp_right_via_left(a in any::<i32>(), c in -100i32..100) {
                let lhs = FnP::right::<i32, i32, i32>(fnp_p());
                let rhs = FnP::dimap(
                    flip_result,
                    flip_result,
                    FnP::left::<i32, i32, i32>(fnp_p()),
                );

                prop_assert_eq!(lhs(Ok(c)), rhs(Ok(c)));
                prop_assert_eq!(lhs(Err(a)), rhs(Err(a)));
            }

            /// `right` via `left`, read-only form.
            #[test]
            fn forget_right_via_left(a in any::<i32>(), c in -100i32..100) {
                let lhs = <ForgetF<i32> as Choice>::right::<i32, i32, i32>(forget_p());
                let rhs = <ForgetF<i32> as Profunctor>::dimap(
                    |r: Result<i32, i32>| -> Result<i32, i32> { flip_result(r) },
                    |r: Result<i32, i32>| -> Result<i32, i32> { flip_result(r) },
                    <ForgetF<i32> as Choice>::left::<i32, i32, i32>(forget_p()),
                );

                prop_assert_eq!(lhs(Ok(c)), rhs(Ok(c)));
                prop_assert_eq!(lhs(Err(a)), rhs(Err(a)));
            }

            /// Adding and removing an uninhabited `Result<A, Infallible>`
            /// branch recovers `p`.
            #[test]
            fn fnp_left_unit_coherence(a in any::<i32>()) {
                let expected = fnp_p()(a);
                let via = FnP::left::<i32, i32, core::convert::Infallible>(fnp_p());
                let recovered = match via(Ok(a)) {
                    Ok(b) => b,
                    Err(never) => match never {},
                };

                prop_assert_eq!(recovered, expected);
            }

            /// Adding and removing an uninhabited `Result<A, Infallible>`
            /// branch recovers `p`, read-only form.
            #[test]
            fn forget_left_unit_coherence(a in any::<i32>()) {
                let expected = forget_p()(a);
                let via =
                    <ForgetF<i32> as Choice>::left::<i32, i32, core::convert::Infallible>(forget_p());

                prop_assert_eq!(via(Ok(a)), expected);
            }

            /// `left(left(p))` agrees under sum reassociation.
            #[test]
            fn fnp_left_associativity(
                a in any::<i32>(),
                c1 in -100i32..100,
                c2 in -100i32..100,
                branch in 0u8..3,
            ) {
                let inner = FnP::left::<i32, i32, i32>(fnp_p());
                let nested = FnP::left::<Result<i32, i32>, Result<i32, i32>, i32>(inner);
                let flat = FnP::left::<i32, i32, Result<i32, i32>>(fnp_p());

                let x: Result<Result<i32, i32>, i32> = match branch {
                    0 => Ok(Ok(a)),
                    1 => Ok(Err(c1)),
                    _ => Err(c2),
                };

                prop_assert_eq!(flatten_sum(nested(x)), flat(flatten_sum(x)));
            }

            /// `left(left(p))` agrees under sum reassociation, read-only form.
            #[test]
            fn forget_left_associativity(
                a in any::<i32>(),
                c1 in -100i32..100,
                c2 in -100i32..100,
                branch in 0u8..3,
            ) {
                let inner = <ForgetF<i32> as Choice>::left::<i32, i32, i32>(forget_p());
                let nested =
                    <ForgetF<i32> as Choice>::left::<Result<i32, i32>, Result<i32, i32>, i32>(inner);
                let flat = <ForgetF<i32> as Choice>::left::<i32, i32, Result<i32, i32>>(forget_p());

                let x: Result<Result<i32, i32>, i32> = match branch {
                    0 => Ok(Ok(a)),
                    1 => Ok(Err(c1)),
                    _ => Err(c2),
                };

                prop_assert_eq!(nested(x), flat(flatten_sum(x)));
            }
        }
    }
}
