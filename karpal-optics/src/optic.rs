// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! The [`Optic`] marker trait shared by every optic family.

/// Marker trait for all optics.
///
/// This trait exists to unify the optic family under a single taxonomy.
/// Exactly the eight optic types implement it: [`Iso`](crate::Iso),
/// [`Lens`](crate::Lens), [`Prism`](crate::Prism),
/// [`Traversal`](crate::Traversal), [`Setter`](crate::Setter),
/// [`Fold`](crate::Fold), [`Getter`](crate::Getter) and
/// [`Review`](crate::Review). It carries no methods; the shared behaviour of the
/// family is the `Clone + Send + Sync` representation plus the conversions
/// between families.
pub trait Optic {}
