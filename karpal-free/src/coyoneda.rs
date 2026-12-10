// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#[cfg(feature = "std")]
use std::boxed::Box;

#[cfg(all(not(feature = "std"), feature = "alloc"))]
use alloc::boxed::Box;

use core::marker::PhantomData;

use karpal_core::functor::Functor;
use karpal_core::hkt::HKT;

/// Coyoneda — the free functor.
///
/// `Coyoneda<F, A, B>` stores a value `F::Of<B>` together with a function
/// `B → A`. The `fmap` operation composes functions without touching `F`;
/// only `lower()` applies `F::fmap` once at the end.
///
/// The type parameter `B` is the original ("base") type from `lift`.
/// After `N` calls to `fmap`, `B` stays the same — only `A` changes.
///
/// ```text
/// lift(fb: F<B>) → Coyoneda<F, B, B>     // f = identity
/// .fmap(g: B→C)  → Coyoneda<F, C, B>     // f = g
/// .fmap(h: C→D)  → Coyoneda<F, D, B>     // f = h ∘ g
/// .lower()        → F<D>                  // one F::fmap(fb, h ∘ g)
/// ```
pub struct Coyoneda<F: HKT, A, B> {
    f: Box<dyn Fn(B) -> A>,
    fb: F::Of<B>,
    _marker: PhantomData<F>,
}

impl<F: HKT, A: 'static> Coyoneda<F, A, A> {
    /// Lift a value `F<A>` into `Coyoneda<F, A, A>`.
    ///
    /// No `Functor` bound required.
    pub fn lift(fa: F::Of<A>) -> Self {
        Coyoneda {
            f: Box::new(|a| a),
            fb: fa,
            _marker: PhantomData,
        }
    }
}

impl<F: HKT, A: 'static, B: 'static> Coyoneda<F, A, B> {
    /// Map a function over this Coyoneda. No `Functor` bound required —
    /// the function is composed with the stored transform and applied
    /// when `lower()` is called.
    pub fn fmap<C: 'static>(self, g: impl Fn(A) -> C + 'static) -> Coyoneda<F, C, B> {
        let old_f = self.f;
        Coyoneda {
            f: Box::new(move |b| g(old_f(b))),
            fb: self.fb,
            _marker: PhantomData,
        }
    }

    /// Apply the stored function via `F::fmap`, producing `F<A>`.
    /// This is the only operation that requires `F: Functor`.
    pub fn lower(self) -> F::Of<A>
    where
        F: Functor,
    {
        F::fmap(self.fb, self.f)
    }
}

/// Marker type for `Coyoneda<F, _, B>`.
///
/// Note: `CoyonedaF` does not implement `HKT` or `Functor` — a design
/// choice, not a limitation: a marker threading the fixed `B` through
/// `type Of<T> = Coyoneda<F, T, B>` compiles. `Functor` is blocked by the
/// stored `Box<dyn Fn(B) -> A>`, which carries no lifetime bound and therefore
/// requires `A: 'static` — while `Functor::fmap<A, B>` is generic over
/// unbounded `A`, `B` (E0310 on both). Use `Coyoneda::fmap` directly.
pub struct CoyonedaF<F: HKT>(PhantomData<F>);

#[cfg(test)]
mod tests {
    use super::*;
    use karpal_core::hkt::{OptionF, VecF};

    #[cfg(all(not(feature = "std"), feature = "alloc"))]
    use alloc::format;
    #[cfg(all(not(feature = "std"), feature = "alloc"))]
    use alloc::string::ToString;
    #[cfg(all(not(feature = "std"), feature = "alloc"))]
    use alloc::vec;

    #[test]
    fn lift_lower_roundtrip_option() {
        let result = Coyoneda::<OptionF, _, _>::lift(Some(42)).lower();
        assert_eq!(result, Some(42));
    }

    #[test]
    fn lift_lower_roundtrip_vec() {
        let result = Coyoneda::<VecF, _, _>::lift(vec![1, 2, 3]).lower();
        assert_eq!(result, vec![1, 2, 3]);
    }

    #[test]
    fn fmap_then_lower() {
        let result = Coyoneda::<OptionF, _, _>::lift(Some(2))
            .fmap(|x| x * 3)
            .lower();
        assert_eq!(result, Some(6));
    }

    #[test]
    fn multiple_fmaps() {
        let result = Coyoneda::<OptionF, _, _>::lift(Some(1))
            .fmap(|x| x + 1)
            .fmap(|x| x * 10)
            .fmap(|x| x + 5)
            .lower();
        assert_eq!(result, Some(25)); // (1+1)*10+5
    }

