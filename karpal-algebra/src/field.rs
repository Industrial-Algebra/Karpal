// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use crate::ring::Ring;

/// A `Ring` with multiplicative inverses for all non-zero elements.
///
/// # Floating-point instances (`f32`, `f64`) are approximate
///
/// IEEE 754 floats do not satisfy these laws exactly, and this crate
/// does not pretend they do. The instances are provided because they are
/// useful, with the following **documented exceptions**:
///
/// - **Overflow to infinity** breaks associativity and distributivity:
///   `(f64::MAX * 2.0) * 0.5` is `inf` while `f64::MAX * (2.0 * 0.5)` is
///   `f64::MAX`; `f64::MAX * (2.0 + -2.0)` is `0.0` while
///   `f64::MAX * 2.0 + f64::MAX * -2.0` is `NaN`.
/// - **`inf` and `NaN` have no inverse**: `f64::INFINITY.combine(f64::INFINITY.invert())`
///   is `NaN`, not `0.0`.
/// - **Zero does not annihilate infinities**: `0.0 * f64::INFINITY` is
///   `NaN`, not `0.0`, so the annihilation law fails for non-finite
///   operands.
/// - **Subnormals** break the inverse law: the reciprocal of
///   `f64::from_bits(1)` is `inf`, so `x * x.reciprocal()` is not `1.0`.
/// - **Signed zero**: the identity law holds under `==` (`0.0 + -0.0 == 0.0`),
///   but the sign bit of `-0.0` is not preserved by addition.
/// - **`div` is not `mul ∘ reciprocal`** on floats: it is native `/`.
///   For a subnormal `t = f64::from_bits(1)`, `t.div(t)` is `1.0`
///   (native) where `t.mul(t.reciprocal())` is `inf` — the reciprocal
///   overflows the intermediate. `reciprocal(0.0)` is `inf`; `0.0.div(0.0)`
///   is `NaN`.
///
/// For finite operands away from overflow **and underflow**, the laws hold to within
/// rounding. Code that needs exact associativity (e.g. parallel
/// reduction with bit-identical results) must not rely on these
/// instances. This mirrors `karpal-core`'s floating-point `Semigroup`
/// caveat; the additional failures here are multiplicative.
pub trait Field: Ring {
    /// Multiplicative inverse. Float instances are approximate —
    /// `f64::from_bits(1).reciprocal()` is `inf` and `0.0.reciprocal()` is
    /// `inf`, not a true inverse; see the trait caveat.
    fn reciprocal(self) -> Self;

    /// Division. On floats this is native `/`, **not** `mul ∘ reciprocal` —
    /// see the trait caveat.
    fn div(self, other: Self) -> Self
    where
        Self: Sized,
    {
        self.mul(other.reciprocal())
    }
}

// Approximate instance — see the trait's floating-point caveat (F5).
impl Field for f32 {
    fn reciprocal(self) -> Self {
        1.0 / self
    }

    fn div(self, other: Self) -> Self {
        // Native division: `self * reciprocal` overflows the intermediate for
        // subnormal divisors and returns inf/NaN where the true quotient is
        // representable (`t.div(t)` must be `1.0`, not `inf`). Float division is
        // therefore NOT `mul ∘ reciprocal` bit-for-bit — see the trait caveat (F5).
        self / other
    }
}

// Approximate instance — see the trait's floating-point caveat (F5).
impl Field for f64 {
    fn reciprocal(self) -> Self {
        1.0 / self
    }

