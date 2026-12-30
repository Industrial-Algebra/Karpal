# Handoff — Karpal 0.10.0 `karpal-verify` audit: U41 A6.2b2 stopped after two fix rounds, awaiting operator decision

Written 2026-12-30 for a fresh session **after** the operator decides how to proceed. This file is
self-contained. Earlier handoff `audit-0.10-karpal-verify-HANDOFF-A6.md` (commit `d50e9fe`) has the
background from A6.1 through fix round 1; read it only if you need pre-r2 history.

## 1. Where things stand

- **Unit A6.2b2** is the test-only file-change seam (`Damage::{Bytes, Mode, Unlink, Move}` on `Vault`,
  actions by identifier, write-capable open). Contract r2 (`audit-0.10-karpal-verify-u41-a6.2b2.md`)
  is committed at `9220a2b` and remains binding and unmodified.
- **Units already accepted and committed on `verify-u41`:** A6.1, A6.2a (`be4400e`), A6.2b (`85429e3`).
- **A6.2b2 is NOT accepted and NOT committed.** The code (fix round 2 bytes) sits uncommitted in the
  worktree `/home/lucien/worktrees/Karpal/verify-u41` (branch `verify-u41`).
- **Stop rule triggered.** Two fix rounds were run:
  - Fix round 1 → code review r2: **CHANGES REQUIRED**, 0 P1 / 7 P2 / 2 P3 (all 7 prior round-1 P2/P1
    behaviours either closed or narrowed; r2 raised 7 new P2s).
  - Fix round 2 → code review r3: **CHANGES REQUIRED**, 0 P1 / 7 P2 / 1 P3. **All seven prior P2 and
    both prior P3 named reproductions reached their expected outcomes** and 89/89 restored twins were
    green; reviewer r3's **new** cases found the 7 P2s listed below.
  - Procedure rule: "two fix rounds without convergence is a signal to stop and consult the operator
    rather than continue." Therefore **no fix round 3 was started and no unit code was committed.**
- **Orchestrator reproduced all 18 cited r3 new cases on its own fresh copies** of frozen r3
  (18/18 matched reviewer full/focus exit codes; `long-no-reads` also matched isolated 7 rc 0 and
  `check.py` open rc 0). Soft limit 524288 unchanged. Record:
  `~/.local/state/karpal-audit/trees/u41-a62b2-r3/orchestrator/r3-findings-replay.json`.
- **Draft PR #194 stays draft and unmerged** (`chore/audit-karpal-verify`, last known `b534d8e`).
  Merging is the operator's decision.

## 2. Exact uncommitted state in `/home/lucien/worktrees/Karpal/verify-u41`

`git status --porcelain` must show exactly these three modified files and nothing else:

| File under `karpal-verify/tests/common/` | Lines | SHA-256 |
|---|---:|---|
| `u41_files.rs` (F, authority; unmodified by either fix round after its initial seam append) | 1026 | `66242794d97e217f72fc1031a8d2b017f0b23721bd80d076dba618ce6d144f1c` |
| `u41_files_controls.rs` (S, fix round 2) | 2207 | `d9d56bd959a63b2bcb6ce9f965b47cad44a434f73d743e716cff1967b91018bc` |
| `u41_create_controls.rs` (T, fix round 2) | 2918 | `dc840b886e8bdd7abbc741d17e5f1bf336ad096432ba28fc2f48357ce9f1c6b6` |

Protected, verified unchanged:
- Kernel `tests/common/u41_effects.rs` SHA-256 `ab04eef048260f0090e51eaa0d00be98d2c6ef9a8841613ba09a3e8b98f32f0c`.
- `fixture.rs` SHA-256 `1d21af6d789d59a528badd01001994e92decd0adf71fa7ae9223184cb9a97071`; `tests/u41_effects.rs`; `tests/fixture_discipline.rs`; all manifests; `karpal-verify/src`; all `docs/plans` except this new handoff (and `HANDOFF-A6.md` committed earlier at `d50e9fe`).
- Also leave alone: `.pi/`, `karpal-optics/target/`, and `stash@{0}` (`WIP on develop: 723fea8`).
- `karpal-verify/target/` is an empty pre-existing directory. Never commit `target/` output.

