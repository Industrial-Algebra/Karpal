// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Getters: read-only optics with exactly one focus.

use std::fmt;
use std::sync::Arc;

use crate::fold::Fold;
use crate::optic::Optic;

/// A read-only optic that extracts a single focus from a source.
///
/// This is the "getter" component of a lens, without any modification capability.
///
/// # Laws — none beyond being a pure, total function. `then` is ordinary function
/// composition, with its identity and associativity. (A `Getter` is read-only and has
/// exactly one focus; a `Review` is write-only construction.)
pub struct Getter<S, A> {
    get: Arc<dyn Fn(&S) -> A + Send + Sync>,
}

// Cloning shares the `Arc` and must not demand `S: Clone` (or any other bound on
// the type parameters), which is why this is hand-written rather than derived.
impl<S, A> Clone for Getter<S, A> {
    fn clone(&self) -> Self {
        Self {
            get: Arc::clone(&self.get),
        }
    }
}

impl<S, A> fmt::Debug for Getter<S, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Getter").finish()
    }
}

impl<S, A> Optic for Getter<S, A> {}

impl<S, A> Getter<S, A> {
    /// Create a getter from a projection function.
    ///
    /// The callback may capture run-time data; no bound is placed on `S` or `A`.
    pub fn new(get: impl Fn(&S) -> A + Send + Sync + 'static) -> Self {
        Self { get: Arc::new(get) }
    }

    /// Assemble a getter from an already-shared callback (crate-internal).
    pub(crate) fn from_parts(get: Arc<dyn Fn(&S) -> A + Send + Sync>) -> Self {
        Self { get }
    }

    /// Extract the focus from a source.
    pub fn get(&self, s: &S) -> A {
        (self.get)(s)
    }

    /// Compose with another getter for deeper access.
    ///
    /// The argument is anything that converts into a `Getter<A, Y>` — a
    /// `Getter`, or a [`Lens`](crate::Lens) or [`Iso`](crate::Iso) converted
    /// with `to_getter`.
    ///
    /// # Law
    ///
    /// Associativity: `(a.then(b)).then(c)` and `a.then(b.then(c))` agree
    /// observationally (same `get`/`set`/`preview`/`get_all`/`over` on every
    /// input) whenever the components satisfy their laws.
    pub fn then<B, I>(self, inner: I) -> Getter<S, B>
    where
        I: Into<Getter<A, B>>,
        // A closure stored behind `Arc<dyn Fn … + 'static>` that captures a
        // callback whose signature mentions one of these types needs that type
        // to be `'static`.
        S: 'static,
        A: 'static,
        B: 'static,
    {
        let inner = inner.into();
        let outer_get = self.get;
        let inner_get = inner.get;
        Getter {
            get: Arc::new(move |s: &S| (inner_get)(&(outer_get)(s))),
        }
    }

    /// Convert to a [`Fold`] (single-element, read-only).
    pub fn to_fold(&self) -> Fold<S, A>
    where
        // Required by the `From` edge this delegates to.
        S: 'static,
        A: 'static,
    {
        Fold::from(self.clone())
    }
}

