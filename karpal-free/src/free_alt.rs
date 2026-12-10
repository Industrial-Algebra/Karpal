// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#[cfg(feature = "std")]
use std::{boxed::Box, rc::Rc, vec, vec::Vec};

#[cfg(all(not(feature = "std"), feature = "alloc"))]
use alloc::{boxed::Box, rc::Rc, vec, vec::Vec};

use core::marker::PhantomData;

use karpal_core::alternative::Alternative;
use karpal_core::hkt::HKT;

use crate::free_ap::FreeAp;

// ---- Private dyn-safe trait for the free Alternative tree ----

/// Dyn-safe node of the free Alternative tree.
///
/// Each node erases its intermediate types via trait-object dispatch; only
/// operations over the trait parameters (`F`, `A`) are dyn-compatible.
trait AltNodeDyn<F: HKT + 'static, A: 'static> {
    /// Interpret this node into `F`'s own Alternative.
    fn retract_node(self: Box<Self>) -> F::Of<A>
    where
        F: Alternative;

    /// Number of alternative branches under this node.
    fn count_alternatives_node(&self) -> usize;

    /// Number of `lift_f` effects under this node.
    fn count_effects_node(&self) -> usize;
}

/// Leaf: zero or more independent `FreeAp` branches.
///
/// `pure`/`lift_f` build a one-branch list, `zero` an empty one.
struct BranchList<F: HKT + 'static, A: 'static> {
    branches: Vec<FreeAp<F, A>>,
}

impl<F: HKT + 'static, A: 'static> AltNodeDyn<F, A> for BranchList<F, A> {
    fn retract_node(self: Box<Self>) -> F::Of<A>
    where
        F: Alternative,
    {
        let mut iter = self.branches.into_iter();
        match iter.next() {
            None => F::zero(),
            Some(first) => {
                let mut result = first.retract();
                for branch in iter {
                    result = F::alt(result, branch.retract());
                }
                result
            }
        }
    }

    fn count_alternatives_node(&self) -> usize {
        self.branches.len()
    }

    fn count_effects_node(&self) -> usize {
        self.branches.iter().map(|b| b.count_effects()).sum()
    }
}

/// Choice node: `alt` of two alternatives, at least one of which is a
/// strict subtree (two branch lists are concatenated instead).
struct ChoiceNode<F: HKT + 'static, A: 'static> {
    left: FreeAlt<F, A>,
    right: FreeAlt<F, A>,
}

impl<F: HKT + 'static, A: 'static> AltNodeDyn<F, A> for ChoiceNode<F, A> {
    fn retract_node(self: Box<Self>) -> F::Of<A>
    where
        F: Alternative,
    {
        F::alt(self.left.retract(), self.right.retract())
    }

    fn count_alternatives_node(&self) -> usize {
        self.left.count_alternatives() + self.right.count_alternatives()
    }

    fn count_effects_node(&self) -> usize {
        self.left.count_effects() + self.right.count_effects()
    }
}

/// Map node: deferred function composition over a subtree.
struct MapNode<F: HKT + 'static, Src: 'static, A: 'static> {
    inner: FreeAlt<F, Src>,
    transform: Rc<dyn Fn(Src) -> A>,
}

impl<F: HKT + 'static, Src: 'static, A: 'static> AltNodeDyn<F, A> for MapNode<F, Src, A> {
    fn retract_node(self: Box<Self>) -> F::Of<A>
    where
        F: Alternative,
    {
        let t = self.transform;
        // `Alternative: Applicative: Apply: Functor`, so `F::fmap` is available.
        F::fmap(self.inner.retract(), move |s| t(s))
    }

    fn count_alternatives_node(&self) -> usize {
        self.inner.count_alternatives()
    }

    fn count_effects_node(&self) -> usize {
        self.inner.count_effects()
    }
}

/// Product node: distributive `ap`, kept lazy.
///
/// `FreeAp` is *not* `Clone` (a leaf owns an `F::Of<B>` by value and a boxed
/// closure), so a branch cannot be copied into every `(function, argument)`
/// pair of an eager cartesian product. Keeping the two sides as one node and
/// interpreting them at `retract` needs **no** duplication: each side is
/// retracted once and combined with the target's own `ap`.
struct ProductNode<F: HKT + 'static, B: 'static, A: 'static> {
    ff: FreeAlt<F, Box<dyn Fn(B) -> A>>,
    fa: FreeAlt<F, B>,
}

