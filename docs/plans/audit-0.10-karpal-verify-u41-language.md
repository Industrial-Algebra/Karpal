# U41 typed fixture-statement language — one page (Stage A5)

Every fixture script under the discipline is a list of typed `Statement`
values rendered by `karpal-verify/tests/common/sh/`. The generator is split by
concern: `language.rs` (types, validation, dispatcher), `emitters.rs`
(commands and evidence), `predicates.rs` (control-flow predicates),
`control.rs` (branches, loops, checked reads, assertions, exits),
`lifecycle.rs` (the two lifecycle primitives), `python.rs` (the Python
wrapper) and `mod.rs` (prologue and public API). Caller text becomes shell
only as a whole `shell_quote` word; validated representations have private
fields and literal fragments are quoted independently before concatenation
with fixed expansions. Test doubles live in the control-only `doubles.rs`,
included solely by the controls test.

## Values, paths and quoting

- `Value`: `Lit(String)`, `Var(Variable)` (rendered in the private `_fx_v_*`
  namespace), `Pos(n)` (1-based positional), `Pid`, `Evidence` (the owned
  evidence root), `Pwd` (data only). `Arg` is a type alias of `Value`.
  Declared variables are cleared to empty before the statements, whatever
  the environment holds.
- `Variable::new` accepts identifiers outside the reserved/prologue prefixes
  (`FX_`, `fx_`, `_fx_`, `U41_`, `_u41_`, `u41_`, `IFS`, `PATH`, `TMPDIR`, …).
- **D17:** every static path in a write, append, marker, record, read-back,
  redirection, predicate, command path operand or launcher is absolute, under
  the owned root, free of `..` and free of symlink ancestry; construction
  refuses relative, traversal, outside and escaping-symlink paths. Command
  path operands are typed (`CommandArg::{Path, RuntimePath, Device, Data}`),
  never a free `Lit` word; the closed devices are `/dev/zero` and `/dev/null`.
  Dynamic runtime paths are checked at run time with `u41_check_path` for
  absolute form, traversal components and symlink ancestry; an escaping value
  fails the fixture with 97. `WorkingDirectoryEntry` names a plain entry under
  the owned root, never the ambient working directory; the sentinel launcher
  creates its sentinel under the owned root, never under ambient `TMPDIR`.
- **D16:** `CommandName` is closed (`Cat Ls Wc Head Tr Grep Cmp Touch Mkdir Cp
  Basename Sleep Kill(Signal)`); `Signal` has no suspension signals (`Zero Hup
  Int Quit Term Kill Usr1 Usr2` only). There is no `sed` program, no
  `python3 -c` and no free-form target or argument list. `Grep`, `Head` and
  `Sleep` validate their operand shapes. Python fixtures wrap committed
  sources under `tests/fixtures/python/` only; the committed parser refuses to
  run without its typed wrapper.
- **D3 evidence is verified in Rust.** Generated statements check only the
  status of a write or command; they do not compare byte counts or content.
  The test predicts the bytes and asserts them exactly, and asserts that no
  `fixture-failures.log` exists after a successful run. Where the script's own
  control flow must read (line loops, delimiter checks, PID witnesses,
  counters), the single prologue read helpers validate raw bytes before the
  shell can discard them (a count containing NUL is refused), distinguish EOF
  (status 1) from a read error (status above 1), and reconcile bytes consumed
  at end of input.
- **D2:** any failed command, assignment, builtin write, read or predicate
  error ends the script with exit status 97 and exactly one encoded failure
  record line. CR and LF inside any diagnostic are encoded as `\r` and `\n`.
  97 is reserved: `Exit` accepts 1..=255 except 97.

## Statement table

