// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#[cfg(not(feature = "std"))]
use alloc::{
    boxed::Box,
    collections::BTreeMap,
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};
#[cfg(feature = "std")]
use std::{
    boxed::Box,
    collections::BTreeMap,
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};

use karpal_proof::{
    AdditivelyCommutative, HasLeftIdentity, HasLeftInverse, HasRightIdentity, HasRightInverse,
    IsAbsorptive, IsAssociative, IsCommutative, IsDistributive, IsIdempotent, IsMonoid, Property,
    ZeroAnnihilates,
};

use crate::signature::{AlgebraicSignature, SignatureError};

/// Verification philosophy tier, following the roadmap's three-tier model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerificationTier {
    /// Illegal states are unrepresentable in Rust's type system.
    Impossible,
    /// Statistical evidence makes violations rare in practice.
    Rare,
    /// Runtime or search-based discovery catches emergent behavior.
    Emergent,
    /// External theorem prover or proof assistant evidence.
    External,
}

/// Target proof language / export dialect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProofDialect {
    SmtLib2,
    Lean4,
}

/// Source location for a generated proof obligation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin {
    pub crate_name: String,
    pub item_path: String,
}

impl Origin {
    pub fn new(crate_name: impl Into<String>, item_path: impl Into<String>) -> Self {
        Self {
            crate_name: crate_name.into(),
            item_path: item_path.into(),
        }
    }
}

/// Sorts supported by the backend-agnostic obligation IR.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sort {
    Bool,
    Int,
    Real,
    Named(String),
}

impl Sort {
    pub fn named(name: impl Into<String>) -> Self {
        Self::Named(name.into())
    }
}

/// Integer or real arithmetic primitive.
///
/// `Neg` is unary; `Add`, `Sub` and `Mul` are binary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArithOp {
    Add,
    Sub,
    Mul,
    Neg,
}

/// Backend-agnostic term language for proof obligations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Term {
    Var(String),
    Bool(bool),
    Int(i64),
    /// Application of a declared symbol.
    App {
        function: String,
        args: Vec<Term>,
    },
    /// Arithmetic over `Int`/`Real`; all operands share one sort.
    Arith {
        op: ArithOp,
        args: Vec<Term>,
    },
    Eq(Box<Term>, Box<Term>),
    And(Vec<Term>),
    Or(Vec<Term>),
    Not(Box<Term>),
    Implies(Box<Term>, Box<Term>),
}

impl Term {
    pub fn var(name: impl Into<String>) -> Self {
        Self::Var(name.into())
    }

    pub fn bool(value: bool) -> Self {
        Self::Bool(value)
    }

    pub fn int(value: i64) -> Self {
        Self::Int(value)
    }

    pub fn app(function: impl Into<String>, args: impl IntoIterator<Item = Term>) -> Self {
        Self::App {
            function: function.into(),
            args: args.into_iter().collect(),
        }
    }

    pub fn arith(op: ArithOp, args: impl IntoIterator<Item = Term>) -> Self {
        Self::Arith {
            op,
            args: args.into_iter().collect(),
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn add(l: Term, r: Term) -> Self {
        Self::arith(ArithOp::Add, [l, r])
    }

    #[allow(clippy::should_implement_trait)]
    pub fn sub(l: Term, r: Term) -> Self {
        Self::arith(ArithOp::Sub, [l, r])
    }

    #[allow(clippy::should_implement_trait)]
    pub fn mul(l: Term, r: Term) -> Self {
        Self::arith(ArithOp::Mul, [l, r])
    }

    #[allow(clippy::should_implement_trait)]
    pub fn neg(t: Term) -> Self {
        Self::arith(ArithOp::Neg, [t])
    }

    pub fn eq(left: Term, right: Term) -> Self {
        Self::Eq(Box::new(left), Box::new(right))
    }

    pub fn and(terms: impl IntoIterator<Item = Term>) -> Self {
        Self::And(terms.into_iter().collect())
    }

    pub fn or(terms: impl IntoIterator<Item = Term>) -> Self {
        Self::Or(terms.into_iter().collect())
    }

    pub fn negate(term: Term) -> Self {
        Self::Not(Box::new(term))
    }

    pub fn implies(lhs: Term, rhs: Term) -> Self {
        Self::Implies(Box::new(lhs), Box::new(rhs))
    }
}

/// A formal parameter of a symbol definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parameter {
    pub name: String,
    pub sort: Sort,
}

/// A symbol of the algebraic signature: an operation or a constant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolDeclaration {
    pub name: String,
    pub parameters: Vec<Parameter>,
    pub result: Sort,
    /// The symbol's meaning as a term over the parameters and other declared
    /// symbols. `None` leaves the symbol uninterpreted.
    pub body: Option<Term>,
}

impl SymbolDeclaration {
    pub fn constant(name: impl Into<String>, sort: Sort) -> Self {
        Self {
            name: name.into(),
            parameters: Vec::new(),
            result: sort,
            body: None,
        }
    }

