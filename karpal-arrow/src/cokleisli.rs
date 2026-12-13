// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#[cfg(all(not(feature = "std"), feature = "alloc"))]
use alloc::rc::Rc;
#[cfg(feature = "std")]
use std::rc::Rc;

use core::marker::PhantomData;

use karpal_core::comonad::Comonad;
use karpal_core::extend::Extend;
use karpal_core::hkt::{EnvF, HKT, HKT2};

/// Cokleisli arrow: `W<A> -> B` for a Comonad `W`.
///
/// `CokleisliF<W>` is a two-parameter type constructor where
/// `P<A, B> = Rc<dyn Fn(W::Of<A>) -> B>`.
///
/// Built-in [`Semigroupoid`](crate::Semigroupoid) and
/// [`Category`](crate::Category) instances are provided for `IdentityF`,
/// `NonEmptyVecF`, and **all** `EnvF<E>` where `E: Clone + 'static`
/// (including downstream user-defined environment types).
pub struct CokleisliF<W: HKT>(PhantomData<W>);

impl<W: HKT> HKT2 for CokleisliF<W> {
    type P<A, B> = Rc<dyn Fn(W::Of<A>) -> B>;
}

macro_rules! impl_cokleisli {
    ($W:ty) => {
        impl $crate::Semigroupoid for $crate::CokleisliF<$W> {
            fn compose<A: Clone + 'static, B: Clone + 'static, C: Clone + 'static>(
                f: Rc<dyn Fn(<$W as HKT>::Of<B>) -> C>,
                g: Rc<dyn Fn(<$W as HKT>::Of<A>) -> B>,
            ) -> Rc<dyn Fn(<$W as HKT>::Of<A>) -> C>
            where
                <$W as HKT>::Of<A>: Clone,
                <$W as HKT>::Of<B>: Clone,
            {
                Rc::new(move |wa: <$W as HKT>::Of<A>| {
                    let wb = <$W as Extend>::extend(wa, |wa: &<$W as HKT>::Of<A>| g(wa.clone()));
                    f(wb)
                })
            }
        }

        impl $crate::Category for $crate::CokleisliF<$W> {
            fn id<A: Clone + 'static>() -> Rc<dyn Fn(<$W as HKT>::Of<A>) -> A> {
                Rc::new(|wa: <$W as HKT>::Of<A>| <$W as Comonad>::extract(&wa))
            }
        }
    };
}

// Generate impls for standard comonads.
// Note: OptionF is intentionally omitted — it is not a Comonad because
// `extract` panics on `None`. Cokleisli requires `id = extract`, which
// must be total. See karpal-core/src/comonad.rs for details.
impl_cokleisli!(karpal_core::hkt::IdentityF);
#[cfg(any(feature = "std", feature = "alloc"))]
impl_cokleisli!(karpal_core::hkt::NonEmptyVecF);

impl<E: Clone + 'static> crate::Semigroupoid for CokleisliF<EnvF<E>> {
    fn compose<A: Clone + 'static, B: Clone + 'static, C: Clone + 'static>(
        f: Rc<dyn Fn((E, B)) -> C>,
        g: Rc<dyn Fn((E, A)) -> B>,
    ) -> Rc<dyn Fn((E, A)) -> C> {
        Rc::new(move |wa: (E, A)| {
            let wb = <EnvF<E> as Extend>::extend(wa, |wa: &(E, A)| g(wa.clone()));
            f(wb)
        })
    }
}

