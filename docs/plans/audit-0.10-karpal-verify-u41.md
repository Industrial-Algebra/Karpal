# U41 — Fixture script discipline (R8 F1–F8, R1–R7)

## Why a discipline and not a list of sites

R8 named the causes: a failed writer overwritten by a later command (about 105 locations), lost pipeline status, `read` errors taken as EOF, a no-match status standing in for a read, witnesses accepted without evidence, probe failures hidden by retries, markers that prove nothing. Four rounds of site patching each closed the named sites and the next sweep found a variant. U39's exit-97 discipline covered only the fourteen fixtures with an intentional non-zero exit; fixtures that intend exit 0 had none. This unit gives **every** fixture script one discipline, guaranteed by construction and kept by controls.

## Scope

Every shell script a test executes, in `karpal-verify/tests/` and in the unit-test fixtures under `karpal-verify/src/`, plus the Python fixtures. Production code is not changed.

## Contract

**D1. One prologue, first, by construction.** Every script begins with a single shared prologue, single-sourced in `tests/common/sh.rs` and reachable from the in-crate unit tests the way `tests/common/fixture.rs` already is. Scripts are produced only through helpers that prepend it; no script body is assembled without them.

**D2. Any failed command is a fixture failure.** In a script under the discipline, a command that fails, other than through a status the script handles explicitly, ends the script with exit status **97**, never 0 and never the fixture's intended code, and records one line naming the command. This holds for external commands and for the builtins that write (`printf`, `echo`) and read (`read`). The mechanism must be shown to work under `/bin/sh` as the suite runs it: the abort on a failed simple command, on a failed assignment with command substitution, and on an unset variable; and the two cases `set -e` does not cover, a failing builtin whose write error the shell does not report and a command inside a condition.

**D3. A write is evidence only after a checked read-back.** After writing a marker, a witness, a PID file or any record a test relies on, the script confirms the write landed: the file is non-empty, or its byte count or content is what was intended. This is the control for shells that do not report a builtin's write error (a full device).

**D4. No pipeline carries a status that matters.** Producers write to a file in the owned root with the status checked; consumers read it with the status checked. A delimiter or sentinel is verified present by an explicit check. `pipefail` is not used.

**D5. EOF is distinguished from a read error, and completeness is checked.** Each `read` is checked on its own; status 1 at end of input is EOF, anything above 1 is a failure. Where a loop is expected to consume a whole input, the loop must end by EOF and the count consumed is compared with what was expected. Two reads are never grouped under one status check.

**D6. No-match is distinguished from not having read.** Before a match-or-no-match decision on an artifact, the script confirms through a checked read that the artifact exists and is non-empty, and records its byte count. A search tool's status 1 after that is a legitimate no-match; status 2 or above is a failure. A stand-in that returns the legitimate no-match status without reading is observationally equivalent to a real no-match; that equivalence is recorded as a limit with a matched control.

**D7. Witnesses are evidence.** A PID witness is non-empty and numeric before it is used; the liveness check distinguishes "no such process" from an invalid invocation by status. A snapshot witness is an absolute path that exists, and the mutation is shown by content inequality. A test accepts a witness only in that form.

**D8. Probe attempts leave persistent evidence a retry cannot overwrite.** A fixture that answers a version probe records each attempt, before producing output, in a per-attempt log in its owned root, and any failure inside an attempt is recorded in a failures file in the same place through D2. The test asserts the attempts it expected, the retained version where the fixture promises one, and that no failures file exists. This covers a failure on the first attempt masked by production's retry, and a failure on every attempt.

**D9. Markers prove order.** A probe marker and a check marker are separate files at absolute paths under the owned root; the assertion reads those paths, not a relative one; and each marker-based test has a positive control in which a probe does happen and the test fails.

**D10. Portability.** POSIX shell only. Numeric output from a tool is accepted with any surrounding whitespace and rejected if it is not a decimal integer. No shell option is set without the script establishing that the shell has it. Directory derivation uses guarded parameter expansion, never `dirname`.

**D11. Interpreter and fixture codes do not collide.** A Python fixture's intended non-zero exit codes avoid the interpreter's own (1 and 2), and the test confirms the interpreter ran the fixture through a record the fixture writes, not through the exit status alone.

**D12. The thirteen test targets that fail bare no-default all-targets Clippy compile in that configuration**, by importing from the crate's own gating in `tests/common/mod.rs`, or by declaring `required-features` where a target genuinely needs `std`. The orchestrator adds that Clippy configuration to its gate set.

## Enforcement

- **By construction (D1).** A source test fails if a raw shell-script literal appears in a test source or a unit-test fixture outside `tests/common/sh.rs`, or if `pipefail` or `dirname` appears in a fixture source.
- **Named controls, in-tree and fast.** A `tests/fixture_discipline.rs` suite generates one script of each kind (tool, probe, checker, sleeping probe, Python fixture) and injects one failure at a time through test doubles and through a full device: every write, every read, a failing first probe attempt, a failing every attempt, a missing delimiter, a read error in mid-loop, a padded count, a shell without the option. Each control has a name and asserts the discipline's outcome (97, or the expected failure of the test-level oracle); each is listed in the contract's evidence with its root cause.
- **The comprehensive sweep is the acceptance evidence.** The R8 sweep driver (`/tmp/r8-sweep/`), parameterized by repository root and self-identifying, is rerun on the final tree: every external command and builtin site, every mode of R8. Zero undetected outside the documented limits, each limit case reproduced serially. The driver and its mode list are committed under `docs/plans/u41-sweep/` with a sampled form the orchestrator can run as a gate.
- **Ledger.** One named mutant per rule D2–D11 (disable the rule in the shared prologue or helper, or in one migrated script), each killed by its named control, with matched controls green.

## Constraints

- Pin `RUSTUP_TOOLCHAIN=nightly-2026-12-11` on every Cargo command; never invoke `rustup`. No external SMT/Lean/Kani provers.
- No process-environment mutation. No path or value interpolated into single-quoted shell source. Owned fixture roots, sentinel survival, odd `TMPDIR` shapes, non-Unix and non-Linux Unix projections, alloc-only compilation: all keep holding.
- Observational limits stay as recorded in the U39 contract, plus D6's no-match equivalence. None may be described as unreachable or harmless.
- Implementers run no git commands and leave the worktree dirty; the orchestrator owns commits, merges, pushes and the PR record.

## Required evidence

- Controls table: rule, control name, injected failure, observed outcome.
- Sweep: counts per mode, zero undetected outside limits, limit counts by limit.
- Ledger: one mutant per rule, all killed.
- Bare no-default all-targets Clippy exit 0; the full matrix unchanged in totals.
- Source test output showing zero raw script literals.

## Staging

1. **A — the discipline itself.** Prologue and helpers, the construction helpers, the source test, the controls suite, the ledger, D12. A design review of the prologue and helpers before any migration.
2. **B — probe-capable fixtures.** `invocation_authority`, `plan_binding`, `execution_receipt`, `identity_binding`, `diagnostic_source`, `runner_policy`, `text_injection`, and the `runner.rs` unit fixtures: D8, D9, D11, R1, R2, R4, R6, F7.
3. **C — every remaining script.** The writer, pipeline, read-loop, witness and synchronization sites: D2–D7, R3, R5, R7, F1–F6.
4. **D — closure.** Full sweep, ledger, both reviews at zero P1 and zero P2, then R9.

## Acceptance

Independent spec and quality reviews at zero P1 and zero P2, each running the sweep driver on the final tree and replaying the controls.
