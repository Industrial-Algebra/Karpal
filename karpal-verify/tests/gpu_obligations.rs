// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(any(feature = "std", feature = "alloc"))]

mod common;

use std::collections::BTreeMap;

use common::{Value, law_holds};
use karpal_verify::{GpuObligationBundle, Origin, Sort, Term};

fn origin() -> Origin {
    Origin::new("karpal-verify-tests", "gpu_obligations")
}

fn gpu_domains() -> BTreeMap<Sort, Vec<Value>> {
    let mut domains = BTreeMap::new();
    domains.insert(Sort::Int, vec![Value::Int(0), Value::Int(1)]);
    domains
}

fn kernel_predicates_only(name: &str, _args: &[Value]) -> Option<Value> {
    match name {
        "aligned_to"
        | "divisible_by"
        | "within_dispatch_limit"
        | "numerically_correct_under_exact_match" => Some(Value::Bool(true)),
        _ => None,
    }
}

fn has_false_conjunct(term: &Term) -> bool {
    match term {
        Term::And(terms) => terms.contains(&Term::Bool(false)),
        _ => false,
    }
}

fn mentions_le(term: &Term) -> bool {
    match term {
        Term::App { function, args } => function == "le" || args.iter().any(mentions_le),
        Term::Arith { args, .. } => args.iter().any(mentions_le),
        Term::Eq(left, right) => mentions_le(left) || mentions_le(right),
        Term::And(terms) | Term::Or(terms) => terms.iter().any(mentions_le),
        Term::Not(inner) => mentions_le(inner),
        Term::Implies(lhs, rhs) => mentions_le(lhs) || mentions_le(rhs),
        _ => false,
    }
}

#[test]
fn every_gpu_builder_validates() {
    let bundle = GpuObligationBundle::metal_kernel("kernel", origin())
        .with_buffer_alignment("buf", 256)
        .with_workgroup_divisibility("n", 64)
        .with_dispatch_limit("threads", 1024)
        .with_kernel_determinism("k")
        .with_numerical_correctness("k", 5, 100)
        .into_bundle();
    assert_eq!(bundle.obligations().len(), 5);
    for obligation in bundle.obligations() {
        assert_eq!(
            obligation.validate(),
            Ok(()),
            "obligation {} failed: {:?}",
            obligation.name,
            obligation.validate()
        );
    }
    assert_eq!(bundle.validate(), Ok(()));
}

#[test]
fn numerical_correctness_constrains_the_literals() {
    let bundle = GpuObligationBundle::metal_kernel("kernel", origin())
        .with_numerical_correctness("k", 5, 100)
        .into_bundle();
    let obligation = &bundle.obligations()[0];
    assert_eq!(obligation.validate(), Ok(()));
    assert!(
        !obligation
            .variables()
            .any(|declaration| declaration.name() == "threshold" || declaration.name() == "trials")
    );
    let kernel = obligation
        .variables()
        .next()
        .expect("numerical correctness binds the kernel variable")
        .name()
        .to_string();
    match &obligation.conclusion {
        Term::And(terms) => {
            assert_eq!(terms.len(), 3);
            assert_eq!(terms[0], Term::Bool(true));
            assert_eq!(terms[1], Term::Bool(true));
            assert_eq!(
                terms[2],
                Term::app(
                    "numerically_correct_under_exact_match",
                    [Term::var(kernel), Term::int(5), Term::int(100)]
                )
            );
        }
        other => panic!("expected conjunction, got {other:?}"),
    }

    let dispatch = GpuObligationBundle::metal_kernel("kernel", origin())
        .with_dispatch_limit("threads", 1024)
        .into_bundle();
    let dispatch_obligation = &dispatch.obligations()[0];
    assert_eq!(dispatch_obligation.validate(), Ok(()));
    let grid = dispatch_obligation
        .variables()
        .next()
        .expect("dispatch limit binds the grid variable")
        .name()
        .to_string();
    match &dispatch_obligation.conclusion {
        Term::And(terms) => {
            assert_eq!(terms.len(), 2);
            assert_eq!(terms[0], Term::Bool(true));
            assert_eq!(
                terms[1],
                Term::app("within_dispatch_limit", [Term::var(grid), Term::int(1024)])
            );
        }
        other => panic!("expected conjunction, got {other:?}"),
    }
}

