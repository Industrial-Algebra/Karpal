// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg_attr(not(feature = "std"), no_std)]

//! # karpal-free
//!
//! The free constructions of [Karpal]: `Coyoneda`/`Yoneda` map fusion, the
//! Kan extensions `Lan`/`Ran`/`Density`/`Codensity`, the free monads `Free`
//! and `Freer`, the free applicative and alternative (`FreeAp`, `FreeAlt`),
//! `Cofree`, and Day convolution. A computation is built as data and
//! interpreted later.
//!
//! # Features
//!
//! - `std` (default): enables `alloc` and standard library support.
//! - `alloc`: enables the allocating constructions (the crate stores
//!   `Box<dyn Fn>`, `Box<dyn Trait>`, and `Rc`).
//!
//! Every module requires `std` or `alloc`; **with neither feature the crate
//! exports nothing** — all twelve modules and every re-export are gated on
//! `any(feature = "std", feature = "alloc")`.
//!
//! # What's here and what isn't
//!
//! - **[`Codensity`] is the pure-and-bind fragment, not `Ran F F`.** No
//!   constructor introduces an `F` effect, so every lowering is
//!   `F::pure(a)`; `Codensity<OptionF, A>` cannot represent `None`.
//! - **[`Cofree`] is strict and finite.** `tail` is an eagerly built
//!   `Box<F::Of<Cofree<F, A>>>`, so `unfold` needs a terminating seed; it
//!   cannot produce an infinite stream.
//!
//! Both are design boundaries, not documentation gaps: each type's own doc
//! says what the stronger thing would require and why it is not there.
//!
//! # Examples
//!
//! ```
//! # #[cfg(any(feature = "std", feature = "alloc"))]
//! # fn main() {
//! use karpal_free::{Coyoneda, Yoneda};
//! use karpal_core::hkt::OptionF;
//!
//! // Coyoneda: `fmap` with no `Functor` bound on `F`.
//! let co = Coyoneda::<OptionF, _, _>::lift(Some(1))
//!     .fmap(|x| x + 1)
//!     .fmap(|x| x * 10);
//! assert_eq!(co.lower(), Some(20));
//!
//! // Yoneda: the same fusion, with `F: Functor` required by `lift`.
//! let yo = Yoneda::<OptionF, i32, i32>::lift(Some(1))
//!     .fmap(|x| x + 1)
//!     .fmap(|x| x * 10);
//! assert_eq!(yo.lower(), Some(20));
//! # }
//! # #[cfg(not(any(feature = "std", feature = "alloc")))]
//! # fn main() {}
//! ```
//!
//! ```
//! # #[cfg(any(feature = "std", feature = "alloc"))]
//! # fn main() {
//! use karpal_free::Free;
//! use karpal_core::hkt::OptionF;
//!
//! // A pure computation.
//! let pure: Free<OptionF, i32> = Free::pure(42);
//! assert!(matches!(pure, Free::Pure(42)));
//!
//! // One layer of effect: `lift_f` is the ergonomic route to `Free::Roll`,
//! // wrapping an `F` of continuations.
//! let rolled: Free<OptionF, Free<OptionF, i32>> = Free::lift_f(Some(Free::pure(42)));
//! assert!(matches!(rolled, Free::Roll(_)));
//! # }
//! # #[cfg(not(any(feature = "std", feature = "alloc")))]
//! # fn main() {}
//! ```
//!
//! [Karpal]: https://github.com/Industrial-Algebra/Karpal

#[cfg(all(not(feature = "std"), feature = "alloc"))]
extern crate alloc;

/// [`Codensity`]: the CPS shape of a computation over `F` — `pure`, `fmap`,
/// `chain`, and a lowering into `F`'s own monad. It cannot introduce an `F`
/// effect.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod codensity;
/// [`Cofree`]: the dual of the free monad — a value at every node of an
/// `F`-branching structure. Strict, and therefore finite.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod cofree;
/// [`Coyoneda`]: the free functor — `fmap` with no `Functor` bound on `F`,
/// applied once by `lower`.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod coyoneda;
/// [`Day`]: Day convolution of two functors — `(F B, G C, B → C → A)`,
/// interpreted through two natural transformations.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod day;
/// [`Density`]: the CPS dual of `Codensity` — `∃S. (W S → A, W S)`, with
/// `extract`/`fmap`/`duplicate`/`extend` needing no bounds on `W`.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod density;
/// [`Free`]: the free monad — `Pure(A) | Roll(F<Free<F, A>>)`, interpreted by
/// `fold_map` through a natural transformation.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod free;
/// [`FreeAlt`]: the free `Alternative` — a choice among zero or more `FreeAp`
/// computations.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod free_alt;
/// [`FreeAp`]: the free applicative — effects that do not depend on earlier
/// results, so they can be analysed (and counted) before interpretation.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod free_ap;
/// [`Freer`]: the free monad without the `Functor` requirement — effect steps
/// with an erased intermediate type.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod freer;
/// [`Lan`]: the left Kan extension — `∃B. (G B → A, H B)`, with the
/// intermediate type visible in the signature.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod lan;
/// [`Ran`]: the right Kan extension as a *trait* — `∀R. (A → G R) → H R`, since
/// the quantifier needs a generic method that cannot be object-safe.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod ran;
/// [`Yoneda`]: the Yoneda lemma as a data type — chained `fmap`s fuse into a
/// single `F` traversal.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod yoneda;

#[cfg(any(feature = "std", feature = "alloc"))]
pub use codensity::{Codensity, CodensityF};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use cofree::{Cofree, CofreeF};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use coyoneda::{Coyoneda, CoyonedaF};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use day::{Day, DayF};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use density::{Density, DensityF};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use free::{Free, FreeF};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use free_alt::{FreeAlt, FreeAltF};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use free_ap::{FreeAp, FreeApF};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use freer::{Freer, FreerF};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use lan::{Lan, LanF};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use ran::{Ran, RanMapped};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use yoneda::{Yoneda, YonedaF};
