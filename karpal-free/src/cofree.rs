// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#[cfg(feature = "std")]
use std::boxed::Box;

#[cfg(all(not(feature = "std"), feature = "alloc"))]
use alloc::boxed::Box;

use core::marker::PhantomData;

use karpal_core::comonad::Comonad;
use karpal_core::extend::Extend;
use karpal_core::functor::Functor;
use karpal_core::hkt::HKT;

/// Cofree Comonad — the dual of the Free Monad.
///
/// `Cofree<F, A>` pairs a value `A` at each node with a branching structure
/// determined by `F`. The choice of `F` determines the shape:
/// - `OptionF` → a non-empty list (finite stream)
/// - `VecF` → a finitely-branching rose tree
/// - `IdentityF` → **uninhabited** — no value of `Cofree<IdentityF, _>` can be
///   constructed at all (see *Shape, and what `F` does with the tail*)
///
/// Each node carries a value (`head`) and subtrees (`tail`).
///
/// # Shape, and what `F` does with the tail
///
/// `tail` is an **eager** `Box<F::Of<Cofree<F, A>>>`: every child position
/// that `F::Of` *contains* is materialized when the node is built, and
/// `unfold` builds every descendant before it returns the root. What
/// `F::Of<Cofree<…>>` *does with* its argument is up to `F`:
///
/// - `OptionF` / `VecF`: each `Some` / element **is** a child, so the values
///   are a non-empty list / rose tree — finite, provided the seed's step
///   function terminates.
/// - `IdentityF`: **uninhabited**. `IdentityF::Of<T> = T`, so `tail` must
///   already be a `Cofree<IdentityF, A>`; no finite expression closes that
///   loop, so the type has no value:
///
///   ```compile_fail
///   use karpal_core::hkt::IdentityF;
///   use karpal_free::Cofree;
///
///   // E0308: `tail` must be a `Cofree<IdentityF, i32>`, which would need
///   // another `Cofree<IdentityF, i32>` — the type has no finite inhabitant.
///   let _ = Cofree::<IdentityF, i32>::new(1, 2);
///   ```
///
/// - `PhantomData<T>`: **no children**. The tail discards its argument, so
///   `Cofree::<Phantom, i32>::new(1, PhantomData)` (with `type Of<T> =
///   PhantomData<T>`) builds, `head` is readable, and nothing hangs beneath it.
///   `F` not being strict in `T` does not by itself make an infinite structure
///   possible.
/// - A thunk (`type Of<T> = fn() -> T`) **defers** the argument: an infinite
///   branch can be **built**, because boxing a function pointer does not call
///   it, but observing it at depth `n` costs `n` productive steps. A thunk that
///   diverges builds a node whose `head` is readable and whose `tail` never
///   returns. (Tested: the `cofree_over_a_thunk_functor_holds_an_infinite_branch`
///   regression test.)
///
/// So "finite" is a property of how `F` uses its argument **and** of the seed's
/// termination — not a single condition on `F`.
///
/// An infinite *stream* over `OptionF`/`VecF` would need a lazy tail, which
/// `F::Of` — a pure GAT — cannot express without a thunk type; that is a
/// change to the public `tail` field, not a doc fix. For productive infinite
/// structures over `OptionF`/`VecF`, use a thunked or iterator-based type.
pub struct Cofree<F: HKT, A> {
    /// The value at this node.
    pub head: A,
    /// The subtrees, with branching structure determined by `F`.
    pub tail: Box<F::Of<Cofree<F, A>>>,
}

impl<F: HKT, A> Cofree<F, A> {
    /// Create a Cofree node with the given head and tail.
    pub fn new(head: A, tail: F::Of<Cofree<F, A>>) -> Self {
        Cofree {
            head,
            tail: Box::new(tail),
        }
    }

    /// Extract the head value.
    pub fn extract(&self) -> A
    where
        A: Clone,
    {
        self.head.clone()
    }
}

