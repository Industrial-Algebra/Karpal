// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Traversals: read/write access to zero or more foci.

use std::fmt;
use std::sync::Arc;

use crate::optic::Optic;
use karpal_profunctor::Traversing;

/// A multi-focus optic that can get/modify zero or more foci.
///
/// `S` — source, `T` — modified source, `A` — focus, `B` — replacement.
///
/// # Laws
///
/// Assume pure, total callbacks and observational equality. For a simple traversal
/// (`SimpleTraversal<S, A>`), with `s: S` and `f, g: A -> A`:
///
/// 1. Identity:     `trav.over(s, |x| x) == s`
/// 2. Composition:  `trav.over(trav.over(s, f), g) == trav.over(s, |x| g(f(x)))`
/// 3. Coherence — two equations tie `modify_all` to `get_all`, for every `k, k': A -> A`:
///    (a) update coherence: `get_all(&trav.over(s, k)) == get_all(&s).into_iter().map(k).collect::<Vec<_>>()`
///    — `over` updates every enumerated focus and enumerates nothing else;
///    (b) locality: for a fixed `s`, `over(s, k)` depends on `k` only through `k`'s values at
///    those foci: if `k` and `k'` agree on every focus, `over(s, k) == over(s, k')`.
///
/// Neither implies the other. A `modify_all` that calls `k` on every focus and returns `s`
/// unchanged satisfies (b) — it does not depend on `k` at all — and fails (a). A residual
/// that reads `k` at a value which is not a focus satisfies (a) and fails (b). Which values
/// `k` is *called* on is not a law: under pure callbacks a lawful traversal may call `k`
/// anywhere, and a degenerate one may call it on exactly the foci.
///
/// Laws 1–2 constrain `modify_all` alone: a pair with an arbitrary `get_all` satisfies them,
/// and so does a `modify_all` that ignores `k`. Law 3 is a precondition on `new`'s caller — the type stores two independent closures and
/// cannot enforce their agreement (`Traversing::wander` states the same precondition). A
/// lawful traversal is a stable *shape*: a residual recording how many foci `s` has
/// (`Σₙ Xₙ × Aⁿ`), the foci in order, and a rebuild from the residual and the updated foci.
///
/// # Composition
///
/// [`Traversal::then`] composes with another traversal (or anything that
/// converts into one — a [`Lens`](crate::Lens) or a [`Prism`](crate::Prism) is a
/// 0-or-1 traversal) and returns a `Traversal`.
///
/// Cross-family composition weakens the *outer* optic to the result family and
/// then composes same-family: `Traversal ∘ Getter = Fold`
/// (`trav.to_fold().then(getter.to_fold())`), `Traversal ∘ Setter = Setter`
/// (`trav.to_setter().then(setter)`), `Traversal ∘ Iso = Traversal`.
///
/// `Traversal` is also where the *unnamed* joins land: `Lens ∘ Prism` and
/// `Prism ∘ Lens` are affine traversals (at most one focus, `Strong + Choice`),
/// and the crate names no affine family, so those compose through this type —
/// `lens.to_traversal().then(prism)`, a deliberate weakening. `Traversal` is
/// not "the join" of `Lens` and `Prism`; it is the family that can express the
/// composite. The crate docs carry the full table.
pub struct Traversal<S, T, A, B> {
    #[allow(clippy::type_complexity)]
    get_all: Arc<dyn Fn(&S) -> Vec<A> + Send + Sync>,
    #[allow(clippy::type_complexity)]
    modify_all: Arc<dyn Fn(S, &dyn Fn(A) -> B) -> T + Send + Sync>,
}

/// A simple (monomorphic) traversal where `S == T` and `A == B`.
pub type SimpleTraversal<S, A> = Traversal<S, S, A, A>;

// Cloning shares the `Arc`s and must not demand `S: Clone` (or any other bound
// on the type parameters), which is why this is hand-written rather than derived.
impl<S, T, A, B> Clone for Traversal<S, T, A, B> {
    fn clone(&self) -> Self {
        Self {
            get_all: Arc::clone(&self.get_all),
            modify_all: Arc::clone(&self.modify_all),
        }
    }
}

impl<S, T, A, B> fmt::Debug for Traversal<S, T, A, B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Traversal").finish()
    }
}

impl<S, T, A, B> Optic for Traversal<S, T, A, B> {}

impl<S, T, A, B> Traversal<S, T, A, B> {
    /// Create a traversal from an enumeration and a modify-all function.
    ///
    /// The two callbacks must agree (law 3): `get_all` enumerates exactly the
    /// foci that `modify_all` updates. Both may capture run-time data; no bound
    /// is placed on `S`, `T`, `A` or `B`.
    pub fn new(
        get_all: impl Fn(&S) -> Vec<A> + Send + Sync + 'static,
        modify_all: impl Fn(S, &dyn Fn(A) -> B) -> T + Send + Sync + 'static,
    ) -> Self {
        Self {
            get_all: Arc::new(get_all),
            modify_all: Arc::new(modify_all),
        }
    }

