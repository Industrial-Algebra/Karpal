# Plan — U38: source-aware Lean diagnostic attribution (R7 #2)

Unit of the R7 fix round after U37. Base: `c16a6be2faa37631723632d1d505b66a7a6439a7`. Worktree `/home/lucien/worktrees/Karpal/verify-u38`, branch `verify-u38`.

## Binding oracle

A genuine file-reading failure fixture checking module M emits `N.lean:5:1: error: type mismatch`. Construction and rendering currently attach it to `«M».«same»` and list that theorem as failed. Expected: raw module diagnostic retained, zero row diagnostics and zero theorem failures for the foreign file.

Physical-line fallback must validate source identity. A line number alone is not evidence that a diagnostic belongs to the checked module.

## Required design

1. Before using a diagnostic's physical line for theorem attribution, require an accepted source identity:
   - direct paths whose Lean module file identity matches the checked module (including `M.lean`, absolute/relative forms and existing bracketed parser forms);
   - legitimate snapshot aliases whose filename encodes the executed source digest (`snapshot-<digest-prefix>...`), matched against the actual execution artifact digest or bound input digest. Wrong/missing digest aliases fail closed.
2. Unknown `file: None` cannot use line-only fallback. Explicit theorem-reference hits retain their existing semantics; a known foreign file must not be overridden by a line number.
3. Preserve raw module diagnostics and aggregate policy counts even when attribution is refused. Do not alter certificate/receipt precedence, transcript admission/error handling or U34 mapping/dry-evidence guards.
4. Apply the same source check to construction-time sidecars and later JSON/Markdown rendering through shared helpers. Keep existing public APIs where possible; record any additive helper in U40.

## Tests (write first)

Create focused source-attribution regressions with genuine file-reading fixtures:

- exact R7 N.lean/M.lean case: raw diagnostic visible, no row attribution or theorem failure in construction, JSON and Markdown;
- direct M.lean and absolute/relative valid paths still attribute;
- digest-matching snapshot aliases attribute; wrong-digest and foreign snapshot aliases do not;
- unknown-file line-only fallback is refused; explicit qualified theorem references retain existing behavior;
- restored genuine mapping/result remains fresh after correcting the transcript.

Record RED→GREEN and matched valid controls.

## Files

- `karpal-verify/src/runner.rs` — source-aware diagnostic matching and snapshot alias validation.
- `karpal-verify/src/report.rs` — thread actual source digest through construction/render attribution only.
- focused tests in `runner_policy.rs`, `report_attribution.rs` or a new `diagnostic_source.rs`.

Out of scope: U37 sort encoding, U39 fixture-only cleanup, U40 evidence records.

## Mutants (matched controls green)

- `foreign_file_line_fallback_accepted` — exact R7 misattribution returns.
- `snapshot_prefix_accepted_without_digest` — arbitrary `snapshot-*.lean` accepted.
- `wrong_snapshot_digest_accepted` — alias for other bytes accepted.
- `unknown_file_line_fallback_accepted` — file None accepted.
- `raw_foreign_diagnostics_suppressed` — raw diagnostic disappears instead of only attribution.
- `valid_module_path_rejected` — direct valid control false-refuses.

## Gates

Fresh `target/gates/u38-<attempt>` full default/amari/alloc/doc/workspace matrix, runner suites three times, all Clippy scopes including alloc-only, fmt, no-default build and focused source-attribution suites. Implementer runs no git commands and leaves dirty. Orchestrator owns reviews, mutations, integrated gates, commit/merge/push and disposition.
