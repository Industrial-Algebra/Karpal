# Revision note (r2)

I replayed `bash ~/.local/state/karpal-audit/trees/u41-a6-contract/evidence/review.sh` against the frozen r1 contract (identical SHA-256 to the pre-edit file). Evidence: `run.WdEKxFDP/` beside that script. I accept all six findings:

1. `snapshots.rs:529–565` opens and writes the FIFO; `deadlines.rs:181–266` keeps a writable descriptor across fork. Rule 6 now isolates exactly these two controls and requires separate execution and review.
2. The reference model passed 11/11. I reproduced the six non-exclusive failure sets. The mutant table now requires the named assertion, in order, not just a red test name.
3. `swallow` passed 11/11 but its extra probe returned `Io(Other)` for a real `BrokenPipe`. Test 10 now checks both frequencies and the next call.
4. `ordering` passed 11/11 but its extra probe returned `Encoding` instead of `EmptyScope`. Test 4 now checks all three precedence boundaries. The augmented reference model passed 13/13 without mutations; r2 folds the two probes into the existing eleven controls.
5. I traced the cloned plans at `invocation_authority.rs:2664–2684` through `runner.rs:1798–1802,4233–4239`. No parent role is passed there. A6.4 now requires descendant reaping; A6.4i gates the journal on demonstrated child identity. Later proofs are split.
6. Both version flags returned 0 plus a Bash version here, 2 and empty stdout on dash. I checked the runner's argument and retention logic. The bridge contract now expects shell-specific versions and zero stand-in probe attempts.

# Revision note (r3)

Applied by the orchestrating session from the round-2 convergence review (`CONTRACT READY`, no blocking findings, three advisories; evidence `evidence-r2/` beside the review script). None touches the commissioned unit A6.1, its interface, framing, validation order, fault semantics or tests. Advisory 1: rule 6 had lost r1's explicit three-way separation between evidence records, ordinary writes and programs; restored. Advisory 2: the `BusyProbe` matched replay proves the busy mechanism but not that the timed production invocation met the busy window; a retry-disabled control or an independent observation of both production probe attempts is now required before claiming the retry was exercised. Advisory 3: the identity gate now records the round-2 finding (no role channel in the production runner today; a Linux-only stdin candidate demonstrated in isolation only; independent binding and swapped or omitted channel rejection required) and rejects a first-arrival fallback, which the orchestrating session had proposed and now withdraws.

# U41 A6 — Fixture effects in Rust: comparison and implementation plan

> Use the executing-plans skill for the contracted unit only. This is a proposal against `verify-u41` at `b2060ec`, not authorization to migrate.

**Goal:** A failed fixture step cannot be mistaken for the outcome the test intended to observe.

**Architecture:** Choose B. Run ordinary test code and a small, closed set of tool stand-ins through the same Rust effect boundary. A stand-in is a program the runner invokes in place of a tool. Most of this inventory is code *inside* those programs, not work the parent can do in advance.

**Tech stack:** Rust 2024, standard library, pinned nightly, one fixed system-shell bridge where required, six quarantined raw cases. No new interpreter.

## 1. What actually needs migrating

### Unit and method

A **source site** here is one distinct source literal contributing a shell body, including a wrapper or a choice of body fragment. It is not a test, a distinct program, a branch taken, or an acceptance key. For example 74 wraps 57 and others; 83 writes the result. 144 takes either 238 or 239. One source can serve many tests; a refusal test may correctly never invoke its tool.

I compiled `tests/common/u41_inventory.rs` by path in a scratch `rustc --edition 2024` caller. I called `scan_sources` and `legacy_tool_call_sites` with the absolute `karpal-verify` directory. The actual *tables* are in `tests/fixture_discipline.rs:44,972,1060`. I compared the sorted `(file,line,scope)` triples, including multiplicities, against the first and third tables. **235 = 229 interim + 6 named**, 235 distinct file/line pairs, 154 distinct file/scope pairs, 22 files. The **21** legacy calls are a second index, not another 21 bodies. The scanner walks `src` and `tests` with exclusions at `u41_inventory.rs:1569–1582`; its vocabulary filter at 1036 is not a completeness argument.

I took the two tables **in declaration order**, numbered from 1, not scanner sort order. I inspected the literal starting on each line, through the closing quote including escaped line continuations and raw strings. I traced the helpers, `-c` positions, shebang writes, positional arguments, interpolated fields and their callers separately. Recheck with `rg -n '(/bin/sh|"-c"|#!|\{(script|body|lean_body|suffix|proc_stat|legacy_pattern)\}|\$\$|PROC_STAT_TEMPLATE)' karpal-verify/{src,tests} -g '*.rs'`; separate the generator, scanner samples, dry plans, data, comments and controls. In particular `runner_policy:361` uses `DryRunner`, not shell execution. I found **four additional command fragments**: 236–239. Thus **239 command/body sites = 233 interim + 6 named** in the same 22 files. Of these, 26 are under `src`, 213 under `tests`. Also track **five expression-only literals** 240–244, for **244 source contributions** in 23 files if counting expansions as well. They are parts of two exemptions, not five more programs. This is a reviewed lower bound, not a claim that token search proves absence.

### Index of names

Each number below names `karpal-verify/<file>.rs:<line>` at this revision. Read each comma list left to right, one line per number. This also names all overlaps in the capability sets below without relying on possibly repeated function names.

```text
1       src/amari                  587
2-6     src/report                 3691,3377,3386,3394,3398
7-20    src/runner                 5604,5393,5424,5050,5075,5103,5203,5645,5695,5507,5262,5546,4535,4954
21-26   src/session                784,789,794,567,572,551
27-35   tests/artifact_identity    275,276,278,279,280,360,361,362,89
36-39   tests/backend_serialization 72,77,82,54
40-48   tests/deadlines            87,567,607,549,364,399,132,188,272
49-56   tests/diagnostic_source    94,100,105,137,245,250,258,56
57-83   tests/execution_receipt    1367,2125,1046,1058,1067,1185,1295,787,840,873,367,391,2570,2572,2611,2638,2665,49,2063,1580,1756,258,315,756,1502,1336,38
84-96   tests/identity_binding     1539,1709,815,812,810,14,684,718,587,614,1315,1592,771
97-118  tests/invocation_authority 258,2266,1599,1821,1959,2277,2345,2434,2493,2538,576,921,926,439,535,1235,1545,2046,2069,2176,2106,149
119-121 tests/json_transcript_policy 80,82,42
122-127 tests/json_validity        176,186,275,280,285,56
128-139 tests/plan_binding         805,861,548,608,745,511,153,150,148,14,638,109
140-145 tests/report_attribution   133,140,145,1522,835,89
146-155 tests/report_consumption   3368,451,138,143,148,938,943,124,2088,108
156-167 tests/report_summaries     537,409,406,404,860,887,925,190,191,192,965,366
168-185 tests/runner_policy        127,644,154,182,322,308,506,279,13,196,245,258,226,535,559,579,602,106
186-191 tests/snapshots            627,607,347,252,654,183
192-216 tests/transcript_authority 686,518,522,642,661,473,496,737,762,1197,187,388,209,221,234,247,14,146,1372,170,82,39,563,55,97
217-229 tests/transcript_grammar   2044,2049,2096,2101,648,1838,1861,1885,1909,1914,1948,1950,2014
230     tests/snapshots            475
231-232 tests/identity_binding     1343,1430
233-234 tests/invocation_authority 298,2579
235     tests/common/fixture       467
236-237 tests/deadlines            120,209
238-239 tests/report_attribution   823,824
240     tests/snapshots            421
241     tests/identity_binding     117
242     tests/invocation_authority 113
243     tests/snapshots            146
244     tests/text_injection       68
```

230 is `completion_observed_after_the_deadline_is_a_failure` (procfs expression 240). 231 is `the_runner_executes_a_snapshot_of_the_hashed_bytes`; 232 `the_version_probe_cannot_change_the_executed_bytes`; 233 `lake_env_probes_outside_the_check_tree_and_executes_bound_bytes`; 234 `isolated_child_driver` (peer case); 235 `verify_preexisting_sentinel_survives` (four `$$` patterns 241–244). 236 is the `kill -0` in `a_hanging_process_is_killed_at_the_deadline`; 237 the `true` in `the_version_probe_waits_out_a_busy_executable`. 238–239 are `exit 1` and a padded write then exit in `receipt_statement_and_transcript_precedence_is_preserved`.

### Capability matrix

Count a row once per set, not once per command. Ranges are inclusive. For each list, split on commas, expand `a-b` to `a..=b`, take the set size. Complements are in 1–239. This is a sparse matrix: take **all** rows containing a number. Do not charge a body for its wrapper's version branch or the harness's installation write a second time. Letters here are inventory labels only.

