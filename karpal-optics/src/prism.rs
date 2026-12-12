// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Prisms: read/write access to a single variant of a sum type.

use std::fmt;
use std::sync::Arc;

use crate::fold::Fold;
use crate::optic::Optic;
use crate::review::Review;
use crate::setter::Setter;
use crate::traversal::Traversal;
use karpal_profunctor::choice::Choice;

/// A prism focuses on one variant of a sum type.
///
/// `S` — source type, `T` — modified source type,
/// `A` — focus type (the variant's inner value), `B` — replacement type.
///
/// Where a [`Lens`](crate::Lens) uses [`Strong`](karpal_profunctor::Strong) to
/// decompose products, a Prism uses [`Choice`] to decompose coproducts.
///
/// For simple (monomorphic) prisms, use [`SimplePrism`].
///
/// # Laws
///
/// Let `m` be the constructor's matcher and `build` its builder. For a simple prism
/// (`SimplePrism<S, A>`), with `s: S`, `a: A`:
///
/// 1. ReviewPreview: `prism.preview(&prism.review(a)) == Some(a)`  (`m(build(a)) == Ok(a)`)
/// 2. PreviewReview: `prism.preview(&s) == Some(a) ⟹ prism.review(a) == s`
/// 3. Failure preservation: the matcher's residual is the source itself — for a simple prism,
///    `m(s) == Err(t) ⟹ t == s`. For a polymorphic prism (`S ≠ T`) the residual cannot
///    literally be `s`; the obligation is that the matcher carries the source through
///    *unchanged* — and it has to be checked at each instantiation. A uniform, parametric
///    definition can satisfy the law at one type and fail it at another:
///    `|mut s: Vec<A>| if s.len() == 1 { Ok(s.pop().unwrap()) } else { Err(Vec::new()) }`
///    preserves failure for `A = Infallible` (the only source is `[]`, whose residual is `[]`)
///    and violates it for `A = bool` (`[false, false]` is replaced by `[]`). Uniformity is
///    not a proof.
///
/// Law 3 is what makes `set` and `over` pass an unmatched source through *unchanged*: they
/// return the `Err` residual, and only law 3 says that residual is `s`. A matcher such as
/// `|s: Option<i32>| s.ok_or(Some(99))` satisfies laws 1–2 and violates law 3 — `over(None,
/// |x| x)` would return `Some(99)`. None of the three is enforced.
///
/// **Scope.** The laws are stated per simple instantiation. Coherence of the mixed
/// instantiations of a polymorphic prism is a further obligation — it holds for a
/// parametric family and is not enforced (see [`Lens`](crate::Lens)'s laws).
pub struct Prism<S, T, A, B> {
    /// Attempt to match. `Ok(a)` = matched, `Err(t)` = didn't match (the residual; must be `s` itself — see Laws).
    match_: Arc<dyn Fn(S) -> Result<A, T> + Send + Sync>,
    /// Construct a `T` from the replacement value.
    build: Arc<dyn Fn(B) -> T + Send + Sync>,
}

/// A simple (monomorphic) prism where `S == T` and `A == B`.
pub type SimplePrism<S, A> = Prism<S, S, A, A>;

// Cloning shares the `Arc`s and must not demand `S: Clone` (or any other bound
// on the type parameters), which is why this is hand-written rather than derived.
impl<S, T, A, B> Clone for Prism<S, T, A, B> {
    fn clone(&self) -> Self {
        Self {
            match_: Arc::clone(&self.match_),
            build: Arc::clone(&self.build),
        }
    }
}

impl<S, T, A, B> fmt::Debug for Prism<S, T, A, B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Prism").finish()
    }
}

impl<S, T, A, B> Optic for Prism<S, T, A, B> {}

impl<S, T, A, B> Prism<S, T, A, B> {
    /// Create a prism from a matcher and a builder.
    ///
    /// The matcher returns `Ok(a)` on a match and `Err(t)` (the source, unchanged)
    /// otherwise; the builder constructs a `T` from a replacement `B`. Both
    /// callbacks may capture run-time data. No bound is placed on `S`, `T`, `A`
    /// or `B`.
    pub fn new(
        match_: impl Fn(S) -> Result<A, T> + Send + Sync + 'static,
        build: impl Fn(B) -> T + Send + Sync + 'static,
    ) -> Self {
        Self {
            match_: Arc::new(match_),
            build: Arc::new(build),
        }
    }

