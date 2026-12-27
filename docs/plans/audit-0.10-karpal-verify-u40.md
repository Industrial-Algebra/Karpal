# U40 — Final reconciliation (R7 fix-round record, manifest U37–U39, CHANGELOG)

## Contract

Documentation and evidence only. No Rust source, test, build or workflow file changes. Every claim written here must be reproducible from committed files and from the accepted orchestrator ledgers copied byte for byte into the repository.

1. **R7 fix-round record.** Write `docs/plans/audit-0.10-karpal-verify-r7-fix-round.md` in the form of the R6 record. R7 (contract `42a80237`) at HEAD `233f67df` returned 1 P1 / 5 P2, replayed by the orchestrator and triaged in PR #194 comment `7873354721`. Name the units U37, U38, U39 and U40 with one line each, their unit and merge commits and their final verdicts. State plainly that **U39 closed at achieved scope by operator decision and did not meet the zero-P1/P2 gate**; reproduce its seven residuals (R1–R7, severity, site, one-line defect) from `docs/plans/audit-0.10-karpal-verify-u39.md`, marking R2 and R7 as regressions against base, and name them the first work of the R8 carrying unit. Record the integrated gate totals at `a64521b` exactly as measured.

2. **Manifest extension** in `docs/plans/u36-mutations/`, following the canonical model of `audit-0.10-karpal-verify-u36-r2.md`:
   - Copy byte for byte into `source-results/`: U37 `/tmp/verify-u37-mutations-v1/results.json` (SHA-256 `507dbaa907f511cb2b15cb0fee029eec8976c7dcdb69290daa7526840e78ace9`), U38 `/tmp/verify-u38-mutations-v1/results.json` (`71d74821dda8673bccbc29e12605898a0db1eb8cf838c313d2066d985a84d2b4`), U39 `/tmp/verify-u39-mutations-v7/results.json` (`ad0bb9a4aba7d9f2ec8282ceca935c3791000c6a6ee8ccfcb6e0c09b0750b8de`). Add `source_results` entries with path, accepted source, SHA-256 and unit, as for U32–U35. Bump the schema to `u36-evidence/2`.
   - Checker: pin the three hashes; for each snapshot validate every entry's verdict from the snapshot itself (U37 five kills and two controls; U38 six kills and two controls; U39 twenty-four kills and six controls; no compile failure, abort, anchor miss or survivor); validate named mutant identities per unit and the totals.
   - Negative probes: for each new snapshot, a wrong verdict, a removed snapshot, a changed byte, and a missing or extra entry must fail closed; for the manifest, a missing `source_results` key, a wrong hash and a wrong accepted-source path must fail closed. Each probe is named in the output.
   - API inventory: regenerate the incremental extraction as `incremental_u40` over exactly `1fac76f21098c0d5ca2c0cceb94a5f1dbb7dddc2..a64521baa96f1ab6cc89c1454ab5da2ae3c9548d` (the range since the U36 manifest head; it contains U36 R2, U37, U38 and U39). List additive rows exactly as extracted and re-run the declaration oracle; record the counts, whatever they are. U37 and U38 changed production code (`Sort::Named("Bool")` semantics in `smt.rs`; source-aware Lean diagnostic attribution in `runner.rs`); U39 did not, outside `cfg(test)` gating.
   - Render: regenerate the two generated Markdown documents; a stale generated file must be detected by the checker.

3. **CHANGELOG.** Under `## [Unreleased]`, add one entry each for U37, U38 and U39 in the existing `karpal-verify` style, after checking that none already exists. The U39 entry states the achieved scope (owned fixture roots, shared execution oracle, writer-issued 377-byte certificate plan, non-Unix and non-Linux Unix projections) and that the failed-read class carries recorded residuals. It must not claim that every failed read fails its test.

4. **Final matrix** in the fix-round record, from the integrated logs at `a64521b` (`/tmp/u39-gates-integrated.log`, `/tmp/u39-projgates-integrated.log`, per-gate logs under `target/gates/u39-integrated/` and `target/gates/u39-integrated-proj/`): default 570 passed / 0 failed / 1 ignored; `amari` 579/0/1; all features 579/0/1; workspace 2353/0/13; alloc 53/0/0; doctests 12/0/0; runner suites 36/0/0 three times; awkward `TMPDIR` 84/0/0; projections non-Linux Unix 568/0/1 and 577/0/1, non-Unix 358/0/1 and 365/0/1; 26 native and 8 projection gate exits all 0; zero external prover runs. Read the logs; do not copy these numbers without confirming them.

## Constraints

- Pin `RUSTUP_TOOLCHAIN=nightly-2026-12-11` on every Cargo command; never invoke `rustup`.
- No external SMT/Lean/Kani provers.
- Implementer runs no git commands and leaves the worktree dirty; the orchestrator owns commit, merge, push and the PR record.
- Scratch evidence goes under `target/gates/u40-logs/`, never into committed files except the portable snapshots.
- If the canonical JSON cannot be validated without a new Markdown parser or prose checker, stop rather than adding one.

## Required evidence

- `python3 docs/plans/u36-mutations/check_u36_evidence.py` exits 0 at the final tree; `negative_probes.py` exits 0 with every named probe detected; `render_evidence.py` is byte-stable on a second run.
- Extraction record for `incremental_u40` with its counts; declaration-oracle result.
- `git diff --stat` shows no `.rs`, `Cargo.toml`, `Cargo.lock` or workflow change.
- Smoke gates only, since no Rust changes are expected: `cargo fmt --all --check`, default Clippy for `karpal-verify`, and `cargo test -p karpal-verify`.

## Acceptance

Independent spec and quality reviews validate the record against the tree and the PR thread, the manifest and checker against the pinned ledgers, the probes by replay, the CHANGELOG against the code, and the matrix against the logs.