impl<F: HKT + Functor, A> Cofree<F, A> {
    /// Map a function over all head values in the tree.
    pub fn fmap<B>(self, f: impl Fn(A) -> B) -> Cofree<F, B> {
        self.fmap_inner(&f)
    }

    fn fmap_inner<B>(self, f: &dyn Fn(A) -> B) -> Cofree<F, B> {
        Cofree {
            head: f(self.head),
            tail: Box::new(F::fmap(*self.tail, |child| child.fmap_inner(f))),
        }
    }

    /// Apply a context-aware function to every position in the tree.
    ///
    /// At each node, `f` receives the entire sub-cofree rooted at that node
    /// and produces the new head value.
    pub fn extend<B>(self, f: impl Fn(&Cofree<F, A>) -> B) -> Cofree<F, B>
    where
        A: Clone,
    {
        self.extend_inner(&f)
    }

    fn extend_inner<B>(self, f: &dyn Fn(&Cofree<F, A>) -> B) -> Cofree<F, B>
    where
        A: Clone,
    {
        let b = f(&self);
        let new_tail = F::fmap(*self.tail, |child| child.extend_inner(f));
        Cofree {
            head: b,
            tail: Box::new(new_tail),
        }
    }

    /// Build a Cofree from a seed value and an unfolding function.
    ///
    /// The function takes a seed and returns `(head, F<Seed>)` — the value
    /// at this node and seeds for the subtrees.
    ///
    /// **Terminating seeds only** — `unfold` builds every descendant before it
    /// returns, so a seed function that recurses forever never returns. See
    /// *Strictness* on the type.
    pub fn unfold<Seed>(seed: Seed, f: impl Fn(&Seed) -> (A, F::Of<Seed>)) -> Self {
        Self::unfold_inner(seed, &f)
    }

    #[allow(clippy::type_complexity)]
    fn unfold_inner<Seed>(seed: Seed, f: &dyn Fn(&Seed) -> (A, F::Of<Seed>)) -> Self {
        let (head, f_seeds) = f(&seed);
        let tail = F::fmap(f_seeds, |child_seed| Self::unfold_inner(child_seed, f));
        Cofree {
            head,
            tail: Box::new(tail),
        }
    }
}

/// HKT marker for `Cofree<F, _>`.
pub struct CofreeF<F: HKT>(PhantomData<F>);

impl<F: HKT> HKT for CofreeF<F> {
    type Of<T> = Cofree<F, T>;
}

impl<F: HKT + Functor> Functor for CofreeF<F> {
    fn fmap<A, B>(fa: Cofree<F, A>, f: impl Fn(A) -> B) -> Cofree<F, B> {
        fa.fmap(f)
    }
}

impl<F: HKT + Functor> Extend for CofreeF<F> {
    fn extend<A, B>(wa: Cofree<F, A>, f: impl Fn(&Cofree<F, A>) -> B) -> Cofree<F, B>
    where
        A: Clone,
    {
        wa.extend_inner(&f)
    }
}