Baseline (accepted) versions of the three files at `d50e9fe`, if the operator chooses to revert:
- `u41_files.rs` `a27e50d6500358547a7f07daba14e114be5aec036070cec2966e53d3805c1734` (920 lines)
- `u41_files_controls.rs` `988d0c9ee8074ae1beb59a5f9c78c9622a67daa541e9ac8326aefe169df2cae0` (1863 lines)
- `u41_create_controls.rs` `8714dca458b0c0f9dd49c04378944001664b74dbea8852b05293d0f5e954cb99` (1647 lines)

## 3. Branch and mirror state

Branch `verify-u41` pushed to both mirrors (GitHub and Forgejo via dual-push `origin`). Commit chain:

- `<this handoff's commit>` — adds this handoff file only (three test files left uncommitted)
- `d50e9fe` — earlier handoff (fix round 1 in flight)
- `9220a2b` — A6.2b2 contract r2
- `fecdcdf`, `e4b2821` — status log for A6.2b
- `85429e3` — accepted A6.2b unit
- `51791e1`, `6ad799c`, `60ecf75`, `be4400e`, `81cd422` — earlier A6 contracts/units

`audit-0.10-karpal-verify-u41-a6.md` `## Status log` intentionally has **no** A6.2b2 entry because the unit is not accepted.

## 4. Where evidence lives (`S = ~/.local/state/karpal-audit`)

| What | Path |
|---|---|
| Frozen r3 tree (current fix round 2, 650/650 manifest verified) | `trees/u41-a62b2-r3/tree` + `trees/u41-a62b2-r3/FILES.sha256` |
| Code review round 3 report + 51 prior + 38 new case records | `trees/u41-a62b2-r3/evidence/REVIEW.md`, `DIFFS.md`, `replay/`, `newcases/` |
| Orchestrator r3 verification (gates, 192-case replay, `own.py`) | `trees/u41-a62b2-r3/orchestrator/REPORT.md`, `replay-summary.json`, `all-192-results.json`, `own.py.out` |
| Orchestrator r3 finding reproduction (18/18 match) | `trees/u41-a62b2-r3/orchestrator/r3-findings-replay.json` and `r3-findings-logs/` |
| Fix-round-2 implementer evidence (lean copy, 222 MB, build dirs removed) | `trees/u41-a62b2-r3/implementer-logs/` (`INDEX.md`, `check.py`, `replay/` 65 final cases) |
| Fix-round-2 brief and S/T r2→r3 diffs | Brief: `trees/u41-a62b2-r2/orchestrator/fix2-brief.md`; diffs: `trees/u41-a62b2-r3/orchestrator/S.r2-r3.diff` and `T.r2-r3.diff` |
| Prior round (r2) frozen tree and review | `trees/u41-a62b2-r2/tree`, `trees/u41-a62b2-r2/evidence/REVIEW.md` |
| Fix-round-1 orchestrator report (r2) | `trees/u41-a62b2-r2/orchestrator/REPORT.md` |
| Fresh r3 gate logs in worktree | `<worktree>/target/gates/u41-a62b2-r3/` (and `-proj`, `-orchestrator.out`, `-projection.out`) |
| Prover guard shims (prepend to PATH) | `~/.local/state/karpal-audit/guards/` |
| Gate scripts | `~/.local/state/karpal-audit/gates/verify-u39-{orchestrator,projection}-gates.sh <root> <label>` |

Worktree gate log dir `target/gates/u41-a62b2-logs-fix2` had its disposable cargo `target/` subdirs and temp fixture dirs deleted after copying (now ~154 MB of logs/patches); durable lean copy is in `trees/u41-a62b2-r3/implementer-logs`. Never touch operator-retained `verify-u39/target/gates` or `trees/u42-r1/tree/evidence`.