    fn div(self, other: Self) -> Self {
        // Native division: `self * reciprocal` overflows the intermediate for
        // subnormal divisors and returns inf/NaN where the true quotient is
        // representable (`t.div(t)` must be `1.0`, not `inf`). Float division is
        // therefore NOT `mul ∘ reciprocal` bit-for-bit — see the trait caveat (F5).
        self / other
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::semiring::Semiring;

    macro_rules! assert_approx_eq {
        ($a:expr, $b:expr) => {
            assert_approx_eq!($a, $b, 1e-10)
        };
        ($a:expr, $b:expr, $eps:expr) => {
            let (a, b) = ($a as f64, $b as f64);
            assert!(
                (a - b).abs() < $eps,
                "assertion failed: |{} - {}| = {} >= {}",
                a,
                b,
                (a - b).abs(),
                $eps
            );
        };
    }

    #[test]
    fn subnormal_quotient_one_ulp_apart_passes() {
        // R2-1: `a / b` and `a * b.reciprocal()` can both round to subnormals
        // a single ULP apart. The old relative tolerance was
        // `max(|l|,|r|) * 1e-12`, which underflows to exactly 0.0 down here and
        // rejected the legitimate difference; the ULP comparison accepts it.
        let a = 3.773035157492667e-308_f64;
        let b = 766868.0_f64;
        let left = a.div(b);
        let right = a.mul(b.reciprocal());

        let ulps = |x: f64, y: f64| -> u64 {
            let (bx, by) = (x.to_bits() as i64, y.to_bits() as i64);
            (bx - by).unsigned_abs()
        };

        // 1. The ULP distance is small — the pair is the same quotient, twice rounded.
        assert!(
            ulps(left, right) <= 16,
            "ulp distance {} is too large (left={left:e}, right={right:e})",
            ulps(left, right)
        );
        // 2. The old relative tolerance would have rejected it: the product
        //    underflows to 0.0, so nothing but exact equality passes. This
        //    pins *why* the comparison is in ULPs.
        assert!(
            (left - right).abs() > left.abs().max(right.abs()) * 1e-12,
            "expected the relative tolerance to reject the pair (left={left:e}, right={right:e})"
        );
    }

    #[test]
    fn f64_reciprocal() {
        assert_approx_eq!(2.0f64.reciprocal(), 0.5);
        assert_approx_eq!(4.0f64.reciprocal(), 0.25);
    }

    #[test]
    fn f64_div() {
        assert_approx_eq!(10.0f64.div(4.0), 2.5);
    }

    #[test]
    fn f32_reciprocal() {
        assert!((2.0f32.reciprocal() - 0.5).abs() < 1e-6);
    }

    #[test]
    fn subnormal_div_itself_is_one() {
        // `reciprocal` overflows to `inf` for the smallest subnormal, so the
        // default `mul ∘ reciprocal` would give `inf` here.
        assert_eq!(f64::from_bits(1).div(f64::from_bits(1)), 1.0);
        assert_eq!(f32::from_bits(1).div(f32::from_bits(1)), 1.0);
    }

    #[test]
    fn zero_div_subnormal_is_zero() {
        // `0.0 * inf` is NaN; the true quotient is representable and is `0.0`.
        assert_eq!(0.0f64.div(f64::from_bits(1)), 0.0);
        assert_eq!(0.0f32.div(f32::from_bits(1)), 0.0);
    }
}

#[cfg(test)]
mod law_tests {
    use super::*;
    use crate::semiring::Semiring;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn f64_multiplicative_inverse(a in proptest::num::f64::NORMAL.prop_filter("non-zero", |x| x.abs() > 1e-10)) {
            let result = a.mul(a.reciprocal());
            prop_assert!((result - 1.0).abs() < 1e-6, "a={}, a*a^-1={}", a, result);
        }

        #[test]
        fn f64_div_is_mul_reciprocal(
            a in proptest::num::f64::NORMAL.prop_filter("bounded", |x| x.abs() < 1e6),
            b in proptest::num::f64::NORMAL.prop_filter("non-zero bounded", |x| x.abs() > 1e-10 && x.abs() < 1e6)
        ) {
            // Compare in ULPs, not with a relative epsilon: for subnormal
            // results max(|l|,|r|)·ε underflows to exactly 0.0 and rejects a
            // legitimate 1-ULP rounding difference (R2-1). Two roundings of
            // the same quotient differ by a handful of ULPs; 16 is generous.
            let left = a.div(b);
            let right = a.mul(b.reciprocal());
            // Same-sign only: bit patterns of opposite-signed floats are ~2^63
            // apart as integers and the subtraction overflows in debug. Both
            // sides here are roundings of the same quotient, so they share a
            // sign; do not reuse this helper across signs without an
            // ordered-bit mapping.
            let ulps = |x: f64, y: f64| -> u64 {
                let (bx, by) = (x.to_bits() as i64, y.to_bits() as i64);
                (bx - by).unsigned_abs()
            };
            prop_assert!(
                left == right || (left.is_nan() && right.is_nan()) || ulps(left, right) <= 16,
                "a/b={}, a*b^-1={}", left, right
            );
        }
    }
}
