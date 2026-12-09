# Review Contract — Audit: `karpal-profunctor`, round 4 (convergence)

**Round:** 4 of ≤12 · **Dispatch class:** Review (floor gpt-6.1-sol) · **Record:** `report-only`
**Target:** `/home/lucien/working/industrial-algebra/Karpal`, branch `chore/audit-karpal-profunctor` at HEAD `4b0eec7`. **This round scrutinizes unit 3** (`git show 4b0eec7` — `strong.rs` only, doc comments + `law_tests`). Cumulative: 14 files, +1378/−2 over develop.
**Settled — do NOT re-raise:** the instances are lawful; every law except dinaturality was verified in r3 (unit coherence derived; traversal identity per representation correct; naturality form identified; composition holds); the coherence precondition; r2's 30 ✓/~ tests.

## Purpose

Convergence. Unit 3 fixed the dinaturality type reversal with a **heterogeneous** test (`C = i16`, `C' = i32`) — the first test in this audit whose *types* are load-bearing rather than just its assertions. This round checks that the heterogeneity is real, that the fix is the *right* equation (derived, not merely compiling), and that nothing else in `strong.rs` shifted.

## Claims under scrutiny (`4b0eec7`)

- **U3-a — the dinaturality equation is the RIGHT law, derived.** For a strong profunctor, `first: P[A,B] → P[A×C, B×C]` is natural in `(A,B)` and dinatural in `C`. **Derive the dinaturality square** from the type of `first` as a family indexed by `C`: the two composites `P[A,B] → P[A×C, B×C']` — (i) `first_{C'}` then `lmap(id×h)`, (ii) `first_C` then `rmap(id×h)` — must agree. Confirm the written equation (`lmap(|(a,c)| (a,h(c)), first(p)) == rmap(|(b,c)| (b,h(c)), first(p))`, left `first` at `C'`, right at `C`) is exactly that square. State the typing of each side explicitly.
- **U3-b — the heterogeneity is real.** Read `fnp_first_untouched_context`: the two `first` turbofish at `i32` and `i16`. **Swap them in a scratch copy → must fail E0308.** (The implementer and the orchestrator both did this; do it a third time and paste the error.) Then confirm `forget_first_untouched_context` is **also** heterogeneous — the implementer had to choose explicit `lmap`/`rmap` type args because `ForgetF`'s covariant side is phantom (ambiguity #1). Are those args correct, i.e. is the ForgetF test instantiating the *same* square at the *same* `i16`/`i32`, or did the phantom-ness let a reversed assignment slip through? **Swap its `first` turbofish too → must fail to compile.** If it compiles, the ForgetF test is not pinning the types and that's a finding.
- **U3-c — the mutant, both ways.** `first(p)(a,c) = (p(a)+c, c)`: at `i16/i32` the mutant **cannot be instantiated** (compile rejection); at `i32/i32` it's runtime-rejected 3/3 (`(-10,1)` vs `(-11,1)`). Reproduce the runtime half (3 runs, cache cleared). Then: is there a mutant that **does** instantiate at `i16/i32` AND breaks dinaturality? (It would need to corrupt the context in a way that commutes with `h` on both sides — e.g. return a *constant* context: `first(p)(a,_) = (p(a), Default)`. Does the heterogeneous test catch that? It should: `lmap(id×h, first_{C'})` would give `(p(a), const)` and `rmap(id×h, first_C)` would give `(p(a), h(const))` — unequal unless `h(const) == const`. **Probe it.** Report whether this is caught, and at compile or runtime.)
- **U3-d — the relabel is honest.** `fnp_first_preserves_context`'s doc now says it's a direct assertion, not a specialization. Confirm the body still asserts what the new comment says (context unchanged AND focus context-independent). Confirm the old false label appears nowhere in the file.
- **U3-e — nothing else moved.** `git show 4b0eec7 --stat` is `strong.rs` only. Read the full diff: every non-test hunk is the one doc bullet; every test hunk is the two tests + one doc comment. No library line. Confirm `cargo fmt` didn't rewrap anything semantic.

## Fresh pass (light — one file, one small commit)

Anything in `4b0eec7` that isn't what it claims. Then one question the three audits have earned: **read all 15 `# Laws` bullets across the four traits once more as a mathematician, not as a checker** — is there any bullet whose *statement* is still imprecise enough that a reader would instantiate it wrongly? (R3-1 was one. Are there others of the same shape — two types mentioned where the assignment could be reversed, or a "composed with" whose order is ambiguous?) Name any you find with the precise ambiguity; if none, say so.

## Verification instructions

Read-only main tree (on the branch at `4b0eec7`); scratch copies under `/tmp`. **Delete `proptest-regressions/` before every mutation run.** Gates: 56/6/56; clippy 0; `-D missing-docs` 0; fmt; workspace 1343; discovery `--features lonis` 150.

## Output format

Findings **P1/P2/P3**. U3-a needs the **typing of each side**. U3-b needs the **E0308 text for both swaps** (FnP and ForgetF). U3-c needs the **constant-context mutant result**. **Convergence verdict** final line: `CONVERGED` (zero P1/P2) or `NOT CONVERGED` (list). Rule-7 footer.