| Statement (fields) | Fixed rendered shape |
|---|---|
| `Run(CommandInvocation)` | closed command with typed operands/redirections, explicit status check → `fx` |
| `AssignFromCommand { var, command }` | checked `var=$(command)`; failure → `fx` |
| `Emit { value, newline, stderr }` | checked `printf` to stdout/stderr |
| `WriteFile { path, content }` | checked `printf` write; bytes asserted in Rust |
| `FullDeviceWrite { content }` | fixed control write to `/dev/full` |
| `WriteRuntimeValue { path, value, newline }` | checked write of a runtime value (e.g. `Pid`); bytes asserted in Rust |
| `AppendLine { path, line }` | checked append of one NUL-free line; bytes asserted in Rust |
| `RecordArgvAndCwd { path }` | checked argv lines + `pwd` append; bytes asserted in Rust |
| `TouchRuntimePath { path }` | runtime path validated with `u41_check_path` then checked `touch` |
| `If { predicate, then_body, else_body }` | predicate function; bodies receive `"$@"` |
| `BoundedLoop { condition, limit, body }` | counter and central normalized-decimal limit check; body `"$@"` |
| `EndlessLoop { body }` | intentional loop; body `"$@"` |
| `ForEachLine { path, line_var, expected_lines, body }` | one checked read per line via the read helper, EOF vs error, exact count, NUL refused, consumed bytes reconciled, terminal statements refused recursively, body `"$@"` |
| `RequireDelimiter { path, delimiter, terminal }` | NUL pre-check, checked read helper loop, exact delimiter check, trailing check when `terminal`, consumed bytes reconciled |
| `Assert { predicate, message }` | predicate true; false/error → `fx` with inert message |
| `Attempt { label }` | atomic `mkdir` ordinal allocation, unique record written with status check; bytes asserted in Rust |
| `Marker { path, label }` | checked write at an absolute owned path; bytes asserted in Rust |
| `Sleep { millis }` | checked `sleep` with decimal data |
| `Exit { code }` | 1..=255 except 97, declared to the trap |
| `ReadPidFile { var, path }` | read helper: NUL refused, one positive decimal record below the bound, full byte accounting, EOF vs error |
| `PipeHoldingDescendant { hold_ms }` | supervised background child holding pipes; status/completion bytes asserted in Rust; child failure writes one record |
| `SentinelLauncher(SentinelLauncher)` | PID-preserving launcher under the owned root; private validated fields via `new`/`with_marker`/`with_record_name`/`with_pid_record`; closed `SentinelTarget::{CurrentTestBinary, VerifiedFixture}` (the fixture must be harness-created and registered); shebang interpreter precheck so a missing interpreter records 97 on bash and dash; terminal because it execs |

Predicates: `FileExists`, `RegularFile`, `NonEmpty`, `FileByteCount`,
`Equal`, `ArgEquals`, `ArgCount`, `PatternMatchesFile`, `VariableNonEmpty`,
`PidLive`, `FilesDiffer`, `WorkingDirectoryEntry`, `Not`. Predicate errors
fail the fixture (never collapse to false). Numeric comparisons go through
the prologue's central normalized-decimal comparison with representability
checked; every captured status is tested. `fx` receives diagnostic data as
separate quoted arguments, never interpolated into a quoting context.

## Lifecycle, terminality and exemptions

Only two lifecycle primitives exist, both supervised: `PipeHoldingDescendant`
and `SentinelLauncher`. `is_terminal` is an exhaustive match with no wildcard
arm and classifies `Exit`, `EndlessLoop` and `SentinelLauncher` as terminal;
terminal statements are refused recursively inside `ForEachLine` bodies.
`exec` appears only on the launcher's typed exec line and the background
operator only on the pipe-holder descendant; a scanning property control over
every registry sample asserts this and that no stop or continue signal
appears anywhere. There is no parent suspension or watcher statement.

Five raw sites and the U39 late-completion helper stay raw as named
exemptions in `NAMED_RAW_EXEMPTIONS` in `tests/fixture_discipline.rs`:

1. `tests/snapshots.rs::completion_observed_after_the_deadline_is_a_failure`
   (line 475) — late-completion helper (D15).
2. `tests/identity_binding.rs::the_runner_executes_a_snapshot_of_the_hashed_bytes`
   (line 1343) — snapshot write to a runner-owned positional path.
3. `tests/identity_binding.rs::the_version_probe_cannot_change_the_executed_bytes`
   (line 1430) — cross-root copy with a checked dynamic match.
4. `tests/invocation_authority.rs::lake_env_probes_outside_the_check_tree_and_executes_bound_bytes`
   (line 298) — non-newline append and staged reads.
5. `tests/invocation_authority.rs::isolated_child_driver`
   (line 2579) — peer synchronization over per-PID staged concatenations.
