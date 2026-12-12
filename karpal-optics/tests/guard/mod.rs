// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Code shared by the guard's test targets.
//!
//! [`reach`] is the compiler-backed rule: whether a runnable fence needs this
//! crate's name to compile, asked of the compiler in the arguments cargo
//! gives this crate's doctests.

pub mod reach;