    /// Assemble a prism from already-shared callbacks (crate-internal).
    pub(crate) fn from_parts(
        match_: Arc<dyn Fn(S) -> Result<A, T> + Send + Sync>,
        build: Arc<dyn Fn(B) -> T + Send + Sync>,
    ) -> Self {
        Self { match_, build }
    }

    /// Try to extract the focus. Returns `Some(a)` if the variant matches.
    // The matcher consumes `S` so the unmatched branch can return `T` without
    // cloning; `preview` has no use for `T`, so it clones `S` to feed the matcher.
    pub fn preview(&self, s: &S) -> Option<A>
    where
        S: Clone,
    {
        (self.match_)(s.clone()).ok()
    }

    /// Construct a `T` from a replacement value (inject/construct).
    pub fn review(&self, b: B) -> T {
        (self.build)(b)
    }

    /// Replace the focus if the variant matches; otherwise pass through.
    pub fn set(&self, s: S, b: B) -> T {
        match (self.match_)(s) {
            Ok(_) => (self.build)(b),
            Err(t) => t,
        }
    }

    /// Modify the focus if the variant matches; otherwise pass through.
    pub fn over(&self, s: S, f: impl FnOnce(A) -> B) -> T {
        match (self.match_)(s) {
            Ok(a) => (self.build)(f(a)),
            Err(t) => t,
        }
    }

    /// Compose with an inner optic for a deeper focus, yielding a `Prism`.
    ///
    /// The argument is anything that converts into a `Prism<A, B, X, Y>`: a
    /// `Prism` itself, or an [`Iso`](crate::Iso) (which always matches).
    ///
    /// A non-match leaves the source unchanged **when both prisms are lawful**:
    /// the outer matcher's residual passes straight through, and an inner
    /// non-match is rebuilt through the outer builder — the original source
    /// because the inner's residual is then the outer's focus (inner law 3),
    /// which the outer rebuilds to `s` (outer law 2). The composite does not
    /// repair an unlawful inner: whatever residual the inner matcher returns is
    /// rebuilt as-is (see `a_lawful_outer_does_not_repair_an_unlawful_inner`).
    ///
    /// # Law
    ///
    /// Associativity: `(a.then(b)).then(c)` and `a.then(b.then(c))` agree
    /// observationally (same `get`/`set`/`preview`/`get_all`/`over` on every
    /// input) whenever the components satisfy their laws.
    pub fn then<X, Y, I>(self, inner: I) -> Prism<S, T, X, Y>
    where
        I: Into<Prism<A, B, X, Y>>,
        // A closure stored behind `Arc<dyn Fn … + 'static>` that captures a
        // callback whose signature mentions one of these types needs that type
        // to be `'static`.
        S: 'static,
        T: 'static,
        A: 'static,
        B: 'static,
        X: 'static,
        Y: 'static,
    {
        let inner = inner.into();
        let outer_match = self.match_;
        let rebuild_build = Arc::clone(&self.build);
        let outer_build = self.build;
        let inner_match = inner.match_;
        let inner_build = inner.build;
        Prism {
            match_: Arc::new(move |s: S| match (outer_match)(s) {
                Ok(a) => match (inner_match)(a) {
                    Ok(x) => Ok(x),
                    // The inner matcher's residual is a `B`, but the composite's
                    // residual must be a `T`: rebuild the source through the
                    // outer builder. That yields the original `s` when both
                    // prisms are lawful -- the inner residual is the outer focus
                    // `a` (inner law 3), and `review(a) == s` (outer law 2). An
                    // unlawful inner's residual is rebuilt as-is, not repaired.
                    Err(b) => Err((rebuild_build)(b)),
                },
                Err(t) => Err(t),
            }),
            build: Arc::new(move |b: Y| (outer_build)((inner_build)(b))),
        }
    }

    /// Convert to a [`Review`] (write-only, construction).
    pub fn to_review(&self) -> Review<T, B> {
        Review::from_parts(Arc::clone(&self.build))
    }

    /// Convert to a [`Setter`] (modify-only).
    pub fn to_setter(&self) -> Setter<S, T, A, B>
    where
        // Required by the `From` edge this delegates to.
        S: 'static,
        T: 'static,
        A: 'static,
        B: 'static,
    {
        Setter::from(self.clone())
    }

