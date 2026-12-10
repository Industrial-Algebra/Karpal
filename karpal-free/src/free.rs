// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#[cfg(feature = "std")]
use std::boxed::Box;

#[cfg(all(not(feature = "std"), feature = "alloc"))]
use alloc::boxed::Box;

use core::marker::PhantomData;

use karpal_core::applicative::Applicative;
use karpal_core::chain::Chain;
use karpal_core::functor::Functor;
use karpal_core::hkt::HKT;
use karpal_core::natural::NaturalTransformation;

/// Free Monad — builds a monadic computation as a data structure.
///
/// `Free<F, A>` represents a program where `F` describes the available
/// effects and `A` is the result type. Programs are built with `pure`
/// and `lift_f`, composed with `chain`, and interpreted with `fold_map`
/// using a natural transformation into any target monad.
///
/// ```text
/// Pure(a)              — a finished computation returning a
/// Roll(F<Free<F, A>>)  — one layer of effect wrapping a continuation
/// ```
pub enum Free<F: HKT, A> {
    /// A pure value — the computation is finished.
    Pure(A),
    /// A layer of effect `F` wrapping a continuation.
    Roll(Box<F::Of<Free<F, A>>>),
}

impl<F: HKT, A> Free<F, A> {
    /// Wrap a pure value into the free monad.
    pub fn pure(a: A) -> Self {
        Free::Pure(a)
    }
}

impl<F: HKT + Functor, A> Free<F, A> {
    /// Lift a single effect `F<A>` into the free monad.
    pub fn lift_f(fa: F::Of<A>) -> Self {
        Free::Roll(Box::new(F::fmap(fa, Free::Pure)))
    }

    /// Map a function over the result of this computation.
    pub fn fmap<B>(self, f: impl Fn(A) -> B) -> Free<F, B> {
        self.fmap_inner(&f)
    }

    fn fmap_inner<B>(self, f: &dyn Fn(A) -> B) -> Free<F, B> {
        match self {
            Free::Pure(a) => Free::Pure(f(a)),
            Free::Roll(ff) => Free::Roll(Box::new(F::fmap(*ff, |child| child.fmap_inner(f)))),
        }
    }

    /// Monadic bind — sequence this computation with a function that
    /// produces the next computation.
    pub fn chain<B>(self, f: impl Fn(A) -> Free<F, B>) -> Free<F, B> {
        self.chain_inner(&f)
    }

    fn chain_inner<B>(self, f: &dyn Fn(A) -> Free<F, B>) -> Free<F, B> {
        match self {
            Free::Pure(a) => f(a),
            Free::Roll(ff) => Free::Roll(Box::new(F::fmap(*ff, |child| child.chain_inner(f)))),
        }
    }

    /// Interpret this free monad into a target monad `M` using a natural
    /// transformation `NT: F ~> M`.
    ///
    /// This is the core interpreter: it collapses the free structure by
    /// translating each `F` effect into `M` and sequencing with `M::chain`.
    pub fn fold_map<M, NT>(self) -> M::Of<A>
    where
        M: Applicative + Chain,
        NT: NaturalTransformation<F, M>,
    {
        match self {
            Free::Pure(a) => M::pure(a),
            Free::Roll(ff) => {
                let mapped = F::fmap(*ff, |child| child.fold_map::<M, NT>());
                let m_ma: M::Of<M::Of<A>> = NT::transform(mapped);
                M::chain(m_ma, |x| x)
            }
        }
    }
}

/// HKT marker for `Free<F, _>`.
pub struct FreeF<F: HKT>(PhantomData<F>);

impl<F: HKT> HKT for FreeF<F> {
    type Of<T> = Free<F, T>;
}

