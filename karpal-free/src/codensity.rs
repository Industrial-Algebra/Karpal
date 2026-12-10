// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#[cfg(feature = "std")]
use std::boxed::Box;

#[cfg(all(not(feature = "std"), feature = "alloc"))]
use alloc::boxed::Box;

use core::marker::PhantomData;

use karpal_core::applicative::Applicative;
use karpal_core::chain::Chain;
use karpal_core::hkt::HKT;

// Private node of the `Codensity` computation tree. The eliminator is
// `to_monad` on the public type — see the public doc.
trait CodensityInner<F: HKT + 'static, A: 'static> {
    /// Collapse this computation into `F::Of<A>`.
    fn to_monad(self: Box<Self>) -> F::Of<A>
    where
        F: Applicative + Chain;
}

/// Pure layer: stores a value.
struct CodensityPure<F: HKT + 'static, A: 'static> {
    value: A,
    _marker: PhantomData<F>,
}

impl<F: HKT + 'static, A: 'static> CodensityInner<F, A> for CodensityPure<F, A> {
    fn to_monad(self: Box<Self>) -> F::Of<A>
    where
        F: Applicative + Chain,
    {
        F::pure(self.value)
    }
}

/// Map layer: wraps an inner computation with a transform.
struct CodensityMap<F: HKT + 'static, Src: 'static, A: 'static> {
    inner: Box<dyn CodensityInner<F, Src>>,
    transform: Box<dyn Fn(Src) -> A>,
}

impl<F: HKT + 'static, Src: 'static, A: 'static> CodensityInner<F, A> for CodensityMap<F, Src, A> {
    fn to_monad(self: Box<Self>) -> F::Of<A>
    where
        F: Applicative + Chain,
    {
        let f_src: F::Of<Src> = self.inner.to_monad();
        F::fmap(f_src, self.transform)
    }
}

/// Bind layer: wraps an inner computation with a monadic bind function.
struct CodensityBind<F: HKT + 'static, Src: 'static, A: 'static> {
    inner: Box<dyn CodensityInner<F, Src>>,
    bind_fn: Box<dyn Fn(Src) -> Codensity<F, A>>,
}

impl<F: HKT + 'static, Src: 'static, A: 'static> CodensityInner<F, A> for CodensityBind<F, Src, A> {
    fn to_monad(self: Box<Self>) -> F::Of<A>
    where
        F: Applicative + Chain,
    {
        let f_src: F::Of<Src> = self.inner.to_monad();
        let bind_fn = self.bind_fn;
        F::chain(f_src, move |src| (bind_fn)(src).inner.to_monad())
    }
}

/// Codensity — the CPS *shape* of a computation over `F`, without effects.
///
/// `Codensity<F, A>` is a tree of `pure`, `fmap`, and `chain` nodes. It
/// **cannot introduce an `F` effect**: there is no `lift`/`wrap` constructor,
/// so every value lowers (`to_monad`) to `F::pure(a)` for some `a`. It is
/// therefore the **pure-and-bind fragment** of the Codensity monad — not
/// `Ran F F`, which ranges over all `F`-effectful computations and would
/// let `Codensity<OptionF, A>` stand for `None`.
///
/// What it is good for: building a computation whose *structure* (the bind
/// chain) is reassociated left-nested by construction, with the guarantee
/// `c.chain(k).to_monad() == F::chain(c.to_monad(), |a| k(a).to_monad())`
/// (tested). What it does not do: improve the asymptotics of an existing
/// `F`-computation, because it cannot hold one.
///
/// Why not the full thing: the eliminator of `Ran F F` at `A` is
/// `∀R. (A → F R) → F R` — the `G = H = F` instance of [`crate::Ran`]'s
/// `run_ran`. That continuation **consumes** an `A` and produces `F R`, which
/// this representation can answer: any leaf holding an `A` can feed it, and
/// `to_monad` does so through `F::chain`. What the representation cannot do is
/// *introduce* an effect: no public constructor takes an `F::Of<A>` (the three
/// are `pure`, `fmap`, and `chain`), so `to_monad` always yields `F::pure(a)`
/// and `Codensity<OptionF, A>` cannot stand for `None`. Adding one is a small
/// change to the representation — the inner trait's only obligation is
/// `to_monad`, so a leaf holding just an `F::Of<A>` suffices — but it changes
/// what every existing law means (`to_monad` would no longer be a pure-value
/// computation), so it is an API decision, not a doc fix. See the `Free`
/// module for a type that does have `lift_f`.
///
/// `Codensity` does **not** implement [`crate::Ran`], and cannot as
/// represented: `run_ran` takes `&self` while `to_monad` consumes `self`, and
/// the node tree is not `Clone` (a scratch `impl Ran<F, F> for
/// Codensity<F, A>` built from `F::chain(self.to_monad(), k)` fails with
/// E0507). The eliminator's *type* is what `Ran F F` names; the instance is
/// missing because the representation is consuming, not because the type is
/// unsuited.
pub struct Codensity<F: HKT + 'static, A: 'static> {
    inner: Box<dyn CodensityInner<F, A>>,
}

