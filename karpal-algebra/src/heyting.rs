// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use crate::bounded_lattice::BoundedLattice;

/// A Heyting algebra: a bounded distributive lattice with a relative
/// pseudo-complement (Heyting implication).
///
/// Heyting algebras generalize Boolean algebras. The key difference is that
/// the law of excluded middle does not hold: `¬¬a ≠ a` in general. Heyting
/// algebras are the algebraic semantics of intuitionistic logic.
///
/// Laws (in addition to the `BoundedLattice` laws):
///
/// - **Residuation** (the defining law — `implies` is right adjoint to
///   `meet`): for all `a`, `b`, `c`, `c ≤ a.implies(b)` **iff**
///   `a.meet(c) ≤ b`. Every other law here follows from it.
/// - `a.implies(a) == top()` (identity)
/// - `a.meet(a.implies(b)) == a.meet(b)` (modus ponens, as an equation)
/// - `a.implies(bottom()) == a.neg()` — `neg` is *defined* as this
/// - **`a ≤ a.neg().neg()`** — double negation is *weaker* than identity
///   (`¬¬a` is above `a`, not below). The converse `¬¬a ≤ a` is the law
///   of **double-negation elimination**, equivalent to excluded middle;
///   a Heyting algebra does **not** require it, and the integer
///   instances below do not satisfy it (`0i32.neg().neg() == i32::MAX`).
/// - Distributivity: `a.meet(b.join(c)) == a.meet(b).join(a.meet(c))`
///
/// The structured emptiness lattice Ω is the canonical non-Boolean Heyting
/// algebra instance.
pub trait HeytingAlgebra: BoundedLattice {
    /// Heyting implication: the largest `c` such that `a ∧ c ≤ b`.
    ///
    /// In Boolean logic this would be `¬a ∨ b`, but in Heyting logic it is
    /// generally different — it is the right adjoint to meet.
    fn implies(self, other: Self) -> Self;

    /// Heyting negation: `¬a = a → bottom()`.
    ///
    /// Unlike Boolean negation, `¬¬a ≠ a` in general.
    fn neg(self) -> Self {
        self.implies(Self::bottom())
    }
}

/// The Boolean Heyting algebra on `bool`.
///
/// For `bool`, Heyting implication coincides with Boolean implication:
/// `a → b = ¬a ∨ b`.
impl HeytingAlgebra for bool {
    fn implies(self, other: Self) -> Self {
        !self || other
    }
}

macro_rules! impl_heyting_for_ord {
    ($($t:ty),*) => {
        $(
            impl HeytingAlgebra for $t {
                fn implies(self, other: Self) -> Self {
                    // For a total order with top/bottom = MAX/MIN: a → b = top if a ≤ b, else b. This is the right adjoint to meet (min): c ≤ (a→b) iff min(a,c) ≤ b — verify both cases.
                    if self <= other {
                        Self::top()
                    } else {
                        other
                    }
                }
            }
        )*
    };
}

impl_heyting_for_ord!(i8, i16, i32, i64, i128, u8, u16, u32, u64, u128);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bool_implies_is_material_implication() {
        assert!(true.implies(true));
        assert!(!true.implies(false));
        assert!(false.implies(true));
        assert!(false.implies(false));
    }

    #[test]
    fn bool_negation_is_boolean_not() {
        assert!(!true.neg());
        assert!(false.neg());
    }

    #[test]
    fn bool_double_negation_holds_for_boolean() {
        // For Bool specifically, ¬¬a = a (Boolean algebras are Heyting)
        assert!(true.neg().neg());
        assert!(!false.neg().neg());
    }

    #[test]
    fn bool_implies_identity() {
        assert!(true.implies(true));
        assert!(false.implies(false));
    }

    #[test]
    fn i32_implies_gives_top_when_leq() {
        assert_eq!(5i32.implies(10), i32::top());
        assert_eq!(5i32.implies(5), i32::top());
    }

    #[test]
    fn i32_implies_gives_other_when_gt() {
        assert_eq!(10i32.implies(5), 5);
    }

    #[test]
    fn i32_negation_is_implication_of_bottom() {
        assert_eq!(5i32.neg(), i32::bottom());
        assert_eq!(i32::MIN.neg(), i32::top());
    }
}

