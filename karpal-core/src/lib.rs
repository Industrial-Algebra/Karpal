// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg_attr(not(feature = "std"), no_std)]

//! # karpal-core
//!
//! The foundational typeclass layer of [Karpal]: `HKT` constructor
//! markers, the `Functor` → `Applicative` → `Monad` hierarchy, the
//! comonad stack, `Contravariant`/`Invariant`/`Divisible`/`Decide`,
//! `Foldable`/`Traversable`, `Bifunctor`, `Semigroup`/`Monoid`, natural
//! and dinatural transformations, and adjunctions. Every typeclass is
//! `no_std`-first; allocating instances (`VecF`, `String`, `NonEmptyVecF`)
//! live behind the `alloc` feature.
//!
//! # Laws
//!
//! Each typeclass documents its laws on the trait. Property-based law
//! tests generally live in the trait's module under `law_tests`; some
//! instances are witnessed by fixed-example tests under `tests` instead.
//! Exactly which instances are witnessed by which kind of test — and
//! which have `ObligationBundle` constructors — is the 0.10 audit's
//! per-trait law inventory in `docs/plans/audit-0.10-karpal-core-r1.md`.
//!
//! # Numeric instances
//!
//! Integer `Semigroup`/`Monoid` instances use **wrapping** arithmetic
//! (total and associative in every build profile). Floating-point
//! instances use IEEE-754 arithmetic and are therefore only
//! **approximately** associative — see the caveat on [`Semigroup`].
//!
//! ## Features
//!
//! - `std` (default): enables `std`-only instances (`String`, `VecF`,
//!   `Box<dyn Fn>`-backed constructors).
//! - `alloc`: enables the allocating instances without `std` (pulls
//!   `extern crate alloc`). Implied by `std` for the purposes of the
//!   gated instances.
//!
//! With neither feature the crate is `no_std` with no allocator. The
//! constructors available in that configuration include `OptionF`,
//! `ResultF`, `IdentityF`, `EnvF`, `ResultBF`, `TupleF`, `ComposeF`, the
//! `Sum`/`Product`/`Min`/`Max`/`First`/`Last` newtypes, tuples, and the
//! primitive instances — this list is illustrative, not exhaustive.
//! `PredicateF` and `ContF` are **not** available (they store
//! `Box<dyn Fn>`), nor are `VecF`, `String`, or `NonEmptyVecF`.
//!
//! [Karpal]: https://github.com/Industrial-Algebra/Karpal

#[cfg(all(not(feature = "std"), feature = "alloc"))]
extern crate alloc;

