// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Setters: modify-only optics over zero, one, or many foci.

use std::fmt;
use std::sync::Arc;

use crate::optic::Optic;

/// A modify-only optic: it can apply a function to its foci but cannot read
/// them out or construct a value from scratch.
///
/// `S` — source, `T` — modified source, `A` — focus, `B` — replacement.
///
/// # Laws
///
/// `over` is an action of the monoid `(A -> A, composition, identity)` on `S`. For a simple
/// setter (`SimpleSetter<S, A>`), with `s: S` and `f, g: A -> A`:
///
/// 1. Identity:     `setter.over(s, |x| x) == s`
/// 2. Composition:  `setter.over(setter.over(s, f), g) == setter.over(s, |x| g(f(x)))`
///
/// Identity alone does not suffice — `|s, f| s + 2 * (f(s) - s)` satisfies it and fails law 2.
/// A setter is *modify-only* and may have zero, one, or many foci; `Review` is the
/// construction-only optic. Neither law is enforced. The laws are stated per simple
/// instantiation; coherence of the mixed instantiations of a polymorphic setter is a
/// further obligation (see [`Lens`](crate::Lens)'s laws).
pub struct Setter<S, T, A, B> {
    #[allow(clippy::type_complexity)]
    modify: Arc<dyn Fn(S, &dyn Fn(A) -> B) -> T + Send + Sync>,
}

/// A simple (monomorphic) setter where `S == T` and `A == B`.
pub type SimpleSetter<S, A> = Setter<S, S, A, A>;

// Cloning shares the `Arc` and must not demand `S: Clone` (or any other bound on
// the type parameters), which is why this is hand-written rather than derived.
impl<S, T, A, B> Clone for Setter<S, T, A, B> {
    fn clone(&self) -> Self {
        Self {
            modify: Arc::clone(&self.modify),
        }
    }
}

impl<S, T, A, B> fmt::Debug for Setter<S, T, A, B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Setter").finish()
    }
}

impl<S, T, A, B> Optic for Setter<S, T, A, B> {}

impl<S, T, A, B> Setter<S, T, A, B> {
    /// Create a setter from a modify-all function.
    ///
    /// The callback may capture run-time data; no bound is placed on `S`, `T`,
    /// `A` or `B`.
    pub fn new(modify: impl Fn(S, &dyn Fn(A) -> B) -> T + Send + Sync + 'static) -> Self {
        Self {
            modify: Arc::new(modify),
        }
    }

    /// Assemble a setter from an already-shared callback (crate-internal).
    #[allow(clippy::type_complexity)]
    pub(crate) fn from_parts(modify: Arc<dyn Fn(S, &dyn Fn(A) -> B) -> T + Send + Sync>) -> Self {
        Self { modify }
    }

    /// Modify the focus using a function.
    pub fn over(&self, s: S, f: impl Fn(A) -> B) -> T {
        (self.modify)(s, &f)
    }

    /// Set the focus to a constant value.
    // the constant is supplied through `Fn(A) -> B`, called once per focus.
    pub fn set(&self, s: S, b: B) -> T
    where
        B: Clone,
    {
        (self.modify)(s, &|_| b.clone())
    }