|Capability and counting rule|Count|Source names by index|
|---|---:|---|
|G: generic wrapping or installation of supplied shell source|24|3,20,26,35,39,48,56,74,83,89,96,118,121,127,137,139,145,153,155,167,176,191,208,229|
|H: commands the harness launches itself, not through the runner|4|91,235,236,237|
|T: stand-in bodies, including guard-only programs and fragments|211|complement of G and H; 23 under `src`, 188 under `tests`|
|Install executable bytes directly (including creation for busy-file test)|29|G except 74, plus 1,2,19,46,47,169; 74 composes only|
|V: literal has an explicit version branch|59|1-2,4-9,12-15,17-19,26,35,39,41-45,56,74,95-97,99,102-108,111-112,114-117,121,127,138-139,145,153,155,167,169,189-190,229-234|
|R: read positional bytes, `cat` or fixed search of `$1`, `$2` or `$3`|93|1-2,4-6,19,21-25,27-29,32-34,36-38,49-55,57-58,62-64,67-70,73,75-82,86-88,95,102,104,119-120,122-126,129,134-136,140-144,146-152,154,157-159,161-163,165-166,169,190,217-220,231-234|
|Check positional existence without reading that operand's bytes|3|103,112,189 (189 also reads peer metadata)|
|F: read other file bytes, including side payload, peer, staged or path records; not procfs|17|5,52,55,119,120,123,141,144,146,154,189,220,227,228,232,233,234|
|W: create directories, markers or records, copy, overwrite or append at runtime; not stream output or `/dev/null`|39|7,13-16,40,65,71,84,91,94,97-103,105-107,110-113,116,130-133,138,186,189,230-235|
|Check or use the actual working directory, beyond deriving tool location|8|46,65,99,103,112,146,233,234|
|Branch on main argv shape or kind (not just version)|4|57,62,99,169|
|Match contents to choose an answer|4|95,163,165,232|
|D: finite sleep, including loop bodies and holds|10|40,42-45,105-106,189,230,234|
|Bounded peer polls / unbounded watcher|2 / 1|189 (2,000),234 (two limits of 4,000); 230 polls procfs without a bound|
|Background descendant / actual suspension and resume|2 / 1|45,230 / 230 only|
|PID-preserving replacement / explicit host spawn and wait / liveness query|2 / 1 / 1|91,235 / 237 (`pre_exec`, pipe byte, 300 ms spin, ignored wait result at `deadlines:245`) / 236|
|Shell utility required by today's implementation (`cat`, `grep`, `sleep`, `ls`, `wc`, `cp`, `mkdir`, `basename`, `sed`, `touch`)|133|union R, W, F, D; count includes 91 and 235; 131 in T|
|Capture utility output into shell state / inspect search status separately|3 / 4|103,189,234 / 95,163,165,232|
|Shell pipelines present / pipeline status semantics themselves under test|2 / 0|103,234 (`printf` to `wc`); both want counts, not pipelines|
|Harness captures command status and both streams / status alone|2 / 2|91,235 (`output`) / 236 (`status`),237 (`wait` required)|
|Intended exit 1 on a semantic branch, not a broken-fixture guard|12|46,59,66,72,95,115,161,163,166,185,207,238|
|Main transcript explicitly on stderr (possibly also stdout)|5|119,199,213,226,228|
|Explicit padded transcript / binary BOM via octal escapes|2 / 2|143,239 / 182,221|
|Stable shell path and script-as-first-argument explicitly asserted / shell-specific failure semantics required|1 / 0|203 (`fixtures_are_written_once_and_spawn_through_a_stable_interpreter`) / none|

T requires control of output bytes and exit status, including silence or no execution. The runner, not an extra shell command, captures those streams (`src/runner.rs:2028–2040,2144–2145`); probe stderr goes to null (4233–4239). V is 14 G and 45 T. It is **not** the number of probes. 46 and 47 answer without a flag test; 114 returns an empty version and 115 tests fallback. `R ∩ W` is 102,231–234. 99 logs argv and cwd; 102 records the snapshot path and bytes; 103 inspects the probe directory and its parent; 189 records argv and checks both snapshots live; 230–235 each combine several operations. 240 supplies `/proc/$main/stat`; 241–244 supply PID prefix/suffix expansions. No separate shell `wait` token is needed. Do not count a refusal marker that must stay absent as a fired write.

Outside this raw count are the already generated large-stream cases (`deadlines:438,495`, `execution_receipt:916,981,2527`), two builder functions, and the one committed parser (`text_injection:199–209`, `tests/fixtures/python/smt_parser.py`). They still need conversion and controls. Rust-only setup such as the FIFO at `snapshots:529`, isolated self-run at `invocation_authority:2245`, and writes of `lean-output` is real migration work, not another shell literal. External provider smoke tests, ordinary Rust compilation tests, and the discipline's own adversarial samples are not dummy tool bodies.

## 2. Compare the designs

**A** retains the dispatcher and repairs it. That means separate operation hooks below each emitter, scoped input descriptors, binary evidence, an operand grammar per utility, safe at-use file access, a content-bound launcher, and replacement of Python under rule 11. `wc -l tests/common/sh/*.rs` in the crate gives 4,313 lines including 202 of doubles, before the scanner, registry and controls. It is not enough to add `set -e`.

**B** puts setup, supervision and assertions in Rust. The tool still has to run as a process. Use a fixed **native** Rust implementation per behaviour, selected by a closed data tag, not a mini instruction list. A native program is not another interpreter. Do not move reads out of the process whose actual argv, cwd, input or timing is at issue. Use a fixed shell bridge only when the test needs the system interpreter. Keep the named exceptions isolated pending the decisions below.

### Fifth round, finding by finding

S and Q are the numbered spec and quality reports in `~/.local/state/karpal-audit/reviews/u41-design5-{spec,quality}.md`. R = removed by construction, D = reduced but still needs controls, U = unchanged obligation, not a claim the bug is fixed. Compare mechanisms after the proposed repairs, not green test totals. Shared driver and review work is charged to both. R is limited to the replacement path, never a waiver for a raw exception.

|Finding|A|B|
|---|---|---|
|S1 Q2 replacing the statement, irrelevant faults, lost retry|D: instrument each primitive without replacing surrounding shell.|D: one Rust I/O boundary preserves caller and retry; still prove placement, applicability and child delivery.|
|S2 Q3 duplicate identities, rejected constructions published|D: namespace every render and publish after validation.|D for local keys only. Cross-process identity remains unresolved until A6.4i passes.|
|S3 Q1 full selection mixes sites and pairs|U: independent selection and coverage required.|U: same; fewer kinds do not validate totals.|
|S4 Q4 forged provenance, rows, delivery, exit and timeout|U: rebuild and reconcile with real subprocess observations.|U: identical trust problem.|
|S5 Q5 overbroad undetected list|R: delete list, constrain offered faults.|R: no such consumer state; no fault for tolerated formatting.|
|S6 Q6 missing binaries, baselines, Python, raw cases|U: inventory and adapters still required.|D: one native path also for parser, but unit, feature, child and raw coverage still required.|
|S7 Q8 static/runtime/record path escapes|D: every generated use needs a check; shell path races remain.|D: one typed resolver for all endpoints; staged authority and races remain.|
|S8 Q8 grep options, ambient ls|D: closed grammar and explicit directories for each utility.|R: no utility argument builder, use byte search and directory API.|
|S9 Q7 substitution changes data|D: one-pass quoting across all forms.|R: fixed bridge contains no substituted fields.|
|S10 Q9 mutable launcher, interpreter, signal target|D: verify program and interpreter chain; restrict signals.|D: no env interpreter, no group or arbitrary PID API; verify native bytes, configuration and exec boundary. 230 conflicts.|
|S11 Q10 nested reads, shared stdin, character counts|D: separate descriptors and counters, force byte locale.|R: independent Rust byte buffers, no shell line loops or shared counters; still check read errors and length.|
|S12 Q12 shell counts, stale attempts, colliding argv, bad PID|D: new framing, move oracles, replace Python.|D: framing removes collisions and byte-count predicates disappear; expected invocation, retained version and PID still need independent oracles.|
|S13 Q11 hidden cleanup, recapture, padded numbers|D: check every helper and whitespace case.|R: no count scratch files, recapture or numeric utility output. Ordinary cleanup still fallible.|
|S14 Q14 scanner misses sinks, exposed writer|U: still policing text and writer escape hatches.|D: remove writer API, restrict process creation, check sinks, not vocabulary; Rust bypass remains possible.|
|S15 Q13 non-exhaustive registry, unrelated mutations|D: exhaustive samples for all six axes plus operand execution.|D: smaller exhaustive effect/template matches; still need causal, same-root tests.|
|S16 Q15 source RED vs behaviour|U: historical evidence does not improve.|U: replay old behaviours, label structural checks separately.|
|S16 Q16 retries, negative oracle, portability, mismatched pairs|D: gate tools and run matched executions on both shells.|D: no Python or full device needed for stream controls; timing and real retries remain.|
|S17 Q17 Python path and multiline diagnostics|D: replace Python; equivalent shell parser still needs path and encoding discipline.|D: Python gone; native inputs and diagnostics still need checks.|
|S18 Q18 duplicate logic, dead helpers, oversized controls|D: split and deduplicate, keep renderer surface.|D: retire renderer and registry; keep driver, tests and inventory separate.|
|S18 Q19 page overclaims|U: check claims against replay.|U: document actual boundary, not intentions.|

I checked the mechanisms at `tests/common/sh/language.rs:1077–1109` (unused statement, substitute output), `mod.rs:400–406` (chained replacement), `control.rs:125–140` (shared byte counter), `predicates.rs:84–104` (count helper), `emitters.rs:239–256` (newline argv), `lifecycle.rs:246–259` (path lookup), `python.rs:204–226` (raw diagnostic), and `tests/common/u41_registry.rs:217–227` (stringified patterns). These are source checks, not execution evidence.

I checked the old RED log at `u41-a5-implementer-logs/red-a4.log:480` (0/31), and the test source, e.g. `red-a5_red.rs:252–295,469–493`. The reports distinguish seven executions from six render/construction checks and eighteen structural checks. The `FINDINGS.md` GREEN names even combine cases. Do not count those 31 failures as 31 behaviours reproduced. The review replay files refer to lost scratch trees; the observed failures here are attributed to the reports, not to a fresh replay.

### Cost and limits

A disjoint work estimate, in **source touches**, not elapsed days or runtime jobs:

|Partition|Count|A repaired|B|
|---|---:|---|---|
|G|24|replace raw helpers with statement builders|remove wrappers; one typed installer plus redirects of callers|
|T minus utility set|80|emit/exit/version and quoting; includes cwd, busy, fallback, stable-interpreter cases|75 straightforward reply fragments; special handling 46,47,114,115,203|
|T with utility, excluding special set below|108|compose checked reads, writes, payloads and predicates|typed input/output or marker data; Rust validation and exact side records|
|Special T with utility|23|add missing bounded peer, directory and match semantics or bespoke checks|dedicated in-process observations, timing, peer synchronization and raw adapters|
|H|4|launcher, query and holder; new constraints beyond A5|native supervision; one raw launcher|

Special T = 40,42-45,65,95,97,99,102,103,105,106,112,146,163,165,189,230-234. Check: 80 + 108 + 23 = 211; 108 = 131 − 23. Both pay for the five expression inputs, five generated cases, parser, fresh evidence at callers, the driver, and the raw decisions. A pays less for retaining working builders. B adds native packaging for both unit and integration tests, byte framing, explicit expected reads, child launch/cleanup and error propagation. A one-line `printf` or `cat` can become a typed reply, an input contract, an installation and an exact expected invocation. B does **not** turn 235 shell programs into four parent method calls.

