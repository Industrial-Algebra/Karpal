// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(any(feature = "std", feature = "alloc"))]

use karpal_proof::IsAssociative;
use karpal_verify::{ArithOp, Obligation, ObligationError, Origin, Term, VerificationTier};

fn origin() -> Origin {
    Origin::new("karpal-verify-tests", "validation_limits")
}

#[test]
fn a_thousand_deep_term_validates_and_canonicalizes_without_recursing() {
    let mut term = Term::bool(true);
    for _ in 0..1000 {
        term = Term::negate(term);
    }
    let obligation = Obligation::for_property::<IsAssociative>(
        "deep_not_chain",
        origin(),
        VerificationTier::External,
        term,
    );
    assert_eq!(obligation.validate(), Ok(()));
    let canonical = obligation.canonical();
    assert!(canonical.starts_with("karpal-obligation 2\n"));
    assert!(canonical.ends_with('\n'));
    assert!(canonical.contains("conclude "));
    assert_eq!(canonical.matches("(not ").count(), 1000);
    assert!(canonical.contains("(bool true)"));
}

#[test]
fn budget_is_enforced_without_recursion() {
    let leaves = vec![Term::bool(true); 65_536];
    let obligation = Obligation::for_property::<IsAssociative>(
        "over_budget",
        origin(),
        VerificationTier::External,
        Term::and(leaves),
    );
    assert_eq!(
        obligation.validate(),
        Err(ObligationError::TermBudgetExceeded { nodes: 65_537 })
    );
    let canonical = obligation.canonical();
    assert!(canonical.starts_with("karpal-obligation 2\n"));
    assert!(!canonical.contains("budget-exceeded"));
    assert_eq!(
        obligation.digest().map(|_| ()),
        Err(ObligationError::TermBudgetExceeded { nodes: 65_537 })
    );
}

#[test]
fn arity_mismatch_names_the_operator() {
    let obligation = Obligation::for_property::<IsAssociative>(
        "bad_arity",
        origin(),
        VerificationTier::External,
        Term::eq(Term::arith(ArithOp::Add, [Term::int(1)]), Term::int(0)),
    );
    assert_eq!(
        obligation.validate(),
        Err(ObligationError::ArityMismatch {
            symbol: "+".to_string(),
            expected: 2,
            found: 1,
        })
    );
}
