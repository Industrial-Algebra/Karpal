// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#[cfg(all(not(feature = "std"), feature = "alloc"))]
use alloc::rc::Rc;
#[cfg(feature = "std")]
use std::rc::Rc;

use karpal_core::hkt::HKT2;

use crate::arrow::Arrow;
use crate::arrow_apply::ArrowApply;
use crate::arrow_choice::ArrowChoice;
use crate::arrow_loop::ArrowLoop;
use crate::category::Category;
use crate::semigroupoid::Semigroupoid;

/// Marker type whose `P<A, B>` is `Rc<dyn Fn(A) -> B>`.
///
/// This is the canonical Arrow instance: the function arrow.
/// Equivalent to `FnP` in karpal-profunctor but independent (no cross-crate dep).
pub struct FnA;

impl HKT2 for FnA {
    type P<A, B> = Rc<dyn Fn(A) -> B>;
}

impl Semigroupoid for FnA {
    fn compose<A: Clone + 'static, B: Clone + 'static, C: Clone + 'static>(
        f: Rc<dyn Fn(B) -> C>,
        g: Rc<dyn Fn(A) -> B>,
    ) -> Rc<dyn Fn(A) -> C> {
        Rc::new(move |a| f(g(a)))
    }
}

impl Category for FnA {
    fn id<A: Clone + 'static>() -> Rc<dyn Fn(A) -> A> {
        Rc::new(|a| a)
    }
}

impl Arrow for FnA {
    fn arr<A: Clone + 'static, B: Clone + 'static>(
        f: impl Fn(A) -> B + 'static,
    ) -> Rc<dyn Fn(A) -> B> {
        Rc::new(f)
    }

    fn first<A: Clone + 'static, B: Clone + 'static, C: Clone + 'static>(
        pab: Rc<dyn Fn(A) -> B>,
    ) -> Rc<dyn Fn((A, C)) -> (B, C)> {
        Rc::new(move |(a, c)| (pab(a), c))
    }

    fn second<A: Clone + 'static, B: Clone + 'static, C: Clone + 'static>(
        pab: Rc<dyn Fn(A) -> B>,
    ) -> Rc<dyn Fn((C, A)) -> (C, B)> {
        Rc::new(move |(c, a)| (c, pab(a)))
    }
}

impl ArrowChoice for FnA {
    fn left<A: Clone + 'static, B: Clone + 'static, C: Clone + 'static>(
        pab: Rc<dyn Fn(A) -> B>,
    ) -> Rc<dyn Fn(Result<A, C>) -> Result<B, C>> {
        Rc::new(move |r| match r {
            Ok(a) => Ok(pab(a)),
            Err(c) => Err(c),
        })
    }

    fn right<A: Clone + 'static, B: Clone + 'static, C: Clone + 'static>(
        pab: Rc<dyn Fn(A) -> B>,
    ) -> Rc<dyn Fn(Result<C, A>) -> Result<C, B>> {
        Rc::new(move |r| match r {
            Ok(c) => Ok(c),
            Err(a) => Err(pab(a)),
        })
    }
}

impl ArrowApply for FnA {
    fn app<A: Clone + 'static, B: Clone + 'static>() -> Rc<dyn Fn((Rc<dyn Fn(A) -> B>, A)) -> B> {
        Rc::new(|(f, a)| f(a))
    }
}

impl ArrowLoop for FnA {
    fn loop_seeded<A: Clone + 'static, B: Clone + 'static, D: Default + Clone + 'static>(
        f: Rc<dyn Fn((A, D)) -> (B, D)>,
    ) -> Rc<dyn Fn(A) -> B> {
        // Single-pass: run f once with D::default() as the seed.
        // The output feedback D is discarded — this is the strict-evaluation
        // limitation documented on ArrowLoop.
        Rc::new(move |a| {
            let (b, _feedback) = f((a, D::default()));
            b
        })
    }
}