Sessions (reference only — prefer fresh reviewer sessions; do **not** resume the contaminated r2 first session `e895f97e-…` which trips a provider filter on every request):
- Code review r3 (clean completion): `/home/lucien/.pi/agent/sessions/--home-lucien-.local-state-karpal-audit-trees-u41-a62b2-r3-tree--/2026-12-30T23-37-39-162Z_686c41bd-9813c66f-cfcad87f-ac0c.jsonl`
- Code review r2 synthesis (clean completion, r2 findings): `/home/lucien/.pi/agent/sessions/--home-lucien-.local-state-karpal-audit-trees-u41-a62b2-r2-tree--/2026-12-30T22-50-22-435Z_aaa236ca-e4ece288-f73da772-8407.jsonl`
- Fix round 2 author: `/home/lucien/.pi/agent/sessions/--home-lucien-worktrees-Karpal-verify-u41--/2026-12-30T23-00-29-973Z_2b94506d-02fd0b44-c517a1d8-280a.jsonl`

## 5. Verified gates and replays on r3 (fix round 2)

Fresh orchestrator gates on exact r3 bytes, label `u41-a62b2-r3` (guards on PATH, inline
`RUSTUP_TOOLCHAIN=nightly-2026-12-11`, sequential):
- All native gate `.exit` files = 0 (28 files) and all 10 projected gate `.exit` files = 0.
- Counts (passed/failed/ignored): default **666/0/1**, amari **675/0/1**, all features **675/0/1**,
  alloc **53/0/0**, doctests **12/0/0**, workspace **2449/0/13**, seam controls `u41_effects` **30/0**,
  `fixture_discipline` **64/0**; projections non-Linux Unix **645/0/1** and **654/0/1**, non-Unix
  **377/0/1** and **384/0/1**; all Clippys rc 0 and fmt clean.
- Orchestrator replays on own scratch copies: 192 distinct original cases (all 70 r1 reviewer diffs,
  all 48 fix-round-1 cases, all 73 reviewer r2 new cases and `O06`; 65 via implementer packaging, rest
  via reviewer `row.json` order). **All 65 implementer final cases reproduced reference outcomes with
  zero mismatches**; final baselines per lane 30/0. Nine r2 overlay patches didn't apply on changed
  T/S (expected); reviewer r3 ported the meaningful ones into its `replay/` and `newcases/` sets.
- `own.py` on r3: `O10` killed, duplicated write (`O04`) killed with normal 26/4 summary (no abort),
  and the **only** survivor is `O06-writable-mode-unchecked`, an accepted observability limit.
- Reviewer r3 independently verified baseline (unit 30, discipline 64, default 666, 4 Clippys, fmt,
  20 focused runs, six producers + folder/latch/specific checks all rc 0) and `tree/` manifest before
  and after, with 0 non-version provider invocations.

## 6. Round-3 findings summary (full detail in `r3/evidence/REVIEW.md`)

Authority F was judged free of P1/P2 on r3 (byte-identical to the seam reviewed in r1/r2; no change
to reviewed implementation). All 7 remaining P2s and 1 P3 are in the control audits (`S`) or
supplemental completion logging (`T`):

