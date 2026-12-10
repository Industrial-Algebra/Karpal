# Review Contract — Audit: `karpal-free`, round 1

**Round:** 1 of ≤12 · **Dispatch class:** Review (floor gpt-6.1-sol) · **Record:** `report-only`
**Target:** `/home/lucien/working/industrial-algebra/Karpal`, branch `chore/audit-karpal-free` at develop `bf74e2a` (no changes yet — baseline). Crate: `karpal-free` — **3174 lines, 12 modules** (the largest so far): Yoneda/Coyoneda (`yoneda`, `coyoneda`), Kan extensions (`lan`, `ran`, `density`, `codensity`), free monads (`free`, `freer`, `free_ap`, `free_alt`), `cofree`, `day`.
**Baseline (measured):** 146 tests under `std`; **0 under bare `no_std`** (every `pub mod` is gated `any(std, alloc)` — the crate is legitimately empty there); **`alloc` test build FAILS, 32 errors — ALL in test code** (library builds clean under both `alloc` and bare); clippy `--all-targets` **3** (lib 0); missing docs **13** (all crate/module-level — every public item documented); **`unwrap`/`expect`/`panic!`: 42 hits, ALL 42 inside `#[cfg(test)]` — the library has ZERO.** The plan's "35 unwrap hits, largest remediation candidate" was a grep that couldn't see `cfg(test)` — same false signal as core's C2.

## What the survey found — and the shape it predicts