impl<F: HKT + 'static, B: Clone + 'static, A: 'static> AltNodeDyn<F, A> for ProductNode<F, B, A> {
    fn retract_node(self: Box<Self>) -> F::Of<A>
    where
        F: Alternative,
    {
        // `Apply::ap` requires the argument type to be `Clone`.
        let ff = self.ff.retract();
        let fa = self.fa.retract();
        F::ap(ff, fa)
    }

    fn count_alternatives_node(&self) -> usize {
        self.ff.count_alternatives() * self.fa.count_alternatives()
    }

    fn count_effects_node(&self) -> usize {
        // Every pair `(i, j)` carries `effects(f_i) + effects(a_j)`.
        let n_ff = self.ff.count_alternatives();
        let n_fa = self.fa.count_alternatives();
        self.ff.count_effects() * n_fa + self.fa.count_effects() * n_ff
    }
}

/// Free Alternative Functor — build alternative computations as data.
///
/// `FreeAlt<F, A>` represents a choice among zero or more applicative
/// computations, each built from `FreeAp<F, A>`. This gives a free
/// `Alternative` instance for any functor `F`.
///
/// ```text
/// FreeAlt f a ≅ [FreeAp f a]
/// ```
///
/// An empty list represents `zero` (failure), a single element is a
/// single computation, and multiple elements represent `alt` (choice).
///
/// # Interpretation
///
/// `retract` collapses the structure into `F`'s own Alternative,
/// combining branches with `F::alt` and handling empty lists with
/// `F::zero`.
///
/// # `ap`, and why the representation is a tree
///
/// `ap` is the target's own `ap` over the two **folded** sides:
///
/// ```text
/// retract(ap(ff, fa)) == F::ap(ff.retract(), fa.retract())
/// ```
///
/// Materializing a per-branch expansion would copy every branch `n` times, but
/// `FreeAp` holds its effect by value and cannot be cloned, so the product is
/// kept as one lazy node (`ProductNode`) and interpreted at `retract` time.
///
/// Writing the folded form out per branch, `ap(alt_i f_i, alt_j a_j)` equals
/// `alt_{i,j} ap(f_i, a_j)` **whenever every branch yields at most one
/// element** — `OptionF`, or `VecF` branches of length ≤ 1. That condition is
/// **sufficient, not necessary**. The two orders differ only in how the
/// concatenation is nested: `F::ap` runs function-major over the *flattened*
/// function list and the *flattened* argument list, while the per-branch
/// expansion runs a separate loop per `(i, j)` pair. With distinguishable
/// outputs they agree **iff** every function branch holds at most one function
/// **or** at most one argument branch is nonempty; argument branches may be any
/// length. (Two-sided search over 1024 shapes: no case inside that boundary
/// disagreed, no case outside it agreed.) Concretely, with the function branch
/// `[[10, 100]]` (`f10(x) = x + 10`, `f100(x) = x + 100`) and the argument
/// branches `[[1], [2]]`:
///
/// ```text
/// retract(ap(..))         = [11, 12, 101, 102]   // Vec::ap over [f10, f100] × [1, 2]
/// alt_{i,j} ap(f_i, a_j)  = [11, 101, 12, 102]   // ap over [1], then ap over [2]
/// ```
///
/// while a single function branch of one (`[[10]]`) over a two-element argument
/// branch (`[[1, 2]]`) agrees: both orders give `[11, 12]`.
///
/// So the honest statement is: `ap` is the target's `ap` over the folded
/// alternatives, and it coincides with the branch-distributive product whenever
/// each branch yields at most one element (sufficient) or, more generally, when
/// the function branches are singletons or only one argument branch is
/// nonempty. The `OptionF` corner is in that class and does **not** fail:
/// `ap(lift_f(Some(f)), alt(lift_f(None), lift_f(Some(a))))` is `Some(f(a))`.
///
/// `count_alternatives` and `count_effects` count the **expanded tree**
/// (`|ff| · |fa|` branch pairs), not effects actually evaluated.
pub struct FreeAlt<F: HKT + 'static, A: 'static> {
    inner: Box<dyn AltNodeDyn<F, A>>,
}

impl<F: HKT + 'static, A: 'static> FreeAlt<F, A> {
    /// Wrap a pure value.
    pub fn pure(a: A) -> Self {
        FreeAlt {
            inner: Box::new(BranchList {
                branches: vec![FreeAp::pure(a)],
            }),
        }
    }

