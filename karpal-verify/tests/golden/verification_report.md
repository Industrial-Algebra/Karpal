# Verification Report

- Schema version: `1`
- Bundle: `sum_monoid`
- Root: `target/karpal-verify-golden`
- Successes: 0
- Failures: 0
- unrun=3

| Obligation | Status | Artifact | Lean theorem | Lean diagnostics | SMT certificate | Kani certificate | Lean certificate | SMT backend | Kani backend |
|---|---|---|---|---|---|---|---|---|---|
| `associativity` | `DryRun` | `target/karpal-verify-golden/smt/0000-associativity.smt2` | `«KarpalVerify».«associativity»` | `-` | `-` | `-` | `-` | dryrun (trusted=false, exit=-, artifact=target/karpal-verify-golden/smt/0000-associativity.smt2) | dryrun (trusted=false, exit=-, artifact=target/karpal-verify-golden/kani/0000-associativity.rs) |
| `left_identity` | `DryRun` | `target/karpal-verify-golden/smt/0001-left_identity.smt2` | `«KarpalVerify».«left_identity»` | `-` | `-` | `-` | `-` | dryrun (trusted=false, exit=-, artifact=target/karpal-verify-golden/smt/0001-left_identity.smt2) | dryrun (trusted=false, exit=-, artifact=target/karpal-verify-golden/kani/0001-left_identity.rs) |
| `right_identity` | `DryRun` | `target/karpal-verify-golden/smt/0002-right_identity.smt2` | `«KarpalVerify».«right_identity»` | `-` | `-` | `-` | `-` | dryrun (trusted=false, exit=-, artifact=target/karpal-verify-golden/smt/0002-right_identity.smt2) | dryrun (trusted=false, exit=-, artifact=target/karpal-verify-golden/kani/0002-right_identity.rs) |

Lean backend: dryrun (trusted=false, exit=-, artifact=target/karpal-verify-golden/lean/KarpalVerify.lean)

Lean module: `KarpalVerify`
Lean theorems: 3
Lean imports: 0
Lean aliases: 0
Lean diagnostics: 0
Lean theorem failures: 0
Lean certificate: `-`

Report files:
- Schema version: `1`
- JSON: `target/karpal-verify-golden/summary.json`
- Markdown: `target/karpal-verify-golden/summary.md`
- Lean diagnostics JSON: `target/karpal-verify-golden/summary.lean-diagnostics.json`
- Lean manifest: `target/karpal-verify-golden/lean/KarpalVerify.manifest.json`
