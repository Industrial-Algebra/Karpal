// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#[cfg(feature = "std")]
use std::{boxed::Box, rc::Rc};

#[cfg(all(not(feature = "std"), feature = "alloc"))]
use alloc::{boxed::Box, rc::Rc};

use core::marker::PhantomData;

use karpal_core::hkt::HKT;

/// Dyn-safe trait for the existential encoding of Density.
///
/// Hides the state type `S` in `∃S. (W S → A, W S)`.
///
/// Both methods are non-generic and mention no *nested* value type, which is
/// what keeps `duplicate`/`extend` from needing an infinite tower of
/// monomorphizations (`Density W (Density W (Density W ...))`).
#[allow(clippy::type_complexity)]
trait DensityDyn<W: HKT + 'static, A: 'static> {
    /// Extract the value by applying the stored function to the source.
    fn extract_dyn(&self) -> A;

    /// A rebuild closure for this position: every call yields a fresh
    /// `Density<W, A>` at the *same* existential source.
    ///
    /// This is what makes `duplicate`/`extend` possible without a
    /// `W: Comonad` bound and without cloning `W::Of<S>` (which is
    /// unreachable: `S` is existential).
    fn rebuild_dyn(&self) -> Rc<dyn Fn() -> Density<W, A>>;
}

/// Concrete cell: stores `extract_fn: &W::Of<S> → A` and `source: W::Of<S>`.
///
/// Both live behind `Rc` so a rebuilt cell can share them — the existential
/// `W::Of<S>` is never cloned.
#[allow(clippy::type_complexity)]
struct DensityCell<W: HKT + 'static, A: 'static, S: 'static> {
    extract_fn: Rc<dyn Fn(&W::Of<S>) -> A>,
    source: Rc<W::Of<S>>,
    _marker: PhantomData<W>,
}

impl<W: HKT + 'static, A: 'static, S: 'static> DensityDyn<W, A> for DensityCell<W, A, S> {
    fn extract_dyn(&self) -> A {
        (self.extract_fn)(&self.source)
    }

    fn rebuild_dyn(&self) -> Rc<dyn Fn() -> Density<W, A>> {
        let f = Rc::clone(&self.extract_fn);
        let source = Rc::clone(&self.source);
        Rc::new(move || Density {
            inner: Box::new(DensityCell {
                extract_fn: Rc::clone(&f),
                source: Rc::clone(&source),
                _marker: PhantomData,
            }),
        })
    }
}

/// Map wrapper: composes a function on top of extract.
struct DensityMap<W: HKT + 'static, Src: 'static, A: 'static> {
    inner: Box<dyn DensityDyn<W, Src>>,
    transform: Rc<dyn Fn(Src) -> A>,
}

impl<W: HKT + 'static, Src: 'static, A: 'static> DensityDyn<W, A> for DensityMap<W, Src, A> {
    fn extract_dyn(&self) -> A {
        (self.transform)(self.inner.extract_dyn())
    }

    fn rebuild_dyn(&self) -> Rc<dyn Fn() -> Density<W, A>> {
        let inner = self.inner.rebuild_dyn();
        let t = Rc::clone(&self.transform);
        Rc::new(move || {
            let t = Rc::clone(&t);
            (inner)().fmap(move |s| t(s))
        })
    }
}

/// Duplicate node: `extract` yields a `Density` at the shared source.
///
/// `duplicate (Density ws f) = Density ws (\_ -> Density ws f)` — the node
/// holds only the *rebuild* closure, so its own type never nests.
#[allow(clippy::type_complexity)]
struct DupNode<W: HKT + 'static, A: 'static> {
    rebuild: Rc<dyn Fn() -> Density<W, A>>,
}

impl<W: HKT + 'static, A: 'static> DensityDyn<W, Density<W, A>> for DupNode<W, A> {
    fn extract_dyn(&self) -> Density<W, A> {
        (self.rebuild)()
    }

    fn rebuild_dyn(&self) -> Rc<dyn Fn() -> Density<W, Density<W, A>>> {
        let rebuild = Rc::clone(&self.rebuild);
        Rc::new(move || {
            let rebuild = Rc::clone(&rebuild);
            Density {
                inner: Box::new(DupNode { rebuild }),
            }
        })
    }
}

/// Extend node: `extract` is `k` applied to the density at this position.
///
/// This is the coend-level `extend`: it rebuilds the inner `Density` at the
/// same source and hands it to `k`. `W` need not be a comonad.
#[allow(clippy::type_complexity)]
struct ExtendNode<W: HKT + 'static, A: 'static, B: 'static> {
    rebuild: Rc<dyn Fn() -> Density<W, A>>,
    k: Rc<dyn Fn(&Density<W, A>) -> B>,
}