B with just shell reply templates and parent Rust **cannot** implement 45's inherited pipes, 99/102/103/112/146's live argv, staged tree or cwd observations, 189's simultaneous snapshot checks, 231–234's live mutations and peer reads, or the `text_injection` parser faithfully. A native child can. `smt_parser.py:38–end` handles quoting, comments, lists, Boolean evaluation (including unsupported operands), refusal 3 and model output; a fixed transcript selected by the parent is not a substitute. 203 cannot simply use a native executable as `plan.executable`. 237 needs the real pre-exec descriptor window, not an ordinary sleep. Neither candidate can preserve 230 literally **and** meet rules 6 and 7. Neither can leave all six opaque and meet rules 1 and 2 for their internal operations. Do not certify either contradiction away.

## 3. Recommendation

Choose **B with native stand-ins**. It eliminates the shell data language, shared read state and predicate scratch machinery. It keeps 211 tool-side contributions on the correct side of the process boundary. It makes failure of the actual operation observable with ordinary byte-stream controls. The deciding risk is building a second language in the stand-in. Reject that design if the closed cases below need arbitrary sequencing, commands, programs or substitutions. Revisit before migration if native helper installation cannot work for both library and integration tests without shipping it, if runner-owned paths cannot be authorized without weakening the tests, or if the exemption conflict cannot be resolved. No third language is proposed.

## 4. Plan contract

### Unit / Depends on / Followed by

Only **A6.1** is commissioned by this contract. Each later step needs its own literal contract and independent review. Do not infer permission to change production, migrate a fixture, or run the sweep.

|Unit|Depends on|Deliverable and independent check|
|---|---|---|
|A6.1|b2060ec|byte evidence, stream effects, identity and fault kernel below; no child process|
|A6.2|1|owned path and file handle, bound registration and single-line diagnostics; two-root and same-root alias swaps at use, including record paths|
|A6.3|1,2|bounded process handle, digest checks, environment and reaping; early exit, two full pipes, timeout and cleanup controls|
|A6.3f|3 and separate authority review|FIFO negative control only; execute the positive, refusal and cleanup cases in rule 6|
|A6.3b|3 and separate authority review|busy-executable negative control only; execute the window, refusal and cleanup cases in rule 6|
|A6.4|3,3f,3b|native helper feasibility: fixed reply in library and integration tests, direct and via bridge, both shells; reject substituted bytes. Prove supervision and reaping of a real inherited-pipe descendant, not just the direct child (gate below)|
|A6.4i|4|child identity feasibility gate below; no journal or family work before it passes|
|A6.5a|4i|attempt journal only: concurrent allocation, exact fresh start/finish, lost or stale record rejection, first and every retry|
|A6.5b|5a|input grants and Reply/Match/Observe families; actual positional bytes, probe/check negative oracle and both bridge profiles|
|A6.6a|5b|Delay and PipeHolder; preserve deadline and capture observations, verify cancellation and inherited-pipe cleanup|
|A6.6b|6a|peer supervision separately: overlapping live roots, reversed schedules, one peer fails, both paths bounded and reaped|
|A6.6c|5b|CommentAware parser parity separately: positive and refusal corpus, exact model and status, unsupported operands, no Python|
|A6.7|6b,6c and decisions below|six raw adapters or approved replacements; independent controls at each operation, no unsafe suspension trial|
|A6.8a|4i,5a|verifier reconciliation in isolation: known-good rows, one mutation per S3–6/Q1,4–6 contradiction, reject before counting|
|A6.8b|7|source coverage and enforcement separately: inventory, sink restrictions, omitted library/feature, interpolation and same-line controls|
|A6.8c|8a,8b|Rust acceptance producer and end-to-end sampled reconciliation, including library, feature and isolated-child lanes|
|A6.9|8c and two clean design reviews|governing Stage B probe migration then Stage C remainder in file batches; retire A5 only after last caller; repeat matrix and samples per batch|
|A6.10|9|Stage D full sweep, matched mutants, evidence and updated page; two independent zero-P1/zero-P2 reviews before R9|

Each row is a separate checkpoint. A failed gate stops its dependents. Approve the trust boundary before A6.2. The following feasibility tests use minimal test helpers, not migrated fixtures.

**A6.4 lifecycle gate.** Reproduce 45: the main child exits while its descendant still holds inherited pipes. Observe main status and continued lack of EOF separately. Show the runner's output-collection deadline still applies. Identify the actual owner that can wait for the descendant; require a checked wait result for each child it owns, final pipe closure and a bounded supervisor exit. Execute normal completion, descendant error and early parent cancellation separately. On cancellation prove termination and reaping even after the immediate parent has exited. A missing PID, a marker, EOF alone or a detached sleeper is not a wait result. Do not assume a grandparent can `wait` for an orphan. If this cannot be demonstrated on a required platform without changing the observation, stop.

**A6.4i identity gate (S2/Q3).** Exercise 234's real shape without editing it: two concurrent calls with clones of the same bound Lake plan, same executable, same probe argv, fresh empty probe directories. Before fan-out assign two logical owners A and B. Demonstrate a channel by which each actual producer learns its own stable role **before** assigning a site or accepting a fault. Correlate that role independently to the originating call and its main child. A role in the parent's memory, an arrival counter, a random directory or a PID is not a handoff. Do not distinguish the clones by changing executable, plan, argv or ambient environment, writing into the empty probe, or serializing the runs.

Require overlapping runs A-first and B-first, with an observed reversal at child entry, and fresh replays with one optional branch skipped on each side in turn. Compare exact emitted keys by role and operation: disjoint across owners, stable for every surviving operation, no event for a skipped operation. Target each role's probe and main operation separately with the same plan bytes across schedules. Require exactly the selected owner and operation to report delivery and its caller to observe the failure; the other must not receive it. A skipped target yields no delivery and is rejected as a miss, never reassigned. Swap or omit the handoff in matched negative controls and require a specific identity rejection before work. If no independent channel and causal controls can be shown, **S2/Q3 stays unresolved**. Stop before A6.5a; do not infer ownership from a later journal.

**Round-2 contract review on this gate (2026-12-27).** The production runner passes no role-specific channel today (`src/runner.rs:887–894,1787–1803,1859–1924,2028–2035,4233–4239`): the clones share executable, arguments, environment and normally inherited stdin; directory names carry process identity, time and allocation order, not the originating role; probe and check directories are allocated independently. A Linux-only candidate was demonstrated in isolation only (`evidence-r2/fd.sh`): two owners with independently scoped descriptor tables inherited distinct read-only role inputs through stdin, with identical executable and phase arguments, and both probe and main children recovered the correct role. That is not a production-runner demonstration, not portable, and not proof against swapped handoffs. This gate therefore requires, before any approach is accepted: the channel demonstrated through the production runner's own spawn path on each required platform; independent binding of each role to its originating call and main child; and matched negative controls in which the channel is swapped and in which it is omitted, each rejected before work. **A first-arrival fallback is rejected**: delivering to whichever clone arrives first makes a stable per-owner operation schedule-selected, lets a skipped intended owner be silently replaced by its peer, lets two producers claim one key, and a failure for either recipient does not show that every intended operation was targeted. A collective-role coverage model would be a formally different contract for identity and acceptance, needing its own authorization and review; it is not part of this one.

### Architecture constraints for the ladder

These replace D1 and the shell-specific mechanics, not their safety goals. They are design requirements for future contracts, not APIs to implement in 1.

1. **Identity (rules 1–2, D14).** A lane is one ordered producer within one binary, exact test and feature profile. The harness allocates disjoint construction lanes before fan-out; child roles get their own lanes. Never use schedule order, PID, random temp path, display label or source line as the stable key. A site is one bound operation. An event is one invocation at that site. Repeated attempts reuse the site, never the event identity. Only its producer issues the site bytes and applicability. The consumer copies them. Reject duplicate ownership; don't deduplicate collisions. For dynamic branches bind the operation at construction in a stable role, not by arrival order across threads. Use distinct sublanes for alternative paths and independently scheduled work. The local slot counter in 1 is valid only within a fixed straight-line sequence. If two same-kind calls can trade places or one can be skipped, separate them before admission; run the reversed/skipped and invalid-handoff controls in A6.4i. Exercise contingencies in named controls. Do not invent fired events for rejected plans, unreachable main branches, or markers required absent.
2. **Effects (2,4,10).** All fixture work goes through the handle and one dispatch function, including stand-in work. Typed methods return `Result`; callers propagate with `?` or explicit test failure. Rust alone lets a caller discard a `Result`. Latch actual operation errors independently of the delivery audit, and make the enclosing test check completion. Ensure stand-in operational failure is distinguishable from any intended status, even 1, 2 or 3: preserve 97 as reserved, require exact start/finish or specified cancellation, and check persistent failures after retries. A driver log is never an input to a test's verdict. Inject by making the real primitive return an error before work or after its real bytes, not by replacing the caller, calling its fail handler or changing expected bytes. A first fault is spent only on its operation. Keep the same implementation on retry. Do not fault the test's assertions or the transport that reports a fault. Audit transport failure is infrastructure failure.
3. **Acceptance (3–4).** Build an explicit, reviewed test/feature manifest including library tests (`src/amari` under `amari`), isolated children attributed to their parent case, six named cases and the parser. Keep smoke tests out. Run each eligible exact test alone in a fresh root. Require positive evidence it ran once and passed; an ignored, filtered, skipped or failed baseline is not a pass. Stop before injection on any bad baseline. Require source-to-case coverage including setup-only refusal cases and positive twins for dormant branches. Distinguish coverage obligations from emitted sites. Compare against an independently pinned inventory, build/profile, binary digests and source snapshot; a run directory cannot attest to its own revision or cleanliness.

   Canonically frame typed rows (use `F` below). Bind schema, trusted snapshot including dirty state, profile, binaries, mode, selection rule, successful baseline rows, emitted tables, planned pairs, deliveries and results in a SHA-256 digest, with domain tags, counts, sorted full keys, and no duplicate keys. Pin the digest outside the mutable run directory. Recompute it and selection from independent inputs, not submitted totals. Full = union over sites of their applicable plans. Sample = explicit deterministic subset of that same sorted set; never promote a sample. Require exact key equality, strict types and one result per selected pair; match delivered invocation records in both directions. No unknown, missing, duplicated, wholly unfired or delivered-green pair passes. Derive counts from rows, separate site and pair counts. A normal failed test requires the runner's actual failing status **and** a completed, matching test failure observation; no signal, timeout, spawn error, missing trace, panic of the driver, or inconsistent status counts as detection. Distinguish an expected production deadline result from the outer watchdog expiring. A missing row is not a zero. Replay the S3–6/Q1,4–6 mutations individually, including 23 sites vs 138 pairs, deleted delivery and relabelled mode.
