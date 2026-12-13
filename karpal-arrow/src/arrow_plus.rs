// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use crate::arrow_zero::ArrowZero;

/// ArrowPlus: an ArrowZero with an associative pointwise combination operation.
///
/// For [`KleisliF`](crate::KleisliF), `plus(f, g)` evaluates **both** `f(a)`
/// and `g(a)` eagerly and combines the results via `M::alt`:
/// - For `OptionF`, this selects the left `Some` result (but still evaluates `g`).
/// - For `VecF`, this concatenates both output vectors.
///
/// Laws:
/// - Associativity: `plus(plus(f, g), h) == plus(f, plus(g, h))`
/// - Left identity: `plus(zero_arrow(), f) == f`
/// - Right identity: `plus(f, zero_arrow()) == f`
pub trait ArrowPlus: ArrowZero {
    /// Combine two arrows `f` and `g` pointwise.
    fn plus<A: Clone + 'static, B: Clone + 'static>(
        f: Self::P<A, B>,
        g: Self::P<A, B>,
    ) -> Self::P<A, B>;
}