/// Iterative fixpoint loop for `FnA`.
///
/// Unlike [`FnA::loop_seeded`] (single-pass), this function iterates the
/// feedback value `D` until it converges (stops changing). This is the
/// closest strict-evaluation analog to Haskell's lazy `loop`.
///
/// # Parameters
///
/// - `f`: The arrow from `(A, D)` to `(B, D)`.
/// - `max_iterations`: Safety limit to prevent infinite loops.
///
/// # Returns
///
/// `Some(b)` if the feedback converged within `max_iterations`.
/// `None` if the fixpoint did not converge.
///
/// # Example
///
/// ```
/// use std::rc::Rc;
/// use karpal_arrow::{FnA, loop_fixpoint};
///
/// // Counter: output the accumulated feedback, clamped at 10
/// let f: Rc<dyn Fn((i32, i32)) -> (i32, i32)> =
///     Rc::new(|(a, acc)| (acc, (acc + a).min(10)));
/// let looper = loop_fixpoint(f, 100);
/// assert_eq!(looper(3), Some(10)); // converges when feedback stabilizes at 10
/// ```
#[allow(clippy::type_complexity)]
pub fn loop_fixpoint<
    A: Clone + 'static,
    B: Clone + 'static,
    D: Default + Clone + PartialEq + 'static,
