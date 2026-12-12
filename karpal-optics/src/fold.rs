// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Folds: read-only optics over zero or more foci.

use std::fmt;
use std::sync::Arc;

use crate::optic::Optic;
use karpal_core::Monoid;

/// A read-only multi-focus optic.
///
/// Like a [`Traversal`](crate::Traversal) but without the ability to modify.
///
/// # Laws
///
/// `get_all` is a pure, total, ordered, finite enumeration, and `fold_map` folds exactly
/// that enumeration, from the left. Two facts say so, for every lawful `Monoid` `R`:
///
/// 1. Enumeration: `fold_map(&s, |a| vec![a]) == get_all(&s)`, in the `Vec<A>` monoid.
///    `Vec<A>` is the free monoid on the foci and its concatenation is not commutative, so
///    this one equation pins which foci are folded and in which order.
/// 2. Homomorphism: `fold_map` respects every monoid homomorphism `h: R -> Q` (a function
///    with `h(R::empty()) == Q::empty()` and `h(x.combine(y)) == h(x).combine(h(y))`):
///    `h(fold_map(&s, f)) == fold_map(&s, |a| h(f(a)))`.
///
/// Together they fix `fold_map` on every `f`: "fold `f` over a list" is a monoid
/// homomorphism `Vec<A> -> R`, so apply 2 to it and then 1 - `fold_map(&s, f)` is the left
/// fold of `f` over `get_all(&s)`.
///
/// If `R` is *commutative*, the fold also splits pointwise:
///
/// `fold_map(&s, |a| f(a).combine(g(a))) == fold_map(&s, f).combine(fold_map(&s, g))`.
///
/// Without commutativity that equation is false: for `String` with foci `[1, 2]`,
/// `f(a) = "<a>"` and `g(a) = "[a]"`, the left side is `"<1>[1]<2>[2]"` and the right
/// side is `"<1><2>[1][2]"`.
///
/// `any`, `all`, `find` and `length` are derived from `get_all`.
pub struct Fold<S, A> {
    #[allow(clippy::type_complexity)]
    fold_fn: Arc<dyn Fn(&S) -> Vec<A> + Send + Sync>,
}

// Cloning shares the `Arc` and must not demand `S: Clone` (or any other bound on
// the type parameters), which is why this is hand-written rather than derived.
impl<S, A> Clone for Fold<S, A> {
    fn clone(&self) -> Self {
        Self {
            fold_fn: Arc::clone(&self.fold_fn),
        }
    }
}

impl<S, A> fmt::Debug for Fold<S, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Fold").finish()
    }
}

impl<S, A> Optic for Fold<S, A> {}

impl<S, A> Fold<S, A> {
    /// Create a fold from an enumeration function.
    ///
    /// The callback may capture run-time data; no bound is placed on `S` or `A`.
    pub fn new(fold_fn: impl Fn(&S) -> Vec<A> + Send + Sync + 'static) -> Self {
        Self {
            fold_fn: Arc::new(fold_fn),
        }
    }

    /// Assemble a fold from an already-shared callback (crate-internal).
    #[allow(clippy::type_complexity)]
    pub(crate) fn from_parts(fold_fn: Arc<dyn Fn(&S) -> Vec<A> + Send + Sync>) -> Self {
        Self { fold_fn }
    }

    /// Enumerate the foci of `s`, in order.
    pub fn get_all(&self, s: &S) -> Vec<A> {
        (self.fold_fn)(s)
    }

    /// Map each focus to a monoid value and combine them.
    pub fn fold_map<R: Monoid>(&self, s: &S, f: impl Fn(A) -> R) -> R {
        (self.fold_fn)(s)
            .into_iter()
            .map(&f)
            .fold(R::empty(), |acc, r| acc.combine(r))
    }

    /// Check if any focus satisfies a predicate.
    pub fn any(&self, s: &S, f: impl Fn(&A) -> bool) -> bool {
        (self.fold_fn)(s).iter().any(&f)
    }

    /// Check if all foci satisfy a predicate.
    pub fn all(&self, s: &S, f: impl Fn(&A) -> bool) -> bool {
        (self.fold_fn)(s).iter().all(&f)
    }

