// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use core::marker::PhantomData;

use karpal_algebra::{AbelianGroup, BoundedLattice, Field, Group, Lattice, Ring, Semiring};
use karpal_core::{Monoid, Semigroup};

use crate::property::*;

/// A value of type `T` accompanied by a type-level marker that property `P`
/// is asserted for `T`.
///
/// Three kinds of evidence can put a `P` here, and they are named apart:
///
/// - **Assumed** — [`Proven::assume_semigroup`] and the other `assume_*`
///   constructors trust that `T`'s operational trait implementation satisfies
///   the laws. A trait impl supplies *operations*, not a proof: `f64: Field`
///   is approximate IEEE-754 arithmetic. Use these for their name, not as a
///   checked result.
/// - **Checked at runtime** — `karpal_proof::law_check` (with the `std` or
///   `alloc` feature) runs a law on sampled values and returns
///   `Result<(), LawViolation>`; it does not produce a `Proven`, because
///   finitely many samples do not establish a law.
/// - **Discharged externally** — `karpal-verify` bridges to SMT/Lean and
///   records a certificate; import the result with [`Proven::axiom`], which
///   is `unsafe` because the compiler cannot check the prover's output.
///
/// Only binary operations (`Semigroup::combine`, `Lattice::meet`/`join`) are
/// forwarded to `Proven<P, T>`: they preserve an existing witness. Nullary
/// constructors (`empty`, `zero`, `top`, …) are deliberately not, since they
/// would mint a witness for an arbitrary `P` from nothing.
pub struct Proven<P, T> {
    value: T,
    _property: PhantomData<P>,
}

// Manual trait impls: P is phantom, so bounds should only apply to T.

impl<P, T: core::fmt::Debug> core::fmt::Debug for Proven<P, T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Proven")
            .field("value", &self.value)
            .finish()
    }
}

impl<P, T: Clone> Clone for Proven<P, T> {
    fn clone(&self) -> Self {
        Proven {
            value: self.value.clone(),
            _property: PhantomData,
        }
    }
}

impl<P, T: Copy> Copy for Proven<P, T> {}

impl<P, T: PartialEq> PartialEq for Proven<P, T> {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl<P, T: Eq> Eq for Proven<P, T> {}

impl<P, T: PartialOrd> PartialOrd for Proven<P, T> {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        self.value.partial_cmp(&other.value)
    }
}

impl<P, T: Ord> Ord for Proven<P, T> {
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        self.value.cmp(&other.value)
    }
}

impl<P, T: core::hash::Hash> core::hash::Hash for Proven<P, T> {
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        self.value.hash(state);
    }
}

impl<P, T> Proven<P, T> {
    /// Create a witness without checking.
    ///
    /// # Safety
    ///
    /// Caller asserts that property `P` genuinely holds for type `T`.
    pub unsafe fn axiom(value: T) -> Self {
        Proven {
            value,
            _property: PhantomData,
        }
    }

    /// Access the inner value by reference.
    pub fn value(&self) -> &T {
        &self.value
    }

    /// Unwrap the witness, discarding the proof.
    pub fn into_inner(self) -> T {
        self.value
    }

    /// If property `P` implies property `Q`, derive a new witness.
    pub fn derive<Q>(self) -> Proven<Q, T>
    where
        P: Implies<Q>,
    {
        Proven {
            value: self.value,
            _property: PhantomData,
        }
    }

    /// Combine two independent proofs into a conjunction.
    pub fn and<Q>(self, _other: Proven<Q, T>) -> Proven<And<P, Q>, T> {
        Proven {
            value: self.value,
            _property: PhantomData,
        }
    }
}

impl<P, Q, T> Proven<And<P, Q>, T> {
    /// Extract the second component from a conjunction proof.
    ///
    /// (The first component is available via `.derive()` since
    /// `And<P, Q>: Implies<P>`.)
    pub fn derive_second(self) -> Proven<Q, T> {
        Proven {
            value: self.value,
            _property: PhantomData,
        }
    }
}

// ---------------------------------------------------------------------------
// Unchecked operational-trait constructors
// ---------------------------------------------------------------------------
//
// Rust trait implementations provide operations, not proofs that the
// algebraic laws hold (for example, `f64: Field` is approximate IEEE-754
// arithmetic, not an exact field). These constructors therefore make the
// trust boundary explicit in their names (`assume_*`). For runtime-checked
// witnesses, use `crate::law_check`; for external prover discharge, use
// `karpal-verify`.

impl<T: Semigroup> Proven<IsAssociative, T> {
    /// Assume associativity from a `Semigroup` implementation without checking laws.
    pub fn assume_semigroup(value: T) -> Self {
        Proven {
            value,
            _property: PhantomData,
        }
    }
}