impl<W: HKT + 'static, A: 'static, B: 'static> DensityDyn<W, B> for ExtendNode<W, A, B> {
    fn extract_dyn(&self) -> B {
        (self.k)(&(self.rebuild)())
    }

    fn rebuild_dyn(&self) -> Rc<dyn Fn() -> Density<W, B>> {
        let rebuild = Rc::clone(&self.rebuild);
        let k = Rc::clone(&self.k);
        Rc::new(move || {
            let rebuild = Rc::clone(&rebuild);
            let k = Rc::clone(&k);
            Density {
                inner: Box::new(ExtendNode { rebuild, k }),
            }
        })
    }
}

/// Density Comonad — the CPS dual of Codensity.
///
/// `Density<W, A> ≅ ∃S. (W S → A, W S)`
///
/// This is the left Kan extension of `W` along itself (`Lan W W A`),
/// specialised into a concrete type with existential state.
///
/// # Key properties
///
/// - **`extract`**: Requires no bounds on `W` — just applies the stored function.
/// - **`fmap`**: Composes onto the extract function, no bounds on `W`.
/// - **`duplicate` / `extend`**: No bounds on `W` either. `Lan W W` is a
///   comonad for *any* functor `W` — its `duplicate` rebuilds the same
///   position, it never calls `W`'s own `extend`. A `W: Comonad` bound would
///   be strictly stronger than the mathematics requires.
///
/// # What the comonad laws pin here
///
/// `extract` is the **only** public observation: it applies the one stored
/// function to the one stored source. `fmap`, `duplicate` and `extend` all
/// return another `Density` whose `extract` bottoms out in that same
/// application, and no public method returns a `W::Of<S>` — the source is
/// reachable only through the caller's own extraction function. A mutant that
/// preserves `extract` is therefore invisible through the public API:
/// `Density::<VecF, i32>::lift(vec![2, 2, 2], |v| v.iter().product())` and
/// `Density::<VecF, i32>::lift(vec![8], |v| v.iter().product())` both extract
/// `8`, and nothing distinguishes them.
///
/// What the laws **do** pin, and what is publicly observable, is that
/// `extend` calls its function exactly once per observation —
/// `extend_calls_k_exactly_once_per_extract` fails for an `extend` that calls
/// it twice, which no value-level property can catch. The "rebuild at the same
/// source" invariant is a design property, not separately observable:
/// `duplicate_then_extract_twice_yields_the_extracted_value` is a regression
/// check for it, not a witness (its single observation is the product, which
/// cannot tell `[2, 2, 2]` from `[8]`). The internals are pinned only as far
/// as `extract` can see; the laws themselves are checked by the `law_tests`
/// properties.
///
/// Note: `DensityF` does not implement `HKT` or `Comonad` — a design choice.
/// An `HKT` marker cannot be written, with or without `T: 'static` on its `Of`
/// (see [`DensityF`]). Use inherent methods instead.
pub struct Density<W: HKT + 'static, A: 'static> {
    inner: Box<dyn DensityDyn<W, A>>,
}

impl<W: HKT + 'static, A: 'static> Density<W, A> {
    /// Construct a Density from a source value and an extract function.
    pub fn lift<S: 'static>(source: W::Of<S>, f: impl Fn(&W::Of<S>) -> A + 'static) -> Self
    where
        W::Of<S>: 'static,
    {
        Density {
            inner: Box::new(DensityCell {
                extract_fn: Rc::new(f),
                source: Rc::new(source),
                _marker: PhantomData,
            }),
        }
    }

    /// Extract the value. No bounds on `W` required.
    pub fn extract(&self) -> A {
        self.inner.extract_dyn()
    }

    /// Map a function over the result. No bounds on `W` required.
    pub fn fmap<B: 'static>(self, f: impl Fn(A) -> B + 'static) -> Density<W, B> {
        Density {
            inner: Box::new(DensityMap {
                inner: self.inner,
                transform: Rc::new(f),
            }),
        }
    }

    /// Duplicate: a `Density` whose `extract` is this one.
    ///
    /// `d.duplicate().extract().extract() == d.extract()`.
    pub fn duplicate(self) -> Density<W, Density<W, A>> {
        let rebuild = self.inner.rebuild_dyn();
        Density {
            inner: Box::new(DupNode { rebuild }),
        }
    }

    /// Extend: build a new `Density` from this one, where the value at the
    /// (single) position is `k` applied to this whole `Density`.
    ///
    /// `extend(d, k).extract() == k(&d)` (counit) and
    /// `extend(extend(d, f), g) == extend(d, |d'| g(extend(d', f)))`
    /// (associativity).
    ///
    /// No `W: Comonad` bound: `Density W` is a comonad for any functor `W`,
    /// because its structure comes from the coend over `W` — `extend` only
    /// needs to rebuild the same position, never `W::extend`.
    pub fn extend<B: 'static>(self, k: impl Fn(&Density<W, A>) -> B + 'static) -> Density<W, B> {
        let rebuild = self.inner.rebuild_dyn();
        Density {
            inner: Box::new(ExtendNode {
                rebuild,
                k: Rc::new(k),
            }),
        }
    }
}

