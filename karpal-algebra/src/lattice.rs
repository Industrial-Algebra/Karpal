// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

/// A type with join (supremum) and meet (infimum) operations.
///
/// Laws:
/// - Associativity: `a.join(b.join(c)) == a.join(b).join(c)` (and meet)
/// - Commutativity: `a.join(b) == b.join(a)` (and meet)
/// - Idempotency: `a.join(a) == a` (and meet)
/// - Absorption: `a.join(a.meet(b)) == a` and `a.meet(a.join(b)) == a`
///
/// # Floating-point instances (`f32`, `f64`) are approximate
///
/// `join` is `max` and `meet` is `min`. For operands that are **not
/// `NaN`**, all lattice laws hold. With `NaN` they do not, because IEEE
/// `max`/`min` return the non-`NaN` operand when exactly one side is
/// `NaN`:
///
/// - **Absorption fails**: `f64::NAN.join(f64::NAN.meet(1.0))` is `1.0`,
///   not `NaN` — the `NaN` operand is lost.
/// - `NaN.join(NaN)` is `NaN`, which is not `==` to itself, so even
///   idempotence is false under `==`.
///
/// The instances are kept because total-order lattices over non-`NaN`
/// floats are useful; do not rely on lattice laws when `NaN` may be
/// present. (`karpal-algebra` deliberately does not define a `NaN`-
/// ordering here; if you need one, wrap the float in a newtype with a
/// total order first.)
pub trait Lattice: Sized {
    /// Least upper bound (`max` on ordered instances).
    fn join(self, other: Self) -> Self;
    /// Greatest lower bound (`min` on ordered instances).
    fn meet(self, other: Self) -> Self;
}

macro_rules! impl_ord_lattice {
    ($($t:ty),*) => {
        $(
            impl Lattice for $t {
                fn join(self, other: Self) -> Self {
                    core::cmp::max(self, other)
                }
                fn meet(self, other: Self) -> Self {
                    core::cmp::min(self, other)
                }
            }
        )*
    };
}

impl_ord_lattice!(i8, i16, i32, i64, i128, u8, u16, u32, u64, u128);

impl Lattice for bool {
    fn join(self, other: Self) -> Self {
        self || other
    }
    fn meet(self, other: Self) -> Self {
        self && other
    }
}

// Approximate instance — `f32`/`f64` `max`/`min` satisfy the lattice laws for
// all non-NaN operands, and IEEE propagates the non-NaN operand when exactly
// one side is NaN. Both-NaN and NaN-absorption are NOT lawful (see the trait
// caveat, F5/F6).
impl Lattice for f32 {
    fn join(self, other: Self) -> Self {
        f32::max(self, other)
    }
    fn meet(self, other: Self) -> Self {
        f32::min(self, other)
    }
}

// Approximate instance — see the marker above (F5/F6).
impl Lattice for f64 {
    fn join(self, other: Self) -> Self {
        f64::max(self, other)
    }
    fn meet(self, other: Self) -> Self {
        f64::min(self, other)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn i32_join_meet() {
        assert_eq!(3i32.join(5), 5);
        assert_eq!(3i32.meet(5), 3);
    }

    #[test]
    fn bool_join_meet() {
        assert!(false.join(true));
        assert!(!false.meet(true));
    }

    #[test]
    fn f64_join_meet() {
        assert_eq!(1.5f64.join(2.5), 2.5);
        assert_eq!(1.5f64.meet(2.5), 1.5);
    }
}

#[cfg(test)]
mod law_tests {
    use super::*;
    use crate::test_support::int_corners;
    use proptest::prelude::*;

