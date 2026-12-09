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

#[cfg(test)]
mod test_support {
    //! Shared proptest strategies. `any::<T>()` samples uniformly, so a
    //! full-width integer strategy meets `MIN`/`MAX` in well under 1% of
    //! runs (unit 1 measured ~0.4% for `i16`). `corner_or_any` injects
    //! corners with probability 1/2 per draw — **probabilistically**: a
    //! three-variable property sees a specific corner triple in ~5% of
    //! 256-case runs. It raises the odds; it does not guarantee them.
    //! The *guarantee* comes from `corner_triples!`, which enumerates the
    //! full 7³ corner Cartesian product exhaustively (343 cases, cheap,
    //! deterministic). Every law property in this crate pairs a
    //! `corner_or_any` proptest (breadth) with an exhaustive corner check
    //! (certainty at the corners). A mutation wrong only at a corner
    //! fails the exhaustive check on every run.
    use proptest::prelude::*;

    /// The corners of an integer type, in the order a law is most likely
    /// to break: the two extremes, their neighbours, and the identities.
    ///
    /// Yields a `&'static [T]` rather than a `Vec<T>`: this crate is
    /// `no_std` in two of its three gate configurations, so the corner
    /// list must not allocate.
    macro_rules! int_corners {
        ($t:ty) => {{
            const CORNERS: &[$t] = &[<$t>::MIN, <$t>::MIN + 1, -1, 0, 1, <$t>::MAX - 1, <$t>::MAX];
            CORNERS
        }};
    }

    pub(crate) use int_corners;

    /// Enumerate every triple from the 7-element corner list of `$t`
    /// (343 combinations) and run `$body` on each. Deterministic: this,
    /// not the `corner_or_any` proptests, is what guarantees a corner-
    /// only mutation fails on every run.
    macro_rules! corner_triples {
        ($t:ty, $a:ident, $b:ident, $c:ident, $body:expr) => {
            for &$a in int_corners!($t) {
                for &$b in int_corners!($t) {
                    for &$c in int_corners!($t) {
                        $body
                    }
                }
            }
        };
    }
    pub(crate) use corner_triples;

    /// Same for pairs (49 combinations).
    macro_rules! corner_pairs {
        ($t:ty, $a:ident, $b:ident, $body:expr) => {
            for &$a in int_corners!($t) {
                for &$b in int_corners!($t) {
                    $body
                }
            }
        };
    }
    pub(crate) use corner_pairs;

    pub fn corner_or_any_i16() -> impl Strategy<Value = i16> {
        // 50% of draws come from the corner list, 50% uniform.
        prop_oneof![prop::sample::select(int_corners!(i16)), any::<i16>(),]
    }

    macro_rules! corner_or_any {
        ($($name:ident : $t:ty),* $(,)?) => {
            $(
                #[allow(dead_code)] // one strategy per type; only i16 is drawn so far
                pub fn $name() -> impl Strategy<Value = $t> {
                    // 50% of draws come from the corner list, 50% uniform.
                    prop_oneof![prop::sample::select(int_corners!($t)), any::<$t>(),]
                }
            )*
        };
    }

    corner_or_any!(corner_or_any_i8: i8, corner_or_any_i32: i32, corner_or_any_i64: i64, corner_or_any_i128: i128,);
}