impl<F: HKT + 'static, A: 'static> Codensity<F, A> {
    /// Wrap a pure value. No bounds on `F` required.
    pub fn pure(a: A) -> Self {
        Codensity {
            inner: Box::new(CodensityPure {
                value: a,
                _marker: PhantomData,
            }),
        }
    }

    /// Map a function over the result. No bounds on `F` required.
    pub fn fmap<B: 'static>(self, f: impl Fn(A) -> B + 'static) -> Codensity<F, B> {
        Codensity {
            inner: Box::new(CodensityMap {
                inner: self.inner,
                transform: Box::new(f),
            }),
        }
    }

    /// Monadic bind. No bounds on `F` required.
    pub fn chain<B: 'static>(self, f: impl Fn(A) -> Codensity<F, B> + 'static) -> Codensity<F, B> {
        Codensity {
            inner: Box::new(CodensityBind {
                inner: self.inner,
                bind_fn: Box::new(f),
            }),
        }
    }

    /// Collapse the computation into `F::Of<A>`.
    ///
    /// This is the standard way to extract a result from Codensity.
    /// Requires `F: Applicative + Chain` (i.e., F must be a monad).
    pub fn to_monad(self) -> F::Of<A>
    where
        F: Applicative + Chain,
    {
        self.inner.to_monad()
    }
}

/// Marker type for `Codensity<F, _>`.
///
/// Note: `CodensityF` does not implement `HKT` or `Monad`, and an `HKT` marker
/// **cannot be written**, with or without `T: 'static` on its `Of`:
///
/// - `type Of<T> = Codensity<F, T>` — E0310, *the parameter type `T` may not
///   live long enough*.
/// - `type Of<T: 'static> = Codensity<F, T>` — E0276, *impl has stricter
///   requirements than trait*: `HKT::Of<T>` is unbounded, and an impl may not
///   strengthen a GAT's bounds (E0276 is what a *user* of this crate sees;
///   from inside the crate the same line reports E0310).
///
/// `Codensity<F, A>` **declares** `A: 'static` on the type parameter itself
/// (as it declares `F: 'static`). That is a design choice, not something the
/// stored `dyn CodensityInner<F, A>` compels: it keeps a lifetime parameter off
/// the type. A marker that threads `T` through `A` therefore promises more than
/// the trait asks. This is not a GAT limitation: the five markers whose
/// structs do not require `'static`
/// (`LanF`, `DayF`, `CoyonedaF`, `FreeF`, `CofreeF`) compile plainly.
///
/// A `Monad` impl is blocked too: the trait's closures carry no `'static`. Use
/// `Codensity::pure`, `Codensity::fmap`, `Codensity::chain`
/// directly.
pub struct CodensityF<F: HKT + 'static>(PhantomData<F>);

