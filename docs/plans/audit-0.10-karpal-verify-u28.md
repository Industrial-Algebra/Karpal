# Plan r2 — karpal-verify unit U28: Lean identity, precedence and sorts (R5 #14–16, #22–23)

Unit of `audit-0.10-karpal-verify-r5-fix-round.md`. Independent Wave A work with U29/U30. Base: current `chore/audit-karpal-verify` (code `ad9b993`). Worktree `/home/lucien/worktrees/Karpal/verify-u28`, branch `verify-u28`.

**Revision note.** Independent contract review found nine defects in r1: lossy Lean identifier escaping, incomplete Bool-data rules, unsound `Real → Rat`, premise-binder capture, automatic/explicit alias ambiguity, missing list-export signature checks, incorrect physical metadata spans, weak grouping oracles and a non-isolated deep mutant. This r2 removes redundant automatic aliases and narrows the supported domain instead of adding more special cases.

## Oracle (binding)

From `/tmp/verify-r5-astra-evidence/{r5.rs,focus.rs}`, `/tmp/verify-r5-orchestrator-evidence/` and the independent U28 contract-review evidence `/tmp/verify-u28-cr.A8uxxR/`:

- #14: `a-b`/`a+b` collapse through `sym_a_b`; explicit duplicate aliases and binder capture also create reflexivity.
- #15: `And(false, Implies(false,false))` must remain `(False ∧ (False → False))`, not `False ∧ False → False`.
- #16: closed `1 - 2 = 0` must retain `Int`, not Nat-default truncated subtraction.
- #22: `a-b`/`a+b` theorem declarations and metadata must be distinct and associated with the correct physical lines.
- #23: Bool definitions/arguments require `true`/`false`, not Prop `True`/`False`.
- Contract-review additions: `x»` versus `x_`, `h1` premise capture, Real arithmetic whose rational approximation changes truth, undeclared Named sorts, list-export `k : Int` versus `k : Bool`, and three-theorem span drift are all in scope as the same finding classes.

After U28, emitted Lean identity is injective over an explicitly admitted domain; unrepresentable cases fail typedly. No external Lean is run; semantic claims are checked from generated source and the reference evaluator.

## Design (binding)

### 1. Supported sorts and non-lossy identifier domain

Preflight every declaration in every exported obligation before writing source:

- Support `Sort::Int` and `Sort::Bool` only. `Sort::Real` and `Sort::Named(_)` return `UnsupportedExport { backend: "lean", .. }`, including declarations unused by the conclusion. Do not translate mathematical Real to Rat and do not assume a Named type exists in the Lean environment. Existing validator `SortMismatch` errors remain unchanged and occur before export rendering.
- Lean source names are admitted only when nonempty, not `_`, and contain no `»`, NUL, CR, LF or other control character. These cases return `UnsupportedExport`; never replace `»` with `_` or perform another lossy escape.
- `render_identifier` emits `«raw»` for EVERY admitted user identifier. There is NO bare-identifier or keyword allowlist, so lexical keywords (including `match`, `have`, `nomatch`, `letI`, `initialize`, `try`, and all current/future parser keywords) cannot leak through incomplete recognition. Quoting fixes lexical syntax only: it does NOT prevent capture of emitted semantic built-ins. `True`, `False`, `Bool`, `Int`, `Rat`, `Prop`, `Type`, `Sort`, `_root_` and every other built-in/reserved reference emitted by the renderer are REFUSED in user binding positions (variables, parameters, symbols, aliases, theorem bases and module names), not merely quoted. Raw `x_` and rejected `x»` can no longer collide; `1law` and `match` have valid quoted forms, while `False` is a typed refusal.
- Collision keys include BOTH the raw source name and its rendered form. Distinct admitted raw names must not share a rendered identifier. Alias inputs are raw names, not prequoted Lean syntax: an alias containing `«`/`»` is refused.

### 2. Phase-specific theorem, definition and premise allocation

