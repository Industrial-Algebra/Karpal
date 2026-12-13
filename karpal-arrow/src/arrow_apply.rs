// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use crate::arrow::Arrow;

/// ArrowApply: an Arrow that can apply arrows from within the computation.
///
/// Equivalent in power to Monad (`ArrowApply ≅ Monad` via Kleisli) when
/// `Self::P<A, B>: Clone` so arrows can be carried as objects in the category.
///
/// Laws (Hughes / Paterson):
/// - Identity: `compose(app(), first(arr(|a| arr(move |b| (a, b))))) == id()`
/// - Precomposition: `compose(app(), first(arr(|f| compose(f, g)))) == compose(app(), second(g))`
/// - Postcomposition: `compose(app(), first(arr(|f| compose(h, f)))) == compose(h, app())`
pub trait ArrowApply: Arrow {
    /// Apply an arrow received as the first component of the input pair to the second component.
    fn app<A: Clone + 'static, B: Clone + 'static>() -> Self::P<(Self::P<A, B>, A), B>;
}
