// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use karpal_verify::ObligationBundle;
use karpal_verify_derive::export_obligations;

struct Additive;

#[export_obligations(
    crate_name = "example",
    item_path = "Additive",
    carrier = "Int",
    semigroup(op = "combine"),
    monoid(op = "combine", identity = "empty")
)]
impl Additive {}

#[test]
fn macro_exports_bundle() {
    let bundle: ObligationBundle = Additive::karpal_obligation_bundle();
    assert_eq!(bundle.name, "Additive");
    assert_eq!(bundle.origin.crate_name, "example");
    assert_eq!(bundle.origin.item_path, "Additive");
    assert_eq!(bundle.obligations().len(), 3);
    assert_eq!(bundle.obligations()[0].name, "associativity");
}

struct GroupLike;

#[export_obligations(
    crate_name = "example",
    item_path = "GroupLike",
    carrier = "Int",
    group(op = "combine", identity = "empty", inverse = "invert")
)]
impl GroupLike {}

#[test]
fn macro_exports_group_bundle() {
    let bundle = GroupLike::karpal_obligation_bundle();
    let names = bundle
        .obligations()
        .iter()
        .map(|obligation| obligation.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(bundle.obligations().len(), 5);
    assert!(names.contains(&"left_inverse"));
    assert!(names.contains(&"right_inverse"));
}

struct SemiringLike;

#[export_obligations(
    crate_name = "example",
    item_path = "SemiringLike",
    carrier = "Int",
    semiring(add = "add", zero = "zero", mul = "mul", one = "one")
)]
impl SemiringLike {}

#[test]
fn macro_exports_semiring_bundle() {
    let bundle = SemiringLike::karpal_obligation_bundle();
    let names = bundle
        .obligations()
        .iter()
        .map(|obligation| obligation.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(bundle.obligations().len(), 11);
    assert!(names.contains(&"left_distributivity"));
    assert!(names.contains(&"right_distributivity"));
    assert!(names.contains(&"left_annihilation"));
    assert!(names.contains(&"right_annihilation"));
}

struct RingLike;

#[export_obligations(
    crate_name = "example",
    item_path = "RingLike",
    carrier = "Int",
    ring(add = "add", zero = "zero", neg = "neg", mul = "mul", one = "one")
)]
impl RingLike {}

#[test]
fn macro_exports_ring_bundle() {
    let bundle = RingLike::karpal_obligation_bundle();
    let names = bundle
        .obligations()
        .iter()
        .map(|obligation| obligation.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(bundle.obligations().len(), 13);
    assert!(names.contains(&"additive_left_inverse"));
    assert!(names.contains(&"additive_right_inverse"));
}

struct LatticeLike;

#[export_obligations(
    crate_name = "example",
    item_path = "LatticeLike",
    carrier = "Bool",
    lattice(meet = "meet", join = "join")
)]
impl LatticeLike {}

#[test]
fn macro_exports_lattice_bundle() {
    let bundle = LatticeLike::karpal_obligation_bundle();
    let names = bundle
        .obligations()
        .iter()
        .map(|obligation| obligation.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(bundle.obligations().len(), 7);
    assert!(names.contains(&"meet_associativity"));
    assert!(names.contains(&"absorption"));
}

#[test]
fn derived_group_passes_identity_and_inverse_in_order() {
    let bundle = GroupLike::karpal_obligation_bundle();
    let canonical = |name: &str| {
        bundle
            .obligations()
            .iter()
            .find(|obligation| obligation.name == name)
            .unwrap_or_else(|| panic!("group bundle should contain `{name}`"))
            .canonical()
    };
    assert_eq!(
        canonical("left_identity"),
        "karpal-obligation 2\nname 13:left_identity\nproperty 15:HasLeftIdentity\norigin 7:example :: 9:GroupLike\ntier External\nvariable 2:x0 : Int\nsymbol 7:combine ( 1:a : Int , 1:b : Int ) : Int uninterpreted\nsymbol 5:empty () : Int uninterpreted\nconclude (= (app 7:combine 2 (app 5:empty 0) (var 2:x0)) (var 2:x0))\n"
    );
    assert_eq!(
        canonical("right_identity"),
        "karpal-obligation 2\nname 14:right_identity\nproperty 16:HasRightIdentity\norigin 7:example :: 9:GroupLike\ntier External\nvariable 2:x0 : Int\nsymbol 7:combine ( 1:a : Int , 1:b : Int ) : Int uninterpreted\nsymbol 5:empty () : Int uninterpreted\nconclude (= (app 7:combine 2 (var 2:x0) (app 5:empty 0)) (var 2:x0))\n"
    );
    assert_eq!(
        canonical("left_inverse"),
        "karpal-obligation 2\nname 12:left_inverse\nproperty 12:left inverse\norigin 7:example :: 9:GroupLike\ntier External\nvariable 2:x0 : Int\nsymbol 7:combine ( 1:a : Int , 1:b : Int ) : Int uninterpreted\nsymbol 5:empty () : Int uninterpreted\nsymbol 6:invert ( 1:a : Int ) : Int uninterpreted\nconclude (= (app 7:combine 2 (app 6:invert 1 (var 2:x0)) (var 2:x0)) (app 5:empty 0))\n"
    );
    assert_eq!(
        canonical("right_inverse"),
        "karpal-obligation 2\nname 13:right_inverse\nproperty 13:right inverse\norigin 7:example :: 9:GroupLike\ntier External\nvariable 2:x0 : Int\nsymbol 7:combine ( 1:a : Int , 1:b : Int ) : Int uninterpreted\nsymbol 5:empty () : Int uninterpreted\nsymbol 6:invert ( 1:a : Int ) : Int uninterpreted\nconclude (= (app 7:combine 2 (var 2:x0) (app 6:invert 1 (var 2:x0))) (app 5:empty 0))\n"
    );
}

#[test]
fn derive_multiplication_uses_mul() {
    let bundle = RingLike::karpal_obligation_bundle();
    let obligation = bundle
        .obligations()
        .iter()
        .find(|obligation| obligation.name == "mul_associativity")
        .expect("ring bundle should contain the multiplication associativity obligation");
    let expected = "karpal-obligation 2\nname 17:mul_associativity\nproperty 13:associativity\norigin 7:example :: 8:RingLike\ntier External\nvariable 2:x0 : Int\nvariable 2:x1 : Int\nvariable 2:x2 : Int\nsymbol 3:mul ( 1:a : Int , 1:b : Int ) : Int uninterpreted\nconclude (= (app 3:mul 2 (app 3:mul 2 (var 2:x0) (var 2:x1)) (var 2:x2)) (app 3:mul 2 (var 2:x0) (app 3:mul 2 (var 2:x1) (var 2:x2))))\n";
    assert_eq!(obligation.canonical(), expected);
}
