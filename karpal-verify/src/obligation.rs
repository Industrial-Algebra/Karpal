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
    AdditivelyCommutative, HasLeftInverse, HasRightInverse, IsAbsorptive, IsAssociative,
    IsCommutative, IsIdempotent, Property,
};

use core::hash::Hash;

use crate::signature::{AlgebraicSignature, SignatureError};

#[allow(dead_code)]
mod work_counters {
    #[cfg(all(test, feature = "std"))]
    use std::cell::Cell;

    #[cfg(all(test, feature = "std"))]
    thread_local! {
        static CANDIDATE_INSPECTIONS: Cell<usize> = const { Cell::new(0) };
        static FRONTIER_INSPECTIONS: Cell<usize> = const { Cell::new(0) };
        static ADJACENCY_COPIED: Cell<usize> = const { Cell::new(0) };
        static ADJACENCY_VISITED: Cell<usize> = const { Cell::new(0) };
    }

    #[cfg(all(test, feature = "std"))]
    pub(super) fn reset() {
        CANDIDATE_INSPECTIONS.with(|count| count.set(0));
        FRONTIER_INSPECTIONS.with(|count| count.set(0));
        ADJACENCY_COPIED.with(|count| count.set(0));
        ADJACENCY_VISITED.with(|count| count.set(0));
    }

    #[cfg(not(all(test, feature = "std")))]
    pub(super) fn reset() {}

    #[cfg(all(test, feature = "std"))]
    pub(super) fn add_candidate_inspections(count: usize) {
        CANDIDATE_INSPECTIONS.with(|value| value.set(value.get() + count));
    }

    #[cfg(not(all(test, feature = "std")))]
    pub(super) fn add_candidate_inspections(_count: usize) {}

    #[cfg(all(test, feature = "std"))]
    pub(super) fn add_frontier_inspections(count: usize) {
        FRONTIER_INSPECTIONS.with(|value| value.set(value.get() + count));
    }

    #[cfg(not(all(test, feature = "std")))]
    pub(super) fn add_frontier_inspections(_count: usize) {}

    #[cfg(all(test, feature = "std"))]
    pub(super) fn add_adjacency_copied(count: usize) {
        ADJACENCY_COPIED.with(|value| value.set(value.get() + count));
    }

    #[cfg(not(all(test, feature = "std")))]
    pub(super) fn add_adjacency_copied(_count: usize) {}

    #[cfg(all(test, feature = "std"))]
    pub(super) fn add_adjacency_visited(count: usize) {
        ADJACENCY_VISITED.with(|value| value.set(value.get() + count));
    }

    #[cfg(not(all(test, feature = "std")))]
    pub(super) fn add_adjacency_visited(_count: usize) {}

    #[cfg(all(test, feature = "std"))]
    pub(super) fn candidate_state_inspections() -> usize {
        CANDIDATE_INSPECTIONS.with(Cell::get)
    }

    #[cfg(not(all(test, feature = "std")))]
    pub(super) fn candidate_state_inspections() -> usize {
        0
    }

    #[cfg(all(test, feature = "std"))]
    pub(super) fn frontier_inspections() -> usize {
        FRONTIER_INSPECTIONS.with(Cell::get)
    }

    #[cfg(not(all(test, feature = "std")))]
    pub(super) fn frontier_inspections() -> usize {
        0
    }

    pub(super) fn candidate_inspections() -> usize {
        candidate_state_inspections() + frontier_inspections()
    }

    #[cfg(all(test, feature = "std"))]
    pub(super) fn adjacency_copied() -> usize {
        ADJACENCY_COPIED.with(Cell::get)
    }

    #[cfg(not(all(test, feature = "std")))]
    pub(super) fn adjacency_copied() -> usize {
        0
    }

    #[cfg(all(test, feature = "std"))]
    pub(super) fn adjacency_visited() -> usize {
        ADJACENCY_VISITED.with(Cell::get)
    }

    #[cfg(not(all(test, feature = "std")))]
    pub(super) fn adjacency_visited() -> usize {
        0
    }

    pub(super) fn adjacency_entries() -> usize {
        adjacency_copied() + adjacency_visited()
    }
}

mod candidate_state {
    #[cfg(not(feature = "std"))]
    use alloc::vec::Vec;
    #[cfg(feature = "std")]
    use std::vec::Vec;

    use super::work_counters;

    pub(super) struct CandidateState {
        emitted: Vec<bool>,
        remaining: Vec<usize>,
    }

    impl CandidateState {
        pub(super) fn new(count: usize) -> Self {
            Self {
                emitted: (0..count).map(|_| false).collect(),
                remaining: (0..count).map(|_| 0).collect(),
            }
        }

        pub(super) fn set_remaining(&mut self, index: usize, value: usize) {
            self.remaining[index] = value;
        }

        pub(super) fn remaining(&self, index: usize) -> usize {
            work_counters::add_candidate_inspections(1);
            self.remaining[index]
        }

        pub(super) fn decrement_remaining(&mut self, index: usize) -> usize {
            work_counters::add_candidate_inspections(1);
            self.remaining[index] -= 1;
            self.remaining[index]
        }

        pub(super) fn emit(&mut self, index: usize) {
            self.emitted[index] = true;
        }

        pub(super) fn is_emitted(&self, index: usize) -> bool {
            work_counters::add_candidate_inspections(1);
            self.emitted[index]
        }
    }
}

#[allow(dead_code)]
mod ready_frontier {
    #[cfg(not(feature = "std"))]
    use alloc::collections::{BTreeSet, btree_set};
    #[cfg(feature = "std")]
    use std::collections::{BTreeSet, btree_set};

    use super::work_counters;

    pub(super) struct ReadyFrontier {
        candidates: BTreeSet<usize>,
    }

    impl ReadyFrontier {
        pub(super) fn new() -> Self {
            Self {
                candidates: BTreeSet::new(),
            }
        }

        pub(super) fn insert(&mut self, candidate: usize) -> bool {
            self.candidates.insert(candidate)
        }

        pub(super) fn pop_first(&mut self) -> Option<usize> {
            work_counters::add_frontier_inspections(1);
            self.candidates.pop_first()
        }

        pub(super) fn remove(&mut self, candidate: &usize) -> bool {
            work_counters::add_frontier_inspections(1);
            self.candidates.remove(candidate)
        }

        pub(super) fn take(&mut self, candidate: &usize) -> Option<usize> {
            work_counters::add_frontier_inspections(1);
            self.candidates.take(candidate)
        }

        pub(super) fn contains(&self, candidate: &usize) -> bool {
            work_counters::add_frontier_inspections(1);
            self.candidates.contains(candidate)
        }

        pub(super) fn iter(&self) -> ReadyIter<'_> {
            ReadyIter {
                inner: self.candidates.iter(),
            }
        }
    }

    pub(super) struct ReadyIter<'a> {
        inner: btree_set::Iter<'a, usize>,
    }

    impl<'a> Iterator for ReadyIter<'a> {
        type Item = &'a usize;

        fn next(&mut self) -> Option<Self::Item> {
            self.inner.next().inspect(|_| {
                work_counters::add_frontier_inspections(1);
            })
        }
    }
}

/// The law stated by [`Obligation::left_identity`]: `e ∘ a = a`.
pub struct HasLeftIdentity;
impl Property for HasLeftIdentity {
    const NAME: &'static str = "HasLeftIdentity";
}

/// The law stated by [`Obligation::right_identity`]: `a ∘ e = a`.
pub struct HasRightIdentity;
impl Property for HasRightIdentity {
    const NAME: &'static str = "HasRightIdentity";
}

/// The law stated by [`Obligation::monoid_identity`]: the two-sided identity
/// law only (`e ∘ a = a` and `a ∘ e = a`), not associativity.
pub struct HasIdentity;
impl Property for HasIdentity {
    const NAME: &'static str = "HasIdentity";
}

/// The law stated by [`Obligation::left_distributivity`]:
/// `a * (b + c) = a * b + a * c`.
pub struct LeftDistributes;
impl Property for LeftDistributes {
    const NAME: &'static str = "LeftDistributes";
}

/// The law stated by [`Obligation::right_distributivity`]:
/// `(a + b) * c = a * c + b * c`.
pub struct RightDistributes;
impl Property for RightDistributes {
    const NAME: &'static str = "RightDistributes";
}

/// The law stated by [`Obligation::left_annihilator`]: `0 * a = 0`.
pub struct LeftAnnihilates;
impl Property for LeftAnnihilates {
    const NAME: &'static str = "LeftAnnihilates";
}

/// The law stated by [`Obligation::right_annihilator`]: `a * 0 = 0`.
pub struct RightAnnihilates;
impl Property for RightAnnihilates {
    const NAME: &'static str = "RightAnnihilates";
}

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
    /// Mathematical integers, unbounded; Lean and SMT encode them so; Kani
    /// and the reference evaluator evaluate in `i64` and treat overflow as
    /// unevaluable, never as a value.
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

fn arith_op_tag(op: ArithOp) -> u8 {
    match op {
        ArithOp::Add => 0,
        ArithOp::Sub => 1,
        ArithOp::Mul => 2,
        ArithOp::Neg => 3,
    }
}

/// Push a term's children in reverse order so a LIFO worklist visits them
/// left to right.
fn push_term_children_rev<'a>(term: &'a Term, stack: &mut Vec<&'a Term>) {
    match term {
        Term::Var(_) | Term::Bool(_) | Term::Int(_) => {}
        Term::App { args, .. } | Term::Arith { args, .. } => {
            stack.extend(args.iter().rev());
        }
        Term::Eq(left, right) | Term::Implies(left, right) => {
            stack.push(right);
            stack.push(left);
        }
        Term::And(terms) | Term::Or(terms) => stack.extend(terms.iter().rev()),
        Term::Not(inner) => stack.push(inner),
    }
}

