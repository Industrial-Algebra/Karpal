# Review Contract — Audit: `karpal-free`, round 3

> **Historical record.** Premises below were later refuted — see `audit-0.10-karpal-free-r4.md`. Do not read as current. (Specifically: this contract treated `A: 'static` on the struct as a pure design choice cleared by deleting it; removing it also breaks the constructors, so the bound is load-bearing.)

**Round:** 3 of ≤12 · **Dispatch class:** Review (floor gpt-6.1-sol) · **Record:** PR #188 (thread) — *contract originally said `report-only`; rounds 2–6 were posted to the thread retrospectively on 2026-12-10. `report-only` is for pre-PR reviews; this branch had an open PR throughout.*
**Target:** `/home/lucien/working/industrial-algebra/Karpal`, branch `chore/audit-karpal-free` at HEAD `5595aeb`. **Diff vs develop:** 26 files, +3412/−310 — 8 commits.
**Settled — do NOT re-raise:** r1's F1–F12 dispositions; r2's R2-1…R2-9 as *findings* (all fixed in unit 4 — **verify the fixes**, don't re-raise them); F2/F5 as claim corrections by operator decision; the construction-table lawfulness grids.

## Why this round is different

Round 2 found that **the orchestrator's own "fix" was false in six files** (R2-1) and that **two of the orchestrator's contract predictions were refuted** (the OptionF corner doesn't fail; FreeF's `Functor` instance already exists). Unit 4's doctrine was *"no sentence ships unless the thing it describes was compiled or executed, evidence pasted."* **This round's job is to check that doctrine was actually honored** — every corrected claim in unit 4 is a candidate for a false claim about the code, and the ones written with the most confidence are the most likely.

## Part A — Unit 4's corrections, adversarially

For each: **re-derive, then mutate.** Don't check that the new text is plausible; check that the *old* text couldn't be re-substituted without the cited evidence failing.

- **A1 — the six marker notes (R2-1).** Each now cites two error codes: E0310 (unbounded) and E0276 (bounded), with the parenthetical *"E0276 is what a user of this crate sees; from inside the crate the same line reports E0310."* **Verify both halves from both vantage points** — an in-tree `examples/` or `tests/` file AND a scratch crate with path deps — for all six markers. The parenthetical is a claim about *compiler behavior*; if it's wrong for any marker, that's a P1. Also: the mechanism sentence ("each struct declares `A: 'static` on its own parameter, forced by an unbounded `Box<dyn Fn(..) -> A>`") — **is it true for `Density`?** Its note says `dyn DensityDyn<W, A>`. And for `FreeAlt` — does it store a `Box<dyn Fn(..) -> A>` **at all**, or a `Box<dyn AltNodeDyn<F, A>>`? Read the representation for each of the six and confirm the named cause is the actual cause.
- **A2 — Yoneda (R2-4, R2-9).** "`lift` stores the identity and never calls `F::fmap`" — counted (0 calls). **Verify the count yourself** with a Counting functor, and verify `lower` is exactly 1. Then the hard part: the doc now says the type is "a base-type-indexed fusion representation `(F<B>, B → A)`, the same shape as `Coyoneda`" and that the bound is "a capability restriction." **Is there ANY public-API difference between `Yoneda<OptionF, A, B>` and `Coyoneda<OptionF, A, B>` besides the bound's placement?** (Method sets, `Clone`/`Debug` impls, `Send`/`Sync`, the `'static` on `fmap`'s closure.) If one has an impl the other lacks, "the same shape" is incomplete. List the impls for both.
- **A3 — Codensity (R2-5).** `∀R. (A → F R) → F R` — the doc now says this "is the `G = H = F` instance of `Ran::run_ran`". **Check that against `ran.rs`'s actual `run_ran` signature**, not against the doc comment on line 37. Is the correspondence exact, or does `Ran::run_ran` have a different parameter order/bounds?
- **A4 — FreeAlt (R2-6).** The doc's corrected claim: the per-branch equation holds "only when each branch yields ≤ 1 element." **Try to break that boundary.** `OptionF` with `None` on the *function* side; `VecF` with an *empty* branch (`lift_f(vec![])`) on either side; a two-level `alt` (`alt(alt(f1,f2), f3)`). Does `retract(ap(ff, fa)) == F::ap(ff.retract(), fa.retract())` survive all of them (it's the definition — it should)? Does the per-branch form fail anywhere the doc says it holds? **Report the exact boundary.**
- **A5 — Density (R2-2).** The new proptest `extend_calls_k_exactly_once_per_extract` — **is the counter placed so it counts what the name says?** Read it: does it count calls to `k` at `extend` time (should be 0), per `extract` (should be 1), and does `duplicate` interfere? Mutate: `k` called zero times → must fail; `k` called at `extend` time (eagerly) → must fail. Both 3 runs, cache cleared. And the renamed test `duplicate_then_extract_twice_yields_the_extracted_value` — does the doc still anywhere call it "with teeth"?
- **A6 — Cofree (R2-3).** The `compile_fail` doctest passes — **confirm it fails for E0308 on `new(1, 2)`**, not for a missing import or a typo (a `compile_fail` doctest passes on *any* error). Extract the body and compile it. Then the doc's boundary: "a strict tail makes infinite structures impossible **only when `F::Of<T>` is itself strict in `T`**" — **is `Option<T>` strict in `T`?** (It's a sum with a `None` arm; `T` is only evaluated when `Some`.) Is `Vec<T>`? Is the sentence true, or does the real condition involve *productivity* rather than strictness? Probe: a thunk-shaped `F` whose thunk **diverges** (`fn() -> T { loop {} }`) — can a `Cofree` be *built* over it? Can it be *observed*? State the real condition.
- **A7 — Day (R2-8).** The deterministic witness `fb=[1,2], gc=[3,4]` → `[24,14]` vs `[24,23]`. **Recompute both by hand** from `run_day`'s body with `VecReverse`/`VecTail` — does the test assert the *right* two vectors, or two vectors that happen to differ?

## Part B — Part A's doctrine applied to the **books** (R2-7)

The mdBooks are **published** and now carry corrected signatures. Every Rust block in `book/src/reference/free-constructions.md` and its Japanese twin that *looks* executable: **extract and compile it.** The implementer compiled one example ("asserts `Some("val=84")`"). Compile the rest. A published book with a non-compiling example was F6's P1; the books were fixed for *arity* — were they fixed for *truth*? The Japanese text must say what the English says — pick three corrected paragraphs and compare.

## Part C — Fresh pass

Over the cumulative 26-file diff, with the specific blindness this audit has shown (**claims about code, written from a model of the code rather than the code**):
- `CHANGELOG.md`'s `[Unreleased]` block: **every bullet is a claim about a change.** Verify each against the diff — especially "the three `thread_local!`-based map-fusion tests are `std`-only" (are they?), "`Density` now uses `Rc` internally" (does it — and was `Rc` there before?), "`FreeAlt::ap` added … cartesian product kept as a single lazy node" (R2-6 just showed "cartesian product" is the wrong frame — does the CHANGELOG still say it?).
- `README.md`: type-table arities, the Cofree row, "every module requires `std` or `alloc`."
- Any sentence in the diff of the form "X is the only Y" / "always" / "never" / "cannot" — grep for them; each is a universal claim and this audit has falsified six of them.

## Verification

Read-only main tree at `5595aeb`; scratch under `/tmp`. Delete `proptest-regressions/` before every mutation run. Gates: 221/2/218; clippy 0; `-D missing-docs` 0; fmt; workspace 1418; discovery-lonis 150; both `mdbook build`s clean.

## Output

P1/P2/P3 with locations. **A1 needs the six-marker two-vantage table.** **A2 needs the impl-list for both types.** **A4 needs the exact boundary.** **A6 needs the real condition.** **Part B needs the compiled-blocks table.** Final line: `CONVERGED` (zero P1/P2) or `NOT CONVERGED` (list). Rule-7 footer.
