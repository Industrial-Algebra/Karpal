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
/// `get_all` is a pure, total, ordered, finite enumeration; `fold_map` is its left monoidal
/// fold, hence a monoid morphism in the mapped function:
/// `fold_map(&s, |a| f(a).combine(g(a))) == fold_map(&s, f).combine(fold_map(&s, g))`
/// for a lawful `Monoid`. `any`, `all`, `find` and `length` are derived from `get_all`.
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
}
