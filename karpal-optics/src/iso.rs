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
/// instantiation at `S == T`, `A == B` satisfies both equations. `set`, `over` and `transform`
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
    /// Lawful: `preview(review(b)) = Some(forward(backward(b))) = Some(b)` by
    /// law 1, and `review(a) = backward(a) = backward(forward(s)) = s` by law 2.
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
    use karpal_profunctor::FnP;
    use proptest::prelude::*;

    fn celsius_fahrenheit_iso() -> SimpleIso<f64, f64> {
        Iso::new(
            |c: &f64| c * 9.0 / 5.0 + 32.0,
            |f: f64| (f - 32.0) * 5.0 / 9.0,
        )
    }

    fn string_bytes_iso() -> SimpleIso<String, Vec<u8>> {
        Iso::new(
            |s: &String| s.clone().into_bytes(),
            |b: Vec<u8>| String::from_utf8(b).unwrap(),
        )
    }

    fn i32_i64_iso() -> SimpleIso<i32, i64> {
        Iso::new(|n: &i32| i64::from(*n), |m: i64| m as i32)
    }

    fn i64_f64_iso() -> SimpleIso<i64, f64> {
        Iso::new(|m: &i64| *m as f64, |f: f64| f as i64)
    }

    fn f64_string_iso() -> SimpleIso<f64, String> {
        Iso::new(|f: &f64| format!("{f}"), |s: String| s.parse().unwrap())
    }

    #[test]
    fn iso_get() {
        let iso = celsius_fahrenheit_iso();
        let result = iso.get(&100.0);
        assert!((result - 212.0).abs() < 1e-10);
    }

    #[test]
    fn iso_review() {
        let iso = celsius_fahrenheit_iso();
        let result = iso.review(212.0);
        assert!((result - 100.0).abs() < 1e-10);
    }

    #[test]
    fn iso_over() {
        let iso = celsius_fahrenheit_iso();
        // Convert 0°C to F, add 18 to F, convert back
        let result = iso.over(0.0, |f| f + 18.0);
        assert!((result - 10.0).abs() < 1e-10);
    }

    #[test]
    fn iso_set() {
        let iso = celsius_fahrenheit_iso();
        let result = iso.set(999.0, 32.0); // set F to 32 → 0°C
        assert!((result - 0.0).abs() < 1e-10);
    }

    #[test]
    fn iso_transform_fnp() {
        let iso = string_bytes_iso();
        let upper: Box<dyn Fn(Vec<u8>) -> Vec<u8>> =
            Box::new(|bytes| bytes.into_iter().map(|b| b.to_ascii_uppercase()).collect());
        let f = iso.transform::<FnP>(upper);
        assert_eq!(f("hello".to_string()), "HELLO");
    }

    #[test]
    fn iso_captures_runtime_data() {
        let offset = 7i32;
        let iso = Iso::new(move |n: &i32| *n + offset, move |n: i32| n - offset);
        assert_eq!(iso.get(&3), 10);
        assert_eq!(iso.review(10), 3);
    }

    #[test]
    fn iso_to_lens() {
        let iso = string_bytes_iso();
        let lens = iso.to_lens();
        assert_eq!(lens.get(&"hi".to_string()), vec![b'h', b'i']);
        assert_eq!(lens.set("x".to_string(), vec![b'a', b'b']), "ab");
    }

    #[test]
    fn iso_to_prism_review_preview() {
        let iso = string_bytes_iso();
        let prism = iso.to_prism();
        let b = vec![b'a', b'b'];
        assert_eq!(prism.preview(&prism.review(b.clone())), Some(b));
    }

    #[test]
    fn iso_to_prism_over_matches_lens() {
        let iso = string_bytes_iso();
        let prism = iso.to_prism();
        let lens = iso.to_lens();
        let upper = |b: Vec<u8>| {
            b.into_iter()
                .map(|c| c.to_ascii_uppercase())
                .collect::<Vec<u8>>()
        };
        let s = "hi".to_string();
        assert_eq!(prism.over(s.clone(), upper), lens.over(s, upper));
    }

    #[test]
    fn iso_to_traversal_single_focus() {
        let iso = string_bytes_iso();
        let trav = iso.to_traversal();
        assert_eq!(trav.get_all(&"hi".to_string()), vec![b"hi".to_vec()]);
        assert_eq!(trav.over("hi".to_string(), |b| b[..1].to_vec()), "h");
    }

    #[test]
    fn iso_to_getter() {
        let iso = string_bytes_iso();
        let getter = iso.to_getter();
        assert_eq!(getter.get(&"hi".to_string()), vec![b'h', b'i']);
    }

    #[test]
    fn iso_to_review() {
        let iso = string_bytes_iso();
        let review = iso.to_review();
        assert_eq!(review.review(vec![b'a', b'b']), "ab");
    }

    #[test]
    fn iso_to_setter() {
        let iso = celsius_fahrenheit_iso();
        let setter = iso.to_setter();
        let result = setter.over(0.0, |f| f + 18.0);
        assert!((result - 10.0).abs() < 1e-10);
    }

    #[test]
    fn iso_to_fold() {
        let iso = celsius_fahrenheit_iso();
        let fold = iso.to_fold();
        let foci = fold.get_all(&100.0);
        assert_eq!(foci.len(), 1);
        assert!((foci[0] - 212.0).abs() < 1e-10);
    }

    // --- Composition ---

    #[test]
    fn iso_then_iso_two_deep() {
        let iso = i32_i64_iso().then(i64_f64_iso());
        assert!((iso.get(&5) - 5.0).abs() < 1e-10);
        assert_eq!(iso.review(7.0), 7);
    }

    #[test]
    fn iso_then_iso_three_deep() {
        let iso = i32_i64_iso().then(i64_f64_iso()).then(f64_string_iso());
        assert_eq!(iso.get(&5), "5");
        assert_eq!(iso.review("7".to_string()), 7);
    }

    #[test]
    fn iso_then_is_associative() {
        let a = i32_i64_iso();
        let b = i64_f64_iso();
        let c = f64_string_iso();
        let left = a.clone().then(b.clone()).then(c.clone());
        let right = a.then(b.then(c));

        assert_eq!(left.get(&5), right.get(&5));
        assert_eq!(left.review("7".to_string()), right.review("7".to_string()));
    }

    // Roundtrip law: backward(forward(s)) == s
    proptest! {
        #[test]
        fn law_roundtrip_forward_backward(bytes in prop::collection::vec(any::<u8>(), 0..20)) {
            let iso = string_bytes_iso();
            // Only test valid UTF-8 sequences
            if let Ok(s) = String::from_utf8(bytes) {
                let result = iso.review(iso.get(&s));
                prop_assert_eq!(result, s);
            }
        }
    }

    // Roundtrip law: forward(backward(b)) == b
    proptest! {
        #[test]
        fn law_roundtrip_backward_forward(s in "[a-z]{0,20}") {
            let iso = string_bytes_iso();
            let result = iso.get(&iso.review(iso.get(&s)));
            prop_assert_eq!(result, iso.get(&s));
        }
    }
}
