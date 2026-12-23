// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]

mod common;

use std::{fs, process::Command};

use karpal_proof::Property;
use karpal_verify::{
    InvocationPlan, KaniConfig, LeanConfig, LocalProcessRunner, Obligation, Origin, Term,
    VerificationTier, VerifierRunner, export_kani_harness,
};

struct ProviderSmoke;
impl Property for ProviderSmoke {
    const NAME: &'static str = "ProviderSmoke";
}

fn command_available(command: &str, args: &[&str]) -> bool {
    Command::new(command)
        .args(args)
        .output()
        .is_ok_and(|output| output.status.success())
}

fn smoke_dir(name: &str) -> common::fixture::OwnedFixtureDir {
    let pid = std::process::id();
    common::fixture::claim_unique("provider-execution", |id| {
        let base = format!("karpal_verify_{name}_{pid}");
        std::env::temp_dir().join(common::fixture::candidate_name(&base, id))
    })
}

#[test]
fn lean_provider_executes_direct_smoke_module() {
    if !command_available("lean", &["--version"]) {
        eprintln!("lean unavailable; skipping provider execution smoke test");
        return;
    }

    let dir = smoke_dir("lean_provider");
    let module = dir.join("KarpalSmoke.lean");
    fs::write(
        &module,
        "namespace KarpalSmoke\n\ntheorem smoke : True := by\n  trivial\n\nend KarpalSmoke\n",
    )
    .expect("Lean smoke module should be written");

    let plan = InvocationPlan::lean(&LeanConfig::default(), &module)
        .expect("UTF-8 fixture path should build a plan");
    let result = LocalProcessRunner::new().run(&plan);

    common::execution::assert_external_provider_success(&result, "Lean provider smoke");
}

#[test]
fn kani_provider_executes_generated_bool_harness() {
    if !command_available("kani", &["--version"]) {
        eprintln!("kani unavailable; skipping provider execution smoke test");
        return;
    }

    let obligation = Obligation::for_property::<ProviderSmoke>(
        "kani_provider_smoke",
        Origin::new("karpal-verify", "provider smoke"),
        VerificationTier::External,
        Term::bool(true),
    );
    let harness = export_kani_harness(&obligation).expect("valid obligation should export");

    let dir = smoke_dir("kani_provider");
    let harness_path = dir.join(format!("{}.rs", harness.harness_name));
    fs::write(&harness_path, harness.source).expect("Kani smoke harness should be written");

    let plan = InvocationPlan::kani(&KaniConfig::default(), &harness_path, &harness.harness_name)
        .expect("UTF-8 fixture path should build a plan");
    let result = LocalProcessRunner::new().run(&plan);

    common::execution::assert_external_provider_success(&result, "Kani provider smoke");
}
