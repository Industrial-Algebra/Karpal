// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Non-`Clone` witnesses for the bounds the 0.10 audit removed.
//!
//! Each of these compiles only because the named `Clone` bound is gone. If a
//! bound is reintroduced, this file fails to *compile* — which is the point
//! (MIGRATION §2 said the relaxations were "pinned by tests"; before this file
//! they were not, and restoring all five bounds still passed 118/118).

use std::rc::Rc;

use karpal_core::hkt::OptionF;
use karpal_effect::{
    ChainSt, StateT, StateTF, reader_t_ask, state_t_chain, state_t_modify, state_t_pure,
    state_t_put,
};

/// A state/environment type that is deliberately not `Clone` (and not `Copy`).
#[derive(Debug, PartialEq)]
struct Tagged(i32);

/// A value type that is not `Clone`, for `pure`'s `A` is unaffected — `pure`
/// still needs `A: Clone`; this witness is about `S`, not `A`.
#[test]
fn state_t_pure_accepts_non_clone_state() {
    // S = Tagged (not Clone). A = i32.
    let p = state_t_pure::<Tagged, OptionF, i32>(5);
    assert_eq!(p(Tagged(1)), Some((Tagged(1), 5)));
}

#[test]
fn state_t_chain_accepts_non_clone_state() {
    // S = Tagged; chain a state-reading first action into a pure continuation.
    // Built directly rather than via `lift`: `MonadTrans for StateTF` keeps
    // `S: Clone` (it stamps the incoming state onto every inner result), a bound
    // the audit deliberately left in place.
    let first: StateT<Tagged, OptionF, i32> = Rc::new(|st: Tagged| Some((st, 1)));
    let prog = state_t_chain::<Tagged, OptionF, i32, i32>(first, |v| {
        state_t_pure::<Tagged, OptionF, i32>(v + 1)
    });
    assert_eq!(prog(Tagged(9)), Some((Tagged(9), 2)));
}

#[test]
fn state_t_chain_st_impl_accepts_non_clone_state() {
    // exercises `impl ChainSt for StateTF<S, M>` itself, not the free function
    let first: StateT<Tagged, OptionF, i32> = Rc::new(|st: Tagged| Some((st, 1)));
    let prog = <StateTF<Tagged, OptionF> as ChainSt>::chain_st(first, |v| {
        state_t_pure::<Tagged, OptionF, i32>(v * 10)
    });
    assert_eq!(prog(Tagged(3)), Some((Tagged(3), 10)));
}

#[test]
fn state_t_modify_accepts_non_clone_state() {
    // the bound removed from `modify` was on `S`; `modify` needs A = ()
    let m = state_t_modify::<Tagged, OptionF>(|_s: Tagged| Tagged(42));
    // it also runs: modify replaces the state and yields ()
    assert_eq!(m(Tagged(-5)), Some((Tagged(42), ())));
}

#[test]
fn reader_t_ask_accepts_non_clone_environment() {
    // E = Tagged (not Clone)
    let ask = reader_t_ask::<Tagged, OptionF>();
    assert_eq!(ask(Tagged(4)), Some(Tagged(4)));
}

/// The other side of the ledger, stated so the file is not one-sided: `put`,
/// `get`, and `MonadTrans for StateTF` *keep* `S: Clone` because each one
/// reuses the incoming state (returning it twice, or stamping it onto every
/// inner result). Those bounds are visible in their signatures and are
/// deliberately not witnessed here.
#[test]
fn put_keeps_its_clone_bound_and_still_runs() {
    let p = state_t_put::<i32, OptionF>(7);
    assert_eq!(p(0), Some((7, ())));
}