Use one module allocator with reserved+allocated sets and two operations: `allocate_definition(prefix)` → `<prefix>__d<N>` and `allocate_base(base)` → base if free else `base__d<N>`.

Phases, in order:

1. Reserve module raw/rendered identity, every variable/symbol/parameter raw/rendered identity, and every validated explicit alias raw/rendered identity. Do NOT pre-reserve sanitized theorem bases.
2. Allocate RAW theorem bases in obligation order from `sanitize(obligation.name)` (empty or `_` becomes `theorem`). Append every suffix to the raw base and render only the completed identifier. Keep the raw allocated identifier in `LeanTheorem.theorem_name`; source declarations use `render_identifier(theorem_name)` and `witness_ref` renders BOTH the raw `LeanExport.module_name` component and theorem component. Thus `1law` plus a definition allocates raw `1law__d0` before rendering, and a module witness for raw `1law` and raw theorem `foo` is `«1law».«foo»`, never `1law.foo`.
3. Allocate private definitions as raw `<allocated theorem>__d<N>`, skipping every earlier reservation, allocated theorem and explicit alias; render the completed raw definition once at emission.
4. Allocate each premise binder as a raw name with `allocate_base("h{index}")` against actual variables, symbols, aliases and theorem names. Use the allocated name in that premise header; retain `h1` only when free. Premise order and proposition content are unchanged.

Required exact collision example: `a-b` with a private definition followed by `a+b`, absent other reservations, yields theorem names `a_b`, `a_b__d0` and first definition `a_b__d1`. If an explicit alias already occupies `a_b__d1`, the definition is `a_b__d2`.

### 3. No automatic aliases; strict explicit aliases

`LeanPrelude::for_obligations` no longer creates automatic aliases. Opaque `a-b` and `a+b` are declared directly by their distinct non-lossy rendered names (`«a-b»`, `«a+b»`), so `sym_a_b` cannot collapse or capture them. `LeanPrelude::symbol_name` resolves a validated explicit alias when present, otherwise `render_identifier(target)`.

At `render_export`, before allocation/emission:

- Reject one alias naming two different targets with `DuplicateDeclaration { name: alias }`.
- Reject self-alias (`k := k`), prequoted/control-containing aliases, alias collisions with module user identifiers/binders, and aliases whose target is absent from the obligations, using the appropriate existing `DuplicateDeclaration` or `UnsupportedExport` typed error.
- Preserve the U18 defined-only explicit-prelude behavior: a present target used only by a generated private definition is accepted but emits NO abbrev. An alias for an emitted opaque declaration follows that declaration. Never emit an alias for a generated definition.
- Alias declarations and every reference apply `render_identifier` to the completed raw alias, including non-simple aliases; `LeanNames::function_name` resolves the validated/allocated raw alias map consistently.
- Keep `LeanExport.module_name` raw, render namespace/module names through the same safe `render_identifier`, and render that raw component again in `witness_ref`; reserve module identity against theorem/alias collisions on every facade.

### 4. Cross-obligation signature consistency

Before list/module export, compare all uses of each raw symbol name across obligations. Inconsistent opaque parameter/result signatures return `InconsistentSymbol { name }`, matching bundle validation. An opaque declaration in one obligation and a generated private definition of the same raw name in another is also refused; per-obligation private definitions remain independent when every use is defined, even if bodies differ. Run this check on automatic and explicit list facades, not only `ObligationBundle` export.

### 5. Exhaustive Prop/Data rendering rules

Rendering stays iterative and carries an expected context plus separate variable and symbol-signature environments. A definition body's variable environment contains its OWN parameters, not theorem variables.