    pub fn constant_defined(name: impl Into<String>, sort: Sort, body: Term) -> Self {
        Self {
            name: name.into(),
            parameters: Vec::new(),
            result: sort,
            body: Some(body),
        }
    }

    pub fn function(name: impl Into<String>, parameters: Vec<Parameter>, result: Sort) -> Self {
        Self {
            name: name.into(),
            parameters,
            result,
            body: None,
        }
    }

    pub fn function_defined(
        name: impl Into<String>,
        parameters: Vec<Parameter>,
        result: Sort,
        body: Term,
    ) -> Self {
        Self {
            name: name.into(),
            parameters,
            result,
            body: Some(body),
        }
    }

    pub fn arity(&self) -> usize {
        self.parameters.len()
    }
}

/// What a declaration binds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Declaration {
    /// A variable universally quantified in the obligation.
    Variable { name: String, sort: Sort },
    /// A symbol of the signature — declared, never quantified.
    Symbol(SymbolDeclaration),
}

impl Declaration {
    pub fn variable(name: impl Into<String>, sort: Sort) -> Self {
        Self::Variable {
            name: name.into(),
            sort,
        }
    }

    /// Backwards-compatible alias for [`Declaration::variable`].
    pub fn name(&self) -> &str {
        match self {
            Self::Variable { name, .. } => name,
            Self::Symbol(symbol) => &symbol.name,
        }
    }
}

/// Errors produced by obligation validation and signature-driven builders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObligationError {
    EmptyName,
    DuplicateDeclaration {
        name: String,
    },
    UndeclaredVariable {
        name: String,
    },
    UndeclaredSymbol {
        name: String,
    },
    ArityMismatch {
        symbol: String,
        expected: usize,
        found: usize,
    },
    SortMismatch {
        term: String,
        expected: String,
        found: String,
    },
    ArithmeticOnNonNumeric {
        term: String,
    },
    MissingRole {
        role: String,
    },
}

impl core::fmt::Display for ObligationError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::EmptyName => write!(f, "obligation and declaration names must be non-empty"),
            Self::DuplicateDeclaration { name } => {
                write!(f, "duplicate declaration `{name}`")
            }
            Self::UndeclaredVariable { name } => {
                write!(f, "undeclared variable `{name}`")
            }
            Self::UndeclaredSymbol { name } => {
                write!(f, "undeclared symbol `{name}`")
            }
            Self::ArityMismatch {
                symbol,
                expected,
                found,
            } => write!(
                f,
                "symbol `{symbol}` expects {expected} argument(s), found {found}"
            ),
            Self::SortMismatch {
                term,
                expected,
                found,
            } => write!(
                f,
                "sort mismatch in `{term}`: expected {expected}, found {found}"
            ),
            Self::ArithmeticOnNonNumeric { term } => {
                write!(f, "arithmetic applied to non-numeric term `{term}`")
            }
            Self::MissingRole { role } => {
                write!(f, "signature is missing required role `{role}`")
            }
        }
    }
}

#[cfg(feature = "std")]
impl std::error::Error for ObligationError {}

impl From<SignatureError> for ObligationError {
    fn from(error: SignatureError) -> Self {
        match error {
            SignatureError::MissingBinary { role }
            | SignatureError::MissingUnary { role }
            | SignatureError::MissingConstant { role } => Self::MissingRole { role },
        }
    }
}

/// A backend-agnostic proof obligation: a first-order sentence universally
/// quantified over its variables, with a declared signature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Obligation {
    pub name: String,
    pub property: &'static str,
    pub declarations: Vec<Declaration>,
    pub assumptions: Vec<Term>,
    pub conclusion: Term,
    pub origin: Origin,
    pub tier: VerificationTier,
}

impl Obligation {
    /// Create a new obligation for property `P`.
    pub fn for_property<P: Property>(
        name: impl Into<String>,
        origin: Origin,
        tier: VerificationTier,
        conclusion: Term,
    ) -> Self {
        Self {
            name: name.into(),
            property: P::NAME,
            declarations: Vec::new(),
            assumptions: Vec::new(),
            conclusion,
            origin,
            tier,
        }
    }

    pub fn with_variable(mut self, name: impl Into<String>, sort: Sort) -> Self {
        self.declarations.push(Declaration::variable(name, sort));
        self
    }

    pub fn with_symbol(mut self, declaration: SymbolDeclaration) -> Self {
        self.declarations.push(Declaration::Symbol(declaration));
        self
    }

    pub fn with_assumption(mut self, term: Term) -> Self {
        self.assumptions.push(term);
        self
    }

    /// Iterate over universally quantified variables.
    pub fn variables(&self) -> impl Iterator<Item = &Declaration> {
        self.declarations
            .iter()
            .filter(|declaration| matches!(declaration, Declaration::Variable { .. }))
    }

