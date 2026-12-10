// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! The published books' optics examples, compiled by `cargo test --doc`.
//!
//! Four pages ship examples their readers are expected to run:
//! `book/src/reference/optics.md`, `book/src/examples/domain-model-optics.md`,
//! and their Japanese translations alongside them. A broken one should fail CI,
//! not the reader. Every fence that has not explicitly opted out with
//! ` ```rust,ignore ` is copied verbatim into `book-examples.md`, and this item
//! makes rustdoc collect those copies as doctests.
//!
//! The sync check that keeps the copy in step is `tests/book_examples_sync.rs`:
//! it reads the books from the repository at **runtime**, so a published crate
//! (which ships this file and this item, but not the book) still tests cleanly.

#[doc = include_str!("../book-examples.md")]
pub struct BookExamples;