| # | Severity | Mutants | Observed on r3 | Expected by reviewer | Nature |
|---|---|---|---|---|---|
| 1 | P2 | `eager-work`, `eager-yield` | 30/0 full, E focus 0 (survive) | 29/1 labelled E | Adjacency precision: `.map_err` **block argument** with statements is evaluated eagerly between final check and Unlink/yield, but `after_group` skips any balanced `(...)` as deferred. `nested-work` outside call does fail E. C:82,112 |
| 2 | P2 | `chain-err` (`nested-err`/`nested-if` pass) | `chain-err` 29/1, E 101 (`intervening work`) | 30/0 | Propagation-only `.map_err` chain (second conversion identity) rejected by single-conversion gap matcher. C:105,112 |
| 3 | P2 | `binding-paren`, `binding-qualified` | 29/1 O, `damage binding provenance` 15 vs 14 | 30/0, O 0 | Equivalent pre-dispatch `binding` grouping or associated-call spelling changes `tokens` count formula `9 + binding.check(` count. C:105,111 |
| 4 | P2 | `guard-paren` | 29/1 O, operand 0 vs 1 | 30/0, O 0 | Parentheses around `identity(&metadata) != id` fail exact compact guard string (`!= id {`). `id-ignored` (adding `&& false`) *is* caught. C:81,105,111 |
| 5 | P2 | `checked-same-length` (`checked-reuse` fails 8) | `checked-same-length` 30/0, O 0, checks 0 (survives) | 29/1 labelled O | Conditional selection of earlier `metadata` snapshot instead of `checked` when lengths agree; passes provenance prefix pin and behavioural length checks. Unconditional reuse fails control 8 at T:2301. C:82,105,111 |
| 6 | P2 | `handle-paren`, `checked-match-order`, `checked-type-qualified` | Each 29/1 O (O 101) | 30/0, O 0 | Equivalent RHS grouping, `Err` arm first in `match` extraction, or `std::fs::Metadata` type path rejected by `descriptor_origin`. C:105,111 |
| 7 | P2 | `negation-match` (`negation-if` passes) | 29/1 O, `structural: damage macro invocation` naming `match` | 30/0, O 0 | Unary `!(...)` after keyword `match` (e.g. negated expression in match scrutinee) misclassified as macro invocation by `!` scan (allowed predecessors only `""`, `if`, `return`). C:105,110 |
| 8 | P3 (carried) | `long-no-reads` | Full 30/0, isolated 7 rc 0, folder/open checks 0 | Advisory only (P3) | Deleting the `abcd` grant's healthy post-release reads (`c.uses`) is undetected in completion records; current T does perform them and reviewer kept this P3 because C:150 names two original grants and completion line claims the refusal. |

### Accepted observability limits and lexical limits (ruled in r2, confirmed in r3 — do not re-raise or pin with text)

- `late-short`, `O06-writable-mode-unchecked`, `lost-mode-recheck`, `release-late`: accepted observability
  limits. F:980,986–991 retains the actual mode, length and explicit drop steps. `set_len` remains
  undo-only in T (reset `true` only in undo path; other callers `false`).
- Outer plain-function helper lookup (`helper`) and outer alias (`alias-outer`) remain disclosed
  lexical limits for manual review, not claims of complete Rust analysis. Outer macro invocation
  inside the method (`macro`) is now caught by S's `!` scan.

## 7. Why it stopped converging (orchestrator assessment for operator)

The authority implementation has not changed since its first delivery and remains clean. Fix rounds
1 and 2 each closed **every** named finding from the preceding review (reviewer r3 explicitly confirmed
all 7 P2 + 2 P3 named reproductions from r2 closed). Non-convergence comes from iterating exact
lexical normalizers (`adjacent`, `descriptor_origin`, token-count formulas, exact compact guard
string, `!` macro scan) under the rubric where **every newly constructed behaviourally equivalent Rust
spelling rejected by a text pin is scored P2**, alongside small parser boundary bugs (`eager-work`,
`checked-same-length`, `match !(...)` false positive).

A straight fix round 3 without an explicit grammar/rubric boundary would likely close these seven
named cases and still leave review r4 able to generate fresh equivalent Rust spellings (nested
patterns, closures, further parens/type paths, method/associated forms). Conversely, simply deleting
or ignoring provenance/adjacency text pins would conflict with contract C:105–112's enumerated pins
for unobservable properties unless the contract or its scope ruling is amended. Contract-first rule
applies to any such change.

## 8. Operator decision required (Q4 — new; distinct from open Q3 and Q2)

