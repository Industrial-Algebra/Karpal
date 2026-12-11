// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Isomorphisms: invertible conversions, and the weakest optic of the family.

use std::fmt;
use std::sync::Arc;

use crate::fold::Fold;
use crate::getter::Getter;
use crate::lens::Lens;
use crate::optic::Optic;
use crate::prism::Prism;
use crate::review::Review;
use crate::setter::Setter;
use crate::traversal::Traversal;
use karpal_profunctor::Profunctor;

/// An isomorphism witnesses that `S` and `A` are "the same" structure.
///
/// Only requires [`Profunctor`] — the weakest constraint of any optic, and the
/// reason an `Iso` converts into every other family (see [`Iso::to_lens`],
/// [`Iso::to_prism`], [`Iso::to_traversal`], [`Iso::to_getter`],
/// [`Iso::to_review`], [`Iso::to_setter`] and [`Iso::to_fold`]). An `Iso` may
/// therefore stand in for any family it converts into, which is what makes
/// `X ∘ Iso = X` hold in the cross-family table of the crate docs.
///
/// `S` — source, `T` — modified source, `A` — focus, `B` — replacement.
///
/// # Laws
///
/// For a simple iso (`SimpleIso<S, A>`), with `s: S`, `a: A`:
///
/// 1. `iso.review(iso.get(&s)) == s`
/// 2. `iso.get(&iso.review(a)) == a`
///
/// A polymorphic iso (`S ≠ T`, `A ≠ B`) must be one coherent family of isomorphisms: every
/// instantiation at `S == T`, `A == B` satisfies both equations.
///
/// **Scope.** The equations are stated per simple instantiation. Coherence of the *mixed*
/// instantiations is a further obligation: it holds for a parametric family — callbacks that
/// never inspect their type parameters — and is not enforced (with `'static` type parameters
/// a callback can read `TypeId`; [`Lens`]'s laws carry a compiled demonstration).
/// The crate neither states equations for mixed instantiations nor tests them. `set`, `over` and `transform`
/// are defined from `get`/`review` and inherit them. The representation enforces neither
/// equation — `new` trusts its caller.
pub struct Iso<S, T, A, B> {
    forward: Arc<dyn Fn(&S) -> A + Send + Sync>,
    backward: Arc<dyn Fn(B) -> T + Send + Sync>,
}

/// A simple (monomorphic) iso where `S == T` and `A == B`.
pub type SimpleIso<S, A> = Iso<S, S, A, A>;

// Cloning shares the `Arc`s; it must not demand `S: Clone` (or any other bound on
// the type parameters), which is why this is hand-written rather than derived —
// `#[derive(Clone)]` would add `S: Clone, T: Clone, A: Clone, B: Clone`.
impl<S, T, A, B> Clone for Iso<S, T, A, B> {
    fn clone(&self) -> Self {
        Self {
            forward: Arc::clone(&self.forward),
            backward: Arc::clone(&self.backward),
        }
    }
}

impl<S, T, A, B> fmt::Debug for Iso<S, T, A, B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Iso").finish()
    }
}

impl<S, T, A, B> Optic for Iso<S, T, A, B> {}

impl<S, T, A, B> Iso<S, T, A, B> {
    /// Create an iso from a forward (`S -> A`) and a backward (`B -> T`) function.
    ///
    /// Both callbacks may capture run-time data; neither is required to be a
    /// `fn` pointer. No bound is placed on `S`, `T`, `A` or `B`.
    pub fn new(
        forward: impl Fn(&S) -> A + Send + Sync + 'static,
        backward: impl Fn(B) -> T + Send + Sync + 'static,
    ) -> Self {
        Self {
            forward: Arc::new(forward),
            backward: Arc::new(backward),
        }
    }

    /// Extract the focus from a source.
    pub fn get(&self, s: &S) -> A {
        (self.forward)(s)
    }

    /// Construct a source from a focus value (the reverse direction).
    pub fn review(&self, b: B) -> T {
        (self.backward)(b)
    }

    /// Set the focus, discarding the old value.
    ///
    /// An iso ignores the source: the focus determines the result completely.
    pub fn set(&self, _s: S, b: B) -> T {
        (self.backward)(b)
    }

    /// Modify the focus.
    pub fn over(&self, s: S, f: impl FnOnce(A) -> B) -> T {
        (self.backward)(f((self.forward)(&s)))
    }

