// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Recursion schemes for the Industrial Algebra ecosystem.
//!
//! Provides fixed-point types (`Fix`, `Mu`, `Nu`) and the standard
//! family of recursion schemes: `cata`, `ana`, `hylo`, `para`,
//! `apo`, `histo`, `futu`, `zygo`, and `chrono` (available when the
//! `std` or `alloc` feature is enabled).
//!
//! # Example
//!
//! ```
//! # #[cfg(any(feature = "std", feature = "alloc"))]
//! # {
//! use karpal_core::hkt::OptionF;
//! use karpal_recursion::{ana, cata};
//!
//! // Unfold 5 into Peano natural number Fix<OptionF>, then fold back to u32.
//! let five = ana::<OptionF, u32>(|n| if n == 0 { None } else { Some(n - 1) }, 5);
//! let count = cata::<OptionF, u32>(|layer| match layer {
//!     None => 0,
//!     Some(n) => n + 1,
//! }, five);
//! assert_eq!(count, 5);
//! # }
//! ```

#![cfg_attr(not(feature = "std"), no_std)]
#![allow(clippy::type_complexity)]

#[cfg(all(not(feature = "std"), feature = "alloc"))]
extern crate alloc;

/// Algebra and coalgebra type aliases for recursion schemes.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod algebra;
/// Binary sum type (`Left` / `Right`) used by apomorphism and related schemes.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod either;
/// Least fixed point [`Fix`] (and alias [`Mu`]) of a functor `F`.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod fix;
/// Greatest fixed point [`Nu`] for corecursive observation.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod nu;
/// Recursion schemes: `cata`, `ana`, `hylo`, `para`, `apo`, `histo`, `futu`, `zygo`, `chrono`.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod schemes;

#[cfg(any(feature = "std", feature = "alloc"))]
pub use either::Either;
#[cfg(any(feature = "std", feature = "alloc"))]
pub use fix::{Fix, FixF, Mu};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use nu::Nu;
#[cfg(any(feature = "std", feature = "alloc"))]
pub use schemes::{ana, apo, cata, chrono, futu, histo, hylo, para, zygo};