**Ladder context:** `audit-0.10-karpal-verify-u41-a6.2b.md:29` lists **A6.2c's inputs as `2a, 2b, 2b2 and
executable policy`**, so A6.2c depends on A6.2b2 in that ladder row (A6.2 is also independently blocked
on Q3, the trusted system-program/compiler policy recommendation owed by the orchestrator, which has
not been delivered yet).

Options for the operator:

- **Option A (recommended if A6.2b2 is kept) — Bounded contract addendum + ONE narrowly scoped fix
  round + ONE confirmation review.**
  1. Operator authorizes a short reviewed addendum (r3) to `audit-0.10-karpal-verify-u41-a6.2b2.md`
     (contract-only edit, reviewed by a fresh `reviewer` for `CONTRACT READY`; r2 was READY so the
     "two revisions without READY" stop rule is not tripped, but a fresh contract review is still
     required). Addendum must do three things explicitly:
     - Fix genuine non-spelling precision gaps by naming them as in-scope: eager-work block converter
       evaluation in adjacency (#1), conditional snapshot substitution (`checked-same-length`, #5),
       and `match !(...)` false positive (#7 — unambiguous false positive in absence check).
     - Enumerate the **exact bounded set of equivalent spelling classes** structural pins must accept
       (e.g. grouping parens, `std::fs::Metadata` vs imported `Metadata`, match arm permutation with
       diverging error arm, chained `.map_err` with terminal identity closure, parenthesized binding
       receiver — #2, #3, #4, #6) and state that other non-enumerated syntactic forms outside the
       canonical spellings plus enumerated classes are **disclosed manual-review lexical limits**
       (P3/non-guarantees for future code review to note if used, not P2 false-positive findings).
     - State how #1 treats eager block expressions passed to `map_err`: either restrict accepted
       converter spellings to function paths / closures (excluding statement blocks, disclosed as a
       lexical boundary) or require normalization that skips only non-statement converter forms.
     - Optionally include P3 #8 (record `c.uses` report or include long healthy-use check in completion
       assertion; cheap while T is already open).
  2. Then run ONE fix round (`astra` implementer mode) restricted to S and T (F unchanged) against the
     addendum + the 7 named P2 cases and 1 P3, verify on orchestrator's own copies (gates + replays),
     then ONE confirmation review (`reviewer`, fresh session, context-hygiene rules in §9) **whose
     brief binds it to the addendum's enumerated spelling grammar and limits further equivalent-spelling
     P2s to violations of that enumerated grammar plus concrete non-guarantee escapes within contract.**
  - Trade-off: one contract review + one fix round + one code review (~1.5–2 hours wall clock, moments
    on `openai-codex` not orchestrator GLM/Z.ai budget). Directly addresses root cause. Residual risk:
    reviewer finds a non-spelling gap in the enumerated grammar — mitigated by the explicit addendum
    boundary.

- **Option B — Authorize one plain fix round 3 with no contract change.**
  Close the exact 7 P2s (and optionally P3 #8) literally from r3 report in S/T, orchestrator verifies,
  then review r4 with the current r3 rubric. Lowest process overhead to start; highest probability of
  another CHANGES REQUIRED on newly minted equivalent spellings, after which operator must decide again.

- **Option C — Abandon A6.2b2 and revert uncommitted work (only on explicit operator instruction).**
  Restore the three test files to `d50e9fe` bytes (digests in §2), keep r3 frozen trees for audit
  history, and record A6.2b2 as stopped/not accepted. Consequence: A6.2c ladder row lists `2b2` as a
  dependency, so continuing to A6.2c would additionally require a reviewed ladder dependency revision
  (A6.2c is already blocked on Q3 anyway). Draft PR #194 stays draft.

## 9. Binding rules for whatever the operator chooses

- **Contract first; orchestrator replays everything on its own copies.** Never trust author or reviewer
  claims without reading the diff and running own gates/replays. Author/reviewer run NO git writes.
- **Allowed files for any A6.2b2 fix:** S and T only; F (`u41_files.rs`), kernel, `fixture.rs`, manifests
  and `src` must stay byte-identical (F digest in §2). Commit only on APPROVED after an authorised round.
- **If A6.2b2 reaches APPROVED later:** commit the three test files as the unit commit, then a separate
  status-log commit adding `### A6.2b2 — accepted (YYYY-MM-DD)` under `## Status log` in
  `audit-0.10-karpal-verify-u41-a6.md` (unit hash, review rounds, carried P3s and accepted limits
  `late-short`/O06/`lost-mode-recheck`/`release-late`/`helper`/`alias-outer`, contract addendum hash if
  any). Push `verify-u41` with `git push origin verify-u41` (dual-push reaches GitHub and Forgejo) and
  confirm with `git ls-remote origin refs/heads/verify-u41` and `git ls-remote king-ghidorah refs/heads/verify-u41`.
  Run full gate matrix under a fresh never-used label before committing. Never merge PR #194.
