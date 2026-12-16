// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#[cfg(not(feature = "std"))]
use alloc::{string::String, vec::Vec};
#[cfg(feature = "std")]
use std::{string::String, vec::Vec};

use crate::{
    LeanExport, LeanPrelude, Obligation, ObligationBundle, ObligationError, export_smt_obligation,
};

/// Export an entire bundle as one SMT-LIB2 script per obligation.
pub fn export_smt_bundle(bundle: &ObligationBundle) -> Vec<(String, String)> {
    bundle
        .validate()
        .expect("export_smt_bundle: invalid obligation bundle");
    bundle
        .obligations()
        .iter()
        .map(|obligation| {
            (
                obligation.name.clone(),
                crate::smt::render_validated_obligation(obligation)
                    .expect("validated obligation should render"),
            )
        })
        .collect()
}

/// Export a whole bundle as a single Lean 4 module.
pub fn export_lean_bundle(module_name: &str, bundle: &ObligationBundle) -> String {
    bundle
        .validate()
        .expect("export_lean_bundle: invalid obligation bundle");
    crate::lean::render_export(
        module_name,
        bundle.obligations(),
        LeanPrelude::for_obligations(bundle.obligations()),
    )
    .expect("validated obligation bundle should render")
    .source
}

/// Export a whole bundle as a single Lean 4 module with explicit prelude metadata.
pub fn export_lean_bundle_with_prelude(
    module_name: &str,
    bundle: &ObligationBundle,
    prelude: LeanPrelude,
) -> Result<String, ObligationError> {
    bundle.validate()?;
    crate::lean::render_export(module_name, bundle.obligations(), prelude)
        .map(|export| export.source)
}

/// Export a whole bundle as structured Lean module metadata plus source.
pub fn export_lean_bundle_structured(
    module_name: &str,
    bundle: &ObligationBundle,
) -> Result<LeanExport, ObligationError> {
    bundle.validate()?;
    crate::lean::render_export(
        module_name,
        bundle.obligations(),
        LeanPrelude::for_obligations(bundle.obligations()),
    )
}

/// Export a whole bundle as structured Lean module metadata plus source with explicit prelude metadata.
pub fn export_lean_bundle_structured_with_prelude(
    module_name: &str,
    bundle: &ObligationBundle,
    prelude: LeanPrelude,
) -> Result<LeanExport, ObligationError> {
    bundle.validate()?;
    crate::lean::render_export(module_name, bundle.obligations(), prelude)
}

/// Export a list of obligations as one SMT-LIB2 script per obligation.
pub fn export_smt_batch(
    obligations: &[Obligation],
) -> Result<Vec<(String, String)>, ObligationError> {
    obligations
        .iter()
        .map(|obligation| Ok((obligation.name.clone(), export_smt_obligation(obligation)?)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AlgebraicSignature, Origin, Sort};

    #[test]
    fn smt_bundle_export_returns_one_script_per_obligation() {
        let sig = AlgebraicSignature::monoid(Sort::Int, "combine", "e");
        let bundle =
            ObligationBundle::monoid_in("sum", Origin::new("karpal-core", "Sum<i32>"), &sig)
                .expect("roles should resolve");
        let scripts = export_smt_bundle(&bundle);
        assert_eq!(scripts.len(), 3);
        assert!(scripts[0].1.contains("(check-sat)"));
    }

    #[test]
    fn lean_bundle_export_contains_multiple_theorems() {
        let sig = AlgebraicSignature::group(Sort::Int, "combine", "e", "inv");
        let bundle = ObligationBundle::group_in("sum", Origin::new("karpal-algebra", "i32"), &sig)
            .expect("roles should resolve");
        let module = export_lean_bundle("KarpalVerify", &bundle);
        assert!(module.contains("theorem associativity"));
        assert!(module.contains("theorem left_inverse"));
        assert!(module.contains("theorem right_inverse"));

        let structured = export_lean_bundle_structured("KarpalVerify", &bundle)
            .expect("valid bundle should export");
        assert_eq!(structured.theorems.len(), 5);
        assert_eq!(
            structured
                .theorem_for_obligation("left_inverse")
                .map(|t| t.witness_ref("KarpalVerify")),
            Some("KarpalVerify.left_inverse".into())
        );
    }

    #[test]
    fn lean_bundle_export_with_prelude_renders_imports() {
        let sig = AlgebraicSignature::semigroup(Sort::Int, "combine");
        let bundle =
            ObligationBundle::semigroup_in("sum", Origin::new("karpal-core", "Sum<i32>"), &sig)
                .expect("roles should resolve");
        let module = export_lean_bundle_with_prelude(
            "KarpalVerify",
            &bundle,
            LeanPrelude::new().with_import("Mathlib"),
        )
        .expect("valid bundle should export");

        assert!(module.starts_with("import Mathlib\n\nnamespace KarpalVerify"));
    }
}
