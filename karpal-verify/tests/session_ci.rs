// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]

use std::fs;

use karpal_verify::{
    ArtifactLayout, DryRunner, Obligation, ObligationBundle, Origin, Sort, VerificationSession,
};

#[test]
fn ci_manifest_links_follow_the_validated_lean_directory() {
    let root =
        std::env::temp_dir().join(format!("karpal-verify-session-ci-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let mut layout = ArtifactLayout::new(&root);
    layout.lean_dir = root.join("lean-custom");
    let origin = Origin::new("karpal-verify", "session-ci");
    let bundle = ObligationBundle::new("session_ci", origin.clone()).with(
        Obligation::associativity("law", origin, Sort::Int, "combine"),
    );
    let output = VerificationSession::new(bundle, layout, "KarpalVerify")
        .with_report_stem("summary")
        .verify_with_ci_outputs(&DryRunner)
        .expect("ci outputs should be written");

    let custom_manifest = root.join("lean-custom").join("KarpalVerify.manifest.json");
    assert!(
        custom_manifest.exists(),
        "manifest should be written into the custom lean directory"
    );
    assert!(
        !root.join("lean").exists(),
        "nothing should be written under the default lean directory"
    );
    assert_eq!(
        output.report_files.lean_manifest_path.as_deref(),
        Some(
            custom_manifest
                .to_str()
                .expect("custom manifest path is UTF-8")
        )
    );
    let markdown = fs::read_to_string(&output.report_files.markdown_path)
        .expect("report markdown should be readable");
    assert!(
        markdown.contains(&format!("- Lean manifest: `{}`", custom_manifest.display())),
        "markdown must link the custom manifest path: {markdown}"
    );

    let _ = fs::remove_dir_all(&root);
}