    /// Assemble a traversal from already-shared callbacks (crate-internal).
    #[allow(clippy::type_complexity)]
    pub(crate) fn from_parts(
        get_all: Arc<dyn Fn(&S) -> Vec<A> + Send + Sync>,
        modify_all: Arc<dyn Fn(S, &dyn Fn(A) -> B) -> T + Send + Sync>,
    ) -> Self {
        Self {
            get_all,
            modify_all,
        }
    }

    /// Enumerate the foci of `s`, in order.
    pub fn get_all(&self, s: &S) -> Vec<A> {
        (self.get_all)(s)
    }

    /// Modify every focus.
    pub fn over(&self, s: S, f: impl Fn(A) -> B) -> T {
        (self.modify_all)(s, &f)
    }

    /// Set every focus to the same value.
    // the constant is supplied through `Fn(A) -> B`, called once per focus.
    pub fn set(&self, s: S, b: B) -> T
    where
        B: Clone,
    {
        (self.modify_all)(s, &|_| b.clone())
    }

    /// Profunctor encoding via `Traversing::wander`.
    pub fn transform<P: Traversing>(&self, pab: P::P<A, B>) -> P::P<S, T>
    where
        // Required by `Traversing::wander`'s own bounds (all four).
        S: 'static,
        T: 'static,
        A: 'static,
        B: 'static,
    {
        let get_all = Arc::clone(&self.get_all);
        let modify_all = Arc::clone(&self.modify_all);
        P::wander(
            move |s: &S| (get_all)(s),
            move |s: S, f: &dyn Fn(A) -> B| (modify_all)(s, f),
            pab,
        )
    }

    /// Convert to a [`Fold`](crate::Fold) (read-only).
    pub fn to_fold(&self) -> crate::fold::Fold<S, A> {
        // `From<Traversal> for Fold` only moves the stored enumeration `Arc`.
        crate::fold::Fold::from(self.clone())
    }

    /// Convert to a [`Setter`](crate::Setter) (modify-only).
    pub fn to_setter(&self) -> crate::setter::Setter<S, T, A, B> {
        // `From<Traversal> for Setter` only moves the stored modifier `Arc`.
        crate::setter::Setter::from(self.clone())
    }

    /// Compose with an inner traversal for deeper multi-focus access.
    ///
    /// The argument is anything that converts into a `Traversal<A, B, X, Y>`
    /// — a `Traversal`, a [`Lens`](crate::Lens) or a [`Prism`](crate::Prism)
    /// (each a 0-or-1 traversal).
    ///
    /// # Law
    ///
    /// Associativity: `(a.then(b)).then(c)` and `a.then(b.then(c))` agree
    /// observationally (same `get`/`set`/`preview`/`get_all`/`over` on every
    /// input) whenever the components satisfy their laws.
    pub fn then<X, Y, I>(self, inner: I) -> Traversal<S, T, X, Y>
    where
        I: Into<Traversal<A, B, X, Y>>,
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
        let outer_get_all = self.get_all;
        let outer_modify_all = self.modify_all;
        let inner_get_all = inner.get_all;
        let inner_modify_all = inner.modify_all;
        Traversal {
            get_all: Arc::new(move |s: &S| {
                (outer_get_all)(s)
                    .into_iter()
                    .flat_map(|a| (inner_get_all)(&a))
                    .collect()
            }),
            modify_all: Arc::new(move |s: S, f: &dyn Fn(X) -> Y| {
                (outer_modify_all)(s, &|a: A| (inner_modify_all)(a, f))
            }),
        }
    }
}

// No `'static` bounds: this edge only moves the stored modifier `Arc`, it builds
// no closure, so nothing here mentions a type at a `'static` boundary.
impl<S, T, A, B> From<Traversal<S, T, A, B>> for crate::setter::Setter<S, T, A, B> {
    fn from(trav: Traversal<S, T, A, B>) -> Self {
        crate::setter::Setter::from_parts(trav.modify_all)
    }
}

