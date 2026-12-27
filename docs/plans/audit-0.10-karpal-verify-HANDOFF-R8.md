# Handoff — karpal-verify after R8 and the U41 stop, for a fresh orchestrator session

Read this file and the linked contracts and PR comments. Numbers below were
read by the orchestrator from its own gate logs or from the reviewers'
reports; nothing here rests on an implementer's claim alone.

## Where things are

- **Audited state:** branch `chore/audit-karpal-verify`, PR #194 (draft, for the
  operator to merge), both remotes at `15a0fe3`. The reviewed tree is
  `d0dc926baccdca739b49e41c5ab0750e9667af38` (U40 merge). After it: `a078031`
  adds the R8 contract; `9fb20ad`, `bf4caea` and `f0f3f83` add this handoff;
  `15a0fe3` merges unit U42, which closes F8. **This is the state to rely on.**
- **U41 work in progress, not for merge:** branch `verify-u41` at `b2060ec`,
  both remotes. A typed fixture-script discipline that five design reviews
  found unsound. Worktree `/home/lucien/worktrees/Karpal/verify-u41`.
- **Contracts:** R8 `audit-0.10-karpal-verify-r8.md`; U41
  `audit-0.10-karpal-verify-u41.md` (rules D1–D19 as last amended) and the
  language page `audit-0.10-karpal-verify-u41-language.md`, both on the WIP
  branch; the R7 fix-round record `audit-0.10-karpal-verify-r7-fix-round.md`.
- **Memory:** `mem_c2c5401fcd776910` (U41 method and stop rule),
  `mem_afc028ba7aaae782` (R8 result and decision), `mem_28b6d879afa96c98`
  (U39 closure and residuals), `mem_eb7d41c4d6965254` (gate scripts must take
  the root as an argument and self-identify).

## The audited state, in one paragraph

R8 reviewed `2453b82d..d0dc926` with two independent reviewers and returned
**not converged**: production code clean from both (soundness, emission and
identity, transcript and JSON, attribution, deterministic work, evidence
tooling at 107/107 probes, and the full matrix all passed); **15 test-harness
root causes found, 8 at P1 and 7 at P2; U42 has since closed F8, so 14 remain
open**. U39 had closed at achieved scope with
seven recorded residuals. The list, with both reviewers' identifiers and
reproductions, is PR #194 comment `7959890385`; the comprehensive sweep
behind it is comment `7972557809` (17,198 cases, 10,717 detected).

| ID | Sev | Root cause | Sites |
|---|---|---|---|
| R1 | P1 | First version-probe failure masked by production's retry | `tests/invocation_authority.rs:299–307, 2346–2365`; `src/runner.rs:5203, 5604, 5645, 5695`; `text_injection.rs:49–51, 540`; `deadlines.rs:132, 188` |
| R2 | P1 | Probe-marker assertion weakened (regression against base) | `tests/invocation_authority.rs:2176, 2227`; `plan_binding.rs:625, 662`; `execution_receipt.rs:49, 786, 808, 2458, 2474` |
| R3 | P1 | Grouped reads check only the second | `tests/identity_binding.rs:1419` |
| F1 | P1 | A failed writer is overwritten by a later command or an explicit clean exit (about 105 locations) | `tests/runner_policy.rs:214`, `transcript_authority.rs`, `execution_receipt.rs`, `src/runner.rs` unit fixtures, others |
| F2 | P1 | Pipeline or sentinel status lost | `tests/invocation_authority.rs:2352, 2359, 2614, 2634` |
| F3 | P1 | An abnormal `read` status ends a loop as EOF | `tests/invocation_authority.rs:2593, 2617, 2637` |
| F4 | P1 | A no-match status substitutes for reading the artifact | `tests/identity_binding.rs:1423–1425, 1581–1583`; `report_summaries.rs:190, 192` |
| F5 | P1 | Witness defects: empty PID file passes; snapshot test passes with no path or mutation | `tests/deadlines.rs:87, 116–124`; `identity_binding.rs:1332, 1334, 1382–1389` |
| R4 | P2 | Reused probe marker; failed `touch` undetected | `src/runner.rs:5203, 5239–5255` |
| R5 | P2 | Exit-97 helper after the prologue | `tests/execution_receipt.rs:49`; `report_summaries.rs:366`; `report_attribution.rs:89`; `invocation_authority.rs:2069` |
| R6 | P2 | Version-fallback fixture unguarded | `tests/invocation_authority.rs:2069` |
| R7 | P2 | Padded `wc -l` rejected; unconditional `pipefail` (regression against base) | `tests/invocation_authority.rs:2354, 2588, 2615, 2635`; `deadlines.rs:367, 391`; `execution_receipt.rs:847, 878, 2390` |
| F6 | P2 | Failed synchronization sleeps ignored | `tests/invocation_authority.rs:2590, 2645, 2647`; `snapshots.rs:264` |
| F7 | P2 | Probe failure unasserted | `tests/diagnostic_source.rs:56`; `runner_policy.rs:94`; `text_injection.rs:49–51, 540` |
| F8 | P2 | **Closed by U42** (unit `77176dd`, merge `15a0fe3`): bare no-default all-targets Clippy exited 101 | thirteen test files, each now gated `#![cfg(any(feature = "std", feature = "alloc"))]` |

