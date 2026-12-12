# Review Contract — Audit: `karpal-optics`, round 1

**Round:** 1 of ≤12 · **Dispatch class:** Review (floor gpt-6.1-sol) · **Record:** PR #189 (`chore/audit-karpal-optics` → `develop`) — findings post as one round comment per round (findings table with Reproduced / Disposition columns) **as each round lands, before the next dispatch**; the reviewer's ambiguity footer is posted verbatim. (Ritual: `docs/plans/audit-0.10-REVIEW-LOOP-RITUAL.md`.)
**Target:** `/home/lucien/working/industrial-algebra/Karpal`, branch `chore/audit-karpal-optics` at develop `7bbd428` (crate 5 of the 0.10 audit; after core #184, algebra #186, profunctor #187, free #188). Crate: `karpal-optics` — **1764 lines, 10 files**: `optic`, `iso`, `lens`, `prism`, `traversal`, `fold`, `getter`, `setter`, `review`, `lib`. Depends on `karpal-core` + `karpal-profunctor` only.
**Baseline (measured):** 72 tests pass (0 under any other configuration — the crate has **no features**: `cargo metadata` reports `features: {}`); rustdoc `-D missing-docs` **37 primary errors** (19 methods, 9 modules, 8 associated fns, 1 crate) + 1 terminal; clippy `--all-targets -D warnings` **2 errors, both in test code** (`approx_constant` 3.14; dead field `y`); fmt clean.

## Why this crate is weighted differently

**Every public item is load-bearing twice.** `karpal-std` re-exports the entire surface verbatim (`karpal-std/src/lib.rs:63–71`, nine module paths + `{Prism, SimplePrism}` from the crate root; `:204 pub use karpal_optics`; README:40; two doc examples at `:234`, `:240`). The only external IA consumer, **Orlando**, pins crates.io `karpal-optics = "0.2"` and re-exports `{Getter, Review, Setter}` (`Orlando/src/lib.rs:145`) with **zero call sites** — it has its own prism in `src/optics.rs`. `karpal-discovery` indexes one concept (`data/concepts.toml:859–869`, `symbol_refs = ["karpal-optics::Optic"]`); its goldens index nothing from optics (verified: no golden contains the string). The books (EN+JA) carry five pages of optics prose.

**Operator directive (2026-12-10): breaking API changes are acceptable — what matters is that the category theory is right — and every breaking change must be accounted for in a document so downstream IA consumers can fast-follow.** That document is `docs/MIGRATION-0.10-karpal-optics.md` (draft in this PR).

## What the survey found — and the shape it predicts

The first four crates had lawful code with missing or wrong *statements*. `karpal-free` had six claims the code did not keep. **Optics is a third category: the categorical content is mostly right, but the family is not what its own documentation says it is, and its defining obligations are not stated where they bind.** Concretely:

- The primary type is named for a representation it does not use, by its own doc's account two paragraphs later.
- The family is advertised as closed under composition; **half of it has no `then`**, and every composed variant is a dead end.
- The one law that makes a `(get_all, modify_all)` pair *a* traversal — and not two unrelated functions — is stated precisely one crate over, on `Traversing::wander`, and nowhere on the type that stores that pair as permanent fields.
- The feature guide says this crate is `no_std` (core only). It is a std crate with `std::rc::Rc` in two files.

## Orchestrator's pre-findings — CONFIRM OR REFUTE by exact reproduction

Each was reproduced by the orchestrator before being written here. **Do not adopt any on my say-so.** Several could be wrong.

### P1 — false categorical claims on the primary types

**F1 (P1) — `Lens` is "van Laarhoven–style". It is not.**
`karpal-optics/src/lens.rs:78`: *"A van Laarhoven–style lens encoded with getter/setter function pointers."* Copied verbatim into `book/src/reference/optics.md:130` and `book-ja/src/reference/optics.md:130`. The struct stores `getter: fn(&S) -> A`, `setter: fn(S, B) -> T` — a **concrete get/set lens**. A van Laarhoven lens is `∀F. Functor F ⇒ (A → F B) → S → F T`. What `Lens::transform` provides is the **profunctor** representation, `P<A,B> → P<S,T>` for `P: Strong` — a third thing, and its own doc (`lens.rs:192`) says *"This is the key operation that connects concrete lenses to the profunctor hierarchy."* The README table lists `Lens`'s constraint as `Strong` — the profunctor encoding, again not van Laarhoven. **Three accounts of one type, in its own documentation.**

**F2 (P1) — "All optics support composition." Half do not.**
`karpal-optics/README.md:182`. Measured: `then` exists on `Lens`, `ComposedLens`, `Traversal`, `Fold`, `Getter`. It does **not** exist on `Prism`, `Iso`, `Setter`, `Review`, `ComposedTraversal`, `ComposedFold`, `ComposedGetter`. There is no cross-family `then`: the commonest real composition — a lens into a prism (`company.ceo.name._Some`) — is reachable only as `lens.to_traversal().then(prism.to_traversal())`, and the result cannot be composed further. Book EN `optics.md:18` / JA `:18`: *"every Iso can be used as a Lens or Prism"* — **there is no `Iso::to_prism`** (grep: zero hits in the crate). `optics.md:341` documents the no-`transform` on `ComposedLens` as a known limitation with a workaround; nothing says so for `ComposedTraversal` (no `then`, no `transform`, no `to_fold`).

**F3 (P1) — the feature guide says this is a `no_std` crate. It is a std crate.**
`book/src/guide/feature-flags.md:46`: `| karpal-optics | ✅ | ✅ | ✅ | Lens, Prism, composition |` under the columns `no_std (core only) | alloc | std`. Also `:3` *"Each crate supports `std` and `alloc` feature gates"*; root `README.md:14` *"…all with `no_std` support"*; `book/src/introduction.md:20` and `book-ja/src/introduction.md:20` *"All with `no_std` support"* directly beneath a list naming "Profunctor optics". Evidence: `cargo metadata` → `features: {}`; `use std::rc::Rc` at `lens.rs:4` and `traversal.rs:6`; with the dependencies' `std` features turned off (scratch only), `cargo build -p karpal-optics --target aarch64-unknown-none` fails with **116 errors across all 8 non-`lib` source files** (prism 32, traversal 25, lens 21, fold 18, setter 8, iso 7, getter 3, optic 2) — `karpal_profunctor::Traversing` is itself alloc-gated. Positive control: `cargo build -p karpal-core -p karpal-profunctor --no-default-features --target aarch64-unknown-none` → **0 errors**. The root README's own line 40 **correctly omits** optics from its no_std list — the repo contradicts itself. The guide's footer says CI verifies the table; CI builds **2 of 15 rows**.

### P1/P2 — laws: false completeness and absence

**F4 (P1) — `Traversal`'s stated laws admit non-traversals.**
Book `optics.md:772+` and the tests state two laws, both about `over`: Identity and Composition. The representation (`traversal.rs:11–16`) is **two independent `Rc<dyn Fn>` closures**: `get_all: &S → Vec<A>` and `modify_all: S → (A → B) → T`. Nothing in the type, its docs, its tests, or the book says they are **one traversal observed twice**. `karpal-profunctor/src/traversing.rs` states it exactly, on `wander`: *"`get_all(&s)` enumerates exactly the foci that `modify_all(s, k)` updates, in the same order and multiplicity, for every `s` … an incoherent pair is a caller bug"* — and gives the failure (`get_all = |_| vec![]` with a `modify_all` that maps everything: `FnP::wander` updates all, `ForgetF::wander` summarizes nothing). **The optic that makes that pair permanent says nothing.** A pair satisfying Identity + Composition for `modify_all` with an arbitrary `get_all` passes both stated laws. *The missing law is an existence statement (∃ a residual/shape `X` with `S ≅ X × [A]`…) presented as coherence between the two observers.* Verify: construct an incoherent `Traversal`, show it passes `traversal_identity_law` and `traversal_composition_law`'s forms, and that `transform::<FnP>` and `transform::<ForgetF>` disagree.

**F5 (P2) — `Setter` states half its laws.** Book `optics.md` Setter §Laws: Identity only. A setter is an action of the monoid `(A→A, ∘, id)` on `S`; the homomorphism conditions are Identity **and Composition** (`over(over(s,f),g) == over(s, g∘f)`). Neither book nor `setter.rs` tests state the second. (`traversal.rs:241` tests Composition for `Traversal`; nothing does for `Setter`.)

**F6 (P2) — no public optic type states its laws in code.** `Iso`, `Lens`, `Prism`, `Traversal`, `Setter`, `Fold`, `Getter`, `Review`: laws live in test comments and the EN book only. The JA book has no Laws sections for Iso/Lens/Prism at all. (Free-audit defining-laws unit, again.)

### P1/P2 — false API and examples in the book

**F7 (P1) — the introduction calls a method that does not exist.** `book/src/introduction.md:35–40` and `book-ja/src/introduction.md:40`: `let street_lens = address_lens.compose(street_name_lens);` — there is no `compose` on any optic (`then`). E0599. On the book's **introduction page**, in a ```rust fence (mdBook renders a run button).

**F8 (P2) — runnable-labelled book fences that do not compile.** rustdoc doctest survey of the ten optics-related pages (EN+JA) via `#[doc = include_str!]`: **108 fences, 25 pass, 83 fail.** EN `reference/optics.md`: 46 plain ```rust fences, **31 fail** — API listings written as code (`impl … { pub fn …; }`, 9× "associated function without body"), continuation snippets referencing earlier-fence values (`lens`, `prism`, `trav`, `iso`, `Person`, `Shape`), a `Rc` without import. EN `examples/domain-model-optics.md`: 9 fences, **8 fail** (out-of-fence `order`/`orders`/`Transaction`, missing `SimpleLens`/`FnP`/`SimplePrism` imports). EN `introduction.md`: 2/2 fail. Same class as free F6/R3-1; same remedy (opt-out schematics, standalone-runnable examples, guard). Fences needing other crates (`karpal_diagram`, `Semigroup`, `OptionF` as iterator) are **not** judged here — they belong to those crates' audits.

### P2 — API restriction without cause (removal probes)

**F9 (P2) — `S: Clone` is required by three methods that never clone — and it gates `Lens::transform`.** Removal probe (delete the bound, `cargo build` + `cargo test --no-run`): `Iso::over` **compiles**; `Lens::over` and `ComposedLens::over` **compile**. Because `Lens::transform` was placed in the same `impl<S: Clone, …>` block (`lens.rs:184`), **the profunctor encoding of a lens is unavailable for a non-`Clone` source for no reason.** Non-breaking to fix.

**F10 (P2) — every `'static` bound is real, and none is explained.** Removal table (below): all 19 `'static` where-clauses are load-bearing (E0309 *"the parameter type `X` may not live long enough"*). Two causes, uniformly: (a) `transform` — the trait method's own bounds (`Profunctor::dimap`: `A, B`; `Strong::first`/`Choice::right`: all three; `Traversing::wander`: all four); (b) `then`/`to_*` — the boxed closure **captures a `fn` pointer whose signature mentions the parameter** (so "`fn` pointers are always `'static`" is false at the type level). Not one method doc says which. `book-ja/src/reference/optics.md:159` states the effect as if it were the rule: *"すべての型パラメータが `'static` である必要がある"*.

```
probe                                      compiles without the bound?   compiler names
Iso::over            [-S:Clone]            YES
Lens::over+transform [-S:Clone]            YES      ← transform ungated too
ComposedLens::over   [-S:Clone]            YES
Iso::transform       [-S,-T]               NO       S,T      (dimap bounds A,B itself)
Iso::to_fold         [-S,-A]               NO       A,S
Iso::to_lens         [-S,-T,-A,-B]         NO       A,B,S,T
Iso::to_setter       [-S,-T,-A,-B]         NO       A,B,S,T
Iso::to_traversal    [-S,-T,-A,-B]         NO       A,B,S,T
Lens::then           [-S,-T,-A,-B,-X,-Y]   NO       A,B,S,T,X,Y   (captures fn ptrs only)
ComposedLens::then   [-S,-T,-X,-Y,-U,-V]   NO       S,T,U,V,X,Y
Lens::to_setter      [-S,-T,-A,-B]         NO       A,B,S,T
Lens::to_traversal   [-S,-T,-A,-B]         NO       A,B,S,T
Lens::to_fold        [-S,-A]               NO       A,S
Prism::preview       [-S:Clone]            NO       (mismatched types — s.clone() is real)
Prism::to_setter     [-S,-T,-A,-B]         NO       A,B,S,T
Prism::to_traversal  [-S,-T,-A,-B]         NO       A,B,S,T
Prism::to_fold       [-S,-T,-A]            NO       A,S,T   ← T discarded, still named
Prism::transform     [-S,-T]               NO       S,T
Traversal::transform [-S,-T,-A,-B]         NO       A,B,S,T (wander)
Traversal::to_fold   [-S,-A]               NO       A,S
Traversal::then      [-S,-T,-A,-B,-X,-Y]   NO       A,B,S,T,X,Y
Fold::then           [-S,-A,-B]            NO       A,B,S
Getter::then         [-S,-A,-B]            NO       A,B,S
```
(Positive control for the probe method: three probes reported `NOT APPLIED` on a non-matching anchor and were re-run — the harness refuses a silent no-op.)

### P2 — test strength

**F11 (P2) — five mutants survive 72/72.** Harness: detached worktree, exact-replacement with proof-of-application, 3 runs. **SURVIVE:** `Fold::then` → ignores inner (`take(0)`); `ComposedFold::fold_map` → `R::empty()`; `Iso::to_fold` → `Vec::new()`; `Iso::to_traversal` get_all → `Vec::new()`; `Prism::to_fold` → always empty. Untyped surface they expose: `Iso::{to_setter,to_traversal,to_fold}`, `Prism::to_fold`, `Fold::then`, all of `ComposedFold`, `ComposedTraversal::set`. **KILLED (controls):** `person_age_lens` fixture violating PutGet → 5 tests; `Traversal::then` get_all dropping the inner → 1 (`traversal_composition`).

**F12 (P2) — the Iso GetPut law test asserts 13.3% of the time.** `iso.rs:209–219` generates `vec(any::<u8>(), 0..20)` and asserts only `if let Ok(s) = String::from_utf8(bytes)`. Measured with `TestRunner` + counters: **256 cases → 34 asserted (13.3%), longest asserted string 6 bytes; 4096 → 440 (10.7%), longest 8 bytes.** The law is tested almost entirely on empty and one-char strings. Passing, and nearly vacuous.

**F13 (P2) — three fixtures named "iso" are not isomorphisms.** `string_bytes_iso` (`iso.rs:141`: backward `String::from_utf8(b).unwrap()` — panics on invalid UTF-8; `String ↔ Vec<u8>` is not bijective) is the **only** instance the Iso laws are tested on. `getter_from_iso` and `review_from_iso` use `i32 ↔ f64` via `as` — saturating; `review_from_iso` asserts `review(3.14) == 3`, **exhibiting the violated law** (`forward(backward(b)) == b`) while calling the value an iso. Fixtures must be genuine instances (a `(A,B) ↔ (B,A)` swap is polymorphic and exact).

### P2/P3 — docs and API quality

**F14 (P2)** 37 missing-docs errors; no crate-level `//!`. **F15 (P3)** 2 clippy errors in test code. **F16 (P3)** no optic type derives `Clone`/`Copy`/`Debug` — the five `fn`-pointer types (`Iso`, `Lens`, `Prism`, `Getter`, `Review`) cost nothing to `Copy`; `Traversal`/`Fold`/`Setter` hold `Rc`/`Box` and can be `Clone`. **F17 (P3)** `ComposedFold` lacks `any`/`all`/`find` (`Fold` has them). **F18 (P3)** JA `reference/optics.md` is 205 lines to EN's 988 (8 fences to 46) and carries every one of the false claims above.

## The design fork — for the OPERATOR, not the reviewer, to decide

Underneath F2, F9, F10, F16 lies one decision: **`Lens`/`Prism`/`Iso` store `fn` pointers.** Reproduced consequence: a capturing closure cannot be a lens (`E0308: expected fn pointer, found closure` — `Lens::new(|p: &u32| *p, move |p, _| p + bump)`), so a lens cannot depend on runtime data; so composition needs the `Box<dyn Fn>` `Composed*` types; so each composed variant is a new dead-end type; so nothing is `Clone`.

- **A — additive, non-breaking.** Add `Prism::then(Prism) → ComposedPrism`, `Iso::then(Iso) → ComposedIso`, `Iso::to_prism`, cross-family `then`s, `ComposedTraversal::{then,transform,to_fold}`, `ComposedFold::then`. Makes "all optics support composition" literally true; keeps the split, the dead ends, the non-capturing restriction, and F10's unexplained bounds.
- **B — uniform, breaking (recommended).** All optic types hold `Rc<dyn Fn …>` (as `Traversal` already does), derive `Clone`, and `new` takes `impl Fn` (capturing allowed). Same-family composition returns the same family (`Lens::then(Lens) → Lens`, `Prism → Prism`, `Iso → Iso`); **cross-family composition goes through the join**: `Traversal::then(impl Into<Traversal<…>>)` with `From<{Lens,Prism,Iso,Traversal}> for Traversal`. `Iso::{to_lens,to_prism,…}` return plain types. `Composed{Lens,Traversal,Fold,Getter}` removed. The lattice becomes the API; F2, F9, F16 and the dead ends close by construction.
- **C — generic function-type parameters** (`Lens<S,T,A,B,G,P>` with `fn` defaults): zero-cost and capturing, but closure types are not nameable in struct fields or return types — rejected for ergonomics; recorded so it is not re-proposed.

Cost of B, stated plainly: one `Rc` allocation per construction and dynamic dispatch on every `get`/`set` (the `fn`-pointer types are zero-cost today); `!Send + !Sync` (already true of `Traversal`). **Breaking:** all four `Composed*` types, every `then` return type, `Iso::to_lens`'s return type.

## Fresh pass — the real job

1. **Read every doc comment against the code beneath it.** A statement false about its code is a P1. The pattern in this audit has been *a true paragraph with a false neighbour* — read whole sections.
2. **The laws, derived, not recalled.** For each optic kind, state the defining laws in the crate's method names for *its concrete representation*, and say which are enforced by the representation and which are obligations on `new`'s caller. Where the book states them, check the book's statement is complete for this representation (F4/F5 are the orchestrator's instances — find the others).
3. **The lattice, checked.** For every ordered pair of kinds, what does the profunctor-constraint join say the composite is, and what does the crate deliver? Every cell where they differ is a finding.
4. **Mutation.** The orchestrator ran five mutants; four controls. Run your own — including type-correct mutants on *simple* optics, lawful-looking but wrong fixtures, and an incoherent `Traversal` (F4). Report survivors by name.
5. **Downstream.** With `docs/MIGRATION-0.10-karpal-optics.md` open: is every public item that would change under option B listed with every known consumer? Name any consumer or surface the map misses (worktrees of this repo are out of scope; crates.io dependents are unknowable from here — say so).

