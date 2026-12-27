# Plan r3 — karpal-verify unit U26: checking-invocation authority, owned inputs and deadline totality (R5 #7–9, #30–33, #35, #38)

Unit of `audit-0.10-karpal-verify-r5-fix-round.md`, reordered BEFORE U24 because receipt authority must be real before it is sealed. Base: current `chore/audit-karpal-verify` after U28/U29/U30. Worktree `/home/lucien/worktrees/Karpal/verify-u26`, branch `verify-u26`.

**Revision note (r3).** Independent review rejected r1's vague grammar, missing containment, probe/stage ambiguity, timing-dependent test and incomplete cleanup oracles. R2 made every production explicit, bound driver/selector identity, separated probe from check staging, used a controlled clock and placed private tests in their owning modules. R3 adds strict `.lean` operand identity, executable path rules, diagnostic precedence, independent execution/probe-deadline seams and the distinguishing nonexistent non-UTF-8 oracle. U24 will consume the resulting internal success-path invariant; U26 alone does not seal execution evidence.

## Exact invocation grammar and trust assumption

`InvocationError` gains `UnsupportedArguments { reason: String }`; constructors return it for invalid productions. The runner returns `ExecutionResult { status: ExecutionStatus::Failure, stdout: "", stderr: "unsupported invocation: <reason>", .. }` for hand-edited plans before probe/spawn. The configured prover executable is TRUSTED to implement these CLI semantics; the grammar cannot prove that an arbitrary executable actually checks anything.

Only these original-plan productions are admitted for bound plans:

- **SMT**: `args = [input]` or `["-smt2", input]`. No other option, multiplicity or positional value is accepted. `input_files.len() == 1`.
- **Kani**: `args = ["--harness", selector, input]`, exactly once in that order. `input_files.len() == 1`. `selector` is nonempty, not option-shaped, contains no path separator, control or whitespace, and equals the binding's selector.
- **Lean Direct**: `args = [input]`. No options. `input_files.len() == 1`, binding driver `Direct`.
- **LakeEnv**: `args = ["env", lean_executable, relative_module]`. `input_files = [module,lakefile,lean-toolchain]` in that order, binding driver `LakeEnv`. `lake_args` and Lean `args` are empty. `plan.executable` is the Lake executable; `lean_executable` has a separate executable role and may be absolute/a regular file. `relative_module` is a contained, NON-OPTION-shaped relative path ending in `.lean`, with exact source/cwd/argument correspondence. The substituted validator compares the final operand against the SPECIFIC owned staged module path, not merely another matching string.

Everything else is default-deny: `--version`, `-version`, mode switches, diagnostic-suppressing modes, extra `env`, extra flags, positional/path-like values, malformed roles, missing/duplicate/changed Kani selectors, and driver/input-cardinality mismatches. Constructor checks cover original plans; a separate pure execution-argument validator rechecks substituted arguments after snapshot/project staging so original and execution shapes cannot be confused.

`PlanBinding` gains private `driver: Option<LeanDriver>` and `selector: Option<String>` with read-only accessors. Artifact writers set them through NEW crate-private constructors; the existing four-argument `for_statement` and existing `for_module` paths are preserved and default the added fields to `None` (so `amari.rs` needs no migration). The new constructors DELEGATE to those retained constructors rather than leaving unused production paths that would trigger `dead_code` under `-D warnings`. Direct/LakeEnv drivers and the Kani selector are set by artifact writers; other backends get `None`. Public struct-literal rebinding remains impossible. Hand-edited plan/binding shape disagreement fails before probing.

**Diagnostic precedence.** Existing structural failures retain their exact current stderr (`the input is not the last argument`, `ambiguous input: argument N also names the checked input`, `unexpected file argument N: …`, artifact/input digest errors), including duplicate/displaced Lake inputs while exempting legitimate executable roles determined BY THE LAKE PRODUCTION (`env` and the Lean executable position), never by filename suffix or arbitrary token shape. A valid absolute `tool.lean` executable is allowed, while an existing `extra.txt` outside those roles gets the indexed structural error. Only NEW grammar-role violations use `unsupported invocation: <reason>`; their table includes version/mode flags, unknown options, driver/cardinality mismatch and selector errors, with indices adjusted after fixture migration. A 3→1 input-set edit is explicitly a driver/cardinality grammar failure rather than a legacy digest-count message. The `--smt2` to `-smt2` migration explicitly includes `plan_binding.rs:564`. New lexical layout failures return `ArtifactError::InvalidLayout { reason: String }` (with Display and U31 mapping), never a generic UTF-8 or IO error. Constructor path conversion keeps `InvocationError::NonUtf8Path { role: "module", .. }` separate from grammar failures; #33's string-only correction concerns runner snapshot paths only.

