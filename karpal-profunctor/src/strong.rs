// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! [`Strong`]: profunctors that act on a product focus.

use crate::profunctor::Profunctor;

/// A `Strong` profunctor can lift a `P<A, B>` into `P<(A, C), (B, C)>`.
///
/// This is the key ingredient for profunctor-encoded lenses.
///
/// # Laws
///
/// `p` is a value of `Self::P<A, B>`; `id` is the identity function;
/// equality of boxed functions is pointwise equality; all functions are pure
/// and total.
///
/// - **Naturality in the focus:** for `f: A' -> A` and `g: B -> B'`,
///   `first(dimap(f, g, p)) == dimap(|(a', c)| (f(a'), c), |(b, c)| (g(b), c), first(p))`.
///   (`first` commutes with mapping the focused component.)
/// - **The untouched context is untouched:** for any `h: C -> C'`,
///   `|(a, c)| first(p)(a, h(c))` equals `|(a, c)| (|(b, _)| (b, h(c))) ∘ first(p)` —
///   mapping `C` before or after `first(p)` gives the same function.
/// - **`second` via `first`:** `second(p) == dimap(|(c, a)| (a, c), |(b, c)| (c, b), first(p))`.
/// - **Unit coherence:** adding and removing a `()` context recovers `p`:
///   `|(a, ())| first(p)(a, ())` composed with `|a| (a, ())` is `p`.
/// - **Associativity coherence:** nesting `first(first(p))` and `first(p)` on
///   reassociated tuples `((A, C1), C2)` vs `(A, (C1, C2))` agree after reassociation.
pub trait Strong: Profunctor {
    /// Lift `pab` to act on the first component of a product, passing the
    /// second component through untouched.
    fn first<A, B, C>(pab: Self::P<A, B>) -> Self::P<(A, C), (B, C)>
    where
        A: 'static,
        B: 'static,
        C: 'static;

    /// Lift `pab` to act on the second component of a product, passing the
    /// first component through untouched.
    fn second<A, B, C>(pab: Self::P<A, B>) -> Self::P<(C, A), (C, B)>
    where
        A: 'static,
        B: 'static,
        C: 'static;
}

#[cfg(all(test, feature = "alloc"))]
mod law_tests {
    use super::*;
    use crate::fn_profunctor::FnP;
    use crate::forget::ForgetF;
    use crate::profunctor::Profunctor;
    use alloc::boxed::Box;
    use proptest::prelude::*;

    fn fnp_p() -> Box<dyn Fn(i32) -> i32> {
        Box::new(|x| x.wrapping_sub(11))
    }

    fn forget_p() -> Box<dyn Fn(i32) -> i32> {
        Box::new(|x| x.wrapping_mul(5))
    }

