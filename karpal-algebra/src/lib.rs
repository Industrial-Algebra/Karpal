// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg_attr(not(feature = "std"), no_std)]

//! # karpal-algebra
//!
//! Abstract algebra for the Industrial Algebra ecosystem: the trait hierarchy
//! the rest of the stack is built on, with `no_std`-first instances for the
//! numeric primitives.
//!
//! The hierarchy has four strands, each a refinement of the one before it:
//!
//! - `Lattice` → `BoundedLattice` → `HeytingAlgebra`: join and meet; then the
//!   bounds `top` and `bottom`; then a relative pseudo-complement (Heyting
//!   implication), which is the right adjoint to meet.
//! - `Semigroup` → `Monoid` → `Group` → `AbelianGroup`: `combine`; then
//!   `empty`; then `invert`; then commutativity as a marker. `Semigroup` and
//!   `Monoid` are defined in `karpal-core` and re-used here — this crate
//!   supplies the inverse structure above them.
//! - `Semiring` → `Ring` → `Field`: two monoids with distributivity; then
//!   additive inverses; then multiplicative inverses.
//! - `Module` over a `Ring`, refined to `VectorSpace` over a `Field`.
//!
//! # Numeric instances
//!
//! Two policies, stated once here and documented per trait:
//!
//! - **Integers wrap.** `Semiring::add`/`mul` are `wrapping_add`/
//!   `wrapping_mul`, and `Ring::negate`/`Group::invert` are `wrapping_neg`, so
//!   the laws hold over the **full** domain, corners included:
//!   `i16::MIN.invert() == i16::MIN`, and `i16::MAX.add(1) == i16::MIN`. The
//!   instances are total; nothing panics on overflow in any build profile.
//! - **Floats are approximate.** `f32`/`f64` use IEEE 754 arithmetic, which
//!   does not satisfy these laws exactly (overflow, `inf`, `NaN`, subnormals,
//!   signed zero). Every float-bearing trait carries the same
//!   `# Floating-point instances` caveat listing the documented exceptions —
//!   see `Semiring`, `Field`, and `Lattice`.
//!
//! # Features
//!
//! - `std` (default): enables `std` in this crate and in `karpal-core`.
//! - `alloc`: enables `karpal-core`'s allocating instances without `std`
//!   (implied by `std` here).
//! - Neither: the crate is `no_std` with no allocator.
//!
//! Every trait and every instance in this crate is available in **all** of
//! these configurations, because none of them allocate.

#[cfg(all(not(feature = "std"), feature = "alloc"))]
extern crate alloc;

/// Commutative groups.
pub mod abelian;
/// Lattices with `top` and `bottom`.
pub mod bounded_lattice;
/// Rings with multiplicative inverses.
pub mod field;
/// Monoids with inverses.
pub mod group;
/// Heyting algebras: bounded lattices with a right-adjoint implication.
pub mod heyting;
/// Join and meet.
pub mod lattice;
/// Abelian groups with a ring action.
pub mod module;
/// Semirings with additive inverses.
pub mod ring;
/// Two monoids with distributivity.
pub mod semiring;
/// Modules over a field.
pub mod vector_space;

pub use abelian::AbelianGroup;
pub use bounded_lattice::BoundedLattice;
pub use field::Field;
pub use group::Group;
pub use heyting::HeytingAlgebra;
pub use lattice::Lattice;
pub use module::Module;
pub use ring::Ring;
pub use semiring::Semiring;
pub use vector_space::VectorSpace;
