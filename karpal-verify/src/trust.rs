// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use core::marker::PhantomData;

#[cfg(not(feature = "std"))]
use alloc::{
    format,
    string::{String, ToString},
};
#[cfg(feature = "std")]
use std::string::String;

#[cfg(any(feature = "std", test))]
use crate::hash::sha256_hex;
use crate::{Obligation, ObligationError};

use karpal_proof::Proven;

/// Marker trait for external verification backends.
pub trait VerificationBackend {
    const NAME: &'static str;
}

/// SMT-LIB2 / solver-backed verification.
pub struct SmtCertificate;
impl VerificationBackend for SmtCertificate {
    const NAME: &'static str = "smtlib2";
}

/// Lean 4 proof assistant verification.
pub struct LeanCertificate;
impl VerificationBackend for LeanCertificate {
    const NAME: &'static str = "lean4";
}

/// Kani bounded model checking verification.
pub struct KaniCertificate;
impl VerificationBackend for KaniCertificate {
    const NAME: &'static str = "kani";
}

/// `karpal-proof` / proptest-derived verification evidence.
pub struct ProofTestCertificate;
impl VerificationBackend for ProofTestCertificate {
    const NAME: &'static str = "karpal-proof";
}

impl LeanCertificate {
    pub fn witness_ref(module_name: &str, theorem_name: &str) -> String {
        format!("{module_name}.{theorem_name}")
    }

    pub fn module_ref(module_name: &str) -> String {
        module_name.to_string()
    }
}

/// Metadata describing imported external evidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Certificate {
    pub backend: &'static str,
    pub backend_version: Option<String>,
    pub obligation: String,
    /// A digest of the obligation's full canonical encoding (name, property,
    /// origin, tier, declarations, assumptions, conclusion). It identifies
    /// the statement; it is not evidence.
    pub obligation_digest: Option<String>,
    pub witness_ref: String,
    pub artifact_path: Option<String>,
    pub notes: Option<String>,
}

/// A trust-boundary failure: an invalid obligation, a statement-digest
/// mismatch, or an artifact digest mismatch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrustError {
    Invalid(ObligationError),
    Mismatch {
        expected: String,
        found: Option<String>,
    },
    ArtifactMismatch {
        expected: String,
        found: Option<String>,
    },
    Unbound,
    Rejected {
        reason: String,
    },
    Unobserved,
    ExecutionChanged,
    NotChecking,
}

impl core::fmt::Display for TrustError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Invalid(error) => write!(f, "invalid obligation: {error}"),
            Self::Mismatch { expected, found } => write!(
                f,
                "obligation digest mismatch: expected {expected}, found {}",
                found.as_deref().unwrap_or("none")
            ),
            Self::ArtifactMismatch { expected, found } => write!(
                f,
                "artifact digest mismatch: expected {expected}, found {}",
                found.as_deref().unwrap_or("none")
            ),
            Self::Unbound => write!(f, "plan is unbound and certifies nothing"),
            Self::Rejected { reason } => write!(f, "execution was rejected: {reason}"),
            Self::Unobserved => write!(f, "execution result was not observed"),
            Self::ExecutionChanged => {
                write!(f, "execution result changed after observation")
            }
            Self::NotChecking => {
                write!(f, "execution result is not a checking invocation")
            }
        }
    }
}

#[cfg(feature = "std")]
impl std::error::Error for TrustError {}

impl Certificate {
    pub fn new(
        backend: &'static str,
        obligation: impl Into<String>,
        witness_ref: impl Into<String>,
    ) -> Self {
        Self {
            backend,
            backend_version: None,
            obligation: obligation.into(),
            obligation_digest: None,
            witness_ref: witness_ref.into(),
            artifact_path: None,
            notes: None,
        }
    }

    pub fn from_obligation<B: VerificationBackend>(
        obligation: &Obligation,
        witness_ref: impl Into<String>,
    ) -> Result<Self, ObligationError> {
        let digest = obligation.digest()?;
        Ok(Self::new(B::NAME, obligation.summary(), witness_ref).with_obligation_digest(digest))
    }

    /// `Ok` iff `obligation` is valid and
    /// `self.obligation_digest == Some(obligation.digest()?)`.
    pub fn matches_obligation(&self, obligation: &Obligation) -> Result<(), TrustError> {
        let expected = obligation.digest().map_err(TrustError::Invalid)?;
        if self.obligation_digest.as_deref() == Some(expected.as_str()) {
            Ok(())
        } else {
            Err(TrustError::Mismatch {
                expected,
                found: self.obligation_digest.clone(),
            })
        }
    }

    pub fn with_backend_version(mut self, version: impl Into<String>) -> Self {
        self.backend_version = Some(version.into());
        self
    }

    pub fn with_obligation_digest(mut self, digest: impl Into<String>) -> Self {
        self.obligation_digest = Some(digest.into());
        self
    }

    pub fn with_artifact_path(mut self, path: impl Into<String>) -> Self {
        self.artifact_path = Some(path.into());
        self
    }

