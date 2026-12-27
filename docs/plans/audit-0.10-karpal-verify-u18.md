# Plan — karpal-verify unit U18: Lean and Kani emission (crate 10, R4 fixes for P1 #9; P2 #22, #23, #24, #25)

Unit of `audit-0.10-karpal-verify-plan.md`. Fixes R4 findings 9, 22, 23, 24, 25 (report https://github.com/Industrial-Algebra/Karpal/pull/194#issuecomment-7759245180, triage https://github.com/Industrial-Algebra/Karpal/pull/194#issuecomment-7759356667) and their CHANGELOG lines. Base: `de5465c` (code identical to `98abe9b`). Runs in parallel with U19 (`obligation.rs`), U20 (`trust.rs`, `gpu.rs`, other tests) and U23 (`CHANGELOG.md`) on disjoint files.

## Oracle (binding)

The reviewer's probe, replayed against **your** HEAD: from a scratch `git worktree add --detach /tmp/u18-scratch <your HEAD>` run `bash /tmp/verify-r4-astra-evidence/probe.sh` (it prints its `results.XXXXXX` directory first). Baseline at `98abe9b` (`/tmp/verify-r4-astra-evidence/results.Ul2aK3/`):

- `lean capture Ok(()) model=Err("assignment {\"demo__k\": Int(0)} violates conclusion …")` — the obligation `k = demo__k` is false at 0, yet the exported theorem is `theorem demo (demo__k : Int) : demo__k = demo__k := by` — the binder shadows the generated private definition (R4 #9).
- `lean duplicate defs Ok(()) ["private def a__b__c : Int := 1", "private def a__b__c : Int := 1"]` — `(a, b__c)` and `(a__b, c)` mangle to the same name (R4 #9).
- `lean duplicate bundle Err(DuplicateDeclaration { name: "demo" }) facade=Ok(()) facade_structured=Ok(()) free=Err(…)` (R4 #22).
- `abbrev sym_a_b := «a-b»` emitted with no declaration of `«a-b»` in the module (`special`, R4 #23).
- `const_ref 1`, `predicate 1`, `arith_var 1` (rustc rejects the emitted harness: E0425, E0308, E0282); control `arithmetic ok` (R4 #24, #25). The emitted sources are `results.*/{const_ref,predicate,arith_var}.rs`.

After this unit: `lean capture` prints a theorem whose two sides are **distinct** names (the binder and a generated definition that no binder can shadow); `lean duplicate defs` prints two **distinct** definition lines; `facade=Err(DuplicateDeclaration …) facade_structured=Err(…)`; `special` emits no `abbrev` for a name the module does not declare; `const_ref ok`, `predicate ok`, `arith_var ok` and `arithmetic ok`.

## Operator directives (binding)

- **Names are allocated, not guessed.** Every identifier a generated module gives a meaning to is reserved before any generated name is chosen; generated names are injective in what they denote and never equal a reserved name. A collision is impossible by construction, not by validation.
- **An emission that cannot be compiled by its backend is refused, not emitted.** Kani export returns a typed error for a term, sort or shape it cannot render; it never emits a harness it knows will not compile.
- Breaking API changes are acceptable and get a `CHANGELOG.md` line. Never weaken an assertion, never disable a test, never add a fixture that skips silently.

## Starting point (read at `98abe9b`; verify each line before relying on it)

- `karpal-verify/src/lean.rs:350–389`, `:478–515`: definitions are emitted as `private def <theorem>__<symbol>` (U12) before the theorem header; the theorem's quantified variables come straight from the obligation's declarations, so a variable named `<theorem>__<symbol>` shadows the definition; the mangling `<theorem>__<sanitized symbol>` is not injective (`a` + `b__c` vs `a__b` + `c`).
- `src/lean.rs:91–108`, `:329–349`, `:380–389`: automatic aliases `abbrev sym_<name> := <name>` are emitted for declared symbols including mangled local definitions, before the definition exists.
- `src/lean.rs:272–285`, `:304–313` and `src/export.rs:30–41`: `Lean4::export_bundle` and `Lean4::export_bundle_structured` call per-obligation exporters without `bundle.validate()`; `export_lean_bundle` (the free function) validates.
- `src/kani.rs:107–127`, `:140–153`, `:152–160`, `:218–260` (U12): dependency-ordered `let`s are emitted **inside** each harness function, so a file-level `fn <harness>__<symbol>` cannot see them; type annotations are rendered for integer literals only (`(…i64)`), so `f(x: Int): Bool` becomes `-> i64` and `let x = kani::any(); x.checked_add(…)` has no receiver type.
- The reviewer's Kani shim (`probe.sh`) replaces `#[kani::proof]` and the `kani::` plumbing only; `results.Ul2aK3/arithmetic.rs` is the all-literal control that compiles and runs.

## Design (binding)

### 1. Module-wide name allocation (`lean.rs`)

A `NameAllocator` per exported module (or per bundle export): the reserved set contains every identifier the module binds or references with a meaning — theorem names, each theorem's binders and parameters, declared symbols (also reachable through aliases), harness/proof names, and the aliases themselves. Generated names are then allocated fresh and injectively: private definitions as `<theorem>__d<N>` with a trailing comment `-- <theorem>__d<N> = <symbol name>`, skipping anything reserved (so a user variable literally named `demo__d0` pushes the allocator to `demo__d1`). Two different `(theorem, symbol)` pairs never share a name. Aliases (`abbrev sym_<name> := <name>`) are emitted **only** for names the module declares under exactly that name, in dependency order, and never for generated local definitions.

### 2. Bundle facades validate (`export.rs`, `lean.rs`)

`Lean4::export_bundle` and `Lean4::export_bundle_structured` call `bundle.validate()` first and return the `ObligationError` (the same path `export_lean_bundle` takes). Audit the other `export.rs` facades (SMT, Kani) for the same gap and route them through validation if they skip it — state what you found.

### 3. Kani emission (`kani.rs`)

- Dependencies are visible to every use: dependency bodies are emitted at file scope (dependency order preserved) — e.g. as `fn <harness>__dep__<index>` functions referenced by the harness functions that need them — or passed explicitly as arguments; a harness function never declares a dependency another file-level function reads.
- Types follow the declared sorts: every quantified variable is bound with its declared Rust type (`let x: i64 = kani::any();` for `Sort::Int`, `bool` for `Sort::Bool`); every declared predicate/application is rendered as a typed function item (`fn f(x: i64) -> bool`) or a typed closure; arithmetic and comparison operands carry receiver types where inference cannot.
- Unsupported shapes are refused with a new `ObligationError::UnsupportedExport { backend: &'static str, reason: String }` (CHANGELOG line): a sort with no Rust rendering, an application whose declared signature is not first-order over supported sorts, or any term the renderer cannot type. The export never emits a harness known not to compile.
- The W4 example and the U12 `expression.rs` compile test must keep compiling.

### 4. Tests (by name; through the public API, compiled with rustc against the reviewer's Kani shim — copy the shim from `/tmp/verify-r4-astra-evidence/probe.sh` into a test helper under `tests/common/`)

In `karpal-verify/tests/lean_emission.rs` (new):
1. `a_binder_cannot_shadow_a_generated_definition` — the `k := 1`, `demo__k : Int`, `k = demo__k` obligation (as in the probe): the emitted theorem's statement has two distinct identifiers, neither binder equals any generated definition name, and the module compiles as text (no Lean run; assert the emitted lines).
2. `generated_definition_names_are_injective` — definitions `(a, b__c)` and `(a__b, c)` in one theorem produce two distinct names; `(a, b)` twice produces one.
3. `generated_names_skip_every_reserved_name` — a theorem whose binders are `demo__d0`, `demo__d1` gets definitions named beyond them.
4. `aliases_reference_only_emitted_definitions` — the `a-b := 1` case (`special`): no `abbrev` names a symbol the module does not declare; every `abbrev` follows the definition it aliases.
5. `lean4_bundle_facades_validate` — a bundle with a duplicate obligation name: `Lean4::export_bundle`, `Lean4::export_bundle_structured` and `export_lean_bundle` all return `Err(DuplicateDeclaration { name })`.

In `karpal-verify/tests/kani_emission.rs` (new):
6. `functions_see_their_constant_dependencies` — the `const_ref` obligation (`f(x) = k; k = 1; f(0) = 1`): the emitted file compiles with rustc + shim.
7. `predicates_and_variables_are_typed` — the `predicate` (`f(x:Int):Bool`) and `arith_var` (`let x = any(); x.checked_add(…)`) obligations: the emitted file compiles and runs with the shim.
8. `unsupported_shapes_are_refused_typedly` — an obligation over a sort the renderer does not support (state which) → `Err(UnsupportedExport { backend: "kani", .. })`, nothing written.
9. `the_w4_example_still_compiles` — the existing `law_semantics.rs::the_generated_kani_expression_compiles` keeps passing (do not edit it; it is U12's).

### 5. CHANGELOG

One line each under `[Unreleased]` → `### Changed (0.10 audit)`: generated Lean definition names are allocated module-wide (`<theorem>__d<N>`, injective, never shadowed — breaking for anyone matching the old `<theorem>__<symbol>` names); aliases only for emitted definitions; `Lean4::export_bundle{,_structured}` validate; Kani dependencies at file scope and typed variables/predicates; `ObligationError::UnsupportedExport` is new (breaking: new variant); refused Kani shapes. **U23 edits the same section in parallel** — keep your lines in ONE contiguous block immediately after the last existing `karpal-verify —` bullet of the section and tell the orchestrator the line range.

## File list

In scope: `karpal-verify/src/{lean,kani,export}.rs`, `karpal-verify/src/obligation.rs` (**only** the `ObligationError::UnsupportedExport` variant, its `Display` and docs — U19 owns the rest of that file; coordinate by keeping your edit to the error enum block), `karpal-verify/tests/lean_emission.rs`, `karpal-verify/tests/kani_emission.rs` (new), `karpal-verify/tests/common/mod.rs` (**only** adding the Kani shim helper — U20 owns the evaluator in that file; append a separate module at the end), `karpal-verify/tests/golden/*.lean` and `tests/export_golden.rs` (**only** to regenerate for the new naming — the diff must be exactly the renamed definitions), `karpal-verify/tests/export_ordering.rs` (only assertions on generated definition names), `CHANGELOG.md` (your block).

Out of scope: everything else. If a file outside the list breaks, do not edit it — report the file, line and error verbatim.

## Mutants (each must die by test; a compile failure is not a kill)

`allocator_ignores_binders` (reserved set omits binders), `allocator_not_injective` (index dropped), `alias_before_definition`, `alias_for_mangled_definition`, `facade_skips_validation`, `facade_structured_skips_validation`, `kani_dependency_harness_local` (`let`s back inside the harness), `kani_untyped_variable`, `kani_untyped_predicate`, `kani_unsupported_sort_emitted` (refusal removed).

## Completion gates (one per tool call, exactly as written; `<attempt>` = `u18-<N>`, advanced on every retry)

bash -c 'set +e; G=target/gates/u18-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify > "$G/test.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[|panicked" "$G/test.log" | tail -25; echo "test.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u18-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --features amari > "$G/test-amari.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-amari.log" | tail -10; echo "test-amari.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u18-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --no-default-features --features alloc --lib > "$G/test-alloc.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-alloc.log" | tail -5; echo "test-alloc.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u18-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --doc > "$G/test-doc.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-doc.log" | tail -5; echo "test-doc.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u18-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo clippy -p karpal-verify --all-targets --all-features -- -D warnings > "$G/clippy.log" 2>&1; rc=$?; grep -E "^(error|warning)" "$G/clippy.log" | head -10; echo "clippy.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u18-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo clippy -p karpal-verify --lib --no-default-features -- -D warnings > "$G/clippy-nodef.log" 2>&1; rc=$?; grep -E "^(error|warning)" "$G/clippy-nodef.log" | head -10; echo "clippy-nodef.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u18-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo fmt --all --check > "$G/fmt.log" 2>&1; rc=$?; tail -5 "$G/fmt.log"; echo "fmt.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u18-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test --workspace > "$G/test-workspace.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-workspace.log" | awk "/test result/ {p+=\$4; f+=\$6} /FAILED|error\[/ {print} END {print \"workspace passed=\" p \" failed=\" f}"; echo "test-workspace.log exit=$rc"; exit $rc'

The commit is made only after all eight echoed exit lines read `0`.

## Report

Per finding (9, 22, 23, 24, 25): the tests that pin it and the oracle line that flipped (paste the before/after `probe.log` lines and the `const_ref/predicate/arith_var` results); the export.rs facade audit result; mutation result as test-kills vs compile-kills vs survivors with the killing test; the eight exit lines with the workspace count; the final SHA and the `ls-remote` confirmation; your CHANGELOG block's line range; the golden diff summary; any file outside the File list that broke (verbatim).
