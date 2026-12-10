# Audit 0.10 — per-round ritual (the checklist that lives in the contract header)

**Why this file exists.** `karpal-free` (PR #188) ran six review rounds to the ia-moment loop — dispatch, triage, reproduce, fix, push, next round — and **posted none of them to the PR as they happened.** The converged summary went up; the five rounds of findings and dispositions that produced it stayed in session transcripts until they were reconstructed afterwards (clearly labelled). The earlier crates' threads are complete because the posting was a habit. A habit does not survive context compaction. **This is the habit, written down.** It was derived from PR #184's thread, which has the shape right.

Operator directive, 2026-12-10: *the review loops are a training corpus; maintaining the intended pattern of the ia-moment skill matters.* The pattern, from the skill's own text: *"the PR thread — not the session transcript — is the durable record of the review process: finding → verification → fix or rejection."*

## The ritual — after every review round lands, before the next dispatch

1. **Triage under receiving-code-review.** Reproduce every finding before adopting it. Reject-with-reason is a valid disposition. *Verify before correcting, too* — r5 nearly rewrote a correct implementer sentence on instinct.
2. **Post the round to the PR** as one comment, in this shape:
   ```
   ## Round N — HEAD `<sha>` — X P1 / Y P2 / Z P3 — **NOT CONVERGED** | **CONVERGED** ✅
   ```
   then a table — `| # | Sev | Finding | Reproduced | Disposition |` — one row per finding. **Reproduced** says *by what check* (not ✅ alone). **Disposition** is one of: `Verified; fixed in <unit> (<commit>)` / `Verified; rejected because <reason>` / `Deferred (<ticket>)`. A round with zero findings still gets its comment.
3. **The reviewer's ambiguity footer goes on the PR** verbatim. It is the cheap window into what the reviewer guessed; it belongs in the durable record, not the transcript.
4. **When fixes land and are pushed**, update the dispositions with the commit sha (edit the round comment or reply on it — but the thread must carry finding → verification → fix).
5. **Then, and only then, dispatch round N+1.** Its contract's `Settled` section points at the thread: *"prior rounds' disposition comments exist on PR #N; a finding with a recorded disposition is not re-raised unless NEW evidence appears."*
6. **On convergence**, post the loop summary: rounds run, findings by severity, dispositions, HEAD reviewed, verification matrix.

## The contract header — state the posting action, not just the target

The `Record:` field is where the ritual is declared. **Never bare `report-only` on an open PR.** Use:

> **Record:** PR #NNN — findings post as one round comment per round (table + dispositions) **as each round lands**, before the next dispatch; reviewer's ambiguity footer included verbatim.

`report-only` is for a working tree with **no PR yet** — and then the contract says when the PR opens and that the rounds get posted then.

## Hard-won specifics (from #184–#188)

- **A round comment is written from the reviewer's report, verbatim**, with dispositions added — not summarized from memory after the fact. If a round has to be reconstructed, label it as reconstructed and say why.
- **The orchestrator's own findings** (things found while verifying a unit, not from a reviewer dispatch) get posted too, labelled as such — they are part of how the artifact reached its final shape (#188's guard: two holes found in orchestrator verification).
- **A `caller_ping` from a reviewer ends its turn by design** ("session will exit and parent will be notified"). Answer by `moment_resume` with the missing definition **and write the definition to disk** — don't interrupt, don't re-dispatch.
- **Corrections to earlier rounds** (a reviewer refuting a contract's prediction, a disposition later falsified) go **on the round they correct**, as an edit or a reply — the thread must show the correction, not just the final state.
- **Commit messages are not the record.** They are durable and accurate, but the PR thread is what a corpus reads. Both.
- **Before dispatching a contract, grep it for stale counts** (commits, files, tests) — r6's only P3 was the orchestrator's own bookkeeping.

## Self-check before dispatching round N+1

```sh
gh pr view <N> --json comments --jq '.comments | length'      # did it grow by one since round N landed?
gh pr view <N> --json comments --jq '.comments[-1].body' | head -3   # does it start "## Round N — HEAD …"?
```

If either answer is no, **post before dispatching.** The next round's reviewer is told the thread exists; it has to.