/// Marker type for `Density<W, _>`.
///
/// Note: `DensityF` does not implement `HKT` or `Comonad` — a design choice.
/// An `HKT` marker cannot be written, with or without `T: 'static` on its
/// `Of`:
///
/// - `type Of<T> = Density<W, T>` — E0310, *the parameter type `T` may not
///   live long enough*.
/// - `type Of<T: 'static> = Density<W, T>` — E0276, *impl has stricter
///   requirements than trait*: `HKT::Of<T>` is unbounded, and an impl may not
///   strengthen a GAT's bounds (E0276 is what a *user* of this crate sees;
///   from inside the crate the same line reports E0310).
///
/// `Density<W, A>` **declares** `A: 'static` (and `W: 'static`) on the type
/// parameter itself. That is a design choice, not something the stored object
/// compels: it keeps a lifetime parameter off the type. The stored object is a
/// `dyn DensityDyn<W, A>`, not a boxed `Fn` — the `Rc<dyn Fn>` inside the cells
/// is a separate detail. A marker that threads `T` through `A` therefore
/// promises more than the trait asks. This is not a different kind of failure
/// from the other five bounded markers in this crate, and the five markers
/// whose structs do not require `'static` (`LanF`, `DayF`, `CoyonedaF`,
/// `FreeF`, `CofreeF`) compile plainly. Use `Density::extract`,
/// `Density::fmap`, `Density::duplicate` and `Density::extend` directly.
pub struct DensityF<W: HKT + 'static>(PhantomData<W>);

#[cfg(test)]
mod tests {
    use super::*;
    use karpal_core::hkt::{OptionF, VecF};

    #[cfg(all(not(feature = "std"), feature = "alloc"))]
    use alloc::format;
    #[cfg(all(not(feature = "std"), feature = "alloc"))]
    use alloc::vec;
    #[cfg(all(not(feature = "std"), feature = "alloc"))]
    use alloc::vec::Vec;

    #[test]
    fn lift_and_extract() {
        let d = Density::<OptionF, i32>::lift(Some(42), |opt| opt.unwrap());
        assert_eq!(d.extract(), 42);
    }

    #[test]
    fn lift_extract_none() {
        let d = Density::<OptionF, i32>::lift(None::<i32>, |_opt| 0);
        assert_eq!(d.extract(), 0);
    }

    #[test]
    fn fmap_density() {
        let d = Density::<OptionF, i32>::lift(Some(5), |opt| opt.unwrap()).fmap(|x| x * 3);
        assert_eq!(d.extract(), 15);
    }

    #[test]
    fn fmap_identity() {
        let d = Density::<OptionF, i32>::lift(Some(7), |opt| opt.unwrap()).fmap(|x| x);
        assert_eq!(d.extract(), 7);
    }

    #[test]
    fn fmap_composition() {
        let f = |x: i32| x + 1;
        let g = |x: i32| x * 2;

        let left = Density::<OptionF, i32>::lift(Some(5), |opt| opt.unwrap())
            .fmap(move |a| g(f(a)))
            .extract();
        let right = Density::<OptionF, i32>::lift(Some(5), |opt| opt.unwrap())
            .fmap(f)
            .fmap(g)
            .extract();
        assert_eq!(left, right);
    }

    #[test]
    fn fmap_changes_type() {
        let d = Density::<OptionF, i32>::lift(Some(42), |opt| opt.unwrap())
            .fmap(|x| format!("val={x}"));
        assert_eq!(d.extract(), "val=42");
    }

    #[test]
    fn multiple_fmaps() {
        let d = Density::<OptionF, i32>::lift(Some(1), |opt| opt.unwrap())
            .fmap(|x| x + 1)
            .fmap(|x| x * 10)
            .fmap(|x| x + 5);
        assert_eq!(d.extract(), 25); // (1+1)*10+5
    }

    #[test]
    fn extract_multiple_times() {
        let d = Density::<OptionF, i32>::lift(Some(99), |opt| opt.unwrap());
        assert_eq!(d.extract(), 99);
        assert_eq!(d.extract(), 99);
    }