// No `'static` bounds: this edge only moves the stored enumeration `Arc`, it
// builds no closure, so nothing here mentions a type at a `'static` boundary.
impl<S, T, A, B> From<Traversal<S, T, A, B>> for crate::fold::Fold<S, A> {
    fn from(trav: Traversal<S, T, A, B>) -> Self {
        crate::fold::Fold::from_parts(trav.get_all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::iso::Iso;
    use crate::lens::Lens;
    use crate::prism::Prism;
    use karpal_profunctor::{FnP, ForgetF};
    use proptest::prelude::*;
    use std::cell::RefCell;

    fn vec_each_traversal() -> SimpleTraversal<Vec<i32>, i32> {
        Traversal::new(
            |v: &Vec<i32>| v.clone(),
            |v: Vec<i32>, f: &dyn Fn(i32) -> i32| v.into_iter().map(f).collect(),
        )
    }

    fn nested_vecs() -> SimpleTraversal<Vec<Vec<i32>>, Vec<i32>> {
        Traversal::new(
            |v: &Vec<Vec<i32>>| v.clone(),
            |v: Vec<Vec<i32>>, f: &dyn Fn(Vec<i32>) -> Vec<i32>| {
                v.into_iter().map(f).collect::<Vec<_>>()
            },
        )
    }

    fn triply_nested_vecs() -> SimpleTraversal<Vec<Vec<Vec<i32>>>, Vec<Vec<i32>>> {
        Traversal::new(
            |v: &Vec<Vec<Vec<i32>>>| v.clone(),
            |v: Vec<Vec<Vec<i32>>>, f: &dyn Fn(Vec<Vec<i32>>) -> Vec<Vec<i32>>| {
                v.into_iter().map(f).collect::<Vec<_>>()
            },
        )
    }

    #[derive(Debug, Clone, PartialEq)]
    struct Point {
        x: i32,
        y: i32,
    }

    fn point_x_lens() -> crate::lens::SimpleLens<Point, i32> {
        Lens::new(|p: &Point| p.x, |p: Point, x| Point { x, ..p })
    }

    #[derive(Debug, Clone, PartialEq)]
    enum Val {
        Int(i32),
        Str(String),
    }

    fn int_prism() -> crate::prism::SimplePrism<Val, i32> {
        Prism::new(
            |v: Val| match v {
                Val::Int(n) => Ok(n),
                Val::Str(s) => Err(Val::Str(s)),
            },
            Val::Int,
        )
    }

    /// Exact: wrapping successor on `u8`.
    fn succ_iso() -> crate::iso::SimpleIso<u8, u8> {
        Iso::new(|b: &u8| b.wrapping_add(1), |b: u8| b.wrapping_sub(1))
    }

    // ---------------------------------------------------------------------
    // Basic behaviour
    // ---------------------------------------------------------------------

    #[test]
    fn traversal_get_all() {
        let trav = vec_each_traversal();
        assert_eq!(trav.get_all(&vec![1, 2, 3]), vec![1, 2, 3]);
    }

    #[test]
    fn traversal_over() {
        let trav = vec_each_traversal();
        assert_eq!(trav.over(vec![1, 2, 3], |x| x * 10), vec![10, 20, 30]);
    }

    #[test]
    fn traversal_set() {
        let trav = vec_each_traversal();
        assert_eq!(trav.set(vec![1, 2, 3], 0), vec![0, 0, 0]);
    }

    #[test]
    fn traversal_transform_fnp() {
        let trav = vec_each_traversal();
        let double: Box<dyn Fn(i32) -> i32> = Box::new(|x| x * 2);
        let f = trav.transform::<FnP>(double);
        assert_eq!(f(vec![1, 2, 3]), vec![2, 4, 6]);
    }

    #[test]
    fn traversal_transform_forget() {
        let trav = vec_each_traversal();
        let to_string: Box<dyn Fn(i32) -> String> = Box::new(|x| x.to_string());
        let f = trav.transform::<ForgetF<String>>(to_string);
        // ForgetF with String Monoid concatenates
        assert_eq!(f(vec![1, 2, 3]), "123");
    }

    #[test]
    fn traversal_identity_law() {
        let trav = vec_each_traversal();
        let v = vec![1, 2, 3];
        assert_eq!(trav.over(v.clone(), |x| x), v);
    }

    #[test]
    fn traversal_composition() {
        let composed = nested_vecs().then(vec_each_traversal());
        // Order is outer enumeration, then inner: 1, 2, 3 (M15 kills this).
        assert_eq!(composed.get_all(&vec![vec![1, 2], vec![3]]), vec![1, 2, 3]);
        assert_eq!(
            composed.over(vec![vec![1, 2], vec![3]], |x| x * 10),
            vec![vec![10, 20], vec![30]]
        );
    }

    #[test]
    fn traversal_three_deep_composition() {
        let composed = triply_nested_vecs()
            .then(nested_vecs())
            .then(vec_each_traversal());
        let data = vec![vec![vec![1, 2], vec![3]], vec![]];
        assert_eq!(composed.get_all(&data), vec![1, 2, 3]);
        assert_eq!(
            composed.over(data, |x| x * 10),
            vec![vec![vec![10, 20], vec![30]], vec![]]
        );
    }

    #[test]
    fn traversal_then_is_associative() {
        let a = triply_nested_vecs();
        let b = nested_vecs();
        let c = vec_each_traversal();
        let left = a.clone().then(b.clone()).then(c.clone());
        let right = a.then(b.then(c));

        let data = vec![vec![vec![1, 2], vec![3]], vec![]];
        assert_eq!(left.get_all(&data), right.get_all(&data));
        assert_eq!(
            left.over(data.clone(), |x| x + 1),
            right.over(data, |x| x + 1)
        );
    }

    #[test]
    fn traversal_from_lens() {
        let trav = point_x_lens().to_traversal();
        let p = Point { x: 1, y: 2 };
        assert_eq!(trav.get_all(&p), vec![1]);
        assert_eq!(trav.over(p, |x| x + 10), Point { x: 11, y: 2 });
    }

    #[test]
    fn traversal_from_prism() {
        let trav = int_prism().to_traversal();
        assert_eq!(trav.get_all(&Val::Int(5)), vec![5]);
        assert_eq!(trav.get_all(&Val::Str("hi".into())), Vec::<i32>::new());
        assert_eq!(trav.over(Val::Int(5), |x| x * 2), Val::Int(10));
        assert_eq!(
            trav.over(Val::Str("hi".into()), |x| x * 2),
            Val::Str("hi".into())
        );
    }

    #[test]
    fn traversal_from_iso() {
        let trav = succ_iso().to_traversal();
        assert_eq!(trav.get_all(&7), vec![8]);
        assert_eq!(trav.over(7, |b| b.wrapping_mul(2)), 15);
    }

    #[test]
    fn traversal_then_accepts_lens_inner() {
        let points: SimpleTraversal<Vec<Point>, Point> = Traversal::new(
            |v: &Vec<Point>| v.clone(),
            |v: Vec<Point>, f: &dyn Fn(Point) -> Point| v.into_iter().map(f).collect(),
        );
        let composed = points.then(point_x_lens());

        let data = vec![Point { x: 1, y: 2 }, Point { x: 3, y: 4 }];
        assert_eq!(composed.get_all(&data), vec![1, 3]);
        assert_eq!(
            composed.over(data, |v| v + 10),
            vec![Point { x: 11, y: 2 }, Point { x: 13, y: 4 }]
        );
    }

    #[test]
    fn traversal_then_accepts_prism_inner() {
        let maybes: SimpleTraversal<Vec<Option<i32>>, Option<i32>> = Traversal::new(
            |v: &Vec<Option<i32>>| v.clone(),
            |v: Vec<Option<i32>>, f: &dyn Fn(Option<i32>) -> Option<i32>| {
                v.into_iter().map(f).collect()
            },
        );
        let some_prism = Prism::new(|o: Option<i32>| o.ok_or(None), Some);
        let composed = maybes.then(some_prism);

        let data = vec![Some(1), None, Some(3)];
        // `None` is a non-matching focus: the prism contributes nothing for it.
        assert_eq!(composed.get_all(&data), vec![1, 3]);
        assert_eq!(
            composed.over(data, |x| x * 10),
            vec![Some(10), None, Some(30)]
        );
    }

    #[test]
    fn traversal_to_setter_three_elements() {
        let setter = vec_each_traversal().to_setter();
        assert_eq!(setter.over(vec![1, 2, 3], |x| x * 2), vec![2, 4, 6]);
        assert_eq!(setter.set(vec![1, 2, 3], 0), vec![0, 0, 0]);
    }

    #[test]
    fn traversal_composition_law() {
        // over(over(s, f), g) == over(s, g . f)
        let trav = vec_each_traversal();
        let v = vec![1, 2, 3];
        let left = trav.over(trav.over(v.clone(), |x| x + 1), |x| x * 2);
        let right = trav.over(v, |x| (x + 1) * 2);
        assert_eq!(left, right);
    }

    /// `set` on a *composed* traversal — the constant reaches every focus, in
    /// order, at every depth (M6 kills this).
    #[test]
    fn traversal_set_on_composed_traversal() {
        let composed = nested_vecs().then(vec_each_traversal());
        let data = vec![vec![1, 2], vec![3]];
        assert_eq!(composed.set(data.clone(), 0), vec![vec![0, 0], vec![0]]);
        assert_eq!(composed.set(data, 7), vec![vec![7, 7], vec![7]]);

        let three = triply_nested_vecs()
            .then(nested_vecs())
            .then(vec_each_traversal());
        let deep = vec![vec![vec![1, 2], vec![3]], vec![]];
        assert_eq!(three.set(deep, 0), vec![vec![vec![0, 0], vec![0]], vec![]]);
    }

    // ---------------------------------------------------------------------
    // The coherence harness (law 3: update coherence + locality)
    // ---------------------------------------------------------------------

    /// Stronger than the law, and only a probe of the fixtures: they hand `k`
    /// exactly the foci of `get_all(&s)`, in order, with multiplicity.
    ///
    /// This is NOT law 3 — under pure callbacks a lawful traversal may call `k`
    /// anywhere, and a degenerate `modify_all` that calls `k` on every focus and
    /// returns `s` unchanged passes it (`do_nothing_traversal_passes_…`). The law
    /// is that `over` *updates* exactly the enumerated foci: the next function.
    ///
    /// Written for `SimpleTraversal<S, A>`, where the replacement type is the
    /// focus type; the polymorphic generalisation replaces the identity `k` with
    /// any `A -> B` and compares against `get_all` on the same `s`.
    fn assert_get_all_matches_modify_all<S, A>(trav: &SimpleTraversal<S, A>, s: &S)
    where
        S: Clone,
        A: Clone + PartialEq + std::fmt::Debug,
    {
        let visited: RefCell<Vec<A>> = RefCell::new(Vec::new());
        let k = |a: A| {
            visited.borrow_mut().push(a.clone());
            a
        };
        let _ = trav.over(s.clone(), k);
        assert_eq!(visited.into_inner(), trav.get_all(s));
    }

    /// Law 3(a), update coherence: `over` really updates the foci —
    /// `get_all(&trav.over(s, k)) == get_all(&s).map(k)`. Checked with
    /// `k = const a0`: every enumerated focus must come back as `a0`.
    ///
    /// A `modify_all` that calls `k` on every focus and returns `s` unchanged
    /// passes laws 1–2, locality (3b) and even the "which values is `k` called
    /// on" probe — it does not depend on `k` at all — and fails only this.
    fn assert_over_updates_the_foci<S, A>(trav: &SimpleTraversal<S, A>, s: &S, a0: A)
    where
        S: Clone,
        A: Clone + PartialEq + std::fmt::Debug,
    {
        let expected: Vec<A> = trav.get_all(s).into_iter().map(|_| a0.clone()).collect();
        assert_eq!(
            trav.get_all(&trav.over(s.clone(), |_: A| a0.clone())),
            expected
        );
    }

    /// Law 3(b), locality: for a fixed `s`, the result of `over(s, k)` depends on `k` only
    /// through the values `k` returns for the foci of `s`.
    fn assert_result_depends_only_on_foci<S, A>(trav: &SimpleTraversal<S, A>, s: &S, a0: A)
    where
        S: Clone + PartialEq + std::fmt::Debug,
        A: Clone + PartialEq,
    {
        let foci = trav.get_all(s);
        let k1 = |_a: A| a0.clone();
        let k2 = |a: A| {
            if foci.contains(&a) { a0.clone() } else { a }
        };
        assert_eq!(trav.over(s.clone(), k1), trav.over(s.clone(), k2));
    }

    fn chunk3(flat: &[i32]) -> Vec<Vec<i32>> {
        flat.chunks(3).map(<[i32]>::to_vec).collect()
    }

    fn chunk9(flat: &[i32]) -> Vec<Vec<Vec<i32>>> {
        chunk3(flat).chunks(3).map(<[Vec<i32>]>::to_vec).collect()
    }

    proptest! {
        /// Every flat traversal fixture: the coherence harness (3a + 3b + the
        /// call probe), plus `set`'s
        /// constant reaching each focus.
        #[test]
        fn coherence_flat_traversal(v in prop::collection::vec(any::<i32>(), 0..12), a0 in any::<i32>()) {
            let trav = vec_each_traversal();
            assert_get_all_matches_modify_all(&trav, &v);
            assert_result_depends_only_on_foci(&trav, &v, a0);
            assert_over_updates_the_foci(&trav, &v, a0);
        }

        #[test]
        fn coherence_nested_traversals(v in prop::collection::vec(any::<i32>(), 0..12), a0 in any::<i32>()) {
            let two_deep = nested_vecs().then(vec_each_traversal());
            let data = chunk3(&v);
            assert_get_all_matches_modify_all(&two_deep, &data);
            assert_result_depends_only_on_foci(&two_deep, &data, a0);
            assert_over_updates_the_foci(&two_deep, &data, a0);

            let three_deep = triply_nested_vecs().then(nested_vecs()).then(vec_each_traversal());
            let deep = chunk9(&v);
            assert_get_all_matches_modify_all(&three_deep, &deep);
            assert_result_depends_only_on_foci(&three_deep, &deep, a0);
            assert_over_updates_the_foci(&three_deep, &deep, a0);
        }

        #[test]
        fn coherence_lens_traversal(x in any::<i32>(), y in any::<i32>(), a0 in any::<i32>()) {
            let trav = point_x_lens().to_traversal();
            let p = Point { x, y };
            assert_get_all_matches_modify_all(&trav, &p);
            assert_result_depends_only_on_foci(&trav, &p, a0);
            assert_over_updates_the_foci(&trav, &p, a0);
        }

        /// Both branches: a matching variant and a non-matching one.
        #[test]
        fn coherence_prism_traversal(n in any::<i32>(), s in "[a-z]{0,8}", a0 in any::<i32>()) {
            let trav = int_prism().to_traversal();
            assert_get_all_matches_modify_all(&trav, &Val::Int(n));
            assert_result_depends_only_on_foci(&trav, &Val::Int(n), a0);
            assert_over_updates_the_foci(&trav, &Val::Int(n), a0);
            assert_get_all_matches_modify_all(&trav, &Val::Str(s.clone()));
            assert_result_depends_only_on_foci(&trav, &Val::Str(s.clone()), a0);
            assert_over_updates_the_foci(&trav, &Val::Str(s), a0);
        }

        #[test]
        fn coherence_iso_traversal(b in any::<u8>(), a0 in any::<u8>()) {
            let trav = succ_iso().to_traversal();
            assert_get_all_matches_modify_all(&trav, &b);
            assert_result_depends_only_on_foci(&trav, &b, a0);
            assert_over_updates_the_foci(&trav, &b, a0);
        }
    }

    #[derive(Debug, Clone, PartialEq)]
    enum Contact {
        Email(i32),
        Phone(i32),
    }

    #[derive(Debug, Clone, PartialEq)]
    struct User {
        name: String,
        contact: Contact,
    }

    fn contact_lens() -> crate::lens::SimpleLens<User, Contact> {
        Lens::new(
            |u: &User| u.contact.clone(),
            |u: User, contact| User { contact, ..u },
        )
    }

    fn email_prism() -> crate::prism::SimplePrism<Contact, i32> {
        Prism::new(
            |c: Contact| match c {
                Contact::Email(e) => Ok(e),
                other => Err(other),
            },
            Contact::Email,
        )
    }

    proptest! {
        /// The *affine* composites — `Lens ∘ Prism` (2-deep, the deliberate
        /// weakening) and `Traversal ∘ Lens ∘ Prism` (3-deep) — are coherent
        /// too, on both the matching and the non-matching branch.
        #[test]
        fn coherence_affine_composites(
            name in "[a-z]{0,8}",
            n in any::<i32>(),
            a0 in any::<i32>(),
        ) {
            let affine = contact_lens().to_traversal().then(email_prism());
            for u in [
                User { name: name.clone(), contact: Contact::Email(n) },
                User { name: name.clone(), contact: Contact::Phone(n) },
            ] {
                assert_get_all_matches_modify_all(&affine, &u);
                assert_result_depends_only_on_foci(&affine, &u, a0);
                assert_over_updates_the_foci(&affine, &u, a0);
            }

            let users: SimpleTraversal<Vec<User>, User> = Traversal::new(
                |v: &Vec<User>| v.clone(),
                |v: Vec<User>, f: &dyn Fn(User) -> User| v.into_iter().map(f).collect(),
            );
            let three_deep = users.then(contact_lens()).then(email_prism());
            let data = vec![
                User { name: "a".to_string(), contact: Contact::Email(n) },
                User { name: "b".to_string(), contact: Contact::Phone(n) },
            ];
            assert_get_all_matches_modify_all(&three_deep, &data);
            assert_result_depends_only_on_foci(&three_deep, &data, a0);
            assert_over_updates_the_foci(&three_deep, &data, a0);
        }
    }

    // ---------------------------------------------------------------------
    // Laws through both interpreters (r1: one profunctor is not a proof)
    // ---------------------------------------------------------------------

    fn vec_i32() -> impl Strategy<Value = Vec<i32>> {
        prop::collection::vec(any::<i32>(), 0..12)
    }

    fn concat_strings(v: &[i32]) -> String {
        v.iter().map(ToString::to_string).collect()
    }

    proptest! {
        /// Law 1 (identity) seen through the read-write interpreter (an
        /// identity update) and the read-only one (the `get_all` summary).
        #[test]
        fn law_identity_through_both_interpreters(v in vec_i32()) {
            let trav = vec_each_traversal();

            let update = trav.transform::<FnP>(Box::new(|x: i32| x));
            prop_assert_eq!(update(v.clone()), v.clone());

            let summary = trav.transform::<ForgetF<String>>(Box::new(|x: i32| x.to_string()));
            prop_assert_eq!(summary(v.clone()), concat_strings(&v));
        }

        /// Law 2 (composition) seen through both interpreters.
        #[test]
        fn law_composition_through_both_interpreters(
            v in vec_i32(),
            add in any::<i32>(),
            mul in any::<i32>(),
        ) {
            let trav = vec_each_traversal();
            let f = move |x: i32| x.wrapping_add(add);
            let g = move |x: i32| x.wrapping_mul(mul);

            // The equation as written on `Traversal`.
            prop_assert_eq!(
                trav.over(trav.over(v.clone(), f), g),
                trav.over(v.clone(), move |x| g(f(x)))
            );

            // Read-write: stepwise transform == transform of the composite.
            let stepwise = trav.transform::<FnP>(Box::new(g))(
                trav.transform::<FnP>(Box::new(f))(v.clone()),
            );
            let composite = trav.transform::<FnP>(Box::new(move |x| g(f(x))))(v.clone());
            prop_assert_eq!(stepwise, composite);

            // Read-only: reading `g` off the structure updated by `f` summarizes
            // `g(f(x))` over the foci — the same equation, one interpreter over.
            let read_g = trav.transform::<ForgetF<String>>(Box::new(move |x: i32| g(x).to_string()));
            prop_assert_eq!(
                read_g(trav.over(v.clone(), f)),
                v.iter().map(|x| g(f(*x)).to_string()).collect::<String>()
            );
        }

        /// Law 3's read half through the other interpreter: the summary is the
        /// `get_all` fold, not some independent view of `s`.
        #[test]
        fn coherence_through_the_forget_interpreter(v in vec_i32()) {
            let trav = vec_each_traversal();
            let summary = trav.transform::<ForgetF<String>>(Box::new(|x: i32| x.to_string()));
            prop_assert_eq!(summary(v.clone()), concat_strings(&trav.get_all(&v)));
        }
    }

    // ---------------------------------------------------------------------
    // The harness has teeth (law 3): an incoherent pair is rejected by it
    // while passing laws 1–2.
    // ---------------------------------------------------------------------

    /// `get_all` is empty, `modify_all` maps every element: laws 1–2 hold
    /// (they constrain `modify_all` alone), the coherence harness does not.
    fn incoherent_traversal() -> SimpleTraversal<Vec<i32>, i32> {
        Traversal::new(
            |_v: &Vec<i32>| Vec::new(),
            |v: Vec<i32>, f: &dyn Fn(i32) -> i32| v.into_iter().map(f).collect(),
        )
    }

    #[test]
    fn incoherent_traversal_satisfies_laws_1_and_2() {
        let trav = incoherent_traversal();
        let v = vec![1, 2, 3];
        // Law 1:
        assert_eq!(trav.over(v.clone(), |x| x), v);
        // Law 2:
        assert_eq!(
            trav.over(trav.over(v.clone(), |x| x + 1), |x| x * 2),
            trav.over(v, |x| (x + 1) * 2)
        );

        // The two interpreters disagree, which is what a coherence failure
        // looks like from outside:
        let update = trav.transform::<FnP>(Box::new(|x: i32| x * 2));
        assert_eq!(update(vec![1, 2, 3]), vec![2, 4, 6]);
        let summary = trav.transform::<ForgetF<String>>(Box::new(|x: i32| x.to_string()));
        assert_eq!(summary(vec![1, 2, 3]), "");
        assert_ne!(
            format!("{:?}", summary(vec![1, 2, 3])),
            format!("{:?}", [2, 4, 6])
        );
        // get_all says nothing is there, modify_all says everything is.
        assert_eq!(trav.get_all(&vec![1, 2, 3]), Vec::<i32>::new());
    }

    #[test]
    #[should_panic(expected = "right: []")]
    fn incoherent_traversal_is_rejected_by_the_harness() {
        let trav = incoherent_traversal();
        assert_get_all_matches_modify_all(&trav, &vec![1, 2, 3]);
    }

    // ---------------------------------------------------------------------
    // The harness has teeth (law 3a): a `modify_all` that ignores `k`
    // passes laws 1–2, locality and the call probe, and only update
    // coherence sees it.
    // ---------------------------------------------------------------------

    /// Calls `k` on every focus, in order, then returns the source unchanged.
    fn do_nothing_traversal() -> SimpleTraversal<Vec<i32>, i32> {
        Traversal::new(
            |v: &Vec<i32>| v.clone(),
            |v: Vec<i32>, f: &dyn Fn(i32) -> i32| {
                v.iter().for_each(|a| {
                    f(*a);
                });
                v
            },
        )
    }

    #[test]
    fn do_nothing_traversal_passes_everything_but_update_coherence() {
        let trav = do_nothing_traversal();
        let v = vec![1, 2, 3];
        // Laws 1–2:
        assert_eq!(trav.over(v.clone(), |x| x), v);
        assert_eq!(
            trav.over(trav.over(v.clone(), |x| x + 1), |x| x * 2),
            trav.over(v.clone(), |x| (x + 1) * 2)
        );
        // Locality (3b) and the call probe:
        assert_result_depends_only_on_foci(&trav, &v, 99);
        assert_get_all_matches_modify_all(&trav, &v);
        // ... and `set` is a no-op:
        assert_eq!(trav.set(v, 7), vec![1, 2, 3]);
    }

    #[test]
    #[should_panic(expected = "left: [1, 2, 3]")]
    fn do_nothing_traversal_is_rejected_by_update_coherence() {
        let trav = do_nothing_traversal();
        assert_over_updates_the_foci(&trav, &vec![1, 2, 3], 7);
    }

    // ---------------------------------------------------------------------
    // Teeth: one violator per traversal law
    // ---------------------------------------------------------------------

    mod law_teeth {
        use super::*;

        /// Identity-only: a normalization (sort + dedup) that is idempotent and
        /// depends only on the support, so composition still holds, while
        /// `over(s, id) != s` for an unsorted or duplicated `s`.
        #[test]
        fn identity_violator_is_caught() {
            let sorting = Traversal::new(
                |v: &Vec<i32>| v.clone(),
                |v: Vec<i32>, f: &dyn Fn(i32) -> i32| {
                    let mut out: Vec<i32> = v.into_iter().map(f).collect();
                    out.sort_unstable();
                    out.dedup();
                    out
                },
            );
            let s = vec![2, 1];
            // Law 1 fails ...
            assert_ne!(sorting.over(s.clone(), |x| x), s);
            // ... law 2 holds for the sampled maps:
            for (add, mul) in [(1i32, 10i32), (0, 3), (-5, 0)] {
                let f = move |x: i32| x.wrapping_add(add);
                let g = move |x: i32| x.wrapping_mul(mul);
                assert_eq!(
                    sorting.over(sorting.over(s.clone(), f), g),
                    sorting.over(s.clone(), move |x| g(f(x)))
                );
            }
        }

        /// Composition-only: applying the callback twice is the identity
        /// update, so law 1 holds, while law 2 fails for non-idempotent `f`.
        #[test]
        fn composition_violator_is_caught() {
            let twice = Traversal::new(
                |v: &Vec<i32>| v.clone(),
                |v: Vec<i32>, f: &dyn Fn(i32) -> i32| v.into_iter().map(|x| f(f(x))).collect(),
            );
            let s = vec![1, 2, 3];
            // Law 1 holds ...
            assert_eq!(twice.over(s.clone(), |x| x), s);
            // ... law 2 fails.
            assert_ne!(
                twice.over(twice.over(s.clone(), |x| x + 1), |x| x * 2),
                twice.over(s, |x| (x + 1) * 2)
            );
        }

        /// Coherence-only: the harness from §3 rejects it (the incoherent pair
        /// above), while laws 1–2 hold — asserted in
        /// `incoherent_traversal_satisfies_laws_1_and_2`.
        #[test]
        fn coherence_violator_is_caught_by_the_harness() {
            let trav = incoherent_traversal();
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                assert_get_all_matches_modify_all(&trav, &vec![1, 2, 3]);
            }));
            assert!(
                result.is_err(),
                "the harness must reject an incoherent pair"
            );
        }
    }

    // ---------------------------------------------------------------------
    // Exhaustive corner enumeration for a traversal over the full `u8` domain
    // ---------------------------------------------------------------------

    fn byte_slice_traversal() -> SimpleTraversal<Vec<u8>, u8> {
        Traversal::new(
            |v: &Vec<u8>| v.clone(),
            |v: Vec<u8>, f: &dyn Fn(u8) -> u8| v.into_iter().map(f).collect(),
        )
    }

    /// All 256 single-element sources × all 256 replacements, for each of the
    /// three laws (identity and composition included).
    #[test]
    fn exhaustive_u8_traversal_laws() {
        let trav = byte_slice_traversal();
        for first in 0..=255u8 {
            let s = vec![first];
            // Law 1.
            assert_eq!(trav.over(s.clone(), |x| x), s, "identity at {s:?}");
            for b in 0..=255u8 {
                // Coherence: one focus, enumerated and visited.
                assert_eq!(trav.get_all(&s), vec![first]);
                assert_eq!(trav.over(s.clone(), move |_| b), vec![b]);
                assert_eq!(trav.set(s.clone(), b), vec![b]);
                // Law 2 with a second constant map.
                assert_eq!(
                    trav.over(trav.over(s.clone(), move |x| x.wrapping_add(b)), |x| {
                        x.wrapping_mul(3)
                    }),
                    trav.over(s.clone(), move |x| x.wrapping_add(b).wrapping_mul(3))
                );
            }
        }
    }

    // ---------------------------------------------------------------------
    // Assertion-rate probe (F12)
    // ---------------------------------------------------------------------

    /// Measurement probe, not a gate. Every rate must be ≥ 99%.
    #[test]
    #[ignore = "measurement probe; run with --ignored --nocapture"]
    fn law_assertion_rate_report() {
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
                "{name}: {}/{} asserted = {rate:.1}%",
                asserted.get(),
                cases.get()
            );
        }

        probe("law_identity", vec_i32(), |v: Vec<i32>| {
            vec_each_traversal().over(v.clone(), |x| x) == v
        });
        probe(
            "law_composition",
            (vec_i32(), any::<i32>(), any::<i32>()),
            |(v, a, b): (Vec<i32>, i32, i32)| {
                let trav = vec_each_traversal();
                let f = move |x: i32| x.wrapping_add(a);
                let g = move |x: i32| x.wrapping_mul(b);
                trav.over(trav.over(v.clone(), f), g) == trav.over(v, move |x| g(f(x)))
            },
        );
        probe("coherence_flat", vec_i32(), |v: Vec<i32>| {
            let trav = vec_each_traversal();
            let visited: RefCell<Vec<i32>> = RefCell::new(Vec::new());
            let k = |a: i32| {
                visited.borrow_mut().push(a);
                a
            };
            let _ = trav.over(v.clone(), k);
            visited.into_inner() == trav.get_all(&v)
        });
    }
}