Executable strings (Lake, Lean, SMT, Kani) must be ABSOLUTE paths or bare PATH names, nonempty and free of controls and option-shaped prefixes. Relative separator-bearing forms such as `./tool` are rejected typedly; they are never silently resolved against a probe/check directory. Existing relative-executable fixtures migrate to absolute paths or bare PATH names. Missing version metadata is NONFATAL: a silent successful executable still proceeds to checking after the nonexpired probe, separately from deadline expiry. Unbound probe cwd and busy-executable behavior are unchanged. Pin silent-success and fallback `-version` controls. The executable trust assumption above is documented and tested as a limitation, not a proof claim.

Existing `--a`/`--b`/`--c` fixtures migrate to admitted `-smt2` or direct indexed-validator witnesses while preserving duplicate/displaced/different-input assertions, exact refusal diagnostics and no-spawn markers. Positive controls enumerate every admitted production independently.

## Containment and `lean_in_project`

`InvocationPlan::lean_in_project(config, module, project_root) -> Result<Self, InvocationError>` is public and per-driver:

- `Direct`: delegates to `InvocationPlan::lean`, preserving its one-input behavior; no Lake three-input requirement.
- `LakeBuild`: returns the existing `UnsupportedDriver`.
- `LakeEnv`: derives a nonempty, component-safe relative module from `module.strip_prefix(project_root)`. Reject failed stripping, absolute/ParentDir/RootDir/Prefix components, `.`/`..`, empty module and conflicting cwd/argv/input relationships. It records `[module,lakefile,toolchain]` in that order and the original plan/cwd/relative spelling.

`ArtifactLayout::validate` additionally normalizes root and all three directories lexically: no ParentDir components, and every directory must be contained under the normalized root. Check RAW path spelling for `.` as well as `..` before using `components()`, so `a/./out` and `b/out/sub/./lean` return `InvalidLayout` consistently on dry and written paths. It runs BEFORE any artifact write and returns `ArtifactError::InvalidLayout` for every layout-derived failure; relative roots such as `./near` and empty roots are rejected consistently, not after creating an SMT file. Original module operand spelling is checked before any `Path` normalization, so both `p/d/./K.lean` and `p/./K.lean` are rejected even though Rust components normalize them away. Absolute unrelated directories, `root.join("../outside")`, and paths whose relative module escapes are rejected before writing. The relative module must end in `.lean`, must not be option-shaped, and must not collide with the reserved `lakefile.lean` or `lean-toolchain` project files or use either as an ancestor directory component (including `lean_dir = root.join("lakefile.lean")`). Dry and written batches preserve the same original plans, driver/selector bindings, ordered digests and parity for nested and invalid layouts.

