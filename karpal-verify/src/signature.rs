// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#[cfg(not(feature = "std"))]
use alloc::{
    collections::BTreeMap,
    string::{String, ToString},
};
#[cfg(feature = "std")]
use std::{
    collections::BTreeMap,
    string::{String, ToString},
};

use crate::obligation::Sort;

/// A named binary operator in an algebraic signature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinarySymbol {
    pub name: String,
}

impl BinarySymbol {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }
}

/// A named unary operator in an algebraic signature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnarySymbol {
    pub name: String,
}

impl UnarySymbol {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }
}

/// A named constant in an algebraic signature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstantSymbol {
    pub name: String,
}

impl ConstantSymbol {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }
}

/// Backend-agnostic signature for an algebraic structure.
///
/// This lets Phase 12 build proof obligations from a reusable semantic model
/// instead of ad-hoc raw strings at each export site.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlgebraicSignature {
    pub carrier: Sort,
    binary: BTreeMap<String, BinarySymbol>,
    unary: BTreeMap<String, UnarySymbol>,
    constants: BTreeMap<String, ConstantSymbol>,
}

impl AlgebraicSignature {
    pub fn new(carrier: Sort) -> Self {
        Self {
            carrier,
            binary: BTreeMap::new(),
            unary: BTreeMap::new(),
            constants: BTreeMap::new(),
        }
    }

    pub fn semigroup(carrier: Sort, combine: impl Into<String>) -> Self {
        Self::new(carrier).with_binary("combine", combine)
    }

    pub fn monoid(carrier: Sort, combine: impl Into<String>, identity: impl Into<String>) -> Self {
        Self::semigroup(carrier, combine).with_constant("identity", identity)
    }

    pub fn group(
        carrier: Sort,
        combine: impl Into<String>,
        identity: impl Into<String>,
        inverse: impl Into<String>,
    ) -> Self {
        Self::monoid(carrier, combine, identity).with_unary("inverse", inverse)
    }

    pub fn semiring(
        carrier: Sort,
        add: impl Into<String>,
        mul: impl Into<String>,
        zero: impl Into<String>,
        one: impl Into<String>,
    ) -> Self {
        Self::new(carrier)
            .with_binary("add", add)
            .with_binary("mul", mul)
            .with_constant("zero", zero)
            .with_constant("one", one)
    }

    pub fn ring(
        carrier: Sort,
        add: impl Into<String>,
        mul: impl Into<String>,
        zero: impl Into<String>,
        one: impl Into<String>,
        neg: impl Into<String>,
    ) -> Self {
        Self::semiring(carrier, add, mul, zero, one).with_unary("neg", neg)
    }

    pub fn lattice(carrier: Sort, meet: impl Into<String>, join: impl Into<String>) -> Self {
        Self::new(carrier)
            .with_binary("meet", meet)
            .with_binary("join", join)
    }

    pub fn with_binary(mut self, role: impl Into<String>, symbol: impl Into<String>) -> Self {
        self.binary.insert(role.into(), BinarySymbol::new(symbol));
        self
    }

    pub fn with_unary(mut self, role: impl Into<String>, symbol: impl Into<String>) -> Self {
        self.unary.insert(role.into(), UnarySymbol::new(symbol));
        self
    }

    pub fn with_constant(mut self, role: impl Into<String>, symbol: impl Into<String>) -> Self {
        self.constants
            .insert(role.into(), ConstantSymbol::new(symbol));
        self
    }

    pub fn binary(&self, role: &str) -> Option<&str> {
        self.binary.get(role).map(|symbol| symbol.name.as_str())
    }

    pub fn unary(&self, role: &str) -> Option<&str> {
        self.unary.get(role).map(|symbol| symbol.name.as_str())
    }

    pub fn constant(&self, role: &str) -> Option<&str> {
        self.constants.get(role).map(|symbol| symbol.name.as_str())
    }

    pub fn try_binary(&self, role: &str) -> Result<&str, SignatureError> {
        self.binary(role)
            .ok_or_else(|| SignatureError::MissingBinary {
                role: role.to_string(),
            })
    }

    pub fn try_unary(&self, role: &str) -> Result<&str, SignatureError> {
        self.unary(role)
            .ok_or_else(|| SignatureError::MissingUnary {
                role: role.to_string(),
            })
    }

    pub fn try_constant(&self, role: &str) -> Result<&str, SignatureError> {
        self.constant(role)
            .ok_or_else(|| SignatureError::MissingConstant {
                role: role.to_string(),
            })
    }
}

/// Error raised when an [`AlgebraicSignature`] is missing a requested role.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignatureError {
    MissingBinary { role: String },
    MissingUnary { role: String },
    MissingConstant { role: String },
}

impl core::fmt::Display for SignatureError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::MissingBinary { role } => {
                write!(f, "missing binary symbol for role `{role}`")
            }
            Self::MissingUnary { role } => {
                write!(f, "missing unary symbol for role `{role}`")
            }
            Self::MissingConstant { role } => {
                write!(f, "missing constant symbol for role `{role}`")
            }
        }
    }
}

#[cfg(feature = "std")]
impl std::error::Error for SignatureError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_signature_registers_expected_roles() {
        let sig = AlgebraicSignature::group(Sort::Int, "combine", "e", "inv");
        assert_eq!(sig.try_binary("combine"), Ok("combine"));
        assert_eq!(sig.try_constant("identity"), Ok("e"));
        assert_eq!(sig.try_unary("inverse"), Ok("inv"));
    }

    #[test]
    fn semiring_signature_registers_expected_roles() {
        let sig = AlgebraicSignature::semiring(Sort::Int, "add", "mul", "zero", "one");
        assert_eq!(sig.try_binary("add"), Ok("add"));
        assert_eq!(sig.try_binary("mul"), Ok("mul"));
        assert_eq!(sig.try_constant("zero"), Ok("zero"));
        assert_eq!(sig.try_constant("one"), Ok("one"));
    }
}