#[cfg(test)]
mod tests {
    use super::*;
    use karpal_core::hkt::OptionF;

    #[cfg(all(not(feature = "std"), feature = "alloc"))]
    use alloc::format;
    #[cfg(all(not(feature = "std"), feature = "alloc"))]
    use alloc::string::ToString;

    #[test]
    fn pure_to_monad() {
        let c = Codensity::<OptionF, i32>::pure(42);
        let result = c.to_monad();
        assert_eq!(result, Some(42));
    }

    #[test]
    fn fmap_to_monad() {
        let c = Codensity::<OptionF, i32>::pure(5).fmap(|x| x * 3);
        let result = c.to_monad();
        assert_eq!(result, Some(15));
    }

    #[test]
    fn chain_to_monad() {
        let c = Codensity::<OptionF, i32>::pure(10).chain(|x| Codensity::pure(x + 1));
        let result = c.to_monad();
        assert_eq!(result, Some(11));
    }

    #[test]
    fn chain_multiple() {
        let c = Codensity::<OptionF, i32>::pure(1)
            .chain(|x| Codensity::pure(x + 1))
            .chain(|x| Codensity::pure(x * 10))
            .chain(|x| Codensity::pure(x + 5));
        let result = c.to_monad();
        // (1 + 1) * 10 + 5 = 25
        assert_eq!(result, Some(25));
    }

    #[test]
    fn fmap_then_chain() {
        let c = Codensity::<OptionF, i32>::pure(3)
            .fmap(|x| x * 2)
            .chain(|x| Codensity::pure(x + 100));
        let result = c.to_monad();
        assert_eq!(result, Some(106));
    }

    #[test]
    fn chain_associativity() {
        // (m >>= f) >>= g
        let left = Codensity::<OptionF, i32>::pure(5)
            .chain(|x| Codensity::pure(x + 1))
            .chain(|x| Codensity::pure(x * 2));

        // m >>= (\x -> f(x) >>= g)
        let right = Codensity::<OptionF, i32>::pure(5)
            .chain(|x| Codensity::<OptionF, i32>::pure(x + 1).chain(|y| Codensity::pure(y * 2)));

        assert_eq!(left.to_monad(), right.to_monad());
        // Both should be Some((5 + 1) * 2) = Some(12)
    }

    #[test]
    fn monad_left_identity() {
        let left = Codensity::<OptionF, i32>::pure(4).chain(|x| Codensity::pure(x * 3));
        assert_eq!(left.to_monad(), Some(12));
    }

    #[test]
    fn monad_right_identity() {
        let m = Codensity::<OptionF, i32>::pure(42);
        let result = m.chain(Codensity::pure);
        assert_eq!(result.to_monad(), Some(42));
    }

    #[test]
    fn fmap_changes_type() {
        let c = Codensity::<OptionF, i32>::pure(42).fmap(|x| format!("val={x}"));
        assert_eq!(c.to_monad(), Some("val=42".to_string()));
    }

    #[test]
    fn codensity_cannot_hold_an_effect() {
        // Pins the documented fragment: no public constructor introduces an F effect.
        let p = Codensity::<OptionF, i32>::pure(1).to_monad();
        let m = Codensity::<OptionF, i32>::pure(2)
            .fmap(|x| x * 5)
            .to_monad();
        let c = Codensity::<OptionF, i32>::pure(3)
            .chain(|x| Codensity::pure(x + 4))
            .fmap(|x| x * 2)
            .to_monad();
        assert!(p.is_some());
        assert!(m.is_some());
        assert!(c.is_some());
    }
}

#[cfg(test)]
mod law_tests {
    use super::*;
    use karpal_core::hkt::{OptionF, ResultF, VecF};
    use proptest::prelude::*;

