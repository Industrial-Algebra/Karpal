# Review Contract — Audit: `karpal-profunctor`, round 1

**Round:** 1 of ≤12 · **Dispatch class:** Review (floor gpt-6.1-sol) · **Record:** `report-only`
**Target:** `/home/lucien/working/industrial-algebra/Karpal`, branch `chore/audit-karpal-profunctor` at develop `5749e1e` (no changes yet — baseline). Crate: `karpal-profunctor` — 570 lines, 8 modules. Traits: `Profunctor` (`profunctor.rs`, 2 laws stated), `Strong`, `Choice`, `Traversing` (**0 laws stated each**). Instances: `FnP` (function arrow — all four traits), `ForgetF<R>` (`Strong`, `Choice`/`Traversing` need `R: Monoid`), `TaggedF` (`Choice` only — deliberately not `Strong`).
**Baseline (measured):** 20 tests under `std`; **no_std test build FAILS** (3 errors; 12 under `alloc` — `String`/`Vec` unresolved in `tagged.rs:85–86`); clippy `--all-targets` **0**; missing docs **16**; `unwrap`/`expect`/`panic!` **0**.

## Orchestrator's pre-findings — CONFIRM OR REFUTE by exact reproduction

- **P1 — `Profunctor` composition proptest may be a tautology.** `fn_profunctor.rs` `law_tests::profunctor_composition` uses `base = |a| a` (the identity profunctor), and both sides have the shape `post ∘ p ∘ pre` — so they may be equal **by construction** for any `dimap` of that shape, lawful or not. **Your job:** (a) **derive** the true composition law from `dimap(pre, post, p) = post ∘ p ∘ pre` with `pab` LAST in the signature, and state whether the documented form `dimap(f∘g, h∘i, p) == dimap(g, h, dimap(f, i, p))` is correct; (b) **mutation-probe** the test: install a wrong `FnP::dimap` (e.g. one that applies `f` after `pab`, typecheckable for `C = A`; or one that drops `f`) and report whether `profunctor_composition` fails; (c) state **precisely** what the test can and cannot detect, and whether a non-identity `p` (e.g. `|a| a + 10`) with asymmetric `f, g, h, i` would make it bite.
- **P2 — `Strong`, `Choice`, `Traversing` state zero laws and have zero property tests.** Derive each trait's laws from the typeclass definitions (purity/naturality: `first(p)` ignores `C`; `second(p)` ignores `C`; `left(p)`/`right(p)` pass the unmatched side through unchanged; `Traversing` — `wander` with the identity traversal is `dimap`; `first` = `wander` over the one-element traversal). **Probe each on `FnP`, `ForgetF<i32>`, `TaggedF`** on a small grid. Report any instance that fails a law.
- **P2 — no_std test build doesn't compile** (`tagged.rs:85–86`: `String`/`Vec` unqualified in tests). Same class as core F6. Inventory the exact gating needed (test fns needing `std`/`alloc`; `alloc`-imports needing `all(not(std), alloc)` — core's pattern, NOT `any(std, alloc)`).
- **P2 — 16 missing docs.** Which are on public traits/methods vs. private?
- **`TaggedF` is `Choice` but not `Strong`** — the doc says this "enforces at the type level that write-only optics cannot be used for reading." **Is that claim true?** A `Choice`-only profunctor can still be used to *construct* a `Result` — is there a read-path it enables that the doc says it forbids? Reason about what optics `Choice`-only profunctors can express (prisms/setters vs. getters). Report whether the doc overclaims.
- **`FnP::wander` ignores `get_all` entirely** (`_get_all`). Is that lawful? For the function arrow `wander` is "apply `pab` via `modify_all`" — confirm the `Traversing` laws (identity traversal = `dimap`; `wander` of `first` = `first`) hold for `FnP`'s impl, and whether `ForgetF::wander` (which uses `get_all` + `Monoid` combine) is consistent with it (they're the two halves of one traversal — do they agree on a `Vec`-shaped example?).
- **`ForgetF<R>` requires `R: Monoid` for `Choice`** — the `Err` branch returns `R::empty()`. Lawful (choice for a covariant reader needs a monoid). **But `Monoid for i32` in `karpal-core` is ADDITIVE** — so `ForgetF<i32>::left(p)(Err(c))` is `0`. Is the doc clear that the "untouched" branch yields the monoid unit, not a default or an error? Probe it.

## Fresh pass — find what I didn't

Over all 8 modules:
- Every **instance** against its trait's real laws (derive them; don't trust my list above). `HKT2` for all three markers — does `P<A, B>` respect the variance a profunctor needs (`FnP`: covariant in `B`, contravariant in `A` ✓; `ForgetF`: `B` phantom ✓; `TaggedF`: `P<A,B> = B` — `A` is phantom, so `dimap`'s `f` is discarded — lawful?).
- Every **doc statement** false about the code beneath it (P1 regardless of code severity — R5-1). The `Traversing` doc says Rust "lacks rank-2 types that would allow a single polymorphic traversal function" — is that the real reason for the two-callback design, or is it `dyn`-object safety / HKT emulation? (A wrong *rationale* in a doc is a P3; a wrong *law* is a P1.)
- **Fixed-example tests that can't fail** (assert the function's output on one input where any impl would pass — e.g. `fnp_dimap` with `double` and `len`: would a `dimap` that swaps `f`/`g` still pass? Check).
- The `#![cfg_attr(not(feature = "std"), no_std)]` + `extern crate alloc;` — unconditional `extern crate alloc` under `no_std` with neither feature: does the **library** build with `--no-default-features`? (It did in core's workspace gate — confirm for this crate alone.)
- The `#[dev-dependencies] proptest` — is it used in all three configs, or only `std`?

## Verification instructions

- Read-only main tree; scratch copies under `/tmp`. A scratch crate depending on `karpal-profunctor` by path is the fastest harness.
- Gates (baseline): 20 (std only); clippy 0; missing-docs 16; fmt; `cargo build -p karpal-profunctor --no-default-features` (lib).

## Output format

Findings **P1/P2/P3**, `remediation` vs `carryover`, `file:line`, reproduction, fix. For each pre-finding: **CONFIRMED / REFUTED / PARTIALLY** with evidence. **Derivation table** for every law (trait → law → derived from → holds on which instances). **Convergence verdict** final line: `CONVERGED` or `NOT CONVERGED` (a baseline is expected NOT CONVERGED). Rule-7 footer.
