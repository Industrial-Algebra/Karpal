# U41 Stage A5 acceptance driver (D14) — fault injection at construction

`docs/plans/u41-sweep/` replaces the Stage A4 instrumented sweep (inventory,
job planner, classifier, replay and report scripts were removed). There is no
inventory of observed commands, no line attribution and no heuristic
classifier.

## Driver

`acceptance_driver.py` is the single acceptance driver. It is
self-identifying: every manifest and report header records the repository
root, `HEAD` and the dirty-file count. It has two modes:

- `run --mode sampled --run-dir <dir>` enumerates the rendered sites by
  running the candidate tests with
  `KARPAL_U41_FAULT=mode=enumerate;log=<path>` (one environment variable the
  driver sets; tests never mutate the environment), selects a deterministic
  sample of sites (`sample:every=<step>;cap=<n>`, one fault per site) and
  runs each selected `(test, site, fault)` once.
- `run --mode full --run-dir <dir>` selects every rendered site with all six
  faults.

Fault kinds: `output_then_failure`, `failure_before_output`,
`failure_with_intended_status`, `failing_builtin_write`, `failing_read`,
`first_invocation_only`.

Every rendered statement carries the stable site identifier
`<fixture identity>#<statement path>` (for example `demo#ss1`) and its kind.
The generator accepts a test-only fault plan delivered through
`KARPAL_U41_FAULT=mode=fault;site=<id>;fault=<kind>;log=<path>`, injects the
fault at construction, and the fixture reports delivery into its evidence
directory (`fault-delivered.log`) and to the driver log. The driver requires
the test to fail when the fault was delivered.

## Manifest and validation

`manifest.json` schema `u41-acceptance-run/1` binds: root, HEAD, dirty count,
mode (`sampled` or `full`), selection rule, run directory, planned site
count, selected count and the exact selected unit list. Every consumer
(`verify`, the run finalizer and the selfcheck) calls the same
`load_manifest`/`verify_run` validation. A site without a result, a delivered
fault without a result, a duplicate or unselected row, an empty selection, a
sampled/full rule mismatch, a tampered count or run directory, and an
undetected fault outside the closed list are all refused (exit status 2).
Totals are derived from the result rows, never from a summary claim.

## Closed declarative unobservable list

The only undetected faults allowed are the entries of `UNOBSERVABLE` in
`acceptance_driver.py`:

| Statement kind | Fixture kind | Production cause |
|---|---|---|
| `Emit` | `Probe` | production trims probe standard output before comparing the version line, so a fault that only perturbs that output can be masked by the probe parser |
| `Emit` | `SleepingProbe` | the sleeping-probe version output follows the same production trim path as `Probe` |

## Selfcheck: the four deliberate fail-closed demonstrations

`python3 -B acceptance_driver.py selfcheck` builds a valid synthetic run
(accepted) and four mutated copies, and requires each to be refused for its
named reason:

1. `site-without-result` — a selected unit has no result row.
2. `delivered-without-result` — a delivery line exists without a result row.
3. `undetected-outside-list` — a delivered fault left the test green with a
   `(statement kind, fixture kind)` pair not in `UNOBSERVABLE`.
4. `tampered-manifest` — the manifest mode/count no longer matches the
   selection.