4. **Fault kinds (2,4).** No undetected list. No whitespace-only probe perturbation: `runner.rs:4277–4282` trims successful output. No post-kill exit change on a hold or post-deadline status change on 230: production does not retain that status. No discarded probe stderr perturbation (4238). No fake successful no-match without a read: remove the utility; require actual bytes before matching (D6). No shell-option, builtin, `wc` padding, locale or interpreter failures where those mechanisms are gone. No intended-status fault on a stream, no read fault on a write or delay, no after-output fault on an operation lacking an output boundary. A stream flush is such a boundary even when its payload is empty. For later process effects offer before-start failure, after-output failure where bytes are produced, and operational failure coinciding with intended nonzero status where applicable. Require an independent missing/failed completion oracle. Keep D8 first/every controls. Keep U39's capture race and timing limits explicit; they are not proof that a delivered fault may pass.
5. **Evidence (5,8–10; D3, D5–9, D11, D13).** Read whole byte buffers and compare with independently predicted bytes. Frame argv including count, cwd, identity, invocation, attempt ordinal, role, version, status, stream and file fields separately. Use raw OS bytes on Unix. Allocate attempt identities exclusively before output; compare the exact fresh sequence and expected retained version, and require no failure record, including historical failures in this run. No substring, `lines()`, trim, or self-derived expected body. Validate the whole PID as one positive bounded decimal record with at most one optional final LF, then bind it to the owned process; no empty record, zero or group. Check absolute existing snapshot and unequal bytes for mutation. Use separate probe/check records and flip only the probe in a rejecting twin. Test doubles belong only in controls. Structural scans, compilation and existence checks are not behavioural RED. Keep the same inputs, identity and fixture for both halves, reset only evidence, and record exact failure cause. No `/dev/full` or Python prerequisite for ordinary tests.
6. **Authority (6–9, D15–17).** A path is a private typed capability, not a string option. Require absolute, component-checked paths under the specific live owned root. Reject traversal, repeated separators, symlink ancestry, wrong root identity and links to protected files. Ordinary file and launch grants always reject non-regular file targets, writable program aliases, and any aliasing between an evidence record, an ordinary write and a program: no ordinary payload write may target an evidence record, and no evidence record may double as a program. **Exactly two separately reviewed negative-control capabilities are exceptions within rule 6:** `FifoRefusal` permits one owned FIFO, and `BusyProbe` permits one retained installation descriptor and its fork copy. Neither is an ordinary grant or convertible to one. Neither waives root, identity, digest, substitution, bounded cleanup or fault checks. Validate existing ancestors and the leaf at use, including derived names and missing-leaf creation. Bind open handles relative to verified directories, check identity, and fail closed if the platform cannot supply the promised protection. `canonicalize` then open is not a race guarantee. Do not silently assume Linux `/proc` on other Unix systems. Preserve the existing no-cleanup safety projections in `common/fixture.rs`. No string with hidden filename semantics, implicit cwd, raw program/argv, or `-c` API. Validate observed cwd against its grant; resolve allowed relative Lake roles to absolute paths before use. For staging, run in an isolated test subprocess with `TMPDIR` under the claimed root, keeping probe directories empty. Grant only the expected staged role and directory, not any absolute sibling, all of temporary storage or a filename prefix. Prove the relationship before access. Cases where this is not demonstrable block migration.

   Register digest of every fixture-launched program, including resolved system shell and test binary, and immutable behaviour/configuration bytes. Verify again at launch; prevent substitutions and all writable aliases except the exact `BusyProbe` retention below. System binaries are trusted, explicit read-only launch capabilities, not ordinary fixture path operands. Use an owned copy for self-exec where required. Never widen a file grant to their directories. Production launches remain production's responsibility: guard handoff and check actual child identity, don't claim a test wrapper intercepts `runner.rs:2028,4233`. Only terminate or kill a still-owned child, always bound and reap it. A liveness observation is not permission to signal a number read from a file. No blanket signal API. `Command::env_clear` then explicit settings on harness launches; no process-global environment mutation, including the old `snapshots:91–105` pattern. Use isolated child tests for inherited settings. Stand-ins consume only registered parameters, not ambient variables. Encode each diagnostic as one ASCII line with arbitrary data hex-encoded, including CR/LF, and one terminal LF.
   **Rule 6 exceptions — negative controls only.** Each capability is private, single-use, scoped to its named test and matched controls, and unavailable to ordinary callers and stand-ins. It owns its resources until checked teardown on success, error, cancellation or panic. Run in an isolated, externally bounded test process with a cleanup supervisor. No unbounded join, silent drop of errors, or unlink by unverified path. Cleanup failure fails the gate. Review the platform operations and execute the following controls before admission. An unsupported facility blocks that platform's proof; a skip is not success.

   - `FifoRefusal` (A6.3f, `snapshots::a_fifo_input_is_refused_without_waiting`): exclusively create one `input.fifo` in a newly claimed root. Bind its FIFO type, node identity and parent. Give the runner only the absolute input name for this refusal case. Give one owned delayed writer permission to open that same FIFO read/write after 300 ms, write exactly `b"true"`, then close. No reader operation, arbitrary path, second writer, or other special node. Recheck identity at open and removal. Bound the opener and worker; join before removing the verified FIFO and releasing the root. On an early failure cancel or finish the worker under the same bound, close handles, and leave any substituted entry untouched.

     Execute the original 20 ms runner deadline case. Require failure in under 100 ms **before** the writer runs, no exit code or digest, empty stdout and exactly `input is not a regular file: <absolute path>`. Independently require successful delayed open, four-byte write and join. Pair with a real regular-input acceptance control; verify an ordinary grant rejects the FIFO. Separately swap the leaf for a different FIFO, a regular file and a symlink before open; require refusal without touching the replacement. Inject writer failure after runner refusal: the test must fail despite the expected runner result. Verify cleanup and no live worker on each path.

   - `BusyProbe` (A6.3b, `deadlines::the_version_probe_waits_out_a_busy_executable`, 47/237): exclusively install one registered `tool` in a fresh owned root. Finish writing and bind its bytes, mode and identity before fork. Retain just the original writable installation descriptor, with close-on-exec, **without permission for further writes**. Permit only the fixed holder's inherited copy across fork. Isolate from unrelated spawns. The holder signals exactly `[1]` after fork and delays exec for 300 ms; after that signal close the parent's copy before invoking the runner. The holder's copy lasts only until exec or earlier exit. No reopening, additional duplication, user callback or writable access to any other program. Use a separately reviewed async-signal-safe pre-exec path, not the allocating stream kernel inside the fork gap. Prepare the operation and fault selection before fork, perform the selected primitive at its boundary, and reconcile the checked result outside the gap. Close pipe ends, join the spawn thread, require the holder's actual wait status, recheck bytes and identity, then clean the owned root. Bound every stage and reap on errors too; never discard `wait` as at `deadlines.rs:245`.

     Execute the real busy window and a matched released-descriptor control. Demonstrate `ExecutableFileBusy` during the hold and successful launch after release in a dedicated matched launch replay; do not infer the busy condition from elapsed time alone. That replay establishes the mechanism, not that the timed production invocation met the busy window: the parent may be descheduled after the fork signal. Before claiming that the production retry was exercised in the timed run, require either a matched control with that retry disabled which fails, or an independent observation of both production probe attempts (retained attempt records); without one of them, report the run as exercising the mechanism only. In the original timed run require the exact fork signal, successful holder exit, `300 ms <= elapsed < 5 s`, retained `Some("v1")`, main exit 0, stdout `b"v1\n"`, empty stderr and the existing `ExecutionStatus::Failure` for this non-SMT answer. Check that normal launch grants refuse a writable alias. Separately reject a second alias, digest change and wrong identity. Inject handshake and holder failures independently and require bounded failure and teardown, not a versionless pass.

7. **Closed family (8,11,12, D18).** Native fixed behaviours, not scripts selected by filename or text. `Reply` (closed version pair including empty, fallback and no branch, fixed exit and exact stdout/stderr or bounded padding/zeros, optional typed positional drain or fixed payload); `Match` (the four fixed input tests above); `Observe` (closed marker, cwd sentinel, argv/cwd, snapshot copy, empty probe and staged Lake cases); `Delay` (probe or main, PID witness, before/after stream); `PipeHolder` (one supervised inherited-pipe descendant); `Peer` (two labelled simultaneous snapshots); `CommentAware` (native parity port of the committed parser). Busy-descriptor holder and PID-preserving self-run are harness operations, not user-selectable tool programs. No parser for instructions; no arbitrary predicate, target, process name, file option, regex or nested list. A new case needs a reviewed enum variant, exhaustive dispatch and executed controls per operand, including both sides of each redirection. Verify hostile input including `@CR@`, `@EVIDENCE@`, apostrophes, blanks, metacharacters, multibyte bytes, CR/LF and any allowed NUL. Source enforcement must restrict execution and installation sinks and their callers, not match command words. Replace duplicated totals with one inventory. D10 numeric shell helpers, D11 interpreter code exclusions, D18 generated-variable, terminality and shell-syntax properties disappear with their mechanisms. Retain D12 gates and portability, D13 causal controls and D14 fault evidence. Replace retired-rule mutants with the corresponding actual failure at the new boundary, never a source-text proxy.

   For 203 and the same `plan_on` shape the proposed **only new shell text** is exactly the following, ending in LF. No template replacement. `$0` is the verified absolute script supplied as the first argument to `/bin/sh`; a fixed sibling executable gets that selector and the original arguments separately. No eval or path join from caller data. Validate the pair before handing it over. A failed `exec` can bypass the child entirely; missing fresh start and completion must fail the test, regardless of shell status.