impl<F: HKT + Functor> Comonad for CofreeF<F> {
    fn extract<A: Clone>(wa: &Cofree<F, A>) -> A {
        wa.head.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use karpal_core::hkt::OptionF;

    fn make_stream(values: &[i32]) -> Cofree<OptionF, i32> {
        match values {
            [] => Cofree::new(0, None),
            [x] => Cofree::new(*x, None),
            [x, rest @ ..] => Cofree::new(*x, Some(make_stream(rest))),
        }
    }

    #[test]
    fn extract_head() {
        let cofree = make_stream(&[1, 2, 3]);
        assert_eq!(cofree.extract(), 1);
    }

    #[test]
    fn fmap_cofree() {
        let cofree = make_stream(&[1, 2, 3]);
        let mapped = cofree.fmap(|x| x * 10);
        assert_eq!(mapped.head, 10);
        let child1 = mapped.tail.as_ref().as_ref().unwrap();
        assert_eq!(child1.head, 20);
        let child2 = child1.tail.as_ref().as_ref().unwrap();
        assert_eq!(child2.head, 30);
    }

    #[test]
    fn unfold_option_stream() {
        // Unfold a countdown: 3, 2, 1, done
        let cofree = Cofree::<OptionF, i32>::unfold(3, |&seed| {
            if seed <= 0 {
                (seed, None)
            } else {
                (seed, Some(seed - 1))
            }
        });
        assert_eq!(cofree.head, 3);
        let c2 = cofree.tail.as_ref().as_ref().unwrap();
        assert_eq!(c2.head, 2);
        let c1 = c2.tail.as_ref().as_ref().unwrap();
        assert_eq!(c1.head, 1);
        let c0 = c1.tail.as_ref().as_ref().unwrap();
        assert_eq!(c0.head, 0);
        assert!(c0.tail.is_none());
    }

    #[test]
    fn unfold_then_extract() {
        let cofree = Cofree::<OptionF, i32>::unfold(42, |&seed| (seed, None));
        assert_eq!(cofree.extract(), 42);
    }

    #[test]
    fn extend_cofree() {
        // Build a stream [1, 2, 3] and extend with a function that sums the head
        // of the current node and the next node (if any)
        let cofree = make_stream(&[1, 2, 3]);
        let extended = cofree.extend(|w| {
            let next = w.tail.as_ref().as_ref().map(|c| c.head).unwrap_or(0);
            w.head + next
        });
        assert_eq!(extended.head, 1 + 2); // 3
        let c1 = extended.tail.as_ref().as_ref().unwrap();
        assert_eq!(c1.head, 2 + 3); // 5
        let c2 = c1.tail.as_ref().as_ref().unwrap();
        assert_eq!(c2.head, 3); // 3
    }

    // Run with --ignored to see the documented stack overflow (exit 134 in debug).
    // Not a passing test by design.
    #[test]
    #[ignore = "documented stack overflow: a non-terminating seed is not supported"]
    fn unfold_of_a_nonterminating_seed_is_not_supported() {
        use karpal_core::hkt::IdentityF;
        let _infinite = Cofree::<IdentityF, u64>::unfold(0, |s| (*s, s + 1));
    }

    // A strict tail does not make infinite structures impossible for *every*
    // `F`: `fn() -> T` is not strict in `T`, so `Cofree<ThunkF, A>` holds an
    // infinite branch. Boxing the function pointer does not call it, so the
    // value is built immediately and no stack is consumed — `head` is readable
    // at the root and at each child, forever.
    #[test]
    fn cofree_over_a_thunk_functor_holds_an_infinite_branch() {
        struct ThunkF;

        impl HKT for ThunkF {
            type Of<T> = fn() -> T;
        }

        fn two() -> Cofree<ThunkF, i32> {
            Cofree::new(2, two as fn() -> Cofree<ThunkF, i32>)
        }

        let root: Cofree<ThunkF, i32> = Cofree::new(1, two as fn() -> Cofree<ThunkF, i32>);
        assert_eq!(root.head, 1);

        let child = (root.tail)();
        assert_eq!(child.head, 2);

        // ... and the branch never ends: the child's tail is the same seed.
        let grandchild = (child.tail)();
        assert_eq!(grandchild.head, 2);
    }

    #[test]
    fn comonad_trait_works() {
        let cofree = make_stream(&[42, 1]);
        let result = <CofreeF<OptionF> as Comonad>::extract(&cofree);
        assert_eq!(result, 42);
    }

    #[test]
    fn extend_trait_works() {
        let cofree = make_stream(&[10, 20]);
        let extended = <CofreeF<OptionF> as Extend>::extend(cofree, |w| w.head * 2);
        assert_eq!(extended.head, 20);
        let child = extended.tail.as_ref().as_ref().unwrap();
        assert_eq!(child.head, 40);
    }

    #[test]
    fn functor_trait_works() {
        let cofree = make_stream(&[5]);
        let mapped = <CofreeF<OptionF> as Functor>::fmap(cofree, |x| x + 100);
        assert_eq!(mapped.head, 105);
    }
}

#[cfg(test)]
mod law_tests {
    use super::*;
    use karpal_core::hkt::OptionF;
    use proptest::prelude::*;