    /// Compose with an inner setter acting on the focus.
    ///
    /// The argument is anything that converts into a `Setter<A, B, X, Y>`: a
    /// `Setter` itself, or any optic that converts into one (`Lens::to_setter`,
    /// `Prism::to_setter`, `Traversal::to_setter`, `Iso::to_setter`).
    ///
    /// # Law
    ///
    /// Associativity: `(a.then(b)).then(c)` and `a.then(b.then(c))` agree
    /// observationally (same `get`/`set`/`preview`/`get_all`/`over` on every
    /// input) whenever the components satisfy their laws.
    pub fn then<X, Y, I>(self, inner: I) -> Setter<S, T, X, Y>
    where
        I: Into<Setter<A, B, X, Y>>,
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
        let outer_modify = self.modify;
        let inner_modify = inner.modify;
        Setter {
            modify: Arc::new(move |s: S, f: &dyn Fn(X) -> Y| {
                (outer_modify)(s, &|a: A| (inner_modify)(a, f))
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[derive(Debug, Clone, PartialEq)]
    struct Point {
        x: i32,
        y: i32,
    }

    fn point_x_setter() -> SimpleSetter<Point, i32> {
        Setter::new(|p: Point, f: &dyn Fn(i32) -> i32| Point { x: f(p.x), ..p })
    }

    #[test]
    fn setter_over() {
        let setter = point_x_setter();
        let p = Point { x: 1, y: 2 };
        let result = setter.over(p, |x| x + 10);
        assert_eq!(result, Point { x: 11, y: 2 });
    }

    #[test]
    fn setter_set() {
        let setter = point_x_setter();
        let p = Point { x: 1, y: 2 };
        let result = setter.set(p, 99);
        assert_eq!(result, Point { x: 99, y: 2 });
    }

    #[test]
    fn setter_identity_law() {
        // over(s, id) == s
        let setter = point_x_setter();
        let p = Point { x: 5, y: 10 };
        let result = setter.over(p.clone(), |x| x);
        assert_eq!(result, p);
    }

    #[test]
    fn setter_from_lens() {
        use crate::lens::Lens;
        let lens = Lens::new(|p: &Point| p.x, |p: Point, x| Point { x, ..p });
        let setter = lens.to_setter();
        let p = Point { x: 1, y: 2 };
        let result = setter.over(p, |x| x + 10);
        assert_eq!(result, Point { x: 11, y: 2 });
    }

    #[test]
    fn setter_from_prism() {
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
        let setter = prism.to_setter();
        assert_eq!(setter.over(Val::Int(5), |x| x * 2), Val::Int(10));
        assert_eq!(
            setter.over(Val::Str("hi".into()), |x| x * 2),
            Val::Str("hi".into())
        );
    }

    // --- Composition ---

    #[derive(Debug, Clone, PartialEq)]
    struct Inner {
        v: i32,
    }

    #[derive(Debug, Clone, PartialEq)]
    struct Middle {
        inner: Inner,
    }

    #[derive(Debug, Clone, PartialEq)]
    struct Outer {
        middle: Middle,
        tag: i32,
    }

    fn outer_middle_setter() -> SimpleSetter<Outer, Middle> {
        Setter::new(|o: Outer, f: &dyn Fn(Middle) -> Middle| Outer {
            middle: f(o.middle),
            ..o
        })
    }

    fn middle_inner_setter() -> SimpleSetter<Middle, Inner> {
        Setter::new(|m: Middle, f: &dyn Fn(Inner) -> Inner| Middle { inner: f(m.inner) })
    }

    fn inner_v_setter() -> SimpleSetter<Inner, i32> {
        Setter::new(|i: Inner, f: &dyn Fn(i32) -> i32| Inner { v: f(i.v) })
    }

    fn sample_outer() -> Outer {
        Outer {
            middle: Middle {
                inner: Inner { v: 1 },
            },
            tag: 42,
        }
    }

    #[test]
    fn setter_then_setter_two_deep() {
        let setter = outer_middle_setter().then(middle_inner_setter());
        let updated = setter.over(sample_outer(), |i| Inner { v: i.v + 10 });
        assert_eq!(updated.middle.inner.v, 11);
        assert_eq!(updated.tag, 42);
    }

    #[test]
    fn setter_then_setter_three_deep() {
        let setter = outer_middle_setter()
            .then(middle_inner_setter())
            .then(inner_v_setter());
        let updated = setter.over(sample_outer(), |v| v * 5);
        assert_eq!(updated.middle.inner.v, 5);
        assert_eq!(updated.tag, 42);

        let set = setter.set(sample_outer(), 99);
        assert_eq!(set.middle.inner.v, 99);
    }

    #[test]
    fn setter_then_is_associative() {
        let a = outer_middle_setter();
        let b = middle_inner_setter();
        let c = inner_v_setter();
        let left = a.clone().then(b.clone()).then(c.clone());
        let right = a.then(b.then(c));

        assert_eq!(
            left.over(sample_outer(), |v| v + 1),
            right.over(sample_outer(), |v| v + 1)
        );
        assert_eq!(left.set(sample_outer(), 7), right.set(sample_outer(), 7));
    }

    #[test]
    fn setter_then_accepts_lens_to_setter() {
        use crate::lens::Lens;

        #[derive(Debug, Clone, PartialEq)]
        struct Pair {
            point: Point,
        }

        // A setter over a pair, then a lens-as-setter over its component.
        let pair_point: SimpleSetter<Pair, Point> =
            Setter::new(|p: Pair, f: &dyn Fn(Point) -> Point| Pair { point: f(p.point) });
        let point_x = Lens::new(|p: &Point| p.x, |p: Point, x| Point { x, ..p });
        let composed = pair_point.then(point_x.to_setter());

        let pair = Pair {
            point: Point { x: 1, y: 2 },
        };
        assert_eq!(
            composed.over(pair, |x| x + 10),
            Pair {
                point: Point { x: 11, y: 2 }
            }
        );
    }

    // --- Composition law (proptest) ---

    fn apply(kind: bool, k: i32, x: i32) -> i32 {
        if kind {
            x.wrapping_add(k)
        } else {
            x.wrapping_mul(k)
        }
    }

    proptest! {
        // Identity law on a second instance: the three-deep composed setter.
        #[test]
        fn law_setter_identity_composed(v in any::<i32>(), tag in any::<i32>()) {
            let setter = outer_middle_setter()
                .then(middle_inner_setter())
                .then(inner_v_setter());
            let s = Outer { middle: Middle { inner: Inner { v } }, tag };
            let out = setter.over(s, |x| x);
            prop_assert_eq!(out.middle.inner.v, v);
            prop_assert_eq!(out.tag, tag);
        }

        // Composition law on the composed setter (a second instance).
        #[test]
        fn law_setter_composition_composed(
            v in any::<i32>(),
            tag in any::<i32>(),
            k1 in any::<i32>(),
            k2 in any::<i32>(),
        ) {
            let setter = outer_middle_setter()
                .then(middle_inner_setter())
                .then(inner_v_setter());
            let s = Outer { middle: Middle { inner: Inner { v } }, tag };
            let f = move |x: i32| x.wrapping_add(k1);
            let g = move |x: i32| x.wrapping_mul(k2);
            let left = setter.over(setter.over(s.clone(), f), g);
            let right = setter.over(s, move |x| g(f(x)));
            prop_assert_eq!(left, right);
        }

        // setter.over(setter.over(s, f), g) == setter.over(s, |x| g(f(x)))
        #[test]
        fn law_setter_composition(
            x in any::<i32>(),
            y in any::<i32>(),
            add_kind in any::<bool>(),
            add_k in any::<i32>(),
            mul_kind in any::<bool>(),
            mul_k in any::<i32>(),
        ) {
            let setter = point_x_setter();
            let p = Point { x, y };
            let f = |v: i32| apply(add_kind, add_k, v);
            let g = |v: i32| apply(mul_kind, mul_k, v);
            let left = setter.over(setter.over(p.clone(), f), g);
            let right = setter.over(p, |v| g(f(v)));
            prop_assert_eq!(left, right);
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
            "law_setter_composition",
            (any::<i32>(), any::<i32>(), any::<i32>(), any::<i32>()),
            |(x, y, add_k, mul_k): (i32, i32, i32, i32)| {
                let setter = point_x_setter();
                let p = Point { x, y };
                let f = move |v: i32| v.wrapping_add(add_k);
                let g = move |v: i32| v.wrapping_mul(mul_k);
                setter.over(setter.over(p.clone(), f), g) == setter.over(p, move |v| g(f(v)))
            },
        );
        probe(
            "law_setter_identity_composed",
            (any::<i32>(), any::<i32>()),
            |(v, tag): (i32, i32)| {
                let setter = outer_middle_setter()
                    .then(middle_inner_setter())
                    .then(inner_v_setter());
                let s = Outer {
                    middle: Middle { inner: Inner { v } },
                    tag,
                };
                let out = setter.over(s, |x| x);
                out.middle.inner.v == v && out.tag == tag
            },
        );
        probe(
            "law_setter_composition_composed",
            (any::<i32>(), any::<i32>(), any::<i32>(), any::<i32>()),
            |(v, tag, k1, k2): (i32, i32, i32, i32)| {
                let setter = outer_middle_setter()
                    .then(middle_inner_setter())
                    .then(inner_v_setter());
                let s = Outer {
                    middle: Middle { inner: Inner { v } },
                    tag,
                };
                let f = move |x: i32| x.wrapping_add(k1);
                let g = move |x: i32| x.wrapping_mul(k2);
                setter.over(setter.over(s.clone(), f), g) == setter.over(s, move |x| g(f(x)))
            },
        );
    }

    /// Teeth: the composition-only violator named in the type's docs —
    /// `s + 2 * (f(s) - s)` satisfies identity (the callback leaves `s` alone,
    /// so there is nothing to double) and fails composition. Written with
    /// wrapping arithmetic so the setter is total on `i32`.
    mod law_teeth {
        use super::*;

        #[test]
        fn composition_violator_is_caught() {
            let dodgy = Setter::new(|s: i32, f: &dyn Fn(i32) -> i32| {
                s.wrapping_add(f(s).wrapping_sub(s).wrapping_mul(2))
            });
            // Law 1 holds ...
            assert_eq!(dodgy.over(3, |x| x), 3);
            // ... law 2 fails.
            let left = dodgy.over(dodgy.over(3, |x| x + 1), |x| x * 10);
            let right = dodgy.over(3, |x| (x + 1) * 10);
            assert_eq!(left, 95);
            assert_eq!(right, 77);
            assert_ne!(left, right);

            // The same arithmetic at the corners (round 5, R5-4), through the
            // setter itself: with checked `+`, `-` and `*` instead of
            // wrapping, the first case panics -- so "total on `i32`" is
            // measured, not assumed.
            for (s, f, want) in [
                (i32::MAX, 0, -2_147_483_647),
                (i32::MIN, i32::MAX, 2_147_483_646),
                (i32::MAX, i32::MIN, -2_147_483_647),
                (i32::MIN, 1, -2_147_483_646),
                (0, i32::MAX, -2),
                (i32::MAX, -2_147_483_647, -2_147_483_645),
            ] {
                assert_eq!(dodgy.over(s, move |_| f), want, "s = {s}, f(s) = {f}");
            }
        }
    }
}