```sh
#!/bin/sh
exec "${0%/*}/u41-tool" "$0" "$@"
```

   **Bridge version oracle (A6.4 and A6.5b).** `plan_on` (`tests/common/sh/mod.rs:753–765`) names `/bin/sh` as the executable and puts the script in the **main** argument vector. `runner.rs:2006–2011,4224–4239,4277–4282` probes the executable alone with `--version`, then `-version` only if needed. Neither probe executes the script. For every executed bridge main require exactly one fresh main record per invocation and **zero stand-in probe attempts**. No stand-in probe site, pair or delivery belongs to this shape. Test D8 retries on direct stand-ins separately.

   - Bash-as-sh on this host: require `Some("GNU bash, version 5.3.9(1)-release (x86_64-pc-linux-gnu)")`, the exact first line. Both flags independently exited 0 with this line; the runner stops after `--version`. For another approved Bash build pin its exact expected first line independently before the run, never from the observed result.
   - dash 0.5.13.4: both flags independently exited 2 with empty stdout; require both attempts by the shell probe path and retained `None`, not a missing tool attempt. Use the registered shell for the corresponding compatibility run. Preserve 203's `/bin/sh` assertion on the real host. Verify the active CI shell separately; an unknown profile cannot silently inherit either expectation.

   The six raw cases remain named, not another constructor or a public writer. Their existing text is at 230–235 with 240–244; **do not render or modify them in A6.1**. No claim they meet these rules today. 231–235 require specific adapters at the actual operations, not a fault at a nearby wrapper. Prefer approval to move their logic into five fixed native cases (snapshot overwrite, probe copy, staged mutation, peer staging, legacy sentinel). Do not add them to the ordinary family without that decision. 230 stops the parent and polls `/proc` without a bound. Do not expose STOP/CONT, inject into a resume path or count a timeout as detection. Seek a separate decision on a controlled late-observation seam; existing `RunHooks` at `runner.rs:827–850` do not themselves demonstrate a hook at the `try_wait` decision around 2078. No change to production is authorized here. Until resolved, full closure is blocked.

### A6.1 Files

Create exactly these two files:

- `karpal-verify/tests/common/u41_effects.rs` — stream kernel only.
- `karpal-verify/tests/u41_effects.rs` — integration controls only. Include the former with `#[path = "common/u41_effects.rs"] mod effects;`. Do not import `mod common;`.

### A6.1 Contracts

Both files start with the two lines below. The test root then has `#![cfg(feature = "std")]` and `#![deny(unused_must_use)]`. The module is included only under that gate. No `cfg(unix)`. No edits to the old controls. This is an internal interface exposed to a sibling test, not a public library API. The following are verbatim interface declarations; semicolons on inherent methods specify signatures, not empty bodies. Implement the private fields and method bodies. No public constructors for borrowed operation handles.

```rust
// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0
```

```rust
use std::io::{ErrorKind, Read, Write};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind { Read, Write }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Fault { ReadError, WriteError, AfterOutput }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Frequency { First, Every }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Invalid { EmptyScope, Encoding, Scope, Inapplicable }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Failure { Io(ErrorKind), Length { expected: usize, actual: usize } }

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Site {
    pub key: Vec<u8>,
    pub kind: Kind,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Event {
    pub key: Vec<u8>,
    pub invocation: u64,
    pub delivered: Option<Fault>,
    pub result: Result<(), Failure>,
}
#[derive(Debug, Eq, PartialEq)]
#[must_use]
pub struct Report {
    pub sites: Vec<Site>,
    pub events: Vec<Event>,
    pub outcome: Result<(), Failure>,
}

pub fn frame(fields: &[&[u8]]) -> Vec<u8>;
pub struct Lane { /* private */ }
pub struct Reader<'a> { /* private */ }
pub struct Writer<'a> { /* private */ }

impl Site {
    pub fn faults(&self) -> &'static [Fault];
    pub fn plan(&self, fault: Fault, frequency: Frequency) -> Result<Vec<u8>, Invalid>;
}
impl Lane {
    pub fn new(scope: [&[u8]; 4], plan: Option<&[u8]>) -> Result<Self, Invalid>;
    pub fn reader(&mut self) -> Reader<'_>;
    pub fn writer(&mut self) -> Writer<'_>;
    pub fn finish(self) -> Report;
}
impl Reader<'_> {
    pub fn read(&mut self, source: &mut dyn Read, expected: usize) -> Result<Vec<u8>, Failure>;
}
impl Writer<'_> {
    pub fn write(&mut self, sink: &mut dyn Write, bytes: &[u8]) -> Result<(), Failure>;
}
```

- `U(n)` means exactly eight unsigned big-endian bytes. `F(fields)` = `U(count)` followed, in order, by `U(length) || bytes` for **each** field. `||` means concatenate. `frame` implements F without normalization. Never use string conversions. In-memory lengths must fit `u64`; checked conversion and counter overflow must stop with an explicit invariant failure, never wrap. No allocation proportional to an untrusted length.
- Scope fields in order: build/profile identifier, binary identifier, exact test name, construction lane identifier. Opaque nonempty byte strings. Scope comes from the owning test job; one `Lane` per scope per replay. A6.1 handles a **single** lane per replay; separate `new` calls simulate separate runs, not extra producers in one run. Cross-lane allocation and collision checks belong to A6.4i and A6.8a. Do not use global counters.
- A borrowed reader or writer is a single operation site, usable repeatedly. Issue its key lazily on the first `read`/`write`, not on construction. Lane-wide slot starts at 1 and advances once per used handle of either kind. `key = b"U6S1" || F(scope) || U(slot) || kind`, one ASCII byte `r` or `w`. A6.1 emission is in memory: `Report.sites` in allocation order and `Report.events` in execution order, one event per attempted call even on error. Event identity is `(key, invocation)`; invocation starts at 1 for each site. No phantom site for an unused handle. A consumer receives the exact opaque key, never computes ordinals. This unit does not serialize a run directory.
- Faults in order: read `[ReadError]`, write `[WriteError, AfterOutput]`. A write is the stream operation `write_all` **and flush**, including a zero-length payload. `AfterOutput` means failure at completion after successful flush, even for zero bytes. Plan bytes = `b"U6P1" || key || fault || frequency`; single ASCII bytes `r,w,a` in the enum order above and `1,*` for first/every. No delimiters, environment or defaults. `None` alone means baseline. `Site::plan` validates the issued key shape and kind agreement, then applicability. `Lane::new` checks empty scope first, then exact form (including magic, four nonempty fields, nonzero slot, legal tags, exact end), scope equality, applicability, in that order. Bad form or inconsistent site kind → `Encoding`; other legal scope → `Scope`; wrong fault kind → `Inapplicable`. Parse with checked slices, not unchecked arithmetic. A well-formed key for a slot or kind not reached does not fire; neither silently retarget nor turn a missed delivery into a failed test. The later driver rejects misses. Frequency is a retry policy, not a separate operation kind.
- Use **one private dispatch function** for both methods. It binds the site, counts calls, selects only the exact key and frequency and records the returned result. Put the fault at the I/O boundary: a failing `Read` or `Write` adapter returns `ErrorKind::Other` instead of forwarding the first attempted primitive. For `WriteError` on an empty payload fail the flush before touching the sink. `AfterOutput` forwards original bytes and real flush, then returns `Other` from flush. Never replace the caller or synthesize substitute output. On a natural failure before the selected boundary, including a real flush error under `AfterOutput`, propagate the real error unchanged and mark no delivery. First targets **invocation 1 only**, not the first subsequent success. Every targets every invocation. No fake success on retry. The normal code always uses `read_to_end` into a fresh byte vector, then exact length check, or `write_all` then `flush`. Never flush after failed `write_all`. An I/O error takes precedence over length. Never expose partial bytes as success. No loops over public calls to simulate a retry.
- Map ordinary and injected `io::Error` by `.kind()` to `Failure::Io`. Return the actual operation result to the caller. Log its unit projection in `Event.result` (no payload). Latch the **first actual returned error**, not presence of a plan or delivery, in `Report.outcome`. Continue to allow later calls. The stream doubles are control inputs only; do not expose arbitrary `Read`/`Write` as a future migrator path escape. No shell, stand-in, path, diagnostic text or transport is rendered in this unit. Its fault matrix has exactly three applicable kind/fault pairs, six with the two retry policies.

### A6.1 Tests

Write the controls first. Missing symbols are a compile checkpoint, not behavioural RED. Use only the above interface and observable I/O. No filesystem, environment, runtime tools, snapshots of Rust source or private-state inspection. Keep before/after logs for the same tests; temporarily disable one actual guarantee at a time in the new module to prove a behavioural failure, then restore it. Require **at least the named assertion** for each mutant below, not an exclusive set of failing tests. The middle column records failures of the r1 reference model, not a required exact r2 total. Run the full eleven controls per mutant, then replay the named test alone with `-- <full_test_name> --exact --test-threads=1` appended to the default Cargo test command before redirection, using a distinct log. Require one executed test, a failed assertion at the specified observation with the actual and expected values shown, and a passing unmutated twin. Compilation failures, a different assertion, a filter that runs nothing or a failed test name alone do not qualify. Keep each mutant compilable. Capture the focused diagnostic before restoring the guarantee.

|One mutation|r1 failing tests|Ordered witness in the named test (actual → expected)|
|---|---|---|
|Omit flush|6,7,10|6: first baseline P, flush count `0 → 1`|
|Forward empty bytes and report the original length only in the AfterOutput adapter|6,10|6: first selected P, sink `[] → P`|
|Skip length check|9|9: expected 6, `Ok(P) → Err(Length { expected: 6, actual: 5 })`|
|Reuse slot 1|2,3,5,11|2: second used writer's site `K(1,w) → K(2,w)`|
|Apply First on every invocation|5,6,8,10|5: second P result `Err(Io(Other)) → Ok(())`|
|Clear an earlier error on success|5,6,8,10|5: final outcome `Ok(()) → Err(Io(Other))`|
|Discard real flush error only when AfterOutput is selected|none|10: first selected broken flush `Err(Io(Other)) → Err(Io(BrokenPipe))`|
|Move supplied-scope validation behind plan parsing|none|4: empty scope and empty plan `.err()` gives `Some(Encoding) → Some(EmptyScope)`|

Within each test perform cases in the stated order. Assert individual observations before whole-report equality. In 2 compare the second used writer's key before checking the report or key uniqueness. In 5 compare the retry result before its bytes and the latched outcome before the report. In 6 check flush count, then sink bytes, then call result. In 9 check length result before position. In 10 check real flush result before delivery or outcome. Preserve all other assertions even when a focused witness fires earlier on a mutant.