    /// Iterate over declared signature symbols.
    pub fn symbols(&self) -> impl Iterator<Item = &SymbolDeclaration> {
        self.declarations
            .iter()
            .filter_map(|declaration| match declaration {
                Declaration::Symbol(symbol) => Some(symbol),
                Declaration::Variable { .. } => None,
            })
    }

    /// Validate names, uniqueness, symbol arities, and term sorts.
    pub fn validate(&self) -> Result<(), ObligationError> {
        if self.name.is_empty() {
            return Err(ObligationError::EmptyName);
        }

        let mut variables: BTreeMap<String, Sort> = BTreeMap::new();
        let mut symbols: BTreeMap<String, &SymbolDeclaration> = BTreeMap::new();

        for declaration in &self.declarations {
            let name = declaration.name();
            if name.is_empty() {
                return Err(ObligationError::EmptyName);
            }
            if variables.contains_key(name) || symbols.contains_key(name) {
                return Err(ObligationError::DuplicateDeclaration {
                    name: name.to_string(),
                });
            }
            match declaration {
                Declaration::Variable { name, sort } => {
                    variables.insert(name.clone(), sort.clone());
                }
                Declaration::Symbol(symbol) => {
                    let mut params: BTreeMap<String, Sort> = BTreeMap::new();
                    for parameter in &symbol.parameters {
                        if parameter.name.is_empty() {
                            return Err(ObligationError::EmptyName);
                        }
                        if params
                            .insert(parameter.name.clone(), parameter.sort.clone())
                            .is_some()
                        {
                            return Err(ObligationError::DuplicateDeclaration {
                                name: parameter.name.clone(),
                            });
                        }
                    }
                    symbols.insert(symbol.name.clone(), symbol);
                }
            }
        }

        for symbol in symbols.values() {
            if let Some(body) = &symbol.body {
                let params: BTreeMap<String, Sort> = symbol
                    .parameters
                    .iter()
                    .map(|parameter| (parameter.name.clone(), parameter.sort.clone()))
                    .collect();
                let found = infer_sort(body, &variables, Some(&params), &symbols)?;
                if found != symbol.result {
                    return Err(ObligationError::SortMismatch {
                        term: format_term(body),
                        expected: format_sort(&symbol.result),
                        found: format_sort(&found),
                    });
                }
            }
        }

        for assumption in &self.assumptions {
            let sort = infer_sort(assumption, &variables, None, &symbols)?;
            if sort != Sort::Bool {
                return Err(ObligationError::SortMismatch {
                    term: format_term(assumption),
                    expected: "Bool".to_string(),
                    found: format_sort(&sort),
                });
            }
        }

        let conclusion_sort = infer_sort(&self.conclusion, &variables, None, &symbols)?;
        if conclusion_sort != Sort::Bool {
            return Err(ObligationError::SortMismatch {
                term: format_term(&self.conclusion),
                expected: "Bool".to_string(),
                found: format_sort(&conclusion_sort),
            });
        }

        Ok(())
    }

    /// Deterministic, documented, line-based canonical encoding.
    ///
    /// Variables are emitted first (in declaration order), then symbols (in
    /// declaration order), then assumptions (in order), then the conclusion.
    /// An empty parameter list is rendered `()`, otherwise parameters are
    /// rendered `( p1 : S1 , p2 : S2 )`. Named sorts render `Named(name)`.
    /// Terms render as prefix S-expressions.
    pub fn canonical(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("obligation {}\n", self.name));
        out.push_str(&format!("property {}\n", self.property));
        out.push_str(&format!(
            "origin {} :: {}\n",
            self.origin.crate_name, self.origin.item_path
        ));
        let tier = match self.tier {
            VerificationTier::Impossible => "Impossible",
            VerificationTier::Rare => "Rare",
            VerificationTier::Emergent => "Emergent",
            VerificationTier::External => "External",
        };
        out.push_str(&format!("tier {tier}\n"));