impl Clone for Term {
    fn clone(&self) -> Self {
        enum CloneStep<'a> {
            Visit(&'a Term),
            Build(&'a Term),
        }

        let mut steps = vec![CloneStep::Visit(self)];
        let mut results: Vec<Term> = Vec::new();
        while let Some(step) = steps.pop() {
            match step {
                CloneStep::Visit(term) => match term {
                    Term::Var(name) => results.push(Term::Var(name.clone())),
                    Term::Bool(value) => results.push(Term::Bool(*value)),
                    Term::Int(value) => results.push(Term::Int(*value)),
                    Term::App { .. }
                    | Term::Arith { .. }
                    | Term::Eq(_, _)
                    | Term::And(_)
                    | Term::Or(_)
                    | Term::Not(_)
                    | Term::Implies(_, _) => {
                        steps.push(CloneStep::Build(term));
                        let mut children = Vec::new();
                        push_term_children_rev(term, &mut children);
                        for child in children {
                            steps.push(CloneStep::Visit(child));
                        }
                    }
                },
                CloneStep::Build(term) => match term {
                    Term::App { function, args } => {
                        let start = results.len() - args.len();
                        let args = results.split_off(start);
                        results.push(Term::App {
                            function: function.clone(),
                            args,
                        });
                    }
                    Term::Arith { op, args } => {
                        let start = results.len() - args.len();
                        let args = results.split_off(start);
                        results.push(Term::Arith { op: *op, args });
                    }
                    Term::Eq(_, _) => {
                        let right = results.pop().expect("clone builds a right child");
                        let left = results.pop().expect("clone builds a left child");
                        results.push(Term::Eq(Box::new(left), Box::new(right)));
                    }
                    Term::And(terms) => {
                        let start = results.len() - terms.len();
                        let terms = results.split_off(start);
                        results.push(Term::And(terms));
                    }
                    Term::Or(terms) => {
                        let start = results.len() - terms.len();
                        let terms = results.split_off(start);
                        results.push(Term::Or(terms));
                    }
                    Term::Not(_) => {
                        let inner = results.pop().expect("clone builds a child");
                        results.push(Term::Not(Box::new(inner)));
                    }
                    Term::Implies(_, _) => {
                        let right = results.pop().expect("clone builds a right child");
                        let left = results.pop().expect("clone builds a left child");
                        results.push(Term::Implies(Box::new(left), Box::new(right)));
                    }
                    Term::Var(_) | Term::Bool(_) | Term::Int(_) => {
                        unreachable!("leaves are not built from children")
                    }
                },
            }
        }
        results.pop().expect("clone produces one term")
    }
}

fn take_term_children(node: &mut Term, stack: &mut Vec<Term>) {
    match node {
        Term::App { args, .. } | Term::Arith { args, .. } => stack.append(args),
        Term::And(terms) | Term::Or(terms) => stack.append(terms),
        Term::Eq(left, right) | Term::Implies(left, right) => {
            let left = core::mem::replace(&mut **left, Term::Bool(false));
            let right = core::mem::replace(&mut **right, Term::Bool(false));
            stack.push(left);
            stack.push(right);
        }
        Term::Not(inner) => {
            let inner = core::mem::replace(&mut **inner, Term::Bool(false));
            stack.push(inner);
        }
        Term::Var(_) | Term::Bool(_) | Term::Int(_) => {}
    }
}

impl Drop for Term {
    fn drop(&mut self) {
        let mut stack = Vec::new();
        take_term_children(self, &mut stack);
        while let Some(mut term) = stack.pop() {
            take_term_children(&mut term, &mut stack);
        }
    }
}

enum DebugAction<'a> {
    Term(&'a Term),
    Text(&'static str),
}

impl core::fmt::Debug for Term {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let mut stack = vec![DebugAction::Term(self)];
        while let Some(action) = stack.pop() {
            match action {
                DebugAction::Text(text) => f.write_str(text)?,
                DebugAction::Term(term) => match term {
                    Term::Var(name) => write!(f, "Var({name:?})")?,
                    Term::Bool(value) => write!(f, "Bool({value:?})")?,
                    Term::Int(value) => write!(f, "Int({value:?})")?,
                    Term::App { function, args } => {
                        write!(f, "App {{ function: {function:?}, args: [")?;
                        stack.push(DebugAction::Text("] }"));
                        for (index, arg) in args.iter().enumerate().rev() {
                            stack.push(DebugAction::Term(arg));
                            if index > 0 {
                                stack.push(DebugAction::Text(", "));
                            }
                        }
                    }
                    Term::Arith { op, args } => {
                        write!(f, "Arith {{ op: {op:?}, args: [")?;
                        stack.push(DebugAction::Text("] }"));
                        for (index, arg) in args.iter().enumerate().rev() {
                            stack.push(DebugAction::Term(arg));
                            if index > 0 {
                                stack.push(DebugAction::Text(", "));
                            }
                        }
                    }
                    Term::Eq(left, right) => {
                        f.write_str("Eq(")?;
                        stack.push(DebugAction::Text(")"));
                        stack.push(DebugAction::Term(right));
                        stack.push(DebugAction::Text(", "));
                        stack.push(DebugAction::Term(left));
                    }
                    Term::And(terms) => {
                        f.write_str("And([")?;
                        stack.push(DebugAction::Text("])"));
                        for (index, item) in terms.iter().enumerate().rev() {
                            stack.push(DebugAction::Term(item));
                            if index > 0 {
                                stack.push(DebugAction::Text(", "));
                            }
                        }
                    }
                    Term::Or(terms) => {
                        f.write_str("Or([")?;
                        stack.push(DebugAction::Text("])"));
                        for (index, item) in terms.iter().enumerate().rev() {
                            stack.push(DebugAction::Term(item));
                            if index > 0 {
                                stack.push(DebugAction::Text(", "));
                            }
                        }
                    }
                    Term::Not(inner) => {
                        f.write_str("Not(")?;
                        stack.push(DebugAction::Text(")"));
                        stack.push(DebugAction::Term(inner));
                    }
                    Term::Implies(left, right) => {
                        f.write_str("Implies(")?;
                        stack.push(DebugAction::Text(")"));
                        stack.push(DebugAction::Term(right));
                        stack.push(DebugAction::Text(", "));
                        stack.push(DebugAction::Term(left));
                    }
                },
            }
        }
        Ok(())
    }
}

impl PartialEq for Term {
    fn eq(&self, other: &Self) -> bool {
        let mut stack = vec![(self, other)];
        while let Some((left, right)) = stack.pop() {
            match (left, right) {
                (Term::Var(a), Term::Var(b)) => {
                    if a != b {
                        return false;
                    }
                }
                (Term::Bool(a), Term::Bool(b)) => {
                    if a != b {
                        return false;
                    }
                }
                (Term::Int(a), Term::Int(b)) => {
                    if a != b {
                        return false;
                    }
                }
                (
                    Term::App {
                        function: f1,
                        args: a1,
                    },
                    Term::App {
                        function: f2,
                        args: a2,
                    },
                ) => {
                    if f1 != f2 || a1.len() != a2.len() {
                        return false;
                    }
                    for (a, b) in a1.iter().zip(a2) {
                        stack.push((a, b));
                    }
                }
                (Term::Arith { op: o1, args: a1 }, Term::Arith { op: o2, args: a2 }) => {
                    if o1 != o2 || a1.len() != a2.len() {
                        return false;
                    }
                    for (a, b) in a1.iter().zip(a2) {
                        stack.push((a, b));
                    }
                }
                (Term::Eq(a1, b1), Term::Eq(a2, b2))
                | (Term::Implies(a1, b1), Term::Implies(a2, b2)) => {
                    stack.push((b1, b2));
                    stack.push((a1, a2));
                }
                (Term::And(a), Term::And(b)) | (Term::Or(a), Term::Or(b)) => {
                    if a.len() != b.len() {
                        return false;
                    }
                    for (x, y) in a.iter().zip(b) {
                        stack.push((x, y));
                    }
                }
                (Term::Not(a), Term::Not(b)) => stack.push((a, b)),
                _ => return false,
            }
        }
        true
    }
}

impl Eq for Term {}

impl Hash for Term {
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        // Pre-order, depth-first, left-to-right: a node feeds its variant tag
        // and fields into the hasher before its children, and children are
        // pushed in reverse so they pop left-to-right. This order is
        // deterministic and consistent with `PartialEq`.
        let mut stack = vec![self];
        while let Some(term) = stack.pop() {
            match term {
                Term::Var(name) => {
                    0u8.hash(state);
                    name.hash(state);
                }
                Term::Bool(value) => {
                    1u8.hash(state);
                    value.hash(state);
                }
                Term::Int(value) => {
                    2u8.hash(state);
                    value.hash(state);
                }
                Term::App { function, args } => {
                    3u8.hash(state);
                    function.hash(state);
                    args.len().hash(state);
                    for arg in args.iter().rev() {
                        stack.push(arg);
                    }
                }
                Term::Arith { op, args } => {
                    4u8.hash(state);
                    arith_op_tag(*op).hash(state);
                    args.len().hash(state);
                    for arg in args.iter().rev() {
                        stack.push(arg);
                    }
                }
                Term::Eq(left, right) => {
                    5u8.hash(state);
                    stack.push(right);
                    stack.push(left);
                }
                Term::And(terms) => {
                    6u8.hash(state);
                    terms.len().hash(state);
                    for item in terms.iter().rev() {
                        stack.push(item);
                    }
                }
                Term::Or(terms) => {
                    7u8.hash(state);
                    terms.len().hash(state);
                    for item in terms.iter().rev() {
                        stack.push(item);
                    }
                }
                Term::Not(inner) => {
                    8u8.hash(state);
                    stack.push(inner);
                }
                Term::Implies(left, right) => {
                    9u8.hash(state);
                    stack.push(right);
                    stack.push(left);
                }
            }
        }
    }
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
    TermBudgetExceeded {
        nodes: usize,
    },
    ParameterShadowsDeclaration {
        parameter: String,
        declaration: String,
    },
    ReservedName {
        name: String,
    },
    DefinitionCycle {
        names: Vec<String>,
    },
    InconsistentSymbol {
        name: String,
    },
    /// The backend cannot render this obligation (for example, a sort has no
    /// target-language representation, or a term has no typed rendering).
    UnsupportedExport {
        backend: &'static str,
        reason: String,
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
            Self::TermBudgetExceeded { nodes } => {
                write!(f, "term budget exceeded: {nodes} nodes")
            }
            Self::ParameterShadowsDeclaration {
                parameter,
                declaration,
            } => write!(
                f,
                "parameter `{parameter}` shadows declaration `{declaration}`"
            ),
            Self::ReservedName { name } => {
                write!(f, "declaration name `{name}` is reserved")
            }
            Self::DefinitionCycle { names } => {
                write!(f, "definition cycle among `{}`", names.join(", "))
            }
            Self::InconsistentSymbol { name } => {
                write!(f, "inconsistent declarations of symbol `{name}`")
            }
            Self::UnsupportedExport { backend, reason } => {
                write!(
                    f,
                    "{backend} export cannot render this obligation: {reason}"
                )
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

    /// Add a declaration, interning an identical symbol declaration.
    ///
    /// Identical declarations are interned; a name declared twice with two
    /// different signatures is an error reported by [`Obligation::validate`]
    /// as [`ObligationError::DuplicateDeclaration`]. The symbol path interns
    /// by `PartialEq`; variable declarations are pushed unchanged so repeated
    /// variables remain a duplicate-declaration error. Only symbol
    /// declarations are interned.
    pub fn with_decl(mut self, declaration: Declaration) -> Self {
        match declaration {
            Declaration::Symbol(symbol) => {
                let declaration = Declaration::Symbol(symbol);
                if !self.declarations.contains(&declaration) {
                    self.declarations.push(declaration);
                }
            }
            Declaration::Variable { .. } => self.declarations.push(declaration),
        }
        self
    }

    /// Add a symbol declaration, interning an identical declaration.
    ///
    /// Identical declarations are interned; a name declared twice with two
    /// different signatures is an error reported by [`Obligation::validate`].
    /// Only symbol declarations are interned; duplicate quantified variables
    /// remain [`ObligationError::DuplicateDeclaration`].
    pub fn with_symbol(self, declaration: SymbolDeclaration) -> Self {
        self.with_decl(Declaration::Symbol(declaration))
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

    /// Return the defined symbols (those with a body) in dependency order.
    ///
    /// A definition that mentions another defined symbol comes after it; ties
    /// are broken by declaration order. A cycle of definitions is rejected
    /// with [`ObligationError::DefinitionCycle`].
    pub fn definitions_in_order(&self) -> Result<Vec<&SymbolDeclaration>, ObligationError> {
        let defined: Vec<(usize, &SymbolDeclaration)> = self
            .declarations
            .iter()
            .enumerate()
            .filter_map(|(index, declaration)| match declaration {
                Declaration::Symbol(symbol) if symbol.body.is_some() => Some((index, symbol)),
                _ => None,
            })
            .collect();
        if defined.is_empty() {
            return Ok(Vec::new());
        }
        let mut index_by_name: BTreeMap<&str, usize> = BTreeMap::new();
        for (position, (_, symbol)) in defined.iter().enumerate() {
            index_by_name.insert(symbol.name.as_str(), position);
        }
        let mut dependencies: Vec<Vec<usize>> = Vec::with_capacity(defined.len());
        for (_, symbol) in &defined {
            let mut referenced = Vec::new();
            if let Some(body) = &symbol.body {
                collect_app_functions(body, &mut referenced);
            }
            let mut indices: Vec<usize> = referenced
                .into_iter()
                .filter_map(|name| index_by_name.get(name).copied())
                .collect();
            indices.sort_unstable();
            indices.dedup();
            dependencies.push(indices);
        }
        let count = defined.len();
        let mut order = Vec::with_capacity(count);
        let mut state = candidate_state::CandidateState::new(count);
        let mut dependents: Vec<Vec<usize>> = vec![Vec::new(); count];
        for (candidate, deps) in dependencies.iter().enumerate() {
            state.set_remaining(candidate, deps.len());
            for &dependency in deps {
                work_counters::add_adjacency_visited(1);
                dependents[dependency].push(candidate);
            }
        }
        let mut ready = ready_frontier::ReadyFrontier::new();
        for candidate in 0..count {
            if state.remaining(candidate) == 0 {
                ready.insert(candidate);
            }
        }
        while let Some(candidate) = ready.pop_first() {
            state.emit(candidate);
            order.push(defined[candidate].1);
            for &dependent in &dependents[candidate] {
                work_counters::add_adjacency_visited(1);
                let pending = state.decrement_remaining(dependent);
                if pending == 0 {
                    ready.insert(dependent);
                }
            }
        }
        if order.len() != count {
            let symbols: BTreeMap<String, &SymbolDeclaration> = self
                .symbols()
                .map(|symbol| (symbol.name.clone(), symbol))
                .collect();
            check_definition_cycles(&symbols)?;
            let names = defined
                .iter()
                .enumerate()
                .filter(|(position, _)| !state.is_emitted(*position))
                .map(|(_, (_, symbol))| symbol.name.clone())
                .collect();
            return Err(ObligationError::DefinitionCycle { names });
        }
        Ok(order)
    }

    /// Validate names, uniqueness, scoping, definition cycles, symbol arities,
    /// term sorts, and the total term-node budget.
    ///
    /// Every term node counts toward [`TERM_NODE_BUDGET`]: leaves,
    /// applications, arithmetic, connectives (empty ones included, the root
    /// connective included), and quantifier-free structural nodes across
    /// declared symbol bodies, assumptions, and the conclusion.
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
            if is_reserved_name(name) {
                return Err(ObligationError::ReservedName {
                    name: name.to_string(),
                });
            }
            if variables.contains_key(name) || symbols.contains_key(name) {
                return Err(ObligationError::DuplicateDeclaration {
                    name: name.to_string(),
                });
            }
            match declaration {
                Declaration::Variable { name, sort } => {
                    ensure_nonempty_sort(sort)?;
                    variables.insert(name.clone(), sort.clone());
                }
                Declaration::Symbol(symbol) => {
                    ensure_nonempty_sort(&symbol.result)?;
                    let mut params: BTreeMap<String, Sort> = BTreeMap::new();
                    for parameter in &symbol.parameters {
                        if parameter.name.is_empty() {
                            return Err(ObligationError::EmptyName);
                        }
                        if is_reserved_name(&parameter.name) {
                            return Err(ObligationError::ReservedName {
                                name: parameter.name.clone(),
                            });
                        }
                        ensure_nonempty_sort(&parameter.sort)?;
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
            if symbol.body.is_some() {
                for parameter in &symbol.parameters {
                    if variables.contains_key(&parameter.name)
                        || symbols.contains_key(&parameter.name)
                    {
                        return Err(ObligationError::ParameterShadowsDeclaration {
                            parameter: parameter.name.clone(),
                            declaration: parameter.name.clone(),
                        });
                    }
                }
            }
        }

        let nodes = self.total_term_nodes();
        if nodes > TERM_NODE_BUDGET {
            return Err(ObligationError::TermBudgetExceeded { nodes });
        }

        check_definition_cycles(&symbols)?;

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

    fn total_term_nodes(&self) -> usize {
        let mut total = 0usize;
        for symbol in self.symbols() {
            if let Some(body) = &symbol.body {
                total = total.saturating_add(count_term_nodes(body));
            }
        }
        for assumption in &self.assumptions {
            total = total.saturating_add(count_term_nodes(assumption));
        }
        total = total.saturating_add(count_term_nodes(&self.conclusion));
        total
    }

    /// Validate the obligation and return the SHA-256 digest of its canonical
    /// encoding. An invalid obligation has no digest.
    ///
    /// Validation applies the term-node budget: every term node counts,
    /// whether leaf, application, arithmetic, or connective (empty connectives
    /// and the root connective included).
    pub fn digest(&self) -> Result<String, ObligationError> {
        self.validate()?;
        Ok(crate::hash::sha256_hex(self.canonical().as_bytes()))
    }

    /// Deterministic, tagged, length-prefixed canonical encoding, version 2.
    ///
    /// Every string is written `<len>:<bytes>` (byte length). Variables are
    /// emitted first (in declaration order), then symbols (in declaration
    /// order), then assumptions (in order), then the conclusion. An empty
    /// parameter list is rendered `()`. The encoding is total: every obligation
    /// is encoded in full — the term-node budget is a validation rule, not an
    /// encoding rule. Validation checks the budget, where every term node
    /// counts (leaves, applications, arithmetic, connectives including empty
    /// ones and the root connective).
    pub fn canonical(&self) -> String {
        let mut out = String::new();
        out.push_str("karpal-obligation 2\n");
        out.push_str("name ");
        write_name(&mut out, &self.name);
        out.push('\n');
        out.push_str("property ");
        write_name(&mut out, self.property);
        out.push('\n');
        out.push_str("origin ");
        write_name(&mut out, &self.origin.crate_name);
        out.push_str(" :: ");
        write_name(&mut out, &self.origin.item_path);
        out.push('\n');
        let tier = match self.tier {
            VerificationTier::Impossible => "Impossible",
            VerificationTier::Rare => "Rare",
            VerificationTier::Emergent => "Emergent",
            VerificationTier::External => "External",
        };
        out.push_str(&format!("tier {tier}\n"));

        for declaration in self.variables() {
            if let Declaration::Variable { name, sort } = declaration {
                out.push_str("variable ");
                write_name(&mut out, name);
                out.push_str(" : ");
                out.push_str(&format_sort(sort));
                out.push('\n');
            }
        }
        for symbol in self.symbols() {
            out.push_str("symbol ");
            write_name(&mut out, &symbol.name);
            out.push(' ');
            if symbol.parameters.is_empty() {
                out.push_str("()");
            } else {
                out.push_str("( ");
                for (index, parameter) in symbol.parameters.iter().enumerate() {
                    if index > 0 {
                        out.push_str(" , ");
                    }
                    write_name(&mut out, &parameter.name);
                    out.push_str(" : ");
                    out.push_str(&format_sort(&parameter.sort));
                }
                out.push_str(" )");
            }
            out.push_str(" : ");
            out.push_str(&format_sort(&symbol.result));
            match &symbol.body {
                None => out.push_str(" uninterpreted\n"),
                Some(body) => {
                    out.push_str(" = ");
                    out.push_str(&format_term(body));
                    out.push('\n');
                }
            }
        }
        for assumption in &self.assumptions {
            out.push_str("assume ");
            out.push_str(&format_term(assumption));
            out.push('\n');
        }
        out.push_str("conclude ");
        out.push_str(&format_term(&self.conclusion));
        out.push('\n');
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

    fn fresh_variables(symbol_names: &[String], count: usize) -> Vec<String> {
        const PREFIXES: [&str; 4] = ["x", "v", "x_", "karpal_x"];
        for prefix in PREFIXES {
            let names: Vec<String> = (0..count).map(|i| format!("{prefix}{i}")).collect();
            if names.iter().all(|name| !symbol_names.contains(name)) {
                return names;
            }
        }
        let mut offset = count;
        loop {
            let names: Vec<String> = (0..count)
                .map(|i| format!("karpal_x{}", offset + i))
                .collect();
            if names.iter().all(|name| !symbol_names.contains(name)) {
                return names;
            }
            offset += count.max(1);
        }
    }

    fn into_validated(self) -> Result<Self, ObligationError> {
        self.validate()?;
        Ok(self)
    }

    /// Build an associativity obligation: `(a ∘ b) ∘ c = a ∘ (b ∘ c)`.
    pub fn associativity(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        op: impl Into<String>,
    ) -> Self {
        let op = op.into();
        let variables = Self::fresh_variables(core::slice::from_ref(&op), 3);
        let (a, b, c) = (
            Term::var(variables[0].clone()),
            Term::var(variables[1].clone()),
            Term::var(variables[2].clone()),
        );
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
        .with_variable(variables[0].clone(), carrier.clone())
        .with_variable(variables[1].clone(), carrier.clone())
        .with_variable(variables[2].clone(), carrier)
    }

    pub fn associativity_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
        role: &str,
    ) -> Result<Self, ObligationError> {
        let op = signature.try_binary(role)?;
        Self::associativity(name, origin, signature.carrier.clone(), op).into_validated()
    }

    /// Build a commutativity obligation: `a ∘ b = b ∘ a`.
    pub fn commutativity(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        op: impl Into<String>,
    ) -> Self {
        let op = op.into();
        let variables = Self::fresh_variables(core::slice::from_ref(&op), 2);
        let (a, b) = (
            Term::var(variables[0].clone()),
            Term::var(variables[1].clone()),
        );
        let left = Term::app(op.clone(), vec![a.clone(), b.clone()]);
        let right = Term::app(op.clone(), vec![b, a]);

        Self::for_property::<IsCommutative>(
            name,
            origin,
            VerificationTier::External,
            Term::eq(left, right),
        )
        .with_symbol(Self::binary_symbol(op, &carrier))
        .with_variable(variables[0].clone(), carrier.clone())
        .with_variable(variables[1].clone(), carrier)
    }

    pub fn commutativity_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
        role: &str,
    ) -> Result<Self, ObligationError> {
        let op = signature.try_binary(role)?;
        Self::commutativity(name, origin, signature.carrier.clone(), op).into_validated()
    }

    /// Build an additive commutativity obligation: `a + b = b + a`.
    pub fn additive_commutativity(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        add: impl Into<String>,
    ) -> Self {
        let add = add.into();
        let variables = Self::fresh_variables(core::slice::from_ref(&add), 2);
        let (a, b) = (
            Term::var(variables[0].clone()),
            Term::var(variables[1].clone()),
        );
        let left = Term::app(add.clone(), vec![a.clone(), b.clone()]);
        let right = Term::app(add.clone(), vec![b, a]);

        Self::for_property::<AdditivelyCommutative>(
            name,
            origin,
            VerificationTier::External,
            Term::eq(left, right),
        )
        .with_symbol(Self::binary_symbol(add, &carrier))
        .with_variable(variables[0].clone(), carrier.clone())
        .with_variable(variables[1].clone(), carrier)
    }

    pub fn additive_commutativity_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
    ) -> Result<Self, ObligationError> {
        let add = signature.try_binary("add")?;
        Self::additive_commutativity(name, origin, signature.carrier.clone(), add).into_validated()
    }

    /// Build the two-sided identity law only: `e ∘ a = a ∧ a ∘ e = a`.
    pub fn monoid_identity(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        op: impl Into<String>,
        identity: impl Into<String>,
    ) -> Self {
        let op = op.into();
        let identity = identity.into();
        let variables = Self::fresh_variables(&[op.clone(), identity.clone()], 1);
        let e = Term::app(identity.clone(), Vec::new());
        let a = Term::var(variables[0].clone());
        let left = Term::eq(Term::app(op.clone(), vec![e.clone(), a.clone()]), a.clone());
        let right = Term::eq(Term::app(op.clone(), vec![a.clone(), e]), a);

        Self::for_property::<HasIdentity>(
            name,
            origin,
            VerificationTier::External,
            Term::and(vec![left, right]),
        )
        .with_symbol(Self::binary_symbol(op, &carrier))
        .with_symbol(Self::constant_symbol(identity, &carrier))
        .with_variable(variables[0].clone(), carrier)
    }

    pub fn monoid_identity_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
    ) -> Result<Self, ObligationError> {
        let op = signature.try_binary("combine")?;
        let identity = signature.try_constant("identity")?;
        Self::monoid_identity(name, origin, signature.carrier.clone(), op, identity)
            .into_validated()
    }

    /// Build the left identity law: `e ∘ a = a`.
    pub fn left_identity(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        op: impl Into<String>,
        identity: impl Into<String>,
    ) -> Self {
        let op = op.into();
        let identity = identity.into();
        let variables = Self::fresh_variables(&[op.clone(), identity.clone()], 1);
        let e = Term::app(identity.clone(), Vec::new());
        let a = Term::var(variables[0].clone());
        let conclusion = Term::eq(Term::app(op.clone(), vec![e, a.clone()]), a);

        Self::for_property::<HasLeftIdentity>(name, origin, VerificationTier::External, conclusion)
            .with_symbol(Self::binary_symbol(op, &carrier))
            .with_symbol(Self::constant_symbol(identity, &carrier))
            .with_variable(variables[0].clone(), carrier)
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
        Self::left_identity(name, origin, signature.carrier.clone(), op, identity).into_validated()
    }

    /// Build the right identity law: `a ∘ e = a`.
    pub fn right_identity(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        op: impl Into<String>,
        identity: impl Into<String>,
    ) -> Self {
        let op = op.into();
        let identity = identity.into();
        let variables = Self::fresh_variables(&[op.clone(), identity.clone()], 1);
        let e = Term::app(identity.clone(), Vec::new());
        let a = Term::var(variables[0].clone());
        let conclusion = Term::eq(Term::app(op.clone(), vec![a.clone(), e]), a);

        Self::for_property::<HasRightIdentity>(name, origin, VerificationTier::External, conclusion)
            .with_symbol(Self::binary_symbol(op, &carrier))
            .with_symbol(Self::constant_symbol(identity, &carrier))
            .with_variable(variables[0].clone(), carrier)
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
        Self::right_identity(name, origin, signature.carrier.clone(), op, identity).into_validated()
    }

    /// Build the left inverse law: `inverse(a) ∘ a = e`.
    ///
    /// The argument order is `(op, inverse, identity)`.
    pub fn left_inverse(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        op: impl Into<String>,
        inverse: impl Into<String>,
        identity: impl Into<String>,
    ) -> Self {
        let op = op.into();
        let inverse = inverse.into();
        let identity = identity.into();
        let variables = Self::fresh_variables(&[op.clone(), inverse.clone(), identity.clone()], 1);
        let e = Term::app(identity.clone(), Vec::new());
        let a = Term::var(variables[0].clone());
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
            .with_variable(variables[0].clone(), carrier)
    }

    pub fn left_inverse_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
    ) -> Result<Self, ObligationError> {
        let op = signature.try_binary("combine")?;
        let inverse = signature.try_unary("inverse")?;
        let identity = signature.try_constant("identity")?;
        Self::left_inverse(
            name,
            origin,
            signature.carrier.clone(),
            op,
            inverse,
            identity,
        )
        .into_validated()
    }

    /// Build the right inverse law: `a ∘ inverse(a) = e`.
    ///
    /// The argument order is `(op, inverse, identity)`.
    pub fn right_inverse(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        op: impl Into<String>,
        inverse: impl Into<String>,
        identity: impl Into<String>,
    ) -> Self {
        let op = op.into();
        let inverse = inverse.into();
        let identity = identity.into();
        let variables = Self::fresh_variables(&[op.clone(), inverse.clone(), identity.clone()], 1);
        let e = Term::app(identity.clone(), Vec::new());
        let a = Term::var(variables[0].clone());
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
            .with_variable(variables[0].clone(), carrier)
    }

    pub fn right_inverse_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
    ) -> Result<Self, ObligationError> {
        let op = signature.try_binary("combine")?;
        let inverse = signature.try_unary("inverse")?;
        let identity = signature.try_constant("identity")?;
        Self::right_inverse(
            name,
            origin,
            signature.carrier.clone(),
            op,
            inverse,
            identity,
        )
        .into_validated()
    }

