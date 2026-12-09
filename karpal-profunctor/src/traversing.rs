// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! [`Traversing`]: profunctors that act on zero or more foci.

use alloc::vec::Vec;

use crate::choice::Choice;
use crate::strong::Strong;

/// A `Traversing` profunctor can lift a `P<A, B>` to operate over multiple foci.
///
/// This is the key ingredient for profunctor-encoded traversals.
///
/// `wander` takes both a `get_all` (for read-only profunctors like `ForgetF`)
/// and a `modify_all` (for read-write profunctors like `FnP`), since Rust
/// lacks rank-2 types that would allow a single polymorphic traversal function.
///
/// # Coherence (a precondition, not a law)
///
/// `get_all` and `modify_all` are two views of **one** traversal and must agree:
/// `get_all(&s)` enumerates exactly the foci that `modify_all(s, k)` updates,
/// in the same order and multiplicity, for every `s`. The trait cannot
/// enforce this — the two callbacks are independent arguments — so an
/// incoherent pair is a caller bug, not an instance failure: with
/// `get_all = |_| vec![]` and a `modify_all` that maps every element,
/// `FnP::wander` updates everything while `ForgetF::wander` summarizes
/// nothing, and the two halves of the traversal disagree.
///
/// # Laws
///
/// `p` is a value of `Self::P<A, B>`; `id` is the identity function;
/// equality of boxed functions is pointwise equality; all functions are pure and total.
///
/// Assume `get_all` and `modify_all` describe the **same** traversal (see
/// *Coherence* above).
///
/// - **Identity traversal:** `wander(|s| vec![s], |s, k| k(s), p) == dimap(|s| s, |b| b, p)`
///   — a single focus that is the whole structure is `dimap`.
/// - **Strength/choice compatibility:** `wander` over the one-element product
///   traversal equals `first(p)`; over the one-element sum traversal, `left(p)`.
/// - **Traversal identity (per representation):** with `p = |a| a`,
///   `wander(get_all, modify_all, p)` is the identity **update** for `FnP` —
///   the structure is returned unchanged. For `ForgetF<R>` it is the identity
///   **summary**: the fold of `get_all` over the monoid, with no per-focus
///   change (`ForgetF<i32>` on `[1, 2]` yields `3`, not `[1, 2]`). These are
///   different equations because the two instances interpret the same
///   traversal differently (update vs. read); neither is a law of the trait
///   in structural terms.
/// - **Traversal composition:** for traversals `t = (get, mod)` on `S` yielding
///   foci `A` and `u = (get', mod')` on `A` yielding foci `B`, their
///   composition is `(get ∘⃗ get', mod ∘ mod')` where
///   `get''(s) = get(s).flat_map(get')` and
///   `mod''(s, k) = mod(s, |a| mod'(a, k))`. Then
///   `wander(get'', mod'', p) == wander(get, mod, wander(get', mod', p))`.
///   (Tested on nested `Vec<Vec<i32>>`.)
/// - **Naturality:** for `f: A' -> A` and `g: B -> B'`, moving the maps
///   into the traversal equals `dimap`-ing `p`:
///   `wander(get, mod, dimap(f, g, p)) == rmap(fmap g, wander(get ∘ f, mod ∘ f, p))`
///   where `(get ∘ f)(s)` maps `f` over every focus `get(s)` enumerates,
///   `(mod ∘ f)(s, k) = mod(s, |a| k(f(a)))` applies `k` to the `f`-mapped
///   focus, and `fmap g` is `g` mapped over the output structure. Both
///   sides have type `P<S, T>` with the transformed callbacks coherent
///   (they describe the same `f`-mapped traversal). The `FnP` test
///   instantiates exactly this; `ForgetF`'s reading drops the unobservable
///   `rmap(fmap g)`.
pub trait Traversing: Strong + Choice {
    /// Lift `pab` to act over every focus enumerated by `get_all` and updated
    /// by `modify_all`, which must describe the same traversal — see
    /// *Coherence* on the trait.
    fn wander<S, T, A, B>(
        get_all: impl Fn(&S) -> Vec<A> + 'static,
        modify_all: impl Fn(S, &dyn Fn(A) -> B) -> T + 'static,
        pab: Self::P<A, B>,
    ) -> Self::P<S, T>
    where
        S: 'static,
        T: 'static,
        A: 'static,
        B: 'static;
}