Standing P3 advisories: the B07 literal duplication in
`docs/plans/u36-mutations/check_u36_evidence.py`; duplicated certificate
issuance logic between `src/runner.rs:594` and `src/report.rs:670`; the
`TERM_NODE_BUDGET` rustdoc warning at `src/obligation.rs:1196`.

## What U41 was, and what happened

U41 (the operator's choice after R8) set out to give every fixture script one
discipline so the class "a test stays green although a command its fixture
relied on failed" closes by construction. Five design rounds, each with two
independent design reviews:

| Round | Design | Verdict | Evidence |
|---|---|---|---|
| A | shared prologue with strict mode | not sound, 6 P1 each reviewer | `/tmp/u41-design.GPtJ8IOD`, `/tmp/u41-design-q.jzlI6TBI` |
| A2 | a validator for free-form shell | not sound, 6 P1 each | `/tmp/u41-design2.g2irFOsP`, `/tmp/u41-design2-q.9pS3s377` |
| A3 | typed statements rendered by a generator | not sound; architecture confirmed | `/tmp/u41-review3.gJpH7uls`, `/tmp/u41-design3-q.M7PNxJ0c` |
| A4 | A3 plus nine capabilities and a split | not sound, 8–11 P1; most prior items partial | `/tmp/u41-review4.FYZu0JUa`, `/tmp/u41-d4-quality.OnJOOJhJ` |
| A5 | A4 plus fault injection at construction, class-wide properties, evidence verified in Rust | not sound, 14 P1 each; prior findings closed: quality 0, spec 2 | `/tmp/u41-d5-quality.zGMj1tvv`, `/tmp/u41-review5.puxWTtsJ` |

The operator's stop rule was "if the fifth design review is still unsound,
stop and hand off". It was, so U41 stopped before any of the roughly 230 raw
scripts migrated. The table's evidence directories were under `/tmp` and were
lost; see *Evidence locations* for what survives.

### What the rounds established, so it is not re-derived

- A prologue cannot make arbitrary shell safe, and a validator for free-form
  shell is a denylist with a hand-written lexer: both reviewers walked around
  every version (command substitution inside arithmetic, a backtick behind a
  line continuation, `! false`, `exec false`, assigning the trap's own state).
- Typed statements rendered by a generator are the right architecture. The
  remaining defects were in the implementation: quoting joins, path coverage,
  evidence checks, site identity.
- Evidence should be verified by the test in Rust by exact bytes. Verifying
  writes in generated shell was the most fragile part of every round.
- Acceptance should be fault injection at construction (the generator knows
  every site it renders). The instrumented sweeps, with their inventories,
  line attribution and classifiers, were the most defect-prone components of
  every round, R8's included.
- Controls kept proving the wrong cause. In A5 the "RED before GREEN"
  evidence for 31 controls was, on the reviewer's independent replay, 0 of 31
  behavioural reproductions: seven executed a fixture, six inspected renderer
  output, eighteen looked at files or source text.
- The implementer (a fast, cheap model) closed the replayed case, not the
  class, in every round. Class-wide property controls over an exhaustive
  registry were the right response, and were themselves satisfied on paper.

### The A5 design findings a successor must start from

Both reviewers, independently, found the same core defects in the A5 method: fault injection
that replaces the statement under test instead of testing its failure handling
(`common/sh/language.rs:1077–1173`); site identity that collides (350 enumeration
units, 269 distinct test/site pairs; one identifier stood for 17 to 22 statement
kinds); an acceptance driver that cannot validate a genuine full run and whose
verification accepts a tampered manifest, deleted delivery evidence and results
relabelled green; an unobservable list that exempts observable faults, including
main output classed as probe output; acceptance coverage that omits Python
fixtures, unit fixtures and the named exemptions; and RED evidence that is not
behavioural (both reviewers: 18 of 31 are source or file assertions, seven run
fixtures).

Quality review, 14 P1: full acceptance mode cannot validate its own output
(manifest compares sites against site/fault pairs); fault injection replaces
the statement under test instead of testing its failure handling; site
identity is not unique (`inert#ss1` represented 22 statement kinds); the
driver's verification trusts its own claims (wrong HEAD, deleted delivery
evidence and a removed result all passed); the unobservable list exempts
observable faults, including main output classed as probe output; acceptance
coverage omits Python fixtures, library unit tests, feature-gated targets and
the named exemptions; template substitution reinterprets quoted data
(`a@EVIDENCE@b@CR@c`); D17 path coverage (`ev//later/t2`, zero-operand `ls`,
symlinks installed after rendering); lifecycle targets verified by pathname
only; completeness accounting neither nested nor byte-safe; predicate helpers
lose command statuses; record framing not injective (empty argv equals one
empty argument); the registry's properties do not enforce their claimed
coverage; source enforcement remains a heuristic ratchet. P2: RED evidence
not behavioural; controls do not isolate cause or portability; Python
permits multiline failure records; the controls file needs splitting; the
language page overclaims.

Spec review, 14 P1 (the core defects above, plus): typed command data still
admits paths (`grep 'alpha' 'extra'` reads a relative file; an option-shaped
pattern reads an ambient patterns file); registered executable paths do not
establish program authenticity (a composed write replaced a registered
launcher target; an interpreter selected through `/usr/bin/env` that is missing
gives 127 with no failure record); nested reads corrupt completeness accounting
(a global byte counter overwritten by an inner loop); D3 not applied
consistently (five migrated scripts still compare byte counts in shell; the
Rust Python oracles accept a wrong identity or nonce and a missing final
newline); the raw inventory misses real script bodies (`kill -0 {pid}`, `true`)
and interpolated suffix literals. P2: the registry overclaims class-wide
coverage (only the statement registry is an exhaustive match); paired controls
remain uneven. P3: dead helpers; the language page overclaims.

The two prior findings the spec reviewer closed: declared variables are empty
unless the script assigned them, whatever the environment holds; and the
renderer split.

## Gate notes

- The orchestrator's gate set (the three `verify-u39-*-gates.sh` scripts under
  `~/.local/state/karpal-audit/gates/`, each taking the repository root and a
  label) was fully green on every tree the reviewers failed. It does not
  exercise the failed-read class beyond one coarse `cat` mode. Only per-read
  fault injection sees that class.