    /// Lift a single effect into the free alternative.
    pub fn lift_f(fa: F::Of<A>) -> Self
    where
        A: Clone,
        F::Of<A>: 'static,
    {
        FreeAlt {
            inner: Box::new(BranchList {
                branches: vec![FreeAp::lift_f(fa)],
            }),
        }
    }

    /// The empty alternative (zero / failure).
    pub fn zero() -> Self {
        FreeAlt {
            inner: Box::new(BranchList {
                branches: Vec::new(),
            }),
        }
    }

    /// Combine two alternatives (choice).
    pub fn alt(self, other: FreeAlt<F, A>) -> Self {
        FreeAlt {
            inner: Box::new(ChoiceNode {
                left: self,
                right: other,
            }),
        }
    }

    /// Map a function over all branches.
    pub fn fmap<B: 'static>(self, f: impl Fn(A) -> B + 'static) -> FreeAlt<F, B> {
        FreeAlt {
            inner: Box::new(MapNode {
                inner: self,
                transform: Rc::new(f),
            }),
        }
    }

    /// Apply: `self` supplies functions, `other` supplies arguments, and the
    /// result interprets as the target's own `ap` over the two folded
    /// alternatives:
    ///
    /// `retract(ap(ff, fa)) == F::ap(ff.retract(), fa.retract())`
    ///
    /// That is the branch-distributive product when every function branch holds
    /// at most one function, or when at most one argument branch is nonempty
    /// (`OptionF`, singleton `VecF` branches) — those conditions are sufficient;
    /// with distinguishable outputs their disjunction is also necessary. See the
    /// note on the type for the `VecF` counterexample.
    /// `ap(zero(), x)` retracts to `F::zero()` (the annihilation law).
    pub fn ap<B: Clone + 'static, C: 'static>(self, other: FreeAlt<F, B>) -> FreeAlt<F, C>
    where
        A: Fn(B) -> C + 'static,
    {
        let ff: FreeAlt<F, Box<dyn Fn(B) -> C>> =
            self.fmap(|f: A| Box::new(f) as Box<dyn Fn(B) -> C>);
        FreeAlt {
            inner: Box::new(ProductNode { ff, fa: other }),
        }
    }

    /// Interpret by collapsing into `F`'s own Alternative.
    ///
    /// Requires `F: Alternative`.
    pub fn retract(self) -> F::Of<A>
    where
        F: Alternative,
    {
        self.inner.retract_node()
    }

    /// Count the total number of alternative branches.
    pub fn count_alternatives(&self) -> usize {
        self.inner.count_alternatives_node()
    }

    /// Count the total number of effects across all branches.
    pub fn count_effects(&self) -> usize {
        self.inner.count_effects_node()
    }
}

/// Marker type for `FreeAlt<F, _>`.
///
/// Note: `FreeAltF` implements none of `HKT`, `Functor`, `Alt`, or `Plus`, and
/// an `HKT` marker **cannot be written**, with or without `T: 'static` on its
/// `Of`:
///
/// - `type Of<T> = FreeAlt<F, T>` — E0310, *the parameter type `T` may not
///   live long enough*.
/// - `type Of<T: 'static> = FreeAlt<F, T>` — E0276, *impl has stricter
///   requirements than trait*: `HKT::Of<T>` is unbounded, and an impl may not
///   strengthen a GAT's bounds (E0276 is what a *user* of this crate sees;
///   from inside the crate the same line reports E0310).
///
/// `FreeAlt<F, A>` **declares** `A: 'static` (and `F: 'static`) on the type
/// parameter itself. That is a design choice, not something the stored
/// `Box<dyn AltNodeDyn<F, A>>` (or the `Rc<dyn Fn>` inside its map node)
/// compels: it keeps a lifetime parameter off the type. A marker that threads
/// `T` through `A` therefore promises more than the trait asks. This is not a
/// GAT limitation: the five markers whose structs do not require `'static`
/// (`LanF`, `DayF`, `CoyonedaF`, `FreeF`, `CofreeF`) compile plainly.
/// Since `Self: HKT` is unavailable, no class impl is reachable at all — and a
/// `Functor::fmap` would in any case need `'static` on its closure. Use
/// `FreeAlt` methods directly.
pub struct FreeAltF<F: HKT + 'static>(PhantomData<F>);

