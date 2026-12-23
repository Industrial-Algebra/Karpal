// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#[cfg(all(not(feature = "std"), test))]
use alloc::vec;
#[cfg(not(feature = "std"))]
use alloc::{collections::BTreeMap, string::String, vec::Vec};
#[cfg(feature = "std")]
use std::{collections::BTreeMap, string::String, vec::Vec};

use crate::{AlgebraicSignature, Obligation, ObligationError, Origin, Sort, SymbolDeclaration};

/// Named collection of related proof obligations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObligationBundle {
    pub name: String,
    pub origin: Origin,
    obligations: Vec<Obligation>,
}

impl ObligationBundle {
    pub fn new(name: impl Into<String>, origin: Origin) -> Self {
        Self {
            name: name.into(),
            origin,
            obligations: Vec::new(),
        }
    }

    pub fn with(mut self, obligation: Obligation) -> Self {
        self.obligations.push(obligation);
        self
    }

    pub fn push(&mut self, obligation: Obligation) {
        self.obligations.push(obligation);
    }

    pub fn obligations(&self) -> &[Obligation] {
        &self.obligations
    }

    pub fn into_obligations(self) -> Vec<Obligation> {
        self.obligations
    }

    /// Validate every obligation, unique obligation names, and agreement of
    /// same-named uninterpreted symbols in arity and sorts.
    pub fn validate(&self) -> Result<(), ObligationError> {
        let mut obligation_names: BTreeMap<String, ()> = BTreeMap::new();
        let mut opaque_symbols: BTreeMap<String, (usize, Vec<Sort>, Sort)> = BTreeMap::new();
        for obligation in &self.obligations {
            obligation.validate()?;
            if obligation_names
                .insert(obligation.name.clone(), ())
                .is_some()
            {
                return Err(ObligationError::DuplicateDeclaration {
                    name: obligation.name.clone(),
                });
            }
            for symbol in obligation.symbols() {
                if symbol.body.is_none() {
                    let signature = (
                        symbol.arity(),
                        symbol
                            .parameters
                            .iter()
                            .map(|parameter| parameter.sort.clone())
                            .collect::<Vec<_>>(),
                        symbol.result.clone(),
                    );
                    if let Some(previous) = opaque_symbols.get(&symbol.name) {
                        if *previous != signature {
                            return Err(ObligationError::InconsistentSymbol {
                                name: symbol.name.clone(),
                            });
                        }
                    } else {
                        opaque_symbols.insert(symbol.name.clone(), signature);
                    }
                }
            }
        }
        Ok(())
    }

    fn intern_declarations(&self) -> Result<(), ObligationError> {
        let mut symbols: BTreeMap<String, &SymbolDeclaration> = BTreeMap::new();
        for obligation in &self.obligations {
            for symbol in obligation.symbols() {
                if let Some(previous) = symbols.get(&symbol.name) {
                    if *previous != symbol {
                        return Err(ObligationError::InconsistentSymbol {
                            name: symbol.name.clone(),
                        });
                    }
                } else {
                    symbols.insert(symbol.name.clone(), symbol);
                }
            }
        }
        Ok(())
    }

    fn interned(self) -> Result<Self, ObligationError> {
        self.intern_declarations()?;
        Ok(self)
    }

    pub fn semigroup(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        combine: impl Into<String>,
    ) -> Self {
        Self::new(name, origin.clone()).with(Obligation::associativity(
            "associativity",
            origin,
            carrier,
            combine,
        ))
    }

