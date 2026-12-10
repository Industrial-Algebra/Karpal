# karpal-optics 0.10 — breaking changes and downstream fast-follows

**Status: DRAFT — after round-1 triage (2026-12-10).** r1 corrections applied: fictitious `Copy` row removed (R1-23), allocation and auto-trait costs stated per layout (R1-25/26), `karpal-std/examples/` added as consumer 2b, `ComposedLens::then` acknowledged. Full rewrite is unit 5. This document is the account the operator asked for:
every breaking change to `karpal-optics` in 0.10.0, *and* every known downstream surface it
touches, so each IA consumer can fast-follow. It is updated as audit units land; a change is
**committed** here only once it is on the branch.

**Why breaking changes are on the table.** Operator directive (2026-12-10): *breaking API changes
are acceptable — what matters is that the category theory is right.* The audit record is the PR
thread; the findings are in `docs/plans/audit-0.10-karpal-optics-r1.md`.

**Semver posture.** The workspace is pre-1.0 (`0.9.1`); 0.x minor bumps carry breaking changes by
convention (0.10.0 ships `karpal-free`'s `Yoneda<F, A>` → `Yoneda<F, A, B>`). Nothing here needs a
major bump.

---

## 1. Downstream consumers — exact surfaces

Measured 2026-12-10 at develop `7bbd428`. "Hard" = fails to compile if the surface changes.

| # | Consumer | Kind | Surface | Breaks if |
|---|---|---|---|---|
| 1 | **`karpal-std`** (this workspace) | hard | `src/lib.rs:63–71` — nine module-path re-exports: `fold::{ComposedFold, Fold}`, `getter::{ComposedGetter, Getter}`, `iso::{Iso, SimpleIso}`, `lens::{ComposedLens, Lens, SimpleLens}`, `optic::Optic`, `review::Review`, `setter::{Setter, SimpleSetter}`, `traversal::{ComposedTraversal, SimpleTraversal, Traversal}`; `:71` `pub use karpal_optics::{Prism, SimplePrism}`; `:204` `pub use karpal_optics;` | any type rename/removal, any module move |
| 2 | `karpal-std` README + doctests | soft/hard | `README.md:40` family list; doc examples `src/lib.rs:234` (`Lens::new`, `SimpleLens<(i32,i32), i32>`), `:240` (`Prism::new`, `SimplePrism<Option<i32>, i32>`) | constructor signature changes (doctests are compiled); family list |
| 2b | **`karpal-std/examples/`** (this workspace; compiled by `cargo test --workspace`) | hard | `domain_model_optics.rs` — 23 optic references, **2 `Composed*`**, **6 `.then()`**; `data_transformation.rs:72–80` — `Lens::new`, `SimpleLens<Transaction, _>` | `Composed*` removal, `then` return types |
| 3 | **Orlando** (external IA repo) | hard on bump | `Cargo.toml:19` `karpal-optics = "0.2"` (caret → `<0.3`; will not see 0.10 until bumped); `src/lib.rs:145` `pub use karpal_optics::{Getter, Review, Setter};` — **unused beyond the re-export** (Orlando has its own prism in `src/optics.rs`) | the three names or their constructors |
| 4 | `karpal-discovery` | soft (data) | `data/concepts.toml:859–869` — concept `optic`, `symbol_refs = ["karpal-optics::Optic"]`, aliases `lens`/`prism`/`traversal`/`iso`, summary prose "get/put-style access composed profunctorially…"; relation `optic —composes_with→ profunctor` (`:1424`). **Goldens index nothing from optics** (verified: no file under `karpal-discovery/tests/golden/` contains `optics`) | removal/rename of `Optic`; a summary that stops being true |
| 5 | Book EN (`book/src/`) | prose + runnable | `reference/optics.md` (988 lines, 46 ```rust fences), `examples/domain-model-optics.md` (9), `introduction.md:20,35–40`, `examples/data-transformation.md` (optics portions), `guide/feature-flags.md:3,46` | signatures shown; claims |
| 6 | Book JA (`book-ja/src/`) | prose + runnable | the same pages; `reference/optics.md` is a 205-line condensation (8 fences) that carries every EN claim | same |
| 7 | Crate README | prose | `karpal-optics/README.md` — family table `:171–180`, "All optics support composition" `:182`, three examples (compile-checked in units) | claims |
| 8 | crates.io dependents | **unknowable from here** | — | — |

Not downstream (checked): the root `README.md:40` no_std list correctly omits optics; `CHANGELOG.md`
carries no optics claims; no active worktree of this repo was surveyed (out of scope by contract).

---

## 2. Changes — by status

### 2a. Certain, non-breaking (no decision needed)

| Change | Fixes | Consumer action |
|---|---|---|
| **Relax `S: Clone`.** `Iso::over`, `Lens::over`, `ComposedLens::over` no longer require `S: Clone`; **`Lens::transform` moves out of the `impl<S: Clone>` block** | F9 (removal-probe verified ×3: the bound was never used) | none — strictly widening |
| Document the laws on every public optic type; state the `Traversal` coherence law; add `Setter` Composition | F4, F5, F6 | none |
| Correct "van Laarhoven–style" → concrete get/set lens with the profunctor image | F1 | none |
| Correct the `no_std` claims (guide table row, blanket sentences) | F3 | none — optics is **not** gaining a `no_std` gate in 0.10; the row becomes `❌ ❌ ✅ std-only` (116 errors on a std-less target; `Traversing` is alloc-gated) |
| `#[derive(Clone)]` on all optic types; `#[derive(Clone, Copy)]` on the five `fn`-pointer types | F16 | none — additive (under option B all types are `Clone`) |
| Missing docs (37), clippy (2), genuine-iso test fixtures, law-test generators, tests for the five untested methods | F11–F15 | none |
| Book: fix `.compose(` → `.then(`; `rust,ignore` on schematics; standalone-runnable examples; guard as in `karpal-free` | F7, F8 | none |

### 2b. Pending the design decision (contract r1, "The design fork")

Underneath the composition gap is one fact: `Lens`/`Prism`/`Iso` store `fn` pointers, so they
cannot capture runtime data (`E0308`), so composition needs separate `Box<dyn Fn>` types, so three of the four
composed variants cannot continue composing (`ComposedLens` can), and nothing is `Clone`.

**Option A — additive (non-breaking).** Add the missing compositions and conversions; keep the
split. *No row in §2c applies. Consumer action: none.*

**Option B — uniform (breaking; recommended).** Every optic type holds `Rc<dyn Fn>` (as
`Traversal` does today), is `Clone`, and `new` accepts `impl Fn`. Same-family `then` returns the
same family; cross-family composition goes through the join, `Traversal`.

| Surface today | Under B | Mechanical fix |
|---|---|---|
| `ComposedLens<S, T, X, Y>` | **removed** — is `Lens<S, T, X, Y>` | `ComposedLens<S,T,A,B>` → `Lens<S,T,A,B>`; `SimpleComposedLens<S,A>` → `SimpleLens<S,A>` |
| `ComposedTraversal<S, T, A, B>` | **removed** — is `Traversal<S, T, A, B>` | type substitution |
| `ComposedFold<S, A>` | **removed** — is `Fold<S, A>` | type substitution |
| `ComposedGetter<S, A>` | **removed** — is `Getter<S, A>` | type substitution |
| `Lens::then(Lens) -> ComposedLens` | `Lens::then(Lens) -> Lens` | return types in signatures |
| `Traversal::then(Traversal) -> ComposedTraversal` | `Traversal::then(impl Into<Traversal<A,B,X,Y>>) -> Traversal` | return types; now also accepts `Lens`/`Prism`/`Iso` |
| `Fold::then(Fold) -> ComposedFold`, `Getter::then(Getter) -> ComposedGetter` | `-> Fold`, `-> Getter` | return types |
| `Iso::to_lens() -> ComposedLens` | `Iso::to_lens() -> Lens` | return types |
| `Iso::to_prism()` | **new** — `-> Prism` | (book EN/JA `optics.md:18` already promise it) |
| `Prism::then(Prism)`, `Iso::then(Iso)` | **new** | — |
| `Lens::new(fn(&S)->A, fn(S,B)->T)` | `Lens::new(impl Fn(&S)->A + 'static, impl Fn(S,B)->T + 'static)` | existing call sites compile unchanged (fn pointers coerce) |
| `Prism::new`, `Iso::new`, `Getter::new`, `Review::new` | likewise `impl Fn` | unchanged |

**Behavioral costs of B, stated per layout (r1 corrections R1-25/R1-26):**

- *Allocations:* **two** per construction for the two-closure types (`Lens`, `Prism`, `Iso`,
  `Traversal` — two independent callable fields), one for `Getter`/`Review`/`Fold`/`Setter`.
- *Dispatch:* indirect calls on `get`/`set`. Today's `fn`-pointer calls are indirect too — the
  change is the indirection through a trait object, not indirect-vs-direct.
- *Auto traits — **pending the operator's `Rc` vs `Arc` sub-decision** (r1):* today **`Lens`,
  `Prism`, `Iso`, `Getter`, `Review` are `Send + Sync`** and `Traversal`, `Fold`, `Setter` are
  not (compile-time assertion, 2026-12-10). With `Rc<dyn Fn>` the first five **lose** it. With
  `Arc<dyn Fn + Send + Sync>` all eight **have** it, and the `Traversal`/`Fold`/`Setter`
  constructors come to require `Send + Sync` closures (a tightening for a caller storing non-`Send`
  captures; no in-repo call site does).

### 2c. Per-consumer fast-follow checklists (option B)

**`karpal-std`** — one commit:
- [ ] `src/lib.rs:63–71`: replace the nine re-export lines with
  `pub use karpal_optics::{Fold, Getter, Iso, Lens, Optic, Prism, Review, Setter, Traversal, SimpleFold?, SimpleGetter?, SimpleIso, SimpleLens, SimplePrism, SimpleSetter, SimpleTraversal}`
  (final list from `karpal-optics/src/lib.rs` at merge).
- [ ] `src/lib.rs:234–240` doctests: unchanged (constructors stay source-compatible).
- [ ] `examples/domain_model_optics.rs`: `ComposedLens<…>`/`SimpleComposedLens<…>` → `Lens<…>`/`SimpleLens<…>` (r1 R1-25 — missed in the first map); re-run the example.
- [ ] `examples/data_transformation.rs`: expected unchanged; re-run.
- [ ] `README.md:40`: unchanged family list (drop "and composed variants").
- [ ] Run `cargo test -p karpal-std` (doctests included).

**Orlando** — one commit, on its own schedule:
- [ ] `Cargo.toml:19`: `karpal-optics = "0.10"`.
- [ ] `src/lib.rs:145`: `pub use karpal_optics::{Getter, Review, Setter};` — unchanged **if** the three
  names and constructors are kept (they are under A and B). If Orlando's own `optics.rs` supersedes
  them, delete the re-export and the dependency instead.
- [ ] No call sites exist; nothing else to touch.

**`karpal-discovery`** — none expected:
- [ ] `data/concepts.toml:866` `symbol_refs = ["karpal-optics::Optic"]` stays valid (`Optic` is kept).
- [ ] Goldens: no optics content; no regeneration.

**Books EN + JA** — ride the audit PR:
- [ ] `reference/optics.md`: `ComposedLens`/`ComposedTraversal` sections become `Lens`/`Traversal`
  composition sections; signatures updated; `introduction.md:40` `.compose` → `.then`.
- [ ] JA `reference/optics.md`: same, plus the condensation is brought up to EN's fence inventory
  under the guard (it mirrors every claim).

---

## 3. What this crate is *not* changing in 0.10

- **No `no_std`/`alloc` gate.** `karpal-profunctor::Traversing` (which `Traversal::transform`
  needs) is itself alloc-gated, and the crate is `Vec`/`Rc` throughout. Making optics `no_std +
  alloc` is a separate, larger unit; the 0.10 fix is to stop claiming it.
- **No `Send`/`Sync` optics.** `Rc` is the sharing model (already true of `Traversal`). An `Arc`
  variant is a possible later addition, not a 0.10 item.
