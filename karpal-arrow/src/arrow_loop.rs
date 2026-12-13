// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use crate::arrow::Arrow;

/// ArrowLoop: an Arrow with a **single-pass seeded** feedback operation.
///
/// Takes an arrow from `(A, D)` to `(B, D)` and produces an arrow from `A` to `B`,
/// where `D: Default` supplies the initial feedback seed.
///
/// # Strict evaluation semantics (NOT Paterson's trace/fixpoint `ArrowLoop`)
///
/// In Haskell, `ArrowLoop::loop` relies on laziness to tie a recursive knot and
/// satisfies Paterson's trace laws — in particular **yanking**
/// (`loop(arr(swap)) == id`). Rust is strict, so [`loop_seeded`](ArrowLoop::loop_seeded)
/// performs **single-pass seeded projection**: it evaluates `f((a, D::default()))`
/// once and discards the returned feedback `D`.
///
/// Consequently, `loop_seeded` does **not** satisfy yanking:
/// `FnA::loop_seeded(FnA::arr(|(a, d): (i32, i32)| (d, a)))(7) == 0`, not `7`.
///
/// For **iterative convergence** on feedback equations with a finite fixpoint
/// (where yanking `loop_fixpoint(swap, 2)(7) == Some(7)` holds within the
/// iteration budget), use [`loop_fixpoint`].
///
/// # Law (single-pass seeded projection)
///
/// - `loop_seeded(f)(a) == f((a, D::default())).0`
///
/// [`loop_fixpoint`]: crate::fn_arrow::loop_fixpoint
pub trait ArrowLoop: Arrow {
    /// Run `f` once with `D::default()` as the feedback seed and return the `B` output.
    fn loop_seeded<A: Clone + 'static, B: Clone + 'static, D: Default + Clone + 'static>(
        f: Self::P<(A, D), (B, D)>,
    ) -> Self::P<A, B>;
}