- **Instrument rule:** structural text audits only for key isolation, exact option forwarding,
  descriptor provenance despite descriptor-number reuse, operations no control can sample,
  check/syscall adjacency, and absence inventories. No text pin of outcome propagation, release/drop,
  payload result, callback counts, or non-adjacent behavioural checks; no text pin of a property a
  behavioural probe can observe. Structural diagnostics start `structural:`.
- **Toolchain and provers:** `RUSTUP_TOOLCHAIN=nightly-2026-12-11` inline on every cargo command; never
  invoke `rustup`. Guards from `~/.local/state/karpal-audit/guards` first on `PATH`, `BLOCKED` file in
  evidence dir, verify zero non-version real provider lines. `--offline --locked` on cargo tests.
  Sequential cargo runs per target directory.
- **Isolated probes:** child shell `ulimit -Sn 256` + `U41_NOFILE_PROBE=1` + `--test-threads=1` only;
  never lower Cargo's or full harness's limit; parent soft limit 524288 unchanged. Host-dependent
  probes announce missing prerequisite / did-not-run. `fixture.rs` append-only below line 523.
- **Projections:** feature `#[cfg(...)]` attributes single-line. Projection totals non-Linux Unix
  645/654 and non-Unix 377/384 (11 in unit binary). Never reuse a gate label.
- **No `/tmp` for evidence or scratch:** all scratch under `~/.local/state/karpal-audit/tmp/` or evidence
  dirs; `/tmp` was wiped on 2026-12-26. After freezing trees and copying evidence, remove cargo
  `target/` dirs and large build outputs from implementer/reviewer log trees.
- **Reviewer dispatch and content-filter hygiene:**
  - Agent `reviewer` (default `gpt-6.3-astra`, thinking high). Implementer `astra` (implementer role
    line explicit), neutral wording everywhere: "the test-only file-change seam", identifiers
    `Bytes`/`Mode`/`Unlink`/`Move`, "write-capable open", **no security vocabulary**.
  - **Require context hygiene in reviewer brief:** write `evidence/REVIEW.md` on disk in step 1 with a
    placeholder verdict and update it after every section; never `cat` raw `.diff` files or print diff
    bodies/full logs to stdout (apply via `patch -i` in scripts and print only compact numeric rcs,
    counts, short test names); keep tool stdout capped at ~60 lines. This prevented filter errors on
    the clean r2-synthesis and r3 runs (r2's first session died mid-review when raw context grew and
    its context remained permanently unresumable).
  - Moments are fire-and-forget: dispatch, end turn, act on completion message, never poll. If a
    moment errors from a filter, check `evidence/REVIEW.md` on disk first; if incomplete, start a
    **fresh** synthesis moment over saved `row.json`/logs (do not resume a filter-flagged session).
- **Carried standing advisories outside A6.2b2 (do not patch):** directory link-count probe requires a
  filesystem reporting the transition (ext4 yes, btrfs no); A6.2b evidence-index `Some(Unbound)` vs
  `Err(Unbound)` text typo in old fix-round logs (assertions fail correctly, A6.2b status log item 1);
  A6.2b's constructor-count literal note was handled for the B2b2 `OpenOptions::new()` inventory via
  the `strip(..., true)` literal-mask check and passing `literal` decoy. P3 #8 from r3 (`long-no-reads`)
  is carried only while A6.2b2 remains unaccepted.

## 10. Open operator questions already on the books (untouched by this handoff)

- **Q3 (blocks A6.2c):** trusted system-program and compiler list, authentication per entry, helper
  packaging. Operator approved candidate-B pivot and confirmed trust boundary; orchestrator still
  owes a concrete recommendation with trade-offs (one proposal, not a questionnaire). Not started
  here because this session was restricted to A6.2b2 and Q4 stops the unit.
- **Q2 (blocks A6.5b):** "the runner reports" — actual launch argv/cwd vs production reporting seam
  (`ExecutionResult` retains `plan.clone()`, not argv/cwd).
- **Standing ladder decisions:** first-arrival identity fallback rejected → A6.4i must demonstrate a
  role channel or ladder stops there. `Dir::rename` can replace occupied destination (no atomic
  no-replace, single-owner boundary); same-inode content edits from first read-back byte through
  return (including synchronous callbacks) are outside installation guarantee.