For a hand-edited Lake plan whose cwd, absolute final input and original root do not describe one contained project (the exact #8 substitution), the runner REFUSES the inconsistent original plan before staging; it does not invent a valid root-relative path. Ordinary writer-produced plans are staged successfully.

## Probe and check staging are separate

For every bound LakeEnv run:

1. Validate the original plan and hash the current source inputs once, in order. Retain the exact bytes in memory; subsequent staging never reopens source paths.
2. Create one owned absolute empty PROBE directory and run the existing version probe there. The probe cannot write into the future check tree. Pass the ORIGINAL `deadline_at` into the probe rather than reconstructing `Instant::now() + remaining`; an owning-module scheduling-gap test records that exact value independently of the final clock check. A missing version string is nonfatal, not a failed probe.
3. Only after a successful/nonexpired probe, create the owned CHECK root and write retained bytes to `<root>/<relative module>`, `<root>/lakefile.lean` and `<root>/lean-toolchain` using create-new and immediate guards. Execute with cwd=check root and the validated relative module.
4. Clean recursively on every exit; preserve original sources and any pre-existing non-owned collision paths. The returned `ExecutionResult` retains the original plan, not a rewritten stage plan.

A later run hashes current source again BEFORE any probe and rejects any changed input. Tests require fixture logs of probe/check markers, absolute source mutation independent of probe cwd, verified mutation, and exact reads/digests for ALL THREE inputs. Vary each input independently. Distinguish the edited-cwd refusal from a successful ordinary staged run.

Single-input SMT/Kani/Direct runs likewise hash once into retained bytes, probe in an empty directory, and create their absolute snapshot only afterward. Temp directories are checked for UTF-8 BEFORE any normalization, then resolved with `fs::canonicalize` against the process cwd so existing-directory and symlink/`..` identity is preserved; do not lexically erase nonexistent or non-UTF-8 components. `TMPDIR=../temp` still works like its canonical equivalent. Nonexistent NON-UTF-8 yields `snapshot path is not valid UTF-8` before probe/creation; nonexistent valid TMPDIR yields the distinct OS resolution failure. Symlink-plus-`..` staging uses the canonical target, never an absolute-looking alias. Guards install immediately after every successful creation and clean on normal completion, controlled write/staging failure, probe expiry, spawn failure and timeout. Overlapping identical Lake runs have distinct live roots and recursive cleanup; non-owned collisions remain untouched.

## Deadline and documentation boundary

Retain the original `deadline_at` through probe, spawn, wait, capture, conversion, augmentation, parsing, classification and final decision. After the last classification/cache construction, check `Instant::now() >= deadline_at` before constructing any successful result; expiry returns `deadline_failure` with captured bytes, original digest, truncation, exit and trust outcomes. The guarantee is about the final decision, not an absolute wall-clock return guarantee through cleanup or future receipt copying.

Use a private controlled clock/test hook in `runner.rs` to force before/at/after expiry deterministically at that final decision, including one hook between initial classification and final cache completion so a misplaced early check is distinguishable from no final check. A separate post-substitution execution-boundary seam injects an inconsistent operand and proves the probe happened while the checking spawn did not; original-plan tests are not expected to kill deletion of the later validator. Retain the 97,928-byte R5 record only as calibration evidence, not a mandatory late run; optimized/fixed parsing may legitimately finish under 500 ms.

`finished_pipe_after_exit_check` lives in `runner.rs`'s private tests, as does the record-path non-UTF-8 helper test in `artifact.rs`. Public integration coverage asserts pre-spawn Failure, exact string stderr `snapshot path is not valid UTF-8`, no probe/check marker and no created path, using a NONEXISTENT NON-UTF-8 TMPDIR in an isolated child with independent valid fixture/source paths. Keep the existing-directory control and a separate valid-but-missing I/O failure control. #33 is a V16 CLAIM CORRECTION: runner refusal is string-only; `ArtifactError::NonUtf8Path` belongs to artifact-record conversion. U31 records the correction; it is not an executable mutant.

## Tests (exact oracles and placement)

Create `karpal-verify/tests/invocation_authority.rs` for public behavior and use owning-module unit tests for private mechanics:

1. `a_probe_created_positional_input_is_refused_before_probe` — exact #7 with probe/check markers proving no probe or spawn occurred.
2. `lake_env_probes_outside_the_check_tree_and_executes_bound_bytes` — exact #8 ordinary staged run plus edited-cwd refusal; all three reads/digests and source-mutation markers are asserted.
3. `lean_version_only_bound_plan_cannot_certify` — exact #9, including both `--version` and `-version` constructor and hand-edited runner cases.
4. `lake_absolute_executable_has_executable_role` — exact #38, plus malformed/missing/extra `env` and driver/cardinality mismatch cases. The final operand must be a contained non-option `.lean` path and the substituted validator must identify the specific staged module; include option-shaped module, renamed `--version`, reserved project-file and ancestor-conflict refusals.
5. `relative_temp_directory_yields_absolute_snapshot` — exact #31 in an isolated child, with actual absolute read path and cleanup. A NONEXISTENT NON-UTF-8 TMPDIR produces exactly `snapshot path is not valid UTF-8` with no probe/check marker and no created path; an existing non-UTF-8 directory and a valid-but-missing directory remain separate controls.
6. `nested_layout_root_is_used_for_plan_and_execution` — exact #32 plus outside-root, ParentDir, absolute-edited-input and dry/write parity cases.
7. `non_utf8_snapshot_refusal_has_documented_string_boundary` — public pre-spawn Failure, exact stderr, no spawn/residue; private artifact helper test separately covers `ArtifactError::NonUtf8Path`. Documentation check is classified separately from executable mutants.
8. `final_decision_after_expiry_is_a_failure` — private controlled clock at before/at/after boundaries with exact status, bytes, digest, truncation, exit and trust outcomes on the real result path after final classification/cache construction, plus a scheduling-gap assertion of the exact original probe deadline and a post-substitution seam proving probe occurred but checker did not run.
9. `finished_pipe_after_exit_check` — private deterministic stream test: finish within budget, cross deadline, next wait returns false; the old mutant fails.
10. `every_admitted_and_refused_argument_production_is_pinned` — exact table for SMT/Kani/Direct/LakeEnv original and substituted arguments, selector identity, executable forms, default-deny cases and typed constructor/runner errors. Existing extra-file assertions migrate without weakening.
11. `every_exit_cleans_only_owned_paths` — successful creation followed by controlled write/staging failure, probe expiry, spawn failure, timeout and normal completion; overlapping identical Lake runs, non-owned collisions, recursive cleanup and source preservation.
12. `subsequent_run_rejects_each_changed_source_input_before_probe` — module, lakefile and toolchain varied independently, with mutation verified and no probe marker.

## File list

- `karpal-verify/src/runner.rs` — exact original/execution validators, retained bytes, separate probe/check staging, absolute paths, original deadline/final decision and private tests.
- `karpal-verify/src/command.rs` — `lean_in_project`, driver/selector binding fields/accessors, constructor validation and `UnsupportedArguments`.
- `karpal-verify/src/artifact.rs` — containment validation, BOTH writers use `lean_in_project`, driver/selector binding and private path-helper test.
- `karpal-verify/tests/invocation_authority.rs` — new public tests.
- `karpal-verify/tests/{snapshots,deadlines,runner_policy,session_ci,plan_binding,paths}.rs` — admitted-option and owned-path/layout/deadline expectation updates only.

Out of scope: U24 receipt types, U25 report algebra, U27 parser grammar/depth, U28/U29/U30 implementation except forced integration, CHANGELOG and API map.

## Mutants (matched controls green; named test failure or documented claim check)

- `smt_extra_option_accepted`, `kani_selector_missing`, `kani_selector_duplicate`, `kani_selector_option_shaped`, `kani_selector_changed`, `lean_version_allowed`, `lake_extra_env_accepted`, `driver_shape_mismatch_accepted` — original-production tests fail before probe/spawn.
- `execution_args_not_revalidated` — the dedicated post-substitution seam proves probe occurred and checker did not; original-plan tests are not the oracle.
- `lake_option_shaped_module_accepted`, `lake_non_lean_operand_accepted`, `lake_reserved_project_file_conflict` — final-operand and reserved-path tests fail before probe/spawn.
- `lake_outside_root_accepted`, `lake_parent_component_accepted`, `lake_absolute_edited_input_reconstructed`, `ordered_input_digest_swapped`, `dry_write_plans_diverge` — containment tests fail.
- `probe_uses_check_root`, `stage_reopens_source`, `toolchain_not_staged`, `lakefile_not_staged`, `stage_before_probe`, `subsequent_source_not_rehashed` — tests 2/12 fail with markers and exact bytes.
- `relative_tmp_not_absolutized`, `project_guard_installed_late`, `snapshot_guard_installed_late`, `recursive_cleanup_removes_nonowned` — test 5/11 fail in isolated children.
- `final_deadline_check_removed`, `probe_reconstructs_deadline`, `stream_wait_checks_done_before_expiry` — test 8's exact original-probe-deadline and post-classification/post-cache hooks plus test 9 fail deterministically; a final-clock-only check is not accepted as proof for the probe mutant.
- `non_utf8_claimed_as_artifact_error` — a documentation-only check, classified separately, never counted as an executable test-kill.

Compile failures and anchor misses are separate. Any survivor needs an in-domain witness or path-by-path equivalence argument.

## Completion gates

Use fresh `target/gates/u26-<attempt>` labels, complete logs and producer-owned exit lines:

1. `cargo test -p karpal-verify`.
2. Runner suites `snapshots`, `deadlines`, `runner_policy` three times.
3. `cargo test -p karpal-verify --features amari`.
4. `cargo test -p karpal-verify --no-default-features --features alloc --lib`.
5. `cargo test -p karpal-verify --doc`.
6. `cargo clippy -p karpal-verify --all-targets --all-features -- -D warnings`.
7. `cargo clippy -p karpal-verify --lib --no-default-features -- -D warnings`.
8. `cargo fmt --all --check`.
9. `cargo test --workspace`.
10. `cargo clippy -p karpal-schubert-types --lib -- -D warnings`.
11. `cargo build --no-default-features -p karpal-verify`.

Regression tests require RED→GREEN; existing controls are green-before/green-after. Fixtures only with provider binaries unavailable. Every gate log must include its own producer-recorded `name exit=<rc>` line (fmt included); the gate directory alone is not evidence. The implementer runs NO git commands and leaves dirty. The orchestrator performs spec/quality reviews, adapted replay, independent mutations and integrated gates, and alone records final SHA/commit/merge.

## Report

Per finding and review addition: exact argument table; containment/probe/check evidence; cleanup and deadline determinism; #33 claim correction; mutation classifications; all 11 exits and totals; files touched; ambiguities. U24 consumes the explicit internal success-path invariant: original bound plan retained, exact role grammar validated, retained bytes staged, no truncation/expiry, and a genuine checking outcome. Unbound executions never receive that authority; binding absence is reported before `NotChecking`.