6. `tests/common/fixture.rs::verify_preexisting_sentinel_survives`
   (line 467) — legacy sentinel suffix pattern.

The language has no capability for those five shapes: `PathJoin`, cross-root
copy predicates, per-PID staged append/read, concurrent peer append,
directory enumeration and sentinel suffix patterns were removed rather than
kept as untested variants.

## Python fixtures

`PythonStmt::ExecCommitted` accepts only a regular committed `.py` file
directly under `tests/fixtures/python/` (no symlink). The wrapper writes a
fresh invocation record with a first line and a final `status=N` line;
intended exits are 3..=255 except 97, and any SystemExit outside that range,
non-integer exit, operational exception or stream flush failure routes through
the failure path (failures log, exit 97, no normal status record). The committed parser records its `--version` probe attempt before printing,
rejects relative and symlink inputs and refuses to run without its typed
wrapper, so it cannot pass a test that requires fresh evidence.

## Fault injection at construction and the unobservable list

The generator reads one test-only environment variable, `KARPAL_U41_FAULT`,
set by the acceptance driver (tests never mutate the environment). Its value
is either `mode=enumerate;log=<path>` (append one manifest line per rendered
statement) or `mode=fault;site=<identity#path>;fault=<kind>;log=<path>`.
Fault kinds are `output_then_failure`, `failure_before_output`,
`failure_with_intended_status`, `failing_builtin_write`, `failing_read` and
`first_invocation_only`. Every rendered statement carries the stable site tag
`# karpal-u41-site <identity>#<statement-path> <kind>`, and an injected fault
reports delivery to the evidence directory and the driver log.

The only undetected faults allowed are the closed declarative `UNOBSERVABLE`
list in `docs/plans/u41-sweep/acceptance_driver.py`:

| Statement kind | Fixture kind | Production cause |
|---|---|---|
| `Emit` | `Probe` | production trims probe standard output before comparing the version line, so a fault perturbing only that output can be masked by the probe parser |
| `Emit` | `SleepingProbe` | the sleeping-probe version output follows the same production trim path as `Probe` |

## What the language does not support (not supported shapes)

- No free-form shell text, validator, command substitution in source,
  arbitrary program, `sed` script, `python3 -c`, negation, indirect dispatch,
  pipelines with status, or background jobs beyond the pipe-holder.
- No parent suspension, resume watcher, or external signal sending; `Kill`
  has no stop/continue signal.
- No relative or ambient paths: no working-directory-relative write, no
  ambient `TMPDIR` sentinel, no positional snapshot path outside the owned
  root, no cross-root copy, no per-PID staged concatenation, no peer
  synchronization, no non-newline append and no sentinel suffix pattern.
- No byte-count or content verification inside generated shell for a write;
  evidence bytes are asserted by the test in Rust.
- No metadata-only body generation: every path helper, predicate, command and
  Python wrapper is exercised through the registry and the acceptance driver.

## Positive and negative examples (run verbatim as controls)

```rust
    let statements = vec![
        Statement::WriteFile {
            path: evidence.join("payload"),
            content: "present".into(),
        },
        Statement::If {
            predicate: Predicate::ArgEquals {
                index: 1,
                value: "--version".into(),
            },
            then_body: vec![Statement::Emit {
                value: Value::Lit("fixture 1\n".into()),
                newline: false,
                stderr: false,
            }],
            else_body: vec![Statement::Emit {
                value: Value::Lit("unsat\n".into()),
                newline: false,
                stderr: false,
            }],
        },
        Statement::Marker {
            path: evidence.join("done"),
            label: "ok".into(),
        },
    ];
    let content = sh::render_fixture_program(FixtureKind::Tool, "demo", &evidence, &statements)
        .expect("page positive example renders");
```

```rust
    assert!(
        sh::render_fixture_program(
            FixtureKind::Tool,
            "x",
            &evidence,
            &[Statement::WriteFile {
                path: PathBuf::from("relative"),
                content: "x".into()
            },]
        )
        .is_err()
    );
    assert!(Variable::new("u41_norm").is_err());
    assert!(
        sh::render_fixture_program(
            FixtureKind::Tool,
            "x",
            &evidence,
            &[Statement::Run(
                CommandInvocation::new(CommandName::Touch).lit("relative")
            ),]
        )
        .is_err()
    );
```