#[cfg(test)]
mod tests {
    use super::*;
    use karpal_core::hkt::OptionF;

    #[test]
    fn pure_retract() {
        let fa = FreeAlt::<OptionF, i32>::pure(42);
        let result = fa.retract();
        assert_eq!(result, Some(42));
    }

    #[test]
    fn lift_f_retract() {
        let fa = FreeAlt::<OptionF, i32>::lift_f(Some(10));
        let result = fa.retract();
        assert_eq!(result, Some(10));
    }

    #[test]
    fn zero_retract() {
        let fa = FreeAlt::<OptionF, i32>::zero();
        let result = fa.retract();
        assert_eq!(result, None);
    }

    #[test]
    fn alt_some_none() {
        let fa = FreeAlt::<OptionF, i32>::lift_f(Some(1));
        let fb = FreeAlt::<OptionF, i32>::lift_f(None);
        // Both are Some(1) and None; alt picks first non-None
        let result = fa.alt(fb).retract();
        assert_eq!(result, Some(1));
    }

    #[test]
    fn alt_none_some() {
        let fa = FreeAlt::<OptionF, i32>::lift_f(None);
        let fb = FreeAlt::<OptionF, i32>::lift_f(Some(2));
        let result = fa.alt(fb).retract();
        assert_eq!(result, Some(2));
    }

    #[test]
    fn alt_none_none() {
        let fa = FreeAlt::<OptionF, i32>::lift_f(None);
        let fb = FreeAlt::<OptionF, i32>::lift_f(None);
        let result = fa.alt(fb).retract();
        assert_eq!(result, None);
    }

    #[test]
    fn alt_some_some() {
        let fa = FreeAlt::<OptionF, i32>::lift_f(Some(1));
        let fb = FreeAlt::<OptionF, i32>::lift_f(Some(2));
        // Option::alt takes the first Some
        let result = fa.alt(fb).retract();
        assert_eq!(result, Some(1));
    }

    #[test]
    fn fmap_alt() {
        let fa = FreeAlt::<OptionF, i32>::lift_f(Some(5)).fmap(|x| x * 2);
        let result = fa.retract();
        assert_eq!(result, Some(10));
    }

    #[test]
    fn count_alternatives_zero() {
        let fa = FreeAlt::<OptionF, i32>::zero();
        assert_eq!(fa.count_alternatives(), 0);
    }

    #[test]
    fn count_alternatives_single() {
        let fa = FreeAlt::<OptionF, i32>::pure(1);
        assert_eq!(fa.count_alternatives(), 1);
    }

    #[test]
    fn count_alternatives_multiple() {
        let fa = FreeAlt::<OptionF, i32>::lift_f(Some(1))
            .alt(FreeAlt::lift_f(Some(2)))
            .alt(FreeAlt::lift_f(Some(3)));
        assert_eq!(fa.count_alternatives(), 3);
    }

    #[test]
    fn count_effects_across_branches() {
        let fa = FreeAlt::<OptionF, i32>::lift_f(Some(1))
            .alt(FreeAlt::pure(2))
            .alt(FreeAlt::lift_f(Some(3)));
        // lift_f: 1 effect, pure: 0 effects, lift_f: 1 effect
        assert_eq!(fa.count_effects(), 2);
    }

    #[test]
    fn alt_multiple() {
        let fa = FreeAlt::<OptionF, i32>::lift_f(Some(1));
        let fb = FreeAlt::<OptionF, i32>::lift_f(Some(2));
        let result = fa.alt(fb);
        assert_eq!(result.count_alternatives(), 2);
    }

    #[test]
    fn ap_counts_are_the_product() {
        let f: fn(i32) -> i32 = |x| x + 1;
        let g: fn(i32) -> i32 = |x| x * 2;
        let ff = FreeAlt::<OptionF, fn(i32) -> i32>::lift_f(Some(f)).alt(FreeAlt::lift_f(Some(g)));
        let fa = FreeAlt::<OptionF, i32>::lift_f(Some(1)).alt(FreeAlt::lift_f(Some(2)));
        let product = ff.ap(fa);
        // 2 branches on each side -> 2 * 2 pairs.
        assert_eq!(product.count_alternatives(), 4);
        // each pair carries 1 + 1 effects -> 8 in total.
        assert_eq!(product.count_effects(), 8);
        assert_eq!(product.retract(), Some(2)); // ap(first fn, first value)
    }
}

