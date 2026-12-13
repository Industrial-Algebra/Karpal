// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg_attr(not(feature = "std"), no_std)]
#![doc = include_str!("../README.md")]
#![doc = ""]
#![doc = "# Feature flags"]
#![doc = ""]
#![doc = "| Feature  | Default | Effect                                                  |"]
#![doc = "|----------|---------|---------------------------------------------------------|"]
#![doc = "| `std`    | yes     | Transformers + `St` hierarchy, using `std`'s `Box`/`Rc` |"]
#![doc = "| `alloc`  | via std | The same, on `alloc`'s `Box`/`Rc`, under `no_std`       |"]
#![doc = "| neither  |         | Only the [`MonadTrans`] trait definition (no instances) |"]
#![doc = ""]
#![doc = "# Laws"]
#![doc = ""]
#![doc = "The transformers are lawful relative to a lawful inner monad `M`. Each"]
#![doc = "transformer module documents the laws its operations satisfy; the law"]
#![doc = "suite in `tests/transformer_laws.rs` checks them by property test on"]
#![doc = "every inner monad the crate instantiates."]

#[cfg(all(not(feature = "std"), feature = "alloc"))]
extern crate alloc;

#[cfg(any(feature = "std", feature = "alloc"))]
pub mod classes;
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod except_t;
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod reader_t;
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod state_t;
pub mod trans;
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod writer_t;

pub use trans::MonadTrans;

#[cfg(any(feature = "std", feature = "alloc"))]
pub use classes::{ApplicativeSt, ChainSt, FunctorSt};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use except_t::{
    ExceptTF, except_t_catch, except_t_chain, except_t_fmap, except_t_pure, except_t_run,
    except_t_throw,
};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use reader_t::{
    ReaderT, ReaderTF, reader_t_ask, reader_t_chain, reader_t_fmap, reader_t_local, reader_t_pure,
    reader_t_reader, reader_t_run,
};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use state_t::{
    StateT, StateTF, state_t_chain, state_t_fmap, state_t_get, state_t_modify, state_t_pure,
    state_t_put, state_t_run,
};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use writer_t::{
    WriterTF, writer_t_chain, writer_t_fmap, writer_t_listen, writer_t_pass, writer_t_pure,
    writer_t_run, writer_t_tell,
};