    #[cfg(all(not(feature = "std"), feature = "alloc"))]
    use alloc::{vec, vec::Vec};

    fn make_singleton(v: i32) -> Cofree<OptionF, i32> {
        Cofree::new(v, None)
    }

    fn make_pair(a: i32, b: i32) -> Cofree<OptionF, i32> {
        Cofree::new(a, Some(Cofree::new(b, None)))
    }

    proptest! {
        // Comonad law: extract(extend(w, f)) == f(w)
        #[test]
        fn extract_extend(x in any::<i32>(), y in any::<i32>()) {
            let w = make_pair(x, y);
            let f = |w: &Cofree<OptionF, i32>| w.head.wrapping_mul(2);
            let expected = f(&w);
            let extended = <CofreeF<OptionF> as Extend>::extend(w, f);
            let result = <CofreeF<OptionF> as Comonad>::extract(&extended);
            prop_assert_eq!(result, expected);
        }

        // Comonad law: extend(w, extract) == w
        #[test]
        fn extend_extract(x in any::<i32>()) {
            let w = make_singleton(x);
            let result = <CofreeF<OptionF> as Extend>::extend(
                w,
                <CofreeF<OptionF> as Comonad>::extract,
            );
            prop_assert_eq!(result.head, x);
        }

        // Functor identity: fmap(id, w) == w
        #[test]
        fn functor_identity(x in any::<i32>(), y in any::<i32>()) {
            let w = make_pair(x, y);
            let result = <CofreeF<OptionF> as Functor>::fmap(w, |a| a);
            prop_assert_eq!(result.head, x);
            prop_assert_eq!(result.tail.as_ref().as_ref().unwrap().head, y);
        }

        // Functor composition: fmap(g . f, w) == fmap(g, fmap(f, w))
        #[test]
        fn functor_composition(x in any::<i32>()) {
            let f = |a: i32| a.wrapping_add(1);
            let g = |a: i32| a.wrapping_mul(2);

            let left = <CofreeF<OptionF> as Functor>::fmap(make_singleton(x), |a| g(f(a)));
            let right = <CofreeF<OptionF> as Functor>::fmap(
                <CofreeF<OptionF> as Functor>::fmap(make_singleton(x), f),
                g,
            );
            prop_assert_eq!(left.head, right.head);
        }
    }

    // ---- The defining law: coiteration unfolds one layer at a time ---------
    //
    //   unfold(s, u) == new(head, F::fmap(tail_seeds, |s'| unfold(s', u)))
    //   where (head, tail_seeds) = u(&s)
    //
    // Observed three ways at each depth 0..=3 — through `extract`, through
    // `extend(_, extract)`, and through a full traversal of the (finite) tree —
    // for three functors and two different seed functions each. `Cofree` is
    // strict, so only terminating seeds are used here.
    use crate::test_support::elements;
    use karpal_core::foldable::Foldable;
    use karpal_core::hkt::{ResultF, VecF};

    /// Every head in the tree, in pre-order. The traversing counterpart of
    /// `extract`; requires `Foldable` only so the tail can be listed.
    fn heads<F>(c: Cofree<F, i32>) -> Vec<i32>
    where
        F: HKT + Functor + Foldable,
    {
        let Cofree { head, tail } = c;
        let mut out = vec![head];
        for child in elements::<F, Cofree<F, i32>>(*tail) {
            out.extend(heads(child));
        }
        out
    }

    struct Observation {
        extract: i32,
        extend_extract: i32,
        heads: Vec<i32>,
    }

