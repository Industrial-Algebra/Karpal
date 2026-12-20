# U39 — Fixture safety and integrity (R7 #3–#6)

## Contract

Repair the test harness without weakening production oracles. All changes are test-first: replay the R7 failure, record the new regression RED, then make it GREEN while matched controls remain green.

1. **Owned fixture roots only (R7 #3).** The predictable roots in `text_injection.rs`, `identity_binding.rs`, `invocation_authority.rs`, and `snapshots.rs` must not delete pre-existing or unowned directories. Atomically claim unique roots, use an ownership marker where cleanup is required, and clean only directories owned by the current fixture. A pre-existing sentinel must survive setup and cleanup.
2. **Failed reads are failures (R7 #4).** A fake `cat` exiting 43 must not leave certificate/snapshot tests green after five failed reads. Require successful artifact reads before any positive assertion or outcome; propagate/read-test errors explicitly. Do not convert failed reads into empty evidence.
3. **Genuine certificate plan (R7 #5).** `runner::tests::successful_smt_result_can_yield_certificate` must execute the writer-issued genuine 377-byte associativity SMT script, not a 15-byte `(assert false)\n` payload. Build the plan using the real exporter/writer and assert the exact script identity before execution.
4. **Portable cfg projection (R7 #6).** `the_version_probe_cannot_change_the_executed_bytes` must either retain all Unix permission/setup requirements under `#[cfg(unix)]` or use a portable fixture. A non-Unix cfg projection must not compile a test whose setup was projected out.

## Constraints

- Pin `RUSTUP_TOOLCHAIN=nightly-2026-12-11` on every Cargo command; never invoke `rustup`.
- No ambient SMT/Lean/Kani calls. Route all prover attempts through file-reading fixtures or guards; an ambient attempt is a fixture failure.
- Do not delete pre-existing/unowned directories, ignore failed reads, fabricate checking invocations, or reseal changed executions.
- Preserve unrelated untracked files. Implementer runs no git commands and leaves the worktree dirty.
- Independent spec and quality reviews, adversarial mutants, orchestrator gates, orchestrator-owned commit/merge/push, and byte-verified dispositions are required.

## Required evidence

- Four sentinel-survival regressions and their matched controls.
- Fake-`cat` exit-43 replay proving all failed reads now fail the relevant tests.
- Exact 377-byte genuine associativity-script assertion and successful certificate execution.
- Non-Unix cfg projection or equivalent compile check.
- Named mutation ledger for root deletion, ignored read failure, substituted certificate bytes, and cfg/setup bypass; aborts/compile failures reported separately from kills.
- Full verification matrix and exact final counts.