        for declaration in self.variables() {
            if let Declaration::Variable { name, sort } = declaration {
                out.push_str(&format!("variable {name} : {}\n", format_sort(sort)));
            }
        }
        for symbol in self.symbols() {
            let params = if symbol.parameters.is_empty() {
                "()".to_string()
            } else {
                format!(
                    "( {} )",
                    symbol
                        .parameters
                        .iter()
                        .map(|parameter| format!(
                            "{} : {}",
                            parameter.name,
                            format_sort(&parameter.sort)
                        ))
                        .collect::<Vec<_>>()
                        .join(" , ")
                )
            };
            match &symbol.body {
                None => out.push_str(&format!(
                    "symbol {} {} : {} uninterpreted\n",
                    symbol.name,
                    params,
                    format_sort(&symbol.result)
                )),
                Some(body) => out.push_str(&format!(
                    "symbol {} {} : {} = {}\n",
                    symbol.name,
                    params,
                    format_sort(&symbol.result),
                    format_term(body)
                )),
            }
        }
        for assumption in &self.assumptions {
            out.push_str(&format!("assume {}\n", format_term(assumption)));
        }
        out.push_str(&format!("conclude {}\n", format_term(&self.conclusion)));
        out
    }

    fn binary_symbol(name: impl Into<String>, carrier: &Sort) -> SymbolDeclaration {
        SymbolDeclaration::function(
            name,
            vec![
                Parameter {
                    name: "a".into(),
                    sort: carrier.clone(),
                },
                Parameter {
                    name: "b".into(),
                    sort: carrier.clone(),
                },
            ],
            carrier.clone(),
        )
    }

    fn unary_symbol(name: impl Into<String>, carrier: &Sort) -> SymbolDeclaration {
        SymbolDeclaration::function(
            name,
            vec![Parameter {
                name: "a".into(),
                sort: carrier.clone(),
            }],
            carrier.clone(),
        )
    }

    fn constant_symbol(name: impl Into<String>, carrier: &Sort) -> SymbolDeclaration {
        SymbolDeclaration::constant(name, carrier.clone())
    }

    /// Build an associativity obligation for a binary operator symbol.
    pub fn associativity(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        op: impl Into<String>,
    ) -> Self {
        let op = op.into();
        let (a, b, c) = (Term::var("a"), Term::var("b"), Term::var("c"));
        let left = Term::app(
            op.clone(),
            vec![Term::app(op.clone(), vec![a.clone(), b.clone()]), c.clone()],
        );
        let right = Term::app(
            op.clone(),
            vec![a.clone(), Term::app(op.clone(), vec![b.clone(), c])],
        );

        Self::for_property::<IsAssociative>(
            name,
            origin,
            VerificationTier::External,
            Term::eq(left, right),
        )
        .with_symbol(Self::binary_symbol(op, &carrier))
        .with_variable("a", carrier.clone())
        .with_variable("b", carrier.clone())
        .with_variable("c", carrier)
    }

    pub fn associativity_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
        role: &str,
    ) -> Result<Self, ObligationError> {
        let op = signature.try_binary(role)?;
        Ok(Self::associativity(
            name,
            origin,
            signature.carrier.clone(),
            op,
        ))
    }

    /// Build a commutativity obligation for a binary operator symbol.
    pub fn commutativity(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        op: impl Into<String>,
    ) -> Self {
        let op = op.into();
        let (a, b) = (Term::var("a"), Term::var("b"));
        let left = Term::app(op.clone(), vec![a.clone(), b.clone()]);
        let right = Term::app(op.clone(), vec![b, a]);

        Self::for_property::<IsCommutative>(
            name,
            origin,
            VerificationTier::External,
            Term::eq(left, right),
        )
        .with_symbol(Self::binary_symbol(op, &carrier))
        .with_variable("a", carrier.clone())
        .with_variable("b", carrier)
    }

    pub fn commutativity_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
        role: &str,
    ) -> Result<Self, ObligationError> {
        let op = signature.try_binary(role)?;
        Ok(Self::commutativity(
            name,
            origin,
            signature.carrier.clone(),
            op,
        ))
    }

    pub fn additive_commutativity(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        add: impl Into<String>,
    ) -> Self {
        let add = add.into();
        let (a, b) = (Term::var("a"), Term::var("b"));
        let left = Term::app(add.clone(), vec![a.clone(), b.clone()]);
        let right = Term::app(add.clone(), vec![b, a]);

        Self::for_property::<AdditivelyCommutative>(
            name,
            origin,
            VerificationTier::External,
            Term::eq(left, right),
        )
        .with_symbol(Self::binary_symbol(add, &carrier))
        .with_variable("a", carrier.clone())
        .with_variable("b", carrier)
    }

    pub fn additive_commutativity_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
    ) -> Result<Self, ObligationError> {
        let add = signature.try_binary("add")?;
        Ok(Self::additive_commutativity(
            name,
            origin,
            signature.carrier.clone(),
            add,
        ))
    }

    /// Build a two-sided identity obligation for a binary operator symbol.
    pub fn monoid_identity(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        op: impl Into<String>,
        identity: impl Into<String>,
    ) -> Self {
        let op = op.into();
        let identity = identity.into();
        let e = Term::app(identity.clone(), Vec::new());
        let a = Term::var("a");
        let left = Term::eq(Term::app(op.clone(), vec![e.clone(), a.clone()]), a.clone());
        let right = Term::eq(Term::app(op.clone(), vec![a.clone(), e]), a);

        Self::for_property::<IsMonoid>(
            name,
            origin,
            VerificationTier::External,
            Term::and(vec![left, right]),
        )
        .with_symbol(Self::binary_symbol(op, &carrier))
        .with_symbol(Self::constant_symbol(identity, &carrier))
        .with_variable("a", carrier)
    }

    pub fn monoid_identity_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
    ) -> Result<Self, ObligationError> {
        let op = signature.try_binary("combine")?;
        let identity = signature.try_constant("identity")?;
        Ok(Self::monoid_identity(
            name,
            origin,
            signature.carrier.clone(),
            op,
            identity,
        ))
    }

    pub fn left_identity(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        op: impl Into<String>,
        identity: impl Into<String>,
    ) -> Self {
        let op = op.into();
        let identity = identity.into();
        let e = Term::app(identity.clone(), Vec::new());
        let a = Term::var("a");
        let conclusion = Term::eq(Term::app(op.clone(), vec![e, a.clone()]), a);

        Self::for_property::<HasLeftIdentity>(name, origin, VerificationTier::External, conclusion)
            .with_symbol(Self::binary_symbol(op, &carrier))
            .with_symbol(Self::constant_symbol(identity, &carrier))
            .with_variable("a", carrier)
    }

    pub fn left_identity_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
        op_role: &str,
        identity_role: &str,
    ) -> Result<Self, ObligationError> {
        let op = signature.try_binary(op_role)?;
        let identity = signature.try_constant(identity_role)?;
        Ok(Self::left_identity(
            name,
            origin,
            signature.carrier.clone(),
            op,
            identity,
        ))
    }

    pub fn right_identity(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        op: impl Into<String>,
        identity: impl Into<String>,
    ) -> Self {
        let op = op.into();
        let identity = identity.into();
        let e = Term::app(identity.clone(), Vec::new());
        let a = Term::var("a");
        let conclusion = Term::eq(Term::app(op.clone(), vec![a.clone(), e]), a);

        Self::for_property::<HasRightIdentity>(name, origin, VerificationTier::External, conclusion)
            .with_symbol(Self::binary_symbol(op, &carrier))
            .with_symbol(Self::constant_symbol(identity, &carrier))
            .with_variable("a", carrier)
    }

    pub fn right_identity_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
        op_role: &str,
        identity_role: &str,
    ) -> Result<Self, ObligationError> {
        let op = signature.try_binary(op_role)?;
        let identity = signature.try_constant(identity_role)?;
        Ok(Self::right_identity(
            name,
            origin,
            signature.carrier.clone(),
            op,
            identity,
        ))
    }

    pub fn left_inverse(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        op: impl Into<String>,
        identity: impl Into<String>,
        inverse: impl Into<String>,
    ) -> Self {
        let op = op.into();
        let identity = identity.into();
        let inverse = inverse.into();
        let e = Term::app(identity.clone(), Vec::new());
        let a = Term::var("a");
        let conclusion = Term::eq(
            Term::app(
                op.clone(),
                vec![Term::app(inverse.clone(), vec![a.clone()]), a],
            ),
            e,
        );

        Self::for_property::<HasLeftInverse>(name, origin, VerificationTier::External, conclusion)
            .with_symbol(Self::binary_symbol(op, &carrier))
            .with_symbol(Self::constant_symbol(identity, &carrier))
            .with_symbol(Self::unary_symbol(inverse, &carrier))
            .with_variable("a", carrier)
    }

    pub fn left_inverse_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
    ) -> Result<Self, ObligationError> {
        let op = signature.try_binary("combine")?;
        let identity = signature.try_constant("identity")?;
        let inverse = signature.try_unary("inverse")?;
        Ok(Self::left_inverse(
            name,
            origin,
            signature.carrier.clone(),
            op,
            identity,
            inverse,
        ))
    }

    pub fn right_inverse(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        op: impl Into<String>,
        identity: impl Into<String>,
        inverse: impl Into<String>,
    ) -> Self {
        let op = op.into();
        let identity = identity.into();
        let inverse = inverse.into();
        let e = Term::app(identity.clone(), Vec::new());
        let a = Term::var("a");
        let conclusion = Term::eq(
            Term::app(
                op.clone(),
                vec![a.clone(), Term::app(inverse.clone(), vec![a])],
            ),
            e,
        );

        Self::for_property::<HasRightInverse>(name, origin, VerificationTier::External, conclusion)
            .with_symbol(Self::binary_symbol(op, &carrier))
            .with_symbol(Self::constant_symbol(identity, &carrier))
            .with_symbol(Self::unary_symbol(inverse, &carrier))
            .with_variable("a", carrier)
    }

    pub fn right_inverse_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
    ) -> Result<Self, ObligationError> {
        let op = signature.try_binary("combine")?;
        let identity = signature.try_constant("identity")?;
        let inverse = signature.try_unary("inverse")?;
        Ok(Self::right_inverse(
            name,
            origin,
            signature.carrier.clone(),
            op,
            identity,
            inverse,
        ))
    }

    pub fn left_distributivity(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        add: impl Into<String>,
        mul: impl Into<String>,
    ) -> Self {
        let add = add.into();
        let mul = mul.into();
        let (a, b, c) = (Term::var("a"), Term::var("b"), Term::var("c"));
        let left = Term::app(
            mul.clone(),
            vec![
                a.clone(),
                Term::app(add.clone(), vec![b.clone(), c.clone()]),
            ],
        );
        let right = Term::app(
            add.clone(),
            vec![
                Term::app(mul.clone(), vec![a.clone(), b]),
                Term::app(mul.clone(), vec![a, c]),
            ],
        );

        Self::for_property::<IsDistributive>(
            name,
            origin,
            VerificationTier::External,
            Term::eq(left, right),
        )
        .with_symbol(Self::binary_symbol(add, &carrier))
        .with_symbol(Self::binary_symbol(mul, &carrier))
        .with_variable("a", carrier.clone())
        .with_variable("b", carrier.clone())
        .with_variable("c", carrier)
    }

    pub fn left_distributivity_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
    ) -> Result<Self, ObligationError> {
        let add = signature.try_binary("add")?;
        let mul = signature.try_binary("mul")?;
        Ok(Self::left_distributivity(
            name,
            origin,
            signature.carrier.clone(),
            add,
            mul,
        ))
    }

    pub fn right_distributivity(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        add: impl Into<String>,
        mul: impl Into<String>,
    ) -> Self {
        let add = add.into();
        let mul = mul.into();
        let (a, b, c) = (Term::var("a"), Term::var("b"), Term::var("c"));
        let left = Term::app(
            mul.clone(),
            vec![
                Term::app(add.clone(), vec![a.clone(), b.clone()]),
                c.clone(),
            ],
        );
        let right = Term::app(
            add.clone(),
            vec![
                Term::app(mul.clone(), vec![a, c.clone()]),
                Term::app(mul.clone(), vec![b, c]),
            ],
        );

        Self::for_property::<IsDistributive>(
            name,
            origin,
            VerificationTier::External,
            Term::eq(left, right),
        )
        .with_symbol(Self::binary_symbol(add, &carrier))
        .with_symbol(Self::binary_symbol(mul, &carrier))
        .with_variable("a", carrier.clone())
        .with_variable("b", carrier.clone())
        .with_variable("c", carrier)
    }

    pub fn right_distributivity_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
    ) -> Result<Self, ObligationError> {
        let add = signature.try_binary("add")?;
        let mul = signature.try_binary("mul")?;
        Ok(Self::right_distributivity(
            name,
            origin,
            signature.carrier.clone(),
            add,
            mul,
        ))
    }

    pub fn left_annihilator(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        mul: impl Into<String>,
        zero: impl Into<String>,
    ) -> Self {
        let mul = mul.into();
        let zero = zero.into();
        let z = Term::app(zero.clone(), Vec::new());
        let a = Term::var("a");
        let conclusion = Term::eq(Term::app(mul.clone(), vec![z.clone(), a]), z);

        Self::for_property::<ZeroAnnihilates>(name, origin, VerificationTier::External, conclusion)
            .with_symbol(Self::binary_symbol(mul, &carrier))
            .with_symbol(Self::constant_symbol(zero, &carrier))
            .with_variable("a", carrier)
    }

    pub fn left_annihilator_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
    ) -> Result<Self, ObligationError> {
        let mul = signature.try_binary("mul")?;
        let zero = signature.try_constant("zero")?;
        Ok(Self::left_annihilator(
            name,
            origin,
            signature.carrier.clone(),
            mul,
            zero,
        ))
    }

    pub fn right_annihilator(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        mul: impl Into<String>,
        zero: impl Into<String>,
    ) -> Self {
        let mul = mul.into();
        let zero = zero.into();
        let z = Term::app(zero.clone(), Vec::new());
        let a = Term::var("a");
        let conclusion = Term::eq(Term::app(mul.clone(), vec![a, z.clone()]), z);

        Self::for_property::<ZeroAnnihilates>(name, origin, VerificationTier::External, conclusion)
            .with_symbol(Self::binary_symbol(mul, &carrier))
            .with_symbol(Self::constant_symbol(zero, &carrier))
            .with_variable("a", carrier)
    }

    pub fn right_annihilator_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
    ) -> Result<Self, ObligationError> {
        let mul = signature.try_binary("mul")?;
        let zero = signature.try_constant("zero")?;
        Ok(Self::right_annihilator(
            name,
            origin,
            signature.carrier.clone(),
            mul,
            zero,
        ))
    }

    pub fn idempotency(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        op: impl Into<String>,
    ) -> Self {
        let op = op.into();
        let a = Term::var("a");
        let conclusion = Term::eq(Term::app(op.clone(), vec![a.clone(), a.clone()]), a);

        Self::for_property::<IsIdempotent>(name, origin, VerificationTier::External, conclusion)
            .with_symbol(Self::binary_symbol(op, &carrier))
            .with_variable("a", carrier)
    }

    pub fn idempotency_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
        role: &str,
    ) -> Result<Self, ObligationError> {
        let op = signature.try_binary(role)?;
        Ok(Self::idempotency(
            name,
            origin,
            signature.carrier.clone(),
            op,
        ))
    }

    pub fn absorption(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        meet: impl Into<String>,
        join: impl Into<String>,
    ) -> Self {
        let meet = meet.into();
        let join = join.into();
        let (a, b) = (Term::var("a"), Term::var("b"));
        let left = Term::eq(
            Term::app(
                meet.clone(),
                vec![
                    a.clone(),
                    Term::app(join.clone(), vec![a.clone(), b.clone()]),
                ],
            ),
            a.clone(),
        );
        let right = Term::eq(
            Term::app(
                join.clone(),
                vec![a.clone(), Term::app(meet.clone(), vec![a.clone(), b])],
            ),
            a,
        );

        Self::for_property::<IsAbsorptive>(
            name,
            origin,
            VerificationTier::External,
            Term::and(vec![left, right]),
        )
        .with_symbol(Self::binary_symbol(meet, &carrier))
        .with_symbol(Self::binary_symbol(join, &carrier))
        .with_variable("a", carrier.clone())
        .with_variable("b", carrier)
    }

    pub fn absorption_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
    ) -> Result<Self, ObligationError> {
        let meet = signature.try_binary("meet")?;
        let join = signature.try_binary("join")?;
        Ok(Self::absorption(
            name,
            origin,
            signature.carrier.clone(),
            meet,
            join,
        ))
    }

    /// Human-readable summary used in debugging and certificate generation.
    pub fn summary(&self) -> String {
        format!(
            "{}::{} [{}]",
            self.origin.crate_name, self.origin.item_path, self.property
        )
    }
}