    #[test]
    fn extend_full_source() {
        // The extended value sees the whole source, not just the extract.
        let d = Density::<OptionF, i32>::lift(Some(10), |opt| opt.unwrap());
        let extended = d.extend(|w: &Density<OptionF, i32>| w.extract() * 4);
        assert_eq!(extended.extract(), 40);
    }

    #[test]
    fn duplicate_extracts_to_a_density() {
        let d = Density::<OptionF, i32>::lift(Some(3), |opt| opt.unwrap());
        let doubled = d.duplicate();
        // two levels of extract, same value
        assert_eq!(doubled.extract().extract(), 3);
    }

    #[test]
    fn duplicate_twice() {
        let d = Density::<OptionF, i32>::lift(Some(4), |opt| opt.unwrap());
        let tripled = d.duplicate().duplicate();
        assert_eq!(tripled.extract().extract().extract(), 4);
    }

    #[test]
    fn extend_after_fmap() {
        let d = Density::<OptionF, i32>::lift(Some(6), |opt| opt.unwrap()).fmap(|x| x + 1);
        let extended = d.extend(|w| w.extract() * 2);
        assert_eq!(extended.extract(), 14);
    }

    #[test]
    fn extend_over_vector_source() {
        // The rebuild must preserve the *whole* existential source, not just
        // the extracted value.
        let d = Density::<VecF, i32>::lift(vec![1, 2, 3], |v: &Vec<i32>| v.iter().sum());
        let extended = d.extend(|w: &Density<VecF, i32>| w.extract() * 2);
        assert_eq!(extended.extract(), 12);
    }

    #[test]
    fn duplicate_then_extract_twice_yields_the_extracted_value() {
        // Regression check, not a teeth-bearing test: this test's one
        // observation is the product, and `[2, 2, 2]` and `[8]` extract to the
        // same `8`, so it cannot distinguish one source from another (see the
        // type doc on what the public surface can observe).
        let d = Density::<VecF, i32>::lift(vec![2, 2, 2], |v: &Vec<i32>| v.iter().product());
        assert_eq!(d.duplicate().extract().extract(), 8);
    }

    #[test]
    fn extend_twice_chained() {
        let d = Density::<OptionF, i32>::lift(Some(2), |opt| opt.unwrap());
        let chained = d.extend(|w| w.extract() + 1).extend(|w| w.extract() * 10);
        assert_eq!(chained.extract(), 30);
    }
}

#[cfg(test)]
mod law_tests {
    use super::*;
    use karpal_core::hkt::{OptionF, ResultF, VecF};
    use proptest::prelude::*;

    #[cfg(all(not(feature = "std"), feature = "alloc"))]
    use alloc::{vec, vec::Vec};

    fn density(x: i32) -> Density<OptionF, i32> {
        Density::<OptionF, i32>::lift(Some(x), |opt| opt.unwrap())
    }

