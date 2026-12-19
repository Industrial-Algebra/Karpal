# Plan — U37: SMT named-sort semantics (R7 #1)

Unit of the R7 fix round. Base: current `chore/audit-karpal-verify` after R7 contract `42a80237d890221227b10927bd6c444cd02fc22a`. Worktree `/home/lucien/worktrees/Karpal/verify-u37`, branch `verify-u37`.

## Binding oracle

`Sort::Named("Bool")` and `Sort::Bool` currently produce byte-identical scripts for `x=y ∨ y=z ∨ z=x`. The reference evaluator finds `(0,1,2)` for the named carrier but `Ok(true)` for Bool. This is a semantic collision, not just a missing declaration.

Every named sort must have a deterministic declared SMT identifier disjoint from all built-in sort names. Built-in `Bool`, `Int`, and `Real` output remains byte-identical. No external prover.

## Required design

1. Render each `Sort::Named(name)` through an injective deterministic allocated identifier such as `karpal_sort__{name}` passed through the existing injective SMT identifier renderer. `Named("Bool")`, `Named("Int")`, and `Named("Real")` must never render as their built-in counterparts.
2. Emit `(declare-sort <allocated-name> 0)` exactly once per distinct named sort before variable/function declarations, in deterministic first-use order. Cover variables, constants, function parameters/results and definitions. `Named("T")` must therefore be both allocated and declared.
3. Preserve ordinary built-in-only SMT scripts byte-for-byte, metadata safety, identifier quoting, collision checks, definitions and assumption/conclusion ordering.
4. No API signature change is intended. Any new helper remains private or `pub(crate)` and is recorded in U40.

## Tests (write first)

Add focused SMT tests recording RED→GREEN:

- exact R7 named-Bool script differs from built-in Bool and no longer uses built-in `Bool` for the named carrier;
- `Named("Bool")`, `Named("Int")`, `Named("Real")`, and ordinary `Named("T")` each have exactly one declaration and all variable/function uses select the allocated name;
- first-use declaration order and duplicate elimination across variables, parameters, results and definitions;
- quoted/punctuation named sorts remain injective and declarations match uses;
- built-in-only scripts retain their pre-change bytes; valid existing controls stay green.

A reference semantic control must show the named carrier is not assigned Bool's truth semantics; do not invoke an external solver.

## Files

- `karpal-verify/src/smt.rs`
- focused SMT tests (prefer `karpal-verify/tests/smt_emission.rs`; existing unit tests only if needed)
- U40 evidence records only after merge

## Mutants (matched controls green)

- `named_sort_rendered_as_builtin` — R7 byte-identical collision returns.
- `named_sort_declaration_removed` — allocated use remains but declaration disappears.
- `named_sort_declarations_duplicated` — repeated use emits duplicate declarations.
- `named_sort_declaration_order_nondeterministic` — first-use ordering changes.
- `builtin_script_changed` — ordinary built-in output differs.

Compile failures and anchor misses are separate; survivors need an in-domain witness or equivalence proof.

## Gates

Fresh `target/gates/u37-<attempt>`: full default/amari/alloc/doc/workspace tests, runner suites three times, all-feature/no-default/alloc-only Clippy, fmt, Schubert Clippy, no-default build and focused SMT tests. Implementer runs no git commands and leaves dirty. Orchestrator owns reviews, mutations, integrated merge gates, commit/merge/push and disposition.