## Verification instructions

- Read-only in the main working tree. Scratch harness: `/tmp/karpal-optics-mut/` (detached worktree at `7bbd428` in `scratch/`, pristine copies in `pristine/`, `mut.py` = exact replacement that **exits 3 if the anchor is not found exactly once**, `probe.sh`, `reset.sh`). Build your own if you prefer; never mutate the main tree.
- Reproduce before adopting: every F above, both directions. A `NOT APPLIED` is not a result.
- Law tests: measure assertion rates with counters, do not eyeball. `PROPTEST_CASES` default is 256.
- Book fences: rustdoc via `#[cfg(doctest)] #[doc = include_str!(…)]` on each page (rustdoc names them by the included file's path). rustdoc's fence semantics ≈ mdBook's but not equal — the free audit measured 59 vs 60 on one page; treat edge cases as provisional.
- `cargo ≤ 600s`. Pipe output through `grep`/`tail`.

## Output format

Findings as **P1 blocking / P2 should-fix / P3 advisory**, each with `file:line`, the claim verbatim, the exact reproduction (command + output), and a suggested fix. Then: a verdict on each of F1–F18 (**confirmed / refuted / partially**, with the reproduction), your own findings, survivors from your mutation pass, and the downstream-map gaps. End with `CONVERGED` or `NOT CONVERGED` and the list. A baseline is expected NOT CONVERGED.

**Settled:** none — this is round 1.

**Rule-7 footer:** end with the ambiguity footer — what in this contract you interpreted, what you rejected on evidence, and confirmation that you changed no repository file and no git state.
