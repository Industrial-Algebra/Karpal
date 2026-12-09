// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg_attr(not(feature = "std"), no_std)]

//! # karpal-profunctor
//!
//! The profunctor layer of [Karpal], a refinement of `Bifunctor`:
//! [`Profunctor`] is contravariant in its first argument and covariant in
//! its second, and the hierarchy adds structure on the *focus* —
//! [`Strong`] for a product focus, [`Choice`] for a sum focus, and
//! [`Traversing`] for zero or more foci (`Traversing: Strong + Choice`).
//! These are the classical ingredients of profunctor optics: lenses,
//! prisms, and traversals.
//!
//! # Instance inventory
//!
//! The crate ships three `Profunctor` instances, and what each is *for*
//! differs as much as its representation:
//!
//! - [`FnP`] — the **function arrow**, `P<A, B> = Box<dyn Fn(A) -> B>`.
//!   The read-write instance: it can both consume a focus and produce a
//!   replacement, so it is the instance that performs an update.
//! - [`ForgetF<R>`] — **read-only summarizing**, `P<A, B> = Box<dyn Fn(A) -> R>`
//!   for a [`Monoid`](karpal_core::Monoid) `R`. The output type `B` is
//!   phantom, so it can only *read* foci and combine what it reads.
//! - [`TaggedF`] — **write-only construction**, `P<A, B> = B`. The input
//!   type `A` is phantom, so it can only *build* a value, never inspect one.
//!   It is [`Choice`] but deliberately **not** [`Strong`], which is what
//!   keeps `Tagged`-based optics (reviews) construction-only.
//!
//! # Laws
//!
//! Each trait documents its own `# Laws` section on the trait itself; the
//! instances are witnessed by property tests in each module's `law_tests`,
//! with the `Profunctor` laws exercised in [`fn_profunctor`] and
//! [`forget`].
//!
//! # Features
//!
//! - `std` (default): enables `std` and, through it, `alloc`.
//! - `alloc`: enables the allocating instances (`FnP`, `ForgetF`, and
//!   therefore `Traversing`) without `std`.
//! - With **neither** feature the crate is `no_std` with no allocator and
//!   only [`TaggedF`] is usable — it allocates nothing, since `P<A, B> = B`.
//!   [`FnP`] and [`ForgetF`] require `alloc` because their `P` is a
//!   `Box<dyn Fn>`, and the modules that define them are gated accordingly.
//!
//! [Karpal]: https://github.com/Industrial-Algebra/Karpal

#[cfg(feature = "alloc")]
extern crate alloc;

/// [`Choice`]: profunctors that act on a sum focus (the prism ingredient).
pub mod choice;
/// [`FnP`]: the function arrow, the canonical read-write `Profunctor`.
#[cfg(feature = "alloc")]
pub mod fn_profunctor;
/// [`ForgetF`]: a read-only profunctor that forgets the output and
/// summarizes the inputs into a `Monoid`.
#[cfg(feature = "alloc")]
pub mod forget;
/// [`Profunctor`]: a bifunctor contravariant in its first argument.
pub mod profunctor;
/// [`Strong`]: profunctors that act on a product focus (the lens
/// ingredient).
pub mod strong;
/// [`TaggedF`]: a write-only profunctor whose `P<A, B> = B`, supporting
/// construction but not inspection.
pub mod tagged;
/// [`Traversing`]: profunctors that act on zero or more foci.
#[cfg(feature = "alloc")]
pub mod traversing;

pub use choice::Choice;
#[cfg(feature = "alloc")]
pub use fn_profunctor::FnP;
#[cfg(feature = "alloc")]
pub use forget::ForgetF;
pub use profunctor::{HKT2, Profunctor};
pub use strong::Strong;
pub use tagged::TaggedF;
#[cfg(feature = "alloc")]
pub use traversing::Traversing;
