// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use crate::applicative::Applicative;
use crate::hkt::OptionF;

/// Selective functors: `Applicative` with a `select` that can inspect
/// and branch on a condition while remaining dependent on the effect.
///
/// # Laws
///
/// This API's encoding: `Ok(a)` *requests application* of the handler;
/// `Err(b)` *already holds the resolved value* and bypasses it. So with
/// `x : Option<A>` and `f : Fn(A) -> B`:
///
/// - **Identity (resolved):** `select(fmap(x, Err), f) == x` — wrapping
///   every value in `Err` means every value is already resolved, so `f`
///   is never applied. (For `x = Some(3)`, `select(fmap(x, Err), f) == Some(3)`.)
/// - **Application:** `select(fmap(x, Ok), f) == fmap(x, f)` — wrapping in
///   `Ok` applies `f` to every present value; for `x = None` both sides
///   are `None`.
/// - **Associativity, distributivity:** required for a lawful Selective
///   (Mokhov et al., *Applicative selective functors*); **not yet witnessed
///   by property tests** — see the audit law inventory for the worklist.
pub trait Selective: Applicative {
    /// Branch on the `Result` inside the effect, applying `ff` only for
    /// `Ok`.
    ///
    /// Returns `Self::Of<B>`: `Err(b)` is already resolved and passes
    /// through untouched.
    fn select<A, B, F>(fab: Self::Of<Result<A, B>>, ff: Self::Of<F>) -> Self::Of<B>
    where
        A: Clone,
        F: Fn(A) -> B;
}

impl Selective for OptionF {
    fn select<A, B, F>(fab: Option<Result<A, B>>, ff: Option<F>) -> Option<B>
    where
        A: Clone,
        F: Fn(A) -> B,
    {
        match fab {
            None => None,
            Some(Ok(a)) => ff.map(|f| f(a)),
            Some(Err(b)) => Some(b),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn option_select_right() {
        let result = OptionF::select(Some(Err(42i32)), Some(|_x: i32| 0));
        assert_eq!(result, Some(42));
    }

    #[test]
    fn option_select_left_with_fn() {
        let result = OptionF::select(Some(Ok(3i32)), Some(|x: i32| x * 2));
        assert_eq!(result, Some(6));
    }

    #[test]
    fn option_select_left_no_fn() {
        let result = OptionF::select(Some(Ok(3i32)), None::<fn(i32) -> i32>);
        assert_eq!(result, None);
    }

    #[test]
    fn option_select_none() {
        let result = OptionF::select(None::<Result<i32, i32>>, Some(|x: i32| x * 2));
        assert_eq!(result, None);
    }
}

#[cfg(test)]
mod law_tests {
    use super::*;
    use crate::functor::Functor;
    use proptest::prelude::*;

    proptest! {
        // Identity: select(fmap(Err, x), _) == x
        // When all values are Err (already resolved), the function is never applied
        #[test]
        fn option_identity(x in any::<Option<i32>>()) {
            let fab = OptionF::fmap(x, |b| Err::<i32, i32>(b));
            let dummy: Option<fn(i32) -> i32> = Some(|_| panic!("should not be called"));
            let result = OptionF::select(fab, dummy);
            prop_assert_eq!(result, x);
        }
    }
}