impl<T: Monoid> Proven<IsMonoid, T> {
    /// Assume monoid laws from a `Monoid` implementation without checking laws.
    pub fn assume_monoid(value: T) -> Self {
        Proven {
            value,
            _property: PhantomData,
        }
    }
}

impl<T: Group> Proven<IsGroup, T> {
    /// Assume group laws from a `Group` implementation without checking laws.
    pub fn assume_group(value: T) -> Self {
        Proven {
            value,
            _property: PhantomData,
        }
    }
}

impl<T: AbelianGroup> Proven<IsAbelianGroup, T> {
    /// Assume abelian group laws from an `AbelianGroup` implementation without checking laws.
    pub fn assume_abelian(value: T) -> Self {
        Proven {
            value,
            _property: PhantomData,
        }
    }
}

impl<T: Semiring> Proven<IsSemiring, T> {
    /// Assume semiring laws from a `Semiring` implementation without checking laws.
    pub fn assume_semiring(value: T) -> Self {
        Proven {
            value,
            _property: PhantomData,
        }
    }
}

impl<T: Ring> Proven<IsRing, T> {
    /// Assume ring laws from a `Ring` implementation without checking laws.
    pub fn assume_ring(value: T) -> Self {
        Proven {
            value,
            _property: PhantomData,
        }
    }
}

impl<T: Field> Proven<IsField, T> {
    /// Assume field laws from a `Field` implementation without checking laws.
    ///
    /// Note that IEEE-754 floating-point types (`f32`, `f64`) only satisfy
    /// field laws approximately; do not use this to certify exact field laws
    /// for floats.
    pub fn assume_field(value: T) -> Self {
        Proven {
            value,
            _property: PhantomData,
        }
    }
}

impl<T: Lattice> Proven<IsLattice, T> {
    /// Assume lattice laws from a `Lattice` implementation without checking laws.
    pub fn assume_lattice(value: T) -> Self {
        Proven {
            value,
            _property: PhantomData,
        }
    }
}

impl<T: BoundedLattice> Proven<IsBoundedLattice, T> {
    /// Assume bounded lattice laws from a `BoundedLattice` implementation without checking laws.
    pub fn assume_bounded_lattice(value: T) -> Self {
        Proven {
            value,
            _property: PhantomData,
        }
    }
}

// ---------------------------------------------------------------------------
// Trait forwarding: binary operations that preserve existing witnesses
// ---------------------------------------------------------------------------
//
// Nullary identity constructors (`Monoid::empty`, `Semiring::zero`/`one`,
// `BoundedLattice::top`/`bottom`) are intentionally NOT forwarded for
// arbitrary `P`, because a nullary constructor would mint `Proven<P, T>`
// without any input witness.

impl<P, T: Semigroup> Semigroup for Proven<P, T> {
    fn combine(self, other: Self) -> Self {
        Proven {
            value: self.value.combine(other.value),
            _property: PhantomData,
        }
    }
}

impl<P, T: Lattice> Lattice for Proven<P, T> {
    fn meet(self, other: Self) -> Self {
        Proven {
            value: self.value.meet(other.value),
            _property: PhantomData,
        }
    }

