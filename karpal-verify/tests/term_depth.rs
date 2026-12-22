// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]

mod common;

use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
};

use karpal_proof::IsAssociative;
use karpal_verify::{
    ArithOp, ArtifactLayout, LeanConfig, Obligation, ObligationBundle, ObligationError, Origin,
    SmtConfig, Term, VerificationTier, dry_run_bundle_artifacts, dry_run_report,
};

fn origin() -> Origin {
    Origin::new("karpal-verify-tests", "term_depth")
}

fn obligation(name: &str, conclusion: Term) -> Obligation {
    Obligation::for_property::<IsAssociative>(
        name,
        origin(),
        VerificationTier::External,
        conclusion,
    )
}

fn deep_conclusion() -> Term {
    let mut term = Term::int(0);
    for _ in 0..60_000 {
        term = Term::neg(term);
    }
    Term::eq(term, Term::int(0))
}

fn deep_obligation() -> Obligation {
    obligation("deep", deep_conclusion())
}

fn not_chain(wrappers: usize) -> Term {
    let mut term = Term::bool(true);
    for _ in 0..wrappers {
        term = Term::negate(term);
    }
    term
}

fn small_stack<F>(f: F)
where
    F: FnOnce() + Send + 'static,
{
    std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(f)
        .expect("spawn small-stack thread")
        .join()
        .expect("small-stack thread should complete without overflowing");
}

#[test]
fn a_deep_term_clones_drops_and_compares_on_a_small_stack() {
    small_stack(|| {
        let obligation = deep_obligation();
        assert_eq!(obligation.validate(), Ok(()));
        assert!(obligation.digest().is_ok());

        let cloned = obligation.clone();
        assert_eq!(cloned, obligation);

        let mut original_hash = DefaultHasher::new();
        obligation.conclusion.hash(&mut original_hash);
        let mut cloned_hash = DefaultHasher::new();
        cloned.conclusion.hash(&mut cloned_hash);
        assert_eq!(original_hash.finish(), cloned_hash.finish());

        drop(cloned);
        drop(obligation);
    });
}

#[test]
fn a_deep_obligation_reaches_a_dry_run_report() {
    small_stack(|| {
        let obligation = deep_obligation();
        let bundle = ObligationBundle::new("deep", origin()).with(obligation);
        let pid = std::process::id();
        let dir = common::fixture::claim_unique("term-depth", |id| {
            let base = format!("karpal-verify-term-depth-report-{pid}");
            std::env::temp_dir().join(common::fixture::candidate_name(&base, id))
        });
        let layout = ArtifactLayout::new(&dir);
        let artifacts = dry_run_bundle_artifacts(
            &bundle,
            &layout,
            "Deep",
            &SmtConfig::default(),
            &LeanConfig::default(),
        )
        .expect("dry-run artifacts should build for a deep obligation");
        let report = dry_run_report(&bundle, &artifacts);
        assert_eq!(report.unrun_count(), 1);
        drop(report);
        drop(artifacts);
        drop(bundle);
    });
}

#[test]
fn every_term_node_counts_toward_the_budget() {
    let at_budget = obligation("at_budget", not_chain(65_535));
    assert_eq!(at_budget.validate(), Ok(()));
    assert!(at_budget.digest().is_ok());

    let over = obligation("over", not_chain(65_536));
    assert_eq!(
        over.validate(),
        Err(ObligationError::TermBudgetExceeded { nodes: 65_537 })
    );
    assert_eq!(
        over.digest().map(|_| ()),
        Err(ObligationError::TermBudgetExceeded { nodes: 65_537 })
    );

    // The flat boundary shape: 65,535 leaves plus the root connective is
    // exactly 65,536 nodes; one more leaf exceeds the budget at 65,537, and
    // the probe's two-over shape at 65,538.
    let full = obligation("full", Term::and(vec![Term::bool(true); 65_535]));
    assert_eq!(full.validate(), Ok(()));
    assert!(full.digest().is_ok());
    let flat_over = obligation("flat_over", Term::and(vec![Term::bool(true); 65_536]));
    assert_eq!(
        flat_over.validate(),
        Err(ObligationError::TermBudgetExceeded { nodes: 65_537 })
    );
    assert_eq!(
        flat_over.digest().map(|_| ()),
        Err(ObligationError::TermBudgetExceeded { nodes: 65_537 })
    );
    let flat_over_two = obligation("flat_over_two", Term::and(vec![Term::bool(true); 65_537]));
    assert_eq!(
        flat_over_two.validate(),
        Err(ObligationError::TermBudgetExceeded { nodes: 65_538 })
    );
}

