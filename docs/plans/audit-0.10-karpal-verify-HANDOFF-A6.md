# Handoff — Karpal 0.10.0 `karpal-verify` audit: U41 Stage A6, damage seam in flight

Written 2026-12-28 for a fresh orchestrating session. This file is the whole
brief: read it once, in full, then work from the paths it names. Do not re-read
the earlier plan documents unless a step below sends you to one.

## 1. Start here

- **Audit.** Draft PR #194 (`chore/audit-karpal-verify`, at `b534d8e`) carries
  the 0.10.0 audit of the `karpal-verify` crate. Production code is clean. The
  open work is the **test harness**: review round R8 is *not converged* (14 of
  15 harness root causes open), and the remedy is U41 Stage A6 — rebuilding the
  harness's fixture layer unit by unit, **contract first**.
- **Method.** For each unit: the author agent writes a plan contract → an
  independent contract review converges → the author implements it literally →
  the orchestrator verifies (reads every line against the contract, replays
  every witness and mutant on its own copy, runs its own gates) → independent
  code review rounds until APPROVED (no P1, no P2) → commit.
- **Position.** Units A6.1, A6.2a and A6.2b are accepted and committed. Unit
  **A6.2b2** (the "test-only file-change seam": a harness-only operation that
  damages a fixture file in one of four controlled ways, so controls can prove
  the authority refuses a damaged file) is implemented, received code review
  round 1 (2 P1, 7 P2, 1 P3), and has had **fix round 1 — uncommitted and not
  yet verified by the orchestrator**.
- **Next.** Verify fix round 1, run review round 2, commit if approved
  (procedure in §5). Then bring the operator the Q3 recommendation (§8).
- **Do not** merge PR #194. It stays a draft; merging is the operator's.

Cost note: the previous orchestrating session became expensive because its own
context grew large (§10). Keep this session to the one unit, and write the next
handoff at the end of it.

## 2. Where everything lives

| What | Path |
|---|---|
| Worktree with the in-flight unit | `/home/lucien/worktrees/Karpal/verify-u41` (branch `verify-u41`) |
| Main checkout, audit branch | `/home/lucien/working/industrial-algebra/Karpal` (branch `chore/audit-karpal-verify`) |
| Earlier handoff (R1–R8, U24–U42 history) | main checkout: `docs/plans/audit-0.10-karpal-verify-HANDOFF-R8.md` (not on `verify-u41`) |
| A6 design contract + **status log** | `docs/plans/audit-0.10-karpal-verify-u41-a6.md` (status log = `## Status log`, one `###` per accepted unit) |
| Unit contracts | `docs/plans/audit-0.10-karpal-verify-u41-a6.2.md` (A6.2a), `-a6.2b.md` (A6.2b and the b2 draft), `-a6.2b2.md` (r2, binding) |
| Frozen trees and evidence | `~/.local/state/karpal-audit/trees/` (see §6) |
| Verbatim review reports | `~/.local/state/karpal-audit/reviews/u41-a62*-*.md` |
| Gate scripts | `~/.local/state/karpal-audit/gates/verify-u39-{orchestrator,projection,readfault}-gates.sh <root> <label>` |
| Gate logs | `<worktree>/target/gates/<label>/` and `<label>-proj/` |
| Prover guard shims | `~/.local/state/karpal-audit/guards/` (on `PATH`; every real provider attempt must stay at zero) |
| Scratch (rebuildable) | `~/.local/state/karpal-audit/tmp/` |

Never keep a sole copy under `/tmp` (it was wiped on 2026-12-26).

## 3. Branch state

`verify-u41`, pushed to both mirrors (GitHub + Forgejo), most recent first:

| Commit | Content |
|---|---|
| *(this handoff)* | parent of everything below |
| `9220a2b` | A6.2b2 plan contract, r2 |
| `fecdcdf` | status log: cite the A6.2b unit commit by its final hash |
| `e4b2821` | status log: A6.2b accepted |
| `85429e3` | **A6.2b unit** (creation) |
| `51791e1` | A6.2b contract + the b2 draft |
| `6ad799c` | projection-label correction |
| `60ecf75` | status log: A6.2a accepted |
| `be4400e` | **A6.2a unit** (file authority, acquisition) |
| `81cd422` | A6.2a contract, r3 |

Other branches: `chore/audit-karpal-verify` at `b534d8e`; `verify-u42` at
`77176dd` (U42, merged; closes finding F8). U41 Stage A's earlier attempt is
preserved NOT FOR MERGE at `b2060ec` on `verify-u41` — do not resurrect it.

**Uncommitted in the worktree — fix round 1 of A6.2b2, three files:**

