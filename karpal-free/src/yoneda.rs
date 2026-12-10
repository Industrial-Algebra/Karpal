// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#[cfg(feature = "std")]
use std::boxed::Box;

#[cfg(all(not(feature = "std"), feature = "alloc"))]
use alloc::boxed::Box;

use core::marker::PhantomData;

use karpal_core::functor::Functor;
use karpal_core::hkt::HKT;

/// Yoneda — the Yoneda lemma as a data type. `Yoneda<F, A, B>` holds a
/// value `F<B>` and a function `B -> A`. `fmap` composes functions without
/// touching `F`; `lower` applies `F::fmap` exactly once with the composed
/// function. Chaining N maps is N function compositions and ONE traversal.
///
/// # What the lemma says, and what this type is
///
/// The Yoneda lemma, in this direction, is `Nat(Hom(A, -), F) ≅ F(A)`: a
/// natural transformation from the hom-functor into `F` is one element of
/// `F(A)`.
///
/// This type is **not** that bijection. `Yoneda<F, A, B>` is a base-type-
/// indexed **fusion representation** — the pair `(F<B>, B -> A)` — the same
/// shape as [`crate::Coyoneda`]. It carries the lemma's name because lowering
/// composes the stored functions and calls `F::fmap` exactly once, which is
/// the fusion behaviour the lemma underwrites; it does not encode the
/// bijection itself.
///
/// `lift` does not use `F`'s functor structure: it stores the identity
/// function and never calls `F::fmap`. The `F: Functor` bound sits on the
/// `impl` block because the block's other method, `lower`, is the one place
/// `F::fmap` is invoked. It is a **capability restriction**, not an
/// additional guarantee: `Yoneda` and `Coyoneda` store the same
/// `(F<B>, B -> A)`, fuse identically, and lower with one `F::fmap`. The
/// bound buys only that `lower` needs no extra bound at the call site.
///
/// The type parameter `B` is the original ("base") type from `lift`.
/// After `N` calls to `fmap`, `B` stays the same — only `A` changes.
///
/// ```text
/// lift(fb: F<B>) → Yoneda<F, B, B>       // f = identity
/// .fmap(g: B→C)  → Yoneda<F, C, B>       // f = g
/// .fmap(h: C→D)  → Yoneda<F, D, B>       // f = h ∘ g
/// .lower()        → F<D>                 // one F::fmap(fb, h ∘ g)
/// ```
///
/// Note: `YonedaF` implements neither `HKT` nor `Functor`, and an `HKT`
/// marker **cannot be written** — with or without `T: 'static` on its `Of`.
/// See [`YonedaF`] for the two compiler errors and the mechanism.
pub struct Yoneda<F: HKT + Functor + 'static, A: 'static, B: 'static> {
    f: Box<dyn Fn(B) -> A>,
    fb: F::Of<B>,
    _marker: PhantomData<F>,
}

impl<F: HKT + Functor + 'static, A: 'static> Yoneda<F, A, A> {
    /// Lift a value `F<A>` into `Yoneda<F, A, A>`.
    ///
    /// The impl block carries `F: Functor` for [`Self::lower`]'s sake, not for
    /// this function's: `lift` stores the identity and never calls `F::fmap`.
    pub fn lift(fa: F::Of<A>) -> Self {
        Yoneda {
            f: Box::new(|a| a),
            fb: fa,
            _marker: PhantomData,
        }
    }
}

impl<F: HKT + Functor + 'static, A: 'static, B: 'static> Yoneda<F, A, B> {
    /// Lower back to `F<A>` by applying the accumulated transformations.
    ///
    /// This is the *only* place `F::fmap` is invoked, and it is invoked
    /// exactly once — regardless of how many `fmap`s were chained.
    pub fn lower(self) -> F::Of<A> {
        F::fmap(self.fb, self.f)
    }

    /// Map a function over this Yoneda. The function is composed onto the
    /// stored transform and applied when `lower()` is called; `F` is not
    /// touched, so chained maps fuse into a single traversal.
    pub fn fmap<C: 'static>(self, g: impl Fn(A) -> C + 'static) -> Yoneda<F, C, B> {
        let old_f = self.f;
        Yoneda {
            f: Box::new(move |b| g(old_f(b))),
            fb: self.fb,
            _marker: PhantomData,
        }
    }
}

