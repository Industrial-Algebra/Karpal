# Verification Report

- Schema version: `1`
- Bundle: sum&#95;monoid
- Root: target/karpal&#45;verify&#45;golden
- Successes: 0
- Failures: 0
- unrun=3
- Executed: 0
- is_success=false

| Obligation | Status | Artifact | Lean theorem | Lean diagnostics | SMT certificate | Kani certificate | Lean backend | SMT backend | Kani backend |
|---|---|---|---|---|---|---|---|---|---|
| associativity | DryRun | target/karpal&#45;verify&#45;golden/smt/0000&#45;associativity.smt2 | «KarpalVerify».«associativity» | - | &#45; | &#45; | dryrun (trusted=false, outcome=dryrun, exit=&#45;, artifact=target/karpal&#45;verify&#45;golden/lean/KarpalVerify.lean, reason=null) | dryrun (trusted=false, outcome=dryrun, exit=&#45;, artifact=target/karpal&#45;verify&#45;golden/smt/0000&#45;associativity.smt2, reason=null) | unrun (trusted=false, outcome=unrun, exit=&#45;, artifact=&#45;, reason=null) |
| left&#95;identity | DryRun | target/karpal&#45;verify&#45;golden/smt/0001&#45;left&#95;identity.smt2 | «KarpalVerify».«left&#95;identity» | - | &#45; | &#45; | dryrun (trusted=false, outcome=dryrun, exit=&#45;, artifact=target/karpal&#45;verify&#45;golden/lean/KarpalVerify.lean, reason=null) | dryrun (trusted=false, outcome=dryrun, exit=&#45;, artifact=target/karpal&#45;verify&#45;golden/smt/0001&#45;left&#95;identity.smt2, reason=null) | unrun (trusted=false, outcome=unrun, exit=&#45;, artifact=&#45;, reason=null) |
| right&#95;identity | DryRun | target/karpal&#45;verify&#45;golden/smt/0002&#45;right&#95;identity.smt2 | «KarpalVerify».«right&#95;identity» | - | &#45; | &#45; | dryrun (trusted=false, outcome=dryrun, exit=&#45;, artifact=target/karpal&#45;verify&#45;golden/lean/KarpalVerify.lean, reason=null) | dryrun (trusted=false, outcome=dryrun, exit=&#45;, artifact=target/karpal&#45;verify&#45;golden/smt/0002&#45;right&#95;identity.smt2, reason=null) | unrun (trusted=false, outcome=unrun, exit=&#45;, artifact=&#45;, reason=null) |

Lean backend: dryrun (trusted=false, outcome=dryrun, exit=&#45;, artifact=target/karpal&#45;verify&#45;golden/lean/KarpalVerify.lean, reason=null) (module=KarpalVerify)

Lean module: KarpalVerify
Lean theorems: 3
Lean imports: 0
Lean aliases: 0
Lean diagnostics: 0
Lean theorem failures: 0
Lean certificate: &#45;

Report files:
- Schema version: `1`
- JSON: `target/karpal-verify-golden/summary.json`
- Markdown: `target/karpal-verify-golden/summary.md`
- Lean diagnostics JSON: `target/karpal-verify-golden/summary.lean-diagnostics.json`
- Lean manifest: `target/karpal-verify-golden/lean/KarpalVerify.manifest.json`