    pub fn with_notes(mut self, notes: impl Into<String>) -> Self {
        self.notes = Some(notes.into());
        self
    }
}

/// Digest of an obligation already validated by the caller (exporters, plan
/// construction). Prefer [`Obligation::digest`] at public boundaries.
#[cfg(any(feature = "std", test))]
pub(crate) fn obligation_digest(obligation: &Obligation) -> String {
    sha256_hex(obligation.canonical().as_bytes())
}

/// Explicit trust boundary for externally-certified values.
///
/// This type does not silently become `Proven<P, T>`. Converting from
/// external evidence into a Karpal proof witness is `unsafe`, making the
/// trust boundary visible in code review.
///
/// `B` and `P` are both invariant: a `Certified<B, P₁, T>` is never coercible
/// to `Certified<B, P₂, T>` for a different `P₂`, so the property index cannot
/// be widened by safe code.
///
/// A program can check only condition (1) of the unsafe import contract at the
/// digest level (`certificate.matches_obligation(obligation)` or
/// [`Certified::assume_checked`]): that the certificate's `obligation_digest`
/// is the digest of the obligation stating the property. Conditions (2) and
/// (3) — that every assumption holds and that `P` holds for `T` type-wide —
/// remain the reviewer's burden.
///
/// # Invariance
///
/// The following does not compile: the property index cannot be widened from
/// a higher-ranked function type to a less general one by safe coercion.
///
/// ```compile_fail
/// use core::marker::PhantomData;
/// use karpal_verify::{Certificate, Certified, SmtCertificate};
///
/// struct Assoc<X>(PhantomData<X>);
///
/// fn widen<B, T>(
///     certified: Certified<B, Assoc<for<'a> fn(&'a str)>, T>,
/// ) -> Certified<B, Assoc<fn(&'static str)>, T> {
///     certified
/// }
/// ```
///
/// The backend index is invariant too: changing only `B` from a certificate
/// type to a reference to that certificate does not compile.
///
/// ```compile_fail
/// use karpal_verify::{Certified, SmtCertificate};
///
/// fn change_backend<P, T>(
///     certified: Certified<SmtCertificate, P, T>,
/// ) -> Certified<&'static SmtCertificate, P, T> {
///     certified
/// }
/// ```
///
/// The following changes only `B`, between two types related by subtyping; it
/// does not compile because `B` is invariant.
///
/// ```compile_fail
/// use karpal_verify::Certified;
///
/// fn change_backend<P, T>(
///     certified: Certified<for<'a> fn(&'a str), P, T>,
/// ) -> Certified<fn(&'static str), P, T> {
///     certified
/// }
/// ```
pub struct Certified<B, P, T> {
    value: T,
    certificate: Certificate,
    _phantom: PhantomData<fn(B) -> B>,
    _property: PhantomData<fn(P) -> P>,
}

/// Alias emphasizing that the certificate crosses an external trust boundary.
pub type ExternalTrust<B, P, T> = Certified<B, P, T>;

impl<B, P, T> Certified<B, P, T> {
    /// Import an externally checked value.
    ///
    /// # Safety
    ///
    /// The caller must ensure:
    ///
    /// 1. Condition (1): `certificate.obligation_digest` is the digest of an
    ///    obligation whose **conclusion is the canonical statement of `P` for
    ///    `T`** — the property as `karpal-verify` states it (the law the
    ///    certificate names), not merely an obligation about the same name;
    /// 2. Condition (2): every **assumption** of that obligation holds — for
    ///    `value` when the obligation is about a value, for all of `T` when it
    ///    quantifies — because a certificate establishes premises ⇒ conclusion,
    ///    and `Proven<P, T>` is unconditional.
    ///
    /// Condition (3) of [`Certified::into_proven`] — that `P` holds for `T`
    /// type-wide — is not required by `assume` (not required here) and
    /// becomes required at [`Certified::into_proven`].
    pub unsafe fn assume(value: T, certificate: Certificate) -> Self {
        Self {
            value,
            certificate,
            _phantom: PhantomData,
            _property: PhantomData,
        }
    }

    /// `assume` after `certificate.matches_obligation(obligation)?`. The
    /// `# Safety` of `assume` still applies in full.
    ///
    /// # Safety
    ///
    /// `matches_obligation` checks that the certificate was issued for the
    /// supplied obligation (the digest of its canonical statement). It
    /// cannot check that the supplied obligation is the canonical statement
    /// of `P` for `T`; that remains the caller's condition, exactly as in
    /// [`Certified::assume`].
    ///
    /// Condition (1): the supplied obligation must be the canonical statement
    /// of `P` for `T` — the caller's condition, exactly as in `assume`;
    /// condition (2): every assumption of that obligation holds — also the
    /// caller's condition; condition (3) is not required here and becomes required at [`Certified::into_proven`].
    pub unsafe fn assume_checked(
        obligation: &Obligation,
        value: T,
        certificate: Certificate,
    ) -> Result<Self, TrustError> {
        certificate.matches_obligation(obligation)?;
        Ok(unsafe { Self::assume(value, certificate) })
    }