- The F8 gap, closed by U42. Bare `cargo clippy -p karpal-verify
  --no-default-features --all-targets -- -D warnings` exited 101 (reproduced at
  `9fb20ad`: thirteen test files and the shared test module). Gate 07 checked the
  bare configuration for the library only and gate 16 checked all targets with
  `alloc` on; the combination in between was never run, and CI ran Clippy over
  test targets for no feature set of this crate. U42 gates each of the thirteen
  files, adds the combination as gate 07b (native and projected), and adds a CI
  step for the bare, alloc-only and all-features sets. With no features at all
  the suite is empty (45 binaries, 0 tests), so that configuration checks
  compilation only. Every other count is unchanged from the audited state.
- Pre-existing and outside these units: `TmpEnv` mutates `TMPDIR` process-wide
  in `tests/snapshots.rs`; the repository carries an old stash on `develop`
  (a `ROADMAP.md` work in progress from May 2026), left untouched.
- Reviewer moments on `openai-codex/gpt-6.3-astra` were stopped by the
  provider's content filter while building instrumentation (both R8 reviewers,
  and again in earlier units) and by transport errors (twice). Resuming in analysis mode over collected
  evidence, with heavy instrumentation moved to the implementer side, got a
  verdict every time.

## Suggested next steps, for the operator to choose