    proptest! {
        // Join associativity
        #[test]
        fn join_associativity(a in any::<i32>(), b in any::<i32>(), c in any::<i32>()) {
            prop_assert_eq!(a.join(b).join(c), a.join(b.join(c)));
        }

        // Meet associativity
        #[test]
        fn meet_associativity(a in any::<i32>(), b in any::<i32>(), c in any::<i32>()) {
            prop_assert_eq!(a.meet(b).meet(c), a.meet(b.meet(c)));
        }

        // Join commutativity
        #[test]
        fn join_commutativity(a in any::<i32>(), b in any::<i32>()) {
            prop_assert_eq!(a.join(b), b.join(a));
        }

        // Meet commutativity
        #[test]
        fn meet_commutativity(a in any::<i32>(), b in any::<i32>()) {
            prop_assert_eq!(a.meet(b), b.meet(a));
        }

        // Idempotency
        #[test]
        fn join_idempotency(a in any::<i32>()) {
            prop_assert_eq!(a.join(a), a);
        }

        #[test]
        fn meet_idempotency(a in any::<i32>()) {
            prop_assert_eq!(a.meet(a), a);
        }

        // Absorption
        #[test]
        fn absorption_join_meet(a in any::<i32>(), b in any::<i32>()) {
            prop_assert_eq!(a.join(a.meet(b)), a);
        }

        #[test]
        fn absorption_meet_join(a in any::<i32>(), b in any::<i32>()) {
            prop_assert_eq!(a.meet(a.join(b)), a);
        }

        // Finite floats: every lattice law holds exactly (no NaN operand, no
        // rounding — `max`/`min` return one of their inputs).
        #[test]
        fn float_lattice_laws_hold_when_finite(
            a in any::<f64>().prop_filter("finite", |x| x.is_finite()),
            b in any::<f64>().prop_filter("finite", |x| x.is_finite()),
            c in any::<f64>().prop_filter("finite", |x| x.is_finite()),
        ) {
            // Associativity
            prop_assert_eq!(a.join(b).join(c), a.join(b.join(c)));
            prop_assert_eq!(a.meet(b).meet(c), a.meet(b.meet(c)));
            // Commutativity
            prop_assert_eq!(a.join(b), b.join(a));
            prop_assert_eq!(a.meet(b), b.meet(a));
            // Idempotency
            prop_assert_eq!(a.join(a), a);
            prop_assert_eq!(a.meet(a), a);
            // Absorption
            prop_assert_eq!(a.join(a.meet(b)), a);
            prop_assert_eq!(a.meet(a.join(b)), a);
            // Both bounds
            prop_assert!(a.meet(b) <= a);
            prop_assert!(a.meet(b) <= b);
            prop_assert!(a.join(b) >= a);
            prop_assert!(a.join(b) >= b);
        }
    }

    #[test]
    fn lattice_corner_grid() {
        // The 7 corners × 3: 343 triples checked deterministically, so every
        // lattice law holds at `MIN`/`MAX`/`0` on run one — not on the 256th
        // uniform draw that happens to land there.
        let corners = int_corners!(i32);
        for &a in corners {
            for &b in corners {
                for &c in corners {
                    // Associativity
                    assert_eq!(a.join(b).join(c), a.join(b.join(c)));
                    assert_eq!(a.meet(b).meet(c), a.meet(b.meet(c)));
                    // Commutativity
                    assert_eq!(a.join(b), b.join(a));
                    assert_eq!(a.meet(b), b.meet(a));
                    // Idempotency
                    assert_eq!(a.join(a), a);
                    assert_eq!(a.meet(a), a);
                    // Absorption
                    assert_eq!(a.join(a.meet(b)), a);
                    assert_eq!(a.meet(a.join(b)), a);
                }
            }
        }
    }

    #[test]
    fn float_lattice_nan_absorption_fails_is_documented() {
        // Pins the documented exception: IEEE `max`/`min` drop the NaN operand,
        // so absorption is not lawful for NaN inputs. If someone "fixes" the
        // instance, this test must be updated deliberately along with the
        // caveat.
        assert_eq!(f64::NAN.join(f64::NAN.meet(1.0)), 1.0);
        assert!(!f64::NAN.join(f64::NAN.meet(1.0)).is_nan());
    }
}