/// Marker type for `Yoneda<F, _, _>`.
///
/// Note: `YonedaF` does not implement `HKT` or `Functor`, and an `HKT` marker
/// **cannot be written**, with or without `T: 'static` on its `Of`:
///
/// - `type Of<T> = Yoneda<F, T, B>` — E0310, *the parameter type `T` may not
///   live long enough*.
/// - `type Of<T: 'static> = Yoneda<F, T, B>` — E0276, *impl has stricter
///   requirements than trait*: `HKT::Of<T>` is unbounded, and an impl may not
///   strengthen a GAT's bounds (E0276 is what a *user* of this crate sees;
///   from inside the crate the same line reports E0310).
///
/// `Yoneda<F, A, B>` **declares** `A: 'static` on the type parameter itself.
/// That is a design choice, not something the trait object compels: it keeps a
/// lifetime parameter off the type, so the stored `Box<dyn Fn(B) -> A>` and
/// `F::Of<B>` need no lifetime argument. A marker that threads `T` through `A`
/// therefore promises more than the trait asks — and removing the struct's own
/// `A: 'static` is enough to let `type Of<T> = Yoneda<F, T, i32>` compile
/// (verified by the removal probe: delete only that bound, and the unbounded
/// marker builds).
///
/// This is not a GAT limitation: the five markers whose structs do not require
/// `'static` (`LanF`, `DayF`, `CoyonedaF`, `FreeF`, `CofreeF`) compile plainly
/// with an unbounded `type Of<T>`.
///
/// A `Functor` impl is also blocked, for a different reason:
/// `Functor::fmap` takes `impl Fn(A) -> B` with no `'static`, and the stored
/// closure needs it (E0310). Use `Yoneda::fmap` directly.
pub struct YonedaF<F: HKT + Functor + 'static>(PhantomData<F>);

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
        let result = Yoneda::<OptionF, i32, i32>::lift(Some(42)).lower();
        assert_eq!(result, Some(42));
    }

    #[test]
    fn lift_lower_roundtrip_vec() {
        let result = Yoneda::<VecF, i32, i32>::lift(vec![1, 2, 3]).lower();
        assert_eq!(result, vec![1, 2, 3]);
    }

    #[test]
    fn fmap_then_lower() {
        let result = Yoneda::<OptionF, i32, i32>::lift(Some(2))
            .fmap(|x| x * 3)
            .lower();
        assert_eq!(result, Some(6));
    }

    #[test]
    fn multiple_fmaps() {
        let result = Yoneda::<OptionF, i32, i32>::lift(Some(1))
            .fmap(|x| x + 1)
            .fmap(|x| x * 10)
            .fmap(|x| x + 5)
            .lower();
        assert_eq!(result, Some(25)); // (1+1)*10+5
    }

    #[test]
    fn fmap_none() {
        let result = Yoneda::<OptionF, i32, i32>::lift(None::<i32>)
            .fmap(|x: i32| x * 2)
            .lower();
        assert_eq!(result, None);
    }

    #[test]
    fn fmap_type_change() {
        let result = Yoneda::<OptionF, i32, i32>::lift(Some(42))
            .fmap(|x| format!("val={}", x))
            .lower();
        assert_eq!(result, Some("val=42".to_string()));
    }
}

#[cfg(test)]
mod law_tests {
    use super::*;
    use crate::test_support::{option_views, result_views, vec_views};
    use karpal_core::hkt::{OptionF, ResultF, VecF};
    use proptest::prelude::*;
    // `thread_local!` and the counter it guards are `std`-only; the three
    // map-fusion tests that use them are gated below.
    #[cfg(feature = "std")]
    use std::cell::Cell;

    // ---- Counting functor: proves map fusion by counting `F::fmap` calls ----