    /// Find the first focus satisfying a predicate.
    pub fn find(&self, s: &S, f: impl Fn(&A) -> bool) -> Option<A> {
        (self.fold_fn)(s).into_iter().find(|a| f(a))
    }

    /// Count the number of foci.
    pub fn length(&self, s: &S) -> usize {
        (self.fold_fn)(s).len()
    }

    /// Compose with another fold for deeper read-only access.
    ///
    /// The argument is anything that converts into a `Fold<A, Y>` — a `Fold`,
    /// or a [`Getter`](crate::Getter), a [`Lens`](crate::Lens),
    /// [`Prism`](crate::Prism) or [`Iso`](crate::Iso) converted with `to_fold`.
    ///
    /// # Law
    ///
    /// Associativity: `(a.then(b)).then(c)` and `a.then(b.then(c))` agree
    /// observationally (same `get`/`set`/`preview`/`get_all`/`over` on every
    /// input) whenever the components satisfy their laws.
    pub fn then<B, I>(self, inner: I) -> Fold<S, B>
    where
        I: Into<Fold<A, B>>,
        // A closure stored behind `Arc<dyn Fn … + 'static>` that captures a
        // callback whose signature mentions one of these types needs that type
        // to be `'static`.
        S: 'static,
        A: 'static,
        B: 'static,
    {
        let inner = inner.into();
        let outer_fn = self.fold_fn;
        let inner_fn = inner.fold_fn;
        Fold {
            fold_fn: Arc::new(move |s: &S| {
                (outer_fn)(s)
                    .into_iter()
                    .flat_map(|a| (inner_fn)(&a))
                    .collect()
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use karpal_core::Semigroup;
    use proptest::prelude::*;

    fn vec_fold() -> Fold<Vec<i32>, i32> {
        Fold::new(|v: &Vec<i32>| v.clone())
    }

    fn nested_vec_fold() -> Fold<Vec<Vec<i32>>, Vec<i32>> {
        Fold::new(|v: &Vec<Vec<i32>>| v.clone())
    }

    fn triply_nested_vec_fold() -> Fold<Vec<Vec<Vec<i32>>>, Vec<Vec<i32>>> {
        Fold::new(|v: &Vec<Vec<Vec<i32>>>| v.clone())
    }

    #[test]
    fn fold_get_all() {
        let fold = vec_fold();
        assert_eq!(fold.get_all(&vec![1, 2, 3]), vec![1, 2, 3]);
    }

    #[test]
    fn fold_map_sum() {
        let fold = vec_fold();
        let sum: i32 = fold.fold_map(&vec![1, 2, 3], |x| x);
        assert_eq!(sum, 6);
    }

    #[test]
    fn fold_map_string() {
        let fold = vec_fold();
        let result: String = fold.fold_map(&vec![1, 2, 3], |x| x.to_string());
        assert_eq!(result, "123");
    }

    #[test]
    fn fold_any() {
        let fold = vec_fold();
        assert!(fold.any(&vec![1, 2, 3], |x| *x > 2));
        assert!(!fold.any(&vec![1, 2, 3], |x| *x > 5));
    }

    #[test]
    fn fold_all() {
        let fold = vec_fold();
        assert!(fold.all(&vec![1, 2, 3], |x| *x > 0));
        assert!(!fold.all(&vec![1, 2, 3], |x| *x > 1));
    }

    #[test]
    fn fold_find() {
        let fold = vec_fold();
        assert_eq!(fold.find(&vec![1, 2, 3], |x| *x > 1), Some(2));
        assert_eq!(fold.find(&vec![1, 2, 3], |x| *x > 5), None);
    }

    #[test]
    fn fold_length() {
        let fold = vec_fold();
        assert_eq!(fold.length(&vec![1, 2, 3]), 3);
        assert_eq!(fold.length(&Vec::<i32>::new()), 0);
    }

    #[test]
    fn fold_from_traversal() {
        use crate::traversal::Traversal;
        let trav = Traversal::new(
            |v: &Vec<i32>| v.clone(),
            |v: Vec<i32>, f: &dyn Fn(i32) -> i32| v.into_iter().map(f).collect::<Vec<_>>(),
        );
        let fold = trav.to_fold();
        assert_eq!(fold.get_all(&vec![1, 2, 3]), vec![1, 2, 3]);
    }

    #[test]
    fn fold_from_lens() {
        use crate::lens::Lens;

        #[derive(Clone)]
        struct Point {
            x: i32,
        }
        let lens = Lens::new(|p: &Point| p.x, |_p: Point, x| Point { x });
        let fold = lens.to_fold();
        assert_eq!(fold.get_all(&Point { x: 42 }), vec![42]);
    }

    #[test]
    fn fold_from_getter() {
        use crate::getter::Getter;

        let getter = Getter::new(|v: &Vec<i32>| v.len());
        let fold = getter.to_fold();
        assert_eq!(fold.get_all(&vec![1, 2, 3]), vec![3]);
    }

    // --- Composition ---

    #[test]
    fn fold_then_fold_two_deep() {
        let composed = nested_vec_fold().then(vec_fold());
        let data = vec![vec![1, 2], vec![3]];
        assert_eq!(composed.get_all(&data), vec![1, 2, 3]);
        assert_eq!(composed.length(&data), 3);
    }

    #[test]
    fn fold_then_fold_three_deep() {
        let composed = triply_nested_vec_fold()
            .then(nested_vec_fold())
            .then(vec_fold());
        let data = vec![vec![vec![1, 2], vec![3]], vec![]];
        assert_eq!(composed.get_all(&data), vec![1, 2, 3]);
        assert_eq!(composed.find(&data, |x| *x > 2), Some(3));
    }

    #[test]
    fn fold_then_is_associative() {
        let a = triply_nested_vec_fold();
        let b = nested_vec_fold();
        let c = vec_fold();
        let left = a.clone().then(b.clone()).then(c.clone());
        let right = a.then(b.then(c));

        let data = vec![vec![vec![1, 2], vec![3]], vec![]];
        assert_eq!(left.get_all(&data), right.get_all(&data));
        assert_eq!(
            left.fold_map(&data, |x| x.to_string()),
            right.fold_map(&data, |x| x.to_string())
        );
    }

    #[test]
    fn fold_then_accepts_getter_to_fold() {
        use crate::getter::Getter;

        let outer = nested_vec_fold();
        let length_getter = Getter::new(|v: &Vec<i32>| v.len());
        let composed = outer.then(length_getter.to_fold());

        let data = vec![vec![1, 2], vec![3]];
        assert_eq!(composed.get_all(&data), vec![2, 1]);
    }
    // --- Ordering (M1) and the derived readers on composed folds ---

    #[test]
    fn fold_then_preserves_outer_then_inner_order() {
        let composed = nested_vec_fold().then(vec_fold());
        // Distinguishable elements in an order that a sorted or an
        // inner-then-outer enumeration would change.
        let data = vec![vec![5, 6], vec![1], vec![7, 8]];
        assert_eq!(composed.get_all(&data), vec![5, 6, 1, 7, 8]);

        let three = triply_nested_vec_fold()
            .then(nested_vec_fold())
            .then(vec_fold());
        let deep = vec![vec![vec![9, 10], vec![2]], vec![vec![11]]];
        assert_eq!(three.get_all(&deep), vec![9, 10, 2, 11]);
    }

    #[test]
    fn fold_map_on_composed_fold() {
        let composed = nested_vec_fold().then(vec_fold());
        let data = vec![vec![1, 2], vec![3]];
        // Left monoidal fold over the flattened enumeration.
        let sum: i32 = composed.fold_map(&data, |x| x);
        assert_eq!(sum, 6);
        let text: String = composed.fold_map(&data, |x| x.to_string());
        assert_eq!(text, "123");
    }

    #[test]
    fn fold_any_all_find_on_composed_folds() {
        let two = nested_vec_fold().then(vec_fold());
        let data = vec![vec![1, 2], vec![3]];

        assert!(two.any(&data, |x| *x == 3));
        assert!(!two.any(&data, |x| *x > 3));
        assert!(two.all(&data, |x| *x > 0));
        assert!(!two.all(&data, |x| *x > 1));
        assert_eq!(two.find(&data, |x| *x > 1), Some(2));
        assert_eq!(two.find(&data, |x| *x > 9), None);

        let three = triply_nested_vec_fold()
            .then(nested_vec_fold())
            .then(vec_fold());
        let deep = vec![vec![vec![4, 5], vec![6]], vec![]];
        assert!(three.any(&deep, |x| *x == 6));
        assert!(!three.any(&deep, |x| *x == 7));
        assert!(three.all(&deep, |x| *x >= 4));
        assert!(!three.all(&deep, |x| *x > 4));
        assert_eq!(three.find(&deep, |x| *x == 5), Some(5));
        assert_eq!(three.find(&deep, |x| *x == 7), None);
    }

    // --- The `fold_map` morphism law, on two instances ---

    /// Every generated value stays within `-1_000..=1_000`, so no `combine` on
    /// the way can overflow: at most twelve terms, each at most `1_000 * 1_000 +
    /// 1_000` in magnitude. The bound is deliberate. These two tests are about
    /// `fold_map`, not about the `Monoid for i32` instance's overflow policy — and
    /// that policy differs between the published `karpal-core` 0.9.1 (checked
    /// addition, which panics in a debug build) and the audited branch (wrapping).
    /// A packaged `karpal-optics` resolves the published core, and with unbounded
    /// `i32` these two tests fail there for a reason that is not theirs.
    fn bounded_i32() -> proptest::strategy::BoxedStrategy<i32> {
        (-1_000i32..=1_000).boxed()
    }

    proptest! {
        /// `fold_map(&s, |a| f(a).combine(g(a)))` is
        /// `fold_map(&s, f).combine(fold_map(&s, g))` — over the additive
        /// monoid on `i32`.
        #[test]
        fn law_fold_map_morphism_i32(
            v in prop::collection::vec(bounded_i32(), 0..12),
            add in bounded_i32(),
            mul in bounded_i32(),
        ) {
            let fold = vec_fold();
            let f = move |x: i32| x.wrapping_mul(mul);
            let g = move |x: i32| x.wrapping_add(add);
            let lhs: i32 = fold.fold_map(&v, move |a| f(a).combine(g(a)));
            let rhs: i32 = fold.fold_map(&v, f).combine(fold.fold_map(&v, g));
            prop_assert_eq!(lhs, rhs);
        }

        /// The same law on a *composed* fold (a second instance on a second
        /// structure), still over the additive `i32` monoid.
        #[test]
        fn law_fold_map_morphism_composed_fold(
            v in prop::collection::vec(bounded_i32(), 0..12),
            add in bounded_i32(),
            mul in bounded_i32(),
        ) {
            let composed = nested_vec_fold().then(vec_fold());
            let data: Vec<Vec<i32>> = v.chunks(3).map(<[i32]>::to_vec).collect();
            let f = move |x: i32| x.wrapping_mul(mul);
            let g = move |x: i32| x.wrapping_add(add);
            let lhs: i32 = composed.fold_map(&data, move |a| f(a).combine(g(a)));
            let rhs: i32 = composed.fold_map(&data, f).combine(composed.fold_map(&data, g));
            prop_assert_eq!(lhs, rhs);
        }
    }

    /// The documented equation is **false for a non-commutative lawful monoid**
    /// (`String` under concatenation), and this test exhibits it: the left side
    /// interleaves `f`/`g` per focus, the right side concatenates all `f`s
    /// then all `g`s. Reported as a defect in the type's `# Laws` section —
    /// the equation needs a commutativity caveat (or the structure-level
    /// statement `fold_map(s ++ t, f) == fold_map(s, f) ++ fold_map(t, f)`).
    #[test]
    fn fold_map_morphism_needs_a_commutative_monoid() {
        let fold = vec_fold();
        let v = vec![1, 2];
        let f = |x: i32| format!("<{x}>");
        let g = |x: i32| format!("[{x}]");
        let lhs: String = fold.fold_map(&v, move |a| f(a).combine(g(a)));
        let rhs: String = fold.fold_map(&v, f).combine(fold.fold_map(&v, g));
        assert_eq!(lhs, "<1>[1]<2>[2]");
        assert_eq!(rhs, "<1><2>[1][2]");
        assert_ne!(lhs, rhs);
    }

    /// THE enumeration law, stated once: `fold_map` folds exactly `get_all`'s
    /// foci, from the left. `Vec<A>` is the free monoid on the foci and its
    /// concatenation is not commutative, so this pins the foci *and* the order.
    fn assert_enumeration_law<S, A: Clone + PartialEq + std::fmt::Debug>(fold: &Fold<S, A>, s: &S) {
        assert_eq!(fold.fold_map(s, |a| vec![a]), fold.get_all(s));
    }

    proptest! {
        #[test]
        fn law_fold_map_is_the_left_fold_of_get_all(v in prop::collection::vec(any::<i32>(), 0..12)) {
            assert_enumeration_law(&vec_fold(), &v);
        }

        /// On a fold whose foci are themselves lists (the enumeration is flattened).
        #[test]
        fn law_fold_map_is_the_left_fold_of_get_all_nested(
            v in prop::collection::vec(any::<i32>(), 0..12),
        ) {
            let data: Vec<Vec<i32>> = v.chunks(3).map(<[i32]>::to_vec).collect();
            assert_enumeration_law(&nested_vec_fold(), &data);
        }

        /// On a two-deep composed fold - `then` must enumerate outer-then-inner.
        #[test]
        fn law_fold_map_is_the_left_fold_of_get_all_two_deep(
            v in prop::collection::vec(any::<i32>(), 0..12),
        ) {
            let composed = nested_vec_fold().then(vec_fold());
            let data: Vec<Vec<i32>> = v.chunks(3).map(<[i32]>::to_vec).collect();
            assert_enumeration_law(&composed, &data);
        }

        /// On a three-deep composed fold.
        #[test]
        fn law_fold_map_is_the_left_fold_of_get_all_three_deep(
            v in prop::collection::vec(any::<i32>(), 0..12),
        ) {
            let composed = triply_nested_vec_fold()
                .then(nested_vec_fold())
                .then(vec_fold());
            let data: Vec<Vec<Vec<i32>>> = v
                .chunks(3)
                .map(<[i32]>::to_vec)
                .collect::<Vec<_>>()
                .chunks(2)
                .map(<[Vec<i32>]>::to_vec)
                .collect();
            assert_enumeration_law(&composed, &data);
        }

        /// Through the `Lens -> Fold` edge: a single focus, the lens's.
        #[test]
        fn law_fold_map_is_the_left_fold_of_get_all_from_lens(x in any::<i32>()) {
            use crate::lens::Lens;

            #[derive(Clone)]
            struct Point {
                x: i32,
            }
            let fold = Lens::new(|p: &Point| p.x, |_p: Point, x| Point { x }).to_fold();
            assert_enumeration_law(&fold, &Point { x });
        }

        /// Through the `Prism -> Fold` edge: one focus on a match, none on a miss.
        #[test]
        fn law_fold_map_is_the_left_fold_of_get_all_from_prism(x in any::<i64>()) {
            use crate::prism::Prism;

            #[derive(Clone, Debug, PartialEq)]
            enum Shape {
                Circle(i64),
                Rectangle(i64, i64),
            }
            let fold = Prism::new(
                |s| match s {
                    Shape::Circle(r) => Ok(r),
                    other => Err(other),
                },
                Shape::Circle,
            )
            .to_fold();
            assert_eq!(fold.get_all(&Shape::Circle(x)), vec![x]);
            assert_enumeration_law(&fold, &Shape::Circle(x));
            assert_enumeration_law(&fold, &Shape::Rectangle(x, x));
        }

        /// Through the `Traversal -> Fold` edge.
        #[test]
        fn law_fold_map_is_the_left_fold_of_get_all_from_traversal(
            v in prop::collection::vec(any::<i32>(), 0..12),
        ) {
            use crate::traversal::Traversal;
            let trav = Traversal::new(
                |v: &Vec<i32>| v.clone(),
                |v: Vec<i32>, f: &dyn Fn(i32) -> i32| v.into_iter().map(f).collect::<Vec<_>>(),
            );
            assert_enumeration_law(&trav.to_fold(), &v);
        }
    }

    // Law 2 as now stated - unconditional: `fold_map` respects every monoid
    // homomorphism. `String` under concatenation is *not* commutative, so this is
    // the case the pointwise equation does not cover.
    proptest! {
        #[test]
        fn law_fold_map_respects_a_homomorphism(v in prop::collection::vec(any::<char>(), 0..12)) {
            let fold = Fold::<Vec<char>, char>::new(|v: &Vec<char>| v.clone());
            let f = |c: char| format!("a{c}b");
            let h = |s: String| s.to_uppercase();
            let lhs: String = fold.fold_map(&v, |c| h(f(c)));
            let rhs: String = h(fold.fold_map(&v, f));
            prop_assert_eq!(lhs, rhs);
        }

        /// Second instance, second codomain: `Vec<char> -> String` by `collect` is a
        /// monoid homomorphism, and `Vec<char>` under concatenation is not commutative.
        #[test]
        fn law_fold_map_respects_a_homomorphism_into_another_monoid(
            v in prop::collection::vec(any::<char>(), 0..12),
        ) {
            let fold = Fold::<Vec<char>, char>::new(|v: &Vec<char>| v.clone());
            let f = |c: char| vec!['<', c, '>'];
            let lhs: String = fold.fold_map(&v, |c| f(c).into_iter().collect());
            let rhs: String = fold.fold_map(&v, f).into_iter().collect();
            prop_assert_eq!(lhs, rhs);
        }

        /// Third instance, on a composed fold.
        #[test]
        fn law_fold_map_respects_a_homomorphism_composed_fold(
            v in prop::collection::vec(any::<char>(), 0..12),
        ) {
            let composed = Fold::<Vec<Vec<char>>, Vec<char>>::new(|v| v.clone())
                .then(Fold::<Vec<char>, char>::new(|v| v.clone()));
            let data: Vec<Vec<char>> = v.chunks(3).map(<[char]>::to_vec).collect();
            let f = |c: char| format!("a{c}b");
            let h = |s: String| s.to_uppercase();
            let lhs: String = composed.fold_map(&data, |c| h(f(c)));
            let rhs: String = h(composed.fold_map(&data, f));
            prop_assert_eq!(lhs, rhs);
        }
    }

    /// Evaluation-count probe, not a gate: counts the inputs each inline law body below
    /// *evaluates* — not the real law tests (which contain no conditional skips, so
    /// evaluation = assertion today). 100% is expected; a regeneration check, not coverage.
    #[test]
    #[ignore = "measurement probe; run with --ignored --nocapture"]
    fn law_evaluation_count_report() {
        use proptest::test_runner::{Config, TestRunner};
        use std::cell::Cell;

        fn probe<S: Strategy, F>(name: &'static str, strategy: S, law: F)
        where
            F: Fn(S::Value) -> bool,
        {
            let cases = Cell::new(0u32);
            let asserted = Cell::new(0u32);
            let mut runner = TestRunner::new(Config {
                cases: 4096,
                ..Config::default()
            });
            let _ = runner.run(&strategy, |v| {
                cases.set(cases.get() + 1);
                let _held = law(v);
                asserted.set(asserted.get() + 1);
                Ok(())
            });
            let rate = 100.0 * f64::from(asserted.get()) / f64::from(cases.get());
            println!(
                "{name}: {}/{} evaluated = {rate:.1}%",
                asserted.get(),
                cases.get()
            );
        }

        probe(
            "law_fold_map_morphism_i32",
            (
                prop::collection::vec(any::<i32>(), 0..12),
                any::<i32>(),
                any::<i32>(),
            ),
            |(v, add, mul): (Vec<i32>, i32, i32)| {
                let fold = vec_fold();
                let f = move |x: i32| x.wrapping_mul(mul);
                let g = move |x: i32| x.wrapping_add(add);
                fold.fold_map(&v, move |a| f(a).combine(g(a)))
                    == fold.fold_map(&v, f).combine(fold.fold_map(&v, g))
            },
        );
        probe(
            "law_fold_map_morphism_composed_fold",
            (
                prop::collection::vec(any::<i32>(), 0..12),
                any::<i32>(),
                any::<i32>(),
            ),
            |(v, add, mul): (Vec<i32>, i32, i32)| {
                let composed = nested_vec_fold().then(vec_fold());
                let data: Vec<Vec<i32>> = v.chunks(3).map(<[i32]>::to_vec).collect();
                let f = move |x: i32| x.wrapping_mul(mul);
                let g = move |x: i32| x.wrapping_add(add);
                composed.fold_map(&data, move |a| f(a).combine(g(a)))
                    == composed
                        .fold_map(&data, f)
                        .combine(composed.fold_map(&data, g))
            },
        );
    }

    mod law_teeth {
        use super::*;
        use karpal_core::{Monoid, Semigroup};

        /// A deliberately **unlawful** monoid: `combine` is `a * b + 1`, with
        /// wrapping arithmetic so that it is total on `i32`. It is not
        /// associative — `(a ∘ b) ∘ c` is `abc + c + 1` and `a ∘ (b ∘ c)` is
        /// `abc + a + 1` (mod 2^32), which differ whenever `a ≠ c` — and `0`
        /// is not its identity (`0 ∘ b = 1`). The `fold_map` morphism law is a
        /// theorem for *lawful* monoids, so the only way to exhibit a failure
        /// is to break the monoid side.
        #[derive(Debug, Clone, Copy, PartialEq)]
        struct BadMonoid(i32);

        impl Semigroup for BadMonoid {
            fn combine(self, other: Self) -> Self {
                BadMonoid(self.0.wrapping_mul(other.0).wrapping_add(1))
            }
        }

        impl Monoid for BadMonoid {
            fn empty() -> Self {
                BadMonoid(0)
            }
        }

        #[test]
        fn fold_map_morphism_violator_is_caught() {
            let fold = vec_fold();
            let v = vec![1, 2, 3];
            let f = |x: i32| BadMonoid(x);
            let g = |x: i32| BadMonoid(x * 2);
            let lhs: BadMonoid = fold.fold_map(&v, move |a| f(a).combine(g(a)));
            let rhs: BadMonoid = fold.fold_map(&v, f).combine(fold.fold_map(&v, g));
            assert_ne!(
                lhs, rhs,
                "the morphism law is a theorem for lawful monoids only"
            );
        }

        /// The fixture's arithmetic at the corners, asserted rather than
        /// trusted (round 5, R5-4): with `*` and `+` checked instead of
        /// wrapping, this test panics -- so a corner is exactly where the
        /// claim "total on `i32`" would be found false.
        #[test]
        fn bad_monoid_corners_wrap_as_claimed() {
            let c = |a: i32, b: i32| BadMonoid(a).combine(BadMonoid(b)).0;
            assert_eq!(c(i32::MAX, i32::MAX), 2);
            assert_eq!(c(i32::MIN, -1), i32::MIN + 1);
            assert_eq!(c(i32::MIN, i32::MAX), i32::MIN + 1);

            // Associativity fails where the products wrap, on the same
            // witnesses `(a ∘ b) ∘ c` and `a ∘ (b ∘ c)` the docs name.
            let both = |a: i32, b: i32, c: i32| {
                (
                    BadMonoid(a).combine(BadMonoid(b)).combine(BadMonoid(c)).0,
                    BadMonoid(a).combine(BadMonoid(b).combine(BadMonoid(c))).0,
                )
            };
            assert_eq!(both(i32::MIN, i32::MAX, 1), (i32::MIN + 2, 1));
            assert_eq!(both(i32::MAX, i32::MIN, -1), (i32::MIN, 0));
            assert_eq!(both(i32::MIN, -1, i32::MAX), (0, 1));
            // ... and well inside the range, where nothing wraps.
            assert_eq!(both(1, 2, 3), (10, 8));
        }
    }
}