    /// Compose with an inner iso for a deeper isomorphism.
    ///
    /// The argument is anything that converts into an `Iso<A, B, X, Y>` — an
    /// `Iso` itself (via `std`'s blanket `From<T> for T`).
    ///
    /// # Law
    ///
    /// Associativity: `(a.then(b)).then(c)` and `a.then(b.then(c))` agree
    /// observationally (same `get`/`set`/`preview`/`get_all`/`over` on every
    /// input) whenever the components satisfy their laws.
    pub fn then<X, Y, I>(self, inner: I) -> Iso<S, T, X, Y>
    where
        I: Into<Iso<A, B, X, Y>>,
        // The composed closures capture both directions, and their signatures
        // mention all six types; a callback stored behind `Arc<dyn Fn … +
        // 'static>` needs the types it mentions to be `'static`.
        S: 'static,
        T: 'static,
        A: 'static,
        B: 'static,
        X: 'static,
        Y: 'static,
    {
        let inner = inner.into();
        let outer_forward = Arc::clone(&self.forward);
        let inner_forward = Arc::clone(&inner.forward);
        let outer_backward = self.backward;
        let inner_backward = inner.backward;
        Iso {
            forward: Arc::new(move |s: &S| (inner_forward)(&(outer_forward)(s))),
            backward: Arc::new(move |b: Y| (outer_backward)((inner_backward)(b))),
        }
    }

    /// Profunctor encoding: transform a `P<A, B>` into a `P<S, T>`.
    ///
    /// Only requires `Profunctor` — no `Strong` or `Choice` needed.
    pub fn transform<P: Profunctor>(&self, pab: P::P<A, B>) -> P::P<S, T>
    where
        // Required by `Profunctor::dimap`'s own bounds.
        A: 'static,
        B: 'static,
        // A closure stored behind `Arc<dyn Fn … + 'static>` that captures a
        // callback whose signature mentions `S` (resp. `T`) needs that type to
        // be `'static` as well.
        S: 'static,
        T: 'static,
    {
        let fwd = Arc::clone(&self.forward);
        let bwd = Arc::clone(&self.backward);
        P::dimap(move |s: S| (fwd)(&s), move |b: B| (bwd)(b), pab)
    }

    /// Convert to a [`Traversal`] with a single focus.
    pub fn to_traversal(&self) -> Traversal<S, T, A, B>
    where
        // Required by the `From` edge this delegates to.
        S: 'static,
        T: 'static,
        A: 'static,
        B: 'static,
    {
        Traversal::from(self.clone())
    }

    /// Convert to a [`Lens`].
    ///
    /// The iso is a lens whose setter ignores the source: setting a focus is
    /// just the backward direction.
    pub fn to_lens(&self) -> Lens<S, T, A, B>
    where
        // Required by the `From` edge this delegates to.
        T: 'static,
        B: 'static,
    {
        Lens::from(self.clone())
    }

    /// Convert to a [`Prism`] that always matches.
    ///
    /// Lawful at every simple instantiation: `preview(review(b)) =
    /// Some(forward(backward(b))) = Some(b)` by law 2, and `review(a) =
    /// backward(a) = backward(forward(s)) = s` by law 1. It always matches, so
    /// failure preservation is vacuous.
    pub fn to_prism(&self) -> Prism<S, T, A, B>
    where
        // Required by the `From` edge this delegates to.
        S: 'static,
        A: 'static,
    {
        Prism::from(self.clone())
    }

    /// Convert to a [`Getter`] (read-only, discards the backward direction).
    pub fn to_getter(&self) -> Getter<S, A> {
        Getter::from_parts(Arc::clone(&self.forward))
    }

