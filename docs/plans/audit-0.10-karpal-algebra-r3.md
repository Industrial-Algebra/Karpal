# Review Contract — Audit: `karpal-algebra`, round 3 (convergence)

**Round:** 3 of ≤12 · **Dispatch class:** Review (floor gpt-6.1-sol) · **Record:** `report-only`
**Target:** `/home/lucien/working/industrial-algebra/Karpal`, branch `chore/audit-karpal-algebra` at HEAD `fbc3ce9`. **This round scrutinizes unit 4** (`git show fbc3ce9`) — the fixes for round 2's 3 P2 + 1 P3. Cumulative: 6 commits over develop.
**Settled — do NOT re-raise:** integers wrap; floats are documented approximate instances; the `corner_or_any` strategy is probabilistic and **that is now documented** — the guarantee is the exhaustive check. F-list from round 1 closed unless a unit-4 fix broke something.

## Purpose

Convergence. Round 2's finding was about *measurement* — a mutation probe that measured proptest's cache instead of the test. This round verifies unit 4 the way round 2 verified unit 3: **with the cache cleared**, and with the adversarial question asked of the new design too.

## Claims under scrutiny (unit 4, `fbc3ce9`)

- **U4-a (R2-2) — the exhaustive check is what it says.** Read `corner_triples!`/`corner_pairs!` and `int_corners!` in `lib.rs`'s `test_support`. Confirm: 7 corners (`MIN, MIN+1, -1, 0, 1, MAX-1, MAX`); 343 / 49 iterations; no early exit. **Probe:** install the `(MIN+1, MAX)` mutant in a scratch copy, `rm -rf karpal-algebra/proptest-regressions` before **each** of 5 runs — `residuation_corner_exhaustive` must fail **5/5**. Then `PROPTEST_RNG_SEED=3` → must fail. Then the adversarial one: a mutant at a corner **not** in the list (`a == MIN+2`) — the exhaustive check **will not catch it** (correctly — it only enumerates the 7); report this as the bound, not a defect. Then: does `corner_or_any`'s proptest catch it within 3 runs? (Also probably not — interior values are uniform. Report honestly. This is the known limit of the approach and the doc now says so.)
- **U4-b.** The `test_support` module doc is now **true**: it says `corner_or_any` is probabilistic (~5% per 256-case run for a specific triple — **check that arithmetic**: 3 draws each 1/2 corner × 1/7 which corner = (1/14)³ ≈ 3.6e-4 per case; over 256 cases ≈ 8.8%. The doc says ~5%. Close enough? Or does the doc's number need correcting? Compute it and give a verdict.) and that the exhaustive check is the guarantee.
- **U4-c (R2-1) — ULP comparison.** Read the new comparison in `field.rs`. Confirm: NaN guard; `to_bits() as i64` with `unsigned_abs` — **does this handle opposite signs correctly?** Two values of opposite sign have bit patterns far apart in the ordered-integer sense (`-1.0` vs `1.0` is ~2^63 apart in bits) — is that a problem for *this* test (same quotient, same sign) or a latent bug if reused? Probe `a.div(b)` vs `a.mul(b.reciprocal())` across a sign-changing grid and confirm no false failure. Does the regression test pin both assertions (ULP ≤ 16 passes; old tolerance would reject)?
- **U4-d (R2-3).** Run the three documented expressions yourself: `0.0f64.mul(f64::INFINITY) == NaN`; `1e-200.scale(1e-200).scale(1e200) == 0.0`; `1e-200.scale(1e-200.mul(1e200)) == 1e-200`. Confirm the annihilation bullet is on Semiring/Ring/Field and **not** on Group/Module (where it isn't a law) — and that "away from overflow **and underflow**" is on all five traits carrying the block.
- **U4-e (R2-4).** The four markers present. `grep -c 'Approximate' karpal-algebra/src/module.rs karpal-algebra/src/vector_space.rs`.
- **U4-f.** The renamed test `integer_mul_is_commutative_an_instance_property_not_a_law` — the comment correctly says multiplicative commutativity is **not** a semiring law. Is it true that no *other* exhaustive test was added for a non-law? Audit every `*_corner_exhaustive` test name against its trait's actual stated laws.

## Fresh pass

Over the cumulative diff (6 commits), what three rounds missed. Especially:
- **Every new doc sentence from unit 4** against the code (R2-3's bullets; the test_support doc's percentages).
- **Every `*_corner_exhaustive` test**: is the assertion it makes actually the law it's named for? (A test named `distributivity_corner_exhaustive` asserting the wrong equation is worse than no test.)
- The **`#[allow]`s** the unit-3 implementer added (`dead_code` on unused strategies — now that unit 4 uses `i16` everywhere, are `corner_or_any_i8/i32/i64/i128` still unused? Should they be deleted rather than allowed?).
- Anything in `module.rs`/`vector_space.rs`'s docs — round 1 said their float laws fail at overflow; unit 4 added underflow. Is the list of exceptions now complete for the **module** laws specifically, or is there a third failure mode (e.g. `scale` by `inf` on a zero vector → `NaN`)?

## Verification instructions

Read-only main tree (on the branch at `fbc3ce9`); scratch copies under `/tmp`. **Delete `proptest-regressions/` before every mutation run.** Gates: 103/103/103; clippy 0; `-D missing-docs` 0; fmt; workspace 1303; discovery `--features lonis` 150.

## Output format

Findings **P1/P2/P3**, `remediation` vs `carryover`. U4-a needs the **mutant table** (mutant → exhaustive fails? → proptest fails in N/3 → bound). U4-b needs the **percentage computed**. U4-c needs the **sign-grid result**. **Convergence verdict** final line: `CONVERGED` (zero P1/P2) or `NOT CONVERGED` (list). Rule-7 footer.