#[cfg(test)]
mod law_tests {
    use super::*;
    use karpal_core::alt::Alt;
    use karpal_core::apply::Apply;
    use karpal_core::hkt::{OptionF, VecF};
    use proptest::prelude::*;

    proptest! {
            // Functor identity
            #[test]
            fn functor_identity(a in any::<i32>()) {
                let original = FreeAlt::<OptionF, i32>::lift_f(Some(a)).retract();
                let mapped = FreeAlt::<OptionF, i32>::lift_f(Some(a)).fmap(|x| x).retract();
                prop_assert_eq!(original, mapped);
            }

            // Functor composition
            #[test]
            fn functor_composition(a in any::<i32>()) {
                let f = |x: i32| x.wrapping_add(1);
                let g = |x: i32| x.wrapping_mul(2);

                let left = FreeAlt::<OptionF, i32>::lift_f(Some(a))
                    .fmap(move |x| g(f(x)))
                    .retract();
                let right = FreeAlt::<OptionF, i32>::lift_f(Some(a))
                    .fmap(f)
                    .fmap(g)
                    .retract();
                prop_assert_eq!(left, right);
            }

            // Alt associativity
            #[test]
            fn alt_associativity(a in any::<i32>(), b in any::<i32>(), c in any::<i32>()) {
                let left = FreeAlt::<OptionF, i32>::lift_f(Some(a))
                    .alt(FreeAlt::lift_f(Some(b)))
                    .alt(FreeAlt::lift_f(Some(c)))
                    .retract();
                let right = FreeAlt::<OptionF, i32>::lift_f(Some(a))
                    .alt(FreeAlt::lift_f(Some(b)).alt(FreeAlt::lift_f(Some(c))))
                    .retract();
                prop_assert_eq!(left, right);
            }

            // Plus identity: alt(zero, x) == x and alt(x, zero) == x
            #[test]
            fn plus_left_identity(a in any::<i32>()) {
                let left = FreeAlt::<OptionF, i32>::zero()
                    .alt(FreeAlt::lift_f(Some(a)))
                    .retract();
                let right = FreeAlt::<OptionF, i32>::lift_f(Some(a)).retract();
                prop_assert_eq!(left, right);
            }

            #[test]
            fn plus_right_identity(a in any::<i32>()) {
                let left = FreeAlt::<OptionF, i32>::lift_f(Some(a))
                    .alt(FreeAlt::zero())
                    .retract();
                let right = FreeAlt::<OptionF, i32>::lift_f(Some(a)).retract();
                prop_assert_eq!(left, right);
            }

            // Alternative law (homomorphism): ap(pure(f), pure(a)) == pure(f(a))
            #[test]
            fn ap_pure_pure(a in any::<i32>()) {
                let f: fn(i32) -> i32 = |x| x.wrapping_mul(3);
                let left = FreeAlt::<OptionF, fn(i32) -> i32>::pure(f)
                    .ap(FreeAlt::<OptionF, i32>::pure(a))
                    .retract();
                let right = FreeAlt::<OptionF, i32>::pure(f(a)).retract();
                prop_assert_eq!(left, right);
            }

            // Alternative law (annihilation): ap(zero(), x) == zero()
            #[test]
            fn ap_zero_left(a in any::<i32>()) {
                let left = FreeAlt::<OptionF, fn(i32) -> i32>::zero()
                    .ap(FreeAlt::<OptionF, i32>::pure(a))
                    .retract();
                let right: Option<i32> = FreeAlt::<OptionF, i32>::zero().retract();
                prop_assert_eq!(left, right);
            }

            // ap(lift_f(ff), lift_f(fa)) == F::ap(ff, fa), on OptionF
            #[test]
            fn ap_lift_lift_option(a in any::<i32>()) {
                let f: fn(i32) -> i32 = |x| x.wrapping_add(1);
                let left = FreeAlt::<OptionF, fn(i32) -> i32>::lift_f(Some(f))
                    .ap(FreeAlt::<OptionF, i32>::lift_f(Some(a)))
                    .retract();
                prop_assert_eq!(left, OptionF::ap(Some(f), Some(a)));

                let left_none = FreeAlt::<OptionF, fn(i32) -> i32>::lift_f(Some(f))
                    .ap(FreeAlt::<OptionF, i32>::lift_f(None))
                    .retract();
                prop_assert_eq!(left_none, OptionF::ap(Some(f), None::<i32>));
            }

            // ap(lift_f(ff), lift_f(fa)) == F::ap(ff, fa), on VecF
            #[test]
            fn ap_lift_lift_vec(
                xs in prop::collection::vec(any::<i32>(), 0..4),
                ys in prop::collection::vec(any::<i32>(), 0..4),
            ) {
                let f: fn(i32) -> i32 = |x| x.wrapping_add(1);
                let left = FreeAlt::<VecF, fn(i32) -> i32>::lift_f(vec![f])
                    .ap(FreeAlt::<VecF, i32>::lift_f(xs.clone()))
                    .retract();
                prop_assert_eq!(left, VecF::ap(vec![f], xs));
                // effects on both sides: one function effect, whole argument vector
                let both = FreeAlt::<VecF, fn(i32) -> i32>::lift_f(vec![f, f])
                    .ap(FreeAlt::<VecF, i32>::lift_f(ys.clone()))
                    .retract();
                prop_assert_eq!(both, VecF::ap(vec![f, f], ys));
            }

            // Distributivity through the free structure, OptionF:
            // ap(alt(f, g), x) == alt(ap(f, x), ap(g, x))
            #[test]
            fn ap_distributes_over_alt_option(x in any::<i32>()) {
                let f: fn(i32) -> i32 = |a| a.wrapping_add(1);
                let g: fn(i32) -> i32 = |a| a.wrapping_mul(2);
                let ff = FreeAlt::<OptionF, fn(i32) -> i32>::lift_f(Some(f))
                    .alt(FreeAlt::lift_f(Some(g)));
                let fa = FreeAlt::<OptionF, i32>::lift_f(Some(x));
                let left = ff.ap(fa).retract();
                let right = OptionF::alt(
                    OptionF::ap(Some(f), Some(x)),
                    OptionF::ap(Some(g), Some(x)),
                );
                prop_assert_eq!(left, right);
            }

            // Distributivity through the free structure, VecF (cartesian target):
            // ap(alt(f, g), xs) == alt(ap(f, xs), ap(g, xs))
            #[test]
            fn ap_distributes_over_alt_vec(xs in prop::collection::vec(any::<i32>(), 0..4)) {
                let f: fn(i32) -> i32 = |a| a.wrapping_add(1);
                let g: fn(i32) -> i32 = |a| a.wrapping_mul(2);
                let ff = FreeAlt::<VecF, fn(i32) -> i32>::lift_f(vec![f])
                    .alt(FreeAlt::lift_f(vec![g]));
                let left = ff.ap(FreeAlt::<VecF, i32>::lift_f(xs.clone())).retract();
                let mut right = VecF::ap(vec![f], xs.clone());
                right.extend(VecF::ap(vec![g], xs));
                prop_assert_eq!(left, right);
            }
    }

