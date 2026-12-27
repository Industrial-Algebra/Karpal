# Handoff — karpal-verify R4 fix round (crate 10), for a fresh orchestrator session

Read this file + the linked contracts. Do NOT resume the 75 MB session
(`2026-03-17T14-52-22…045e1e15.jsonl`); start small. Memory: `mem_545989a377dac623`
(and `mem_1383b831f89e412b` before it). This file is the source of truth for
"what is left"; numbers below were verified by the orchestrator's own gate runs.

## Where things are

Branch `chore/audit-karpal-verify` (PR #194 draft), **both remotes at `ad9b993`**.
All R4 fix units U15–U23 are merged. Next actions, in order:

1. **Push `ad9b993`** if not already pushed (merge + integrated gate done; push was
   the step the token discussion interrupted). Confirm:
   `export SSH_AUTH_SOCK=/run/user/1000/gcr/ssh; git push origin chore/audit-karpal-verify`
   then `git ls-remote origin refs/heads/chore/audit-karpal-verify` must equal HEAD.
2. **Fill U21's rows** in `/tmp/verify-wave2/r4-fix-round-comment.md` (placeholders
   `__HEAD__`, `__U21SHA__`, `__U21_16..19,21__`, `__U21O_*__`, `__U21MUT__`), using
   the verified values below. Post it on PR #194 (`gh pr comment 194 --body-file …`
   from the repo dir; byte-verify the posted comment id with `gh api`).
3. **Update triage** comment `7759356667` dispositions to the landed SHAs.
4. **R5 contract + dispatch**: `docs/plans/audit-0.10-karpal-verify-r5.md` over
   `origin/develop..ad9b993`, reviewer moment on `gpt-6.3-astra` (agent `reviewer`),
   per the ritual `docs/plans/audit-0.10-REVIEW-LOOP-RITUAL.md`.

## Verified values to paste into the fix-round comment

- `__HEAD__` = `ad9b993` (U21 merge). Integrated gate: **9/9** — verify **314/0**,
  workspace **2097/0**, runner suites ×3 **84/0**, all under
  `RUSTUP_TOOLCHAIN=nightly-2026-12-11`, label `waveC-merge-1`.
- `__U21SHA__` = `21bd805` (unit final; includes `21bd805` snapshot pin on top of
  `30525b8`). U21 unit gates 8/8 at `u21-orch-2`.
- `__U21MUT__` = **7 test-kills + 2 paired-equivalent survivors** of 9:
  `expiry_after_completion` and `try_wait_accepts_late` each survive alone (the
  other deadline check catches the late completion); the double mutant
  `late_completion_unchecked` dies (`completion_observed_after_the_deadline_is_a_failure`).
  Harness `/tmp/verify-wave2/mutations-u21.py` (+`.json`,`.log`).
- #16 (`__U21_16__` / `__U21O_16__`): unique owned snapshots — per-process counter +
  nanosecond stem, `create_new`, never reuse; `SnapshotGuard` installed immediately
  after the snapshot exists (every exit path cleans up). Pins:
  `every_invocation_owns_a_unique_snapshot`, `a_snapshot_is_removed_on_every_exit_path`,
  unit `runner::tests::snapshot_file_never_reuses_an_existing_file`. Oracle:
  `simultaneous.log` fast+slow both `Sat` on two distinct snapshot paths (was
  `slow Failure "missing input"`); `actual snapshot residue []` (was one orphaned
  `.lean`).
- #17: deadline checked after every wait and before every success — `try_wait`
  `Ok(Some(status))` arm and `StreamCapture::wait` entry both check expiry.
  Pin: `completion_observed_after_the_deadline_is_a_failure` (deterministic: child
  stops parent, helper waits for zombie, SIGCONT; no sleeps). Oracle: `late Failure
  … stderr="deadline exceeded after 400ms"` (was `late Unsat trusted=true`); `fifo
  … stderr="input is not a regular file: …"`, elapsed ~50 µs (was 450 ms).
- #18: `checked_add` deadline; overflow → `Failure` stderr exactly `deadline out of
  range`, never a panic. Pin: `a_representable_deadline_does_not_panic`. Oracle:
  `max duration panic=false status=Some(Failure) stderr=Some("deadline out of range")`.
- #19: non-UTF-8 snapshot path refused before spawn; `artifact.rs::path_to_string`
  now returns `Result<_, ArtifactError>` with new variant `ArtifactError::NonUtf8Path`.
  Pins: `a_non_utf8_snapshot_path_is_refused_before_spawn`, `a_fifo_input_is_refused_without_waiting`,
  `a_directory_input_is_refused_without_waiting`. Oracle: `tmpdir Failure … stderr=
  "snapshot path is not valid UTF-8"`, fixture never spawned.
- #21: CI manifest + markdown links derived from `report.lean_module.artifact_path`'s
  parent (fallback `<root>/lean`). Pin: `ci_manifest_links_follow_the_validated_lean_directory`
  in `karpal-verify/tests/session_ci.rs`. Oracle: `ci custom manifest=Some("…/custom/
  other-lean/M.manifest.json") exists=true link="- Lean manifest: …other-lean…"`.

## Evidence locations (do not re-derive; read from here)

- Fix-round comment draft: `/tmp/verify-wave2/r4-fix-round-comment.md` (all 34
  findings except U21 rows are already written and correct).
- Mutation harnesses + results: `/tmp/verify-wave2/mutations-u{15,16,17,18,19,20,21,22}.py|.json|.log`.
- Reviewer R4 evidence (do not edit originals): `/tmp/verify-r4-astra-evidence/`
  (`report.md`, `probe.sh`, `r4.rs`, `more.py`, `replay.sh`).
- Adapted probes (call-site-only adaptations): `/tmp/verify-r4-astra-evidence/probe/u1{5,6,7}-r4-adapted.rs`
  (identical), `u21-r4-adapted.rs`; replayers `probe-u15.sh`, `probe-u21.sh`.
- Unit contracts: `docs/plans/audit-0.10-karpal-verify-u{15,16,17,18,19,20,21,23}.md`,
  U22 ledger `docs/plans/audit-0.10-karpal-verify-u22-mutation-ledger.md`.
- Gate logs: each merged unit's `target/gates/<unit>-orch-N/` and the main repo's
  `target/gates/wave{A,B,C}-merge-1/`.

## Discipline reminders (unchanged)

- Never push to `develop`/`main`; PR #194's merge is the operator's. Unit merges
  into `chore/audit-karpal-verify` are ours; `--no-ff`.
- Every bash: `export SSH_AUTH_SOCK=/run/user/1000/gcr/ssh`; pin
  `RUSTUP_TOOLCHAIN=nightly-2026-12-11` inline; read each gate's own `exit=` line;
  fresh attempt label per retry, never reused.
- GitHub writes `--body-file` from the repo dir; re-fetch and byte-verify ids.
- Do not auto-merge PRs. External provers not on PATH (fixtures/shims only).
- Open by design: `karpal-diagram` and `karpal-schubert-types` test-target clippy
  predate this branch (their own audit units); label-change docs land with U8.

## Efficiency (why this handoff exists)

The old session was 75 MB / ~280k tokens repumped per turn and burned the weekly
GLM quota. Keep this session small: read this file and the one contract you are
executing, not the whole history. Moments stay on `deepseek-flash` (17 units cost
$4.87 total); the R5 review goes to `gpt-6.3-astra` (codex, off the GLM quota).
