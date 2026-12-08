// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use crate::apply::Apply;
use crate::hkt::OptionF;
use crate::hkt::ResultF;
#[cfg(any(feature = "std", feature = "alloc"))]
use crate::hkt::VecF;
#[cfg(all(not(feature = "std"), feature = "alloc"))]
use alloc::{vec, vec::Vec};

/// Applicative: an Apply that can lift a pure value into the functor.
///
/// # Laws
///
/// - **Identity:** `ap(pure(id), v) == v`
/// - **Homomorphism:** `ap(pure(f), pure(x)) == pure(f(x))`
/// - **Interchange:** `ap(u, pure(y)) == ap(pure(|f| f(y)), u)`
/// - **`pure`/`fmap` coherence:** `ap(pure(f), fa) == fmap(fa, f)`
pub trait Applicative: Apply {
    /// Lift the pure value `a` into the functor.
    ///
    /// Returns `Self::Of<A>` holding exactly `a` with no effect added.
    fn pure<A>(a: A) -> Self::Of<A>;
}

impl Applicative for OptionF {
    fn pure<A>(a: A) -> Option<A> {
        Some(a)
    }
}

impl<E> Applicative for ResultF<E> {
    fn pure<A>(a: A) -> Result<A, E> {
        Ok(a)
    }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl Applicative for VecF {
    fn pure<A>(a: A) -> Vec<A> {
        vec![a]
    }
}

impl Applicative for crate::hkt::IdentityF {
    fn pure<A>(a: A) -> A {
        a
    }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl Applicative for crate::hkt::NonEmptyVecF {
    fn pure<A>(a: A) -> crate::hkt::NonEmptyVec<A> {
        crate::hkt::NonEmptyVec::singleton(a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(all(not(feature = "std"), feature = "alloc"))]
    use alloc::string::String;

    #[test]
    fn option_pure() {
        assert_eq!(OptionF::pure(42), Some(42));
    }

    #[cfg(any(feature = "std", feature = "alloc"))]
    #[test]
    fn result_pure() {
        assert_eq!(ResultF::<String>::pure(42), Ok(42));
    }

    #[cfg(any(feature = "std", feature = "alloc"))]
    #[test]
    fn vec_pure() {
        assert_eq!(VecF::pure(42), vec![42]);
    }
}

#[cfg(test)]
mod law_tests {
    use super::*;
    use crate::hkt::IdentityF;
    use proptest::prelude::*;

    // Nontrivial function samples selected by a generated int.
    //
    // The interchange law quantifies over a container of functions `u` and wraps
    // a *function of that function* in `pure`, so `u`'s element type must be a
    // nameable `Clone` type (a bare closure type cannot be named, and
    // `Box<dyn Fn>` is not `Clone`). `k` selects among distinct, non-identity
    // samples so both sides of the equation can disagree.
    fn pick_fn(k: i32) -> fn(i32) -> i32 {
        match k.rem_euclid(3) {
            0 => |a| a.wrapping_add(1),
            1 => |a| a.wrapping_mul(3).wrapping_sub(2),
            _ => |a| a.wrapping_sub(7),
        }
    }

    proptest! {
        // Identity: ap(pure(id), v) == v
        #[test]
        fn option_identity(x in any::<Option<i32>>()) {
            let id_fn: Option<fn(i32) -> i32> = OptionF::pure(|a| a);
            let result = OptionF::ap(id_fn, x);
            prop_assert_eq!(result, x);
        }

        // Homomorphism: ap(pure(f), pure(x)) == pure(f(x))
        #[test]
        fn option_homomorphism(x in any::<i32>()) {
            let f = |a: i32| a.wrapping_add(1);
            let left = OptionF::ap(OptionF::pure(f as fn(i32) -> i32), OptionF::pure(x));
            let right = OptionF::pure(f(x));
            prop_assert_eq!(left, right);
        }

        // Interchange: ap(u, pure(y)) == ap(pure(|f| f(y)), u)
        #[test]
        fn option_interchange(y in any::<i16>()) {
            let u: Option<fn(i16) -> i16> = Some(|a| a.wrapping_mul(2));
            let left = OptionF::ap(u, OptionF::pure(y));
            let right = OptionF::ap(
                OptionF::pure(move |f: fn(i16) -> i16| f(y)),
                Some(|a: i16| a.wrapping_mul(2)),
            );
            prop_assert_eq!(left, right);
        }

        #[cfg(any(feature = "std", feature = "alloc"))]
        #[test]
        fn vec_identity(x in prop::collection::vec(any::<i32>(), 0..10)) {
            let id_fn: Vec<fn(i32) -> i32> = VecF::pure(|a| a);
            let result = VecF::ap(id_fn, x.clone());
            prop_assert_eq!(result, x);
        }

        #[cfg(any(feature = "std", feature = "alloc"))]
        #[test]
        fn vec_homomorphism(x in any::<i32>()) {
            let f = |a: i32| a.wrapping_add(1);
            let left = VecF::ap(VecF::pure(f as fn(i32) -> i32), VecF::pure(x));
            let right = VecF::pure(f(x));
            prop_assert_eq!(left, right);
        }

        // Interchange for VecF: ap(u, pure(y)) == ap(pure(|f| f(y)), u)
        #[cfg(any(feature = "std", feature = "alloc"))]
        #[test]
        fn vec_interchange_law(y in any::<i32>(), k in any::<i32>()) {
            let u: Vec<fn(i32) -> i32> = match k.rem_euclid(3) {
                0 => vec![pick_fn(0)],
                1 => vec![pick_fn(1), pick_fn(2)],
                _ => vec![pick_fn(2), pick_fn(0), pick_fn(1)],
            };

            let left = VecF::ap(u.clone(), VecF::pure(y));
            let right = VecF::ap(VecF::pure(move |f: fn(i32) -> i32| f(y)), u);
            prop_assert_eq!(left, right);
        }

        // Identity for IdentityF: ap(pure(id), v) == v
        #[test]
        fn identity_identity_law(x in any::<i32>()) {
            let left = IdentityF::ap(IdentityF::pure(|a: i32| a), IdentityF::pure(x));
            let right = IdentityF::pure(x);
            prop_assert_eq!(left, right);
        }

        // Homomorphism for IdentityF: ap(pure(f), pure(x)) == pure(f(x))
        #[test]
        fn identity_homomorphism_law(x in any::<i32>(), k in any::<i32>()) {
            let f = move |a: i32| a.wrapping_add(k);
            let left = IdentityF::ap(IdentityF::pure(f), IdentityF::pure(x));
            let right = IdentityF::pure(f(x));
            prop_assert_eq!(left, right);
        }

        // Interchange for IdentityF.
        #[test]
        fn identity_interchange_law(y in any::<i32>(), k in any::<i32>()) {
            let u = pick_fn(k);

            let left = IdentityF::ap(u, IdentityF::pure(y));
            let right = IdentityF::ap(IdentityF::pure(move |f: fn(i32) -> i32| f(y)), u);
            prop_assert_eq!(left, right);
        }

        // Identity for ResultF, over both the Ok and Err branches: the value is
        // the generated `Result` itself, not `pure` of it.
        #[test]
        fn result_identity_law(
            x in prop::option::of(any::<i32>()).prop_map(|o| o.ok_or(-1)),
        ) {
            let id_fn: fn(i32) -> i32 = |a| a;
            let left = ResultF::<i32>::ap(ResultF::<i32>::pure(id_fn), x);
            prop_assert_eq!(left, x);
        }

        // Homomorphism for ResultF: ap(pure(f), pure(x)) == pure(f(x))
        #[test]
        fn result_homomorphism_law(x in any::<i32>(), k in any::<i32>()) {
            let f = move |a: i32| a.wrapping_add(k);
            let left = ResultF::<i32>::ap(ResultF::<i32>::pure(f), ResultF::<i32>::pure(x));
            let right = ResultF::<i32>::pure(f(x));
            prop_assert_eq!(left, right);
        }
    }
}
