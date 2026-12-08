# Review Contract — Audit: `karpal-core` v0.9.1

**Round:** 1 of ≤12 · **Dispatch class:** Review (floor gpt-6.1-sol) · **Record:** `report-only` (no PR yet) — findings steer back with the moment result; they are then posted to the audit PR once opened.
**Target:** `/home/lucien/working/industrial-algebra/Karpal`, branch `chore/audit-karpal-core`, crate `karpal-core/` (37 src files, ~5.6k lines).
**Settled from prior rounds:** none (first crate in the 0.10 audit).

## Purpose

This is the first crate of the **0.10.0 crate-by-crate audit** that gates 1.0. `karpal-core` is the foundation every other crate depends on: its findings are *settled context* for all downstream audits. Audit it against the **ia-ecosystem-audit checklist** and the Karpal-specific law question below. Attack the claims; do not admire the code.

## Lens 1 — ia-ecosystem-audit checklist (all 9 categories)

TDD compliance · phantom types & algebraic patterns · error types · feature gates · documentation · license headers · workspace structure · ecosystem composability · CI readiness. Run each check and record PASS/FAIL with `file:line` evidence.

## Lens 2 — the law question (Karpal-specific; the 1.0 bar)

`karpal-core` defines the typeclasses (`Functor`, `Applicative`, `Monad`, `Comonad`, `Foldable`, `Traversable`, `Contravariant`, `Invariant`, `Semigroup`, `Monoid`, …). For **each public typeclass trait**, report:

1. **Laws claimed** — does the trait's doc state its laws? Are they the *correct* laws (e.g. does `Applicative` state both identity and associativity + homomorphism/interchange, or only a subset)? Cite the doc lines.
2. **Laws witnessed** — is there a `law_check`-style property test per law, per instance? Which instances have NO law test? (`karpal-proof`'s `Property` markers are names-only — note where a `Property` marker exists but no term-level statement does.)
3. **Bundle coverage** — does an `ObligationBundle` constructor exist for this typeclass's laws? (Known: `karpal-verify` has constructors only for `semigroup/monoid/group/semiring/ring/lattice` — algebraic signatures. Confirm whether `Semigroup`/`Monoid` laws in karpal-core *are* expressible via those, and list every typeclass that has **no** bundle path. This list is the worklist for Phase 17-C1.)

## Claims under scrutiny (from the mechanical pre-pass — verify or refute each)

- C1. All 37 `src/*.rs` files carry the `SPDX-License-Identifier: Apache-2.0` header in the first 3 lines. *(pre-pass: 0 missing)*
- C2. Exactly **3** `unwrap()/expect()/panic!()` occurrences exist in *library* code (outside `#[cfg(test)]` modules and doc examples). *(pre-pass upper bound: 3 — the pre-pass may miscount test blocks as library; the true number is what matters. For each real library-code occurrence: is the panic reachable from a public API with non-debug input?)*
- C3. Exactly **1** `Result<_, String>` in `src/`. *(pre-pass: 1 — identify it; is it public API?)*
- C4. `src/lib.rs` **lacks** an `//! ## Features` section. *(pre-pass: 0 matches — does this crate have any features? If none, the section is moot; say so explicitly.)*
- C5. **1** file exceeds 500 lines. *(pre-pass: 1 — which file, how long, and is the length justified or mixed-concerns?)*
- C6. **No `src/error.rs` exists.** *(pre-pass: none anywhere in the workspace — does karpal-core have any fallible public API that needs one, or is this a non-issue for this crate?)*
- C7. The `HKT` marker pattern (zero-generic `OptionF`-style) is used consistently across all typeclass definitions — no trait accidentally becomes generic over the marker and breaks the pattern.

## Verification instructions

- Reproduce, don't trust: run `cargo test -p karpal-core` and `cargo doc -p karpal-core --no-deps 2>&1 | grep -c warning`; report the real numbers.
- For C2, read each hit in context — a `#[cfg(test)] mod tests` block is NOT library code. Report the count you can *defend*, with lines.
- For Lens 2, enumerate the traits from `src/lib.rs`'s re-exports — do not sample.
- Adversarial: pick two instances and check whether their law tests could pass vacuously (e.g. asserting equality of two values computed by the same code path).

## Output format

Findings tagged **P1 blocking / P2 should-fix / P3 advisory**, each with `file:line`, an exact reproduction (command, input, observed vs expected), and a suggested fix. Then the **law inventory table** (Lens 2: trait → laws claimed → laws witnessed → bundle path) as a standalone section — it is consumed by Phase 17 planning. Close with the rule-7 footer: *ambiguities I resolved and how*.
