// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Every symbol the discovery catalog attributes to this crate must exist at
//! the path the catalog names.
//!
//! `karpal-discovery/data/concepts.toml` lists `karpal-effect::<item>` paths
//! for its concepts. Those paths are *string* metadata, so a renamed or
//! un-exported item would silently point at nothing (which is exactly what
//! happened: fourteen helper paths named items that lived only in submodules).
//!
//! This test closes that in both directions:
//!
//! 1. [`every_catalog_symbol_resolves`] compiles a `use` of each listed item —
//!    a path that does not exist fails to *compile*, not just to run.
//! 2. [`witness_list_matches_the_catalog`] reads the catalog at runtime and
//!    asserts the witness list and the catalog's `karpal-effect::` entries are
//!    the same set — so adding a symbol to one side without the other fails.
//!    Inside the Karpal source checkout the catalog is a required input: a
//!    missing file is drift, and is reported, not skipped (the decision is
//!    Cargo's — see [`common`]). Only a published crate, where the repository
//!    is not alongside, skips.

// The witness: one `use` line per catalog path. Keep this list and
// `data/concepts.toml` in lockstep; the sync test below enforces it.

mod common;

use karpal_effect::{
    ApplicativeSt, ChainSt, ExceptTF, FunctorSt, MonadTrans, ReaderTF, StateTF, WriterTF,
    except_t_catch, except_t_run, except_t_throw, reader_t_ask, reader_t_local, reader_t_run,
    state_t_get, state_t_modify, state_t_put, state_t_run, writer_t_listen, writer_t_pass,
    writer_t_run, writer_t_tell,
};

/// The catalog paths, as strings, for the sync test. Mirrors the `use` above.
const WITNESS: &[&str] = &[
    "karpal-effect::MonadTrans",
    "karpal-effect::ReaderTF",
    "karpal-effect::reader_t_ask",
    "karpal-effect::reader_t_local",
    "karpal-effect::reader_t_run",
    "karpal-effect::StateTF",
    "karpal-effect::state_t_get",
    "karpal-effect::state_t_put",
    "karpal-effect::state_t_modify",
    "karpal-effect::state_t_run",
    "karpal-effect::WriterTF",
    "karpal-effect::writer_t_tell",
    "karpal-effect::writer_t_listen",
    "karpal-effect::writer_t_pass",
    "karpal-effect::writer_t_run",
    "karpal-effect::ExceptTF",
    "karpal-effect::except_t_throw",
    "karpal-effect::except_t_catch",
    "karpal-effect::except_t_run",
    "karpal-effect::FunctorSt",
    "karpal-effect::ApplicativeSt",
    "karpal-effect::ChainSt",
];

#[test]
// The point of this test is to spell each catalog path at its full type, so
// nested fn-pointer annotations are intentional here (not an API surface).
#[allow(clippy::type_complexity)]
fn every_catalog_symbol_resolves() {
    use karpal_core::hkt::{HKT, OptionF};
    type Opt<A> = <OptionF as HKT>::Of<A>;
    type Rsl<A> = Opt<Result<A, i32>>;
    type Fm = fn(Opt<i32>, fn(i32) -> i32) -> Opt<i32>;
    type Ch = fn(Opt<i32>, fn(i32) -> Opt<i32>) -> Opt<i32>;
    type Rd<A> = <ReaderTF<i32, OptionF> as HKT>::Of<A>;
    type St<A> = <StateTF<i32, OptionF> as HKT>::Of<A>;
    type Wr<A> = Opt<(A, String)>;
    type Markers = (
        WriterTF<String, OptionF>,
        ExceptTF<i32, OptionF>,
        StateTF<i32, OptionF>,
        ReaderTF<i32, OptionF>,
    );

    // Types and traits: a path that does not exist fails to compile.
    let _: fn(i32) -> Opt<i32> = <OptionF as ApplicativeSt>::pure_st;
    let _: Fm = <OptionF as FunctorSt>::fmap_st::<i32, i32>;
    let _: Ch = <OptionF as ChainSt>::chain_st::<i32, i32>;
    let _: Rd<i32> = <ReaderTF<i32, OptionF> as MonadTrans<OptionF>>::lift(Some(0));
    let _: Option<Markers> = None; // the four marker types, as a type

    // Functions: each import is taken as a value, so an unused-import lint
    // cannot hide a name that drifted, and a missing one fails to link.
    let _: fn(i32) -> Rsl<i32> = except_t_throw::<i32, OptionF, i32>;
    let _: fn(Rsl<i32>) -> Rsl<i32> = except_t_run::<i32, OptionF, i32>;
    type Catch = fn(Rsl<i32>, fn(i32) -> Rsl<i32>) -> Rsl<i32>;
    let _: Catch = except_t_catch::<i32, OptionF, i32>;
    let _: fn() -> Rd<i32> = reader_t_ask::<i32, OptionF>;
    type Local = fn(fn(i32) -> i32, Rd<i32>) -> Rd<i32>;
    let _: Local = reader_t_local::<i32, OptionF, i32>;
    let _: fn(&dyn Fn(i32) -> Opt<i32>, i32) -> Opt<i32> = reader_t_run::<i32, OptionF, i32>;
    let _: fn() -> St<i32> = state_t_get::<i32, OptionF>;
    let _: fn(i32) -> St<()> = state_t_put::<i32, OptionF>;
    let _: fn(fn(i32) -> i32) -> St<()> = state_t_modify::<i32, OptionF>;
    type StRun = fn(&dyn Fn(i32) -> Opt<(i32, i32)>, i32) -> Opt<(i32, i32)>;
    let _: StRun = state_t_run::<i32, OptionF, i32>;
    let _: fn(String) -> Wr<()> = writer_t_tell::<String, OptionF>;
    let _: fn(Wr<i32>) -> Opt<((i32, String), String)> = writer_t_listen::<String, OptionF, i32>;
    /// `pass` input.
    type PassIn = Opt<((i32, Box<dyn Fn(String) -> String>), String)>;
    let _: fn(PassIn) -> Wr<i32> = writer_t_pass::<String, OptionF, i32>;
    let _: fn(Wr<i32>) -> Wr<i32> = writer_t_run::<String, OptionF, i32>;
}