#[test]
fn an_out_of_range_literal_bound_makes_the_gpu_obligation_false() {
    let domains = gpu_domains();
    let out_of_range = vec![
        GpuObligationBundle::metal_kernel("kernel", origin())
            .with_numerical_correctness("k", -1, 16)
            .into_bundle()
            .into_obligations()
            .remove(0),
        GpuObligationBundle::metal_kernel("kernel", origin())
            .with_numerical_correctness("k", 5, 0)
            .into_bundle()
            .into_obligations()
            .remove(0),
        GpuObligationBundle::metal_kernel("kernel", origin())
            .with_dispatch_limit("grid", -1)
            .into_bundle()
            .into_obligations()
            .remove(0),
        GpuObligationBundle::metal_kernel("kernel", origin())
            .with_workgroup_divisibility("threads", 0)
            .into_bundle()
            .into_obligations()
            .remove(0),
        GpuObligationBundle::metal_kernel("kernel", origin())
            .with_buffer_alignment("buf", 0)
            .into_bundle()
            .into_obligations()
            .remove(0),
    ];
    for obligation in &out_of_range {
        assert_eq!(
            obligation.validate(),
            Ok(()),
            "{} should validate",
            obligation.name
        );
        assert!(
            has_false_conjunct(&obligation.conclusion),
            "{} conclusion must contain Term::Bool(false) as a conjunct: {:?}",
            obligation.name,
            obligation.conclusion
        );
        let result = law_holds(obligation, &domains, &kernel_predicates_only);
        assert_ne!(
            result,
            Ok(true),
            "{} must never be vacuous/true",
            obligation.name
        );
        let message = result.expect_err("out-of-range bound must be false");
        assert!(
            message.contains("violates conclusion") && message.contains("Some(Bool(false))"),
            "{} should fail with a false conclusion, got: {message}",
            obligation.name
        );
    }

    let in_range = vec![
        GpuObligationBundle::metal_kernel("kernel", origin())
            .with_numerical_correctness("k", 5, 16)
            .into_bundle()
            .into_obligations()
            .remove(0),
        GpuObligationBundle::metal_kernel("kernel", origin())
            .with_dispatch_limit("grid", 1024)
            .into_bundle()
            .into_obligations()
            .remove(0),
        GpuObligationBundle::metal_kernel("kernel", origin())
            .with_workgroup_divisibility("threads", 32)
            .into_bundle()
            .into_obligations()
            .remove(0),
        GpuObligationBundle::metal_kernel("kernel", origin())
            .with_buffer_alignment("buf", 16)
            .into_bundle()
            .into_obligations()
            .remove(0),
    ];
    for obligation in &in_range {
        assert_eq!(
            obligation.validate(),
            Ok(()),
            "{} should validate",
            obligation.name
        );
        assert_eq!(
            law_holds(obligation, &domains, &kernel_predicates_only),
            Ok(true),
            "{} should hold under an interpretation defining only the kernel predicates",
            obligation.name
        );
    }
}

#[test]
fn gpu_binders_never_collide_with_their_predicates() {
    let bundle = GpuObligationBundle::metal_kernel("kernel", origin())
        .with_buffer_alignment("aligned_to", 16)
        .with_workgroup_divisibility("divisible_by", 32)
        .with_dispatch_limit("within_dispatch_limit", 1024)
        .with_kernel_determinism("deterministic_kernel")
        .with_numerical_correctness("numerically_correct_under_exact_match", 2048, 16)
        .into_bundle();
    assert_eq!(bundle.obligations().len(), 5);
    for obligation in bundle.obligations() {
        assert_eq!(
            obligation.validate(),
            Ok(()),
            "{} failed: {:?}",
            obligation.name,
            obligation.validate()
        );
        let symbols: Vec<&str> = obligation
            .symbols()
            .map(|symbol| symbol.name.as_str())
            .collect();
        let variables: Vec<&str> = obligation
            .variables()
            .map(|declaration| declaration.name())
            .collect();
        assert_eq!(variables.len(), 1, "{} binds one variable", obligation.name);
        for variable in variables {
            assert!(
                !symbols.contains(&variable),
                "{} binder {variable} collides with declared symbols {symbols:?}",
                obligation.name
            );
        }
    }
    assert_eq!(bundle.validate(), Ok(()));
}

#[test]
fn gpu_builders_declare_no_interpreted_comparison() {
    let bundle = GpuObligationBundle::metal_kernel("kernel", origin())
        .with_buffer_alignment("buf", 16)
        .with_workgroup_divisibility("threads", 32)
        .with_dispatch_limit("grid", 65_535)
        .with_kernel_determinism("reduce_kernel")
        .with_numerical_correctness("k", 2048, 16)
        .into_bundle();
    let out_of_range = GpuObligationBundle::metal_kernel("kernel", origin())
        .with_buffer_alignment("buf", 0)
        .with_workgroup_divisibility("threads", 0)
        .with_dispatch_limit("grid", -1)
        .with_numerical_correctness("k", -1, 0)
        .into_bundle();
    for obligation in bundle
        .obligations()
        .iter()
        .chain(out_of_range.obligations())
    {
        assert!(
            obligation.symbols().all(|symbol| symbol.name != "le"),
            "{} must not declare le",
            obligation.name
        );
        assert!(
            !mentions_le(&obligation.conclusion),
            "{} conclusion must not mention le: {:?}",
            obligation.name,
            obligation.conclusion
        );
        assert!(
            obligation.assumptions.iter().all(|term| !mentions_le(term)),
            "{} assumptions must not mention le",
            obligation.name
        );
    }
}
