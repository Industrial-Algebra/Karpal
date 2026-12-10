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
///    `m(s) == Err(t) ⟹ t == s`.
///
/// Law 3 is what makes `set` and `over` pass an unmatched source through *unchanged*: they
/// return the `Err` residual, and only law 3 says that residual is `s`. A matcher such as
/// `|s: Option<i32>| s.ok_or(Some(99))` satisfies laws 1–2 and violates law 3 — `over(None,
/// |x| x)` would return `Some(99)`. None of the three is enforced.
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
    /// A non-match leaves the source unchanged: the outer matcher's residual
    /// passes straight through, and an inner non-match is rebuilt through the
    /// outer builder — the original source for a lawful outer prism (law 2).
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
                    // outer builder, which is the original `s` for a lawful
                    // outer prism (law 2, `preview(s) = Some(a) ⟹ review(a) = s`).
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
    use crate::iso::Iso;
    use karpal_profunctor::FnP;
    use proptest::prelude::*;

    #[derive(Debug, Clone, PartialEq)]
    enum Shape {
        Circle(f64),
        Rectangle(f64, f64),
    }

    fn circle_prism() -> SimplePrism<Shape, f64> {
        Prism::new(
            |s| match s {
                Shape::Circle(r) => Ok(r),
                Shape::Rectangle(w, h) => Err(Shape::Rectangle(w, h)),
            },
            Shape::Circle,
        )
    }

    fn sample_circle() -> Shape {
        Shape::Circle(5.0)
    }

    fn sample_rect() -> Shape {
        Shape::Rectangle(3.0, 4.0)
    }

    // --- Unit tests ---

    #[test]
    fn preview_match() {
        let prism = circle_prism();
        assert_eq!(prism.preview(&sample_circle()), Some(5.0));
    }

    #[test]
    fn preview_no_match() {
        let prism = circle_prism();
        assert_eq!(prism.preview(&sample_rect()), None);
    }

    #[test]
    fn review() {
        let prism = circle_prism();
        assert_eq!(prism.review(10.0), Shape::Circle(10.0));
    }

    #[test]
    fn set_match() {
        let prism = circle_prism();
        assert_eq!(prism.set(sample_circle(), 10.0), Shape::Circle(10.0));
    }

    #[test]
    fn set_no_match() {
        let prism = circle_prism();
        assert_eq!(prism.set(sample_rect(), 10.0), sample_rect());
    }

    #[test]
    fn over_match() {
        let prism = circle_prism();
        assert_eq!(
            prism.over(sample_circle(), |r| r * 2.0),
            Shape::Circle(10.0)
        );
    }

    #[test]
    fn over_no_match() {
        let prism = circle_prism();
        assert_eq!(prism.over(sample_rect(), |r| r * 2.0), sample_rect());
    }

    // --- Capturing prism ---

    fn big_circle_prism(min_radius: f64) -> SimplePrism<Shape, f64> {
        Prism::new(
            move |s| match s {
                Shape::Circle(r) if r >= min_radius => Ok(r),
                Shape::Circle(r) => Err(Shape::Circle(r)),
                Shape::Rectangle(w, h) => Err(Shape::Rectangle(w, h)),
            },
            Shape::Circle,
        )
    }

    #[test]
    fn prism_captures_runtime_data() {
        let big = big_circle_prism(4.9);
        assert_eq!(big.preview(&Shape::Circle(5.0)), Some(5.0));
        assert_eq!(big.preview(&Shape::Circle(3.0)), None);

        let small = big_circle_prism(2.0);
        assert_eq!(small.preview(&Shape::Circle(3.0)), Some(3.0));
    }

    // --- Prism laws (proptest) ---

    // Use bounded, finite f64 to avoid NaN/infinity
    fn finite_f64() -> impl Strategy<Value = f64> {
        (-1e6f64..1e6f64).prop_filter("finite", |v| v.is_finite())
    }

    // ReviewPreview: preview(review(b)) == Some(b)
    proptest! {
        #[test]
        fn law_review_preview(b in finite_f64()) {
            let prism = circle_prism();
            let s = prism.review(b);
            prop_assert_eq!(prism.preview(&s), Some(b));
        }
    }

    // PreviewReview: if preview(s) == Some(a) then review(a) == s
    proptest! {
        #[test]
        fn law_preview_review(r in finite_f64()) {
            let prism = circle_prism();
            let s = Shape::Circle(r);
            if let Some(a) = prism.preview(&s) {
                prop_assert_eq!(prism.review(a), s);
            }
        }
    }

    // OverIdentity: over(s, id) == s
    proptest! {
        #[test]
        fn law_over_identity_circle(r in finite_f64()) {
            let prism = circle_prism();
            let s = Shape::Circle(r);
            prop_assert_eq!(prism.over(s.clone(), |x| x), s);
        }

        #[test]
        fn law_over_identity_rect(w in finite_f64(), h in finite_f64()) {
            let prism = circle_prism();
            let s = Shape::Rectangle(w, h);
            prop_assert_eq!(prism.over(s.clone(), |x| x), s);
        }
    }

    // Failure preservation (law 3): a non-matching source is returned unchanged.
    proptest! {
        #[test]
        fn law_failure_preservation(w in finite_f64(), h in finite_f64()) {
            let prism = circle_prism();
            let s = Shape::Rectangle(w, h);
            prop_assert_eq!(prism.set(s.clone(), 1.5), s.clone());
            prop_assert_eq!(prism.over(s.clone(), |r| r * 10.0), s);
        }
    }

    // Law 3 is a precondition on the matcher, not a property of the type: a
    // matcher whose residual is not the source passes laws 1–2 and breaks
    // `over`'s pass-through.
    #[test]
    fn failure_preservation_is_an_obligation_not_enforced() {
        let dodgy = Prism::new(|s: Option<i32>| s.ok_or(Some(99)), Some);
        assert_eq!(dodgy.over(None, |x| x), Some(99));
        assert_eq!(dodgy.over(Some(1), |x| x), Some(1));
    }

    // --- FnP integration ---

    #[test]
    fn transform_fnp_match() {
        let prism = circle_prism();
        let double: Box<dyn Fn(f64) -> f64> = Box::new(|r| r * 2.0);
        let transform_fn = prism.transform::<FnP>(double);
        assert_eq!(transform_fn(sample_circle()), Shape::Circle(10.0));
    }

    #[test]
    fn transform_fnp_no_match() {
        let prism = circle_prism();
        let double: Box<dyn Fn(f64) -> f64> = Box::new(|r| r * 2.0);
        let transform_fn = prism.transform::<FnP>(double);
        assert_eq!(transform_fn(sample_rect()), sample_rect());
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

    #[test]
    fn prism_then_accepts_iso_inner() {
        let iso = Iso::new(|r: &f64| *r as i64, |n: i64| n as f64);
        let prism = circle_prism().then(iso);

        assert_eq!(prism.preview(&sample_circle()), Some(5));
        assert_eq!(prism.review(6), Shape::Circle(6.0));
        assert_eq!(prism.set(sample_circle(), 9), Shape::Circle(9.0));
        assert_eq!(prism.set(sample_rect(), 9), sample_rect());
    }
}