    #[cfg(feature = "std")]
    thread_local! {
        static FMAP_COUNT: Cell<usize> = const { Cell::new(0) };
    }

    /// Test-local functor whose `fmap` increments a thread-local counter.
    #[cfg(feature = "std")]
    struct Counting;

    #[cfg(feature = "std")]
    impl HKT for Counting {
        type Of<T> = Vec<T>;
    }

    #[cfg(feature = "std")]
    impl Functor for Counting {
        fn fmap<A, B>(fa: Vec<A>, f: impl Fn(A) -> B) -> Vec<B> {
            FMAP_COUNT.with(|c| c.set(c.get() + 1));
            fa.into_iter().map(f).collect()
        }
    }

    #[cfg(feature = "std")]
    fn take_fmap_count() -> usize {
        FMAP_COUNT.with(|c| c.replace(0))
    }

    proptest! {
        // (pre-existing law tests, retyped for the extra `B` parameter only)
        #[test]
        fn yoneda_identity(x in any::<Option<i32>>()) {
            let result = Yoneda::<OptionF, i32, i32>::lift(x).fmap(|a: i32| a).lower();
            prop_assert_eq!(result, x);
        }

        #[test]
        fn yoneda_composition(x in any::<Option<i32>>()) {
            let f = |a: i32| a.wrapping_add(1);
            let g = |a: i32| a.wrapping_mul(2);

            let left = Yoneda::<OptionF, i32, i32>::lift(x).fmap(move |a: i32| g(f(a))).lower();
            let right = Yoneda::<OptionF, i32, i32>::lift(x).fmap(f).fmap(g).lower();
            prop_assert_eq!(left, right);
        }

        // Yoneda lemma, one direction: lower(lift(fa)) == fa
        #[test]
        fn lift_lower_roundtrip_option(x in any::<Option<i32>>()) {
            prop_assert_eq!(Yoneda::<OptionF, i32, i32>::lift(x).lower(), x);
        }

        #[test]
        fn lift_lower_roundtrip_vec(x in prop::collection::vec(any::<i32>(), 0..5)) {
            prop_assert_eq!(Yoneda::<VecF, i32, i32>::lift(x.clone()).lower(), x);
        }

        #[test]
        fn lift_lower_roundtrip_result(x in any::<Result<i32, i32>>()) {
            prop_assert_eq!(Yoneda::<ResultF<i32>, i32, i32>::lift(x).lower(), x);
        }

        // Naturality of lowering: lower(fmap(y, h)) == F::fmap(lower(y), h)
        #[test]
        fn lower_naturality_option(x in any::<Option<i32>>(), y in any::<i32>()) {
            let h = move |a: i32| a.wrapping_mul(3).wrapping_add(y);
            let left = Yoneda::<OptionF, i32, i32>::lift(x).fmap(h).lower();
            let right = OptionF::fmap(Yoneda::<OptionF, i32, i32>::lift(x).lower(), h);
            prop_assert_eq!(left, right);
        }

        #[test]
        fn lower_naturality_vec(x in prop::collection::vec(any::<i32>(), 0..5), y in any::<i32>()) {
            let h = move |a: i32| a.wrapping_mul(3).wrapping_add(y);
            let left = Yoneda::<VecF, i32, i32>::lift(x.clone()).fmap(h).lower();
            let right = VecF::fmap(Yoneda::<VecF, i32, i32>::lift(x).lower(), h);
            prop_assert_eq!(left, right);
        }

        #[test]
        fn lower_naturality_result(x in any::<Result<i32, i32>>(), y in any::<i32>()) {
            let h = move |a: i32| a.wrapping_mul(3).wrapping_add(y);
            let left = Yoneda::<ResultF<i32>, i32, i32>::lift(x).fmap(h).lower();
            let right = ResultF::<i32>::fmap(Yoneda::<ResultF<i32>, i32, i32>::lift(x).lower(), h);
            prop_assert_eq!(left, right);
        }

        // Fusion: three chained maps are ONE traversal of `F`, not three.
        #[cfg(feature = "std")]
        #[test]
        fn three_chained_maps_fuse_into_one_traversal(
            a in prop::collection::vec(any::<i32>(), 0..5),
            b in any::<i32>(),
            c in any::<i32>(),
        ) {
            take_fmap_count();
            let lowered = Yoneda::<Counting, i32, i32>::lift(a.clone())
                .fmap(move |x| x.wrapping_add(b))
                .fmap(|x| x.wrapping_mul(10))
                .fmap(move |x| x.wrapping_sub(c))
                .lower();
            let expected: Vec<i32> = a
                .into_iter()
                .map(|x| x.wrapping_add(b))
                .map(|x| x.wrapping_mul(10))
                .map(|x| x.wrapping_sub(c))
                .collect();
            prop_assert_eq!(&lowered, &expected);
            prop_assert_eq!(
                take_fmap_count(),
                1,
                "three chained fmaps must fuse into exactly ONE F::fmap"
            );
        }
    }