    /// The documented defining equation, for one instance and one continuation:
    ///
    /// `c.chain(k).to_monad() == F::chain(c.to_monad(), |a| k(a).to_monad())`
    ///
    /// `second_continuation` selects between two genuinely different `k`
    /// (a shift and a scale), so the equation is re-checked rather than
    /// instantiated once.
    fn bind_to_monad_law<F>(start: i32, second_continuation: bool) -> (F::Of<i32>, F::Of<i32>)
    where
        F: HKT + 'static + Applicative + Chain,
    {
        let next = move |a: i32| {
            if second_continuation {
                a.wrapping_mul(10)
            } else {
                a.wrapping_add(1)
            }
        };
        let left = Codensity::<F, i32>::pure(start)
            .chain(move |a| Codensity::<F, i32>::pure(next(a)))
            .to_monad();
        let right = F::chain(Codensity::<F, i32>::pure(start).to_monad(), move |a| {
            Codensity::<F, i32>::pure(next(a)).to_monad()
        });
        (left, right)
    }

    proptest! {
        // Functor identity: fmap(id) == id
        #[test]
        fn functor_identity(x in any::<i32>()) {
            let result = Codensity::<OptionF, i32>::pure(x)
                .fmap(|a| a)
                .to_monad();
            prop_assert_eq!(result, Some(x));
        }

        // Functor composition: fmap(g . f) == fmap(f) . fmap(g)
        #[test]
        fn functor_composition(x in any::<i32>()) {
            let f = |a: i32| a.wrapping_add(1);
            let g = |a: i32| a.wrapping_mul(2);

            let left = Codensity::<OptionF, i32>::pure(x)
                .fmap(move |a| g(f(a)))
                .to_monad();
            let right = Codensity::<OptionF, i32>::pure(x)
                .fmap(f)
                .fmap(g)
                .to_monad();
            prop_assert_eq!(left, right);
        }

        // Monad left identity: pure(a) >>= f == f(a)
        #[test]
        fn monad_left_identity(x in any::<i32>()) {
            let left = Codensity::<OptionF, i32>::pure(x)
                .chain(|a| Codensity::pure(a.wrapping_mul(2)))
                .to_monad();
            let right = Codensity::<OptionF, i32>::pure(x.wrapping_mul(2)).to_monad();
            prop_assert_eq!(left, right);
        }

        // Monad right identity: m >>= pure == m
        #[test]
        fn monad_right_identity(x in any::<i32>()) {
            let result = Codensity::<OptionF, i32>::pure(x)
                .chain(Codensity::pure)
                .to_monad();
            prop_assert_eq!(result, Some(x));
        }

        // ---- `chain`/`to_monad` coherence, three instances x two
        // ---- continuations each. This is the equation the type's doc claims.
        #[test]
        fn chain_to_monad_coherence_option(x in any::<i32>()) {
            for second in [false, true] {
                let (left, right) = bind_to_monad_law::<OptionF>(x, second);
                prop_assert_eq!(left, right);
            }
        }

        #[test]
        fn chain_to_monad_coherence_vec(x in any::<i32>()) {
            for second in [false, true] {
                let (left, right) = bind_to_monad_law::<VecF>(x, second);
                prop_assert_eq!(left, right);
            }
        }

        #[test]
        fn chain_to_monad_coherence_result(x in any::<i32>()) {
            for second in [false, true] {
                let (left, right) = bind_to_monad_law::<ResultF<i32>>(x, second);
                prop_assert_eq!(left, right);
            }
        }

        // Monad associativity: (m >>= f) >>= g == m >>= (\x -> f(x) >>= g)
        #[test]
        fn monad_associativity(x in any::<i32>()) {
            let left = Codensity::<OptionF, i32>::pure(x)
                .chain(|a| Codensity::pure(a.wrapping_add(1)))
                .chain(|a| Codensity::pure(a.wrapping_mul(2)))
                .to_monad();

            let right = Codensity::<OptionF, i32>::pure(x)
                .chain(|a| {
                    Codensity::<OptionF, i32>::pure(a.wrapping_add(1))
                        .chain(|b| Codensity::pure(b.wrapping_mul(2)))
                })
                .to_monad();

            prop_assert_eq!(left, right);
        }
    }
}
