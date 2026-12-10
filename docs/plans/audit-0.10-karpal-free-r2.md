# Review Contract — Audit: `karpal-free`, round 2 (convergence)

> **Historical record.** Premises below were later refuted — see `audit-0.10-karpal-free-r3.md`. Do not read as current. (Specifically: this contract asserted the `OptionF` `ap` corner "fails"; it does not.)

**Round:** 2 of ≤12 · **Dispatch class:** Review (floor gpt-6.1-sol) · **Record:** PR #188 (thread) — *contract originally said `report-only`; rounds 2–6 were posted to the thread retrospectively on 2026-12-10. `report-only` is for pre-PR reviews; this branch had an open PR throughout.*
**Target:** `/home/lucien/working/industrial-algebra/Karpal`, branch `chore/audit-karpal-free` at HEAD `93aae0f`. **Diff vs develop:** 20 files, +2741/−247 — 4 commits (plans + units 1–3).
**Settled — do NOT re-raise:** the r1 baseline findings F1–F12 (all dispositioned on the PR); the operator decision *make the claims true in code*, and its stated limit — F2 (Codensity) and F5 (Cofree) are **claim corrections**, resolved as redesigns-not-audit-fixes; the r1 construction table's lawfulness grids.

## Purpose

Convergence over **three units of a kind this audit hasn't seen**: unit 1 **changed library logic** (Yoneda's representation, FreeAlt's tree, Density's internals); unit 2 corrected claims; unit 3 added 1373 lines of defining-law properties. Round 1 found six claims the code didn't keep. This round asks whether the code now keeps the claims, whether the corrected claims are **true**, and whether the new properties **say what they claim**.

## Claims under scrutiny