    /// Build left distributivity: `a * (b + c) = a * b + a * c`.
    pub fn left_distributivity(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        add: impl Into<String>,
        mul: impl Into<String>,
    ) -> Self {
        let add = add.into();
        let mul = mul.into();
        let variables = Self::fresh_variables(&[add.clone(), mul.clone()], 3);
        let (a, b, c) = (
            Term::var(variables[0].clone()),
            Term::var(variables[1].clone()),
            Term::var(variables[2].clone()),
        );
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

        Self::for_property::<LeftDistributes>(
            name,
            origin,
            VerificationTier::External,
            Term::eq(left, right),
        )
        .with_symbol(Self::binary_symbol(add, &carrier))
        .with_symbol(Self::binary_symbol(mul, &carrier))
        .with_variable(variables[0].clone(), carrier.clone())
        .with_variable(variables[1].clone(), carrier.clone())
        .with_variable(variables[2].clone(), carrier)
    }

    pub fn left_distributivity_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
    ) -> Result<Self, ObligationError> {
        let add = signature.try_binary("add")?;
        let mul = signature.try_binary("mul")?;
        Self::left_distributivity(name, origin, signature.carrier.clone(), add, mul)
            .into_validated()
    }

    /// Build right distributivity: `(a + b) * c = a * c + b * c`.
    pub fn right_distributivity(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        add: impl Into<String>,
        mul: impl Into<String>,
    ) -> Self {
        let add = add.into();
        let mul = mul.into();
        let variables = Self::fresh_variables(&[add.clone(), mul.clone()], 3);
        let (a, b, c) = (
            Term::var(variables[0].clone()),
            Term::var(variables[1].clone()),
            Term::var(variables[2].clone()),
        );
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

        Self::for_property::<RightDistributes>(
            name,
            origin,
            VerificationTier::External,
            Term::eq(left, right),
        )
        .with_symbol(Self::binary_symbol(add, &carrier))
        .with_symbol(Self::binary_symbol(mul, &carrier))
        .with_variable(variables[0].clone(), carrier.clone())
        .with_variable(variables[1].clone(), carrier.clone())
        .with_variable(variables[2].clone(), carrier)
    }

    pub fn right_distributivity_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
    ) -> Result<Self, ObligationError> {
        let add = signature.try_binary("add")?;
        let mul = signature.try_binary("mul")?;
        Self::right_distributivity(name, origin, signature.carrier.clone(), add, mul)
            .into_validated()
    }

    /// Build left annihilation: `0 * a = 0`.
    pub fn left_annihilator(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        mul: impl Into<String>,
        zero: impl Into<String>,
    ) -> Self {
        let mul = mul.into();
        let zero = zero.into();
        let variables = Self::fresh_variables(&[mul.clone(), zero.clone()], 1);
        let z = Term::app(zero.clone(), Vec::new());
        let a = Term::var(variables[0].clone());
        let conclusion = Term::eq(Term::app(mul.clone(), vec![z.clone(), a]), z);

        Self::for_property::<LeftAnnihilates>(name, origin, VerificationTier::External, conclusion)
            .with_symbol(Self::binary_symbol(mul, &carrier))
            .with_symbol(Self::constant_symbol(zero, &carrier))
            .with_variable(variables[0].clone(), carrier)
    }

    pub fn left_annihilator_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
    ) -> Result<Self, ObligationError> {
        let mul = signature.try_binary("mul")?;
        let zero = signature.try_constant("zero")?;
        Self::left_annihilator(name, origin, signature.carrier.clone(), mul, zero).into_validated()
    }

    /// Build right annihilation: `a * 0 = 0`.
    pub fn right_annihilator(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        mul: impl Into<String>,
        zero: impl Into<String>,
    ) -> Self {
        let mul = mul.into();
        let zero = zero.into();
        let variables = Self::fresh_variables(&[mul.clone(), zero.clone()], 1);
        let z = Term::app(zero.clone(), Vec::new());
        let a = Term::var(variables[0].clone());
        let conclusion = Term::eq(Term::app(mul.clone(), vec![a, z.clone()]), z);

        Self::for_property::<RightAnnihilates>(name, origin, VerificationTier::External, conclusion)
            .with_symbol(Self::binary_symbol(mul, &carrier))
            .with_symbol(Self::constant_symbol(zero, &carrier))
            .with_variable(variables[0].clone(), carrier)
    }

    pub fn right_annihilator_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
    ) -> Result<Self, ObligationError> {
        let mul = signature.try_binary("mul")?;
        let zero = signature.try_constant("zero")?;
        Self::right_annihilator(name, origin, signature.carrier.clone(), mul, zero).into_validated()
    }

    /// Build idempotency: `a ∘ a = a`.
    pub fn idempotency(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        op: impl Into<String>,
    ) -> Self {
        let op = op.into();
        let variables = Self::fresh_variables(core::slice::from_ref(&op), 1);
        let a = Term::var(variables[0].clone());
        let conclusion = Term::eq(Term::app(op.clone(), vec![a.clone(), a.clone()]), a);

        Self::for_property::<IsIdempotent>(name, origin, VerificationTier::External, conclusion)
            .with_symbol(Self::binary_symbol(op, &carrier))
            .with_variable(variables[0].clone(), carrier)
    }

    pub fn idempotency_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
        role: &str,
    ) -> Result<Self, ObligationError> {
        let op = signature.try_binary(role)?;
        Self::idempotency(name, origin, signature.carrier.clone(), op).into_validated()
    }

    /// Build absorption: `meet(a, join(a, b)) = a ∧ join(a, meet(a, b)) = a`.
    ///
    /// When `meet` and `join` name the same operation, that one operation is
    /// declared once and absorption is stated once per side over it.
    pub fn absorption(
        name: impl Into<String>,
        origin: Origin,
        carrier: Sort,
        meet: impl Into<String>,
        join: impl Into<String>,
    ) -> Self {
        let meet = meet.into();
        let join = join.into();
        let same_operation = meet == join;
        let symbol_names = if same_operation {
            vec![meet.clone()]
        } else {
            vec![meet.clone(), join.clone()]
        };
        let variables = Self::fresh_variables(&symbol_names, 2);
        let (a, b) = (
            Term::var(variables[0].clone()),
            Term::var(variables[1].clone()),
        );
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

        let mut obligation = Self::for_property::<IsAbsorptive>(
            name,
            origin,
            VerificationTier::External,
            Term::and(vec![left, right]),
        )
        .with_symbol(Self::binary_symbol(meet, &carrier));
        if !same_operation {
            obligation = obligation.with_symbol(Self::binary_symbol(join, &carrier));
        }
        obligation
            .with_variable(variables[0].clone(), carrier.clone())
            .with_variable(variables[1].clone(), carrier)
    }

    pub fn absorption_in(
        name: impl Into<String>,
        origin: Origin,
        signature: &AlgebraicSignature,
    ) -> Result<Self, ObligationError> {
        let meet = signature.try_binary("meet")?;
        let join = signature.try_binary("join")?;
        Self::absorption(name, origin, signature.carrier.clone(), meet, join).into_validated()
    }

    /// Human-readable summary used in debugging and certificate generation.
    pub fn summary(&self) -> String {
        format!(
            "{}::{} [{}]",
            self.origin.crate_name, self.origin.item_path, self.property
        )
    }
}