    /// Convert to a [`Traversal`] (0-or-1 element focus).
    // The matcher consumes `S` so the unmatched branch can return `T` without
    // cloning; `to_traversal` has no use for `T`, so it clones `S` per read.
    pub fn to_traversal(&self) -> Traversal<S, T, A, B>
    where
        // Required by the `From` edge this delegates to (`S: Clone` is the
        // matcher-consumes-`S` requirement stated on `preview`).
        S: Clone + 'static,
        T: 'static,
        A: 'static,
        B: 'static,
    {
        Traversal::from(self.clone())
    }

    /// Convert to a [`Fold`] (0-or-1 element, read-only).
    // The matcher consumes `S` so the unmatched branch can return `T` without
    // cloning; `to_fold` has no use for `T`, so it clones `S` per read.
    pub fn to_fold(&self) -> Fold<S, A>
    where
        // Required by the `From` edge this delegates to (`S: Clone` is the
        // matcher-consumes-`S` requirement stated on `preview`).
        S: Clone + 'static,
        T: 'static,
        A: 'static,
    {
        Fold::from(self.clone())
    }

    /// Profunctor encoding: transform a `P<A, B>` into a `P<S, T>` via this prism.
    ///
    /// This connects prisms to the profunctor hierarchy through [`Choice`].
    /// Given any `Choice` profunctor `P` and a value `pab: P<A, B>`,
    /// `transform` produces `P<S, T>` by:
    ///
    /// 1. `right(pab)` lifts to `P<Result<T, A>, Result<T, B>>`
    /// 2. `dimap` pre-composes with `match_` (swapping arms) and post-composes
    ///    with `build` (reassembling)
    ///
    /// The arm-swapping (`Ok→Err`, `Err→Ok` in the pre-composition) is necessary
    /// because `Choice::right` acts on the `Err` branch of `Result`.
    pub fn transform<P: Choice>(&self, pab: P::P<A, B>) -> P::P<S, T>
    where
        // Required by `Choice::right`'s own bounds.
        A: 'static,
        B: 'static,
        T: 'static,
        // Required by `Profunctor::dimap`'s own bounds on the source.
        S: 'static,
    {
        let match_ = Arc::clone(&self.match_);
        let build = Arc::clone(&self.build);
        let right_pab = P::right::<A, B, T>(pab);
        P::dimap(
            move |s: S| match (match_)(s) {
                Ok(a) => Err(a), // focus found → Err arm for Choice::right
                Err(t) => Ok(t), // no match → Ok arm passes through
            },
            move |result: Result<T, B>| match result {
                Ok(t) => t,           // passed through unchanged
                Err(b) => (build)(b), // transformed, rebuild
            },
            right_pab,
        )
    }
}

impl<S, T, A, B> From<Prism<S, T, A, B>> for Review<T, B> {
    fn from(prism: Prism<S, T, A, B>) -> Self {
        Review::from_parts(prism.build)
    }
}

impl<S, T, A, B> From<Prism<S, T, A, B>> for Setter<S, T, A, B>
where
    // The modifier this builds captures the matcher (`S -> Result<A, T>`) and the
    // builder (`B -> T`), so all four types must be `'static`.
    S: 'static,
    T: 'static,
    A: 'static,
    B: 'static,
{
    fn from(prism: Prism<S, T, A, B>) -> Self {
        let match_ = prism.match_;
        let build = prism.build;
        Setter::from_parts(Arc::new(move |s: S, f: &dyn Fn(A) -> B| {
            match (match_)(s) {
                Ok(a) => (build)(f(a)),
                Err(t) => t,
            }
        }))
    }
}

impl<S, T, A, B> From<Prism<S, T, A, B>> for Traversal<S, T, A, B>
where
    // The enumerator this builds captures the matcher and clones `S`; the
    // modifier captures both callbacks. Every type in those signatures must be
    // `'static`, and `S: Clone` is what lets the read path feed the consuming
    // matcher.
    S: Clone + 'static,
    T: 'static,
    A: 'static,
    B: 'static,
{
    fn from(prism: Prism<S, T, A, B>) -> Self {
        let read_match = Arc::clone(&prism.match_);
        let modify_match = prism.match_;
        let build = prism.build;
        Traversal::from_parts(
            Arc::new(move |s: &S| match (read_match)(s.clone()) {
                Ok(a) => vec![a],
                Err(_) => vec![],
            }),
            Arc::new(move |s: S, f: &dyn Fn(A) -> B| match (modify_match)(s) {
                Ok(a) => (build)(f(a)),
                Err(t) => t,
            }),
        )
    }
}

