# Review Contract — Audit: `karpal-algebra`, round 4 (convergence)

**Round:** 4 of ≤12 · **Dispatch class:** Review (floor gpt-6.1-sol) · **Record:** `report-only`
**Target:** `/home/lucien/working/industrial-algebra/Karpal`, branch `chore/audit-karpal-algebra` at HEAD `d389440`. **This round scrutinizes the round-3 fixes only** (`git show d389440` — one commit, test code + one doc line + one comment block). Rounds 1–3 are settled.
**Settled — do NOT re-raise:** integer wrapping; approximate floats with documented exceptions; the corner strategy is probabilistic (~9%) and the exhaustive 7³ check is the guarantee; the `MIN+2` interior bound is a documented limit, not a defect.

## Claims under scrutiny (`d389440`)

- **R4-a (R3-P2).** The four missing exhaustive twins are present and **assert the right equation**: `add_identity_corner_exhaustive` (`zero().add(a) == a` AND `a.add(zero()) == a`), `mul_identity_corner_exhaustive` (both sides), `zero_annihilation_corner_exhaustive` (both sides, result `== zero()`), `double_negation_inflation_corner_exhaustive` (`a <= a.neg().neg()`). **Mutation probes**, cache cleared before each: (i) `one() → zero()` in the integer semiring macro → `mul_identity_corner_exhaustive` must fail; (ii) `zero_annihilation` — make integer `mul` return `one()` when either operand is `zero()` → `zero_annihilation_corner_exhaustive` must fail; (iii) `implies`' `neg` — make `neg()` return `self` → `double_negation_inflation_corner_exhaustive` must fail (`a <= a` would still hold — so this mutant is NOT catchable by inflation; confirm that and say so, then find a mutant in `implies` that *does* break inflation at a corner).
- **R4-b.** Now **every** proptest law has an exhaustive twin. Enumerate: for each `mod law_tests`, list proptest names and exhaustive names; the only proptests without twins should be the float ones (`f64_*`, `abelian::f64_commutativity`) and `bool` — which have no integer corners. Report the exact residual list.
- **R4-c (R3-P3).** `~9%` in the doc. Recompute: `(1/14)^3` per case, `1 − (2743/2744)^256`. Confirm the doc's number and that the surrounding sentence still reads true.
- **R4-d (R3-P3).** The ULP helper's same-sign comment is present and accurate. **Probe it**: `x = 1.0, y = -1.0` through the helper's expression → confirm it panics in debug (so the comment's claim is true) and that the current test's generator can never produce opposite signs.
- **R4-e (R3-P3).** The four unused strategies and their macro are gone; `corner_or_any_i16` remains; no `#[allow(dead_code)]` left in `lib.rs`. `grep -c 'allow' karpal-algebra/src/lib.rs`.
- **R4-f.** `cargo fmt` reformatted the files — confirm **no semantic change** rode along: `git show d389440 --stat` and read every non-test hunk.

## Fresh pass (light — the diff is one small commit)

Anything in `d389440` that isn't what it claims. The crate's cumulative diff was reviewed three times; don't re-survey it.

## Verification instructions

Read-only main tree (on the branch at `d389440`); scratch copies under `/tmp`. **Delete `proptest-regressions/` before every mutation run.** Gates: 107/107/107; clippy 0; `-D missing-docs` 0; fmt; workspace 1307; discovery `--features lonis` 150.

## Output format

Findings **P1/P2/P3**. R4-a needs the **mutant table** (mutant → exhaustive test → fails?). R4-b needs the **residual list**. **Convergence verdict** final line: `CONVERGED` (zero P1/P2) or `NOT CONVERGED` (list). Rule-7 footer.