Notation for **all** tests: scope `C = [b"p", b"bin", b"test", b"lane"]` as slices unless noted. `P = b"a\0\n\xc3\xa9"` (5 bytes). `K(n,k)` denotes the independently expected key in the format above. Construct reference bytes from literal counts, lengths and tags, **not** by invoking the producer under test. Plans for execution come from a clean replay's emitted `Site::plan`, except deliberately malformed input. Check each successful constructor/plan with `expect`, every erroneous constructor via `.err()` equality, not merely `is_err`. For every completed lane assert the **entire** `Report` by equality: exactly the used sites in order, keys and kinds; exactly the calls in order with key, per-site ordinal, delivery (`None` unless specified), and unit result; outcome first listed error or `Ok(())`. For every read assert the exact returned bytes or exact error, every write the exact result and cumulative sink bytes after each call. For paired cases run the same sequence on a fresh lane with identical scope and initial streams and no plan first. No baseline failure except the explicitly natural error cases. Use `std::io::Cursor` for input-position assertions. All counters below are observations on the control doubles, not the kernel.

1. `frame_preserves_boundaries_and_binary_data`: assert exact F bytes for `[]`, `[b""]`, `[b"a\nb"]`, `[b"a",b"b"]`, `[P,b"",P]` and `[256 copies of byte 255]` (one field length 256). Assert the first two differ and the third and fourth differ. Include a two-field argv representation `[F(argv), cwd]`: assert exact bytes and inequality for `argv=[b"x"]`, `cwd=b"y"` versus `argv=[]`, `cwd=b"x\ny"`.
2. `sites_are_issued_by_used_handles`: finish an empty baseline after creating unused handles of both kinds, expect empty report. In a new baseline leave an unused reader, write P then empty bytes on one writer, write `b"z"` on a second to the same sink, read P on one reader. Expect sink P, P, P followed by `z`; keys `K(1,w),K(1,w),K(2,w),K(3,r)` with ordinals `1,2,1,1`. Repeat in a fresh replay and assert report equality. Change each of the four scope fields separately to `b"x\0\n"`; repeat and assert exact changed keys, all different from the originals and pairwise distinct across the four changes.
3. `plans_are_exact_and_kind_specific`: baseline one read P then one write P. Assert the two exact fault slices and all six applicable plan byte strings, including kind, slot and frequency. Assert all three wrong-kind combinations at both frequencies return `Inapplicable` from `plan` and from `new` on independently built bytes. Clone a write site, change only its `kind` to Read, request `ReadError`, expect `Encoding`.
4. `rejects_malformed_and_foreign_plans`: baseline one write P. Use its First WriteError plan. For each strict prefix including empty, one extra zero byte, a wrong first byte of either magic, field count 3, first length `u64::MAX`, an encoded empty first field, slot 0 and each unknown tag separately (`?` for kind, fault, frequency), assert `Encoding`, no panic. Separately replace each supplied scope field with empty → `EmptyScope`, then `b"else"` → `Scope` with original valid plan. Next check combined-invalid inputs in order. (a) Set only supplied `C[0]` to `b""` and pass `Some(&[])`, not `None`: expect `EmptyScope` before parsing. (b) Start again from C, set only supplied `C[1]` to `b"other"` and truncate the original plan by its last byte: expect `Encoding` before scope comparison. (c) Keep that foreign supplied scope; restore the full original plan and change only the fault byte (penultimate) from `w` to legal `r` for the write site: expect `Scope` before `Inapplicable`. Use `.err()` equality for each. Finally a valid unchanged plan under C constructs and writes with `Io(Other)`, empty sink, delivery WriteError.
5. `first_write_error_is_local_and_retry_is_real`: three writers on one initially empty sink. First writes `b"L"`, second writes P twice, third writes `b"R"`. Baseline appends each in order. Target only second writer First WriteError: L succeeds, first P fails `Io(Other)` with delivery WriteError and sink still L, next P succeeds, R succeeds. Assert final `L || P || R`, events `1/1,2/1,2/2,3/1`, outcome `Io(Other)` despite the retry.
6. `after_output_preserves_real_bytes_and_flushes`: counting forwarding sink. Same writer twice writes P. Baseline then First then Every AfterOutput. After each call in all runs assert P then `P || P` and flush counts 1 then 2. For targeted invocations only assert delivery AfterOutput and `Io(Other)`; other calls succeed. Repeat the three runs with empty bytes; sink stays empty and flush counts and results are unchanged.
7. `every_write_error_never_touches_sink`: counting sink; one writer writes P then empty bytes. Baseline sink P then P, flush counts 1 then 2. Every WriteError gives two `Io(Other)` and two WriteError deliveries, zero underlying write and flush calls and empty sink after each.
8. `read_fault_consumption_and_retry`: one reader, two calls, each with a fresh cursor over P, expected 5. Baseline then First then Every ReadError. Each normal call yields P and cursor position 5; each targeted call yields `Io(Other)`, delivery ReadError and position 0. In First, second succeeds but outcome stays failed. In Every both fail.
9. `whole_reads_reject_short_long_and_abnormal_end`: baseline P expected 5; vary only expected to 6 then 4, assert `Length { expected, actual: 5 }` and position 5 each. Also empty input expected 0 succeeds. Use a reader that returns P then either EOF or `PermissionDenied` on the next nonempty read. Expect 5 in both; assert P or `Io(PermissionDenied)` respectively and that the end was queried. Repeat the error input expecting 6; still `Io(PermissionDenied)`.
10. `short_writes_flush_errors_and_first_error_win`: the sink accepts exactly `min(2, remaining_bytes)` per write unless the explicit zero case applies. Count every underlying write and every attempted flush, including failed flushes. Write P and assert three writes, one flush, P. Vary only flush to return `BrokenPipe`, expect `Io(BrokenPipe)` with identical counts and bytes. Vary instead the second write to return zero, expect `Io(WriteZero)`, two writes, zero flushes, first two bytes only. Run the zero case followed by a healthy call on the same handle with fresh sinks, first without a plan and then with a First AfterOutput plan from the healthy baseline. In both runs require identical `Io(WriteZero)`, two writes, zero flushes, first two bytes and **no delivery** on call 1. Call 2 succeeds with P, three writes, one flush, no delivery and outcome still `Io(WriteZero)`. In a separate no-plan lane run the zero case followed by the broken-flush case on fresh sinks; assert both errors and counts as above and outcome `Io(WriteZero)`.

    Then for **First and Every**, each with its own matched no-plan replay, use one writer and the same short-writing sink for two P calls. Select AfterOutput on that writer using the healthy baseline's site. Call 1: the underlying flush actually returns `BrokenPipe`. Assert `Err(Io(BrokenPipe))`, P, three writes, one flush, **no delivery** in every run. Change only the sink's flush to healthy for call 2. Assert cumulative `P || P`, six writes and two flushes. With no plan or First, call 2 returns `Ok(())` with no delivery; invocation 1 has passed even though the fault did not fire. With Every, call 2 returns `Err(Io(Other))` with delivery `Some(AfterOutput)` after the successful real flush. Assert the full report for each run: one `K(1,w)` site, invocations 1 and 2 with those results and deliveries, outcome still `Err(Io(BrokenPipe))` in all four runs.
11. `unreached_key_is_not_detection`: baseline write P then read P. Take the second site's First ReadError plan. Replay with just the write; compare with identical one-write no-plan baseline, exact successful report, no delivery. Replay instead with two separate writers each writing P to the same sink, compare with identical two-writer no-plan baseline, sink P then `P || P`, successful report, no delivery. A slot match alone must not fire.

### A6.1 Constraints and completion

No dependency, manifest, lockfile, production, other test, old generator, driver, workflow or documentation changes. Standard library only. No unsafe, global environment change, blanket lint suppression, shell, solver, Python, Lean or Kani process in these controls. No git writes. Pin `nightly-2026-12-11` on every Cargo invocation; never invoke `rustup`. Run from workspace root. Keep build outputs in `target/`; set `TMPDIR` as below. Give each command at most 600 seconds. For RED/mutant runs use the test gate with distinct log names. For final gates require producer exit 0, 11 passed and none failed/ignored/filtered in each test log. Do not use a broad test command that can launch provider tests.

```sh
bash -c 'mkdir -p target/gates/a61-tmp || exit 1; export TMPDIR="$PWD/target/gates/a61-tmp" RUSTUP_TOOLCHAIN=nightly-2026-12-11; export PATH="$HOME/.rustup/toolchains/$RUSTUP_TOOLCHAIN-x86_64-unknown-linux-gnu/bin:$PATH"; f=target/gates/a61-default.log; cargo test --offline --locked -p karpal-verify --test u41_effects >"$f" 2>&1; rc=$?; tail -6 "$f"; echo "exit=$rc"; exit "$rc"'
bash -c 'mkdir -p target/gates/a61-tmp || exit 1; export TMPDIR="$PWD/target/gates/a61-tmp" RUSTUP_TOOLCHAIN=nightly-2026-12-11; export PATH="$HOME/.rustup/toolchains/$RUSTUP_TOOLCHAIN-x86_64-unknown-linux-gnu/bin:$PATH"; f=target/gates/a61-all.log; cargo test --offline --locked -p karpal-verify --all-features --test u41_effects >"$f" 2>&1; rc=$?; tail -6 "$f"; echo "exit=$rc"; exit "$rc"'
bash -c 'mkdir -p target/gates/a61-tmp || exit 1; export TMPDIR="$PWD/target/gates/a61-tmp" RUSTUP_TOOLCHAIN=nightly-2026-12-11; export PATH="$HOME/.rustup/toolchains/$RUSTUP_TOOLCHAIN-x86_64-unknown-linux-gnu/bin:$PATH"; f=target/gates/a61-clippy.log; cargo clippy --offline --locked -p karpal-verify --all-features --test u41_effects -- -D warnings >"$f" 2>&1; rc=$?; tail -6 "$f"; echo "exit=$rc"; exit "$rc"'
bash -c 'mkdir -p target/gates/a61-tmp || exit 1; export TMPDIR="$PWD/target/gates/a61-tmp" RUSTUP_TOOLCHAIN=nightly-2026-12-11; export PATH="$HOME/.rustup/toolchains/$RUSTUP_TOOLCHAIN-x86_64-unknown-linux-gnu/bin:$PATH"; f=target/gates/a61-bare.log; cargo clippy --offline --locked -p karpal-verify --no-default-features --test u41_effects -- -D warnings >"$f" 2>&1; rc=$?; tail -6 "$f"; echo "exit=$rc"; exit "$rc"'
bash -c 'mkdir -p target/gates/a61-tmp || exit 1; export TMPDIR="$PWD/target/gates/a61-tmp" RUSTUP_TOOLCHAIN=nightly-2026-12-11; export PATH="$HOME/.rustup/toolchains/$RUSTUP_TOOLCHAIN-x86_64-unknown-linux-gnu/bin:$PATH"; f=target/gates/a61-alloc.log; cargo clippy --offline --locked -p karpal-verify --no-default-features --features alloc --test u41_effects -- -D warnings >"$f" 2>&1; rc=$?; tail -6 "$f"; echo "exit=$rc"; exit "$rc"'
bash -c 'mkdir -p target/gates/a61-tmp || exit 1; export TMPDIR="$PWD/target/gates/a61-tmp" RUSTUP_TOOLCHAIN=nightly-2026-12-11; export PATH="$HOME/.rustup/toolchains/$RUSTUP_TOOLCHAIN-x86_64-unknown-linux-gnu/bin:$PATH"; f=target/gates/a61-fmt.log; cargo fmt -p karpal-verify --check >"$f" 2>&1; rc=$?; tail -6 "$f"; echo "exit=$rc"; exit "$rc"'
```