impl<F: HKT + Functor> Functor for FreeF<F> {
    fn fmap<A, B>(fa: Free<F, A>, f: impl Fn(A) -> B) -> Free<F, B> {
        fa.fmap(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use karpal_core::hkt::OptionF;

    #[test]
    fn pure_value() {
        let free = Free::<OptionF, i32>::pure(42);
        match free {
            Free::Pure(v) => assert_eq!(v, 42),
            Free::Roll(_) => panic!("expected Pure"),
        }
    }

    #[test]
    fn lift_f_some() {
        let free = Free::<OptionF, i32>::lift_f(Some(1));
        match free {
            Free::Roll(ff) => match *ff {
                Some(Free::Pure(v)) => assert_eq!(v, 1),
                _ => panic!("expected Some(Pure(1))"),
            },
            Free::Pure(_) => panic!("expected Roll"),
        }
    }

    #[test]
    fn fmap_pure() {
        let free = Free::<OptionF, i32>::pure(2).fmap(|x| x * 3);
        match free {
            Free::Pure(v) => assert_eq!(v, 6),
            Free::Roll(_) => panic!("expected Pure"),
        }
    }

    #[test]
    fn fmap_roll() {
        let free = Free::<OptionF, i32>::lift_f(Some(5)).fmap(|x| x + 10);
        match free {
            Free::Roll(ff) => match *ff {
                Some(Free::Pure(v)) => assert_eq!(v, 15),
                _ => panic!("expected Some(Pure(15))"),
            },
            Free::Pure(_) => panic!("expected Roll"),
        }
    }

    #[test]
    fn chain_pure() {
        let free = Free::<OptionF, i32>::pure(1).chain(|x| Free::pure(x + 1));
        match free {
            Free::Pure(v) => assert_eq!(v, 2),
            Free::Roll(_) => panic!("expected Pure"),
        }
    }

    #[test]
    fn chain_roll() {
        let free = Free::<OptionF, i32>::lift_f(Some(10)).chain(|x| Free::pure(x * 2));
        // Roll(Some(Pure(10))).chain(f)
        // = Roll(fmap(Some(Pure(10)), |child| child.chain(f)))
        // = Roll(Some(Pure(10).chain(f)))
        // = Roll(Some(f(10)))
        // = Roll(Some(Pure(20)))
        match free {
            Free::Roll(ff) => match *ff {
                Some(Free::Pure(v)) => assert_eq!(v, 20),
                _ => panic!("expected Some(Pure(20))"),
            },
            Free::Pure(_) => panic!("expected Roll"),
        }
    }

    #[test]
    fn chain_associativity() {
        let _m = Free::<OptionF, i32>::pure(5);
        let _f = |x: i32| Free::<OptionF, i32>::pure(x + 1);
        let _g = |x: i32| Free::<OptionF, i32>::pure(x * 2);

        // m.chain(f).chain(g)
        let left = Free::<OptionF, i32>::pure(5)
            .chain(|x| Free::pure(x + 1))
            .chain(|x| Free::pure(x * 2));

        // m.chain(|x| f(x).chain(g))
        let right = Free::<OptionF, i32>::pure(5)
            .chain(|x| Free::<OptionF, i32>::pure(x + 1).chain(|y| Free::pure(y * 2)));

        match (left, right) {
            (Free::Pure(l), Free::Pure(r)) => assert_eq!(l, r),
            _ => panic!("expected both Pure"),
        }
    }

    // Natural transformation: Option ~> Option (identity)
    struct OptionId;
    impl NaturalTransformation<OptionF, OptionF> for OptionId {
        fn transform<A>(fa: Option<A>) -> Option<A> {
            fa
        }
    }

    #[test]
    fn fold_map_pure() {
        let free = Free::<OptionF, i32>::pure(42);
        let result = free.fold_map::<OptionF, OptionId>();
        assert_eq!(result, Some(42));
    }

    #[test]
    fn fold_map_roll() {
        let free = Free::<OptionF, i32>::lift_f(Some(10));
        let result = free.fold_map::<OptionF, OptionId>();
        assert_eq!(result, Some(10));
    }

    #[test]
    fn fold_map_chain_then_interpret() {
        let free = Free::<OptionF, i32>::lift_f(Some(3)).chain(|x| Free::lift_f(Some(x * 10)));
        let result = free.fold_map::<OptionF, OptionId>();
        assert_eq!(result, Some(30));
    }

    #[test]
    fn functor_impl_works() {
        let free = Free::<OptionF, i32>::pure(5);
        let result = <FreeF<OptionF> as Functor>::fmap(free, |x| x + 10);
        match result {
            Free::Pure(v) => assert_eq!(v, 15),
            Free::Roll(_) => panic!("expected Pure"),
        }
    }
}

#[cfg(test)]
mod law_tests {
    use super::*;
    use karpal_core::hkt::OptionF;
    use proptest::prelude::*;

    #[cfg(all(not(feature = "std"), feature = "alloc"))]
    use alloc::{vec, vec::Vec};

    // Helper to extract Pure value for comparison
    fn extract_pure<F: HKT, A>(free: Free<F, A>) -> Option<A> {
        match free {
            Free::Pure(a) => Some(a),
            Free::Roll(_) => None,
        }
    }

    proptest! {
        // Functor identity: fmap(id, fa) == fa
        #[test]
        fn functor_identity(x in any::<i32>()) {
            let free = Free::<OptionF, i32>::pure(x);
            let result = free.fmap(|a| a);
            prop_assert_eq!(extract_pure(result), Some(x));
        }

        // Functor composition: fmap(g . f, fa) == fmap(g, fmap(f, fa))
        #[test]
        fn functor_composition(x in any::<i32>()) {
            let f = |a: i32| a.wrapping_add(1);
            let g = |a: i32| a.wrapping_mul(2);

            let left = Free::<OptionF, i32>::pure(x).fmap(|a| g(f(a)));
            let right = Free::<OptionF, i32>::pure(x).fmap(f).fmap(g);
            prop_assert_eq!(extract_pure(left), extract_pure(right));
        }

        // Monad left identity: pure(a).chain(f) == f(a)
        #[test]
        fn monad_left_identity(x in any::<i32>()) {
            let f = |a: i32| Free::<OptionF, i32>::pure(a.wrapping_mul(2));
            let left = Free::<OptionF, i32>::pure(x).chain(f);
            let right = f(x);
            prop_assert_eq!(extract_pure(left), extract_pure(right));
        }

        // Monad right identity: m.chain(pure) == m
        #[test]
        fn monad_right_identity(x in any::<i32>()) {
            let m = Free::<OptionF, i32>::pure(x);
            let result = m.chain(Free::pure);
            prop_assert_eq!(extract_pure(result), Some(x));
        }
    }

    // ---- The F8 headline: interpreter commutes with the program -------------
    //
    // Three equations, each quantified over three instances and, per instance,
    // *two* interpreters — one of which destroys the effect (`OptionDropAll`,
    // `ResultFixErr`, `VecEmpty`-like), so an interpreter that never applies its
    // `NT` cannot pass both.
    //
    //   lift  : fold_map(lift_f(fa))      == NT::transform(fa)
    //   pure  : fold_map(pure(a))         == M::pure(a)
    //   bind  : fold_map(p.chain(k))      == M::chain(fold_map(p), |a| fold_map(k(a)))
    use crate::test_support::{
        OptionDropAll, OptionIdentity, OptionToVec, ResultFixErr, ResultToOption, VecReverse,
        VecToFirst, free_program3,
    };
    use karpal_core::hkt::{ResultF, VecF};

    fn lift_is_preserved<F, M, NT>(fa: F::Of<i32>) -> (M::Of<i32>, M::Of<i32>)
    where
        F: HKT + Functor,
        M: Applicative + Chain,
        NT: NaturalTransformation<F, M>,
        F::Of<i32>: Clone,
    {
        let got = Free::<F, i32>::lift_f(fa.clone()).fold_map::<M, NT>();
        (got, NT::transform(fa))
    }

    fn pure_is_preserved<F, M, NT>(a: i32) -> (M::Of<i32>, M::Of<i32>)
    where
        F: HKT + Functor,
        M: Applicative + Chain,
        NT: NaturalTransformation<F, M>,
    {
        (Free::<F, i32>::pure(a).fold_map::<M, NT>(), M::pure(a))
    }

    fn bind_is_preserved<F, M, NT>(
        fx: F::Of<i32>,
        fy: F::Of<i32>,
        fz: F::Of<i32>,
        fw: F::Of<i32>,
    ) -> (M::Of<i32>, M::Of<i32>)
    where
        F: HKT + Functor,
        M: Applicative + Chain,
        NT: NaturalTransformation<F, M>,
        F::Of<i32>: Clone,
    {
        // `p` is depth >= 3 with effectful leaves; `k` is a further effectful
        // step, so the right-hand side really has to sequence two runs of the
        // interpreter rather than reuse one.
        let program = || free_program3::<F>(fx.clone(), fy.clone(), fz.clone());
        let step = |fw: F::Of<i32>| {
            move |a: i32| Free::<F, i32>::lift_f(F::fmap(fw.clone(), move |w| w.wrapping_add(a)))
        };
        let left = program().chain(step(fw.clone())).fold_map::<M, NT>();
        let right = M::chain(program().fold_map::<M, NT>(), |a: i32| {
            step(fw.clone())(a).fold_map::<M, NT>()
        });
        (left, right)
    }

    proptest! {
        #[test]
        fn defining_laws_over_option_source(
            fx in any::<Option<i32>>(),
            fy in any::<Option<i32>>(),
            fz in any::<Option<i32>>(),
            fw in any::<Option<i32>>(),
            a in any::<i32>(),
        ) {
            // interpreter 1: OptionF ~> VecF (`Some(a) => [a]`)
            let (l, r) = lift_is_preserved::<OptionF, VecF, OptionToVec>(fx);
            prop_assert_eq!(l, r);
            let (l, r) = pure_is_preserved::<OptionF, VecF, OptionToVec>(a);
            prop_assert_eq!(l, r);
            let (l, r) = bind_is_preserved::<OptionF, VecF, OptionToVec>(fx, fy, fz, fw);
            prop_assert_eq!(l, r);

            // interpreter 2: OptionF ~> OptionF that drops every effect
            let (l, r) = lift_is_preserved::<OptionF, OptionF, OptionDropAll>(fx);
            prop_assert_eq!(l, r);
            let (l, r) = pure_is_preserved::<OptionF, OptionF, OptionDropAll>(a);
            prop_assert_eq!(l, r);
            let (l, r) = bind_is_preserved::<OptionF, OptionF, OptionDropAll>(fx, fy, fz, fw);
            prop_assert_eq!(l, r);
        }

        #[test]
        fn defining_laws_over_vec_source(
            fx in prop::collection::vec(any::<i32>(), 0..3),
            fy in prop::collection::vec(any::<i32>(), 0..3),
            fz in prop::collection::vec(any::<i32>(), 0..3),
            fw in prop::collection::vec(any::<i32>(), 0..3),
            a in any::<i32>(),
        ) {
            // interpreter 1: VecF ~> OptionF (first element)
            let (l, r) = lift_is_preserved::<VecF, OptionF, VecToFirst>(fx.clone());
            prop_assert_eq!(l, r);
            let (l, r) = pure_is_preserved::<VecF, OptionF, VecToFirst>(a);
            prop_assert_eq!(l, r);
            let (l, r) =
                bind_is_preserved::<VecF, OptionF, VecToFirst>(fx.clone(), fy.clone(), fz.clone(), fw.clone());
            prop_assert_eq!(l, r);

            // interpreter 2: VecF ~> VecF (reversing)
            let (l, r) = lift_is_preserved::<VecF, VecF, VecReverse>(fx.clone());
            prop_assert_eq!(l, r);
            let (l, r) = pure_is_preserved::<VecF, VecF, VecReverse>(a);
            prop_assert_eq!(l, r);
            let (l, r) = bind_is_preserved::<VecF, VecF, VecReverse>(fx, fy, fz, fw);
            prop_assert_eq!(l, r);
        }

        #[test]
        fn defining_laws_over_result_source(
            fx in any::<Result<i32, i32>>(),
            fy in any::<Result<i32, i32>>(),
            fz in any::<Result<i32, i32>>(),
            fw in any::<Result<i32, i32>>(),
            a in any::<i32>(),
        ) {
            // interpreter 1: ResultF<i32> ~> OptionF
            let (l, r) = lift_is_preserved::<ResultF<i32>, OptionF, ResultToOption>(fx);
            prop_assert_eq!(l, r);
            let (l, r) = pure_is_preserved::<ResultF<i32>, OptionF, ResultToOption>(a);
            prop_assert_eq!(l, r);
            let (l, r) = bind_is_preserved::<ResultF<i32>, OptionF, ResultToOption>(fx, fy, fz, fw);
            prop_assert_eq!(l, r);

            // interpreter 2: ResultF<i32> ~> ResultF<i32>, every effect `Err(7)`
            let (l, r) = lift_is_preserved::<ResultF<i32>, ResultF<i32>, ResultFixErr>(fx);
            prop_assert_eq!(l, r);
            let (l, r) = pure_is_preserved::<ResultF<i32>, ResultF<i32>, ResultFixErr>(a);
            prop_assert_eq!(l, r);
            let (l, r) = bind_is_preserved::<ResultF<i32>, ResultF<i32>, ResultFixErr>(fx, fy, fz, fw);
            prop_assert_eq!(l, r);
        }
    }

    // The generator above is only as good as its shape: prove the program is a
    // three-deep `Roll` nest whose leaves are the caller's effects.
    #[test]
    fn program3_is_three_deep_with_effectful_leaves() {
        let p = free_program3::<OptionF>(Some(1), Some(2), Some(3));
        match p {
            Free::Roll(level1) => match *level1 {
                Some(Free::Roll(level2)) => match *level2 {
                    Some(Free::Roll(level3)) => match *level3 {
                        Some(Free::Pure(v)) => assert_eq!(v, 6),
                        _ => panic!("third leaf is not an effectful Pure"),
                    },
                    _ => panic!("depth 2 is not a Roll"),
                },
                _ => panic!("depth 1 is not a Roll"),
            },
            _ => panic!("depth 0 is not a Roll"),
        }
    }

    // An effectful leaf really is effectful: `None` / `[]` / `Err` survive the
    // interpretation instead of being turned into a value.
    #[test]
    fn effectful_leaves_short_circuit_the_interpretation() {
        assert_eq!(
            free_program3::<OptionF>(None, Some(1), Some(2)).fold_map::<OptionF, OptionIdentity>(),
            None
        );
        assert_eq!(
            free_program3::<VecF>(vec![], vec![1], vec![2]).fold_map::<VecF, VecReverse>(),
            Vec::<i32>::new()
        );
        assert_eq!(
            free_program3::<ResultF<i32>>(Err(7), Ok(1), Ok(2))
                .fold_map::<OptionF, ResultToOption>(),
            None
        );
    }
}