    fn join(self, other: Self) -> Self {
        Proven {
            value: self.value.join(other.value),
            _property: PhantomData,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assume_semigroup_and_access() {
        let p = Proven::<IsAssociative, i32>::assume_semigroup(42);
        assert_eq!(*p.value(), 42);
        assert_eq!(p.into_inner(), 42);
    }

    #[test]
    fn assume_monoid() {
        let p = Proven::<IsMonoid, i32>::assume_monoid(10);
        assert_eq!(*p.value(), 10);
    }

    #[test]
    fn assume_group() {
        let p = Proven::<IsGroup, i32>::assume_group(-5);
        assert_eq!(*p.value(), -5);
    }

    #[test]
    fn assume_abelian() {
        let p = Proven::<IsAbelianGroup, i32>::assume_abelian(7);
        assert_eq!(*p.value(), 7);
    }

    #[test]
    fn derive_weaker_property() {
        let group_proof = Proven::<IsGroup, i32>::assume_group(3);
        let monoid_proof: Proven<IsMonoid, i32> = group_proof.derive();
        assert_eq!(*monoid_proof.value(), 3);

        let assoc_proof: Proven<IsAssociative, i32> = monoid_proof.derive();
        assert_eq!(*assoc_proof.value(), 3);
    }

    #[test]
    fn derive_abelian_chain() {
        let abelian = Proven::<IsAbelianGroup, i32>::assume_abelian(5);
        let _commutative: Proven<IsCommutative, i32> = abelian.derive();
    }

    #[test]
    fn and_conjunction() {
        let assoc = Proven::<IsAssociative, i32>::assume_semigroup(1);
        // Safety: i32 addition is commutative (verified by proptest elsewhere)
        let comm: Proven<IsCommutative, i32> = unsafe { Proven::axiom(1) };
        let both = assoc.and(comm);
        let _: Proven<IsAssociative, i32> = both.derive();
    }

    #[test]
    fn semigroup_forwarding() {
        let a = Proven::<IsAssociative, i32>::assume_semigroup(3);
        let b = Proven::<IsAssociative, i32>::assume_semigroup(4);
        let c = a.combine(b);
        assert_eq!(*c.value(), 7);
    }

    #[test]
    fn lattice_forwarding() {
        let a = Proven::<IsLattice, bool>::assume_lattice(true);
        let b = Proven::<IsLattice, bool>::assume_lattice(false);
        assert!(!*a.meet(b).value());
    }

    #[test]
    fn unsafe_axiom() {
        let p: Proven<IsCommutative, i32> = unsafe { Proven::axiom(42) };
        assert_eq!(*p.value(), 42);
    }

    #[test]
    fn assume_semiring() {
        let p = Proven::<IsSemiring, i32>::assume_semiring(10);
        assert_eq!(*p.value(), 10);
    }

    #[test]
    fn assume_ring() {
        let p = Proven::<IsRing, i32>::assume_ring(10);
        assert_eq!(*p.value(), 10);
    }

    #[test]
    fn assume_field() {
        let p = Proven::<IsField, f64>::assume_field(2.5);
        assert!((p.value() - 2.5).abs() < 1e-10);
    }

    #[test]
    fn assume_lattice() {
        let p = Proven::<IsLattice, bool>::assume_lattice(true);
        assert!(*p.value());
    }

    #[test]
    fn assume_bounded_lattice() {
        let p = Proven::<IsBoundedLattice, bool>::assume_bounded_lattice(false);
        assert!(!*p.value());
    }

    #[test]
    fn derive_second_from_and() {
        let assoc = Proven::<IsAssociative, i32>::assume_semigroup(10);
        let comm: Proven<IsCommutative, i32> = unsafe { Proven::axiom(10) };
        let both = assoc.and(comm);
        let extracted: Proven<IsCommutative, i32> = both.derive_second();
        assert_eq!(*extracted.value(), 10);
    }

    #[test]
    fn proven_preserves_equality() {
        let a = Proven::<IsMonoid, i32>::assume_monoid(5);
        let b = Proven::<IsMonoid, i32>::assume_monoid(5);
        let c = Proven::<IsMonoid, i32>::assume_monoid(6);
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn proven_preserves_ordering() {
        let a = Proven::<IsMonoid, i32>::assume_monoid(3);
        let b = Proven::<IsMonoid, i32>::assume_monoid(5);
        assert!(a < b);
    }
}

#[cfg(all(test, any(feature = "std", feature = "alloc")))]
mod law_tests {
    use super::*;
    use crate::law_check;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn proven_semigroup_associativity(a in -100i16..100i16, b in -100i16..100i16, c in -100i16..100i16) {
            let pa = Proven::<IsAssociative, i16>::assume_semigroup(a);
            let pb = Proven::<IsAssociative, i16>::assume_semigroup(b);
            let pc = Proven::<IsAssociative, i16>::assume_semigroup(c);
            let left = pa.combine(pb).combine(pc);
            let pa2 = Proven::<IsAssociative, i16>::assume_semigroup(a);
            let pb2 = Proven::<IsAssociative, i16>::assume_semigroup(b);
            let pc2 = Proven::<IsAssociative, i16>::assume_semigroup(c);
            let right = pa2.combine(pb2.combine(pc2));
            prop_assert_eq!(left, right);
        }

        #[test]
        fn law_check_semigroup_via_trait(a in -100i16..100i16, b in -100i16..100i16, c in -100i16..100i16) {
            law_check::check_associativity(
                a, b, c,
                |x, y| x.wrapping_add(y),
            ).unwrap();
        }

        #[test]
        fn law_check_commutativity_i16(a in -100i16..100i16, b in -100i16..100i16) {
            law_check::check_commutativity(
                a, b,
                |x, y| x.wrapping_add(y),
            ).unwrap();
        }

        #[test]
        fn law_check_inverse_i16(a in -100i16..100i16) {
            law_check::check_left_inverse(a, 0i16, |x, y| x.wrapping_add(y), |x| x.wrapping_neg()).unwrap();
            law_check::check_right_inverse(a, 0i16, |x, y| x.wrapping_add(y), |x| x.wrapping_neg()).unwrap();
        }

        #[test]
        fn law_check_distributivity_i16(a in -50i16..50i16, b in -50i16..50i16, c in -50i16..50i16) {
            law_check::check_left_distributivity(
                a, b, c,
                |x, y| x.wrapping_add(y),
                |x, y| x.wrapping_mul(y),
            ).unwrap();
        }
    }
}