**Out of scope for A6.1:** all later units, changes to existing totals or allowlists, replacing A5, subprocess or path powers, runtime environment parsing, on-disk serialization, sampled or full acceptance, and any claim of U41 closure. A failed existing gate is a reportable blocker, not permission to edit another file.

### Premise checks

- Negative-control premises: `tests/snapshots.rs:529–565`, `src/runner.rs:1956–1957` (non-regular refusal), `tests/deadlines.rs:174–266`, `tests/common/execution.rs:234–258` (exact streams), `src/runner.rs:4196,4285–4294` (busy retry), pinned `std/src/os/unix/process.rs:75–111` (pre-exec safety). These prove the existing requirements, not that future supervisor, FIFO or descriptor mechanisms work on all platforms. The r1 replay's `bridge.log` records the two flags per installed shell; probe selection follows the cited runner code, not a claim that a migrated bridge ran.
- Local `/bin/sh` resolves to the Nix `bash-interactive-5.3p9` executable. `/bin/sh -c 'printf "%s\n" "$BASH_VERSION"'` returned `5.3.9(1)-release`. `command -v dash` found no PATH entry; `/nix/store/x0vdmh5mna6rd19bjmv89rabx488pndh-dash-0.5.13.4/bin/dash` exists and ran. I ran the bridge body with each shell, a space-bearing absolute `$0` and a scratch argument-printing target. Both printed `3||a@CR@ $(noop)|猫` for empty, metacharacter and multibyte arguments. A first probe using a renamed multicall `echo` failed because that executable dispatches by basename; it did not test forwarding. The successful probe checks shell expansion only, not target authenticity. A6.1 depends on neither shell at runtime. Later Unix bridge and raw controls require the system `/bin/sh`; exercise Bash-as-sh and dash explicitly. `.github/workflows/ci.yml:11,30–42` selects `ubuntu-latest` and runs Cargo. That does **not** establish the remote symlink. Treat dash as a required compatibility target, not a remotely verified fact.
- I ran the pinned binaries directly: rustc `1.102.0-nightly (e25a27c33 2026-12-10)`, Cargo `1.102.0-nightly (17f7fa48a 2026-12-05)`. `cargo metadata --offline --locked --no-deps --format-version 1` returned edition 2024, 44 targets, `fixture_discipline` but no `common` test. `karpal-verify/Cargo.toml` defines default std+derive, `amari` implies std, alloc alone does not. The root test's gate follows `fixture_discipline.rs:1–4`. Checked target, feature, lock and formatting flags with pinned `cargo test --help`, `cargo clippy --help`, `cargo fmt --help`. The new target and gates cannot be run until implementation.
- Pinned Rust source below `lib/rustlib/src/rust/library`: `core/src/num/uint_macros.rs:1032,4086,4174` checked arithmetic and big-endian conversions; `core/src/slice/mod.rs:2184` checked splits; `alloc/src/io/read.rs:204–223,290,846` EOF, interrupted reads, error and partial-buffer semantics; `core/src/io/write.rs:101,178,214` write, flush, short writes and zero progress; `core/src/io/cursor.rs:101,185` cursor and byte position; `core/src/io/error.rs:775–995` error kinds. Future building blocks, not proof of confinement: `std/src/fs.rs:2165,3137,3479` exclusive create, symlink metadata and canonicalization; `std/src/process.rs:961,989,1109,1152,2362,2410,2449` child environment, cwd, launch, output, kill, wait and poll; `std/src/os/unix/{process.rs:164,ffi/os_str.rs:52}` exec and byte access. `src/lib.rs:50–51` exposes `hash::sha256_hex` (`src/hash.rs:25,103`); no new digest crate is implied. `tests/common/mod.rs:581–597` is a rustc helper precedent, not proof of a portable installation strategy.

## Open questions for the orchestrator

The operator has not decided these questions. The r1 reviewer's proposals are advice, not approvals.

1. May the five D19 cases remain individually named but move their internals to fixed native operations? If text must stay frozen, what operation-level adapters are authorized? A black-box launch fault cannot stand in for a failed internal read or sleep.

   **Reviewer proposal:** conditionally approve the five replacements only after operation-by-operation parity, fresh evidence, cross-root grants and matched faults are verified.
2. For D15, authorize a separate late-observation design review or retain the quarantined case and block closure? A new test-only seam near the actual observation would require a scope decision. Do not relax the signal rule or lose the U39 capture-race record.

   **Reviewer proposal:** commission a separate review. Prove the seam reaches the actual observation decision and cannot strand the process. Preserve U39's limit and block closure meanwhile.
3. Confirm the intended trusted boundary for runner-created temporary trees, system executables and cross-root cases, and the required Unix platforms. Prove the handle/launch strategy there before migrating. Resolve how to build a native test-only helper for both target kinds without a shipped binary or an unverified compiler lookup. If additional platform support crates are necessary, justify and approve them separately.

   **Reviewer proposal:** settle this before A6.2–4. Specify supported platforms, handle-relative access, alias controls, compiler selection, executable/configuration binding and both negative-control exceptions. Review support dependencies separately.
4. Obtain `readlink -f /bin/sh` and the installed package version in the actual CI job. I could verify the workflow label, not that remote image. Confirm whether acceptance will pin a clean snapshot or an externally supplied digest of a dirty overlay.

   **Reviewer proposal:** prefer a clean externally pinned snapshot. Record actual CI shell resolution and package version. Accept a dirty overlay only with an independently supplied full-content digest.

## Status log

### A6.1 — accepted (2026-12-27)

Implemented on `gpt-6.3-astra` exactly as commissioned: `karpal-verify/tests/common/u41_effects.rs` (367 lines, SHA-256 `ab04eef048260f0090e51eaa0d00be98d2c6ef9a8841613ba09a3e8b98f32f0c`) and `karpal-verify/tests/u41_effects.rs` (633 lines, SHA-256 `e864e3fd4828a35ba9b2fea4efd3ced86980dab850126a8b662a0f45ef2070df`). No other file changed.

