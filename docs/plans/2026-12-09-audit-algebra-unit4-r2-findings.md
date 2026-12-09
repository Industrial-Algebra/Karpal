# Plan — karpal-algebra audit, unit 4: round-2 findings R2-1 … R2-4

**Unit:** 4 · **Depends on:** unit 3 (`18f0578`) · **Dispatch class:** Generation (deepseek) · **Followed by:** round 3 (convergence)
**Origin:** round 2 (`docs/plans/audit-0.10-karpal-algebra-r2.md`): **0 P1 / 3 P2 / 1 P3.** All reproduced by the orchestrator.

## The lesson this unit exists to fix

Unit 3 claimed the corner strategy makes a corner mutant fail "3/3 at default cases." The round-2 reviewer **cleared `proptest-regressions/` between runs** — and the mutant then survived **1 in 3 runs** (reproducibly at `PROPTEST_RNG_SEED=3`). Our 3/3 was regression-persistence making failures sticky. The support module's doc says corners are "injected deterministically-often" — **false**: `prop_oneof!` is probabilistic. This unit replaces the probabilistic claim with a *deterministic* exhaustive check, and corrects the doc that lied.

## Files

- `karpal-algebra/src/lib.rs` — `test_support` doc + a new `corner_triples!` helper (test-only)
- `karpal-algebra/src/heyting.rs` — exhaustive corner residuation test
- `karpal-algebra/src/semiring.rs`, `ring.rs`, `group.rs`, `abelian.rs`, `lattice.rs`, `bounded_lattice.rs` — exhaustive corner tests for each law that has a proptest (small)
- `karpal-algebra/src/field.rs` — R2-1 tolerance fix + regression
- `karpal-algebra/src/semiring.rs`, `module.rs` — R2-3 caveat additions (doc comments)
- `karpal-algebra/src/module.rs`, `vector_space.rs` — R2-4 markers

## R2-2 (P2) — deterministic corner coverage replaces the probabilistic claim

**Defect:** `prop_oneof![corners, any]` gives each draw a 50% chance of a corner, but a 3-variable property needs all three at specific corners — probability per case ≈ (1/7)³ × (1/2)³ ≈ 0.02%. Over 256 cases that's ~5% per run. The support doc's "injected deterministically-often" is false, and the contract's 3/3 was contamination.

**Fix, part 1 — the doc (`lib.rs` `test_support`).** Replace the module doc with:

```rust
    //! Shared proptest strategies. `any::<T>()` samples uniformly, so a
    //! full-width integer strategy meets `MIN`/`MAX` in well under 1% of
    //! runs (unit 1 measured ~0.4% for `i16`). `corner_or_any` injects
    //! corners with probability 1/2 per draw — **probabilistically**: a
    //! three-variable property sees a specific corner triple in ~5% of
    //! 256-case runs. It raises the odds; it does not guarantee them.
    //! The *guarantee* comes from `corner_triples!`, which enumerates the
    //! full 7³ corner Cartesian product exhaustively (343 cases, cheap,
    //! deterministic). Every law property in this crate pairs a
    //! `corner_or_any` proptest (breadth) with an exhaustive corner check
    //! (certainty at the corners). A mutation wrong only at a corner
    //! fails the exhaustive check on every run.
```

**Fix, part 2 — the exhaustive helper.** In `test_support`:

```rust
    /// Enumerate every triple from the 7-element corner list of `$t`
    /// (343 combinations) and run `$body` on each. Deterministic: this,
    /// not the `corner_or_any` proptests, is what guarantees a corner-
    /// only mutation fails on every run.
    macro_rules! corner_triples {
        ($t:ty, $a:ident, $b:ident, $c:ident, $body:expr) => {
            for &$a in int_corners!($t) {
                for &$b in int_corners!($t) {
                    for &$c in int_corners!($t) {
                        $body
                    }
                }
            }
        };
    }
    pub(crate) use corner_triples;

    /// Same for pairs (49 combinations).
    macro_rules! corner_pairs {
        ($t:ty, $a:ident, $b:ident, $body:expr) => {
            for &$a in int_corners!($t) {
                for &$b in int_corners!($t) {
                    $body
                }
            }
        };
    }
    pub(crate) use corner_pairs;
```