1. **F8 is closed (U42, `15a0fe3`).** The operator chose this first; it was small
   and certain. Nothing else was merged.
2. **The discipline, if it is still wanted:** do not resume the
   fix-the-named-case loop. Start from the A5 findings with (a) a stronger
   implementer model for the generator and the driver, (b) behavioural RED
   evidence that the orchestrator replays itself before accepting a fix, and
   (c) site identity and fault injection fixed first, since everything else is
   verified through them. Expect several more rounds.
3. **Or close the audit as it stands:** production code verified clean by two
   independent reviews; the harness limits stated here and in the U39 contract.
   If so, the limits must travel with every later claim that rests on this
   suite being green.

## Evidence locations

**On 2026-12-26 at 22:19 local time `/tmp` was emptied** (every directory below,
and the gate scripts; the host stayed up, and no age-based cleaner ran; the
cause is not known). What survives, and where to look instead:

- **Verdicts and triage:** every review verdict, triage and disposition is a
  comment on PR #194 (R8 triage `7959890385`, sweep addendum and decision
  `7972557809`, U39 closure `7958005818`, U40 `7958988594`, U41 stop
  `8000807077`). The reviewers' full final reports are in the harness session
  transcripts under `~/.pi/agent/sessions/` (the orchestrator's own session as
  delivered messages; each reviewer's session file, which also holds its
  replay commands as tool inputs, for example the two fifth-round reviews under
  `--tmp-u41-a5-tree-tree--/2026-12-23T16-32-01-*`).
- **Trees:** regenerate from git. R8 reviewed tree `d0dc926` with contract
  `a078031`; U41 round five `b2060ec` on `verify-u41`; earlier rounds are the
  successive states of that branch and its contract's history.
- **Ledgers:** accepted U32–U39 ledgers are byte-copied and pinned under
  `docs/plans/u36-mutations/source-results/` (manifest `u36-evidence/2`).
- **Gate scripts:** `/tmp/verify-u39-{orchestrator,projection,readfault}-gates.sh`
  were reconstructed from the session transcript into
  `~/.local/state/karpal-audit/gates/` (same names, later edits applied).
- **Lost outright:** the R8 sweep rows (`results.jsonl`, 17,198 cases; totals
  survive in the PR comment) and the reviewers' replay logs for R7, R8, U39
  and the U41 rounds. They can be regenerated by re-running the commands in
  the reviewers' transcripts. Do not cite a `/tmp` path from an earlier
  document as if it existed.
- **Gate logs for the audited tree:**
  `/home/lucien/working/industrial-algebra/Karpal/target/gates/u39-integrated{,-proj}/`
  and `target/gates/u40-integrated/` (inside the checkout, not `/tmp`).

Evidence created from here on goes under `~/.local/state/karpal-audit/` or the
checkout's `target/gates/`, never solely under `/tmp`.