>(
    f: Rc<dyn Fn((A, D)) -> (B, D)>,
    max_iterations: usize,
) -> Rc<dyn Fn(A) -> Option<B>> {
    Rc::new(move |a| {
        let mut d = D::default();
        for _ in 0..max_iterations {
            let (b, new_d) = f((a.clone(), d.clone()));
            if new_d == d {
                return Some(b);
            }
            d = new_d;
        }
        // Did not converge within max_iterations
        None
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fna_compose() {
        let f: Rc<dyn Fn(i32) -> i32> = Rc::new(|x| x + 1);
        let g: Rc<dyn Fn(i32) -> i32> = Rc::new(|x| x * 2);
        let fg = FnA::compose(f, g);
        assert_eq!(fg(3), 7); // (3 * 2) + 1
    }

    #[test]
    fn fna_id() {
        let id = FnA::id::<i32>();
        assert_eq!(id(42), 42);
    }

    #[test]
    fn fna_arr() {
        let f = FnA::arr(|x: i32| x.to_string());
        assert_eq!(f(42), "42");
    }

    #[test]
    fn fna_first() {
        let double: Rc<dyn Fn(i32) -> i32> = Rc::new(|x| x * 2);
        let f = FnA::first::<i32, i32, &str>(double);
        assert_eq!(f((5, "hi")), (10, "hi"));
    }

    #[test]
    fn fna_second() {
        let double: Rc<dyn Fn(i32) -> i32> = Rc::new(|x| x * 2);
        let f = FnA::second::<i32, i32, &str>(double);
        assert_eq!(f(("hi", 5)), ("hi", 10));
    }

    #[test]
    fn fna_split() {
        let double: Rc<dyn Fn(i32) -> i32> = Rc::new(|x| x * 2);
        let negate: Rc<dyn Fn(i32) -> i32> = Rc::new(|x| -x);
        let f = FnA::split(double, negate);
        assert_eq!(f((3, 4)), (6, -4));
    }

    #[test]
    fn fna_fanout() {
        let double: Rc<dyn Fn(i32) -> i32> = Rc::new(|x| x * 2);
        let negate: Rc<dyn Fn(i32) -> i32> = Rc::new(|x| -x);
        let f = FnA::fanout(double, negate);
        assert_eq!(f(5), (10, -5));
    }

    #[test]
    fn fna_left() {
        let double: Rc<dyn Fn(i32) -> i32> = Rc::new(|x| x * 2);
        let f = FnA::left::<i32, i32, &str>(double);
        assert_eq!(f(Ok(5)), Ok(10));
        assert_eq!(f(Err("nope")), Err("nope"));
    }

    #[test]
    fn fna_right() {
        let double: Rc<dyn Fn(i32) -> i32> = Rc::new(|x| x * 2);
        let f = FnA::right::<i32, i32, &str>(double);
        assert_eq!(f(Err(5)), Err(10));
        assert_eq!(f(Ok("yep")), Ok("yep"));
    }

    #[test]
    fn fna_splat() {
        let double: Rc<dyn Fn(i32) -> i32> = Rc::new(|x| x * 2);
        let len: Rc<dyn Fn(String) -> usize> = Rc::new(|s| s.len());
        let f = FnA::splat(double, len);
        assert_eq!(f(Ok(5)), Ok(10));
        assert_eq!(f(Err("hello".to_string())), Err(5));
    }

    #[test]
    fn fna_fanin() {
        let double: Rc<dyn Fn(i32) -> String> = Rc::new(|x| format!("int:{}", x));
        let show: Rc<dyn Fn(bool) -> String> = Rc::new(|b| format!("bool:{}", b));
        let f = FnA::fanin(double, show);
        assert_eq!(f(Ok(42)), "int:42");
        assert_eq!(f(Err(true)), "bool:true");
    }

    #[test]
    fn fna_app() {
        let app = FnA::app::<i32, i32>();
        let double: Rc<dyn Fn(i32) -> i32> = Rc::new(|x| x * 2);
        assert_eq!(app((double, 5)), 10);
    }

    type FeedbackFn<A, B, D> = Rc<dyn Fn((A, D)) -> (B, D)>;

    #[test]
    fn fna_loop_seeded_single_pass() {
        // loop_seeded runs ONE pass with D::default() as the seed.
        // The feedback output is discarded (does not satisfy Paterson yanking).
        let f = FnA::loop_seeded::<i32, i32, i32>(Rc::new(|(a, d)| (a + d, d)));
        assert_eq!(f(5), 5); // 5 + 0 (i32::default() == 0)
    }

    #[test]
    fn fna_app_composes_inside_arrow_algebra() {
        let pair = FnA::arr(|a: i32| (FnA::arr(|b: i32| b + 1), a));
        let applied = FnA::compose(FnA::app::<i32, i32>(), pair);
        assert_eq!(applied(3), 4);
    }

    #[test]
    fn loop_fixpoint_converges() {
        // Counter that outputs the accumulated feedback, clamped at 10.
        // f(a, acc) = (acc, min(acc + a, 10))
        // With a=3: d goes 0→3→6→9→10→10 (converged)
        let f: FeedbackFn<i32, i32, i32> = Rc::new(|(a, acc)| (acc, (acc + a).min(10)));
        let looper = loop_fixpoint(f, 100);
        assert_eq!(looper(3), Some(10));
    }

    #[test]
    fn loop_fixpoint_identity_feedback() {
        // When feedback doesn't change, converges immediately
        let f: FeedbackFn<i32, i32, i32> = Rc::new(|(a, d)| (a * 2, d));
        let looper = loop_fixpoint(f, 100);
        assert_eq!(looper(21), Some(42));
    }

    #[test]
    fn loop_fixpoint_non_convergent() {
        // Oscillating feedback that never stabilizes
        let f: FeedbackFn<i32, i32, i32> = Rc::new(|(a, d)| (a, d + 1)); // feedback always increases
        let looper = loop_fixpoint(f, 100);
        assert_eq!(looper(5), None); // does not converge
    }

    #[test]
    fn loop_fixpoint_edge_cases() {
        // Yanking on swap: d = a converges in 2 iterations
        let swap: FeedbackFn<i32, i32, i32> = Rc::new(|(a, d)| (d, a));
        assert_eq!(loop_fixpoint(swap.clone(), 0)(7), None); // zero budget
        assert_eq!(loop_fixpoint(swap.clone(), 1)(7), None); // 1 step insufficient for a != 0
        assert_eq!(loop_fixpoint(swap.clone(), 2)(7), Some(7)); // exact budget boundary
        // Per-call seed reset: calling with different inputs does not leak prior d
        let y = loop_fixpoint(swap, 2);
        assert_eq!(y(7), Some(7));
        assert_eq!(y(99), Some(99));
        // Boolean 2-cycle never stabilizes
        let flip: FeedbackFn<(), bool, bool> = Rc::new(|((), d)| (d, !d));
        assert_eq!(loop_fixpoint(flip, 10)(()), None);
        // NaN != NaN never stabilizes
        let nan_fb: FeedbackFn<(), f64, f64> = Rc::new(|((), _)| (1.0, f64::NAN));
        assert_eq!(loop_fixpoint(nan_fb, 10)(()), None);
    }
}

#[cfg(test)]
mod law_tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        // Semigroupoid associativity: compose(f, compose(g, h)) == compose(compose(f, g), h)
        #[test]
        fn associativity(x in any::<i16>()) {
            let f = || -> Rc<dyn Fn(i16) -> i16> { Rc::new(|a| a.wrapping_add(1)) };
            let g = || -> Rc<dyn Fn(i16) -> i16> { Rc::new(|a| a.wrapping_mul(2)) };
            let h = || -> Rc<dyn Fn(i16) -> i16> { Rc::new(|a| a.wrapping_sub(3)) };

            let left = FnA::compose(f(), FnA::compose(g(), h()));
            let right = FnA::compose(FnA::compose(f(), g()), h());
            prop_assert_eq!(left(x), right(x));
        }

        // Category left identity: compose(id(), f) == f
        #[test]
        fn left_identity(x in any::<i16>()) {
            let f = || -> Rc<dyn Fn(i16) -> i16> { Rc::new(|a| a.wrapping_mul(2)) };
            let left = FnA::compose(FnA::id(), f());
            let right = f();
            prop_assert_eq!(left(x), right(x));
        }

        // Category right identity: compose(f, id()) == f
        #[test]
        fn right_identity(x in any::<i16>()) {
            let f = || -> Rc<dyn Fn(i16) -> i16> { Rc::new(|a| a.wrapping_mul(2)) };
            let left = FnA::compose(f(), FnA::id());
            let right = f();
            prop_assert_eq!(left(x), right(x));
        }

        // Arrow: arr(id) == id()
        #[test]
        fn arr_id(x in any::<i16>()) {
            let left = FnA::arr(|a: i16| a);
            let right = FnA::id::<i16>();
            prop_assert_eq!(left(x), right(x));
        }

        // Arrow: arr(g . f) == compose(arr(g), arr(f))
        #[test]
        fn arr_composition(x in any::<i16>()) {
            let f = |a: i16| a.wrapping_add(1);
            let g = |a: i16| a.wrapping_mul(2);

            let left = FnA::arr(move |a: i16| g(f(a)));
            let right = FnA::compose(FnA::arr(g), FnA::arr(f));
            prop_assert_eq!(left(x), right(x));
        }

        // Arrow: first(arr(f)) == arr(|(a, c)| (f(a), c))
        #[test]
        fn first_arr(x in any::<i16>(), c in any::<i16>()) {
            let f = |a: i16| a.wrapping_add(1);
            let left = FnA::first::<i16, i16, i16>(FnA::arr(f));
            let right = FnA::arr(move |(a, c): (i16, i16)| (f(a), c));
            prop_assert_eq!(left((x, c)), right((x, c)));
        }

        // Arrow: first(compose(f, g)) == compose(first(f), first(g))
        #[test]
        fn first_compose(x in any::<i16>(), c in any::<i16>()) {
            let f = || -> Rc<dyn Fn(i16) -> i16> { Rc::new(|a| a.wrapping_add(1)) };
            let g = || -> Rc<dyn Fn(i16) -> i16> { Rc::new(|a| a.wrapping_mul(2)) };

            let left = FnA::first::<i16, i16, i16>(FnA::compose(f(), g()));
            let right = FnA::compose(
                FnA::first::<i16, i16, i16>(f()),
                FnA::first::<i16, i16, i16>(g()),
            );
            prop_assert_eq!(left((x, c)), right((x, c)));
        }

        // ArrowChoice: left(arr(f)) == arr(|r| r.map(f))
        #[test]
        fn left_arr(x in any::<Result<i16, i16>>()) {
            let f = |a: i16| a.wrapping_add(1);
            let left = FnA::left::<i16, i16, i16>(FnA::arr(f));
            let right = FnA::arr(move |r: Result<i16, i16>| r.map(f));
            prop_assert_eq!(left(x), right(x));
        }
    }
}
