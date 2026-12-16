# Plan — karpal-verify unit U23: every breaking change has a CHANGELOG line (crate 10, R4 fix for P2 #34)

Unit of `audit-0.10-karpal-verify-plan.md`. Fixes R4 finding 34 (report https://github.com/Industrial-Algebra/Karpal/pull/194#issuecomment-7759245180, triage https://github.com/Industrial-Algebra/Karpal/pull/194#issuecomment-7759356667). Base: `de5465c` (code identical to `98abe9b`). Documentation only; runs in parallel with U18, U19, U20 — **those three units each append one contiguous block of their own lines to the same section** (after the last existing `karpal-verify —` bullet); you must leave that position free: put your lines **before** the existing wave-2 bullets or interleaved by theme, never as a block appended at the end of the section. The orchestrator resolves the merge.

## Oracle (binding)

The reviewer's public-API diff of this branch against `origin/develop`:

- `git diff origin/develop -- karpal-verify/src karpal-verify-derive/src` → `/tmp/verify-r4-astra-evidence/extra.WkdgOg/public.diff` (9,371 lines);
- its `^[+-]\s*pub ` lines → `/tmp/verify-r4-astra-evidence/extra.WkdgOg/api` (181 lines) — every public item removed, added, or whose signature changed;
- the branch's `CHANGELOG.md` diff → `extra.WkdgOg/changes` (what is already recorded).

R4 #34's list of unrecorded breaks (the minimum): `Declaration` struct/`new` → enum and the changed `with_decl`; `Term::Arith` in exhaustive matches; `require_*` → `try_*`; the fallible law `_in` methods; six changed bundle constructors; identity/inverse row names; law labels and counts; GPU carriers; the v2 canonical digest migration; artifact writer/dry-run return changes; session `dry_run_report`; the extra `parse_smt_output` parameter; the unit `LocalProcessRunner` removal; and the struct-literal breaks `ArtifactRecord.{id,kind}`, `ObligationReport.{obligation_id,obligation}`, `InvocationPlan.obligation_id`, `ExecutionResult.artifact_digest_at_execution`, `SmtOutput`'s status/error fields.

After this unit: every line of `api` maps to a `CHANGELOG.md` line under `[Unreleased]` that names the old shape and the new one (or is explicitly non-breaking and listed as such in your report).

## Operator directives (binding)

- **A breaking change without a line is a defect**, whoever made it: waves 1 and 2 landed most of these lines never; the R3 fix round added its own. No line is rewritten to hide a break; nothing is moved to a migration document — the `MIGRATION-0.10` prose is U8's and separate.
- Keep a Keep-a-Changelog shape: `### Changed (0.10 audit)` for breaking/changed behaviour, `### Fixed (0.10 audit)` for fixes, `### Added (0.10 audit)` for additions — create the `### Added` subsection if missing. One bullet per change, `**`karpal-verify` — breaking: …**` / `**`karpal-verify-derive` — …**` prefix, old → new stated in the sentence.
- Numbers and names come from the diff, never from memory; quote the item names exactly as they appear in `api`.

## Design (binding)

1. Read `api` end to end; for each line decide: **breaking change** (removed item, renamed item, changed signature, new `Result` path, new enum variant, new struct field, changed variant shape, changed label/count/row name, changed digest encoding), **addition** (new item, non-breaking), or **not an API change** (a doc comment line, a `pub` inside a test module, a re-export). Produce a table `api line → CHANGELOG bullet (or reason it is not a change)` in `docs/plans/audit-0.10-karpal-verify-u23-map.md` (new file) — the orchestrator checks the mapping line by line.
2. Write the missing bullets in `CHANGELOG.md` under `[Unreleased]`, grouped by subsection, in the order of the `api` file. Existing bullets stay as they are (U18/U19/U20 append theirs separately).
3. Where a break was introduced by a unit the record already names (U1, U1b, U5, U5b, U9, U10–U14), say so in the bullet.

## Tests

None (documentation). The gates below prove nothing was broken mechanically.

## File list

In scope: `CHANGELOG.md`, `docs/plans/audit-0.10-karpal-verify-u23-map.md` (new).

Out of scope: everything else.

## Completion gates (one per tool call, exactly as written; `<attempt>` = `u23-<N>`, advanced on every retry)

bash -c 'set +e; G=target/gates/u23-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify > "$G/test.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test.log" | tail -5; echo "test.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u23-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --no-default-features --features alloc --lib > "$G/test-alloc.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-alloc.log" | tail -5; echo "test-alloc.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u23-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo clippy -p karpal-verify --all-targets --all-features -- -D warnings > "$G/clippy.log" 2>&1; rc=$?; grep -E "^(error|warning)" "$G/clippy.log" | head -10; echo "clippy.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u23-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo clippy -p karpal-verify --lib --no-default-features -- -D warnings > "$G/clippy-nodef.log" 2>&1; rc=$?; grep -E "^(error|warning)" "$G/clippy-nodef.log" | head -10; echo "clippy-nodef.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u23-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo fmt --all --check > "$G/fmt.log" 2>&1; rc=$?; tail -5 "$G/fmt.log"; echo "fmt.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u23-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo build --no-default-features -p karpal-verify > "$G/nodef-touched.log" 2>&1; rc=$?; grep -E "^error" "$G/nodef-touched.log" | head -5; echo "nodef-touched.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u23-<attempt>; mkdir -p "$G"; grep -cE "^- \*\*\`karpal-verify" CHANGELOG.md > "$G/changelog-count.log" 2>&1; rc=$?; awk "/^## \[Unreleased\]/{u=1} /^## \[0\.9\.1\]/{u=0} u && /^- \*\*\`karpal-verify/ {n++} END {print \"karpal-verify bullets under Unreleased: \" n}" CHANGELOG.md >> "$G/changelog-count.log"; cat "$G/changelog-count.log"; echo "changelog-count.log exit=$rc"; exit $rc'

The commit is made only after all seven echoed exit lines read `0`.

## Report

The counts: `api` lines classified as breaking / addition / not-a-change; bullets added per subsection; the five R4-listed groups and where each landed; any `api` line you judged non-breaking with the reason (the orchestrator re-checks these); the seven exit lines; the final SHA and the `ls-remote` confirmation; the line range of your bullets in `CHANGELOG.md`.