- **Prop** (conclusion and premises):
  - Bool literals → `True`/`False`.
  - `Eq`, `And`, `Or`, `Not`, `Implies` emit proposition forms with exactly one outer pair per compound node. Empty And/Or retain `True`/`False`; singleton And/Or emit only their child (with the child's own required grouping).
  - Bool variables and Bool-returning applications used as propositions emit `(<term> = true)`.
  - Int terms used directly as propositions are typed errors.
- **Data(Bool)** (Bool definition bodies, equality operands and application arguments):
  - Bool literals → `true`/`false`; Bool variables/applications render at their declared type with arguments checked recursively.
  - `Eq`, `And`, `Or`, `Not`, `Implies` are refused in EVERY Data(Bool) position with `UnsupportedExport`, including nested equality operands and application arguments. No implicit decision procedure is invented.
  - Arithmetic is a sort error/typed refusal.
- **Data(Int)**:
  - Int literals → `(<n> : Int)`; Int variables/applications and fully grouped arithmetic recurse with Int operands. Proposition forms are refused.
- Equality operands use their inferred common data sort. Application arguments use the resolved symbol's parameter sorts; the application result uses its declared result sort. A definition body uses its declared result sort. Any mismatch or missing signature is a typed error.

The #23 result is a Bool definition returning `true`, called with `false`, and converted at the theorem boundary as `((«pred__d0» false) = true)` (allocated prefix may differ). The #18 Lean shapes `eq(implies(...), ...)` and `p(eq(...))` are refused rather than emitted ambiguously.

### 6. Exact physical metadata spans and single-line source metadata

Imports are a SEPARATE external-module-path grammar, not user identifiers to quote as one component. Accept a dotted path only when every component is nonempty, not `_` or `_root_`, matches `[A-Za-z_][A-Za-z0-9_']*`, and contains no quote/control/whitespace character. Emit the validated raw dotted path (for example `Mathlib` or `Init.Data.List.Basic`); never quote the entire path as one identifier. Reject empty components, `_root_`, prequoted forms and all other shapes with `UnsupportedExport`. Reject CR/LF in every source-comment input (`property` and the origin summary components) before emission; do not silently flatten structured metadata. Preserve the original structured values independently. Build the output by physical lines: extend the line vector with `theorem_text.lines()` rather than pushing a multiline theorem as one element. Compute 1-indexed start/end spans after definitions and before the following blank line. `declaration_start_line`/`end_line` must identify the actual theorem header and its `sorry` line for every theorem, including definition-bearing cases. Preserve the existing single-theorem manifest golden except intentional source grouping/type changes.

## Tests (regressions RED first; existing controls green-before/green-after)

Create `karpal-verify/tests/lean_soundness.rs` with public-API tests:

1. `opaque_names_do_not_collapse_or_capture_through_automatic_aliases` — exact #14 `a-b`/`a+b`: distinct direct declarations and equality sides; no automatic abbrev. Binder `sym_a_b` no longer captures either symbol.
2. `lean_identifier_domain_is_non_lossy_and_keyword_safe` — independently cover variables, definition parameters, opaque names, explicit aliases, theorem bases and module names: `x»`, `_` and `_root_` are typed refusals; `x_` is accepted including as an actual theorem name and emitted/witnessed as `«x_»`; `1law` and `match` use quoted forms in BOTH actual theorem-variable binding and reference positions as well as the other positions; `have`, `show`, `from`, `suffices`, `unsafe`, `noncomputable`, `nomatch`, `haveI`, `letI`, `initialize`, `include`, `omit`, `try`, `catch`, `finally`, `break` and `continue` are also quoted in binding and reference positions. EVERY admitted ordinary identifier is quoted, so these are representative rather than an allowlist. `False`, `True`, `Bool`, `Int`, `Prop` and an alias spelled `«s»` are refused as specified. The `False : Bool` case must demonstrate capture prevention by typed refusal, NOT merely guillemets. Include keyword theorem prefixes with definitions and quoted raw module witnesses/manifests.
3. `explicit_alias_rules_are_total` — duplicate alias/target conflict, self-alias, absent target, binder/module collision and prequoted alias all fail as specified. The U18 defined-only explicit prelude succeeds with no abbrev; an opaque alias follows its declaration.
4. `module_names_and_every_list_facade_use_the_same_identity_rules` — a colliding module name cannot silently capture an alias/theorem; `Lean4::export_module`, `export_module_with_prelude`, `export` and `export_with_prelude` agree.
5. `list_exports_reject_inconsistent_opaque_signatures` — incompatible result sort, parameter sort and parameter arity return `InconsistentSymbol` on automatic and explicit list facades; a compatible repeated opaque declaration remains accepted. Mixed opaque/defined uses of one raw name are refused in BOTH orders. Two per-obligation private definitions with the same raw name and different bodies remain independent.
6. `theorem_names_witnesses_and_physical_spans_are_exact` — use SEPARATE allocation and metadata fixtures; the metadata fixture must be independent of allocation fixtures. For BOTH non-alias and displaced-alias variants, associate every original obligation, allocated theorem and witness with its own physical header and `sorry` line (including `«M».«a_b__d2»` for `a*b`). Two theorems `a-b`/`a+b` yield `a_b`, `a_b__d0` and first definition `a_b__d1`; with a present distinct opaque alias target occupying `a_b__d1`, the definition is `a_b__d2`. Three theorems `a-b`/`a+b`/`a*b` yield `a_b`, `a_b__d0`, `a_b__d1` and first definition `a_b__d2`; with that alias, the third theorem is `a_b__d2` and the first definition `a_b__d3`. Assert original obligation association, witness refs and every physical header/proof span, including multiline origin/property and import refusal cases. Import tests also pin accepted raw dotted paths, empty components, prequoted paths and `_root_` components.
7. `premise_binders_are_allocated_against_actual_names` — Int variable and opaque `h1` cases with later premises: no duplicate `h1` binder; allocated premise names are fresh and premises/conclusion remain unchanged semantically.
8. `compound_terms_have_exactly_one_outer_group` — exact #15 and nested Eq/And/Or/Not/Implies strings, not merely balanced parentheses. Pin empty and singleton And/Or. Include `(False ∧ (False → False))` and forbid the old string.
9. `proposition_forms_are_refused_in_every_bool_data_position` — `eq(implies(false,false),false)`, `p(eq(0,1))` for `p : Bool → Bool`, and the same forms in a Bool definition return `UnsupportedExport`. Cover ALL FIVE constructors `Eq`, `And`, `Or`, `Not`, `Implies`, on BOTH equality sides and as a nested application argument. Accepted Prop grouping tests remain separate.
10. `bool_data_and_prop_boundaries_are_explicit` — #23 plus Bool variable, zero-arity Bool application, parameter-returning definition, nested application and premise controls. Assert `:= true`, `false` arguments and `(... = true)` only at Prop boundaries; own-parameter lookup cannot capture a theorem variable.
11. `closed_integer_arithmetic_cannot_default_to_nat` — #16 plus open Int variables and Neg/Add/Mul: all numerals have `: Int`; old `(1 - 2) = 0` is absent.
12. `real_and_named_sorts_are_refused_reachably` — Real arithmetic without literals and Named declarations (including declaration-only cases) return `UnsupportedExport`; `eq(x:Real, int(0))` keeps the validator's existing `SortMismatch`, not a renderer error.
13. `u18_name_and_explicit_prelude_controls_remain_strong` — binder shadowing, duplicate mangling and reserved-name controls remain. Migrate the existing positive automatic opaque-alias controls (`tests/lean_emission.rs` and the `src/lean.rs` unit test) to `export_with_prelude` with the SAME explicit `sym_a_b` / `sym_combine_op` aliases, preserving every declaration-before-abbrev, target and application assertion. Separately assert automatic exports contain direct quoted references and zero aliases. The U18 parser may strip EXACTLY ONE new outer equality pair before its existing distinct-side assertions; keep `(1 : Int)` and the defined-only explicit-prelude no-abbrev control.
14. `deep_rendering_is_subprocess_isolated` — a named parent test runs a deep renderer case in a child process and asserts successful child completion; a recursive-mutant abort is reported by the parent, not allowed to kill the whole suite. Existing 2,048-addition/65,535-negation cases are green-before/green-after controls.
15. `control_character_manifest_round_trip_and_cr_origin_refusal` — expose a test under EXACTLY this selectable name in `tests/json_validity.rs`. Preserve the existing control-containing obligation name and every manifest/report JSON round-trip assertion, supplying a SAFE origin for that successful artifact fixture so it tests JSON escaping rather than multiline comments. The separately selectable test uses an otherwise ordinary obligation with CR in `origin.item_path` and asserts `UnsupportedExport { backend: "lean", .. }`. Do not weaken the control-character name or manifest assertions.

Update exact source expectations in `src/lean.rs`, `tests/lean_emission.rs`, `tests/export_ordering.rs`, `tests/export_golden.rs` and `tests/golden/*.lean` for intentional identity/grouping/Int changes. Do not weaken assertions or delete U18 controls. The R5 explicit-duplicate probe must be adapted to EXPECT `DuplicateDeclaration`, not unwrap and panic before later cases.

## File list

In scope:

- `karpal-verify/src/lean.rs`.
- `karpal-verify/src/export.rs` — expectation-only test migrations for quoted witnesses; production changes ONLY if needed to route one list-facade through the shared preflight, with no API redesign.
- `karpal-verify/src/report.rs` and `karpal-verify/src/session.rs` — expectation-only test migrations for quoted witnesses/module identities; preserve every diagnostic fixture and do not change report/session logic.
- `karpal-verify/tests/scoping.rs` — expectation-only quoted-identifier migrations; preserve every declaration/validation assertion.
- `karpal-verify/tests/lean_soundness.rs` — new, including the subprocess harness.
- `karpal-verify/tests/{lean_emission,export_ordering,export_golden}.rs` — exact expectation updates, the permitted U18 equality-pair parser adjustment, and the explicit-prelude migration of positive automatic-alias controls authorized in test 13.
- `karpal-verify/tests/json_validity.rs` — ONLY the safe-origin fixture migration and separate CR-origin typed-refusal regression in test 15; preserve every control-character JSON assertion.
- `karpal-verify/tests/plan_binding.rs` — ONLY rename the true/false bundle Lean module labels `"True"`/`"False"` to `"TrueGoal"`/`"FalseGoal"` so this existing extra-file-argument test respects the built-in module-name refusal without changing any other assertion.
- `karpal-verify/tests/golden/*.lean` — exact renderer regeneration.
- `karpal-verify/tests/golden/*.{json,md}` — exact regeneration for quoted witnesses/module identities and any changed artifact digest; U29 later applies only its Kani-cell changes on top.

Out of scope: artifact/runner/report code, SMT/Kani files, `obligation.rs`, `tests/common/mod.rs`, CHANGELOG and API map. Report any other failure rather than editing it.

## Mutants (matched controls green; named test failure or parent-reported child abort)

- `lossy_guillemet_escape`, `keyword_emitted_bare`, `leading_digit_theorem_bare`, `bool_builtin_merely_quoted` — identifier tests 1–4 fail; the last MUST distinguish refusal from adding guillemets.
- `suffix_appended_after_rendering`, `raw_module_witness_not_rendered`, `explicit_alias_not_rendered` — test 2 and quoted-witness/non-simple-alias checks fail.
- `automatic_alias_restored`, `explicit_duplicate_alias_accepted`, `explicit_binder_collision_accepted`, `explicit_self_alias_accepted`, `explicit_absent_target_accepted`, `defined_only_alias_emitted` — alias tests 1/3 fail.
- `theorem_bases_pre_reserved`, `definition_ignores_second_theorem`, `definition_ignores_third_theorem`, `definition_ignores_explicit_alias`, `premise_binder_reused` — allocation tests 6–7 fail on the SEPARATE two-/three-theorem fixtures.
- `list_opaque_signature_check_removed` — incompatible result, parameter-sort and arity cases in test 5 kill the mutant; the compatible repeated-opaque case must remain green as a positive control.
- `opaque_defined_cross_use_allowed` — mixed opaque/defined same-name inputs in BOTH orders in test 5 fail.
- `metadata_multiline_theorem_counted_once`, `metadata_original_obligation_misassociated`, `multiline_origin_accepted`, `multiline_import_accepted` — test 6 fails.
- `eq_outer_parens_removed`, `and_child_parens_removed`, `implies_outer_parens_removed`, `or_child_parens_removed`, `not_operand_not_grouped`, `empty_singleton_semantics_changed` — test 8 fails on exact strings.
- `bool_data_accepts_eq`, `bool_data_accepts_and`, `bool_data_accepts_or`, `bool_data_accepts_not`, `bool_data_accepts_implies`, `bool_data_accepts_nested_application_prop`, `bool_literal_rendered_as_prop`, `bool_argument_rendered_as_prop`, `bool_prop_conversion_removed`, `definition_uses_theorem_variable_env` — tests 9–10 fail on all five constructors, both equality sides and nested application arguments.
- `int_annotations_removed`, `real_rendered_as_rat`, `named_sort_emitted_undeclared` — tests 11–12 fail.
- `recursive_context_rendering_reintroduced` — parent test 14 reports child abort (classify separately from an ordinary named assertion failure).

Compile failures and anchor misses are separate. A survivor needs an in-domain distinguishing input or a written path-by-path equivalence argument.

## Completion gates

Use fresh `target/gates/u28-<attempt>` labels, advancing `<attempt>` on every retry. Each gate returns the producer's own status and prints its own exit line.

bash -c 'set +e; G=target/gates/u28-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify > "$G/test.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[|panicked" "$G/test.log" | tail -25; echo "test.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u28-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --features amari > "$G/test-amari.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-amari.log" | tail -10; echo "test-amari.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u28-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --no-default-features --features alloc --lib > "$G/test-alloc.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-alloc.log" | tail -5; echo "test-alloc.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u28-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --doc > "$G/test-doc.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-doc.log" | tail -5; echo "test-doc.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u28-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo clippy -p karpal-verify --all-targets --all-features -- -D warnings > "$G/clippy.log" 2>&1; rc=$?; grep -E "^(error|warning)" "$G/clippy.log" | head -10; echo "clippy.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u28-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo clippy -p karpal-verify --lib --no-default-features -- -D warnings > "$G/clippy-nodef.log" 2>&1; rc=$?; grep -E "^(error|warning)" "$G/clippy-nodef.log" | head -10; echo "clippy-nodef.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u28-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo fmt --all --check > "$G/fmt.log" 2>&1; rc=$?; tail -5 "$G/fmt.log"; echo "fmt.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u28-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test --workspace > "$G/test-workspace.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-workspace.log" | awk "/test result/ {p+=\$4; f+=\$6} /FAILED|error\[/ {print} END {print \"workspace passed=\" p \" failed=\" f}"; echo "test-workspace.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u28-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo build --no-default-features -p karpal-verify > "$G/build-nodef.log" 2>&1; rc=$?; tail -5 "$G/build-nodef.log"; echo "build-nodef.log exit=$rc"; exit $rc'

Regression tests require RED→GREEN; existing valid/deep controls are green-before/green-after. The implementer moment runs NO git commands and leaves changes dirty. The orchestrator performs spec review, code-quality review, adapted R5 oracle replay, independent mutations and integrated merge gates before committing and merging `--no-ff`.

## Report

Per finding and contract-review addition: RED→GREEN tests and exact source before/after; ordinary-name compatibility; metadata spans; golden diff summary; mutation classifications; nine exit lines and totals; files touched; ambiguities. The orchestrator alone records final SHA and handles commit/merge. No external provers are run.