    #[cfg(feature = "std")]
    #[test]
    fn no_maps_is_one_traversal() {
        take_fmap_count();
        let lowered = Yoneda::<Counting, i32, i32>::lift(vec![1, 2, 3]).lower();
        assert_eq!(lowered, vec![1, 2, 3]);
        assert_eq!(take_fmap_count(), 1);
    }

    // ---- The defining law, quantified over the interpreter -----------------
    //
    // Raw equality is one observation. A law that holds for one interpreter and
    // fails for another was never established, so each instance below re-checks
    // the roundtrip and the naturality equation through *two* post-lowering
    // natural transformations (`OptionToVec`/`VecToFirst`, `VecToFirst`/
    // `VecReverse`, `ResultToOption`/`ResultToNothing`).
    proptest! {
        #[test]
        fn defining_law_under_option_interpreters(
            fa in any::<Option<i32>>(),
            y in any::<i32>(),
        ) {
            let h = move |a: i32| a.wrapping_mul(3).wrapping_add(y);
            prop_assert_eq!(
                option_views(Yoneda::<OptionF, i32, i32>::lift(fa).lower()),
                option_views(fa),
                "roundtrip must survive both interpreters"
            );
            let lowered_mapped = Yoneda::<OptionF, i32, i32>::lift(fa).fmap(h).lower();
            let mapped_lowered = OptionF::fmap(fa, h);
            prop_assert_eq!(
                option_views(lowered_mapped),
                option_views(mapped_lowered),
                "lowering must be natural under both interpreters"
            );
        }

        #[test]
        fn defining_law_under_vec_interpreters(
            fa in prop::collection::vec(any::<i32>(), 0..5),
            y in any::<i32>(),
        ) {
            let h = move |a: i32| a.wrapping_mul(3).wrapping_add(y);
            prop_assert_eq!(
                vec_views(Yoneda::<VecF, i32, i32>::lift(fa.clone()).lower()),
                vec_views(fa.clone()),
            );
            let lowered_mapped = Yoneda::<VecF, i32, i32>::lift(fa.clone()).fmap(h).lower();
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
                result_views(Yoneda::<ResultF<i32>, i32, i32>::lift(fa).lower()),
                result_views(fa),
            );
            let lowered_mapped = Yoneda::<ResultF<i32>, i32, i32>::lift(fa).fmap(h).lower();
            let mapped_lowered = ResultF::<i32>::fmap(fa, h);
            prop_assert_eq!(result_views(lowered_mapped), result_views(mapped_lowered));
        }
    }

    #[cfg(feature = "std")]
    #[test]
    fn five_chained_maps_fuse_into_one_traversal() {
        take_fmap_count();
        let lowered = Yoneda::<Counting, i32, i32>::lift(vec![1, 2, 3])
            .fmap(|x| x + 1)
            .fmap(|x| x * 2)
            .fmap(|x| x + 3)
            .fmap(|x| x * 4)
            .fmap(|x| x + 5)
            .lower();
        assert_eq!(lowered, vec![33, 41, 49]);
        assert_eq!(take_fmap_count(), 1);
    }
}