#[test]
fn witness_list_matches_the_catalog() {
    let co = match common::source_checkout() {
        common::Where::Published => {
            // Published crate: no repository alongside. The compile-time witness
            // above still ran; only the two-sided sync is skipped.
            eprintln!("skipping: the crate is not inside the Karpal source checkout");
            return;
        }
        common::Where::Source(co) => co,
    };
    // The catalog lives in the `karpal-discovery` package; its directory is
    // taken from Cargo's member list, so the workspace layout is not assumed.
    let discovery = co.package_dir("karpal-discovery").unwrap_or_else(|| {
        panic!(
            "the workspace at {} has no member package `karpal-discovery`, whose catalog this test checks",
            co.root.display()
        )
    });
    const CATALOG: &str = "data/concepts.toml";
    let path = discovery.join(CATALOG);
    let text = common::require(discovery, CATALOG);
    // Every string VALUE in the parsed document that names a karpal-effect path.
    // The file is parsed as TOML, not split on quotes: a quote inside a comment
    // or a multi-line string is not a value, and a real parser is the only way
    // to tell. Any key may carry a symbol path, so the whole tree is walked.
    let doc: toml::Value = toml::from_str(&text)
        .unwrap_or_else(|e| panic!("{} is not valid TOML: {e}", path.display()));
    let mut catalog: Vec<&str> = Vec::new();
    collect_effect_paths(&doc, &mut catalog);
    catalog.sort_unstable();
    catalog.dedup();
    let mut witness: Vec<&str> = WITNESS.to_vec();
    witness.sort_unstable();
    assert_eq!(
        catalog, witness,
        "karpal-discovery/data/concepts.toml `karpal-effect::` paths and the witness list \
         in this test differ — keep them in lockstep"
    );
}

/// Collect every string value under `v` that starts with `karpal-effect::`.
fn collect_effect_paths<'a>(v: &'a toml::Value, out: &mut Vec<&'a str>) {
    match v {
        toml::Value::String(s) => {
            if s.starts_with("karpal-effect::") {
                out.push(s.as_str());
            }
        }
        toml::Value::Array(items) => items.iter().for_each(|i| collect_effect_paths(i, out)),
        toml::Value::Table(t) => t.values().for_each(|i| collect_effect_paths(i, out)),
        _ => {}
    }
}

#[test]
fn a_quoted_path_inside_a_comment_is_not_a_symbol() {
    // regression for the quote-splitting reader: this comment names a symbol
    // that is not a value, and must not be reported as one
    let doc: &str = r#"
        # a comment with "karpal-effect::ghost_fn" in quotes
        symbol_refs = ["karpal-effect::MonadTrans"]
        note = "mentions karpal-effect::not_a_symbol_path mid-string"
    "#;
    let doc: toml::Value = toml::from_str(doc).unwrap();
    let mut found = Vec::new();
    collect_effect_paths(&doc, &mut found);
    assert_eq!(found, ["karpal-effect::MonadTrans"]);
}
