# Review Contract — Audit: `karpal-core`, round 5 (full-crate convergence)

**Round:** 5 of ≤12 · **Dispatch class:** Review (floor gpt-6.1-sol) · **Record:** `report-only`; orchestrating session posts dispositions to PR #184.
**Target:** `/home/lucien/working/industrial-algebra/Karpal`, branch `chore/audit-karpal-core` at HEAD `2aa63c9`. **Cumulative diff:** `git diff origin/develop...HEAD` — 46 files, +2033/−57. Units 1–4 converged in round 4. **This round scrutinizes units 5 and 6** (`483a87c`, `d3e77eb`, merge `2aa63c9`).
**Settled — do NOT re-raise:** F1–F4, R2-*, R3-*, R4-1 (all fixed/recorded; see PR #184 thread). **F5, F6, F7, F8 are now CLAIMED FIXED by units 5–6 — verify the claims.** F9 → Phase 17-C1. F10 advisory.

## Purpose

Full-crate convergence. Units 5 (docs) and 6 (test lints / no_std gating / CI) are **generation-class mechanical work with two failure modes the first four units didn't have**:
- **Doc accuracy** — a law statement that is *wrong* is worse than a missing one. The audit already found two inverted law docs (F3, R2-2). Every new law statement must be checked against the trait's actual signature and semantics.
- **Gating completeness** — a `#[cfg]` that silently excludes a test from the default build, or a gate that hides a test that *could* run without alloc, is a coverage regression dressed as a fix.

## Claims under scrutiny

### Unit 5 — docs (`483a87c`)
- **U5-a.** "79 → 0 missing-doc diagnostics; 0 unresolved links; diff is doc lines only." Verify: `RUSTDOCFLAGS='-W missing-docs' cargo doc -p karpal-core --no-deps 2>&1 | grep -cE 'warning: (missing|unresolved)'` = 0; `git show 483a87c -- karpal-core/src | grep '^[+-]' | grep -vE '^(\+\+\+|---)' | grep -vE '^[+-]\s*(///|//!|$)'` is empty.
- **U5-b — LAW ACCURACY (the heart of this round).** For each law statement added or rewritten, check it against the trait's signature and the instance impls. Specifically:
  - `Functor` identity/composition — correct as stated?
  - `Applicative` coherence `ap(pure(f), fa) == fmap(fa, f)` — is this the right coherence law for THIS trait's `ap` argument order? Verify against `applicative.rs`'s `ap` signature.
  - `Traversable` identity/composition/naturality — the implementer rewrote the plan's notation because the trait's `traverse` lives on `Self` with effect `G: Applicative`. Read `traversable.rs`'s signature and **check each of the three laws is the real law** (not a plausible-looking equation). Does the identity law's `G::pure` instantiation match how the only instances (`OptionF`, `VecF`) actually implement `traverse`? Pick one instance and evaluate the identity law by hand on a concrete value.
  - `Adjunction` unit/counit naturality — stated in the trait's own method names, value-first. Check the two triangle laws still read correctly after the rewrite.
  - `ContravariantAdjunction` triangles written as `contramap(unit(gb), counit) == gb` and `contramap(counit(fa), unit) == fa` — are these **actually** the contravariant adjunction triangles, or a syntactic transposition that happens to typecheck? Reason from the adjunction's hom-set bijection.
  - `ProfunctorAdjunction` — the implementer states the law "componentwise" with a note that it "reduces to the reflexive equation for the only instance (F = U = Id)". Is the stated law *contentful* (would it rule out a wrong instance?) or vacuous as written?
  - `Bifunctor`/`Extend` reordered value-first — confirm content preserved (same equation, different argument order).
- **U5-c.** Crate doc's `## Features` — claims: `std` default enables `String`, `VecF`, `Box<dyn Fn>`-backed constructors; `alloc` enables allocating instances without `std`; with neither, "only the non-allocating instances (`OptionF`, `ResultF`, `IdentityF`, `EnvF`, tuples, primitives, `PredicateF`)". **Verify this list against `cargo build -p karpal-core --no-default-features` + `cargo doc`**: is every named type actually available ungated? Is any available type *missing* from the list? Is anything gated that the doc implies is ungated?
- **U5-d.** Numeric-instance policy paragraph in the crate doc — consistent with the actual `semigroup.rs`/`newtype.rs` behavior (ints wrapping, floats approximate, caveat linked)?

### Unit 6 — lints / gating / CI (`d3e77eb`)
- **U6-a.** "32 all-targets lints → 0, all in test modules." Verify `cargo clippy -p karpal-core --all-features --all-targets -- -D warnings 2>&1 | grep -cE '^error(\[|:)'` = 0 and that `git show d3e77eb -- karpal-core/src | grep '^[+-]' | grep -vE '^(\+\+\+|---)'` contains **no** line that is outside a `#[cfg(test)]` region (audit the diff hunks against each file's first `#[cfg(test)]` line).
- **U6-b — GATING COMPLETENESS (the heart of this round).** "Default 336 unchanged; no_std 196; alloc 336." Verify the counts. Then **the adversarial check**: the implementer gated 70 individual tests + 2 whole modules under `any(std, alloc)`. For a **sample of at least 10 gated tests across at least 5 files**, determine: does this test *genuinely* require an allocator (uses `Vec`, `String`, `Box`, `format!`, `vec!`, `VecF`, `NonEmptyVecF`, `to_string`), or could it run ungated? A test gated that doesn't allocate is a coverage loss in the no_std config — list any you find. Conversely, is any *ungated* test in the no_std build actually a vacuous survivor (compiles but asserts nothing meaningful)?
- **U6-c.** `use alloc::…` imports gated `all(not(std), alloc)` — the implementer corrected the plan's `any(std, alloc)`. Confirm the correction is right (under `std`, `extern crate alloc` is not declared → `use alloc::` is unresolved) and that no such import leaks into a `std` build.
- **U6-d.** CI: `ci.yml` new steps scoped `-p karpal-core` with the widen-later comment; `verification.yml` gains the no_std library build. **Confirm no existing step was removed or weakened** (`git show d3e77eb -- .github/`), and that the YAML is valid (`python3 -c "import yaml,sys; yaml.safe_load(open('.github/workflows/ci.yml')); yaml.safe_load(open('.github/workflows/verification.yml'))"` or equivalent).

### Fresh pass
Over the full cumulative diff: anything five rounds missed. Especially the **merge commit `2aa63c9`** auto-merged `semigroup.rs` and `traversable.rs` — read those two files' final state in full and confirm no doc/test interaction broke (a doc comment now attached to the wrong item; a gated test module now containing an ungated helper).

## Verification instructions

- Read-only in the main tree; scratch copies under `/tmp` for any mutation.
- Gates: `cargo test -p karpal-core` (336), `--no-default-features` (196, 0 errors), `--no-default-features --features alloc` (336, 0 errors), clippy all-targets (0), missing-docs (0), `cargo fmt --all --check`, `cargo build --no-default-features -p karpal-core -p karpal-profunctor -p karpal-topos`, `cargo test --workspace` (1263).
- **One mutation on the docs is not possible; instead do a hand-evaluation**: take the `Traversable` identity law as now documented and the `VecF` instance; evaluate `traverse::<OptionF, _, _, _>(vec![1,2], OptionF::pure)` by reading the impl, and confirm it equals `OptionF::pure(vec![1,2])`. If the documented law and the impl disagree, that is a **P1** (a false law statement in the crate's public docs).

## Output format

Findings **P1/P2/P3**, `remediation` vs `carryover`, `file:line`, reproduction, fix. For U5-b: a per-law table (law → correct / incorrect / vacuous, with the reasoning). For U6-b: the gated-test sample table (test → allocates? → gate justified?). **Convergence verdict** final line: `CONVERGED` (zero P1/P2) or `NOT CONVERGED` (list). Rule-7 footer.