#[test]
fn empty_connectives_count_toward_the_budget() {
    let nested = |wrappers: usize| {
        let mut term = Term::bool(true);
        for _ in 0..wrappers {
            term = Term::And(vec![term]);
        }
        term
    };
    // 65,535 wrappers plus the Bool leaf is exactly 65,536 nodes; one more
    // wrapper exceeds the budget at 65,537.
    let nested_at_budget = obligation("nested_at_budget", nested(65_535));
    assert_eq!(nested_at_budget.validate(), Ok(()));
    let nested_over = obligation("nested_over", nested(65_536));
    assert_eq!(
        nested_over.validate(),
        Err(ObligationError::TermBudgetExceeded { nodes: 65_537 })
    );

    // Each bare empty conjunction/disjunction counts as one node, and the
    // root conjunction counts as one: 65,535 empty children plus the root is
    // exactly 65,536; 65,536 children exceed at 65,537.
    let empty_ands = obligation(
        "empty_ands_at_budget",
        Term::and((0..65_535).map(|_| Term::And(vec![]))),
    );
    assert_eq!(empty_ands.validate(), Ok(()));
    let empty_ands_over = obligation(
        "empty_ands_over",
        Term::and((0..65_536).map(|_| Term::And(vec![]))),
    );
    assert_eq!(
        empty_ands_over.validate(),
        Err(ObligationError::TermBudgetExceeded { nodes: 65_537 })
    );

    let empty_ors = obligation(
        "empty_ors_at_budget",
        Term::and((0..65_535).map(|_| Term::Or(vec![]))),
    );
    assert_eq!(empty_ors.validate(), Ok(()));
    let empty_ors_over = obligation(
        "empty_ors_over",
        Term::and((0..65_536).map(|_| Term::Or(vec![]))),
    );
    assert_eq!(
        empty_ors_over.validate(),
        Err(ObligationError::TermBudgetExceeded { nodes: 65_537 })
    );

    // A bare `And(vec![])` counts as one node: 65,536 nodes of assumption
    // plus the one-node empty conjunction exceeds the budget.
    let bare = obligation("bare_empty_and", Term::And(vec![])).with_assumption(not_chain(65_535));
    assert_eq!(
        bare.validate(),
        Err(ObligationError::TermBudgetExceeded { nodes: 65_537 })
    );
}

#[test]
fn debug_formatting_of_terms_is_unchanged() {
    let term = Term::And(vec![
        Term::Var("x".into()),
        Term::Bool(true),
        Term::Int(-7),
        Term::App {
            function: "f".into(),
            args: vec![Term::Var("y".into())],
        },
        Term::Arith {
            op: ArithOp::Add,
            args: vec![Term::Int(1), Term::Int(2)],
        },
        Term::Eq(Box::new(Term::Bool(false)), Box::new(Term::Var("z".into()))),
        Term::Or(vec![Term::Bool(true), Term::And(vec![])]),
        Term::Not(Box::new(Term::Var("n".into()))),
        Term::Implies(Box::new(Term::Bool(true)), Box::new(Term::Bool(false))),
    ]);
    assert_eq!(
        format!("{term:?}"),
        r#"And([Var("x"), Bool(true), Int(-7), App { function: "f", args: [Var("y")] }, Arith { op: Add, args: [Int(1), Int(2)] }, Eq(Bool(false), Var("z")), Or([Bool(true), And([])]), Not(Var("n")), Implies(Bool(true), Bool(false))])"#
    );
}

#[test]
fn deep_debug_formatting_is_stack_safe() {
    small_stack(|| {
        let term = deep_conclusion();
        let rendered = format!("{term:?}");
        assert!(rendered.starts_with("Eq(Arith { op: Neg, args: ["));
        assert!(rendered.ends_with("Int(0))"));
    });
}