| File under `karpal-verify/tests/common/` | Lines | SHA-256 |
|---|---:|---|
| `u41_create_controls.rs` | 2893 | `b7c1dccf0302e48728e3baca5081709145d712eb04b4ab6962ad491d8b8e7528` |
| `u41_files_controls.rs` | 2096 | `c0cfeb202cb7f9ba3a56d0af254a43c033e5243f7538c5527bb1e241a268a77d` |
| `u41_files.rs` (the authority; unchanged by the fix round) | 1026 | `66242794d97e217f72fc1031a8d2b017f0b23721bd80d076dba618ce6d144f1c` |

Protected and must not change: `u41_effects.rs` (the stream kernel)
`ab04eef048260f0090e51eaa0d00be98d2c6ef9a8841613ba09a3e8b98f32f0c`;
`fixture.rs` `1d21af6d…`; `tests/u41_effects.rs`; `tests/fixture_discipline.rs`;
every manifest; `karpal-verify/src`. Also leave alone: `karpal-optics/target/`,
`.pi/`, and `stash@{0}`.

## 4. The unit in flight: A6.2b2

**Contract.** `audit-0.10-karpal-verify-u41-a6.2b2.md` (r2, committed at
`9220a2b`, contract review CONTRACT READY). It commissions, in the authority
file, an appended `Damage` enum (`Bytes`, `Mode`, `Unlink`, `Move`) and a keyed
`Vault::disturb` with this order: foreign-grant check → role (`Ordinary` only)
→ claim → binding → preparation → the `before_change` callback once → claim and
binding again → the action. `Bytes` opens the leaf write-capable (write, no
follow, nonblocking; no create, truncate or append), takes identity from the
retained read pin rather than a lookup, re-observes the name even when the open
failed, rechecks the writable descriptor, its mode and its length, then makes
exactly one three-byte write through the stream writer and returns the stream
error unchanged. `Mode`, `Unlink` and `Move` return `Ok(())` with no stream
event. The latch and the grant stay as they were. Inventories in the controls
file are updated to exact counts. Everything else is in the contract.

**Implementation** (author agent, 18 min; verified by the orchestrator on its
own copy): the seam matched the contract step for step; the authority and the
creation controls were pure appends over the accepted A6.2b bytes; the
implementer's nine witnesses and seven inventory replays all reproduced; gates
27 native + 10 projected all exit 0.

**Code review round 1** (`trees/u41-a62b2-r1/evidence/REVIEW.md`, `DIFFS.md`):
CHANGES REQUIRED. The authority's seam was judged correct; every finding was in
the controls and audits, and the orchestrator's replay reproduced all of them:

| # | Finding |
|---|---|
| P1-1 | A failing `Bytes` control could panic during unwind (restoration overwrote three of six bytes) — the harness aborted with no summary instead of a red test |
| P1-2 | Structural audits prescribed error propagation (`?` versus an equivalent `map_err`) — outside the instrument rule (§7) |
| P2-3 | A hidden retry loop and an ambient lookup (`symlink_metadata(".")`) passed 30/30 |
| P2-4 | Claim-versus-binding precedence untested: both check-order swaps survived |
| P2-5 | A successful action could clear an earlier latched rejection undetected (the orchestrator found this survivor independently) |
| P2-6 | `Move` destination coverage incomplete (provisioned directory, retained prefix, changed mode) |
| P2-7 | The repeated-length oracle distinguished only three bytes from four |
| P2-8 | The post-success claim recheck was unobserved |
| P2-9 | The isolated-producer evidence checker could credit a case that never ran |
| P3-10 | Misleading latch diagnostic |

**Fix round 1** (author agent, 11 min; **claims only — none of this has been
verified by the orchestrator yet**). All ten addressed in the two controls
files; the authority and the kernel byte-identical (the digests in §3 were
re-read from the worktree and match the report). Evidence with 48 isolated
replays: `<worktree>/target/gates/u41-a62b2-logs-fix/INDEX.md` (durable copy in
`trees/u41-a62b2-r2/implementer-logs/`). What it says it did:

- P1-1: length-first verified undo; restoration failures isolated, so a
  failing control ends as a normal red test with a summary.
- P1-2: propagation syntax pins removed; the two equivalent spellings pass.
- P2-3: masked absence inventory covering the loop and both ambient lookups.
- P2-4: combined claim-and-mode damage at both checks → `Claim`, zero and one callbacks.
- P2-5: all four successful actions run after a prior rejection; latch retained.
- P2-6: the three destination cases → `Duplicate`.
- P2-7: the late-length witness over lengths 4, 5 and 8.
- P2-8: a calibrated same-thread `rchar` interval (55 versus 110 marker bytes).
- P2-9: the evidence checker requires exact, distinct, named outcomes; four
  omission mutants now fail in their isolated runs.