fn format_sort(sort: &Sort) -> String {
    match sort {
        Sort::Bool => "Bool".to_string(),
        Sort::Int => "Int".to_string(),
        Sort::Real => "Real".to_string(),
        Sort::Named(name) => format!("Named({name})"),
    }
}

fn format_term(term: &Term) -> String {
    match term {
        Term::Var(name) => name.clone(),
        Term::Bool(true) => "true".to_string(),
        Term::Bool(false) => "false".to_string(),
        Term::Int(value) => value.to_string(),
        Term::App { function, args } => {
            if args.is_empty() {
                format!("(app {function})")
            } else {
                format!(
                    "(app {} {})",
                    function,
                    args.iter().map(format_term).collect::<Vec<_>>().join(" ")
                )
            }
        }
        Term::Arith { op, args } => {
            let symbol = match op {
                ArithOp::Add => "+",
                ArithOp::Sub => "-",
                ArithOp::Mul => "*",
                ArithOp::Neg => "neg",
            };
            if args.is_empty() {
                format!("({symbol})")
            } else {
                format!(
                    "({symbol} {})",
                    args.iter().map(format_term).collect::<Vec<_>>().join(" ")
                )
            }
        }
        Term::Eq(left, right) => format!("(= {} {})", format_term(left), format_term(right)),
        Term::And(terms) => {
            let joined = terms.iter().map(format_term).collect::<Vec<_>>().join(" ");
            if joined.is_empty() {
                "(and)".to_string()
            } else {
                format!("(and {joined})")
            }
        }
        Term::Or(terms) => {
            let joined = terms.iter().map(format_term).collect::<Vec<_>>().join(" ");
            if joined.is_empty() {
                "(or)".to_string()
            } else {
                format!("(or {joined})")
            }
        }
        Term::Not(inner) => format!("(not {})", format_term(inner)),
        Term::Implies(lhs, rhs) => format!("(=> {} {})", format_term(lhs), format_term(rhs)),
    }
}