### Unit 1 — code (`7394684`)
- **U1-a (F1) — Yoneda fuses, and is still Yoneda.** `COUNT == 1` for 3 chained maps (probed). **Derive** the Yoneda-lemma laws for the new `Yoneda<F, A, B>`: `lift(fa).lower() == fa` and `fmap(y, h).lower() == F::fmap(y.lower(), h)`. **Then the question the fusion fix raises:** the new representation is Coyoneda's shape. Coyoneda needs no `Functor` bound at `lift`; Yoneda requires it. Is the `Functor` bound doing *any work* now — is there a law Yoneda satisfies that Coyoneda doesn't, or are they now the same type with a stricter bound? If the latter, the doc's "the benefit over Coyoneda is the same fusion with the stronger guarantee" (unit 1's wording) is **vacuous** — a P3 at least. Probe: can any property distinguish `Yoneda<OptionF, A, B>` from `Coyoneda<OptionF, A, B>` observationally?
- **U1-b (F3) — FreeAlt `ap`.** Read the `ProductNode` retract: `F::ap(ff.retract(), fa.retract())`. The doc says for `VecF` this is the distributive product and for `OptionF` it is **not** distributive in the `f₁`-present/`a₁`-absent corner. **Probe exactly that corner** on `OptionF`: `ap(alt(lift_f(Some(f)), lift_f(Some(g))), alt(lift_f(None), lift_f(Some(a))))` — what does the distributive law predict, what does `retract` give, and does the doc's caveat name it precisely? Then: is `FreeAlt` still **honestly** "a free Alternative" if its `ap` doesn't distribute over `alt` on `OptionF`? (A free `Alternative` *must* satisfy `ap` distributes over `alt` — it's an Alternative law.) If the `OptionF` instance isn't a lawful `Alternative` target, the right claim is "free Alternative **for targets that are**" — check the doc says so.
- **U1-c (F7) — Density.** Unit 1 reported the `extend` mutation space **empty** (observationally equivalent). The doc on the public type now says so and names `duplicate_over_vector_source` as the test with teeth. **Verify that test's teeth**: mutate `duplicate` to rebuild at a *different* source (e.g. `lift(vec![source_product], …)` instead of the original source) → must fail. 3 runs. Then: with `Rc`-shared internals, is `Density` still `Send`/`Sync`-irrelevant (it wasn't before — `Box<dyn Fn>`), or did `Rc` *add* a `!Send` that wasn't there? (`Box<dyn Fn>` is already `!Send` without `+ Send`; confirm no regression.)
- **U1-d (F4).** Five "GAT limitation" claims replaced. **Each replacement must be TRUE**: (i) the HKT marker with threaded parameters actually compiles — build all five markers in scratch; (ii) the stated *real* reason (`Functor`'s closure lifetime) is accurate — try `impl Functor for YonedaMarker<F>` and confirm it's the `'static` on `f` that blocks, not something else.

### Unit 2 — claims (`6c206b2`)
- **U2-a (F2) — Codensity.** The public doc says every value lowers to `F::pure(a)` and `Codensity<OptionF, A>` cannot stand for `None`. **Probe**: build 5 different terms (nested `chain`, `fmap` over `chain`, depth 4) and confirm every `to_monad()` is `Some(_)` — and that `codensity_cannot_hold_an_effect` actually tests a *representative* set, not 3 trivial terms. Then the hard question: is "the pure-and-bind fragment" the **right** characterization, or is it still too generous? (Does `chain` ever get applied to a non-pure continuation's result in a way that could introduce an effect? Reason from `to_monad`'s impl.)
- **U2-b (F5) — Cofree strictness.** The `#[ignore]`d test overflows (134). The doc says "every `Cofree` value is finite." **True for all three instances?** `OptionF`/`VecF` are finite by type; `IdentityF` — `Cofree<IdentityF, A>` is a *type* that, if a value existed, would be infinite. Can a value be constructed *at all* (via `new`, not `unfold`)? (`new(a, IdentityF(a))` — does that typecheck? `tail: Box<IdentityF::Of<Cofree<IdentityF, A>>> = Box<Cofree<…>>` — you'd need a `Cofree` to build one. Chicken-and-egg — confirm `Cofree<IdentityF, A>` is **uninhabited** by construction, not just by `unfold`.)
- **U2-c (F6).** Both doctests **run and assert** (2 passed). Read them: do they assert something a broken impl would fail, or just "it compiles"?
- **U2-d.** `ran.rs`'s `# Relationship to Codensity` was rewritten **off-plan** (the implementer's call). Read the new paragraph: is it true and consistent with `codensity.rs`'s corrected doc?
- **U2-e.** The crate doc's `# What's here and what isn't` — does every line match the module docs it summarizes?

### Unit 3 — tests (`93aae0f`)
- **U3-a — the 12-law table, spot-audited.** The implementer reported every law ✅ on a ≥2×≥2 grid. **Pick 4 constructions and read their properties line by line**: does each proptest assert **exactly** the equation it's named for, with **independent** interpreters (not two aliases)? Especially `day` — the "independence" test: does swapping left/right actually change the result *because* the NTs differ, or because of value asymmetry?
- **U3-b — the M2 blind spot, closed.** `ap_node_law_over_*` reach `ApNode` via `lift_f(effectful).fmap(boxed_fn) → ap`. **Confirm** the path: does `ap(pure(f), x)` really short-circuit to `FmapNode`, and does the new test's route *not*? Read `free_ap.rs`'s `ap`.
- **U3-c — three ill-typed mutants.** The implementer reports M3/M4/M5 literal forms are ill-typed. **Confirm** (try to compile them). Then confirm each relative (M3′/M4′/M5′) is killed 3/3, cache cleared.
- **U3-d — interpreter independence.** The implementer added 5 NTs beyond the plan's 5 ("so every instance has ≥2 *independent* interpreters rather than two aliases"). **Verify independence** for each pair used: `OptionToVec` vs `OptionDropAllToVec` — different on `Some`? `VecReverse` vs `VecToFirst` — obviously. Any pair that agrees on all generated inputs is a disguised single interpreter.

## Fresh pass — the real job

Over the cumulative diff, what r1 and three units missed. Especially:
- **The `Yoneda` break**: `Yoneda<F, A>` → `Yoneda<F, A, B>`. Grep the **entire workspace** (crates, `book/`, `book-ja/`, `docs/`, READMEs) for the old 2-param form. The implementer said `book/src` + `book-ja/src` still show it (ambiguity #8 of unit 2) — **quantify**: how many sites, and is the published book now wrong about a type that changed?
- The **`FreeAlt` tree restructure** — a public type's private representation changed from `Vec<FreeAp>` to a dyn tree. `count_alternatives`/`count_effects` were redefined for products. Are the new definitions **documented** and **consistent** (`|ff|·|fa|` and Σ-per-pair)? Any public behavior that changed silently?
- **`Density`'s `Rc`**: `Density<W, A>` was `Box<dyn DensityDyn>`; now `Rc`-shared cells. Is `Density` still usable from multiple threads *where it was before*? (It wasn't — `Box<dyn Fn>` is `!Send`. Confirm no NEW `!Send`/`!Sync` that matters.)
- Any **doc statement** in the 20-file diff false about the code beneath it (P1 — R5-1). The corrected claims are the most likely place.

## Verification instructions

Read-only main tree (on the branch at `93aae0f`); scratch copies under `/tmp`. **Delete `proptest-regressions/` before every mutation run.** Gates: 217/2/214; clippy all-targets 0; `-D missing-docs` 0; fmt; workspace 1414; discovery `--features lonis` 150.

## Output format

Findings **P1/P2/P3**. U1-a needs the **Yoneda-vs-Coyoneda distinguishability verdict**. U1-b needs the **OptionF corner probe** and the honesty verdict on "free Alternative". U2-b needs the **inhabitation argument**. U3-d needs the **independence table**. **Convergence verdict** final line: `CONVERGED` (zero P1/P2) or `NOT CONVERGED` (list). Rule-7 footer.