- P3-10: the latch is captured before later reads.

**Carried, not closed — needs the reviewer's ruling in round 2.** The mutant
`own2/late-short` (a seam that accepts a file shortened before the callback)
still survives. The implementer's argument is that it is a limit of the
contract, not a gap in the controls: the callback only runs on an initially
verified three-byte inode, a non-truncating write cannot shorten it, `set_len`
is authorized only during undo, and substituting the file changes its identity.
Accept it as contractual and record it, or require a control — the reviewer
decides; the orchestrator does not patch it.

## 5. Resume procedure

Work in `/home/lucien/worktrees/Karpal/verify-u41`. Steps 1–3 are the
orchestrator's own verification; do them before believing any claim in §4.

**Step 0 — confirm the state.** `git status --porcelain` shows exactly the
three files of §3 and nothing else. Re-read their digests, and the kernel's,
against `trees/u41-a62b2-r2/FILES.sha256` (650 files; the frozen copy of the
worktree made after fix round 1).

**Step 1 — gates on the fix-round bytes, under a new label.** Run the
orchestrator script, then the projection script, **sequentially** in the
worktree (never two cargo runs in one target directory at once), each with
`<root>` = the worktree and `<label>` = a label no earlier run has used (for
example `u41-a62b2-r2`). Capture each script's stdout to
`target/gates/<label>-orchestrator.out` and `-projection.out`. **Wait on the
process, not on an exit file** — a reused label once left stale exit files
behind and stale logs were read as fresh. Expected:

| Gate | Expected |
|---|---|
| Native (27) and projected (10) | every `exit=0` |
| `cargo test -p karpal-verify` | 666 passed / 0 failed / 1 ignored |
| … with `--features amari`, with `--all-features` | 675 / 0 / 1 each |
| `--no-default-features` (alloc) | 53 / 0 / 0 |
| doctests | 12 / 0 / 0 |
| whole workspace | 2449 / 0 / 13 |
| `--test u41_effects` | 30 / 0 |
| `--test fixture_discipline` | 64 / 0 |
| projections: non-Linux Unix, default / all | 645 / 654 passed (11 in the unit binary) |
| projections: non-Unix, default / all | 377 / 384 passed (11 in the unit binary) |

**Step 2 — replays on your own copy.** Scripts from
`trees/u41-a62b2-r1/replay-orchestrator/` (`replay_impl.py`, `own.py`,
`replay_reviewer.py`): copy them, point their pristine directory at the r2
tree and their log root at `u41-a62b2-logs-fix`, and run them in a scratch copy
under `~/.local/state/karpal-audit/tmp/`. What must come out:

- Reviewer's round-1 mutants (`trees/u41-a62b2-r1/evidence/target/gates/*/*/mutant.diff`,
  70 diffs): every round-1 survivor dies **except** `own2/late-short` (§4).
  `own3/equivalent-open` and `own3/equivalent-errno` must now pass 30/30.
  `saved/literal` is a decoy and must stay green.
- The duplicated write (`second-write`) must now end as one failed test with a
  summary — not a signal.
- Orchestrator's `own.py` (15 seam mutants): `O10-latch-reset-on-success`, which
  survived round 1, must now die.
- The implementer's fix-round replays: at least one per finding, plus the four
  P2-9 omission mutants in the isolated lane. The isolated lane is a child
  shell with the soft descriptor limit lowered to 256, `U41_NOFILE_PROBE=1`
  and `--test-threads=1`; the limit is changed only by the shell wrapper,
  never from Rust, and the parent's limit (524288) must be unchanged after.

**Step 3 — read the diff.** The fix round's change is the two controls files
between `trees/u41-a62b2-r1/tree` and `trees/u41-a62b2-r2/tree`. Read it against
the ten findings. The authority must be byte-identical to its round-1 bytes.

**Step 4 — code review round 2.** Freeze nothing new (r2 is frozen). Dispatch
the `reviewer` agent on `trees/u41-a62b2-r2/tree`, read-only, building only
inside that copy and its `evidence/` directory, report to
`evidence/REVIEW.md` on disk. The brief is round 1's brief plus: confirm each
of the ten closures with the reviewer's own round-1 diffs; rule on
`late-short`; write at least ten new mutants aimed at the new controls and at
the new absence inventory and evidence checker; re-check the instrument rule
(§7) on every structural pin the fix round added. Use neutral wording (§7).
After the review, delete any `target/` or build output the reviewer left under
`evidence/` (round 1 left 3.1 GB; keep diffs, logs, summaries).

