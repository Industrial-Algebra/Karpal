// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! **Deliberately failing** generated law tests (audit Round 1, F6–F8).
//!
//! `Subtract::combine` and `Shadowed`'s *trait* `combine` are subtraction,
//! which is not associative, so the `VerifySemigroup` derive must generate
//! tests that FAIL for them. `Shadowed` additionally has an inherent,
//! lawful `combine` (addition) — only a fully-qualified trait call in the
//! generated body can see the bug.
//!
//! The broken types and their generated modules are compiled only under
//! `--cfg karpal_derive_must_fail`, which `derive_soundness.rs` supplies
//! when it spawns this binary (`cargo rustc -- --cfg …`). Under an ordinary
//! `cargo test` this binary has nothing to run, so the suite stays green.

#![cfg(feature = "derive")]

#[cfg(karpal_derive_must_fail)]
mod broken {
    use karpal_core::Semigroup;
    use karpal_proof::VerifySemigroup;

    /// F6: `Semigroup::combine` is subtraction (not associative).
    #[derive(Clone, Debug, PartialEq, VerifySemigroup)]
    #[verify(strategy = "(-20i32..20).prop_map(Subtract)")]
    pub struct Subtract(i32);

    impl Semigroup for Subtract {
        fn combine(self, other: Self) -> Self {
            Subtract(self.0 - other.0)
        }
    }

    /// F7 (the reviewer's fixture): a lawful *inherent* `combine` shadows an
    /// unlawful trait `combine`.
    #[derive(Clone, Debug, PartialEq, VerifySemigroup)]
    #[verify(strategy = "(-20i32..20).prop_map(Shadowed)")]
    pub struct Shadowed(i32);

    impl Shadowed {
        pub fn combine(self, other: Self) -> Self {
            Shadowed(self.0 + other.0)
        }
    }

    impl Semigroup for Shadowed {
        fn combine(self, other: Self) -> Self {
            Shadowed(self.0 - other.0)
        }
    }

    /// R2-1 (the reviewer's Round 2 fixture): a lawful `Clone` derive, but an
    /// inherent `clone(&self)` that returns the NEGATED value. The generated
    /// equation must duplicate operands through `Clone::clone`, not through
    /// this method — otherwise the sampled triple is a counterexample that
    /// the generated test nevertheless accepts.
    #[derive(Clone, Debug, PartialEq, VerifySemigroup)]
    #[verify(strategy = "proptest::prelude::Just(CloneShadow(1))")]
    pub struct CloneShadow(i32);

    impl CloneShadow {
        pub fn clone(&self) -> Self {
            CloneShadow(-self.0)
        }
    }

    impl Semigroup for CloneShadow {
        fn combine(self, other: Self) -> Self {
            CloneShadow(self.0 - other.0)
        }
    }

    /// R2-3 error path: a non-`Copy` carrier whose `combine` is not
    /// associative beyond the tolerance, so the generated approximate
    /// assertion must FAIL and its diagnostic must still be able to borrow the
    /// operands the subtraction consumed.
    #[derive(Clone, Debug, PartialEq, VerifySemigroup)]
    #[verify(strategy = "(0f64..10.0).prop_map(EpsilonBad)", epsilon = "1e-10")]
    pub struct EpsilonBad(f64);

    impl Semigroup for EpsilonBad {
        fn combine(self, other: Self) -> Self {
            // `a + b + 0.1a`: the left- and right-nested sums differ by a
            // term that does not cancel on positive samples.
            EpsilonBad(self.0 + other.0 + 0.1 * self.0)
        }
    }

    impl core::ops::Sub for EpsilonBad {
        type Output = f64;
        fn sub(self, other: Self) -> f64 {
            self.0 - other.0
        }
    }
}