impl<E: Clone + 'static> crate::Category for CokleisliF<EnvF<E>> {
    fn id<A: Clone + 'static>() -> Rc<dyn Fn((E, A)) -> A> {
        Rc::new(|wa: (E, A)| <EnvF<E> as Comonad>::extract(&wa))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use karpal_core::hkt::{IdentityF, NonEmptyVec, NonEmptyVecF};

    use crate::category::Category;
    use crate::semigroupoid::Semigroupoid;

    type CoId = CokleisliF<IdentityF>;
    type CoNev = CokleisliF<NonEmptyVecF>;
    type CoEnvI32 = CokleisliF<karpal_core::hkt::EnvF<i32>>;

    #[test]
    fn identity_id() {
        let id = CoId::id::<i32>();
        assert_eq!(id(42), 42);
    }

    #[test]
    fn identity_compose() {
        let f: Rc<dyn Fn(i32) -> i32> = Rc::new(|x| x + 1);
        let g: Rc<dyn Fn(i32) -> i32> = Rc::new(|x| x * 2);
        let fg = CoId::compose(f, g);
        assert_eq!(fg(3), 7); // (3 * 2) + 1
    }

    #[test]
    fn nonemptyvec_id() {
        let id = CoNev::id::<i32>();
        let nev = NonEmptyVec::new(42, vec![1, 2]);
        assert_eq!(id(nev), 42); // extract = head
    }

    #[test]
    fn nonemptyvec_compose() {
        let f: Rc<dyn Fn(NonEmptyVec<i32>) -> i32> = Rc::new(|nev| nev.head + 1);
        let g: Rc<dyn Fn(NonEmptyVec<i32>) -> i32> = Rc::new(|nev| nev.iter().sum());
        let fg = CoNev::compose(f, g);
        let nev = NonEmptyVec::new(1, vec![2, 3]);
        // extend(nev, g) produces sums of suffixes: [6, 5, 3]
        // then f extracts head + 1 = 7
        assert_eq!(fg(nev), 7);
    }

    #[test]
    fn env_id() {
        let id = CoEnvI32::id::<String>();
        assert_eq!(id((42, "hello".to_string())), "hello");
    }

    #[test]
    fn env_compose() {
        let f: Rc<dyn Fn((i32, String)) -> String> = Rc::new(|(e, s)| format!("{}:{}", e, s));
        let g: Rc<dyn Fn((i32, i32)) -> String> = Rc::new(|(e, a)| format!("{}+{}", e, a));
        let fg = CoEnvI32::compose(f, g);
        // extend((10, 5), g) = (10, g(&(10, 5))) = (10, "10+5")
        // f((10, "10+5")) = "10:10+5"
        assert_eq!(fg((10, 5)), "10:10+5");
    }
}

#[cfg(test)]
mod law_tests {
    use super::*;
    use karpal_core::hkt::{IdentityF, NonEmptyVec, NonEmptyVecF};

    use crate::category::Category;
    use crate::semigroupoid::Semigroupoid;

    use proptest::prelude::*;

    type CoId = CokleisliF<IdentityF>;
    type CoNev = CokleisliF<NonEmptyVecF>;

    fn nonemptyvec_strategy<T: core::fmt::Debug + Clone + 'static>(
        elem: impl Strategy<Value = T> + Clone + 'static,
    ) -> impl Strategy<Value = NonEmptyVec<T>> {
        (elem.clone(), prop::collection::vec(elem, 0..5))
            .prop_map(|(head, tail)| NonEmptyVec::new(head, tail))
    }

    proptest! {
        // Category left identity: compose(id(), f) == f
        #[test]
        fn identity_left_identity(x in any::<i16>()) {
            let f = || -> Rc<dyn Fn(i16) -> i16> { Rc::new(|a| a.wrapping_mul(2)) };
            let left = CoId::compose(CoId::id(), f());
            let right = f();
            prop_assert_eq!(left(x), right(x));
        }

        // Category right identity: compose(f, id()) == f
        #[test]
        fn identity_right_identity(x in any::<i16>()) {
            let f = || -> Rc<dyn Fn(i16) -> i16> { Rc::new(|a| a.wrapping_mul(2)) };
            let left = CoId::compose(f(), CoId::id());
            let right = f();
            prop_assert_eq!(left(x), right(x));
        }

        // Semigroupoid associativity for IdentityF
        #[test]
        fn identity_associativity(x in any::<i16>()) {
            let f = || -> Rc<dyn Fn(i16) -> i16> { Rc::new(|a| a.wrapping_add(1)) };
            let g = || -> Rc<dyn Fn(i16) -> i16> { Rc::new(|a| a.wrapping_mul(2)) };
            let h = || -> Rc<dyn Fn(i16) -> i16> { Rc::new(|a| a.wrapping_sub(3)) };

            let left = CoId::compose(f(), CoId::compose(g(), h()));
            let right = CoId::compose(CoId::compose(f(), g()), h());
            prop_assert_eq!(left(x), right(x));
        }

        // Category left identity for NonEmptyVecF
        #[test]
        fn nev_left_identity(w in nonemptyvec_strategy(any::<i8>())) {
            let f = || -> Rc<dyn Fn(NonEmptyVec<i8>) -> i8> { Rc::new(|nev| nev.head.wrapping_mul(2)) };
            let left = CoNev::compose(CoNev::id(), f());
            let right = f();
            prop_assert_eq!(left(w.clone()), right(w));
        }

        // Category right identity for NonEmptyVecF
        #[test]
        fn nev_right_identity(w in nonemptyvec_strategy(any::<i8>())) {
            let f = || -> Rc<dyn Fn(NonEmptyVec<i8>) -> i8> { Rc::new(|nev| nev.head.wrapping_mul(2)) };
            let left = CoNev::compose(f(), CoNev::id());
            let right = f();
            prop_assert_eq!(left(w.clone()), right(w));
        }
    }
}