/// Adjunctions `F ⊣ U` in the covariant, contravariant, and profunctor
/// settings, with their unit/counit triangle identities and the derived
/// monads and comonads.
pub mod adjunction;
/// `Alt`: a `Functor` with an associative choice operation (`alt`).
pub mod alt;
/// `Alternative`: `Applicative` + `Plus` as a blanket impl, adding no
/// methods of its own.
pub mod alternative;
/// `Applicative`: an `Apply` that can lift a pure value, plus the
/// `pure`/`Apply` coherence laws.
pub mod applicative;
/// `Apply`: a `Functor` that can apply a wrapped function to a wrapped
/// value.
pub mod apply;
/// `Bifunctor`: maps over both type parameters of a two-parameter
/// constructor (`bimap`, `first`, `second`).
pub mod bifunctor;
/// `Chain` (flatMap): an `Apply` with monadic bind, plus the
/// associativity law.
pub mod chain;
/// `Coend`: the existential `∫^A P(A, A)` of a profunctor — a
/// `P::P<A, A>` for some hidden `A`.
pub mod coend;
/// `Comonad`: the categorical dual of `Monad` — `extract` a value from a
/// context and `extend` a context-aware function over the structure.
pub mod comonad;
/// `ComonadEnv`: a `Comonad` with an askable, locally-modifiable
/// environment (the `EnvF` instance).
pub mod comonad_env;
/// `ComonadStore`: a `Comonad` with a notion of position and `peek` (the
/// `StoreF` instance).
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod comonad_store;
/// `ComonadTraced`: a `Comonad` with a monoidal trace/accumulator (the
/// `TracedF` instance).
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod comonad_traced;
/// `ComposeF`: the composition `(F . G)(A) = F(G(A))` of two type
/// constructors, itself an `HKT` and a `Functor`.
pub mod compose;
/// `Conclude`: the contravariant analogue of `Plus`, adding `conclude` as
/// the identity for `choose`.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod conclude;
/// `Contravariant`: lifts a function `B -> A` into `F<A> -> F<B>`, with
/// the `PredicateF` instance.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod contravariant;
/// Lifetime-aware contravariant encoding (`HKTLt`) that carries a lifetime
/// through the associated type, so borrowed data needs no `'static`.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod contravariant_lt;
/// `Decide`: the contravariant analogue of `Alt` — `choose` splits `C`
/// into an `A` or a `B`.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod decide;
/// `DinaturalTransformation`: components `P<A, A> -> Q<A, A>` satisfying
/// the dinaturality (hexagon) condition.
pub mod dinatural;
/// `Divide`: the contravariant analogue of `Apply` — `divide` splits `C`
/// into an `(A, B)` pair.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod divide;
/// `Divisible`: the contravariant analogue of `Applicative`, adding
/// `conquer` as the identity for `divide`.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod divisible;
/// `End`: the universal `∫_A P(A, A)` of a profunctor — a `run`
/// polymorphic in `A`.
pub mod end;
/// `Extend`: the dual of `Chain` — `extend` applies a context-aware
/// function at every position in the structure.
pub mod extend;
/// `Foldable`: folds a structure to a summary value via `fold_right` and
/// `fold_map`.
pub mod foldable;
/// `Functor`: lifts a function `A -> B` into `F<A> -> F<B>`, with the
/// identity and composition laws.
pub mod functor;
/// `FunctorFilter`: a `Functor` that can filter elements while mapping
/// (`filter_map`, `filter`).
pub mod functor_filter;
/// The `HKT`/`HKT2` constructor-marker encoding and the concrete
/// constructors (`OptionF`, `ResultF`, `VecF`, `IdentityF`, `EnvF`, …).
pub mod hkt;
/// `Invariant`: maps with a forward function and a backward-direction
/// function, requiring neither variance.
pub mod invariant;
/// The `do_!` monadic do-notation macro, desugaring bindings into nested
/// `Chain::chain` calls.
#[macro_use]
pub mod macros;
/// `Monad`: `Applicative` + `Chain` as a blanket impl, with the monad
/// identity laws.
pub mod monad;
/// `Monoid`: a `Semigroup` with an identity element (`empty`), for
/// primitives, `String`, `Vec`, and tuples.
pub mod monoid;
/// `NaturalTransformation`: a structure-preserving map between functors,
/// with the `Option`/`Vec` conversions.
pub mod natural;
/// Newtype wrappers (`Sum`, `Product`, `Min`, `Max`, `First`, `Last`)
/// selecting alternative `Semigroup`/`Monoid` instances.
pub mod newtype;
/// `Plus`: an `Alt` with a `zero`/empty element, with the identity and
/// annihilation laws.
pub mod plus;
/// `Selective`: an `Applicative` with `select`, which can branch on a
/// condition while remaining inside the effect.
pub mod selective;
/// `Semigroup`: an associative `combine`, with wrapping integer and
/// (approximately lawful) floating-point instances.
pub mod semigroup;
/// `Traversable`: a `Functor` + `Foldable` that can be `traverse`d with
/// an effect.
pub mod traversable;

pub use adjunction::Adjunction;
#[cfg(any(feature = "std", feature = "alloc"))]
pub use adjunction::ContAdj;
#[cfg(any(feature = "std", feature = "alloc"))]
pub use adjunction::ContF;
#[cfg(any(feature = "std", feature = "alloc"))]
pub use adjunction::ContravariantAdjunction;
#[cfg(any(feature = "std", feature = "alloc"))]
pub use adjunction::CurryAdj;
pub use adjunction::IdentityAdj;
pub use adjunction::ProfunctorAdjunction;
pub use adjunction::ProfunctorFunctor;
pub use adjunction::ProfunctorIdentityAdj;
pub use adjunction::ProfunctorIdentityF;
pub use alt::Alt;
pub use alternative::Alternative;
pub use applicative::Applicative;
pub use apply::Apply;
pub use bifunctor::Bifunctor;
pub use chain::Chain;
pub use coend::Coend;
pub use comonad::Comonad;
pub use comonad_env::ComonadEnv;
#[cfg(any(feature = "std", feature = "alloc"))]
pub use comonad_store::ComonadStore;
#[cfg(any(feature = "std", feature = "alloc"))]
pub use comonad_traced::ComonadTraced;
pub use compose::ComposeF;
#[cfg(any(feature = "std", feature = "alloc"))]
pub use conclude::Conclude;
#[cfg(any(feature = "std", feature = "alloc"))]
pub use contravariant::{Contravariant, PredicateF};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use decide::Decide;
pub use dinatural::DinaturalTransformation;
#[cfg(any(feature = "std", feature = "alloc"))]
pub use divide::Divide;
#[cfg(any(feature = "std", feature = "alloc"))]
pub use divisible::Divisible;
pub use end::End;
pub use extend::Extend;
pub use foldable::Foldable;
pub use functor::Functor;
pub use functor_filter::FunctorFilter;
pub use hkt::{HKT, HKT2};
pub use invariant::Invariant;
pub use monad::Monad;
pub use monoid::Monoid;
pub use natural::NaturalTransformation;
pub use newtype::{First, Last, Max, Min, Product, Sum};
pub use plus::Plus;
pub use selective::Selective;
pub use semigroup::Semigroup;
pub use traversable::Traversable;