impl<S, A> From<Getter<S, A>> for Fold<S, A>
where
    // The enumerator this builds captures the getter (`&S -> A`), so `S` and `A`
    // must be `'static`.
    S: 'static,
    A: 'static,
{
    fn from(getter: Getter<S, A>) -> Self {
        let get = getter.get;
        Fold::from_parts(Arc::new(move |s: &S| vec![(get)(s)]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone)]
    struct Point {
        x: f64,
        y: f64,
    }

    #[derive(Debug, Clone)]
    struct Line {
        start: Point,
    }

    #[derive(Debug, Clone)]
    struct Page {
        line: Line,
    }

    fn point_x() -> Getter<Point, f64> {
        Getter::new(|p: &Point| p.x)
    }

    fn sample_point() -> Point {
        Point { x: 1.0, y: 2.0 }
    }

    #[test]
    fn getter_get() {
        let getter = point_x();
        let p = sample_point();
        assert!((getter.get(&p) - 1.0).abs() < f64::EPSILON);
        assert!((p.y - 2.0).abs() < f64::EPSILON);
    }

    #[test]
    fn getter_captures_runtime_data() {
        let field_bias = 2.0;
        let biased = Getter::new(move |p: &Point| p.x + field_bias);
        assert!((biased.get(&sample_point()) - 3.0).abs() < f64::EPSILON);
    }

    #[test]
    fn getter_composition() {
        let line_start = Getter::new(|l: &Line| l.start.clone());
        let composed = line_start.then(point_x());
        let line = Line {
            start: Point { x: 3.0, y: 4.0 },
        };
        assert!((composed.get(&line) - 3.0).abs() < f64::EPSILON);
    }

    #[test]
    fn getter_three_deep_composition() {
        let page_line = Getter::new(|p: &Page| p.line.clone());
        let line_start = Getter::new(|l: &Line| l.start.clone());
        let composed = page_line.then(line_start).then(point_x());

        let page = Page {
            line: Line {
                start: Point { x: 3.0, y: 4.0 },
            },
        };
        assert!((composed.get(&page) - 3.0).abs() < f64::EPSILON);
    }

    #[test]
    fn getter_then_is_associative() {
        let a = Getter::new(|p: &Page| p.line.clone());
        let b = Getter::new(|l: &Line| l.start.clone());
        let c = point_x();
        let left = a.clone().then(b.clone()).then(c.clone());
        let right = a.then(b.then(c));

        let page = Page {
            line: Line {
                start: Point { x: 3.0, y: 4.0 },
            },
        };
        assert!((left.get(&page) - right.get(&page)).abs() < f64::EPSILON);
    }

    #[test]
    fn getter_from_lens() {
        use crate::lens::Lens;
        let lens = Lens::new(|p: &Point| p.x, |p: Point, x| Point { x, ..p });
        let getter = lens.to_getter();
        let p = Point { x: 5.0, y: 6.0 };
        assert!((getter.get(&p) - 5.0).abs() < f64::EPSILON);
    }

    #[test]
    fn getter_from_iso() {
        use crate::iso::Iso;
        // Exact: `u8` wrapping successor. (The previous fixture here was
        // `i32 → f64` via `as`, which is not an isomorphism.)
        let iso = Iso::new(|b: &u8| b.wrapping_add(1), |b: u8| b.wrapping_sub(1));
        let getter = iso.to_getter();
        assert_eq!(getter.get(&41), 42);
    }

    #[test]
    fn getter_then_accepts_lens_to_getter_inner() {
        use crate::lens::Lens;

        // `lens.to_getter().then(getter)` — the outer comes from a lens.
        let lens = Lens::new(|l: &Line| l.start.clone(), |_l: Line, start| Line { start });
        let composed = lens.to_getter().then(point_x());
        let line = Line {
            start: Point { x: 7.0, y: 8.0 },
        };
        assert!((composed.get(&line) - 7.0).abs() < f64::EPSILON);
    }

    #[test]
    fn getter_to_fold() {
        let fold = point_x().to_fold();
        assert_eq!(fold.get_all(&sample_point()), vec![1.0]);
        assert_eq!(fold.length(&sample_point()), 1);
    }

    /// `then` is ordinary function composition: the outer projection runs
    /// first, and dropping it is observable.
    #[test]
    fn getter_then_composes_in_order() {
        let page_line = Getter::new(|p: &Page| p.line.clone());
        let line_start = Getter::new(|l: &Line| l.start.clone());
        let composed = page_line.then(line_start.clone()).then(point_x());

        let page = Page {
            line: Line {
                start: Point { x: 3.0, y: 7.0 },
            },
        };
        assert!((composed.get(&page) - 3.0).abs() < f64::EPSILON);

        // A constant outer getter loses the source's value entirely.
        let dropped_outer = Getter::new(|_p: &Page| Line {
            start: Point { x: 0.0, y: 0.0 },
        })
        .then(line_start)
        .then(point_x());
        assert!((dropped_outer.get(&page) - 0.0).abs() < f64::EPSILON);
        assert!((composed.get(&page) - dropped_outer.get(&page)).abs() > 1.0);
    }

    /// Composition's identity: the identity getter is neutral.
    #[test]
    fn getter_then_identity_is_neutral() {
        let p = sample_point();
        let via_identity = Getter::new(|p: &Point| p.clone()).then(point_x());
        assert!((via_identity.get(&p) - point_x().get(&p)).abs() < f64::EPSILON);
    }

    mod law_teeth {
        use super::*;

        /// The `then` law is ordinary function composition; this instance drops
        /// the outer getter (replacing it with a constant) and is caught.
        #[test]
        fn then_dropping_the_outer_getter_is_caught() {
            let page = Page {
                line: Line {
                    start: Point { x: 3.0, y: 7.0 },
                },
            };
            let page_line = Getter::new(|p: &Page| p.line.clone());
            let line_start = Getter::new(|l: &Line| l.start.clone());
            let true_composition = page_line.then(line_start.clone()).then(point_x());
            let dropped_outer = Getter::new(|_p: &Page| Line {
                start: Point { x: 0.0, y: 0.0 },
            })
            .then(line_start)
            .then(point_x());

            assert!((true_composition.get(&page) - 3.0).abs() < f64::EPSILON);
            assert!((dropped_outer.get(&page) - 0.0).abs() < f64::EPSILON);
            assert_ne!(true_composition.get(&page), dropped_outer.get(&page));
        }
    }
}
