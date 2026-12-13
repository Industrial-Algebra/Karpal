// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use core::marker::PhantomData;

/// Witness that justification `Via` validates rewriting `Lhs` to `Rhs`.
///
/// Types implementing this trait declare which algebraic identities
/// are valid rewrite steps.
/// # Safety
///
/// Implementing `Justifies<Lhs, Rhs>` asserts that `Lhs` and `Rhs` are
/// semantically equivalent under the justification rule `Self`.
pub unsafe trait Justifies<Lhs, Rhs> {}

/// Witness that type-level expression `Lhs` equals `Rhs`,
/// justified by rule `Via`.
///
/// `Rewrite` is a zero-sized type — it carries no data, only
/// type-level evidence that an algebraic identity has been invoked.
///
/// # Example
///
/// ```
/// use karpal_proof::rewrite::*;
///
/// // Create a rewrite justified by associativity
/// let step: Rewrite<AssocLeft, AssocRight, ByAssociativity> =
///     Rewrite::witness();
///
/// // Reverse it
/// let _back: Rewrite<AssocRight, AssocLeft, BySymmetry<ByAssociativity>> =
///     step.sym();
/// ```
pub struct Rewrite<Lhs, Rhs, Via> {
    _phantom: PhantomData<(Lhs, Rhs, Via)>,
}

impl<Lhs, Rhs, Via> Rewrite<Lhs, Rhs, Via> {
    /// Construct a rewrite witness.
    ///
    /// Only compiles if `Via: Justifies<Lhs, Rhs>`.
    pub fn witness() -> Self
    where
        Via: Justifies<Lhs, Rhs>,
    {
        Rewrite {
            _phantom: PhantomData,
        }
    }

    /// Reverse: if `Lhs = Rhs` then `Rhs = Lhs`.
    pub fn sym(self) -> Rewrite<Rhs, Lhs, BySymmetry<Via>> {
        Rewrite {
            _phantom: PhantomData,
        }
    }

    /// Chain: if `Lhs = Mid` (via self) and `Mid = Rhs2` (via next),
    /// then `Lhs = Rhs2`.
    ///
    /// The `Rhs` of the first rewrite must be the same type as the
    /// `Lhs` (i.e., `Mid`) of the second. This is enforced by sharing
    /// the type parameter `Rhs`/`Mid`.
    pub fn then<Rhs2, V2>(
        self,
        _next: Rewrite<Rhs, Rhs2, V2>,
    ) -> Rewrite<Lhs, Rhs2, ByTransitivity<Via, V2, Rhs>> {
        Rewrite {
            _phantom: PhantomData,
        }
    }
}

/// A rewrite witnessed by **runtime evidence** rather than by a law.
///
/// `Rewrite` is a zero-sized type: its justification is a law `Via:
/// Justifies<Lhs, Rhs>` that holds for every instantiation, so
/// [`Rewrite::witness`] needs no value. Some justifications are not laws but
/// *checks that ran* — a diagram normalization, a prover discharge. Those
/// cannot be zero-sized: the evidence is a value, and the only way to obtain
/// the rewrite is to hold it.
///
/// `CheckedRewrite<E, Lhs, Rhs, Via>` carries that value. It has no `witness()`
/// constructor; it is built only by [`CheckedRewrite::new`], which requires
/// the evidence. Use it with a rule type `E` that is otherwise unnameable
/// (a private token in the checking module), so that downstream code can
/// annotate a rewrite's type without being able to mint one.
///
/// The rule type `Via` should be unnameable downstream (a sealed token), so
/// the rewrite can be annotated but never minted without the evidence.
///
/// For composition with law-justified [`Rewrite`]s, convert with
/// [`CheckedRewrite::assume`], which discards the evidence and is therefore
/// an explicitly `unsafe` trust decision.
pub struct CheckedRewrite<E, Lhs, Rhs, Via> {
    evidence: E,
    _phantom: PhantomData<(Lhs, Rhs, Via)>,
}