/// Maximum number of term nodes in one obligation across declared symbol
/// bodies, assumptions, and the conclusion. Every term node counts: leaves,
/// applications, arithmetic, and connectives including empty `And`/`Or` and
/// the root connective.
const TERM_NODE_BUDGET: usize = 65_536;

fn write_name(out: &mut String, name: &str) {
    out.push_str(&format!("{}:{}", name.len(), name));
}

fn is_reserved_name(name: &str) -> bool {
    name == "true" || name == "false" || name.parse::<i64>().is_ok()
}

fn ensure_nonempty_sort(sort: &Sort) -> Result<(), ObligationError> {
    match sort {
        Sort::Named(name) if name.is_empty() => Err(ObligationError::EmptyName),
        _ => Ok(()),
    }
}

fn count_term_nodes(term: &Term) -> usize {
    // Every term node counts, including connectives (empty or not) and the
    // root connective.
    let mut stack = vec![term];
    let mut count = 0usize;
    while let Some(current) = stack.pop() {
        count += 1;
        match current {
            Term::Var(_) | Term::Bool(_) | Term::Int(_) => {}
            Term::App { args, .. } | Term::Arith { args, .. } => {
                for arg in args.iter().rev() {
                    stack.push(arg);
                }
            }
            Term::Eq(left, right) | Term::Implies(left, right) => {
                stack.push(right);
                stack.push(left);
            }
            Term::And(terms) | Term::Or(terms) => {
                for item in terms.iter().rev() {
                    stack.push(item);
                }
            }
            Term::Not(inner) => stack.push(inner),
        }
    }
    count
}