    /// Convert to a [`Review`] (write-only, discards the forward direction).
    pub fn to_review(&self) -> Review<T, B> {
        Review::from_parts(Arc::clone(&self.backward))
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

    /// Convert to a [`Fold`] (single-element).
    pub fn to_fold(&self) -> Fold<S, A>
    where
        // Required by the `From` edge this delegates to.
        S: 'static,
        A: 'static,
    {
        Fold::from(self.clone())
    }
}

impl<S, T, A, B> From<Iso<S, T, A, B>> for Traversal<S, T, A, B>
where
    // Both closures this builds capture the forward and the backward callback,
    // so every type appearing in their signatures must be `'static`.
    S: 'static,
    T: 'static,
    A: 'static,
    B: 'static,
{
    fn from(iso: Iso<S, T, A, B>) -> Self {
        let fwd = Arc::clone(&iso.forward);
        let modify_fwd = Arc::clone(&iso.forward);
        let bwd = iso.backward;
        Traversal::from_parts(
            Arc::new(move |s: &S| vec![(fwd)(s)]),
            Arc::new(move |s: S, f: &dyn Fn(A) -> B| (bwd)(f((modify_fwd)(&s)))),
        )
    }
}

impl<S, T, A, B> From<Iso<S, T, A, B>> for Lens<S, T, A, B>
where
    // The setter this builds captures the backward callback (`B -> T`), so `T`
    // and `B` must be `'static` (the getter is the forward `Arc` moved as-is).
    T: 'static,
    B: 'static,
{
    fn from(iso: Iso<S, T, A, B>) -> Self {
        let bwd = iso.backward;
        Lens::from_parts(iso.forward, Arc::new(move |_s: S, b: B| (bwd)(b)))
    }
}

impl<S, T, A, B> From<Iso<S, T, A, B>> for Prism<S, T, A, B>
where
    // The matcher this builds captures the forward callback (`&S -> A`), so `S`
    // and `A` must be `'static` (the builder is the backward `Arc` moved as-is).
    S: 'static,
    A: 'static,
{
    fn from(iso: Iso<S, T, A, B>) -> Self {
        let fwd = iso.forward;
        Prism::from_parts(Arc::new(move |s: S| Ok((fwd)(&s))), iso.backward)
    }
}

impl<S, T, A, B> From<Iso<S, T, A, B>> for Getter<S, A> {
    fn from(iso: Iso<S, T, A, B>) -> Self {
        Getter::from_parts(iso.forward)
    }
}

impl<S, T, A, B> From<Iso<S, T, A, B>> for Review<T, B> {
    fn from(iso: Iso<S, T, A, B>) -> Self {
        Review::from_parts(iso.backward)
    }
}

impl<S, T, A, B> From<Iso<S, T, A, B>> for Setter<S, T, A, B>
where
    // The modifier this builds captures both directions, so every type appearing
    // in their signatures must be `'static`.
    S: 'static,
    T: 'static,
    A: 'static,
    B: 'static,
{
    fn from(iso: Iso<S, T, A, B>) -> Self {
        let fwd = Arc::clone(&iso.forward);
        let bwd = iso.backward;
        Setter::from_parts(Arc::new(move |s: S, f: &dyn Fn(A) -> B| {
            (bwd)(f((fwd)(&s)))
        }))
    }
}

impl<S, T, A, B> From<Iso<S, T, A, B>> for Fold<S, A>
where
    // The enumerator this builds captures the forward callback (`&S -> A`), so
    // `S` and `A` must be `'static`.
    S: 'static,
    A: 'static,
{
    fn from(iso: Iso<S, T, A, B>) -> Self {
        let fwd = iso.forward;
        Fold::from_parts(Arc::new(move |s: &S| vec![(fwd)(s)]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use karpal_profunctor::{FnP, ForgetF};
    use proptest::prelude::*;

    // ---------------------------------------------------------------------
    // Fixtures — every one an exact isomorphism.
    //
    // F13: the four fixtures this module used to carry were not isomorphisms.
    // `string_bytes_iso` unwrapped in the backward direction (partial),
    // `celsius_fahrenheit_iso` lost precision on every conversion
    // (`review(get(0.1)) = 0.09999999999999984`), and the two `i32 ↔ f64`
    // "isos" used `as` (so `review(3.14) = 3`, and `get(review(x)) ≠ x`).
    // ---------------------------------------------------------------------

    /// Exact, polymorphic: `(A, B) ↔ (B, A)`.
    #[allow(clippy::type_complexity)]
    fn swap_iso<A: Clone + 'static, B: Clone + 'static>() -> Iso<(A, B), (A, B), (B, A), (B, A)> {
        Iso::new(
            |p: &(A, B)| (p.1.clone(), p.0.clone()),
            |p: (B, A)| (p.1, p.0),
        )
    }

    /// Exact: `String ↔ Vec<char>`.
    fn chars_iso() -> SimpleIso<String, Vec<char>> {
        Iso::new(
            |s: &String| s.chars().collect(),
            |v: Vec<char>| v.into_iter().collect(),
        )
    }

    /// Exact on `u8`: wrapping successor ↔ wrapping predecessor.
    fn succ_iso() -> SimpleIso<u8, u8> {
        Iso::new(|b: &u8| b.wrapping_add(1), |b: u8| b.wrapping_sub(1))
    }

    /// Capturing, and lawful for **every** captured offset because the
    /// arithmetic wraps: `n ↦ n + k` is a bijection on `i32` at the bounds too.
    /// (Unit 1's capturing fixture used `+`/`-`, which overflows there.)
    fn offset_iso(offset: i32) -> SimpleIso<i32, i32> {
        Iso::new(
            move |n: &i32| n.wrapping_add(offset),
            move |n: i32| n.wrapping_sub(offset),
        )
    }

    /// Exact: wrapping negation (an involution on `i32`, `i32::MIN` included).
    fn neg_iso() -> SimpleIso<i32, i32> {
        Iso::new(|n: &i32| n.wrapping_neg(), |n: i32| n.wrapping_neg())
    }

    // --- Behaviour ---

    #[test]
    fn iso_get() {
        assert_eq!(offset_iso(7).get(&3), 10);
    }

    #[test]
    fn iso_review() {
        assert_eq!(offset_iso(7).review(10), 3);
    }

    #[test]
    fn iso_over() {
        // forward 0 → 10, add 18 → 28, backward → 18.
        assert_eq!(offset_iso(10).over(0, |n| n + 18), 18);
    }

    #[test]
    fn iso_set() {
        // An iso ignores the old focus: setting 32 is `32 - 7 = 25`.
        assert_eq!(offset_iso(7).set(999, 32), 25);
    }

    #[test]
    fn iso_transform_fnp() {
        let upper: Box<dyn Fn(Vec<char>) -> Vec<char>> =
            Box::new(|cs: Vec<char>| cs.into_iter().flat_map(char::to_uppercase).collect());
        let f = chars_iso().transform::<FnP>(upper);
        assert_eq!(f("hello".to_string()), "HELLO".to_string());
    }

    #[test]
    fn iso_transform_forget() {
        let summarise: Box<dyn Fn(Vec<char>) -> String> =
            Box::new(|cs: Vec<char>| cs.into_iter().collect());
        let f = chars_iso().transform::<ForgetF<String>>(summarise);
        assert_eq!(f("hello".to_string()), "hello");
    }

    #[test]
    fn iso_captures_runtime_data() {
        assert_eq!(offset_iso(7).get(&3), 10);
        assert_eq!(offset_iso(7).review(10), 3);
        assert_eq!(offset_iso(-7).get(&3), -4);
        assert_eq!(offset_iso(-7).review(-4), 3);
    }

    #[test]
    fn iso_to_lens() {
        let lens = chars_iso().to_lens();
        assert_eq!(lens.get(&"hi".to_string()), vec!['h', 'i']);
        assert_eq!(lens.set("x".to_string(), vec!['a', 'b']), "ab");
    }

    #[test]
    fn iso_to_prism_review_preview() {
        let prism = chars_iso().to_prism();
        let b = vec!['a', 'b'];
        assert_eq!(prism.preview(&prism.review(b.clone())), Some(b));
    }

    #[test]
    fn iso_to_prism_matches_everything() {
        let prism = offset_iso(7).to_prism();
        assert_eq!(prism.preview(&3), Some(10));
        assert_eq!(prism.review(10), 3);
        assert_eq!(prism.set(999, 32), 25);
    }

    #[test]
    fn iso_to_prism_over_matches_lens() {
        let iso = chars_iso();
        let prism = iso.to_prism();
        let lens = iso.to_lens();
        let upper = |cs: Vec<char>| {
            cs.into_iter()
                .flat_map(char::to_uppercase)
                .collect::<Vec<char>>()
        };
        let s = "hi".to_string();
        assert_eq!(prism.over(s.clone(), upper), lens.over(s, upper));
    }

    #[test]
    fn iso_to_traversal_single_focus() {
        let trav = chars_iso().to_traversal();
        // Reader: exactly one focus, the forward image.
        assert_eq!(trav.get_all(&"hi".to_string()), vec![vec!['h', 'i']]);
        // Updater: the backward image of the modified focus.
        assert_eq!(trav.over("hi".to_string(), |v| v[..1].to_vec()), "h");
        assert_eq!(trav.over("hi".to_string(), |_| vec!['z']), "z");
    }

    #[test]
    fn iso_to_getter() {
        assert_eq!(
            chars_iso().to_getter().get(&"hi".to_string()),
            vec!['h', 'i']
        );
    }

    #[test]
    fn iso_to_review() {
        assert_eq!(chars_iso().to_review().review(vec!['a', 'b']), "ab");
    }

    #[test]
    fn iso_to_setter() {
        let setter = offset_iso(10).to_setter();
        assert_eq!(setter.over(0, |n| n + 18), 18);
        assert_eq!(setter.set(5, 32), 22);
    }

    #[test]
    fn iso_to_fold() {
        let fold = offset_iso(10).to_fold();
        // Reader enumerates exactly the forward image (M3 kills this).
        assert_eq!(fold.get_all(&100), vec![110]);
        assert_eq!(fold.length(&100), 1);
    }

    // --- Composition ---

    #[test]
    fn iso_then_iso_two_deep() {
        let iso = offset_iso(3).then(neg_iso());
        // forward = -(n + 3); backward = -(b) - 3.
        assert_eq!(iso.get(&1), -4);
        assert_eq!(iso.review(-4), 1);
        assert_eq!(iso.set(1000, -4), 1);
    }

    #[test]
    fn iso_then_iso_three_deep() {
        let iso = offset_iso(3).then(neg_iso()).then(offset_iso(10));
        // forward = -(n + 3) + 10; backward = -((b - 10)) - 3.
        assert_eq!(iso.get(&1), 6);
        assert_eq!(iso.review(6), 1);
        assert_eq!(iso.over(1, |n| n + 1), 0);
    }

    #[test]
    fn iso_then_is_associative() {
        let a = offset_iso(3);
        let b = neg_iso();
        let c = offset_iso(10);
        let left = a.clone().then(b.clone()).then(c.clone());
        let right = a.then(b.then(c));

        for n in [-1i32, 0, 1, i32::MAX, i32::MIN] {
            assert_eq!(left.get(&n), right.get(&n));
            assert_eq!(left.review(n), right.review(n));
        }
    }

    // --- Laws (F12: every generated case asserts) ---

    proptest! {
        // Law 1: review(get(s)) == s. `[a-zA-Z0-9]{0,24}` is always valid, so
        // there is no skip (the pre-change rate was 11.2% — see the mutants file).
        #[test]
        fn law_roundtrip_forward_backward(s in "[a-zA-Z0-9]{0,24}") {
            let iso = chars_iso();
            prop_assert_eq!(iso.review(iso.get(&s)), s);
        }

        // Law 2: get(review(a)) == a, over arbitrary chars (not just ASCII).
        #[test]
        fn law_roundtrip_backward_forward(v in prop::collection::vec(any::<char>(), 0..24)) {
            let iso = chars_iso();
            prop_assert_eq!(iso.get(&iso.review(v.clone())), v);
        }

        // Law 1 and 2 on a second instance: u8, wrapping successor.
        #[test]
        fn law_roundtrip_succ(b in any::<u8>()) {
            let iso = succ_iso();
            prop_assert_eq!(iso.review(iso.get(&b)), b);
            prop_assert_eq!(iso.get(&iso.review(b)), b);
        }

        // Law 1 and 2 on a third instance: the polymorphic swap.
        #[test]
        fn law_roundtrip_swap(a in any::<i64>(), b in any::<u8>()) {
            let iso = swap_iso::<i64, u8>();
            let p = (a, b);
            prop_assert_eq!(iso.review(iso.get(&p)), p);
            let q = (b, a);
            prop_assert_eq!(iso.get(&iso.review(q)), q);
        }

        // The capturing fixture is an instance too, for every captured offset
        // (including i32::MIN, where `+`/`-` would overflow).
        #[test]
        fn capturing_iso_satisfies_the_laws(n in any::<i32>(), offset in any::<i32>()) {
            let iso = offset_iso(offset);
            prop_assert_eq!(iso.review(iso.get(&n)), n);
            prop_assert_eq!(iso.get(&iso.review(n)), n);
        }
    }

    // --- Exhaustive corner enumeration (the domain is 256 wide) ---

    #[test]
    fn exhaustive_u8_iso_roundtrip() {
        let iso = succ_iso();
        for b in 0u8..=255 {
            assert_eq!(iso.review(iso.get(&b)), b, "law 1 at {b}");
            assert_eq!(iso.get(&iso.review(b)), b, "law 2 at {b}");
        }
        // And the offset fixture at the i32 bounds.
        for offset in [0i32, 1, -1, i32::MAX, i32::MIN] {
            let iso = offset_iso(offset);
            for n in [i32::MIN, i32::MIN + 1, -1, 0, 1, i32::MAX - 1, i32::MAX] {
                assert_eq!(iso.review(iso.get(&n)), n, "offset {offset} at {n}");
                assert_eq!(iso.get(&iso.review(n)), n, "offset {offset} at {n}");
            }
        }
    }

    // --- Teeth: an unlawful instance is caught ---

    mod law_teeth {
        use super::*;

        /// Roundtrip violator: `review(get(n)) = n + 3`.
        #[test]
        fn roundtrip_violator_is_caught() {
            let iso = Iso::new(|n: &i32| n.wrapping_add(1), |n: i32| n.wrapping_add(2));
            for n in [0i32, 1, -1, i32::MAX, i32::MIN] {
                assert_ne!(iso.review(iso.get(&n)), n);
                assert_ne!(iso.get(&iso.review(n)), n);
            }
        }

        /// The two laws are separable, even for total callbacks — across types
        /// of different cardinality. `Iso<(), bool>` (forward `false`, backward
        /// `()`) satisfies law 1 universally and fails law 2 at `true`;
        /// `Iso<bool, ()>` does the reverse. (An earlier comment here called the
        /// equations "converses" and one-law-only violators "impossible"; that was
        /// false — found in round 2.)
        #[test]
        // The focus type is `unit`: passing that value through is the witness.
        #[allow(clippy::unit_arg)]
        fn the_two_roundtrip_laws_are_independent() {
            let law1_only: SimpleIso<(), bool> = Iso::new(|_: &()| false, |_: bool| ());
            assert_eq!(law1_only.review(law1_only.get(&())), ()); // law 1 holds
            assert!(!(law1_only.get(&law1_only.review(true)))); // law 2 fails ...
            assert!(!(law1_only.get(&law1_only.review(false)))); // ... at `true` only

            let law2_only: SimpleIso<bool, ()> = Iso::new(|_: &bool| (), |_: ()| false);
            assert_eq!(law2_only.get(&law2_only.review(())), ()); // law 2 holds
            assert!(!law2_only.review(law2_only.get(&true))); // law 1 fails
        }
    }

    // --- Evaluation-count probe (F12) ---

    /// Evaluation-count probe, not a gate: `cargo test -p karpal-optics --lib -- --ignored
    /// law_evaluation_count_report --nocapture`. It counts the inputs each law body below
    /// *evaluates* — these are inline copies, not the real law tests (which contain no
    /// conditional skips, so evaluation = assertion today). 100% is expected; it is a
    /// regeneration check, not a coverage measure.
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

        probe("law_roundtrip_forward_backward", "[a-zA-Z0-9]{0,24}", |s| {
            let iso = chars_iso();
            iso.review(iso.get(&s)) == s
        });
        probe(
            "law_roundtrip_backward_forward",
            prop::collection::vec(any::<char>(), 0..24),
            |v: Vec<char>| {
                let iso = chars_iso();
                iso.get(&iso.review(v.clone())) == v
            },
        );
        probe("law_roundtrip_succ", any::<u8>(), |b: u8| {
            let iso = succ_iso();
            iso.review(iso.get(&b)) == b && iso.get(&iso.review(b)) == b
        });
        probe(
            "law_roundtrip_swap",
            (any::<i64>(), any::<u8>()),
            |(a, b): (i64, u8)| {
                let iso = swap_iso::<i64, u8>();
                iso.review(iso.get(&(a, b))) == (a, b) && iso.get(&iso.review((b, a))) == (b, a)
            },
        );
        probe(
            "capturing_iso_satisfies_the_laws",
            (any::<i32>(), any::<i32>()),
            |(n, offset): (i32, i32)| {
                let iso = offset_iso(offset);
                iso.review(iso.get(&n)) == n && iso.get(&iso.review(n)) == n
            },
        );
    }
}