    pub fn semigroup_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
    ) -> Result<Self, ObligationError> {
        Self::new(name, origin.clone())
            .with(Obligation::associativity_in(
                "associativity",
                origin,
                signature,
                "combine",
            )?)
            .interned()
    }

    pub fn monoid(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        combine: impl Into<String>,
        identity: impl Into<String>,
    ) -> Self {
        let combine = combine.into();
        let identity = identity.into();
        Self::new(name, origin.clone())
            .with(Obligation::associativity(
                "associativity",
                origin.clone(),
                carrier.clone(),
                combine.clone(),
            ))
            .with(Obligation::left_identity(
                "left_identity",
                origin.clone(),
                carrier.clone(),
                combine.clone(),
                identity.clone(),
            ))
            .with(Obligation::right_identity(
                "right_identity",
                origin,
                carrier,
                combine,
                identity,
            ))
    }

    pub fn monoid_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
    ) -> Result<Self, ObligationError> {
        Self::new(name, origin.clone())
            .with(Obligation::associativity_in(
                "associativity",
                origin.clone(),
                signature,
                "combine",
            )?)
            .with(Obligation::left_identity_in(
                "left_identity",
                origin.clone(),
                signature,
                "combine",
                "identity",
            )?)
            .with(Obligation::right_identity_in(
                "right_identity",
                origin,
                signature,
                "combine",
                "identity",
            )?)
            .interned()
    }

    pub fn group(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        combine: impl Into<String>,
        identity: impl Into<String>,
        inverse: impl Into<String>,
    ) -> Self {
        let combine = combine.into();
        let identity = identity.into();
        let inverse = inverse.into();
        Self::new(name, origin.clone())
            .with(Obligation::associativity(
                "associativity",
                origin.clone(),
                carrier.clone(),
                combine.clone(),
            ))
            .with(Obligation::left_identity(
                "left_identity",
                origin.clone(),
                carrier.clone(),
                combine.clone(),
                identity.clone(),
            ))
            .with(Obligation::right_identity(
                "right_identity",
                origin.clone(),
                carrier.clone(),
                combine.clone(),
                identity.clone(),
            ))
            .with(Obligation::left_inverse(
                "left_inverse",
                origin.clone(),
                carrier.clone(),
                combine.clone(),
                inverse.clone(),
                identity.clone(),
            ))
            .with(Obligation::right_inverse(
                "right_inverse",
                origin,
                carrier,
                combine,
                inverse,
                identity,
            ))
    }

    pub fn group_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
    ) -> Result<Self, ObligationError> {
        let mut bundle = Self::monoid_in(name, origin.clone(), signature)?;
        bundle.push(Obligation::left_inverse_in(
            "left_inverse",
            origin.clone(),
            signature,
        )?);
        bundle.push(Obligation::right_inverse_in(
            "right_inverse",
            origin,
            signature,
        )?);
        bundle.interned()
    }

    pub fn semiring(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        add: impl Into<String>,
        mul: impl Into<String>,
        zero: impl Into<String>,
        one: impl Into<String>,
    ) -> Self {
        let add = add.into();
        let mul = mul.into();
        let zero = zero.into();
        let one = one.into();
        Self::new(name, origin.clone())
            .with(Obligation::associativity(
                "add_associativity",
                origin.clone(),
                carrier.clone(),
                add.clone(),
            ))
            .with(Obligation::additive_commutativity(
                "add_commutativity",
                origin.clone(),
                carrier.clone(),
                add.clone(),
            ))
            .with(Obligation::left_identity(
                "zero_left_identity",
                origin.clone(),
                carrier.clone(),
                add.clone(),
                zero.clone(),
            ))
            .with(Obligation::right_identity(
                "zero_right_identity",
                origin.clone(),
                carrier.clone(),
                add.clone(),
                zero.clone(),
            ))
            .with(Obligation::associativity(
                "mul_associativity",
                origin.clone(),
                carrier.clone(),
                mul.clone(),
            ))
            .with(Obligation::left_identity(
                "one_left_identity",
                origin.clone(),
                carrier.clone(),
                mul.clone(),
                one.clone(),
            ))
            .with(Obligation::right_identity(
                "one_right_identity",
                origin.clone(),
                carrier.clone(),
                mul.clone(),
                one.clone(),
            ))
            .with(Obligation::left_distributivity(
                "left_distributivity",
                origin.clone(),
                carrier.clone(),
                add.clone(),
                mul.clone(),
            ))
            .with(Obligation::right_distributivity(
                "right_distributivity",
                origin.clone(),
                carrier.clone(),
                add,
                mul.clone(),
            ))
            .with(Obligation::left_annihilator(
                "left_annihilation",
                origin.clone(),
                carrier.clone(),
                mul.clone(),
                zero.clone(),
            ))
            .with(Obligation::right_annihilator(
                "right_annihilation",
                origin,
                carrier,
                mul,
                zero,
            ))
    }

    pub fn semiring_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
    ) -> Result<Self, ObligationError> {
        Self::new(name, origin.clone())
            .with(Obligation::associativity_in(
                "add_associativity",
                origin.clone(),
                signature,
                "add",
            )?)
            .with(Obligation::additive_commutativity_in(
                "add_commutativity",
                origin.clone(),
                signature,
            )?)
            .with(Obligation::left_identity_in(
                "zero_left_identity",
                origin.clone(),
                signature,
                "add",
                "zero",
            )?)
            .with(Obligation::right_identity_in(
                "zero_right_identity",
                origin.clone(),
                signature,
                "add",
                "zero",
            )?)
            .with(Obligation::associativity_in(
                "mul_associativity",
                origin.clone(),
                signature,
                "mul",
            )?)
            .with(Obligation::left_identity_in(
                "one_left_identity",
                origin.clone(),
                signature,
                "mul",
                "one",
            )?)
            .with(Obligation::right_identity_in(
                "one_right_identity",
                origin.clone(),
                signature,
                "mul",
                "one",
            )?)
            .with(Obligation::left_distributivity_in(
                "left_distributivity",
                origin.clone(),
                signature,
            )?)
            .with(Obligation::right_distributivity_in(
                "right_distributivity",
                origin.clone(),
                signature,
            )?)
            .with(Obligation::left_annihilator_in(
                "left_annihilation",
                origin.clone(),
                signature,
            )?)
            .with(Obligation::right_annihilator_in(
                "right_annihilation",
                origin,
                signature,
            )?)
            .interned()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn ring(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        add: impl Into<String>,
        mul: impl Into<String>,
        zero: impl Into<String>,
        one: impl Into<String>,
        neg: impl Into<String>,
    ) -> Self {
        let add = add.into();
        let mul = mul.into();
        let zero = zero.into();
        let one = one.into();
        let neg = neg.into();
        Self::semiring(
            name,
            origin.clone(),
            carrier.clone(),
            add.clone(),
            mul,
            zero.clone(),
            one,
        )
        .with(Obligation::left_inverse(
            "additive_left_inverse",
            origin.clone(),
            carrier.clone(),
            add.clone(),
            neg.clone(),
            zero.clone(),
        ))
        .with(Obligation::right_inverse(
            "additive_right_inverse",
            origin,
            carrier,
            add,
            neg,
            zero,
        ))
    }

    pub fn ring_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
    ) -> Result<Self, ObligationError> {
        let mut bundle = Self::semiring_in(name, origin.clone(), signature)?;
        bundle.push(Obligation::left_inverse(
            "additive_left_inverse",
            origin.clone(),
            signature.carrier.clone(),
            signature.try_binary("add")?,
            signature.try_unary("neg")?,
            signature.try_constant("zero")?,
        ));
        bundle.push(Obligation::right_inverse(
            "additive_right_inverse",
            origin,
            signature.carrier.clone(),
            signature.try_binary("add")?,
            signature.try_unary("neg")?,
            signature.try_constant("zero")?,
        ));
        bundle.interned()
    }

    pub fn lattice(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        meet: impl Into<String>,
        join: impl Into<String>,
    ) -> Self {
        let meet = meet.into();
        let join = join.into();
        Self::new(name, origin.clone())
            .with(Obligation::associativity(
                "meet_associativity",
                origin.clone(),
                carrier.clone(),
                meet.clone(),
            ))
            .with(Obligation::associativity(
                "join_associativity",
                origin.clone(),
                carrier.clone(),
                join.clone(),
            ))
            .with(Obligation::commutativity(
                "meet_commutativity",
                origin.clone(),
                carrier.clone(),
                meet.clone(),
            ))
            .with(Obligation::commutativity(
                "join_commutativity",
                origin.clone(),
                carrier.clone(),
                join.clone(),
            ))
            .with(Obligation::idempotency(
                "meet_idempotency",
                origin.clone(),
                carrier.clone(),
                meet.clone(),
            ))
            .with(Obligation::idempotency(
                "join_idempotency",
                origin.clone(),
                carrier.clone(),
                join.clone(),
            ))
            .with(Obligation::absorption(
                "absorption",
                origin,
                carrier,
                meet,
                join,
            ))
    }

    pub fn lattice_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
    ) -> Result<Self, ObligationError> {
        Self::new(name, origin.clone())
            .with(Obligation::associativity_in(
                "meet_associativity",
                origin.clone(),
                signature,
                "meet",
            )?)
            .with(Obligation::associativity_in(
                "join_associativity",
                origin.clone(),
                signature,
                "join",
            )?)
            .with(Obligation::commutativity_in(
                "meet_commutativity",
                origin.clone(),
                signature,
                "meet",
            )?)
            .with(Obligation::commutativity_in(
                "join_commutativity",
                origin.clone(),
                signature,
                "join",
            )?)
            .with(Obligation::idempotency_in(
                "meet_idempotency",
                origin.clone(),
                signature,
                "meet",
            )?)
            .with(Obligation::idempotency_in(
                "join_idempotency",
                origin.clone(),
                signature,
                "join",
            )?)
            .with(Obligation::absorption_in("absorption", origin, signature)?)
            .interned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Sort;

    #[test]
    fn monoid_bundle_contains_expected_laws() {
        let sig = AlgebraicSignature::monoid(Sort::Int, "combine", "e");
        let bundle =
            ObligationBundle::monoid_in("sum", Origin::new("karpal-core", "Sum<i32>"), &sig)
                .expect("roles should resolve");
        assert_eq!(bundle.obligations().len(), 3);
        assert!(
            bundle
                .obligations()
                .iter()
                .all(|obligation| obligation.validate().is_ok())
        );
    }

    #[test]
    fn semiring_bundle_contains_expected_laws() {
        let sig = AlgebraicSignature::semiring(Sort::Int, "add", "mul", "zero", "one");
        let bundle =
            ObligationBundle::semiring_in("ring", Origin::new("karpal-algebra", "i32"), &sig)
                .expect("roles should resolve");
        assert_eq!(bundle.obligations().len(), 11);
        let names: Vec<&str> = bundle
            .obligations()
            .iter()
            .map(|obligation| obligation.name.as_str())
            .collect();
        assert_eq!(
            names,
            vec![
                "add_associativity",
                "add_commutativity",
                "zero_left_identity",
                "zero_right_identity",
                "mul_associativity",
                "one_left_identity",
                "one_right_identity",
                "left_distributivity",
                "right_distributivity",
                "left_annihilation",
                "right_annihilation",
            ]
        );
        assert!(
            bundle
                .obligations()
                .iter()
                .all(|obligation| obligation.validate().is_ok())
        );
    }

    #[test]
    fn ring_bundle_contains_additive_inverse_laws() {
        let sig = AlgebraicSignature::ring(Sort::Int, "add", "mul", "zero", "one", "neg");
        let bundle = ObligationBundle::ring_in("ring", Origin::new("karpal-algebra", "i32"), &sig)
            .expect("roles should resolve");
        assert_eq!(bundle.obligations().len(), 13);
        assert!(
            bundle
                .obligations()
                .iter()
                .any(|obligation| obligation.name == "additive_left_inverse")
        );
        assert!(
            bundle
                .obligations()
                .iter()
                .any(|obligation| obligation.name == "additive_right_inverse")
        );
        assert!(
            bundle
                .obligations()
                .iter()
                .all(|obligation| obligation.validate().is_ok())
        );
    }

    #[test]
    fn group_and_lattice_bundles_validate() {
        let group_sig = AlgebraicSignature::group(Sort::Int, "combine", "e", "inv");
        let group =
            ObligationBundle::group_in("g", Origin::new("karpal-algebra", "i32"), &group_sig)
                .expect("roles should resolve");
        assert_eq!(group.obligations().len(), 5);
        assert!(
            group
                .obligations()
                .iter()
                .all(|obligation| obligation.validate().is_ok())
        );

        let lattice_sig = AlgebraicSignature::lattice(Sort::Int, "meet", "join");
        let lattice =
            ObligationBundle::lattice_in("l", Origin::new("karpal-algebra", "i32"), &lattice_sig)
                .expect("roles should resolve");
        assert_eq!(lattice.obligations().len(), 7);
        assert!(
            lattice
                .obligations()
                .iter()
                .all(|obligation| obligation.validate().is_ok())
        );
    }
}