    // ---- The defining law -------------------------------------------------
    //
    // `retract(alt(lift_f(fa), lift_f(fb))) == F::alt(fa, fb)` for *effectful*
    // operands — including the ones that carry no value at all (`None`, `[]`),
    // which is where a `retract` that flattenned the branches before the
    // alternative would diverge from `F::alt`.
    //
    // `FreeAlt::retract` interprets into `F`'s own `Alternative`; there is no
    // `fold_map`-with-`NT` route here (the tree's node trait is `F: Alternative`
    // throughout), so the interpreter grid for this construction *is* the
    // instance grid: `OptionF` and `VecF`.
    proptest! {
        #[test]
        fn alt_retract_preserves_effects_option(
            fa in any::<Option<i32>>(),
            fb in any::<Option<i32>>(),
        ) {
            let got = FreeAlt::<OptionF, i32>::lift_f(fa)
                .alt(FreeAlt::lift_f(fb))
                .retract();
            let expect = OptionF::alt(fa, fb);
            prop_assert_eq!(got, expect);
        }

        #[test]
        fn alt_retract_preserves_effects_vec(
            fa in prop::collection::vec(any::<i32>(), 0..4),
            fb in prop::collection::vec(any::<i32>(), 0..4),
        ) {
            let got = FreeAlt::<VecF, i32>::lift_f(fa.clone())
                .alt(FreeAlt::lift_f(fb.clone()))
                .retract();
            let expect = VecF::alt(fa, fb);
            prop_assert_eq!(got, expect);
        }
    }