#[cfg(test)]
mod law_tests {
    // The traversal callbacks take `&S`, and `S` must be sized, so the
    // slice-shaped signature clippy suggests is not available here.
    #![allow(clippy::ptr_arg)]

    use super::*;
    use crate::fn_profunctor::FnP;
    use crate::forget::ForgetF;
    use crate::profunctor::Profunctor;
    use alloc::boxed::Box;
    use alloc::vec;
    use core::cell::RefCell;
    use proptest::prelude::*;

    fn fnp_p() -> Box<dyn Fn(i32) -> i32> {
        Box::new(|x| x.wrapping_sub(11))
    }

    fn forget_p() -> Box<dyn Fn(i32) -> i32> {
        Box::new(|x| x.wrapping_mul(5))
    }

    fn add7(x: i32) -> i32 {
        x.wrapping_add(7)
    }

    fn mul3(x: i32) -> i32 {
        x.wrapping_mul(3)
    }

    fn vec_get_all(s: &Vec<i32>) -> Vec<i32> {
        s.clone()
    }

    fn vec_modify_all(s: Vec<i32>, k: &dyn Fn(i32) -> i32) -> Vec<i32> {
        s.into_iter().map(k).collect()
    }

    fn vec_get_all_mapped(s: &Vec<i32>) -> Vec<i32> {
        s.iter().map(|x| add7(*x)).collect()
    }

    /// The modifier half of the same `add7`-mapped traversal that
    /// [`vec_get_all_mapped`] enumerates: it visits exactly `add7(a)` for each
    /// focus `a`, so the pair is coherent.
    fn vec_modify_all_mapped(s: Vec<i32>, k: &dyn Fn(i32) -> i32) -> Vec<i32> {
        s.into_iter().map(|x| k(add7(x))).collect()
    }

    fn outer_get_all(s: &Vec<Vec<i32>>) -> Vec<Vec<i32>> {
        s.clone()
    }

    fn outer_modify_all(s: Vec<Vec<i32>>, k: &dyn Fn(Vec<i32>) -> Vec<i32>) -> Vec<Vec<i32>> {
        s.into_iter().map(k).collect()
    }

    fn flat_get_all(s: &Vec<Vec<i32>>) -> Vec<i32> {
        s.iter().flatten().copied().collect()
    }

    fn flat_modify_all(s: Vec<Vec<i32>>, k: &dyn Fn(i32) -> i32) -> Vec<Vec<i32>> {
        s.into_iter()
            .map(|xs| xs.into_iter().map(k).collect())
            .collect()
    }

    /// Pins the disagreement described by *Coherence*: an incoherent
    /// `get_all`/`modify_all` pair writes everything and reads nothing.
    #[test]
    fn incoherent_callbacks_disagree_is_documented() {
        // `get_all` enumerates nothing, while `modify_all` maps every element.
        let get_nothing = |_: &Vec<i32>| Vec::<i32>::new();
        let modify_each =
            |s: Vec<i32>, k: &dyn Fn(i32) -> i32| -> Vec<i32> { s.into_iter().map(k).collect() };
        let p: Box<dyn Fn(i32) -> i32> = Box::new(|x| 3 * x + 7);

        // `FnP` is write-only here: it updates everything.
        let through_fnp = FnP::wander(get_nothing, modify_each, p)(vec![1, 2]);
        assert_eq!(through_fnp, vec![10, 13]);

        // `ForgetF` is read-only here: it summarizes nothing.
        let p2: Box<dyn Fn(i32) -> i32> = Box::new(|x| 3 * x + 7);
        let through_forget =
            <ForgetF<i32> as Traversing>::wander(get_nothing, modify_each, p2)(vec![1, 2]);
        assert_eq!(through_forget, 0);
    }

