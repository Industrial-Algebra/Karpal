// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use karpal_verify::{GpuObligationBundle, Origin, Term};

fn origin() -> Origin {
    Origin::new("karpal-verify-tests", "gpu_obligations")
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
    match &obligation.conclusion {
        Term::And(terms) => {
            assert_eq!(terms.len(), 3);
            assert_eq!(terms[0], Term::app("le", [Term::int(0), Term::int(5)]));
            assert_eq!(terms[1], Term::app("le", [Term::int(1), Term::int(100)]));
            assert_eq!(
                terms[2],
                Term::app(
                    "numerically_correct_under_exact_match",
                    [Term::var("k"), Term::int(5), Term::int(100)]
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
    match &dispatch_obligation.conclusion {
        Term::And(terms) => {
            assert!(
                terms
                    .iter()
                    .any(|term| *term == Term::app("le", [Term::int(0), Term::int(1024)])),
                "dispatch conclusion should contain 0 <= limit: {terms:?}"
            );
        }
        other => panic!("expected conjunction, got {other:?}"),
    }
}