**Fix, part 3 — an exhaustive test for every law that has a proptest.** For each `law_tests` module, add `#[test] fn <law>_corner_exhaustive()` using `corner_triples!`/`corner_pairs!` on `i16` with the same assertion as the proptest:
- `heyting.rs`: `residuation_corner_exhaustive` (triples — **this is the one that caught round 1's mutant**), `modus_ponens_corner_exhaustive` (pairs), `distributivity_corner_exhaustive` (triples), `implies_identity` (singles: iterate `int_corners!`), `neg_is_implies_bottom` (singles).
- `semiring.rs`: `add_associativity` (triples), `mul_associativity` (triples), `left_distribution`/`right_distribution` (triples), `add_commutativity`/`mul_commutativity` (pairs).
- `ring.rs`: its two laws (whatever arity their proptests use).
- `group.rs`: `left_inverse`/`right_inverse` (singles), `combine_inverse_is_combine_invert` (pairs).
- `abelian.rs`: `commutativity` (pairs).
- `lattice.rs` already has `lattice_corner_grid` (343 triples) — confirm it covers all five laws; add any it lacks.
- `bounded_lattice.rs`: `join_bottom_identity`/`meet_top_identity`/absorption (singles).

Each exhaustive test is a few lines; put them next to their proptest. **Mandatory probe:** the `(MIN+1, MAX)` mutant — `rm -rf karpal-algebra/proptest-regressions`, then run `cargo test -p karpal-algebra heyting` **five times** with `PROPTEST_RNG_SEED` unset. **All five must fail** in `residuation_corner_exhaustive` (not the proptest). Report the five results. Then run with `PROPTEST_RNG_SEED=3` — the seed the reviewer found surviving — must still fail. Restore.

## R2-1 (P2) — the relative tolerance underflows

**Defect:** `field.rs:158` — `|l−r| ≤ max(|l|,|r|)·1e-12` is **exactly `0.0`** when `l`, `r` are subnormal (the product underflows). A 1-ULP difference (`from_bits(1)`) is rejected. Input `a = 3.773035157492667e-308`, `b = 766868.0`.

**Fix:** ULP-aware comparison — the correct tool for "two roundings of the same quotient":

```rust
            // Compare in ULPs, not with a relative epsilon: for subnormal
            // results max(|l|,|r|)·ε underflows to exactly 0.0 and rejects a
            // legitimate 1-ULP rounding difference (R2-1). Two roundings of
            // the same quotient differ by a handful of ULPs; 16 is generous.
            let ulps = |x: f64, y: f64| -> u64 {
                let (bx, by) = (x.to_bits() as i64, y.to_bits() as i64);
                (bx - by).unsigned_abs()
            };
            prop_assert!(ulps(left, right) <= 16, "a/b={}, a*b^-1={}", left, right);
```
(If both `left` and `right` are NaN or equal, the ULP distance is 0 or the bits match — handle `left == right || (left.is_nan() && right.is_nan())` as an automatic pass before the ULP check, since NaN bits are not ordered.) Keep the same for `f32` (`to_bits() as i32`).

Add a **deterministic regression**: `#[test] fn subnormal_quotient_one_ulp_apart_passes()` with the exact pair above, asserting the ULP distance is ≤ 16 and that the old relative tolerance would have rejected it (`assert!((l-r).abs() > l.abs().max(r.abs())*1e-12)` with a comment: this pins why the comparison is in ULPs).

## R2-3 (P2) — two caveat gaps

**Defect a:** the Semiring caveat states zero-annihilation holds but `0.0f64.mul(f64::INFINITY)` is `NaN`. **Defect b:** the Module caveat attributes failures to overflow only, but intermediate **underflow** loses the whole result with finite operands: `1e-200.scale(1e-200).scale(1e200)` is `0.0` while `1e-200.scale(1e-200.mul(1e200))` is `1e-200`.

**Fix a** — in the Semiring caveat (and `Ring`/`Field` which duplicate it), add a bullet:
```rust
/// - **Zero does not annihilate infinities**: `0.0 * f64::INFINITY` is
///   `NaN`, not `0.0`, so the annihilation law fails for non-finite
///   operands.
```
Insert after the "`inf` and `NaN` have no inverse" bullet.

**Fix b** — in the Module caveat, replace the scalar-action bullet's text so it reads:
```rust
/// - The scalar-action laws fail at **overflow and underflow**:
///   `(f64::MAX.scale(2.0)).scale(0.5)` is `inf` while
///   `f64::MAX.scale(1.0)` is `f64::MAX`; and with finite, non-extreme
///   operands, `1e-200.scale(1e-200).scale(1e200)` is `0.0` (the middle
///   product underflows to zero) while `1e-200.scale(1e-200.mul(1e200))`
///   is `1e-200` — the result is lost entirely, not merely rounded.
///   Tuple instances inherit these failures coordinatewise.
```
And in the shared caveat block's closing paragraph, change "For finite operands away from overflow, the laws hold to within rounding." to "For finite operands away from overflow **and underflow**, the laws hold to within rounding." — on every trait that carries the block (Semiring, Ring, Field, Group, Module).

**Verify-before-ship** (scratch crate): run all three new expressions and confirm the stated values: `0.0f64.mul(f64::INFINITY) == NaN`; `1e-200f64.scale(1e-200).scale(1e200) == 0.0`; `1e-200f64.scale(1e-200f64.mul(1e200)) == 1e-200`. Report.

## R2-4 (P3) — markers

Add `// Approximate instance — see the trait's floating-point caveat.` above `impl Module<f32> for f32`, `impl Module<f64> for f64` (`module.rs:44,50`) and the two in `vector_space.rs:12,13`.

## Constraints

- Test code + `test_support` + the specified doc-comment additions only. No library code changes. No `git` state mutations.
- `cargo fmt --all --check` passes. Clippy 0. `-D missing-docs` 0.

## Completion (filtered)

```bash
rm -rf karpal-algebra/proptest-regressions
for i in 1 2 3 4 5; do cargo test -p karpal-algebra heyting 2>&1 | grep -E '^test result' | head -1 | grep -oE '[0-9]+ passed; [0-9]+ failed'; done   # 5 identical, all passed (clean tree)
for c in "" "--no-default-features" "--no-default-features --features alloc"; do cargo test -p karpal-algebra $c 2>&1 | grep -E '^test result' | head -1 | grep -oE '[0-9]+ passed; [0-9]+ failed'; done
cargo clippy -p karpal-core -p karpal-algebra --all-targets --all-features -- -D warnings 2>&1 | grep -cE '^error(\[|:)'
RUSTDOCFLAGS='-D warnings -D missing-docs' cargo doc -p karpal-core -p karpal-algebra --no-deps >/dev/null 2>&1; echo "exit=$?"
cargo fmt --all --check && echo FMT-OK
```

## Report

Files touched; the **five-run mutation probe** (each run's result, with regressions cleared) **and** the `PROPTEST_RNG_SEED=3` result; the R2-1 regression's two assertions; the R2-3 verify-before-ship values; test counts ×3; ambiguities and resolutions.
