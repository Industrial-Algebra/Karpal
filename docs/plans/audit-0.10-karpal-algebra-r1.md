# Review Contract — Audit: `karpal-algebra`, round 1

**Round:** 1 of ≤12 · **Dispatch class:** Review (floor gpt-6.1-sol) · **Record:** `report-only`; orchestrator posts per-finding dispositions to the PR.
**Target:** `/home/lucien/working/industrial-algebra/Karpal`, branch `chore/audit-karpal-algebra` at develop `a1eb570` (no changes yet — this is the baseline audit). Crate: `karpal-algebra` — 928 lines, 10 modules (`lattice`, `bounded_lattice`, `heyting`, `semiring`, `ring`, `field`, `group`, `abelian`, `module`, `vector_space`), no `tests/` dir.
**Baseline (measured, reproduce first):** 63 tests pass in all three configs (default / no_std / alloc); **19** `--all-targets` clippy errors, all 18 lint hits in `#[cfg(test)]` modules (`assert_eq!(x, true)` → `assert!(x)`) in `heyting` (10), `semiring` (4), `lattice` (2), `bounded_lattice` (2); **26** missing-doc warnings; **0** `unwrap`/`expect`/`panic!`/`unreachable!` in the crate; lib `no_std` build clean.

## Orchestrator's pre-findings — CONFIRM OR REFUTE each by exact reproduction

The core audit established **"reproduce before adopt, at every round"** — in both directions. These are mine; several could be wrong.

- **A1 (P1?) — Heyting doc states a FALSE law.** `heyting.rs:18`: `¬¬a ≤ a (double negation is weaker than identity)`. The Heyting theorem is the **converse**, `a ≤ ¬¬a`; `¬¬a ≤ a` is precisely the **Boolean axiom** a Heyting algebra drops — the doc's own next bullet (`¬¬a ≠ a in general`) contradicts it. Orchestrator's probe on `i32`: `¬¬a ≤ a` fails at `a ∈ {-3, 0, 3}` (`¬¬a = MAX`); `a ≤ ¬¬a` holds everywhere; residuation `c ≤ (a→b) ⟺ a∧c ≤ b` holds on the grid — so the **instance is lawful and the doc is wrong**. Confirm both the doc error and the instance's lawfulness (residuation is the defining law — probe it on a corner-heavy grid incl. `MIN`/`MAX`).
- **A2 (P1?) — `Group::invert` panics on `MIN` (F2's twin).** `group.rs:25–27`: `fn invert(self) -> Self { -self }` for `i8..i128`. `i16::MIN.invert()` → **debug panic** `attempt to negate with overflow`; release → silent `MIN`. Core's operator decision (F2) was **wrapping**; this crate's instance never adopted it, and `law_tests::left_inverse` ranges `-100..100` — never meets `MIN`. The law itself holds under wrapping (`MIN.wrapping_neg().wrapping_add(MIN) == 0`). **Scan the whole crate for the same class**: any `-x`, `x + y`, `x * y`, `x / y`, `x % y` on primitive ints in an instance that can overflow/panic where core would wrap. `ring.rs` (`mul`/`add`), `field.rs` (`div` on ints?), `semiring.rs` are the candidates. Report each with a probe.
- **A3 — Seven of ten traits document zero laws.** Doc-law bullets: `lattice` 4, `bounded_lattice` 2, `heyting` 5 (one false), `module` 4; `semiring`, `ring`, `field`, `group`, `abelian`, `vector_space`: **0**. Is the list complete — do any of these state laws in prose that my bullet-count missed?
- **A4 — Property-test coverage is thin and uneven.** `lattice` 8, `bounded_lattice` 4, `group` 3, `semiring` 3 proptests; `heyting`, `ring`, `field`, `abelian`, `module`, `vector_space`: **0**. For each trait WITH a law doc, name which stated laws have NO property test. For `HeytingAlgebra` specifically: the adjunction `a ∧ (a→b) = a ∧ b` — the defining law — is tested by fixed examples only. **Mutation probe:** in a scratch copy, break `implies` for the `$t` macro (e.g. swap `top()`/`other` branches) — which tests fail? If the fixed examples alone catch it, say so; if a proptest would be needed to catch a subtler break (e.g. `implies` returning `bottom()` when `a ≤ b`), demonstrate one.
- **A5 — `Field` for `f32`/`f64` only; `Ring` for ints — do the stated laws hold on floats?** `field.rs`: `reciprocal` of `0.0` is `inf`; `div(0.0, 0.0)` is `NaN`. Is the float instance documented with core's caveat (F1: floats kept with documented caveat)? What does the trait doc promise, and does the instance deliver? Probe `x.div(y) == x.mul(y.reciprocal())` over a corner grid (`0.0`, `-0.0`, `inf`, `-inf`, `NaN`, `MIN_POSITIVE`, subnormals) and report any disagreement.
- **A6 — `module.rs`/`vector_space.rs`: law doc vs. test.** `module.rs` states 4 laws (unit, associativity of scale, distributivity ×2). Which are tested? Is there an instance for which they fail? Probe on the actual instances.
- **A7 — `lattice.rs` for `f32`/`f64`: `max`/`min` with `NaN`.** `Lattice for f64 { join = max, meet = min }`. `f64::max(NaN, 1.0) == 1.0` (IEEE) — so `join` is NOT commutative on `NaN` (`max(NaN,1)=1` but `max(1,NaN)=1` — check). Is the lattice law `a.join(b) == b.join(a)` violated? Probe. Is it documented?

## Fresh pass — the real job

Everything above is what I found in an hour. **Find what I didn't.** Over all 10 modules:
- Any instance that **isn't lawful** for its trait (the audit's highest-severity class). For each trait, derive its defining law(s), then probe every instance on corner-heavy grids (integers: `MIN`, `MIN+1`, `-1`, `0`, `1`, `MAX-1`, `MAX`; floats: signed zeros, infs, NaN, subnormals).
- Every doc comment: **any statement that is false** about the code beneath it is a P1 regardless of severity of the code (R5-1 doctrine: a wrong law is worse than none).
- Every `law_tests` module: does the proptest's range **exclude the values where the law is hardest** (A2's `-100..100`)?
- Any trait that should be a supertrait of another but isn't (`Field: Ring` ✓; should `VectorSpace` require `Field` scalars — does it?; `AbelianGroup` vs `Group` — is `AbelianGroup: Group`?).
- Any law stated in `module.rs` that is actually wrong (e.g. `a.scale(r).scale(s) == a.scale(r.mul(s))` — is that the right module law for THIS trait's method order?).
- The 26 missing docs — which are on **public traits/methods** vs. private helpers.

## Verification instructions

- Read-only in the main tree; scratch copies under `/tmp` for every mutation. A scratch crate depending on `karpal-algebra` by path is the fastest probe harness.
- Gates (all three configs): 63 / 63 / 63; clippy `--all-targets` 19 (baseline); missing-docs 26 (baseline); `cargo fmt --all --check`.

## Output format

Findings **P1/P2/P3**, `remediation` vs `carryover`, `file:line`, **reproduction** (the exact probe + its output), fix. For A1–A7: **CONFIRMED / REFUTED / PARTIALLY** with the evidence. **Convergence verdict** final line: `CONVERGED` (zero P1/P2) or `NOT CONVERGED` (list) — a round-1 baseline is expected to be NOT CONVERGED. Rule-7 footer.