    proptest! {
        /// A single focus that is the whole structure is `dimap`.
        #[test]
        fn fnp_identity_traversal(x in any::<i32>()) {
            let lhs = FnP::wander(
                |s: &i32| vec![*s],
                |s: i32, k: &dyn Fn(i32) -> i32| k(s),
                fnp_p(),
            );
            let rhs = FnP::dimap(|s: i32| s, |b: i32| b, fnp_p());

            prop_assert_eq!(lhs(x), rhs(x));
        }

        /// A single focus that is the whole structure is `dimap`, read-only
        /// form.
        #[test]
        fn forget_identity_traversal(x in any::<i32>()) {
            let lhs = <ForgetF<i32> as Traversing>::wander(
                |s: &i32| vec![*s],
                |s: i32, k: &dyn Fn(i32) -> i32| k(s),
                forget_p(),
            );
            let rhs = <ForgetF<i32> as Profunctor>::dimap(|s: i32| s, |b: i32| b, forget_p());

            prop_assert_eq!(lhs(x), rhs(x));
        }

        /// `wander` over the one-element product traversal equals `first(p)`.
        #[test]
        fn fnp_wander_product_is_first(a in any::<i32>(), c in -100i32..100) {
            let lhs = FnP::wander(
                |s: &(i32, i32)| vec![s.0],
                |s: (i32, i32), k: &dyn Fn(i32) -> i32| (k(s.0), s.1),
                fnp_p(),
            );
            let rhs = FnP::first::<i32, i32, i32>(fnp_p());

            prop_assert_eq!(lhs((a, c)), rhs((a, c)));
        }

        /// `wander` over the one-element product traversal equals `first(p)`,
        /// read-only form.
        #[test]
        fn forget_wander_product_is_first(a in any::<i32>(), c in -100i32..100) {
            let lhs = <ForgetF<i32> as Traversing>::wander(
                |s: &(i32, i32)| vec![s.0],
                |s: (i32, i32), k: &dyn Fn(i32) -> i32| (k(s.0), s.1),
                forget_p(),
            );
            let rhs = <ForgetF<i32> as Strong>::first::<i32, i32, i32>(forget_p());

            prop_assert_eq!(lhs((a, c)), rhs((a, c)));
        }

        /// `wander` over the one-element sum traversal equals `left(p)`.
        #[test]
        fn fnp_wander_sum_is_left(a in any::<i32>(), c in -100i32..100) {
            let lhs = FnP::wander(
                |s: &Result<i32, i32>| match s {
                    Ok(a) => vec![*a],
                    Err(_) => Vec::new(),
                },
                |s: Result<i32, i32>, k: &dyn Fn(i32) -> i32| s.map(k),
                fnp_p(),
            );
            let rhs = FnP::left::<i32, i32, i32>(fnp_p());

            prop_assert_eq!(lhs(Ok(a)), rhs(Ok(a)));
            prop_assert_eq!(lhs(Err(c)), rhs(Err(c)));
        }

        /// `wander` over the one-element sum traversal equals `left(p)`,
        /// read-only form — including the `R::empty()` on the `Err` branch.
        #[test]
        fn forget_wander_sum_is_left(a in any::<i32>(), c in -100i32..100) {
            let lhs = <ForgetF<i32> as Traversing>::wander(
                |s: &Result<i32, i32>| match s {
                    Ok(a) => vec![*a],
                    Err(_) => Vec::new(),
                },
                |s: Result<i32, i32>, k: &dyn Fn(i32) -> i32| s.map(k),
                forget_p(),
            );
            let rhs = <ForgetF<i32> as Choice>::left::<i32, i32, i32>(forget_p());

            prop_assert_eq!(lhs(Ok(a)), rhs(Ok(a)));
            prop_assert_eq!(lhs(Err(c)), rhs(Err(c)));
        }

        /// Updating every focus to itself leaves the structure unchanged.
        #[test]
        fn fnp_traversal_identity_structurally(
            v in prop::collection::vec(any::<i32>(), 0..8),
        ) {
            let id_p: Box<dyn Fn(i32) -> i32> = Box::new(|a| a);
            let out = FnP::wander(vec_get_all, vec_modify_all, id_p)(v.clone());

            prop_assert_eq!(out, v);
        }

        /// Read-only form of traversal identity: an identity update observes
        /// every focus exactly once, so the summary is the fold of all foci.
        #[test]
        fn forget_traversal_identity_reads_every_focus(
            v in prop::collection::vec(any::<i32>(), 0..8),
        ) {
            let id_p: Box<dyn Fn(i32) -> i32> = Box::new(|a| a);
            let out = <ForgetF<i32> as Traversing>::wander(vec_get_all, vec_modify_all, id_p)(v.clone());
            let expected = v.iter().fold(0i32, |acc, x| acc.wrapping_add(*x));

            prop_assert_eq!(out, expected);
        }

        /// Nesting `wander` over composed traversals equals `wander` over the
        /// composition: `wander(get'', mod'', p) ==
        /// wander(get, mod, wander(get', mod', p))`, where `get''(s) =
        /// get(s).flat_map(get')` and `mod''(s, k) = mod(s, |a| mod'(a, k))`
        /// — here `flat_get_all`/`flat_modify_all` against
        /// `outer_*` around `vec_*`.
        #[test]
        fn fnp_traversal_composition(
            v in prop::collection::vec(prop::collection::vec(any::<i32>(), 0..5), 0..5),
        ) {
            let inner = FnP::wander(vec_get_all, vec_modify_all, fnp_p());
            let nested = FnP::wander(outer_get_all, outer_modify_all, inner);
            let flat = FnP::wander(flat_get_all, flat_modify_all, fnp_p());

            prop_assert_eq!(nested(v.clone()), flat(v.clone()));
        }

        /// Nesting `wander` over composed traversals equals `wander` over the
        /// composition, read-only form.
        #[test]
        fn forget_traversal_composition(
            v in prop::collection::vec(prop::collection::vec(any::<i32>(), 0..5), 0..5),
        ) {
            let inner = <ForgetF<i32> as Traversing>::wander(vec_get_all, vec_modify_all, forget_p());
            let nested = <ForgetF<i32> as Traversing>::wander(outer_get_all, outer_modify_all, inner);
            let flat = <ForgetF<i32> as Traversing>::wander(flat_get_all, flat_modify_all, forget_p());

            prop_assert_eq!(nested(v.clone()), flat(v.clone()));
        }

        /// Mapping each focus with `f` before `p` (and `g` after) equals
        /// `wander` over the `f`-mapped traversal, with `g` on the result.
        ///
        /// The equation, stated in the test: with `f = add7`, `g = mul3`,
        /// `wander(get, mod, dimap(f, g, p)) ==
        /// rmap(fmap g, dimap(|s| s, |s| s, wander(get ∘ f, mod ∘ f, p)))`,
        /// where `fmap g` maps `g` over the foci of the produced structure.
        /// Both RHS callbacks describe the **same** mapped traversal:
        /// `get ∘ f` enumerates exactly the foci `mod ∘ f` visits.
        #[test]
        fn fnp_wander_naturality(v in prop::collection::vec(any::<i32>(), 0..8)) {
            let fmap_mul3 = |xs: Vec<i32>| xs.into_iter().map(mul3).collect::<Vec<i32>>();

            let lhs = FnP::wander(
                vec_get_all,
                vec_modify_all,
                FnP::dimap(add7, mul3, fnp_p()),
            );
            let rhs = FnP::rmap(
                fmap_mul3,
                FnP::dimap(
                    |s: Vec<i32>| s,
                    |s: Vec<i32>| s,
                    FnP::wander(vec_get_all_mapped, vec_modify_all_mapped, fnp_p()),
                ),
            );

            // Coherence: the RHS getter enumerates exactly the foci the RHS
            // modifier visits.
            let visited = RefCell::new(Vec::<i32>::new());
            let _ = vec_modify_all_mapped(v.clone(), &|a| {
                visited.borrow_mut().push(a);
                a
            });
            prop_assert_eq!(vec_get_all_mapped(&v), visited.into_inner());
            prop_assert_eq!(lhs(v.clone()), rhs(v.clone()));
        }

        /// Mapping each focus with `f` before `p` equals reading the
        /// `f`-mapped traversal; `g` is unobservable for `ForgetF`.
        ///
        /// The equation, stated in the test: with `f = add7`,
        /// `wander(get, mod, lmap(f, p)) == wander(get ∘ f, mod ∘ f, p)`.
        /// Both RHS callbacks describe the **same** mapped traversal:
        /// `get ∘ f` enumerates exactly the foci `mod ∘ f` visits.
        #[test]
        fn forget_wander_naturality(v in prop::collection::vec(any::<i32>(), 0..8)) {
            let lhs = <ForgetF<i32> as Traversing>::wander(
                vec_get_all,
                vec_modify_all,
                <ForgetF<i32> as Profunctor>::lmap::<i32, i32, i32>(add7, forget_p()),
            );
            let rhs = <ForgetF<i32> as Traversing>::wander(
                vec_get_all_mapped,
                vec_modify_all_mapped,
                forget_p(),
            );

            // Coherence: the RHS getter enumerates exactly the foci the RHS
            // modifier visits.
            let visited = RefCell::new(Vec::<i32>::new());
            let _ = vec_modify_all_mapped(v.clone(), &|a| {
                visited.borrow_mut().push(a);
                a
            });
            prop_assert_eq!(vec_get_all_mapped(&v), visited.into_inner());
            prop_assert_eq!(lhs(v.clone()), rhs(v.clone()));
        }
    }
}
