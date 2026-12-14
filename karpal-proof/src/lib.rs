// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Algebraic law witnesses, type-level rewrites, and refinement types for
//! the Industrial Algebra ecosystem.
//!
//! - `property`: algebraic property markers and `Implies` hierarchy.
//! - `proven`: `Proven<P, T>` zero-cost witnesses carrying type-level evidence.
//! - `rewrite`: `Rewrite<Lhs, Rhs, Via>` equational reasoning steps.
//! - `refinement`: `NonEmpty<T>` and `Positive<T>` refinement types (`std`/`alloc`).
//! - `law_check`: runtime algebraic law verification (`std`/`alloc`).

#![cfg_attr(not(feature = "std"), no_std)]

#[cfg(all(not(feature = "std"), feature = "alloc"))]
extern crate alloc;

/// Algebraic property markers (`IsAssociative`, `IsMonoid`, `IsField`, …)
/// and the `Implies` implication relation.
pub mod property;
/// `Proven<P, T>` zero-cost value wrappers carrying type-level property witnesses.
pub mod proven;
/// `Rewrite<Lhs, Rhs, Via>` equational rewrite witnesses and justification rules.
pub mod rewrite;

/// Refinement types (`NonEmpty<T>`, `Positive<T>`) enforcing invariants at construction.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod refinement;

/// Sampled runtime algebraic law validators returning `Result<(), LawViolation>` (not `Proven` witness constructors).
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod law_check;

/// Internal re-exports used by `karpal-proof-derive` macro expansions so
/// consumers only need to depend on `karpal-proof` (plus `proptest`).
#[doc(hidden)]
pub mod __private {
    pub use karpal_algebra;
    pub use karpal_core;
}

pub use property::*;
pub use proven::Proven;
pub use rewrite::{Justifies, Rewrite};

#[cfg(any(feature = "std", feature = "alloc"))]
pub use refinement::{NonEmpty, Positive};

/// Re-export derive macros when the `derive` feature is enabled.
#[cfg(feature = "derive")]
pub use karpal_proof_derive::{
    VerifyCommutative, VerifyGroup, VerifyLattice, VerifyMonoid, VerifyRing, VerifySemigroup,
    VerifySemiring,
};