impl<E, Lhs, Rhs, Via> CheckedRewrite<E, Lhs, Rhs, Via> {
    /// Witness `Lhs == Rhs` from evidence `evidence`.
    ///
    /// The caller's contract: `evidence` was produced by checking `Lhs == Rhs`
    /// (a normalization that matched, a prover that succeeded). This is the
    /// evidence boundary for runtime-checked rules.
    pub fn new(evidence: E) -> Self {
        CheckedRewrite {
            evidence,
            _phantom: PhantomData,
        }
    }

    /// Discard the evidence and keep only the type-level witness.
    ///
    /// # Safety
    ///
    /// `E` must be evidence that `Lhs == Rhs`, and `Via` must be a rule that
    /// justifies it. Prefer keeping the `CheckedRewrite`; converting to
    /// [`Rewrite`] reuses a law-justified type and is an explicit trust
    /// decision.
    pub unsafe fn assume<V2>(self) -> Rewrite<Lhs, Rhs, V2> {
        let _ = self.evidence;
        Rewrite {
            _phantom: PhantomData,
        }
    }

    /// The evidence this rewrite was built from.
    pub fn evidence(&self) -> &E {
        &self.evidence
    }
}

// ---------------------------------------------------------------------------
// Justification types (all ZSTs)
// ---------------------------------------------------------------------------

/// Justified by associativity: `a ∘ (b ∘ c) = (a ∘ b) ∘ c`.
pub struct ByAssociativity;

/// Justified by commutativity: `a ∘ b = b ∘ a`.
pub struct ByCommutativity;

/// Justified by identity law: `a ∘ e = a` or `e ∘ a = a`.
pub struct ByIdentity;

/// Justified by inverse law: `a ∘ a⁻¹ = e`.
pub struct ByInverse;

/// Justified by distribution: `a * (b + c) = a*b + a*c`.
pub struct ByDistribution;

/// Justified by zero annihilation: `0 * a = 0`.
pub struct ByAnnihilation;

/// Chain two justifications: if `Lhs = Mid` via `V1` and `Mid = Rhs` via `V2`.
/// `Mid` is carried as a type parameter to satisfy Rust's coherence rules.
pub struct ByTransitivity<V1, V2, Mid = ()>(PhantomData<(V1, V2, Mid)>);

/// Reverse a justification: if `Lhs = Rhs` via `V`, then `Rhs = Lhs`.
pub struct BySymmetry<V>(PhantomData<V>);

// ---------------------------------------------------------------------------
// Expression marker types for common algebraic patterns
// ---------------------------------------------------------------------------

/// `(a ∘ b) ∘ c` — left-associated.
pub struct AssocLeft;
/// `a ∘ (b ∘ c)` — right-associated.
pub struct AssocRight;

/// `a ∘ b`.
pub struct CombineAB;
/// `b ∘ a`.
pub struct CombineBA;

/// `a ∘ e` or `e ∘ a`.
pub struct WithIdentity;
/// Just `a`.
pub struct JustA;

/// `a ∘ a⁻¹`.
pub struct WithInverse;
/// The identity element `e`.
pub struct Identity;

/// `a * (b + c)` — undistributed.
pub struct Undistributed;
/// `a*b + a*c` — distributed.
pub struct Distributed;

/// `0 * a`.
pub struct ZeroTimes;
/// `0`.
pub struct Zero;

// ---------------------------------------------------------------------------
// Justifies implementations
// ---------------------------------------------------------------------------

// Associativity: (a∘b)∘c = a∘(b∘c) and reverse
unsafe impl Justifies<AssocLeft, AssocRight> for ByAssociativity {}
unsafe impl Justifies<AssocRight, AssocLeft> for ByAssociativity {}

// Commutativity: a∘b = b∘a and reverse
unsafe impl Justifies<CombineAB, CombineBA> for ByCommutativity {}
unsafe impl Justifies<CombineBA, CombineAB> for ByCommutativity {}

// Identity: a∘e = a and reverse
unsafe impl Justifies<WithIdentity, JustA> for ByIdentity {}
unsafe impl Justifies<JustA, WithIdentity> for ByIdentity {}

// Inverse: a∘a⁻¹ = e and reverse
unsafe impl Justifies<WithInverse, Identity> for ByInverse {}
unsafe impl Justifies<Identity, WithInverse> for ByInverse {}

