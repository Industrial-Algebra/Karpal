// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Arrows, Kleisli arrows, Cokleisli arrows, and categorical composition for Karpal.
//!
//! This crate provides the Arrow typeclass hierarchy:
//! - [`Semigroupoid`] and [`Category`] for general morphism composition
//! - [`Arrow`], [`ArrowChoice`], [`ArrowApply`], [`ArrowLoop`], [`ArrowZero`], and [`ArrowPlus`]
//! - Concrete instances (under `std` or `alloc`): [`FnA`], [`KleisliF`], and [`CokleisliF`]

#![cfg_attr(not(feature = "std"), no_std)]

#[cfg(all(not(feature = "std"), feature = "alloc"))]
extern crate alloc;

/// Core [`Arrow`] trait for lifting functions and routing product pairs.
pub mod arrow;
/// [`ArrowApply`] trait for first-class arrow application.
pub mod arrow_apply;
/// [`ArrowChoice`] trait for routing sum (`Result`) types.
pub mod arrow_choice;
/// [`ArrowLoop`] trait for single-pass seeded feedback.
pub mod arrow_loop;
/// [`ArrowPlus`] trait for combining arrows with an `Alt`-like monoid operation.
pub mod arrow_plus;
/// [`ArrowZero`] trait for the identity element of [`ArrowPlus`].
pub mod arrow_zero;
/// [`Category`] trait extending [`Semigroupoid`] with identity morphisms.
pub mod category;
/// [`Semigroupoid`] trait for associative morphism composition.
pub mod semigroupoid;

/// [`CokleisliF`] arrows (`W<A> -> B`) for comonads `W`.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod cokleisli;
/// [`FnA`] function arrow (`Rc<dyn Fn(A) -> B>`) and [`loop_fixpoint`].
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod fn_arrow;
/// [`KleisliF`] arrows (`A -> M<B>`) for monads `M`.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod kleisli;

pub use arrow::Arrow;
pub use arrow_apply::ArrowApply;
pub use arrow_choice::ArrowChoice;
pub use arrow_loop::ArrowLoop;
pub use arrow_plus::ArrowPlus;
pub use arrow_zero::ArrowZero;
pub use category::Category;
pub use semigroupoid::Semigroupoid;

#[cfg(any(feature = "std", feature = "alloc"))]
pub use cokleisli::CokleisliF;
#[cfg(any(feature = "std", feature = "alloc"))]
pub use fn_arrow::FnA;
#[cfg(any(feature = "std", feature = "alloc"))]
pub use fn_arrow::loop_fixpoint;
#[cfg(any(feature = "std", feature = "alloc"))]
pub use kleisli::KleisliF;