    proptest! {
        /// `first` commutes with mapping the focused component.
        #[test]
        fn fnp_first_naturality(a in any::<i32>(), c in -100i32..100) {
            let f = |x: i32| x.wrapping_add(7);
            let g = |x: i32| x.wrapping_mul(3);

            let lhs = FnP::first::<i32, i32, i32>(FnP::dimap(f, g, fnp_p()));
            let rhs = FnP::dimap(
                move |(a, c): (i32, i32)| (f(a), c),
                move |(b, c): (i32, i32)| (g(b), c),
                FnP::first::<i32, i32, i32>(fnp_p()),
            );

            prop_assert_eq!(lhs((a, c)), rhs((a, c)));
        }

        /// `first` commutes with mapping the focused component.
        ///
        /// `ForgetF` forgets the covariant side, so the `g`-mapping is
        /// unobservable and the comparison is on the contravariant mapping.
        #[test]
        fn forget_first_naturality(a in any::<i32>(), c in -100i32..100) {
            let f = |x: i32| x.wrapping_add(7);
            let g = |x: i32| x.wrapping_mul(3);

            let lhs = <ForgetF<i32> as Strong>::first::<i32, i32, i32>(
                <ForgetF<i32> as Profunctor>::dimap(f, g, forget_p()),
            );
            let rhs = <ForgetF<i32> as Profunctor>::dimap(
                move |(a, c): (i32, i32)| (f(a), c),
                move |b: i32| g(b),
                <ForgetF<i32> as Strong>::first::<i32, i32, i32>(forget_p()),
            );

            prop_assert_eq!(lhs((a, c)), rhs((a, c)));
        }

        /// Mapping `C` before or after `first(p)` gives the same function.
        #[test]
        fn fnp_first_untouched_context(a in any::<i32>(), c in -100i32..100) {
            let h = |x: i32| x.wrapping_add(1);
            let before = FnP::first::<i32, i32, i32>(fnp_p());
            let after = FnP::first::<i32, i32, i32>(fnp_p());

            let lhs = before((a, h(c)));
            let (b, _) = after((a, c));

            prop_assert_eq!(lhs, (b, h(c)));
        }

        /// A read-only profunctor discards the untouched context, so the law
        /// reduces to: the summary does not depend on it.
        #[test]
        fn forget_first_untouched_context(a in any::<i32>(), c in -100i32..100) {
            let h = |x: i32| x.wrapping_add(1);
            let before = <ForgetF<i32> as Strong>::first::<i32, i32, i32>(forget_p());
            let after = <ForgetF<i32> as Strong>::first::<i32, i32, i32>(forget_p());

            prop_assert_eq!(before((a, h(c))), after((a, c)));
        }

        /// `second` via `first`.
        #[test]
        fn fnp_second_via_first(a in any::<i32>(), c in -100i32..100) {
            let lhs = FnP::second::<i32, i32, i32>(fnp_p());
            let rhs = FnP::dimap(
                |(c, a): (i32, i32)| (a, c),
                |(b, c): (i32, i32)| (c, b),
                FnP::first::<i32, i32, i32>(fnp_p()),
            );

            prop_assert_eq!(lhs((c, a)), rhs((c, a)));
        }

        /// `second` via `first`, read-only form (the covariant side is
        /// discarded by `ForgetF`).
        #[test]
        fn forget_second_via_first(a in any::<i32>(), c in -100i32..100) {
            let lhs = <ForgetF<i32> as Strong>::second::<i32, i32, i32>(forget_p());
            let rhs = <ForgetF<i32> as Profunctor>::dimap(
                |(c, a): (i32, i32)| (a, c),
                |b: i32| b,
                <ForgetF<i32> as Strong>::first::<i32, i32, i32>(forget_p()),
            );

            prop_assert_eq!(lhs((c, a)), rhs((c, a)));
        }

        /// Adding and removing a `()` context recovers `p`.
        #[test]
        fn fnp_first_unit_coherence(a in any::<i32>()) {
            let expected = fnp_p()(a);
            let via = FnP::first::<i32, i32, ()>(fnp_p());
            let (b, ()) = via((a, ()));

            prop_assert_eq!(b, expected);
        }

        /// Adding and removing a `()` context recovers `p`, read-only form.
        #[test]
        fn forget_first_unit_coherence(a in any::<i32>()) {
            let expected = forget_p()(a);
            let via = <ForgetF<i32> as Strong>::first::<i32, i32, ()>(forget_p());

            prop_assert_eq!(via((a, ())), expected);
        }

        /// `first(first(p))` and `first(p)` agree under tuple reassociation.
        #[test]
        fn fnp_first_associativity(
            a in any::<i32>(),
            c1 in -100i32..100,
            c2 in -100i32..100,
        ) {
            let inner = FnP::first::<i32, i32, i32>(fnp_p());
            let nested = FnP::first::<(i32, i32), (i32, i32), i32>(inner);
            let flat = FnP::first::<i32, i32, (i32, i32)>(fnp_p());

            let lhs = nested(((a, c1), c2));
            let (b, (c1_out, c2_out)) = flat((a, (c1, c2)));

            prop_assert_eq!(lhs, ((b, c1_out), c2_out));
        }

        /// `first(first(p))` and `first(p)` agree under tuple reassociation,
        /// read-only form.
        #[test]
        fn forget_first_associativity(
            a in any::<i32>(),
            c1 in -100i32..100,
            c2 in -100i32..100,
        ) {
            let inner = <ForgetF<i32> as Strong>::first::<i32, i32, i32>(forget_p());
            let nested = <ForgetF<i32> as Strong>::first::<(i32, i32), (i32, i32), i32>(inner);
            let flat = <ForgetF<i32> as Strong>::first::<i32, i32, (i32, i32)>(forget_p());

            prop_assert_eq!(nested(((a, c1), c2)), flat((a, (c1, c2))));
        }
    }
}