// Distribution: a*(b+c) = a*b + a*c and reverse
unsafe impl Justifies<Undistributed, Distributed> for ByDistribution {}
unsafe impl Justifies<Distributed, Undistributed> for ByDistribution {}

// Zero annihilation: 0*a = 0 and reverse
unsafe impl Justifies<ZeroTimes, Zero> for ByAnnihilation {}
unsafe impl Justifies<Zero, ZeroTimes> for ByAnnihilation {}

// Symmetry: if V justifies Lhs→Rhs, BySymmetry<V> justifies Rhs→Lhs
unsafe impl<V, Lhs, Rhs> Justifies<Rhs, Lhs> for BySymmetry<V> where V: Justifies<Lhs, Rhs> {}

// Transitivity: if V1 justifies Lhs→Mid and V2 justifies Mid→Rhs,
// ByTransitivity<V1, V2, Mid> justifies Lhs→Rhs
unsafe impl<V1, V2, Lhs, Mid, Rhs> Justifies<Lhs, Rhs> for ByTransitivity<V1, V2, Mid>
where
    V1: Justifies<Lhs, Mid>,
    V2: Justifies<Mid, Rhs>,
{
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn associativity_rewrite() {
        let _: Rewrite<AssocLeft, AssocRight, ByAssociativity> = Rewrite::witness();
        let _: Rewrite<AssocRight, AssocLeft, ByAssociativity> = Rewrite::witness();
    }

    #[test]
    fn commutativity_rewrite() {
        let _: Rewrite<CombineAB, CombineBA, ByCommutativity> = Rewrite::witness();
    }

    #[test]
    fn identity_rewrite() {
        let _: Rewrite<WithIdentity, JustA, ByIdentity> = Rewrite::witness();
        let _: Rewrite<JustA, WithIdentity, ByIdentity> = Rewrite::witness();
    }

    #[test]
    fn inverse_rewrite() {
        let _: Rewrite<WithInverse, Identity, ByInverse> = Rewrite::witness();
    }

    #[test]
    fn distribution_rewrite() {
        let _: Rewrite<Undistributed, Distributed, ByDistribution> = Rewrite::witness();
    }

    #[test]
    fn annihilation_rewrite() {
        let _: Rewrite<ZeroTimes, Zero, ByAnnihilation> = Rewrite::witness();
    }

    #[test]
    fn symmetry() {
        let step: Rewrite<AssocLeft, AssocRight, ByAssociativity> = Rewrite::witness();
        let _back: Rewrite<AssocRight, AssocLeft, BySymmetry<ByAssociativity>> = step.sym();
    }

    #[test]
    fn transitivity_chain() {
        // (a∘b)∘c → a∘(b∘c) → (b∘c)∘a  [via assoc then commutativity]
        // We model this as: AssocLeft → AssocRight → CombineBA
        // But we need CombineBA to match the second step...
        // Instead demonstrate: WithIdentity → JustA → WithIdentity
        let step1: Rewrite<WithIdentity, JustA, ByIdentity> = Rewrite::witness();
        let step2: Rewrite<JustA, WithIdentity, ByIdentity> = Rewrite::witness();
        let _chained: Rewrite<
            WithIdentity,
            WithIdentity,
            ByTransitivity<ByIdentity, ByIdentity, JustA>,
        > = step1.then(step2);
    }

    #[test]
    #[allow(clippy::type_complexity)]
    fn three_step_chain() {
        // WithInverse → Identity → WithInverse → Identity
        let s1: Rewrite<WithInverse, Identity, ByInverse> = Rewrite::witness();
        let s2: Rewrite<Identity, WithInverse, ByInverse> = Rewrite::witness();
        let s3: Rewrite<WithInverse, Identity, ByInverse> = Rewrite::witness();
        let _: Rewrite<
            WithInverse,
            Identity,
            ByTransitivity<ByTransitivity<ByInverse, ByInverse, Identity>, ByInverse, WithInverse>,
        > = s1.then(s2).then(s3);
    }
}