Every module's `law_tests` tests **`functor_identity` + `functor_composition`** (the underlying structure's laws) and, for monads, the three monad laws. **None tests the law that makes the construction what it is:**
- `yoneda`/`coyoneda`: no `lower(lift(fa)) == fa` bijection test; no `lower(fmap(f, y)) == fmap(f, lower(y))` naturality.
- `free`: `fold_map` has 3 **fixed examples** and no property test. `fold_map_chain_then_interpret` is *one* example of `fold_map(chain(f)) == chain(fold_map(f))` — the free monad's universal property — on `OptionF` with one interpreter (`OptionId`). Not a property over interpreters/continuations.
- `codensity`: no `lower` ⟷ `chain` commutation test; the module doc itself says "we only support lowering into F's own monad" (∀R isn't dyn-safe) — is that limitation **documented on the public type**?
- `lan`/`ran`/`density`/`day`: Kan-extension universal properties untested.
- 4 modules state **zero laws** in doc bullets (`coyoneda`, `free_alt`, `free`, `ran`, `yoneda`) — but per algebra A3, check prose before trusting a bullet count.

## Orchestrator's pre-findings — CONFIRM OR REFUTE by exact reproduction

- **P1-candidate — the universal properties are untested.** For each construction, **derive its defining law** (not the functor laws — the one that says it IS the free object / the Kan extension / the Yoneda lemma). State it in terms of the crate's actual method names (`lift`, `lower`, `fold_map`, `chain`, `fmap`, `runCodensity`/`lower`…). Then **probe each on `OptionF`, `VecF`, and `ResultF<_, i32>`** where the instance allows, on a small grid of values *and* at least two distinct interpreters/natural transformations. Report: stated? / tested? / holds?
- **P2 — `fold_map` on `OptionF` is a weak witness.** `OptionF` is nearly the simplest monad; a `fold_map` that mishandles `Roll` nesting or ignores `chain` might still pass on `OptionF`. **Probe** `fold_map` against a *different* target (`VecF`, or a `ResultF<_, i32>`) and a `chain` of depth ≥ 3 — does the interpreter commute with bind? Is the fixed example the only thing keeping it honest?
- **P2 — `alloc` test build (32 errors, all test code).** Inventory the exact imports needed (`String`/`Vec`/`ToString`/`format!`/`vec!`/`Box` unqualified in tests) per module. Core's pattern is `#[cfg(all(not(feature = "std"), feature = "alloc"))] use alloc::…` — **NOT `any(std, alloc)`**. Which tests genuinely need `std` (e.g. use `std::collections`, `Rc`)? Which only need the import?
- **P2 — clippy 3:** `cofree.rs:203` (`&` on a Copy/borrowed expr), `free.rs:280` (`this operation has no effect`), `Cargo.toml:7` (manifest). The two source lints — are they in test code or library code? Read the lines.
- **P2 — 13 missing docs:** crate-level + 12 module synopses. Every public item is otherwise documented — confirm with a full `missing_docs` listing.
- **`codensity`'s dyn-safety limitation** — the module doc says `lower_with` (∀R) can't be dyn-safe so "we only support lowering into F's own monad." Is this stated **on the public `Codensity` type / `lower` method** where a user would hit it, or only in a private trait's comment? (A limitation documented only on a private item is undocumented.)
- **Inherent methods, not trait impls** — `yoneda.rs` says "`YonedaF` does not implement `HKT`/`Functor` due to GAT limitations; use the inherent `fmap`." Is that claim **true** (is it a real GAT limitation, or an unattempted impl)? Is the inherent `fmap` *lawful as a Functor* (identity + composition — tested ✓) and is its relation to `F::fmap` (`lower(fmap(y, f)) == F::fmap(lower(y), f)`) stated and tested? Same question for every module that uses inherent `fmap` instead of a `Functor` impl.
- **`Free`'s `Box` in the enum** — `Roll(F::Of<Box<Free<F, A>>>)`. Is `Free` `no_std`-usable under `alloc` (it `Box`es)? Under bare `no_std` the module is gated out — fine. Confirm the `alloc` library build is clean (it is — 0 errors) and that nothing in the *library* needs `std`.

## Fresh pass — the real job

Round 1's fresh pass found 5 of 7 P1s in algebra and the two false laws in profunctor. **Find what I didn't.** Over all 12 modules:
- Every **doc statement** false about the code beneath it (P1 — R5-1). Especially claims like "O(1) map composition," "defers all computation until `lower()`," "left Kan extension along…": is each one **literally true** of the implementation? (E.g. is `fmap` on `Yoneda` really O(1) — it boxes a closure and a node — O(1) in what?)
- Every construction's **defining law** probed on **multiple instances and multiple interpreters** — a universal property quantifies over the interpreter; a test with one interpreter doesn't establish it.
- **Fixed-example tests that can't fail** (an assertion that holds for any impl — e.g. `fold_map_pure` asserting `pure(a).fold_map() == pure_M(a)`: would an impl that ignores its `NT` argument pass?).
- Any module whose `law_tests` test the **underlying** `F`'s laws rather than the construction's.
- The `PhantomData<F>` wrappers (`FreeF<F>`, etc.) — which of them implement `Functor`/`Applicative`/`Monad` from `karpal-core`, and do those impls **agree** with the inherent methods? (Two `fmap`s on one type that disagree is a P1.)
- Does the crate's `README.md`/`lib.rs` describe what it is and the `no_std` situation (every module gated `any(std, alloc)` — with neither, the crate is empty; is that stated)?

## Verification instructions

- Read-only main tree; scratch copies under `/tmp`. A scratch crate depending on `karpal-free` by path is the fastest harness.
- Gates (baseline): 146 (std); alloc test build 32 errors; clippy 3; missing-docs 13; fmt; `cargo build -p karpal-free --no-default-features --features alloc` (0); `--no-default-features` (0, empty crate).

## Output format

Findings **P1/P2/P3**, `remediation` vs `carryover`, `file:line`, reproduction, fix. For each pre-finding: **CONFIRMED / REFUTED / PARTIALLY** with evidence. **A construction table**: module → defining law (in method names) → stated? → tested? → holds on (instances × interpreters probed)? **Convergence verdict** final line: `CONVERGED` or `NOT CONVERGED` (baseline expected NOT CONVERGED). Rule-7 footer.