APPROVED = no P1 and no P2. If CHANGES REQUIRED: replay the findings, then a
fix round restricted the same way; two fix rounds without convergence is a
signal to stop and consult the operator rather than continue.

**Step 5 — commit.** Commit the three test files as the unit commit, then a
separate status-log commit adding `### A6.2b2 — accepted (<date>)` under
`## Status log` in `audit-0.10-karpal-verify-u41-a6.md` (unit commit hash,
review outcome, carried P3s, the `late-short` ruling). Push `verify-u41`
(`git push origin verify-u41` reaches both mirrors) and confirm with
`git ls-remote origin refs/heads/verify-u41` and the same against
`king-ghidorah`. Save a memory entry. P3s are recorded and carried, never
patched after the final review.

**Step 6 — on to Q3 (§8) and the next unit.** Write a fresh handoff before
starting the next unit.

## 6. Evidence trees

Each holds a frozen `tree/`, `FILES.sha256`, `evidence/REVIEW.md`, the
implementer's logs, and the orchestrator's replays.

| Tree | Content |
|---|---|
| `u41-a62a-r1…r4`, `u41-a62b-r1…r3` | code review rounds of A6.2a and A6.2b |
| `u41-a62-contract`, `u41-a62b-contract`, `u41-a62b2-contract` | contract reviews |
| `u41-a62b2-r1` | the implementation as first delivered; code review r1; 70 reviewer diffs; orchestrator replays and `orchestrator-O10-latch-reset.diff` |
| `u41-a62b2-r2` | **the fix-round-1 bytes** (current); implementer's 48 replays |
| `u41-a61-r1` | A6.1 review |

Build output under any of these is disposable. Left for the operator, not to
be deleted by an agent: `verify-u39/target/gates` (84 GB) and
`trees/u42-r1/tree/evidence` (7.2 GB).

## 7. Binding rules

- **Contract first, literal implementation.** No design is implemented before
  its contract has converged in independent review. Two contract revisions
  without READY → stop and consult the operator. (Stage A's first attempt was
  stopped after five unreviewed design rounds.)
- **The orchestrator replays everything itself** — every reviewer mutant, every
  implementer witness — before acting on a review or committing.
- **Instrument rule.** Structural text audits are allowed only for: key
  isolation, exact option forwarding, descriptor provenance despite descriptor
  number reuse, operations no control can sample, check/syscall adjacency, and
  absence inventories. Everything else is behavioural. A text audit that pins
  outcome propagation, release, a payload result or a non-adjacent behavioural
  check is a finding; so is a property pinned by text when a behavioural probe
  is available.
- **Author and reviewer do not write git.** The orchestrator commits and pushes.
- **`fixture.rs` is append-only below line 523**, because
  `tests/fixture_discipline.rs` records exempted raw sites by line number.
  `cargo test -p karpal-verify --test fixture_discipline` (64 tests) and a
  whole-workspace run are **completion gates of every unit**.
- **Inventories are deliberate.** Any unit that adds open sites, directory
  creation, renames, removals, permission changes or writer/transfer calls to
  the authority must update the controls' inventories to the exact new counts.
- **Toolchain and provers.** `RUSTUP_TOOLCHAIN=nightly-2026-12-11` inline on
  every cargo command; never invoke `rustup`. No external SMT, Lean or Kani
  provider is ever contacted: guard shims answer, the ledger says `BLOCKED`,
  real provider attempts stay at zero.
- **Host-dependent probes** (directory link-count transition, `/proc/thread-self/io`
  accounting, descriptor exhaustion under a lowered limit) must report a
  missing prerequisite or a did-not-run notice — never pass or fail silently.
- **Projection lane labels.** Non-Linux Unix = 645/654; non-Unix = 377/384.
  Feature attributes must stay single-line for the projection script to
  neutralize them.
- **Neutral wording in every brief and report.** Call the unit "the test-only
  file-change seam" and its actions by identifier (`Bytes`, `Mode`, `Unlink`,
  `Move`); say "write-capable open"; no security vocabulary. A review's
  closing chat message was once blocked by a content filter while its
  `REVIEW.md` on disk was complete — when that happens, read the report from
  disk.
- **Moments are fire-and-forget.** Dispatch, end the turn, act on the
  completion message. Never poll.
- **Gate labels are never reused.**
- **Carried P3s** (do not patch): the directory link-count probe needs a
  filesystem that reports the transition (ext4 yes, btrfs no); an evidence-index
  `Some`/`Err` typo; the constructor count does not mask literals.