fn infer_sort(
    term: &Term,
    variables: &BTreeMap<String, Sort>,
    parameters: Option<&BTreeMap<String, Sort>>,
    symbols: &BTreeMap<String, &SymbolDeclaration>,
) -> Result<Sort, ObligationError> {
    match term {
        Term::Var(name) => {
            let found = match parameters {
                Some(params) => params.get(name),
                None => variables.get(name),
            };
            found
                .cloned()
                .ok_or_else(|| ObligationError::UndeclaredVariable { name: name.clone() })
        }
        Term::Bool(_) => Ok(Sort::Bool),
        Term::Int(_) => Ok(Sort::Int),
        Term::App { function, args } => {
            let symbol =
                symbols
                    .get(function)
                    .ok_or_else(|| ObligationError::UndeclaredSymbol {
                        name: function.clone(),
                    })?;
            if symbol.arity() != args.len() {
                return Err(ObligationError::ArityMismatch {
                    symbol: function.clone(),
                    expected: symbol.arity(),
                    found: args.len(),
                });
            }
            for (arg, parameter) in args.iter().zip(&symbol.parameters) {
                let found = infer_sort(arg, variables, parameters, symbols)?;
                if found != parameter.sort {
                    return Err(ObligationError::SortMismatch {
                        term: format_term(arg),
                        expected: format_sort(&parameter.sort),
                        found: format_sort(&found),
                    });
                }
            }
            Ok(symbol.result.clone())
        }
        Term::Arith { op, args } => {
            let expected_arity = match op {
                ArithOp::Neg => 1,
                ArithOp::Add | ArithOp::Sub | ArithOp::Mul => 2,
            };
            if args.len() != expected_arity {
                return Err(ObligationError::ArithmeticOnNonNumeric {
                    term: format_term(term),
                });
            }
            let mut result: Option<Sort> = None;
            for arg in args {
                let found = infer_sort(arg, variables, parameters, symbols)?;
                if found != Sort::Int && found != Sort::Real {
                    return Err(ObligationError::ArithmeticOnNonNumeric {
                        term: format_term(term),
                    });
                }
                if let Some(previous) = &result {
                    if previous != &found {
                        return Err(ObligationError::SortMismatch {
                            term: format_term(term),
                            expected: format_sort(previous),
                            found: format_sort(&found),
                        });
                    }
                } else {
                    result = Some(found);
                }
            }
            Ok(result.unwrap_or(Sort::Int))
        }
        Term::Eq(left, right) => {
            let left_sort = infer_sort(left, variables, parameters, symbols)?;
            let right_sort = infer_sort(right, variables, parameters, symbols)?;
            if left_sort != right_sort {
                return Err(ObligationError::SortMismatch {
                    term: format_term(term),
                    expected: format_sort(&left_sort),
                    found: format_sort(&right_sort),
                });
            }
            Ok(Sort::Bool)
        }
        Term::And(terms) | Term::Or(terms) => {
            for item in terms {
                let found = infer_sort(item, variables, parameters, symbols)?;
                if found != Sort::Bool {
                    return Err(ObligationError::SortMismatch {
                        term: format_term(item),
                        expected: "Bool".to_string(),
                        found: format_sort(&found),
                    });
                }
            }
            Ok(Sort::Bool)
        }
        Term::Not(inner) => {
            let found = infer_sort(inner, variables, parameters, symbols)?;
            if found != Sort::Bool {
                return Err(ObligationError::SortMismatch {
                    term: format_term(term),
                    expected: "Bool".to_string(),
                    found: format_sort(&found),
                });
            }
            Ok(Sort::Bool)
        }
        Term::Implies(lhs, rhs) => {
            for item in [lhs.as_ref(), rhs.as_ref()] {
                let found = infer_sort(item, variables, parameters, symbols)?;
                if found != Sort::Bool {
                    return Err(ObligationError::SortMismatch {
                        term: format_term(item),
                        expected: "Bool".to_string(),
                        found: format_sort(&found),
                    });
                }
            }
            Ok(Sort::Bool)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signature::AlgebraicSignature;

    #[test]
    fn associativity_builder_populates_metadata() {
        let obligation = Obligation::associativity(
            "option_add_assoc",
            Origin::new("karpal-algebra", "Semigroup for Sum<i32>"),
            Sort::Int,
            "combine",
        );

        assert_eq!(obligation.property, IsAssociative::NAME);
        assert_eq!(obligation.declarations.len(), 4);
        assert_eq!(obligation.variables().count(), 3);
        assert_eq!(obligation.symbols().count(), 1);
        assert!(obligation.summary().contains("associativity"));
        assert!(obligation.validate().is_ok());
    }

    #[test]
    fn monoid_identity_builder_creates_conjunction() {
        let obligation = Obligation::monoid_identity(
            "sum_identity",
            Origin::new("karpal-core", "Monoid for Sum<i32>"),
            Sort::Int,
            "combine",
            "e",
        );

        assert_eq!(obligation.property, IsMonoid::NAME);
        assert!(matches!(obligation.conclusion, Term::And(_)));
        assert!(obligation.validate().is_ok());
    }

    #[test]
    fn signature_driven_group_builders_use_registered_roles() {
        let sig = AlgebraicSignature::group(Sort::Int, "combine", "e", "inv");
        let left = Obligation::left_inverse_in("left_inv", Origin::new("k", "G"), &sig)
            .expect("role lookup should succeed");
        let right = Obligation::right_inverse_in("right_inv", Origin::new("k", "G"), &sig)
            .expect("role lookup should succeed");

        assert_eq!(left.property, HasLeftInverse::NAME);
        assert_eq!(right.property, HasRightInverse::NAME);
        assert!(left.validate().is_ok());
        assert!(right.validate().is_ok());
    }

    #[test]
    fn lattice_absorption_creates_conjunction() {
        let sig = AlgebraicSignature::lattice(Sort::Int, "meet", "join");
        let obligation = Obligation::absorption_in("lattice_absorb", Origin::new("k", "L"), &sig)
            .expect("role lookup should succeed");
        assert_eq!(obligation.property, IsAbsorptive::NAME);
        assert!(matches!(obligation.conclusion, Term::And(_)));
        assert!(obligation.validate().is_ok());
    }
}