    /// One coiteration step vs. a whole `unfold`, observed three ways.
    ///
    /// `extend`/`heads` consume the tree, so each observation rebuilds it —
    /// `unfold` is pure and deterministic, which is exactly what the equation
    /// says.
    fn observe<F>(
        seed: i32,
        u: impl Fn(&i32) -> (i32, F::Of<i32>) + Copy,
    ) -> (Observation, Observation)
    where
        F: HKT + Functor + Foldable,
    {
        let whole = || Cofree::<F, i32>::unfold(seed, u);
        let layer = || {
            let (head, seeds) = u(&seed);
            Cofree::<F, i32>::new(head, F::fmap(seeds, |s| Cofree::<F, i32>::unfold(s, u)))
        };

        let (w_extract, l_extract) = (whole().extract(), layer().extract());
        let (w_extend, l_extend) = (
            whole().extend(|n| n.extract()).extract(),
            layer().extend(|n| n.extract()).extract(),
        );
        let (w_heads, l_heads) = (heads(whole()), heads(layer()));
        (
            Observation {
                extract: w_extract,
                extend_extract: w_extend,
                heads: w_heads,
            },
            Observation {
                extract: l_extract,
                extend_extract: l_extend,
                heads: l_heads,
            },
        )
    }

    proptest! {
        #[test]
        fn coiteration_option(base in 0i32..4, step in 1i32..3) {
            // seed function 1: a linear chain of length `base + 1`
            let linear = |s: &i32| {
                (
                    s.wrapping_mul(10),
                    if *s < base {
                        Some(s.wrapping_add(1))
                    } else {
                        None
                    },
                )
            };
            let (w, l) = observe::<OptionF>(base, linear);
            prop_assert_eq!(w.extract, l.extract);
            prop_assert_eq!(w.extend_extract, l.extend_extract);
            prop_assert_eq!(w.heads, l.heads);

            // seed function 2: chain whose step size is prop-generated
            let stepped = |s: &i32| {
                (
                    s.wrapping_add(1),
                    if *s < base {
                        Some(s.wrapping_add(step))
                    } else {
                        None
                    },
                )
            };
            let (w, l) = observe::<OptionF>(base, stepped);
            prop_assert_eq!(w.extract, l.extract);
            prop_assert_eq!(w.extend_extract, l.extend_extract);
            prop_assert_eq!(w.heads, l.heads);
        }

        #[test]
        fn coiteration_vec(base in 0i32..3, width in 1i32..3) {
            // branching seed function: `width` children per node
            let branching = |s: &i32| {
                (
                    s.wrapping_mul(10),
                    if *s < base {
                        (0..width).map(|k| s.wrapping_add(k + 1)).collect()
                    } else {
                        Vec::new()
                    },
                )
            };
            let (w, l) = observe::<VecF>(base, branching);
            prop_assert_eq!(w.extract, l.extract);
            prop_assert_eq!(w.extend_extract, l.extend_extract);
            prop_assert_eq!(w.heads, l.heads);

            // linear seed function over the same functor
            let linear = |s: &i32| {
                (
                    s.wrapping_add(2),
                    if *s < base {
                        vec![s.wrapping_add(1)]
                    } else {
                        vec![]
                    },
                )
            };
            let (w, l) = observe::<VecF>(base, linear);
            prop_assert_eq!(w.extract, l.extract);
            prop_assert_eq!(w.extend_extract, l.extend_extract);
            prop_assert_eq!(w.heads, l.heads);
        }

        #[test]
        fn coiteration_result(base in 0i32..4) {
            // seed function 1: `Ok` continues, `Err` is the leaf
            let ok_chain = |s: &i32| {
                (
                    s.wrapping_mul(10),
                    if *s < base {
                        Ok(s.wrapping_add(1))
                    } else {
                        Err(7)
                    },
                )
            };
            let (w, l) = observe::<ResultF<i32>>(base, ok_chain);
            prop_assert_eq!(w.extract, l.extract);
            prop_assert_eq!(w.extend_extract, l.extend_extract);
            prop_assert_eq!(w.heads, l.heads);

            // seed function 2: stops after one layer, error value equals seed
            let single = |s: &i32| (s.wrapping_neg(), Err(*s));
            let (w, l) = observe::<ResultF<i32>>(base, single);
            prop_assert_eq!(w.extract, l.extract);
            prop_assert_eq!(w.extend_extract, l.extend_extract);
            prop_assert_eq!(w.heads, l.heads);
        }
    }
}