impl<S, T, A, B> From<Prism<S, T, A, B>> for Fold<S, A>
where
    // The enumerator this builds captures the matcher (`S -> Result<A, T>`) and
    // clones `S`; `S`, `T` and `A` must be `'static`, and `S: Clone` is what lets
    // the read path feed the consuming matcher.
    S: Clone + 'static,
    T: 'static,
    A: 'static,
{
    fn from(prism: Prism<S, T, A, B>) -> Self {
        let match_ = prism.match_;
        Fold::from_parts(Arc::new(move |s: &S| match (match_)(s.clone()) {
            Ok(a) => vec![a],
            Err(_) => vec![],
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::iso::{Iso, SimpleIso};
    use karpal_profunctor::{FnP, ForgetF};
    use proptest::prelude::*;

    // Radii are `i64`: every law below is an *equation*, and `0.1 != (0.1 as
    // f32) as f64` would make an exact assertion a lie (F13). An `f64` fixture
    // is fine for behaviour assertions; a law needs exact arithmetic.
    #[derive(Debug, Clone, PartialEq)]
    enum Shape {
        Circle(i64),
        Rectangle(i64, i64),
    }

    fn circle_prism() -> SimplePrism<Shape, i64> {
        Prism::new(
            |s| match s {
                Shape::Circle(r) => Ok(r),
                Shape::Rectangle(w, h) => Err(Shape::Rectangle(w, h)),
            },
            Shape::Circle,
        )
    }

    fn sample_circle() -> Shape {
        Shape::Circle(5)
    }

    fn sample_rect() -> Shape {
        Shape::Rectangle(3, 4)
    }

    // --- Scope of the laws, and what composition does not do (round 3) ---

    /// Law 3 at one instantiation says nothing about it at another: the same
    /// total, parametric singleton-list prism preserves failure for
    /// `Vec<Infallible>` (whose only value is `[]`, residual `[]`) and violates
    /// it for `Vec<bool>` (`[false, false]` becomes `[]`). So "it holds for a
    /// parametric family" is false of the diagonal law; each instantiation owes
    /// its own check. (Round 3, R3-4.)
    #[test]
    fn failure_preservation_is_not_decided_by_parametricity() {
        fn singleton<A, B>() -> Prism<Vec<A>, Vec<B>, A, B> {
            Prism::new(
                |mut s: Vec<A>| {
                    if s.len() == 1 {
                        Ok(s.pop().expect("length checked"))
                    } else {
                        Err(Vec::new())
                    }
                },
                |b| vec![b],
            )
        }
        let empty: SimplePrism<Vec<std::convert::Infallible>, std::convert::Infallible> =
            singleton();
        let only = Vec::new();
        assert_eq!(empty.over(only.clone(), |x| x), only); // law 3 holds: [] -> []

        let bools: SimplePrism<Vec<bool>, bool> = singleton();
        // Laws 1-2 hold here too ...
        for a in [false, true] {
            assert_eq!(bools.preview(&bools.review(a)), Some(a));
            assert_eq!(bools.review(bools.preview(&vec![a]).unwrap()), vec![a]);
        }
        // ... and law 3 fails:
        let s = vec![false, false];
        assert_eq!(bools.preview(&s), None);
        assert_eq!(bools.over(s.clone(), |x| x), Vec::<bool>::new());
        assert_ne!(bools.over(s.clone(), |x| x), s);
    }

    /// A lawful outer prism does not repair an unlawful inner residual. With
    /// `outer = |s: Option<Option<i32>>| s.ok_or(None)` and
    /// `inner = |s: Option<i32>| s.ok_or(Some(99))`, the identity update of
    /// `Some(None)` is `Some(Some(99))`: the inner's arbitrary residual is
    /// rebuilt through the outer builder, as-is. Source preservation in
    /// `Prism::then` needs *both* components lawful. (Round 3, R3-3.)
    #[test]
    fn a_lawful_outer_does_not_repair_an_unlawful_inner() {
        let outer: SimplePrism<Option<Option<i32>>, Option<i32>> =
            Prism::new(|s: Option<Option<i32>>| s.ok_or(None), Some);
        // The outer is lawful at this instantiation:
        let samples = [None, Some(None), Some(Some(3))];
        for s in samples {
            if let Some(a) = outer.preview(&s) {
                assert_eq!(outer.review(a), s); // law 2
            } else {
                assert_eq!(outer.over(s, |x| x), s); // law 3
            }
        }
        let inner: SimplePrism<Option<i32>, i32> =
            Prism::new(|s: Option<i32>| s.ok_or(Some(99)), Some);
        let composite: SimplePrism<Option<Option<i32>>, i32> = outer.then(inner);
        assert_eq!(
            composite.over(Some(None), |x| x),
            Some(Some(99)),
            "the inner's residual, rebuilt -- not the original source"
        );
        assert_eq!(
            composite.over(None, |x| x),
            None,
            "the outer's own miss passes through"
        );
        assert_eq!(composite.over(Some(Some(3)), |x| x + 1), Some(Some(4)));
    }

    // --- Unit tests ---

    #[test]
    fn preview_match() {
        assert_eq!(circle_prism().preview(&sample_circle()), Some(5));
    }

    #[test]
    fn preview_no_match() {
        assert_eq!(circle_prism().preview(&sample_rect()), None);
    }

    #[test]
    fn review() {
        assert_eq!(circle_prism().review(10), Shape::Circle(10));
    }

    #[test]
    fn set_match() {
        assert_eq!(circle_prism().set(sample_circle(), 10), Shape::Circle(10));
    }

    #[test]
    fn set_no_match() {
        assert_eq!(circle_prism().set(sample_rect(), 10), sample_rect());
    }

    #[test]
    fn over_match() {
        assert_eq!(
            circle_prism().over(sample_circle(), |r| r * 2),
            Shape::Circle(10)
        );
    }

    #[test]
    fn over_no_match() {
        assert_eq!(circle_prism().over(sample_rect(), |r| r * 2), sample_rect());
    }

    // --- Capturing prism ---
    //
    // Unit 1's `big_circle_prism(min_radius)` built `Circle` for every radius,
    // so `review` of a radius below the threshold produced a shape the matcher
    // rejected: `preview(review(r)) = None != Some(r)`. It was not a prism.
    // A variant prism chosen at run time is lawful for both choices.

    #[derive(Debug, Clone, PartialEq)]
    enum Either {
        L(i32),
        R(i32),
    }

    fn chosen_variant_prism(first: bool) -> SimplePrism<Either, i32> {
        Prism::new(
            move |e: Either| match e {
                Either::L(x) if first => Ok(x),
                Either::R(x) if !first => Ok(x),
                other => Err(other),
            },
            move |x: i32| {
                if first { Either::L(x) } else { Either::R(x) }
            },
        )
    }

    #[test]
    fn prism_captures_runtime_data() {
        let first = chosen_variant_prism(true);
        assert_eq!(first.preview(&Either::L(5)), Some(5));
        assert_eq!(first.preview(&Either::R(5)), None);
        assert_eq!(first.review(5), Either::L(5));
        assert_eq!(first.set(Either::L(5), 9), Either::L(9));
        assert_eq!(first.set(Either::R(5), 9), Either::R(5));
        assert_eq!(first.over(Either::L(5), |x| x * 2), Either::L(10));

        let second = chosen_variant_prism(false);
        assert_eq!(second.preview(&Either::R(5)), Some(5));
        assert_eq!(second.preview(&Either::L(5)), None);
        assert_eq!(second.review(5), Either::R(5));
        assert_eq!(second.set(Either::R(5), 9), Either::R(9));
        assert_eq!(second.set(Either::L(5), 9), Either::L(5));
        assert_eq!(second.over(Either::R(5), |x| x * 2), Either::R(10));
    }

    #[test]
    fn prism_to_fold_match_and_non_match() {
        let fold = chosen_variant_prism(true).to_fold();
        // A matched source contributes exactly its focus (M5 kills this).
        assert_eq!(fold.get_all(&Either::L(7)), vec![7]);
        assert_eq!(fold.length(&Either::L(7)), 1);
        // A non-matched source contributes nothing.
        assert_eq!(fold.get_all(&Either::R(7)), Vec::<i32>::new());
        assert_eq!(fold.length(&Either::R(7)), 0);
    }

    // --- Prism laws (proptest, exact `i64`) ---

    proptest! {
        // ReviewPreview: preview(review(b)) == Some(b)
        #[test]
        fn law_review_preview(b in any::<i64>()) {
            let prism = circle_prism();
            let s = prism.review(b);
            prop_assert_eq!(prism.preview(&s), Some(b));
        }

        // PreviewReview: if preview(s) == Some(a) then review(a) == s
        #[test]
        fn law_preview_review(r in any::<i64>(), w in any::<i64>(), h in any::<i64>()) {
            let prism = circle_prism();
            for s in [Shape::Circle(r), Shape::Rectangle(w, h)] {
                if let Some(a) = prism.preview(&s) {
                    prop_assert_eq!(prism.review(a), s);
                }
            }
        }

        // OverIdentity: over(s, id) == s, on both variants
        #[test]
        fn law_over_identity_circle(r in any::<i64>()) {
            let prism = circle_prism();
            let s = Shape::Circle(r);
            prop_assert_eq!(prism.over(s.clone(), |x| x), s);
        }

        #[test]
        fn law_over_identity_rect(w in any::<i64>(), h in any::<i64>()) {
            let prism = circle_prism();
            let s = Shape::Rectangle(w, h);
            prop_assert_eq!(prism.over(s.clone(), |x| x), s);
        }

        // Failure preservation (law 3): a non-matching source is returned unchanged.
        #[test]
        fn law_failure_preservation(w in any::<i64>(), h in any::<i64>()) {
            let prism = circle_prism();
            let s = Shape::Rectangle(w, h);
            prop_assert_eq!(prism.set(s.clone(), 15), s.clone());
            prop_assert_eq!(prism.over(s.clone(), |r| r * 10), s);
        }

        // The capturing fixture is an instance too: all three laws, both
        // run-time choices.
        #[test]
        fn capturing_prism_satisfies_the_laws(
            first in any::<bool>(),
            x in any::<i32>(),
            y in any::<i32>(),
        ) {
            let prism = chosen_variant_prism(first);

            // Law 1 (ReviewPreview).
            let built = prism.review(y);
            prop_assert_eq!(prism.preview(&built), Some(y));

            // Law 2 (PreviewReview) on both variants of a generated source.
            for s in [Either::L(x), Either::R(x)] {
                if let Some(a) = prism.preview(&s) {
                    prop_assert_eq!(prism.review(a), s.clone());
                }
            }

            // Law 3 (failure preservation): the unmatched variant passes
            // through *unchanged*.
            let other = if first { Either::R(x) } else { Either::L(x) };
            prop_assert_eq!(prism.set(other.clone(), y), other.clone());
            prop_assert_eq!(prism.over(other.clone(), |v| v.wrapping_add(1)), other);
        }
    }

    // --- Exhaustive corner enumeration over the full `u8` domain ---

    #[derive(Debug, Clone, PartialEq)]
    enum ByteEither {
        L(u8),
        R(u8),
    }

    fn exhaustive_byte_prism(first: bool) -> SimplePrism<ByteEither, u8> {
        Prism::new(
            move |e: ByteEither| match e {
                ByteEither::L(x) if first => Ok(x),
                ByteEither::R(x) if !first => Ok(x),
                other => Err(other),
            },
            move |x: u8| {
                if first {
                    ByteEither::L(x)
                } else {
                    ByteEither::R(x)
                }
            },
        )
    }

    /// ReviewPreview over all 256 replacements; PreviewReview, failure
    /// preservation and `set` over all 512 sources × all 256 replacements, for
    /// both run-time choices.
    #[test]
    fn exhaustive_u8_prism_laws() {
        for first in [true, false] {
            let prism = exhaustive_byte_prism(first);
            for a in 0..=255u8 {
                assert_eq!(prism.preview(&prism.review(a)), Some(a), "law 1 at {a}");
            }
            for n in 0..=255u8 {
                for s in [ByteEither::L(n), ByteEither::R(n)] {
                    match prism.preview(&s) {
                        Some(a) => {
                            assert_eq!(prism.review(a), s, "law 2 at {s:?}");
                            for b in 0..=255u8 {
                                assert_eq!(prism.set(s.clone(), b), prism.review(b));
                            }
                        }
                        None => {
                            // Law 3: the residual is the source itself.
                            for b in [0u8, 1, 127, 128, 254, 255] {
                                assert_eq!(prism.set(s.clone(), b), s, "law 3 at {s:?}");
                            }
                            assert_eq!(prism.over(s.clone(), |v| v.wrapping_add(1)), s);
                        }
                    }
                }
            }
        }
    }

    // --- FnP / ForgetF integration ---

    #[test]
    fn transform_fnp_match() {
        let double: Box<dyn Fn(i64) -> i64> = Box::new(|r| r * 2);
        let transform_fn = circle_prism().transform::<FnP>(double);
        assert_eq!(transform_fn(sample_circle()), Shape::Circle(10));
    }

    #[test]
    fn transform_fnp_no_match() {
        let double: Box<dyn Fn(i64) -> i64> = Box::new(|r| r * 2);
        let transform_fn = circle_prism().transform::<FnP>(double);
        assert_eq!(transform_fn(sample_rect()), sample_rect());
    }

    /// The read-only interpreter: `wander`/`right` summarize the matched focus
    /// and contribute nothing on a non-match.
    #[test]
    fn transform_forget_reads_the_matched_focus() {
        let show: Box<dyn Fn(i64) -> String> = Box::new(|r| r.to_string());
        let read = circle_prism().transform::<ForgetF<String>>(show);
        assert_eq!(read(sample_circle()), "5");
        assert_eq!(read(sample_rect()), "");
    }

    // --- Composition ---

    #[derive(Debug, Clone, PartialEq)]
    enum Leaf {
        Value(i32),
        Nil,
    }

    #[derive(Debug, Clone, PartialEq)]
    enum Middle {
        Cell(Leaf),
        Nil,
    }

    #[derive(Debug, Clone, PartialEq)]
    enum Root {
        Branch(Middle),
        Nil,
    }

    fn branch_prism() -> SimplePrism<Root, Middle> {
        Prism::new(
            |r| match r {
                Root::Branch(m) => Ok(m),
                Root::Nil => Err(Root::Nil),
            },
            Root::Branch,
        )
    }

    fn cell_prism() -> SimplePrism<Middle, Leaf> {
        Prism::new(
            |m| match m {
                Middle::Cell(l) => Ok(l),
                Middle::Nil => Err(Middle::Nil),
            },
            Middle::Cell,
        )
    }

    fn value_prism() -> SimplePrism<Leaf, i32> {
        Prism::new(
            |l| match l {
                Leaf::Value(v) => Ok(v),
                Leaf::Nil => Err(Leaf::Nil),
            },
            Leaf::Value,
        )
    }

    fn sample_root() -> Root {
        Root::Branch(Middle::Cell(Leaf::Value(7)))
    }

    #[test]
    fn prism_then_prism_two_deep() {
        let prism = branch_prism().then(cell_prism());
        assert_eq!(prism.preview(&sample_root()), Some(Leaf::Value(7)));
        // The composite builder runs *both* builders (M12 kills this).
        assert_eq!(prism.review(Leaf::Value(7)), sample_root());
        assert_eq!(prism.over(Root::Nil, |l| l), Root::Nil);
    }

    #[test]
    fn prism_then_prism_three_deep() {
        let prism = branch_prism().then(cell_prism()).then(value_prism());
        assert_eq!(prism.preview(&sample_root()), Some(7));
        assert_eq!(prism.review(7), sample_root());
        assert_eq!(
            prism.set(sample_root(), 9),
            Root::Branch(Middle::Cell(Leaf::Value(9)))
        );

        // Non-match at the outermost level.
        assert_eq!(prism.preview(&Root::Nil), None);
        assert_eq!(prism.set(Root::Nil, 9), Root::Nil);

        // Non-match in the middle.
        let middle_miss = Root::Branch(Middle::Nil);
        assert_eq!(prism.preview(&middle_miss), None);
        assert_eq!(prism.set(middle_miss.clone(), 9), middle_miss);

        // Non-match at the innermost level.
        let leaf_miss = Root::Branch(Middle::Cell(Leaf::Nil));
        assert_eq!(prism.preview(&leaf_miss), None);
        assert_eq!(prism.set(leaf_miss.clone(), 9), leaf_miss);
    }

    #[test]
    fn prism_then_is_associative() {
        let a = branch_prism();
        let b = cell_prism();
        let c = value_prism();
        let left = a.clone().then(b.clone()).then(c.clone());
        let right = a.then(b.then(c));

        for s in [sample_root(), Root::Nil, Root::Branch(Middle::Nil)] {
            assert_eq!(left.preview(&s), right.preview(&s));
            assert_eq!(left.set(s.clone(), 9), right.set(s.clone(), 9));
            assert_eq!(left.over(s.clone(), |v| v + 1), right.over(s, |v| v + 1));
        }
        assert_eq!(left.review(4), right.review(4));
    }

    /// Exact: wrapping successor on `i64` (the previous inner "iso" here was
    /// `|r| *r as i64` / `|n| n as f64`, which loses the fractional part).
    fn wrapping_succ_iso() -> SimpleIso<i64, i64> {
        Iso::new(|n: &i64| n.wrapping_add(1), |n: i64| n.wrapping_sub(1))
    }

    #[test]
    fn prism_then_accepts_iso_inner() {
        let prism = circle_prism().then(wrapping_succ_iso());

        assert_eq!(prism.preview(&sample_circle()), Some(6));
        assert_eq!(prism.review(6), Shape::Circle(5));
        assert_eq!(prism.set(sample_circle(), 9), Shape::Circle(8));
        assert_eq!(prism.set(sample_rect(), 9), sample_rect());
    }

    // --- Teeth: one violator per prism law ---

    mod law_teeth {
        use super::*;

        /// ReviewPreview-only: a prism that never matches. Law 1 fails, law 2 is
        /// vacuous (nothing matches), law 3 holds (the residual is the source).
        #[test]
        fn review_preview_violator_is_caught() {
            let never = Prism::new(|s: Option<i32>| Err::<i32, _>(s), Some);
            assert_ne!(never.preview(&never.review(3)), Some(3));
            assert_eq!(never.preview(&never.review(3)), None);
            for s in [Some(1), None] {
                // Law 2 is vacuous; law 3 holds.
                if let Some(a) = never.preview(&s) {
                    assert_eq!(never.review(a), s);
                }
                assert_eq!(never.over(s, |x| x), s);
            }
        }

        /// PreviewReview-only: the matcher accepts *both* variants while the
        /// builder constructs only one. Law 1 holds, law 3 is vacuous (the
        /// matcher never returns a residual), law 2 fails.
        #[test]
        fn preview_review_violator_is_caught() {
            let lopsided = Prism::new(
                |e: Either| match e {
                    Either::L(x) | Either::R(x) => Ok(x),
                },
                Either::L,
            );
            // Law 1 holds ...
            assert_eq!(lopsided.preview(&lopsided.review(4)), Some(4));
            // ... law 2 fails ...
            assert_eq!(lopsided.preview(&Either::R(4)), Some(4));
            assert_ne!(lopsided.review(4), Either::R(4));
            // ... and the pass-through `over` no longer preserves a source.
            assert_eq!(lopsided.over(Either::R(1), |x| x), Either::L(1));
        }

        /// Failure-preservation-only: the matcher's residual is not the source.
        /// Laws 1–2 hold; law 3 fails, and `over` shows it.
        #[test]
        fn failure_preservation_violator_is_caught() {
            let dodgy = Prism::new(|s: Option<i32>| s.ok_or(Some(99)), Some);
            // Laws 1 and 2 hold.
            assert_eq!(dodgy.preview(&dodgy.review(1)), Some(1));
            assert_eq!(dodgy.review(1), Some(1));
            assert_eq!(dodgy.over(Some(1), |x| x), Some(1));
            // Law 3 fails: the residual is Some(99), not the source None.
            assert_eq!(dodgy.over(None, |x| x), Some(99));
            assert_ne!(dodgy.over(None, |x| x), None);
        }
    }

    // --- Evaluation-count probe (F12) ---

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

        probe("law_review_preview", any::<i64>(), |b: i64| {
            let prism = circle_prism();
            prism.preview(&prism.review(b)) == Some(b)
        });
        probe(
            "law_preview_review",
            (any::<i64>(), any::<i64>(), any::<i64>()),
            |(r, w, h): (i64, i64, i64)| {
                let prism = circle_prism();
                [Shape::Circle(r), Shape::Rectangle(w, h)]
                    .into_iter()
                    .all(|s| match prism.preview(&s) {
                        Some(a) => prism.review(a) == s,
                        None => true,
                    })
            },
        );
        probe("law_over_identity_circle", any::<i64>(), |r: i64| {
            let prism = circle_prism();
            let s = Shape::Circle(r);
            prism.over(s.clone(), |x| x) == s
        });
        probe(
            "law_over_identity_rect",
            (any::<i64>(), any::<i64>()),
            |(w, h): (i64, i64)| {
                let prism = circle_prism();
                let s = Shape::Rectangle(w, h);
                prism.over(s.clone(), |x| x) == s
            },
        );
        probe(
            "law_failure_preservation",
            (any::<i64>(), any::<i64>()),
            |(w, h): (i64, i64)| {
                let prism = circle_prism();
                let s = Shape::Rectangle(w, h);
                prism.set(s.clone(), 15) == s
            },
        );
        probe(
            "capturing_prism_satisfies_the_laws",
            (any::<bool>(), any::<i32>(), any::<i32>()),
            |(first, x, y): (bool, i32, i32)| {
                let prism = chosen_variant_prism(first);
                let other = if first { Either::R(x) } else { Either::L(x) };
                prism.preview(&prism.review(y)) == Some(y) && prism.set(other.clone(), y) == other
            },
        );
    }
}
