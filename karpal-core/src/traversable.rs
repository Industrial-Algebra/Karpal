// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use crate::applicative::Applicative;
use crate::foldable::Foldable;
use crate::functor::Functor;
#[cfg(any(feature = "std", feature = "alloc"))]
use crate::hkt::VecF;
use crate::hkt::{OptionF, ResultF};
#[cfg(all(not(feature = "std"), feature = "alloc"))]
use alloc::vec::Vec;

/// Traversable: a Functor + Foldable that can be traversed with an effect.
///
/// # Laws
///
/// Written for `t : Traversable` with `traverse<G>(fa, f) : G<t::Of<B>>`
/// for `f : A -> G<B>` and any `G : Applicative`. `G::fmap` / `G::pure`
/// are the effect's own operations.
///
/// - **Identity:** `traverse::<G, _, _, _>(fa, G::pure) == G::pure(fa)`
///   — traversing with the effect's own `pure` is wrapping the whole
///   structure in `pure`. (Hand-verified on `VecF` with `G = OptionF`.)
/// - **Composition** (composed effects): for `f : A -> G<B>` and
///   `g : B -> H<C>`, let `G ∘ H` be the applicative composition of the
///   two effects (`pure := G::pure ∘ H::pure`, `ap` applied layer by
///   layer); then
///   `traverse::<G ∘ H, _, _, _>(fa, |a| G::fmap(f(a), g))
///     == G::fmap(traverse::<G, _, _, _>(fa, f), |tb| traverse::<H, _, _, _>(tb, g))`.
///   Both sides have type `G<H<t::Of<C>>>`. (`ComposeF` in `compose.rs`
///   is the type-level composition of two functors but implements only
///   `Functor` — it has no `Applicative` instance — so the composed
///   effect is written `G ∘ H`, not as `traverse::<ComposeF<G, H>, ...>`.)
/// - **Naturality** (of the effect): for an applicative natural
///   transformation `η : G -> H` (`η.or_else`-style: `η(G::pure(a)) == H::pure(a)`
///   and `η(G::ap(gf, ga)) == H::ap(η(gf), η(ga))`),
///   `η(traverse::<G, _, _, _>(fa, f)) == traverse::<H, _, _, _>(fa, |a| η(f(a)))`.
///   Both sides have type `H<t::Of<B>>`.
///
/// These are stated in mathematical notation because the composed effect
/// above, and applicative natural transformations, are not expressible as
/// `impl Trait` arguments of `traverse` itself.
/// The identity law is the one directly expressible and tested; the
/// other two are **not yet witnessed by property tests** — see the
/// audit law inventory.
pub trait Traversable: Functor + Foldable {
    /// Traverse `fa`, applying the effectful `f` to each element and
    /// sequencing the results.
    ///
    /// Returns `Self::Of<B>` wrapped in the effect `G`: every effect from
    /// `f` runs (left to right), and the structure is rebuilt inside `G`.
    fn traverse<G, A, B, F>(fa: Self::Of<A>, f: F) -> G::Of<Self::Of<B>>
    where
        G: Applicative,
        F: Fn(A) -> G::Of<B>,
        B: Clone;
}

impl Traversable for OptionF {
    fn traverse<G, A, B, F>(fa: Option<A>, f: F) -> G::Of<Option<B>>
    where
        G: Applicative,
        F: Fn(A) -> G::Of<B>,
        B: Clone,
    {
        match fa {
            None => G::pure(None),
            Some(a) => G::fmap(f(a), |b| Some(b)),
        }
    }
}

impl<E: Clone> Traversable for ResultF<E> {
    fn traverse<G, A, B, F>(fa: Result<A, E>, f: F) -> G::Of<Result<B, E>>
    where
        G: Applicative,
        F: Fn(A) -> G::Of<B>,
        B: Clone,
    {
        match fa {
            Err(e) => G::pure(Err(e)),
            Ok(a) => G::fmap(f(a), Ok),
        }
    }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl Traversable for VecF {
    fn traverse<G, A, B, F>(fa: Vec<A>, f: F) -> G::Of<Vec<B>>
    where
        G: Applicative,
        F: Fn(A) -> G::Of<B>,
        B: Clone,
    {
        let init: G::Of<Vec<B>> = G::pure(Vec::new());
        fa.into_iter().fold(init, |acc, a| {
            let gb = f(a);
            G::ap(
                G::fmap(acc, |v: Vec<B>| {
                    move |b: B| {
                        let mut v = v.clone();
                        v.push(b);
                        v
                    }
                }),
                gb,
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(all(not(feature = "std"), feature = "alloc"))]
    use alloc::vec;

    #[test]
    fn option_traverse_some() {
        let result = OptionF::traverse::<OptionF, _, _, _>(Some(3), |x| Some(x * 2));
        assert_eq!(result, Some(Some(6)));
    }

    #[test]
    fn option_traverse_none() {
        let result = OptionF::traverse::<OptionF, i32, i32, _>(None, |x| Some(x * 2));
        assert_eq!(result, Some(None));
    }

    #[test]
    fn option_traverse_effect_fails() {
        let result = OptionF::traverse::<OptionF, _, _, _>(Some(3), |_x| None::<i32>);
        assert_eq!(result, None);
    }

    #[test]
    fn result_traverse_ok() {
        let result = ResultF::<&str>::traverse::<OptionF, _, _, _>(Ok(3), |x| Some(x * 2));
        assert_eq!(result, Some(Ok(6)));
    }

    #[test]
    fn result_traverse_err() {
        let result = ResultF::<&str>::traverse::<OptionF, i32, i32, _>(Err("bad"), |x| Some(x * 2));
        assert_eq!(result, Some(Err("bad")));
    }

    #[cfg(any(feature = "std", feature = "alloc"))]
    #[test]
    fn vec_traverse_all_some() {
        let result = VecF::traverse::<OptionF, _, _, _>(vec![1, 2, 3], |x| Some(x * 2));
        assert_eq!(result, Some(vec![2, 4, 6]));
    }

    #[cfg(any(feature = "std", feature = "alloc"))]
    #[test]
    fn vec_traverse_one_none() {
        let result = VecF::traverse::<OptionF, _, _, _>(vec![1, 2, 3], |x| {
            if x == 2 { None } else { Some(x * 2) }
        });
        assert_eq!(result, None);
    }

    #[cfg(any(feature = "std", feature = "alloc"))]
    #[test]
    fn vec_traverse_empty() {
        let result = VecF::traverse::<OptionF, i32, i32, _>(vec![], |x| Some(x * 2));
        assert_eq!(result, Some(vec![]));
    }
}

#[cfg(test)]
mod law_tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        // Identity: traverse(fa, Some) == Some(fa)
        #[test]
        fn option_identity(x in any::<Option<i32>>()) {
            let result = OptionF::traverse::<OptionF, _, _, _>(x, Some);
            prop_assert_eq!(result, Some(x));
        }

        #[cfg(any(feature = "std", feature = "alloc"))]
        #[test]
        fn vec_identity(x in prop::collection::vec(any::<i32>(), 0..10)) {
            let result = VecF::traverse::<OptionF, _, _, _>(x.clone(), Some);
            prop_assert_eq!(result, Some(x));
        }
    }
}