    pub fn certificate(&self) -> &Certificate {
        &self.certificate
    }

    pub fn value(&self) -> &T {
        &self.value
    }

    pub fn into_inner(self) -> T {
        self.value
    }

    /// Convert external evidence into `Proven<P, T>`.
    ///
    /// # Safety
    ///
    /// This is the explicit trust boundary. `Proven::axiom` requires the
    /// caller to assert that property `P` genuinely holds for type `T`; the
    /// caller must ensure all of:
    ///
    /// 1. Condition (1): `certificate.obligation_digest` is the digest of an
    ///    obligation whose **conclusion is the canonical statement of `P` for
    ///    `T`** — the property as `karpal-verify` states it (the law the
    ///    certificate names), not merely an obligation about the same name;
    /// 2. Condition (2): every **assumption** of that obligation holds — for
    ///    `value` when the obligation is about a value, for all of `T` when it
    ///    quantifies — because a certificate establishes premises ⇒ conclusion,
    ///    and `Proven<P, T>` is unconditional;
    /// 3. Condition (3): `P` holds for `T` type-wide, exactly as
    ///    `Proven::axiom` requires.
    pub unsafe fn into_proven(self) -> Proven<P, T> {
        unsafe { Proven::axiom(self.value) }
    }
}

impl<B: VerificationBackend, P, T: core::fmt::Debug> core::fmt::Debug for Certified<B, P, T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Certified")
            .field("backend", &B::NAME)
            .field("value", &self.value)
            .field("certificate", &self.certificate)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Origin, Sort};
    use karpal_proof::{IsAssociative, Proven};

    #[test]
    fn certificate_stores_metadata() {
        let cert = Certificate::new(
            "lean4",
            "sum_assoc",
            LeanCertificate::witness_ref("Sum", "assoc"),
        )
        .with_backend_version("4.15.0")
        .with_artifact_path(".artifacts/SumAssoc.lean")
        .with_notes("ported from generated module");
        assert_eq!(cert.backend, "lean4");
        assert_eq!(cert.backend_version.as_deref(), Some("4.15.0"));
        assert_eq!(
            cert.artifact_path.as_deref(),
            Some(".artifacts/SumAssoc.lean")
        );
        assert!(cert.notes.as_deref().unwrap().contains("ported"));
    }

    #[test]
    fn certified_wraps_value() {
        let obligation = Obligation::associativity(
            "sum_assoc",
            Origin::new("karpal-core", "Semigroup for i32"),
            Sort::Int,
            "combine",
        );
        let cert = Certificate::from_obligation::<SmtCertificate>(&obligation, "z3:model:1")
            .unwrap_or_else(|error| panic!("valid obligation: {error}"));
        let verified = unsafe { Certified::<SmtCertificate, IsAssociative, i32>::assume(7, cert) };
        assert_eq!(*verified.value(), 7);
        assert_eq!(verified.certificate().backend, "smtlib2");
    }

    #[test]
    fn trust_boundary_can_be_crossed_explicitly() {
        let obligation = Obligation::associativity(
            "sum_assoc",
            Origin::new("karpal-core", "Semigroup for i32"),
            Sort::Int,
            "combine",
        );
        let cert = Certificate::from_obligation::<LeanCertificate>(
            &obligation,
            LeanCertificate::witness_ref("Sum", "assoc"),
        )
        .unwrap_or_else(|error| panic!("valid obligation: {error}"));
        let verified =
            unsafe { Certified::<LeanCertificate, IsAssociative, i32>::assume(11, cert) };
        let proven: Proven<IsAssociative, i32> = unsafe { verified.into_proven() };
        assert_eq!(*proven.value(), 11);
    }

    #[test]
    fn certificate_can_be_derived_from_obligation() {
        let obligation = Obligation::associativity(
            "sum_assoc",
            Origin::new("karpal-core", "Semigroup for i32"),
            Sort::Int,
            "combine",
        );
        let cert = Certificate::from_obligation::<SmtCertificate>(&obligation, "z3:proof:assoc")
            .unwrap_or_else(|error| panic!("valid obligation: {error}"))
            .with_backend_version("4.13.0");
        assert_eq!(cert.backend, "smtlib2");
        assert!(cert.obligation.contains("associativity"));
        let expected = sha256_hex(obligation.canonical().as_bytes());
        assert_eq!(cert.obligation_digest.as_deref(), Some(expected.as_str()));
    }

    #[test]
    fn lean_module_ref_is_stable() {
        assert_eq!(LeanCertificate::module_ref("KarpalVerify"), "KarpalVerify");
    }

    #[test]
    fn kani_certificate_has_stable_backend_name() {
        assert_eq!(KaniCertificate::NAME, "kani");
    }

    #[test]
    fn proof_test_certificate_has_stable_backend_name() {
        assert_eq!(ProofTestCertificate::NAME, "karpal-proof");
    }
}