fn collect_app_functions<'a>(term: &'a Term, out: &mut Vec<&'a str>) {
    let mut stack = vec![term];
    while let Some(current) = stack.pop() {
        match current {
            Term::Var(_) | Term::Bool(_) | Term::Int(_) => {}
            Term::App { function, args } => {
                out.push(function.as_str());
                stack.extend(args.iter());
            }
            Term::Arith { args, .. } => stack.extend(args.iter()),
            Term::Eq(left, right) | Term::Implies(left, right) => {
                stack.push(right);
                stack.push(left);
            }
            Term::And(terms) | Term::Or(terms) => stack.extend(terms.iter()),
            Term::Not(inner) => stack.push(inner),
        }
    }
}

mod adjacency {
    #[cfg(not(feature = "std"))]
    use alloc::vec::Vec;
    use core::{fmt, slice};
    #[cfg(feature = "std")]
    use std::vec::Vec;

    use super::work_counters;

    pub(super) struct Entry<'a> {
        name: &'a str,
    }

    impl<'a> Entry<'a> {
        pub(super) fn name(&self) -> &'a str {
            self.name
        }
    }

    impl Clone for Entry<'_> {
        fn clone(&self) -> Self {
            work_counters::add_adjacency_copied(1);
            Self { name: self.name }
        }
    }

    impl fmt::Display for Entry<'_> {
        fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            work_counters::add_adjacency_copied(1);
            formatter.write_str(self.name)
        }
    }

    pub(super) struct Iter<'list, 'a> {
        inner: slice::Iter<'list, Entry<'a>>,
    }

    impl<'list, 'a> Iterator for Iter<'list, 'a> {
        type Item = &'list Entry<'a>;

        fn next(&mut self) -> Option<Self::Item> {
            self.inner.next().inspect(|_| {
                work_counters::add_adjacency_visited(1);
            })
        }
    }

    #[derive(Default)]
    pub(super) struct AdjacencyList<'a> {
        entries: Vec<Entry<'a>>,
    }

    impl<'a> AdjacencyList<'a> {
        pub(super) fn new(entries: Vec<&'a str>) -> Self {
            Self {
                entries: entries.into_iter().map(|name| Entry { name }).collect(),
            }
        }

        pub(super) fn get(&self, index: usize) -> Option<&Entry<'a>> {
            self.entries.get(index).inspect(|_| {
                work_counters::add_adjacency_visited(1);
            })
        }

        #[allow(dead_code)]
        pub(super) fn iter(&self) -> Iter<'_, 'a> {
            Iter {
                inner: self.entries.iter(),
            }
        }
    }

    impl Clone for AdjacencyList<'_> {
        fn clone(&self) -> Self {
            Self {
                entries: self.entries.clone(),
            }
        }
    }
}