#[cfg(test)]
mod law_tests {
    use super::*;
    use crate::lattice::Lattice;
    use crate::test_support::{corner_or_any_i16, corner_pairs, corner_triples, int_corners};
    use proptest::prelude::*;

    proptest! {
        // The defining law: `implies` is the right adjoint to `meet`.
        // Round 1's survivor lived exactly here — a mutation wrong only at
        // (`MIN + 1`, `MAX`) passed all 63 tests when the ranges were narrow.
        #[test]
        fn residuation(a in corner_or_any_i16(), b in corner_or_any_i16(), c in corner_or_any_i16()) {
            prop_assert_eq!(c <= a.implies(b), a.meet(c) <= b);
        }

        #[test]
        fn implies_identity(a in corner_or_any_i16()) {
            prop_assert_eq!(a.implies(a), i16::top());
        }

        #[test]
        fn modus_ponens(a in corner_or_any_i16(), b in corner_or_any_i16()) {
            prop_assert_eq!(a.meet(a.implies(b)), a.meet(b));
        }

        #[test]
        fn neg_is_implies_bottom(a in corner_or_any_i16()) {
            prop_assert_eq!(a.neg(), a.implies(i16::bottom()));
        }

        // Double negation is weaker than identity: `¬¬a` is above `a`.
        #[test]
        fn double_negation_inflation(a in corner_or_any_i16()) {
            prop_assert!(a <= a.neg().neg());
        }

        #[test]
        fn distributivity(a in corner_or_any_i16(), b in corner_or_any_i16(), c in corner_or_any_i16()) {
            prop_assert_eq!(a.meet(b.join(c)), a.meet(b).join(a.meet(c)));
        }
    }

    #[test]
    fn double_negation_inflation_corner_exhaustive() {
        // The corrected F1 direction: a <= a.neg().neg() at every corner.
        // (`0.neg().neg() == MAX` — inflation is strict away from the bounds.)
        for &a in int_corners!(i16) {
            assert!(a <= a.neg().neg(), "a={a}");
        }
    }

    #[test]
    fn residuation_corner_exhaustive() {
        // Deterministic: all 343 corner triples, every run. This — not the
        // `corner_or_any` proptest above — is what catches a mutation wrong
        // only at (`MIN + 1`, `MAX`).
        corner_triples!(i16, a, b, c, {
            assert_eq!(c <= a.implies(b), a.meet(c) <= b, "a={a} b={b} c={c}");
        });
    }

    #[test]
    fn implies_identity_corner_exhaustive() {
        for &a in int_corners!(i16) {
            assert_eq!(a.implies(a), i16::top(), "a={a}");
        }
    }

    #[test]
    fn modus_ponens_corner_exhaustive() {
        corner_pairs!(i16, a, b, {
            assert_eq!(a.meet(a.implies(b)), a.meet(b), "a={a} b={b}");
        });
    }

    #[test]
    fn neg_is_implies_bottom_corner_exhaustive() {
        for &a in int_corners!(i16) {
            assert_eq!(a.neg(), a.implies(i16::bottom()), "a={a}");
        }
    }

    #[test]
    fn distributivity_corner_exhaustive() {
        corner_triples!(i16, a, b, c, {
            assert_eq!(
                a.meet(b.join(c)),
                a.meet(b).join(a.meet(c)),
                "a={a} b={b} c={c}"
            );
        });
    }

    #[test]
    #[allow(non_snake_case)] // the plan pins this name: the point is that it is NOT a law
    fn double_negation_elimination_is_NOT_a_law() {
        // ¬¬a ≤ a is double-negation elimination — the Boolean axiom. The integer instance refutes it; the doc says so. This test pins that the instance stays non-Boolean.
        assert!(!(0i16.neg().neg() <= 0));
    }

    #[test]
    fn bool_residuation_exhaustive() {
        // `bool` is a separate hand-written impl, so the macro strategy does
        // not reach it: check the defining law over all 2×2×2 inputs.
        for a in [false, true] {
            for b in [false, true] {
                for c in [false, true] {
                    assert_eq!(c <= a.implies(b), a.meet(c) <= b);
                }
            }
        }
    }
}
