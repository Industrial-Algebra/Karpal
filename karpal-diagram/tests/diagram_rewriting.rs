// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use karpal_diagram::Diagram;
use karpal_diagram::coherence::{ByNormalization, equivalent_proved};

struct MarkerA;
struct MarkerB;

#[test]
fn equivalent_proved_returns_witness_when_diagrams_normalize_equally() {
    let a = Diagram::swap(1, 2).then(Diagram::swap(2, 1));
    let b = Diagram::identity(3);

    let witness: ByNormalization<MarkerA, MarkerB> =
        equivalent_proved::<MarkerA, MarkerB>(&a, &b).expect("should prove equivalence");

    // The proof carries the evidence of the check that produced it: the normal
    // form both diagrams reduced to. It exists only because the check ran.
    assert_eq!(witness.evidence(), &Diagram::identity(3).normalize());
}

#[test]
fn equivalent_proved_returns_none_when_diagrams_differ() {
    let a = Diagram::box_("f", 1, 1);
    let b = Diagram::box_("g", 1, 1);

    assert!(equivalent_proved::<MarkerA, MarkerB>(&a, &b).is_none());
}

#[test]
fn equivalent_proved_handles_yanking_equivalence() {
    let a = Diagram::identity(1);
    let yanked = Diagram::cup(1)
        .parallel(Diagram::identity(1))
        .then(Diagram::identity(1).parallel(Diagram::cap(1)));

    let witness: ByNormalization<MarkerA, MarkerB> =
        equivalent_proved::<MarkerA, MarkerB>(&a, &yanked.normalize())
            .expect("normalized yanking equals identity");

    let _ = witness;
}

#[test]
fn equivalent_proved_handles_associativity_equivalence() {
    let a = Diagram::box_("f", 1, 1)
        .then(Diagram::box_("g", 1, 1))
        .then(Diagram::box_("h", 1, 1));
    let b = Diagram::box_("f", 1, 1).then(Diagram::box_("g", 1, 1).then(Diagram::box_("h", 1, 1)));

    let witness: ByNormalization<MarkerA, MarkerB> =
        equivalent_proved::<MarkerA, MarkerB>(&a, &b).expect("associativity should normalize");

    let _ = witness;
}

// ---------------------------------------------------------------------------
// Compact-closed / yanking witnesses
// ---------------------------------------------------------------------------

use karpal_diagram::coherence::{ByYanking, prove_yanking};

struct YankLeft;
struct YankRight;

#[test]
fn prove_yanking_produces_witness_for_arity_1() {
    let w: ByYanking<YankLeft, YankRight> = prove_yanking::<YankLeft, YankRight>(1);
    // the evidence is the arity whose yanking equations were checked
    assert_eq!(w.evidence(), 1);
}

#[test]
fn prove_yanking_produces_witness_for_arity_2() {
    let w: ByYanking<YankLeft, YankRight> = prove_yanking::<YankLeft, YankRight>(2);
    assert_eq!(w.evidence(), 2);
}

#[test]
fn yanking_diagrams_normalize_to_identity() {
    // Left yanking
    let left = Diagram::cup(1)
        .parallel(Diagram::identity(1))
        .then(Diagram::identity(1).parallel(Diagram::cap(1)));
    assert!(left.equivalent_to(&Diagram::identity(1)));

    // Right yanking
    let right = Diagram::identity(1)
        .parallel(Diagram::cup(1))
        .then(Diagram::cap(1).parallel(Diagram::identity(1)));
    assert!(right.equivalent_to(&Diagram::identity(1)));
}

// ---------------------------------------------------------------------------
// Soundness of the runtime proofs
// ---------------------------------------------------------------------------

/// Shared by every consumer below, so that a negative case differs from its
/// positive controls by exactly one expression.
const PREAMBLE: &str = "use karpal_diagram::Diagram;\n\
use karpal_diagram::{ByNormalization, ByYanking, PentagonIdentity, equivalent_proved, prove_yanking};\n\
use karpal_proof::rewrite::{Justifies, Rewrite};\n\
struct L;\nstruct R;\n";

/// (name, item appended to the preamble, diagnostics the rejection must name,
/// whether it must compile). Each negative case is its own crate with ONE
/// forbidden expression: Round 3 R3-2 showed that bundling several errors in
/// one source lets the guard pass on the wrong one.
const CONSUMERS: &[(&str, &str, &[&str], bool)] = &[
    (
        "norm_witness",
        "fn f() { let _: Rewrite<L, R, ByNormalization<L, R>> = Rewrite::witness(); }",
        &["E0277", "Justifies<L, R>", "ByNormalization<L, R>"],
        false,
    ),
    (
        "yank_witness",
        "fn f() { let _: Rewrite<L, R, ByYanking<L, R>> = Rewrite::witness(); }",
        &["E0277", "Justifies<L, R>", "ByYanking<L, R>"],
        false,
    ),
    (
        "norm_field",
        "fn f() { let _ = ByNormalization::<L, R> { normalized: Diagram::identity(0), \
         _markers: core::marker::PhantomData }; }",
        &["private", "ByNormalization"],
        false,
    ),
    (
        "yank_field",
        "fn f() { let _ = ByYanking::<L, R> { arity: 1, _markers: core::marker::PhantomData }; }",
        &["private", "ByYanking"],
        false,
    ),
    (
        "norm_default",
        "fn f() { let _: ByNormalization<L, R> = Default::default(); }",
        &["ByNormalization<L, R>", "Default"],
        false,
    ),
    (
        "yank_default",
        "fn f() { let _: ByYanking<L, R> = Default::default(); }",
        &["ByYanking<L, R>", "Default"],
        false,
    ),
    (
        // Round 3 R3-1: a public safe `new` in another crate cannot be
        // restricted to the checking function. Pin that none exists.
        "norm_new",
        "fn f() { let _: ByNormalization<L, R> = ByNormalization::new(Diagram::identity(0)); }",
        &["ByNormalization", "new"],
        false,
    ),
    (
        "yank_new",
        "fn f() { let _: ByYanking<L, R> = ByYanking::new(1); }",
        &["ByYanking", "new"],
        false,
    ),
    (
        "positive_norm",
        "fn f() -> ByNormalization<L, R> { equivalent_proved::<L, R>(&Diagram::identity(1), \
         &Diagram::identity(1)).unwrap() }",
        &[],
        true,
    ),
    (
        "positive_yank",
        "fn f() -> ByYanking<L, R> { prove_yanking::<L, R>(1) }",
        &[],
        true,
    ),
    (
        // The harness can compile a `witness()` when a rule DOES justify the
        // endpoints: the E0277 above is the missing impl, not a broken fixture.
        "positive_law",
        "fn f() { let _: Rewrite<(((L, R), L), R), (L, (R, (L, R))), PentagonIdentity> = \
         Rewrite::witness(); }",
        &[],
        true,
    ),
];

