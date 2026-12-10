// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Reviews: write-only optics that construct a target from a focus.

use std::fmt;
use std::sync::Arc;

use crate::optic::Optic;

/// A write-only optic that can construct a target from a value.
///
/// This is the "review" (construction) component of a prism,
/// without any matching capability.
///
/// # Laws — none beyond being a pure, total function. `then` is ordinary function
/// composition, with its identity and associativity. (A `Getter` is read-only and has
/// exactly one focus; a `Review` is write-only construction.)
pub struct Review<T, B> {
    build: Arc<dyn Fn(B) -> T + Send + Sync>,
}

// Cloning shares the `Arc` and must not demand `T: Clone` (or any other bound on
// the type parameters), which is why this is hand-written rather than derived.
impl<T, B> Clone for Review<T, B> {
    fn clone(&self) -> Self {
        Self {
            build: Arc::clone(&self.build),
        }
    }
}

impl<T, B> fmt::Debug for Review<T, B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Review").finish()
    }
}

impl<T, B> Optic for Review<T, B> {}

impl<T, B> Review<T, B> {
    /// Create a review from a builder.
    ///
    /// The callback may capture run-time data; no bound is placed on `T` or `B`.
    pub fn new(build: impl Fn(B) -> T + Send + Sync + 'static) -> Self {
        Self {
            build: Arc::new(build),
        }
    }

    /// Assemble a review from an already-shared callback (crate-internal).
    pub(crate) fn from_parts(build: Arc<dyn Fn(B) -> T + Send + Sync>) -> Self {
        Self { build }
    }

    /// Construct a target from a value.
    pub fn review(&self, b: B) -> T {
        (self.build)(b)
    }

    /// Compose with an inner review: build the intermediate, then the target.
    ///
    /// The argument is anything that converts into a `Review<B, C>` — a
    /// `Review`, or a [`Prism`](crate::Prism) or [`Iso`](crate::Iso) converted
    /// with `to_review`.
    ///
    /// # Law
    ///
    /// Associativity: `(a.then(b)).then(c)` and `a.then(b.then(c))` agree
    /// observationally (same `get`/`set`/`preview`/`get_all`/`over` on every
    /// input) whenever the components satisfy their laws.
    pub fn then<C, I>(self, inner: I) -> Review<T, C>
    where
        I: Into<Review<B, C>>,
        // A closure stored behind `Arc<dyn Fn … + 'static>` that captures a
        // callback whose signature mentions one of these types needs that type
        // to be `'static`.
        T: 'static,
        B: 'static,
        C: 'static,
    {
        let inner = inner.into();
        let outer_build = self.build;
        let inner_build = inner.build;
        Review {
            build: Arc::new(move |c: C| (outer_build)((inner_build)(c))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq)]
    enum Shape {
        Circle(f64),
    }

    fn shape_name() -> Review<String, Shape> {
        Review::new(|s: Shape| format!("{s:?}"))
    }

    fn i32_to_string() -> Review<String, i32> {
        Review::new(|n: i32| n.to_string())
    }

    fn u8_to_i32() -> Review<i32, u8> {
        Review::new(|b: u8| i32::from(b))
    }

    fn bool_to_u8() -> Review<u8, bool> {
        Review::new(|b: bool| u8::from(b))
    }

    #[test]
    fn review_build() {
        let review = Review::new(Shape::Circle);
        assert_eq!(review.review(5.0), Shape::Circle(5.0));
    }

    #[test]
    fn review_captures_runtime_data() {
        let suffix = "!";
        let eager = Review::new(move |n: i32| format!("{n}{suffix}"));
        assert_eq!(eager.review(5), "5!");
    }

    #[test]
    fn review_from_prism() {
        use crate::prism::Prism;
        let prism = Prism::new(
            |s: Shape| match s {
                Shape::Circle(r) => Ok(r),
            },
            Shape::Circle,
        );
        let review = prism.to_review();
        assert_eq!(review.review(10.0), Shape::Circle(10.0));
    }

    #[test]
    fn review_from_iso() {
        use crate::iso::Iso;
        // Exact: `String ↔ Vec<char>`. (The previous fixture here was
        // `i32 → f64` via `as`, which is not an isomorphism.)
        let iso = Iso::new(
            |s: &String| s.chars().collect::<Vec<char>>(),
            |v: Vec<char>| v.into_iter().collect::<String>(),
        );
        let review = iso.to_review();
        assert_eq!(review.review(vec!['a', 'b']), "ab");
    }

    // --- Composition ---

    #[test]
    fn review_then_review_two_deep() {
        let composed = i32_to_string().then(u8_to_i32());
        assert_eq!(composed.review(255), "255");
    }

    #[test]
    fn review_then_review_three_deep() {
        let composed = i32_to_string().then(u8_to_i32()).then(bool_to_u8());
        assert_eq!(composed.review(true), "1");
        assert_eq!(composed.review(false), "0");
    }

    #[test]
    fn review_then_is_associative() {
        let a = i32_to_string();
        let b = u8_to_i32();
        let c = bool_to_u8();
        let left = a.clone().then(b.clone()).then(c.clone());
        let right = a.then(b.then(c));

        assert_eq!(left.review(true), right.review(true));
        assert_eq!(left.review(false), right.review(false));
    }

    #[test]
    fn review_then_accepts_prism_to_review() {
        use crate::prism::Prism;

        let circle = Prism::new(
            |s: Shape| match s {
                Shape::Circle(r) => Ok(r),
            },
            Shape::Circle,
        );
        let composed = shape_name().then(circle.to_review());
        assert_eq!(composed.review(2.5), "Circle(2.5)");
    }
}