- **Gates (orchestrator's own runs):** the contract's six completion gates all exit 0 with 11 passed in each test configuration. The crate gate set on this tree: 28 native and 10 projected, all exit 0. Native totals are the previous tree's plus exactly the eleven new tests: default 647/0/1, `amari` 656/0/1, all-features 656/0/1, workspace 2430/0/13; alloc 53/0/0, doctests 12/0/0, runner ×3 36/0/0, awkward TMPDIR 84/0/0; every Clippy scope 0; rustdoc 0 unresolved links. Projections: non-Linux Unix 645/0/1 and 654/0/1, non-Unix 377/0/1 and 384/0/1, zero external prover runs. The projected baseline on the pre-A6.1 tree (`54af570`, recorded afterwards with the same script) is 634/0/1 and 643/0/1 for non-Linux Unix and 366/0/1 and 373/0/1 for non-Unix: exactly eleven more in each.
- **Mutants:** the contract's eight, replayed by the orchestrator from the implementer's saved diffs (same failing sets, same ordered witnesses, module restored to its original checksum each time); eleven further mutants of the orchestrator's, all killed; thirteen more from the independent review.
- **Independent code review (`gpt-6.3-astra`): APPROVED, 0 P1, 0 P2, 3 P3.** No deviation found. Judgment: a sound foundation for A6.2 and A6.3 *as a stream kernel*, provided raw streams stay behind control-only access, a lane is assigned before concurrent work (the `&mut Lane` borrow serializes a lane), and neither an unbounded `read_to_end` nor a lane held across two pipe drains is used as a deadline mechanism.

Advisories carried forward, not patched after the final review:

1. `Plan::decode` copies a well-formed foreign key before the scope check rejects it (about 32 MiB of avoidable memory on a hostile 32 MiB field). Return a borrowed key and copy only after validation when plans first arrive from outside the process (A6.5a).
2. Five mutants survive the *specified* controls although the implementation is correct; the reviewer's supplemental probes kill all five: a plan magic accepted with its version byte missing; a field length truncated through `as u32 as usize`; an `Interrupted` read error treated as end of input; a later natural failure overwriting a latched injected one; and delivery inferred from an `Io(Other)` result. Fold `prefix_magic`, `length_wrap`, `read_interrupted`, `injected_then_natural` and `natural_other` into tests 4, 9 and 10 under A6.2's review.
3. The orchestrator's two replay scripts misreport: one compared a byte count with a hex digest (printing `restored=False` for a correct restore); the other took cargo's `error: test failed` trailer for a compiler diagnostic. The underlying kills were re-verified independently. Future replay scripts: write and close, then re-read the digest; require a parsed harness summary, not a match on every `error:` line.

Outside the kernel's contract, for later units: a `Write` implementation returning more than the slice length breaks `Write` and panics inside `write_all`; a caught panic must never be accepted as completion.

### A6.2a — accepted (2026-12-28)

Contract `audit-0.10-karpal-verify-u41-a6.2.md` (r3; contract review r1 NEEDS-REVISION with three blocking findings — projected Clippy failed on the feature attribute, directory link counts rejected intact claims under parallel load, "previously bound component" was ambiguous — r2 CONTRACT READY, two advisories applied as r3). Implemented on `gpt-6.3-astra` as commissioned in four files: `karpal-verify/tests/common/u41_files.rs` (598 lines, `5222589e63cb153fe1ca8611bb7cb87d16802547b1fdc370d362da6564e29e9a`), `karpal-verify/tests/common/u41_files_controls.rs` (1568 lines, `2d0c6a877121a5cbfa9d8338a7e8bbc39ea1ae1cafc36020cba39513c9bfe7dd`), `karpal-verify/tests/common/fixture.rs` (`matches_open_claim`, appended; `1d21af6d789d59a528badd01001994e92decd0adf71fa7ae9223184cb9a97071`), `karpal-verify/tests/u41_effects.rs` (757 lines, `074fbe2528041a83cba6e20fe223122fb4d2b3e5b28938c7534acb8fc3b7c0ed`). The accepted kernel is unchanged. Unit commit `be4400e` on `verify-u41`.

- **Gates (orchestrator's own runs on the committed bytes):** 27 native and 10 projected, all exit 0. Native: default 658/0/1, amari 667/0/1, all-features 667/0/1, alloc 53/0/0, doctests 12/0/0, workspace 2441/0/13, runner ×3 36/0, awkward TMPDIR 84/0/0; projected 645/654 (non-Linux Unix) and 377/384 (non-Unix), the unit's binary at 11 tests in every projection. Every lane is exactly +11 over the A6.1 tree.
- **Mutants:** 13 implementer witnesses, 17 of the orchestrator (plus 5 rebased control mutants), 49 of the reviewer across four rounds. On the committed bytes every one is killed except the reviewer's mode-oracle mutant, which only a privileged account can observe and which the reviewer killed under `unshare -Ur`.
- **Independent code review (`gpt-6.3-astra`): r1 CHANGES REQUIRED (7 P2, 1 P3), r2 (5 P2, 1 P3), r3 (3 P2, 1 P3), r4 APPROVED, 0 P1, 0 P2, 1 P3.** No finding was an incorrect result of the implementation; every P2 was a control weaker than the contract's guarantee. The orchestrator replayed every mutant of every round on its own copy with the same outcome before acting.

Found by the orchestrator outside the contract's gates: the whole-workspace gate failed on two Stage A5 tests because `tests/fixture_discipline.rs` records exempted raw sites in `tests/common/fixture.rs` **by line number**, and the predicate was first inserted mid-file. **Until Stage A5 is retired, `tests/common/fixture.rs` is append-only below line 523, and `-p karpal-verify --test fixture_discipline` (64 tests) is a completion gate of every unit on this branch.**

Advisories carried forward, not patched after the final review:

1. The directory link-count behavioural probe (a subdirectory created inside a bound intermediate directory during and before the read) needs a filesystem that reports the directory's link-count transition; ext4 does, btrfs never does. On such a filesystem the control still passes but its mutation evidence is structural only. (`u41_files_controls.rs:1274,1279`.)
2. Three properties are unobservable through today's public seam and are pinned by labelled structural text audits in the controls: leaf-only link counts; open options construction, forwarding by both adapters and the absence of any other open (an inventory of every `open…(` call site in the module); identity provenance within `acquire` and the `(dev, ino)` extraction. The reviewer's judgement: link changes, callback timing, held descriptors and replacement outcomes are behaviourally controllable today; descriptor-only disagreement, device-only identity differences, hidden failed opens and exact forwarding are not. **Any unit that adds an open call site to `u41_files.rs` must update the inventory deliberately; a later Linux fdinfo observer could replace some of this text with behaviour.**
3. The structural audits are an instrument of last resort. Round 2 showed that a text audit which pins only construction invites evasion (options overridden in the adapter, identity re-derived from the descriptor) and can mask the behavioural witness it accompanies. A contract review should enumerate, before implementation, which guarantees have no behavioural probe, so that the audit's scope is decided in the contract rather than discovered in code review.

Method notes for the next units: four review rounds were spent because each round's new controls were themselves mutated in the next. Convergence was real (7, 5, 3, 0 P2) and every finding sat in the previous round's new code, but the contract's completion gates were too narrow (the unit's own binary and Clippy only) to catch a workspace-level coupling; from A6.2b the completion gates named in a contract include `fixture_discipline` and a whole-workspace run.

### A6.2b — accepted (2026-12-28)

Contract `audit-0.10-karpal-verify-u41-a6.2b.md` (r2). Its first review (`NEEDS-REVISION`: three blocking — the link audit counted the substring `nlink`, so the planned `Damage::Unlink` would have tripped it; the damage seam's second length check had no control; two properties called structural had behavioural witnesses in fdinfo flags and `/proc/thread-self/io` write accounting — and four advisories) recommended a split at the damage seam, which was adopted: **A6.2b** is directory and file creation; the keyed damage seam is drafted as `audit-0.10-karpal-verify-u41-a6.2b2.md` and is reviewed separately on these bytes. Review r2: `CONTRACT READY`, no findings. Implemented on `gpt-6.3-astra` in three files: `karpal-verify/tests/common/u41_files.rs` (920 lines, `a27e50d6500358547a7f07daba14e114be5aec036070cec2966e53d3805c1734`), `karpal-verify/tests/common/u41_files_controls.rs` (1863 lines, `988d0c9ee8074ae1beb59a5f9c78c9622a67daa541e9ac8326aefe169df2cae0`), `karpal-verify/tests/common/u41_create_controls.rs` (new, 1647 lines, `8714dca458b0c0f9dd49c04378944001664b74dbea8852b05293d0f5e954cb99`). The authority module was unchanged through both fix rounds. Unit commit `1e44061` on `verify-u41`.

- **Gates (orchestrator's own runs on the committed bytes):** 27 native and 10 projected, all exit 0. Native: unit 28/0/0, default 664/0/1, amari 673/0/1, all-features 673/0/1, alloc 53/0/0, doctests 12/0/0, workspace 2447/0/13, runner ×3 36/0, awkward TMPDIR 84/0/0, `fixture_discipline` 64/0/0; projected 645/654 (non-Linux Unix) and 377/384 (non-Unix), the unit's binary at 11 tests in every projection. Exactly +6 on the Linux lanes over the A6.2a tree, zero delta in the projections. Zero real provider attempts.
- **Mutants on the committed bytes:** 13 implementer witnesses, 19 of the orchestrator, 42 of the reviewer across three rounds. Every implementation mutant fails as required. Three control mutants of the isolated descriptor-exhaustion replay pass an ordinary run and die only under that replay (`U41_NOFILE_PROBE=1`, `--test-threads=1`, `ulimit -Sn 256`), which the orchestrator ran; the reviewer's harmless-literal insertion is correctly not a kill.
- **Independent code review (`gpt-6.3-astra`): r1 CHANGES REQUIRED (6 P2, 2 P3), r2 (3 P2, 2 P3), r3 APPROVED, 0 P1, 0 P2, 2 P3.** No finding was an incorrect result of the authority; every P2 was a control or audit weaker than the contract's guarantee. Round-one survivors were two evasions of text audits (`#[derive(Default)]` on the key; turbofish and positional read/write spellings invisible to the inventory) and four missing case families (trusted registration across a non-`0700` provisioned directory and the shared pin; mode precedence with sticky bits and a `0755` namespace; stable OS errors versus `Occupied`; descriptor numbers across the read-pin windows). Round-two survivors were three precedence cases (a directory substituted for a registered leaf reads `Replaced`, not `Unbound`; an unrelated registered sibling moved aside does not disturb `mkdir`; a bound leaf with a changed mode reads `Duplicate`, not `Mode`). The orchestrator replayed every mutant of every round on its own copy with the same outcome before acting.

Stated non-guarantees: `Dir::rename` can replace an occupied destination, so publication is complete but not atomic no-replace against a concurrent writer (single-owner boundary); same-inode content interventions from the first readback byte through return, including synchronous callbacks, are excluded from the installation guarantee; descriptor exhaustion is exercised only by the isolated replay, which an ordinary run now announces as not run.

Advisories carried forward, not patched after the final review:

1. The fix-round evidence index reports one mkdir-first diagnostic as `Some(Unbound)` where the assertion reads `Err(Unbound)`; both assertions fail as intended (`implementer-logs/fix2/INDEX.md:25–26`).
2. The constructor count in the open inventory does not mask string literals, so an inert literal containing `OpenOptions::new()` would count (false positive, never a false negative). The scanner already masks literals for the identifier inventories; extend the masking to the constructor count when A6.2b2 touches that audit.
3. **The instrument, as the reviewer judged it:** the structural checks are the only available instrument for key isolation, exact option forwarding, descriptor provenance despite descriptor-number reuse, unsampled operations and check/syscall adjacency. Phase order, live descriptor flags and counts, modes, collision mapping, bytes, cleanup and grant outcomes all have behavioural evidence as well, and the audits that pin those passages add little beyond it. **For A6.2b2, A6.2c and later contracts: keep structural audits to those five properties and to the absence inventories; express everything else as behavioural controls.** The passages pinned as normalized text in this unit stay as commissioned, but every later edit to `create_inner` will break dozens of text assertions, and that cost should be paid only where no behavioural control can exist.
4. Any unit that adds an open call site, a `create_dir`, a `rename`, a `remove_file`, a `set_permissions` or a `writer`/`transfer` call to `u41_files.rs` must update the effect-route inventory deliberately. A6.2b2 is expected to add one open site (15), one writable helper and one writer call.

Method notes: the split at the damage seam was right — two contract rounds and three code rounds, with the authority module never touched after its first implementation, against A6.2a's four code rounds with a unit half the size. Host-dependent probes (the directory link-count transition, the write-accounting calibration, the descriptor-exhaustion replay) must announce in an ordinary run that they did not run and under what conditions they would; a model of a filesystem without the link-count transition now fails with the prerequisite named.