Agents: the author/implementer is `astra` (`gpt-6.3-astra`, provider
`openai-codex`), given an explicit role line for each mode; reviews use the
`reviewer` agent, read-only, with no git writes, nothing under `/tmp`, and any
cargo target it creates deleted before it finishes.

## 8. Open operator questions

- **Q3 — blocks A6.2c** (launch capabilities on this module). Needed: the
  trusted system-program and compiler list, how each entry is authenticated,
  and how helpers are packaged. The operator approved the pivot to candidate B
  and confirmed the trust boundary; the orchestrator owes a concrete
  recommendation. Bring one proposal with its trade-offs, not a questionnaire.
- **Q2 — blocks A6.5b.** "The runner reports" — what the actual launch argv and
  working directory are, versus a production reporting seam. Relevant fact:
  `ExecutionResult` retains `plan.clone()`, not the argv or cwd.

## 9. What follows A6.2b2

Ladder, in order: **A6.2c** (launch; blocked on Q3) → **A6.3** (+3f, +3b) →
**A6.4** lifecycle gate → **A6.4i** identity gate → **A6.5–A6.10** (A6.5b
blocked on Q2). Two standing decisions: the first-arrival identity fallback was
rejected, so **A6.4i must demonstrate a role channel or the ladder stops
there**; and non-guarantees are stated rather than papered over (`Dir::rename`
can replace an occupied destination — no atomic no-replace against a racer,
single-owner boundary; same-inode content edits from the first read-back byte
through return, including synchronous callbacks, are excluded from the
installation guarantee).

Kernel facts, unchanged: `Lane`/`Reader`/`Writer`;
`Site.key = "U6S1" || F(scope) || U(slot) || kind`; plan
`"U6P1" || key || fault || frequency`; faults `ReadError`/`WriteError`/`AfterOutput`;
`Failure::{Io, Length{expected, actual}}`.

## 10. Keeping the next session cheap

The weekly Z.ai quota is spent by the orchestrating session itself: cost is
roughly context × turns, and every turn re-sends the whole history. The
author and reviewer moments run on another provider. What made the last
session expensive, and the rule for each:

| Cause | Rule |
|---|---|
| One session carried four units and their summaries | One unit per session; hand off at the end of it |
| Tool output of hundreds of lines (a recursive `find` error flood, an evidence listing) | Cap every command's output: `head`, `tail`, `cut -c`, counts instead of listings |
| Reading whole files and long logs | Read the diff, the summary and the digest; grep for the rest |
| Several short turns where one would do | Batch a verification step into one script and one call; wait on a process in one blocking call |
| Mechanical drills run in the orchestrator's own context | Consider dispatching the gate-and-replay script to a DeepSeek moment that returns only counts and survivors; the orchestrator judges |
| Implementer scratch of several GB per round | After freezing a tree, delete `build*`, `tmp*`, `target`, `debug` and files over 3 MB that are not logs |

## 11. Sessions and memories

Reviewer sessions (resumable with `pi --session <path>`):

- A6.2b2 contract review:
  `/home/lucien/.pi/agent/sessions/--home-lucien-.local-state-karpal-audit-trees-u41-a62b2-contract-tree--/2026-12-28T02-29-32-326Z_f0bcb131-eab6f8f9-107f2a14-2571.jsonl`
- A6.2b2 code review r1:
  `~/.pi/agent/sessions/--home-lucien-.local-state-karpal-audit-trees-u41-a62b2-r1-tree--/2026-12-28T03-09-45-764Z_52346e2b-edad8fb3-e723b6b1-cb7a.jsonl`

Author session, fix round 1:
`/home/lucien/.pi/agent/sessions/--home-lucien-worktrees-Karpal-verify-u41--/2026-12-28T03-22-44-600Z_68cd9491-92a026eb-1d24f3ce-66fc.jsonl`

Previous orchestrating session (large; consult only by targeted search, do not
resume): `~/.pi/agent/sessions/--home-lucien-worktrees-Karpal-verify-u41--/2026-12-28T02-50-32-758Z_b8e267cd-d21fd2db-2d7ecc8f-8f74.jsonl`.

Memory entries: `mem_2377d9dbdf1d8271` (resume procedure, fix round 1),
`mem_55957c6069125e51` (code review r1), `mem_408fa794d6895951` (A6.2b2
contract), `mem_412edde0de9f5bd1`, `mem_984868a11ab2b2f5` (A6.2b arc),
`mem_c7727fd93a6349ce`, `mem_85e1d6dcf196ece6`, `mem_b0362d07403b7684` (A6.2a
arc), `mem_0f349f18bff64970`, `mem_6acffe4c28b60992` (A6.2b contract).
