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
/// 3. Coherence:    `get_all(&s)` enumerates exactly the foci `over(s, k)` updates — same
///    order, same multiplicity — and the result of `over(s, k)` depends on `s` only through
///    the values `k` returns for those foci.
///
/// Laws 1–2 constrain `modify_all` alone: a pair with an arbitrary `get_all` satisfies them.
/// Law 3 is a precondition on `new`'s caller — the type stores two independent closures and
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
    use karpal_profunctor::{FnP, ForgetF};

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

    // Composition: traverse into nested vecs
    #[test]
    fn traversal_composition() {
        let composed = nested_vecs().then(vec_each_traversal());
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
        use crate::lens::Lens;

        #[derive(Debug, Clone, PartialEq)]
        struct Point {
            x: i32,
            y: i32,
        }

        let lens = Lens::new(|p: &Point| p.x, |p: Point, x| Point { x, ..p });
        let trav = lens.to_traversal();
        let p = Point { x: 1, y: 2 };
        assert_eq!(trav.get_all(&p), vec![1]);
        assert_eq!(trav.over(p, |x| x + 10), Point { x: 11, y: 2 });
    }

    #[test]
    fn traversal_from_prism() {
        use crate::prism::Prism;

        #[derive(Debug, Clone, PartialEq)]
        enum Val {
            Int(i32),
            Str(String),
        }
        let prism = Prism::new(
            |v: Val| match v {
                Val::Int(n) => Ok(n),
                Val::Str(s) => Err(Val::Str(s)),
            },
            Val::Int,
        );
        let trav = prism.to_traversal();
        assert_eq!(trav.get_all(&Val::Int(5)), vec![5]);
        assert_eq!(trav.get_all(&Val::Str("hi".into())), Vec::<i32>::new());
        assert_eq!(trav.over(Val::Int(5), |x| x * 2), Val::Int(10));
        assert_eq!(
            trav.over(Val::Str("hi".into()), |x| x * 2),
            Val::Str("hi".into())
        );
    }

    #[test]
    fn traversal_then_accepts_lens_inner() {
        use crate::lens::Lens;

        #[derive(Debug, Clone, PartialEq)]
        struct Point {
            x: i32,
            y: i32,
        }

        let points: SimpleTraversal<Vec<Point>, Point> = Traversal::new(
            |v: &Vec<Point>| v.clone(),
            |v: Vec<Point>, f: &dyn Fn(Point) -> Point| v.into_iter().map(f).collect(),
        );
        let x_lens = Lens::new(|p: &Point| p.x, |p: Point, x| Point { x, ..p });
        let composed = points.then(x_lens);

        let data = vec![Point { x: 1, y: 2 }, Point { x: 3, y: 4 }];
        assert_eq!(composed.get_all(&data), vec![1, 3]);
        assert_eq!(
            composed.over(data, |v| v + 10),
            vec![Point { x: 11, y: 2 }, Point { x: 13, y: 4 }]
        );
    }

    #[test]
    fn traversal_then_accepts_prism_inner() {
        use crate::prism::Prism;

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
}
