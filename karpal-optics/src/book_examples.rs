// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! The books' and READMEs' optics examples, compiled by `cargo test --doc`.
//!
//! An **optics example** is a runnable fence that names this crate, or that
//! compiles only when this crate's name is available -- the guard decides that
//! by compiling the fence in this crate's doctest environment, with and without
//! the crate, not by reading it. Every optics example that has not opted out
//! with ` ```rust,ignore ` is copied verbatim into `book-examples.md`, and this
//! item makes rustdoc collect the copies as doctests, so that a broken one
//! fails CI and not the reader. The pages come from the books beside the crate
//! and the READMEs, and their count is printed by the guard on every run.
//!
//! The sync check that keeps the copy in step is `tests/book_examples_sync.rs`:
//! it reads the books from the repository at **runtime**, so a published crate
//! (which ships this file and this item, but not the book) still tests cleanly.

#[doc = include_str!("../book-examples.md")]
pub struct BookExamples;
