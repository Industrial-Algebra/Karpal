// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use karpal_diagram::Diagram;
use karpal_diagram::coherence::{ByNormalization, equivalent_proved};
use karpal_proof::rewrite::CheckedRewrite;

struct MarkerA;
struct MarkerB;

#[test]
fn equivalent_proved_returns_witness_when_diagrams_normalize_equally() {
    let a = Diagram::swap(1, 2).then(Diagram::swap(2, 1));
    let b = Diagram::identity(3);

    let witness: CheckedRewrite<(), MarkerA, MarkerB, ByNormalization> =
        equivalent_proved::<MarkerA, MarkerB>(&a, &b).expect("should prove equivalence");

    // The witness carries the evidence of the check that produced it, and has
    // no `witness()` constructor — it exists only because the check ran.
    assert_eq!(*witness.evidence(), ());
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

    let witness: CheckedRewrite<(), MarkerA, MarkerB, ByNormalization> =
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

    let witness: CheckedRewrite<(), MarkerA, MarkerB, ByNormalization> =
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
    let w: CheckedRewrite<usize, YankLeft, YankRight, ByYanking> =
        prove_yanking::<YankLeft, YankRight>(1);
    // the evidence is the arity whose yanking equations were checked
    assert_eq!(*w.evidence(), 1);
}

#[test]
fn prove_yanking_produces_witness_for_arity_2() {
    let w: CheckedRewrite<usize, YankLeft, YankRight, ByYanking> =
        prove_yanking::<YankLeft, YankRight>(2);
    assert_eq!(*w.evidence(), 2);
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

/// The Round 2 hole, as a compile-fail: a blanket `Justifies<A, B>` for the
/// runtime rules let `Rewrite::witness()` mint a "normalization proof" for
/// any two types with no diagram checked. The sealed rules must make both of
/// these fail to compile — asserted against a throwaway crate under
/// `target/`, so the deliberately-broken source is never a cargo target.
#[test]
fn the_runtime_rules_cannot_be_minted_without_the_check() {
    let crate_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .canonicalize()
        .unwrap();
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| crate_dir.join("..").join("target"));
    let dir = target
        .join("karpal-diagram-compile-fail")
        .join("unchecked_coherence");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("Cargo.toml"),
        format!(
            "[package]\nname = \"karpal-diagram-cf\"\nedition = \"2024\"\n\n[workspace]\n\n\
             [dependencies]\nkarpal-diagram = {{ path = {:?} }}\nkarpal-proof = {{ path = {:?} }}\n",
            crate_dir,
            crate_dir.join("..").join("karpal-proof"),
        ),
    )
    .unwrap();
    std::fs::write(
        dir.join("src/lib.rs"),
        r#"
use karpal_diagram::coherence::{ByNormalization, ByYanking};
use karpal_proof::rewrite::{Justifies, Rewrite};

struct Private;

// SAFETY: (never compiles) the sealed rules must not implement Justifies.
unsafe impl Justifies<u8, String> for ByNormalization {}
pub fn norm() -> Rewrite<u8, String, ByNormalization> { Rewrite::witness() }
pub fn yank() -> Rewrite<u8, String, ByYanking> { Rewrite::witness() }
// nor may the rule tokens themselves be constructed
pub fn mint() -> (ByNormalization, ByYanking) { (ByNormalization(Private), ByYanking(Private)) }
"#,
    )
    .unwrap();
    let out = std::process::Command::new(env!("CARGO"))
        .current_dir(&dir)
        .args(["build", "--offline"])
        .output()
        .expect("spawn cargo build");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        !out.status.success(),
        "a blanket Justifies for the runtime rules must not compile:\n{text}"
    );
    // E0200: a trait impl for a foreign type; E0451: private field.
    assert!(
        text.contains("E0200") || text.contains("E0117"),
        "Justifies impl must be rejected:\n{text}"
    );
    assert!(
        text.contains("E0451") || text.contains("private"),
        "the token constructor must be rejected:\n{text}"
    );
}
