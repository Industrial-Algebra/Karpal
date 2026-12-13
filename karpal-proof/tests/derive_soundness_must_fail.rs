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
}