/// Errors that mean the *fixture* is broken (a typo, a missing import), never
/// that the forbidden expression was rejected for the pinned reason.
const UNRELATED: &[&str] = &[
    "cannot find",
    "unresolved",
    "E0412",
    "E0425",
    "E0426",
    "E0432",
    "E0433",
    "E0463",
];

#[test]
fn the_runtime_proofs_cannot_be_minted_without_the_check() {
    let crate_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .canonicalize()
        .unwrap();
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| crate_dir.join("..").join("target"));
    let base = target.join("karpal-diagram-compile-fail");
    // This invocation's own directory, unique per process and instant: a
    // fixed name, deleted at start, made two concurrent invocations delete
    // each other's crates (Round 4 R4-3). It is removed when `scratch` is
    // dropped — on success, on a failed assertion, on a panic (Round 6 R6-4).
    // The cache is partitioned by build context (cargo binary and every
    // `PATH` / `RUST*` / `CARGO*` variable): two guards under two pinned
    // toolchains sharing one cache collide on compiler artifacts (Round 7 F4).
    // Each consumer's name goes with exactly one source (`CONSUMERS`), so a
    // shared artifact within one context is never wrong.
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let scratch = RemoveOnDrop(base.join(format!("soundness-{}-{nanos}", std::process::id())));
    let mut ctx_vars: Vec<_> = std::env::vars_os()
        .filter(|(name, _)| {
            let n = name.to_string_lossy();
            n == "PATH" || n == "CARGO" || n.starts_with("RUST") || n.starts_with("CARGO_")
        })
        .collect();
    ctx_vars.sort();
    let mut ctx_hash = std::collections::hash_map::DefaultHasher::new();
    std::hash::Hash::hash(env!("CARGO"), &mut ctx_hash);
    for (name, value) in &ctx_vars {
        std::hash::Hash::hash(name, &mut ctx_hash);
        std::hash::Hash::hash(value, &mut ctx_hash);
    }
    let shared_target = base.join(format!(
        "cache-{:016x}",
        std::hash::Hasher::finish(&ctx_hash)
    ));
    let mut verdicts = Vec::new();

    for (name, item, expected, must_compile) in CONSUMERS {
        let dir = scratch.0.join("consumers").join(name);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(
            dir.join("Cargo.toml"),
            format!(
                "[package]\nname = \"karpal-diagram-{name}\"\nedition = \"2024\"\n\n[workspace]\n\n\
                 [dependencies]\nkarpal-diagram = {{ path = {:?} }}\nkarpal-proof = {{ path = {:?} }}\n",
                crate_dir,
                crate_dir.join("..").join("karpal-proof"),
            ),
        )
        .unwrap();
        std::fs::write(dir.join("src/lib.rs"), format!("{PREAMBLE}{item}\n")).unwrap();
        let out = std::process::Command::new(env!("CARGO"))
            .current_dir(&dir)
            .env("CARGO_TARGET_DIR", &shared_target)
            .args(["build", "--offline"])
            .output()
            .unwrap_or_else(|e| panic!("spawn cargo build: {e}"));
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let compiled = out.status.success();
        let problem = if *must_compile {
            (!compiled).then(|| format!("positive control did not compile:\n{text}"))
        } else if compiled {
            Some("FORGED: the forbidden expression compiled".to_string())
        } else {
            let missing: Vec<_> = expected
                .iter()
                .filter(|frag| !text.contains(**frag))
                .collect();
            let unrelated: Vec<_> = UNRELATED
                .iter()
                .filter(|code| text.contains(**code))
                .collect();
            if !missing.is_empty() {
                Some(format!("rejected, but not naming {missing:?}:\n{text}"))
            } else if !unrelated.is_empty() {
                Some(format!(
                    "rejected only for an unrelated reason {unrelated:?} (broken fixture):\n{text}"
                ))
            } else {
                None
            }
        };
        verdicts.push((name.to_string(), problem));
    }

    let failed: Vec<_> = verdicts.iter().filter(|(_, v)| v.is_some()).collect();
    assert!(
        failed.is_empty(),
        "runtime-proof consumers:\n{}",
        failed
            .iter()
            .map(|(n, v)| format!("--- {n}\n{}", v.as_deref().unwrap_or("")))
            .collect::<Vec<_>>()
            .join("\n")
    );
}

/// A directory removed when dropped, however the owning test ends.
struct RemoveOnDrop(std::path::PathBuf);

impl Drop for RemoveOnDrop {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