    #[test]
    fn fmap_none() {
        let result = Coyoneda::<OptionF, _, _>::lift(None::<i32>)
            .fmap(|x| x * 2)
            .lower();
        assert_eq!(result, None);
    }

    #[test]
    fn fmap_without_functor_bound() {
        // fmap works without F: Functor
        let co = Coyoneda::<OptionF, _, _>::lift(Some(10));
        let co2 = co.fmap(|x| x + 5);
        let co3 = co2.fmap(|x| format!("value: {}", x));
        // Only lower() requires Functor
        let result = co3.lower();
        assert_eq!(result, Some("value: 15".to_string()));
    }

    #[test]
    fn fmap_changes_type() {
        let result = Coyoneda::<OptionF, _, _>::lift(Some(42))
            .fmap(|x: i32| x.to_string())
            .lower();
        assert_eq!(result, Some("42".to_string()));
    }
}

#[cfg(test)]
mod law_tests {
    use super::*;
    use crate::test_support::{option_views, result_views, vec_views};
    use karpal_core::hkt::{OptionF, ResultF, VecF};
    use proptest::prelude::*;

    // NOTE on the plan's third equation (`Coyoneda::lift(fa).lower_with(nt)
    // == nt(fa)`): this API has no `lower` that takes a natural transformation
    // — `lower` is `F::fmap(fb, f)`, parameterised by `F` alone. The equation is
    // therefore *observed* rather than called: each case below checks the
    // roundtrip and the naturality equation through two post-lowering
    // interpreters, which is `lift(fa).lower()` followed by each `nt`.

    proptest! {
        #[test]
        fn coyoneda_identity(x in any::<Option<i32>>()) {
            let result = Coyoneda::<OptionF, _, _>::lift(x).fmap(|a| a).lower();
            prop_assert_eq!(result, x);
        }

        #[test]
        fn coyoneda_composition(x in any::<Option<i32>>()) {
            let f = |a: i32| a.wrapping_add(1);
            let g = |a: i32| a.wrapping_mul(2);

            let left = Coyoneda::<OptionF, _, _>::lift(x).fmap(move |a| g(f(a))).lower();
            let right = Coyoneda::<OptionF, _, _>::lift(x).fmap(f).fmap(g).lower();
            prop_assert_eq!(left, right);
        }

        // The defining law, quantified over the interpreter: roundtrip
        // (`lift(fa).lower() == fa`) and naturality
        // (`fmap(y, h).lower() == F::fmap(y.lower(), h)`), each observed through
        // two natural transformations of the lowered functor.
        #[test]
        fn defining_law_under_option_interpreters(
            fa in any::<Option<i32>>(),
            y in any::<i32>(),
        ) {
            let h = move |a: i32| a.wrapping_mul(3).wrapping_add(y);
            prop_assert_eq!(
                option_views(Coyoneda::<OptionF, i32, i32>::lift(fa).lower()),
                option_views(fa),
            );
            let lowered_mapped = Coyoneda::<OptionF, i32, i32>::lift(fa).fmap(h).lower();
            let mapped_lowered = OptionF::fmap(fa, h);
            prop_assert_eq!(option_views(lowered_mapped), option_views(mapped_lowered));
        }

        #[test]
        fn defining_law_under_vec_interpreters(
            fa in prop::collection::vec(any::<i32>(), 0..5),
            y in any::<i32>(),
        ) {
            let h = move |a: i32| a.wrapping_mul(3).wrapping_add(y);
            prop_assert_eq!(
                vec_views(Coyoneda::<VecF, i32, i32>::lift(fa.clone()).lower()),
                vec_views(fa.clone()),
            );
            let lowered_mapped = Coyoneda::<VecF, i32, i32>::lift(fa.clone()).fmap(h).lower();
            let mapped_lowered = VecF::fmap(fa, h);
            prop_assert_eq!(vec_views(lowered_mapped), vec_views(mapped_lowered));
        }

        #[test]
        fn defining_law_under_result_interpreters(
            fa in any::<Result<i32, i32>>(),
            y in any::<i32>(),
        ) {
            let h = move |a: i32| a.wrapping_mul(3).wrapping_add(y);
            prop_assert_eq!(
                result_views(Coyoneda::<ResultF<i32>, i32, i32>::lift(fa).lower()),
                result_views(fa),
            );
            let lowered_mapped = Coyoneda::<ResultF<i32>, i32, i32>::lift(fa).fmap(h).lower();
            let mapped_lowered = ResultF::<i32>::fmap(fa, h);
            prop_assert_eq!(result_views(lowered_mapped), result_views(mapped_lowered));
        }
    }
}