    proptest! {
        // Functor identity: fmap(id).extract() == extract()
        #[test]
        fn functor_identity(x in any::<i32>()) {
            let original = density(x).extract();
            let mapped = density(x).fmap(|a| a).extract();
            prop_assert_eq!(original, mapped);
        }

        // Functor composition: fmap(g . f) == fmap(f) . fmap(g)
        #[test]
        fn functor_composition(x in any::<i32>()) {
            let f = |a: i32| a.wrapping_add(1);
            let g = |a: i32| a.wrapping_mul(2);

            let left = density(x).fmap(move |a| g(f(a))).extract();
            let right = density(x).fmap(f).fmap(g).extract();
            prop_assert_eq!(left, right);
        }

        // ---- The defining law (counit), quantified over three functors and
        // ---- two extraction functions each:
        // ----   `Density::lift(ws, f).extract() == f(&ws)`.
        // Two different `f` per instance, because one `f` cannot distinguish a
        // `lift` that stores the source from one that invents a value.
        #[test]
        fn lift_extract_is_the_extraction_option(fa in any::<Option<i32>>()) {
            let or_neg = |o: &Option<i32>| o.unwrap_or(-1);
            let double_or_zero = |o: &Option<i32>| o.map(|x| x.wrapping_mul(2)).unwrap_or(0);

            let expected = or_neg(&fa);
            prop_assert_eq!(
                Density::<OptionF, i32>::lift(fa, or_neg).extract(),
                expected
            );
            let expected = double_or_zero(&fa);
            prop_assert_eq!(
                Density::<OptionF, i32>::lift(fa, double_or_zero).extract(),
                expected
            );
        }

        #[test]
        fn lift_extract_is_the_extraction_vec(fa in prop::collection::vec(any::<i32>(), 0..5)) {
            let len = |v: &Vec<i32>| v.len() as i32;
            let sum = |v: &Vec<i32>| v.iter().copied().fold(0i32, i32::wrapping_add);

            let expected = len(&fa);
            prop_assert_eq!(
                Density::<VecF, i32>::lift(fa.clone(), len).extract(),
                expected
            );
            let expected = sum(&fa);
            prop_assert_eq!(
                Density::<VecF, i32>::lift(fa.clone(), sum).extract(),
                expected
            );
        }

        #[test]
        fn lift_extract_is_the_extraction_result(fa in any::<Result<i32, i32>>()) {
            let or_negated_err = |r: &Result<i32, i32>| match r {
                Ok(v) => *v,
                Err(e) => e.wrapping_neg(),
            };
            let ok_flag = |r: &Result<i32, i32>| i32::from(r.is_ok());

            let expected = or_negated_err(&fa);
            prop_assert_eq!(
                Density::<ResultF<i32>, i32>::lift(fa, or_negated_err).extract(),
                expected
            );
            let expected = ok_flag(&fa);
            prop_assert_eq!(
                Density::<ResultF<i32>, i32>::lift(fa, ok_flag).extract(),
                expected
            );
        }

        // Comonad counit (left identity): extend(d, extract).extract() == d.extract()
        #[test]
        fn extend_extract_is_counit(x in any::<i32>()) {
            let expected = density(x).extract();
            let result = density(x)
                .extend(Density::<OptionF, i32>::extract)
                .extract();
            prop_assert_eq!(result, expected);
        }

        // Comonad counit, written as a closure: extend(d, |d'| d'.extract())
        #[test]
        fn extend_extract_closure_is_counit(x in any::<i32>()) {
            let expected = density(x).extract();
            let result = density(x)
                .extend(|d: &Density<OptionF, i32>| d.extract())
                .extract();
            prop_assert_eq!(result, expected);
        }

        // Comonad right identity: extract(duplicate(d)) extracts to d
        #[test]
        fn duplicate_extract_is_identity(x in any::<i32>()) {
            let expected = density(x).extract();
            let result = density(x).duplicate().extract().extract();
            prop_assert_eq!(result, expected);
        }

        // Comonad associativity:
        // extend(extend(d, f), g) == extend(d, |d'| g(extend(d', f)))
        //
        // `extend` consumes its receiver, so the right-hand side is written in
        // the equivalent `duplicate` form: `extend(d, k) = fmap k (duplicate d)`.
        #[test]
        fn extend_associativity(x in any::<i32>()) {
            let f = |d: &Density<OptionF, i32>| d.extract().wrapping_add(1);
            let g = |d: &Density<OptionF, i32>| d.extract().wrapping_mul(2);

            let left = density(x).extend(f).extend(g).extract();
            let right = density(x)
                .duplicate()
                .fmap(move |w: Density<OptionF, i32>| g(&w.extend(f)))
                .extract();
            prop_assert_eq!(left, right);
        }

        // `extend`'s function receives a density at the same position.
        #[test]
        fn extend_sees_the_same_density(x in any::<i32>()) {
            let expected = density(x).extract();
            let seen = super::Rc::new(core::cell::Cell::new(None));
            let seen_in = super::Rc::clone(&seen);
            let result = density(x)
                .extend(move |d: &Density<OptionF, i32>| {
                    let v = d.extract();
                    seen_in.set(Some(v));
                    v
                })
                .extract();
            prop_assert_eq!(result, expected);
            prop_assert_eq!(seen.get(), Some(expected));
        }

        // `extend` calls its function **exactly once per observation**. This is
        // the one internal property the public surface can see: an `extend`
        // that called `k` twice (or zero times) changes the counter, while the
        // extracted scalar stays the same. It kills the "call `k` twice"
        // mutant, which no purely value-level property can.
        #[test]
        fn extend_calls_k_exactly_once_per_extract(x in any::<i32>()) {
            let calls = super::Rc::new(core::cell::Cell::new(0usize));
            let calls_in = super::Rc::clone(&calls);
            let extended = density(x).extend(move |d: &Density<OptionF, i32>| {
                calls_in.set(calls_in.get() + 1);
                d.extract()
            });

            prop_assert_eq!(calls.get(), 0, "extend itself must not call k");

            prop_assert_eq!(extended.extract(), x);
            prop_assert_eq!(calls.get(), 1, "one observation, one call to k");

            prop_assert_eq!(extended.extract(), x);
            prop_assert_eq!(calls.get(), 2, "the second observation calls k once more");
        }
    }
}