fn check_definition_cycles(
    symbols: &BTreeMap<String, &SymbolDeclaration>,
) -> Result<(), ObligationError> {
    let mut edges: BTreeMap<&str, adjacency::AdjacencyList<'_>> = BTreeMap::new();
    for (name, symbol) in symbols {
        if symbol.body.is_some() {
            let mut referenced = Vec::new();
            if let Some(body) = &symbol.body {
                collect_app_functions(body, &mut referenced);
            }
            referenced.retain(|target| {
                symbols
                    .get(*target)
                    .is_some_and(|declaration| declaration.body.is_some())
            });
            referenced.sort();
            referenced.dedup();
            edges.insert(name.as_str(), adjacency::AdjacencyList::new(referenced));
        }
    }

    let mut color: BTreeMap<&str, u8> = BTreeMap::new();
    for start in edges.keys().copied() {
        if color.get(start).copied().unwrap_or(0) != 0 {
            continue;
        }
        color.insert(start, 1);
        let mut path: Vec<&str> = vec![start];
        let mut stack: Vec<(&str, usize)> = vec![(start, 0)];
        while let Some((name, next_index)) = stack.last_mut() {
            let name = *name;
            let next_index = *next_index;
            let child = edges
                .get(name)
                .and_then(|children| children.get(next_index));
            if let Some(child) = child {
                if let Some(frame) = stack.last_mut() {
                    frame.1 += 1;
                }
                let child = child.name();
                match color.get(child).copied().unwrap_or(0) {
                    1 => {
                        let position = path.iter().position(|item| *item == child).unwrap_or(0);
                        let mut names: Vec<String> = path[position..]
                            .iter()
                            .map(|item| (*item).to_string())
                            .collect();
                        names.sort();
                        return Err(ObligationError::DefinitionCycle { names });
                    }
                    0 => {
                        color.insert(child, 1);
                        path.push(child);
                        stack.push((child, 0));
                    }
                    _ => {}
                }
            } else {
                color.insert(name, 2);
                stack.pop();
                path.pop();
            }
        }
    }
    Ok(())
}

fn format_sort(sort: &Sort) -> String {
    match sort {
        Sort::Bool => "Bool".to_string(),
        Sort::Int => "Int".to_string(),
        Sort::Real => "Real".to_string(),
        Sort::Named(name) => format!("(named {})", render_name(name)),
    }
}

fn render_name(name: &str) -> String {
    format!("{}:{}", name.len(), name)
}