    // ---- `ap`'s definition, on three instances ----------------------------
    //
    // `retract(ap(ff, fa)) == F::ap(ff.retract(), fa.retract())` — the target's
    // own `ap` over the two *folded* alternatives, which is what `ProductNode`
    // computes. It is the one equation that holds in general: the per-branch
    // form `alt_{i,j} ap(f_i, a_j)` agrees when every branch yields at most one
    // element (sufficient — see the type doc's `[11, 12, 101, 102]` vs
    // `[11, 101, 12, 102]`), and it also agrees when the function branches are
    // singletons or only one argument branch is nonempty.
    //
    // Three instances: `OptionF` (two branches per side), `VecF` with singleton
    // branches, and `VecF` with multi-element branches — the last is where the
    // folded `ap` and the per-branch product interleave differently.
    //
    // The last test is the witness that "≤ 1 element per branch" is not
    // necessary: one function branch, one argument branch of length two.
    proptest! {
        #[test]
        fn ap_retracts_to_target_ap_over_folded_alternatives(
            a in any::<i32>(),
            b in any::<i32>(),
            xs in prop::collection::vec(any::<i32>(), 0..4),
            ys in prop::collection::vec(any::<i32>(), 0..4),
        ) {
            let f: fn(i32) -> i32 = |x| x.wrapping_add(1);
            let g: fn(i32) -> i32 = |x| x.wrapping_mul(2);

            // (1) `OptionF`: two function branches, two argument branches.
            let mk_ff = || {
                FreeAlt::<OptionF, fn(i32) -> i32>::lift_f(Some(f))
                    .alt(FreeAlt::lift_f(Some(g)))
            };
            let mk_fa = || {
                FreeAlt::<OptionF, i32>::lift_f(Some(a))
                    .alt(FreeAlt::lift_f(if b % 2 == 0 { None } else { Some(b) }))
            };
            prop_assert_eq!(
                mk_ff().ap(mk_fa()).retract(),
                OptionF::ap(mk_ff().retract(), mk_fa().retract())
            );

            // (2) `VecF` with singleton branches.
            let mk_ff_single = || {
                FreeAlt::<VecF, fn(i32) -> i32>::lift_f(vec![f])
                    .alt(FreeAlt::lift_f(vec![g]))
            };
            let mk_fa_single = || {
                FreeAlt::<VecF, i32>::lift_f(vec![a]).alt(FreeAlt::lift_f(vec![b]))
            };
            prop_assert_eq!(
                mk_ff_single().ap(mk_fa_single()).retract(),
                VecF::ap(mk_ff_single().retract(), mk_fa_single().retract())
            );

            // (3) `VecF` with multi-element branches on both sides.
            let mk_ff_multi = || FreeAlt::<VecF, fn(i32) -> i32>::lift_f(vec![f, g]);
            let mk_fa_multi = || {
                FreeAlt::<VecF, i32>::lift_f(xs.clone()).alt(FreeAlt::lift_f(ys.clone()))
            };
            prop_assert_eq!(
                mk_ff_multi().ap(mk_fa_multi()).retract(),
                VecF::ap(mk_ff_multi().retract(), mk_fa_multi().retract())
            );
        }
    }

    // The witness that "every branch yields ≤ 1 element" is sufficient but not
    // necessary: ONE function branch holding one function, ONE argument branch
    // holding TWO elements. (R3-3: the old doc claimed "only when".)
    #[test]
    fn ap_singleton_function_branch_agrees_with_per_branch_expansion_over_a_long_argument_branch() {
        fn add10(x: i32) -> i32 {
            x + 10
        }

        let mk_ff = || FreeAlt::<VecF, fn(i32) -> i32>::lift_f(vec![add10 as fn(i32) -> i32]);
        let mk_fa = || FreeAlt::<VecF, i32>::lift_f(vec![1, 2]);

        // The folded form: `VecF::ap` over the two folded sides.
        let folded = mk_ff().ap(mk_fa()).retract();

        // The per-branch form: one `(i, j)` pair covering both arguments.
        let per_branch: Vec<i32> = [1, 2].iter().map(|x| add10(*x)).collect();

        assert_eq!(folded, vec![11, 12]);
        assert_eq!(folded, per_branch);
    }
}