enum RenderAction<'a> {
    Term(&'a Term),
    Static(&'static str),
    Owned(String),
}

fn format_term(term: &Term) -> String {
    let mut out = String::new();
    let mut stack: Vec<RenderAction<'_>> = vec![RenderAction::Term(term)];
    while let Some(action) = stack.pop() {
        match action {
            RenderAction::Static(text) => out.push_str(text),
            RenderAction::Owned(text) => out.push_str(&text),
            RenderAction::Term(current) => match current {
                Term::Var(name) => {
                    out.push_str("(var ");
                    write_name(&mut out, name);
                    out.push(')');
                }
                Term::Bool(value) => {
                    out.push_str(if *value {
                        "(bool true)"
                    } else {
                        "(bool false)"
                    });
                }
                Term::Int(value) => out.push_str(&format!("(int {value})")),
                Term::App { function, args } => {
                    stack.push(RenderAction::Static(")"));
                    for arg in args.iter().rev() {
                        stack.push(RenderAction::Term(arg));
                        stack.push(RenderAction::Static(" "));
                    }
                    stack.push(RenderAction::Owned(format!(" {}", args.len())));
                    stack.push(RenderAction::Owned(render_name(function)));
                    stack.push(RenderAction::Static("(app "));
                }
                Term::Arith { op, args } => {
                    let symbol = match op {
                        ArithOp::Add => "+",
                        ArithOp::Sub => "-",
                        ArithOp::Mul => "*",
                        ArithOp::Neg => "neg",
                    };
                    stack.push(RenderAction::Static(")"));
                    for arg in args.iter().rev() {
                        stack.push(RenderAction::Term(arg));
                        stack.push(RenderAction::Static(" "));
                    }
                    stack.push(RenderAction::Owned(format!("(arith {symbol}")));
                }
                Term::Eq(left, right) => {
                    stack.push(RenderAction::Static(")"));
                    stack.push(RenderAction::Term(right));
                    stack.push(RenderAction::Static(" "));
                    stack.push(RenderAction::Term(left));
                    stack.push(RenderAction::Static("(= "));
                }
                Term::And(terms) => {
                    stack.push(RenderAction::Static(")"));
                    for item in terms.iter().rev() {
                        stack.push(RenderAction::Term(item));
                        stack.push(RenderAction::Static(" "));
                    }
                    stack.push(RenderAction::Owned(format!("(and {}", terms.len())));
                }
                Term::Or(terms) => {
                    stack.push(RenderAction::Static(")"));
                    for item in terms.iter().rev() {
                        stack.push(RenderAction::Term(item));
                        stack.push(RenderAction::Static(" "));
                    }
                    stack.push(RenderAction::Owned(format!("(or {}", terms.len())));
                }
                Term::Not(inner) => {
                    stack.push(RenderAction::Static(")"));
                    stack.push(RenderAction::Term(inner));
                    stack.push(RenderAction::Static("(not "));
                }
                Term::Implies(lhs, rhs) => {
                    stack.push(RenderAction::Static(")"));
                    stack.push(RenderAction::Term(rhs));
                    stack.push(RenderAction::Static(" "));
                    stack.push(RenderAction::Term(lhs));
                    stack.push(RenderAction::Static("(=> "));
                }
            },
        }
    }
    out
}

enum InferStep<'a> {
    Eval(&'a Term),
    FinishApp {
        args: &'a [Term],
        parameters: &'a [Parameter],
        result: Sort,
    },
    FinishArith {
        term: &'a Term,
    },
    FinishEq {
        term: &'a Term,
    },
    FinishBoolNary {
        terms: &'a [Term],
    },
    FinishNot {
        term: &'a Term,
    },
    FinishImplies {
        lhs: &'a Term,
        rhs: &'a Term,
    },
}

fn pop_sorts(values: &mut Vec<Sort>, count: usize) -> Vec<Sort> {
    let start = values.len().saturating_sub(count);
    values.split_off(start)
}

fn infer_sort(
    term: &Term,
    variables: &BTreeMap<String, Sort>,
    parameters: Option<&BTreeMap<String, Sort>>,
    symbols: &BTreeMap<String, &SymbolDeclaration>,
) -> Result<Sort, ObligationError> {
    let mut steps: Vec<InferStep<'_>> = vec![InferStep::Eval(term)];
    let mut values: Vec<Sort> = Vec::new();
    while let Some(step) = steps.pop() {
        match step {
            InferStep::Eval(current) => match current {
                Term::Var(name) => {
                    let found = match parameters {
                        Some(params) => params.get(name),
                        None => variables.get(name),
                    };
                    values.push(found.cloned().ok_or_else(|| {
                        ObligationError::UndeclaredVariable { name: name.clone() }
                    })?);
                }
                Term::Bool(_) => values.push(Sort::Bool),
                Term::Int(_) => values.push(Sort::Int),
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
                    steps.push(InferStep::FinishApp {
                        args,
                        parameters: &symbol.parameters,
                        result: symbol.result.clone(),
                    });
                    for arg in args.iter().rev() {
                        steps.push(InferStep::Eval(arg));
                    }
                }
                Term::Arith { op, args } => {
                    let (expected, symbol) = match op {
                        ArithOp::Neg => (1, "neg"),
                        ArithOp::Add => (2, "+"),
                        ArithOp::Sub => (2, "-"),
                        ArithOp::Mul => (2, "*"),
                    };
                    if args.len() != expected {
                        return Err(ObligationError::ArityMismatch {
                            symbol: symbol.to_string(),
                            expected,
                            found: args.len(),
                        });
                    }
                    steps.push(InferStep::FinishArith { term: current });
                    for arg in args.iter().rev() {
                        steps.push(InferStep::Eval(arg));
                    }
                }
                Term::Eq(left, right) => {
                    steps.push(InferStep::FinishEq { term: current });
                    steps.push(InferStep::Eval(right));
                    steps.push(InferStep::Eval(left));
                }
                Term::And(terms) | Term::Or(terms) => {
                    steps.push(InferStep::FinishBoolNary { terms });
                    for item in terms.iter().rev() {
                        steps.push(InferStep::Eval(item));
                    }
                }
                Term::Not(inner) => {
                    steps.push(InferStep::FinishNot { term: current });
                    steps.push(InferStep::Eval(inner));
                }
                Term::Implies(lhs, rhs) => {
                    steps.push(InferStep::FinishImplies { lhs, rhs });
                    steps.push(InferStep::Eval(rhs));
                    steps.push(InferStep::Eval(lhs));
                }
            },
            InferStep::FinishApp {
                args,
                parameters,
                result,
            } => {
                let arg_sorts = pop_sorts(&mut values, args.len());
                for (index, (found, parameter)) in
                    arg_sorts.into_iter().zip(parameters.iter()).enumerate()
                {
                    if found != parameter.sort {
                        return Err(ObligationError::SortMismatch {
                            term: format_term(&args[index]),
                            expected: format_sort(&parameter.sort),
                            found: format_sort(&found),
                        });
                    }
                }
                values.push(result);
            }
            InferStep::FinishArith { term } => {
                let args = match term {
                    Term::Arith { args, .. } => args.len(),
                    _ => 0,
                };
                let arg_sorts = pop_sorts(&mut values, args);
                let mut result: Option<Sort> = None;
                for found in arg_sorts {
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
                values.push(result.unwrap_or(Sort::Int));
            }
            InferStep::FinishEq { term } => {
                let right = values.pop().unwrap_or(Sort::Int);
                let left = values.pop().unwrap_or(Sort::Int);
                if left != right {
                    return Err(ObligationError::SortMismatch {
                        term: format_term(term),
                        expected: format_sort(&left),
                        found: format_sort(&right),
                    });
                }
                values.push(Sort::Bool);
            }
            InferStep::FinishBoolNary { terms } => {
                let term_sorts = pop_sorts(&mut values, terms.len());
                for (index, found) in term_sorts.into_iter().enumerate() {
                    if found != Sort::Bool {
                        return Err(ObligationError::SortMismatch {
                            term: format_term(&terms[index]),
                            expected: "Bool".to_string(),
                            found: format_sort(&found),
                        });
                    }
                }
                values.push(Sort::Bool);
            }
            InferStep::FinishNot { term } => {
                let found = values.pop().unwrap_or(Sort::Int);
                if found != Sort::Bool {
                    return Err(ObligationError::SortMismatch {
                        term: format_term(term),
                        expected: "Bool".to_string(),
                        found: format_sort(&found),
                    });
                }
                values.push(Sort::Bool);
            }
            InferStep::FinishImplies { lhs, rhs } => {
                let right = values.pop().unwrap_or(Sort::Int);
                let left = values.pop().unwrap_or(Sort::Int);
                for (item, found) in [(lhs, left), (rhs, right)] {
                    if found != Sort::Bool {
                        return Err(ObligationError::SortMismatch {
                            term: format_term(item),
                            expected: "Bool".to_string(),
                            found: format_sort(&found),
                        });
                    }
                }
                values.push(Sort::Bool);
            }
        }
    }
    values.pop().ok_or(ObligationError::EmptyName)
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

        assert_eq!(obligation.property, HasIdentity::NAME);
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

    #[test]
    fn definitions_in_order_breaks_ties_by_declaration_order() {
        let law = |name: &str, first: &str, second: &str| {
            Obligation::for_property::<IsAssociative>(
                name,
                Origin::new("karpal-verify", "ties"),
                VerificationTier::External,
                Term::eq(Term::var(first), Term::var(second)),
            )
            .with_symbol(SymbolDeclaration::constant_defined(
                first,
                Sort::Int,
                Term::int(1),
            ))
            .with_symbol(SymbolDeclaration::constant_defined(
                second,
                Sort::Int,
                Term::int(2),
            ))
        };
        let names = |obligation: &Obligation| -> Vec<String> {
            obligation
                .definitions_in_order()
                .expect("acyclic")
                .into_iter()
                .map(|symbol| symbol.name.clone())
                .collect()
        };
        // Two independent definitions: no dependency either way, so the
        // order is the declaration order, whichever it is.
        assert_eq!(
            names(&law("ab", "a", "b")),
            vec!["a".to_string(), "b".to_string()]
        );
        assert_eq!(
            names(&law("ba", "b", "a")),
            vec!["b".to_string(), "a".to_string()]
        );
    }

    #[test]
    fn definitions_in_order_is_a_topological_order() {
        let obligation = Obligation::for_property::<IsAssociative>(
            "order",
            Origin::new("karpal-verify-tests", "definitions_in_order"),
            VerificationTier::External,
            Term::eq(Term::app("a", []), Term::int(1)),
        )
        .with_symbol(SymbolDeclaration::constant_defined(
            "a",
            Sort::Int,
            Term::app("b", []),
        ))
        .with_symbol(SymbolDeclaration::constant_defined(
            "b",
            Sort::Int,
            Term::int(1),
        ));
        assert_eq!(obligation.validate(), Ok(()));
        let names: Vec<&str> = obligation
            .definitions_in_order()
            .expect("acyclic definitions should order")
            .into_iter()
            .map(|symbol| symbol.name.as_str())
            .collect();
        assert_eq!(names, vec!["b", "a"]);

        // Declaration-order ties: `z` is declared before `a` and neither
        // depends on the other, so `z` must stay first.
        let tied = Obligation::for_property::<IsAssociative>(
            "ties",
            Origin::new("karpal-verify-tests", "definitions_in_order"),
            VerificationTier::External,
            Term::bool(true),
        )
        .with_symbol(SymbolDeclaration::constant_defined(
            "z",
            Sort::Int,
            Term::int(1),
        ))
        .with_symbol(SymbolDeclaration::constant_defined(
            "a",
            Sort::Int,
            Term::int(2),
        ));
        assert_eq!(tied.validate(), Ok(()));
        let tied_names: Vec<&str> = tied
            .definitions_in_order()
            .expect("acyclic definitions should order")
            .into_iter()
            .map(|symbol| symbol.name.as_str())
            .collect();
        assert_eq!(tied_names, vec!["z", "a"]);

        let cyclic = Obligation::for_property::<IsAssociative>(
            "cycle",
            Origin::new("karpal-verify-tests", "definitions_in_order"),
            VerificationTier::External,
            Term::bool(true),
        )
        .with_symbol(SymbolDeclaration::constant_defined(
            "k",
            Sort::Int,
            Term::app("j", []),
        ))
        .with_symbol(SymbolDeclaration::constant_defined(
            "j",
            Sort::Int,
            Term::app("k", []),
        ));
        assert_eq!(
            cyclic.definitions_in_order().map(|symbols| symbols.len()),
            Err(ObligationError::DefinitionCycle {
                names: vec!["j".to_string(), "k".to_string()],
            })
        );
    }

    #[cfg(feature = "std")]
    struct WorkRow {
        path: &'static str,
        n: usize,
        candidate: usize,
        candidate_state: usize,
        frontier: usize,
        adjacency: usize,
        copied: usize,
        visited: usize,
    }

    #[cfg(feature = "std")]
    fn work_bound(n: usize, factor: usize) -> usize {
        let ceil_log = (usize::BITS - n.leading_zeros()) as usize;
        factor * n * ceil_log + 1024
    }

    #[cfg(feature = "std")]
    fn plain_work_obligation(n: usize) -> Obligation {
        let declarations = (0..n)
            .map(|index| {
                Declaration::Symbol(SymbolDeclaration::constant_defined(
                    format!("v{index}"),
                    Sort::Bool,
                    Term::bool(true),
                ))
            })
            .collect();
        Obligation {
            name: "law".to_string(),
            property: "p",
            declarations,
            assumptions: Vec::new(),
            conclusion: Term::bool(true),
            origin: Origin::new("karpal-verify-tests", "allocation_work"),
            tier: VerificationTier::External,
        }
    }

    #[cfg(feature = "std")]
    fn wide_work_obligation(n: usize) -> Obligation {
        let mut obligation = plain_work_obligation(n);
        let body = Term::And(
            (0..n)
                .map(|index| Term::app(format!("v{index}"), []))
                .collect(),
        );
        obligation
            .declarations
            .push(Declaration::Symbol(SymbolDeclaration::constant_defined(
                "wide",
                Sort::Bool,
                body,
            )));
        obligation
    }

    #[cfg(feature = "std")]
    fn parameterized_work_obligation(n: usize) -> Obligation {
        let declarations = (0..n)
            .map(|index| {
                Declaration::Symbol(SymbolDeclaration::function_defined(
                    format!("f{index}"),
                    vec![Parameter {
                        name: "x".to_string(),
                        sort: Sort::Int,
                    }],
                    Sort::Int,
                    Term::var("x"),
                ))
            })
            .collect();
        Obligation {
            name: "law".to_string(),
            property: "p",
            declarations,
            assumptions: Vec::new(),
            conclusion: Term::bool(true),
            origin: Origin::new("karpal-verify-tests", "allocation_work"),
            tier: VerificationTier::External,
        }
    }

    #[cfg(feature = "std")]
    fn capture_work_row(path: &'static str, n: usize, run: impl FnOnce()) -> WorkRow {
        work_counters::reset();
        run();
        let candidate_state = work_counters::candidate_state_inspections();
        let frontier = work_counters::frontier_inspections();
        WorkRow {
            path,
            n,
            candidate: work_counters::candidate_inspections(),
            candidate_state,
            frontier,
            adjacency: work_counters::adjacency_entries(),
            copied: work_counters::adjacency_copied(),
            visited: work_counters::adjacency_visited(),
        }
    }

    #[cfg(feature = "std")]
    fn required_candidate_work(path: &str, n: usize) -> usize {
        match path {
            "plain_order" | "kani_ops" | "parameterized_order" | "parameterized_kani_ops" => n,
            "wide_order" => 2 * n + 1,
            _ => 0,
        }
    }

    #[cfg(feature = "std")]
    fn required_frontier_work(path: &str, n: usize) -> usize {
        match path {
            "plain_order" | "kani_ops" | "parameterized_order" | "parameterized_kani_ops" => n,
            "wide_order" => n + 1,
            _ => 0,
        }
    }

    #[cfg(feature = "std")]
    fn required_adjacency_work(path: &str, n: usize) -> usize {
        match path {
            "wide_validate" => n,
            "wide_order" => 2 * n,
            _ => 0,
        }
    }

    #[cfg(feature = "std")]
    fn required_visited_work(path: &str, n: usize) -> usize {
        required_adjacency_work(path, n)
    }

    #[cfg(feature = "std")]
    fn print_and_assert_work_rows(rows: &[WorkRow]) {
        for row in rows {
            println!(
                "U35-OPS|path={}|n={}|candidate={}|candidate_state={}|frontier={}|adjacency={}|copied={}|visited={}|bound_candidate={}|bound_adjacency={}",
                row.path,
                row.n,
                row.candidate,
                row.candidate_state,
                row.frontier,
                row.adjacency,
                row.copied,
                row.visited,
                work_bound(row.n, 32),
                work_bound(row.n, 8),
            );
        }
        for row in rows {
            let candidate_bound = work_bound(row.n, 32);
            let adjacency_bound = work_bound(row.n, 8);
            let required_candidate = required_candidate_work(row.path, row.n);
            let required_frontier = required_frontier_work(row.path, row.n);
            let required_adjacency = required_adjacency_work(row.path, row.n);
            let required_visited = required_visited_work(row.path, row.n);
            assert_eq!(
                row.candidate,
                row.candidate_state + row.frontier,
                "{} n={} candidate_inspections must equal candidate_state plus frontier",
                row.path,
                row.n
            );
            assert!(
                row.candidate_state >= required_candidate,
                "{} n={} candidate_state_inspections={} below required {}",
                row.path,
                row.n,
                row.candidate_state,
                required_candidate
            );
            assert!(
                row.frontier >= required_frontier,
                "{} n={} frontier_inspections={} below required {}",
                row.path,
                row.n,
                row.frontier,
                required_frontier
            );
            assert!(
                row.candidate >= required_candidate + required_frontier,
                "{} n={} candidate_inspections={} below required {}",
                row.path,
                row.n,
                row.candidate,
                required_candidate + required_frontier
            );
            assert!(
                row.adjacency >= required_adjacency,
                "{} n={} adjacency_entries={} below required {}",
                row.path,
                row.n,
                row.adjacency,
                required_adjacency
            );
            assert!(
                row.visited >= required_visited,
                "{} n={} visited={} below required {}",
                row.path,
                row.n,
                row.visited,
                required_visited
            );
            assert_eq!(
                row.adjacency,
                row.copied + row.visited,
                "{} n={} adjacency_entries must equal copied plus visited",
                row.path,
                row.n
            );
            assert!(
                row.candidate <= candidate_bound,
                "{} n={} candidate_inspections={} exceeds {}",
                row.path,
                row.n,
                row.candidate,
                candidate_bound
            );
            assert!(
                row.adjacency <= adjacency_bound,
                "{} n={} adjacency_entries={} exceeds {}",
                row.path,
                row.n,
                row.adjacency,
                adjacency_bound
            );
            assert_eq!(
                row.copied, 0,
                "{} n={} copied {} adjacency entries; a borrowed traversal must copy none",
                row.path, row.n, row.copied
            );
        }
    }

    #[cfg(feature = "std")]
    #[test]
    fn validation_and_kani_work_is_bounded_by_n_log_n() {
        let mut rows = Vec::new();
        for n in [128usize, 512, 2048] {
            let plain = plain_work_obligation(n);
            rows.push(capture_work_row("plain_validate", n, || {
                assert_eq!(plain.validate(), Ok(()));
            }));
            let wide = wide_work_obligation(n);
            rows.push(capture_work_row("wide_validate", n, || {
                assert_eq!(wide.validate(), Ok(()));
            }));
            rows.push(capture_work_row("plain_order", n, || {
                let ordered = plain
                    .definitions_in_order()
                    .expect("plain definitions order");
                assert_eq!(ordered.len(), n);
            }));
            rows.push(capture_work_row("wide_order", n, || {
                let ordered = wide.definitions_in_order().expect("wide definitions order");
                assert_eq!(ordered.len(), n + 1);
            }));
            rows.push(capture_work_row("kani_ops", n, || {
                let harness =
                    crate::export_kani_harness(&plain).expect("plain Kani export succeeds");
                assert!(!harness.source.is_empty());
            }));
        }
        print_and_assert_work_rows(&rows);
    }

    #[cfg(feature = "std")]
    #[test]
    fn parameterized_definition_work_is_bounded() {
        let mut rows = Vec::new();
        for n in [128usize, 512, 2048] {
            let parameterized = parameterized_work_obligation(n);
            rows.push(capture_work_row("parameterized_order", n, || {
                let ordered = parameterized
                    .definitions_in_order()
                    .expect("parameterized definitions order");
                assert_eq!(ordered.len(), n);
            }));
            rows.push(capture_work_row("parameterized_kani_ops", n, || {
                let harness = crate::export_kani_harness(&parameterized)
                    .expect("parameterized Kani export succeeds");
                assert!(!harness.source.is_empty());
            }));
        }
        print_and_assert_work_rows(&rows);
    }

    #[cfg(feature = "std")]
    #[test]
    fn candidate_state_and_ready_frontier_probes_work_is_bounded_exactly() {
        work_counters::reset();
        let mut state = super::candidate_state::CandidateState::new(2);
        state.set_remaining(0, 2);
        assert_eq!(work_counters::candidate_state_inspections(), 0);
        assert_eq!(state.remaining(0), 2);
        assert_eq!(
            work_counters::candidate_state_inspections(),
            1,
            "remaining must record exactly one candidate-state probe"
        );
        assert_eq!(state.decrement_remaining(0), 1);
        assert_eq!(
            work_counters::candidate_state_inspections(),
            2,
            "decrement_remaining must record exactly one candidate-state probe"
        );
        state.emit(1);
        assert_eq!(
            work_counters::candidate_state_inspections(),
            2,
            "emit is a mutation, not a candidate-state probe"
        );
        assert!(!state.is_emitted(0));
        assert_eq!(
            work_counters::candidate_state_inspections(),
            3,
            "is_emitted must record exactly one candidate-state probe"
        );
        assert!(state.is_emitted(1));
        assert_eq!(work_counters::candidate_state_inspections(), 4);

        work_counters::reset();
        let mut frontier = super::ready_frontier::ReadyFrontier::new();
        for candidate in 0..4 {
            frontier.insert(candidate);
        }
        assert_eq!(work_counters::frontier_inspections(), 0);
        assert!(frontier.contains(&2));
        assert_eq!(
            work_counters::frontier_inspections(),
            1,
            "contains must record exactly one frontier probe"
        );
        assert_eq!(frontier.pop_first(), Some(0));
        assert_eq!(
            work_counters::frontier_inspections(),
            2,
            "pop_first must record exactly one frontier probe"
        );
        assert!(frontier.remove(&1));
        assert_eq!(
            work_counters::frontier_inspections(),
            3,
            "remove hit must record exactly one frontier probe"
        );
        assert!(!frontier.remove(&1));
        assert_eq!(
            work_counters::frontier_inspections(),
            4,
            "remove miss must record exactly one frontier probe"
        );
        assert_eq!(frontier.take(&2), Some(2));
        assert_eq!(
            work_counters::frontier_inspections(),
            5,
            "take hit must record exactly one frontier probe"
        );
        assert_eq!(frontier.take(&2), None);
        assert_eq!(
            work_counters::frontier_inspections(),
            6,
            "take miss must record exactly one frontier probe"
        );

        work_counters::reset();
        let mut frontier = super::ready_frontier::ReadyFrontier::new();
        for candidate in 0..4 {
            frontier.insert(candidate);
        }
        assert_eq!(frontier.iter().find(|&&candidate| candidate == 2), Some(&2));
        assert_eq!(
            work_counters::frontier_inspections(),
            3,
            "iter().find must count each probed frontier candidate"
        );
        assert_eq!(
            frontier
                .iter()
                .find_map(|&candidate| (candidate == 3).then_some(candidate)),
            Some(3)
        );
        assert_eq!(
            work_counters::frontier_inspections(),
            7,
            "iter().find_map must count each probed frontier candidate"
        );

        work_counters::reset();
        let state = super::candidate_state::CandidateState::new(1);
        assert!(!state.is_emitted(0));
        let mut frontier = super::ready_frontier::ReadyFrontier::new();
        frontier.insert(0);
        assert_eq!(frontier.pop_first(), Some(0));
        assert_eq!(work_counters::candidate_state_inspections(), 1);
        assert_eq!(work_counters::frontier_inspections(), 1);
        assert_eq!(
            work_counters::candidate_inspections(),
            2,
            "total candidate inspections must add state and frontier counters"
        );
    }

    #[cfg(feature = "std")]
    #[test]
    fn adjacency_copies_are_counted_per_element() {
        let list = super::adjacency::AdjacencyList::new(vec!["a", "b", "c"]);

        work_counters::reset();
        let shallow_entries: Vec<_> = list.iter().cloned().collect();
        let shallow: Vec<&str> = shallow_entries.iter().map(|entry| entry.name()).collect();
        assert_eq!(shallow, vec!["a", "b", "c"]);
        assert_eq!(
            work_counters::adjacency_copied(),
            3,
            "shallow reference copies must count each element"
        );
        assert_eq!(
            work_counters::adjacency_visited(),
            3,
            "iterating entries must count each visited adjacency element"
        );

        work_counters::reset();
        let deep: Vec<String> = list.iter().map(|entry| entry.to_string()).collect();
        assert_eq!(
            deep,
            vec!["a".to_string(), "b".to_string(), "c".to_string()]
        );
        assert_eq!(
            work_counters::adjacency_copied(),
            3,
            "deep string copies must count each element"
        );

        work_counters::reset();
        let cloned = list.clone();
        assert_eq!(work_counters::adjacency_copied(), 3);
        assert_eq!(cloned.get(1).map(|entry| entry.name()), Some("b"));
        assert_eq!(work_counters::adjacency_visited(), 1);
    }
}
