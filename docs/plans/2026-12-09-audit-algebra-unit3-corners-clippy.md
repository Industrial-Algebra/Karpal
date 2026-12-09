# Plan — karpal-algebra audit, unit 3: corner-inclusive property tests + clippy (F8, F10)

**Unit:** 3 · **Depends on:** unit 2 (`0acf3db`) · **Dispatch class:** Generation (deepseek) · **Followed by:** round 2 (convergence)
**Origin:** round 1's F8 (P2 — a corner-specific `implies` mutation survived all 63 tests; proptest ranges exclude `MIN`/`MAX`/`0`) and F10 (P2 — 18 `bool_assert_comparison` lints).

## The doctrine this unit implements

From unit 1's mutation probe: **`any::<i16>()` is uniform over 65536 values — a full-width proptest meets `MIN` in ~0.4% of runs.** A widened range is not a corner test. This unit makes corners *deterministically present* in every property via a `corner_or_any` strategy, and adds explicit deterministic regressions for each documented corner.

## Files

`karpal-algebra/src/heyting.rs`, `lattice.rs`, `bounded_lattice.rs`, `semiring.rs`, `abelian.rs`, `group.rs`, `lib.rs` (test-support only). **Test code only** (`#[cfg(test)]` modules) plus one `#[cfg(test)]` test-support module in `lib.rs`. Zero library lines. Zero doc-comment lines.

## Part A — a corner-inclusive strategy (test support)

Add to `lib.rs`, after the `pub mod` lines:

```rust
#[cfg(test)]
mod test_support {
    //! Shared proptest strategies. `any::<T>()` samples uniformly, so a
    //! full-width integer strategy meets `MIN`/`MAX` in well under 1% of
    //! runs (unit 1 measured ~0.4% for `i16`). Every numeric law property
    //! in this crate draws from `corner_or_any` instead: corners are
    //! injected deterministically-often so a mutation that is wrong only
    //! at a corner fails on the first run, not the 256th.
    use proptest::prelude::*;

    /// The corners of an integer type, in the order a law is most likely
    /// to break: the two extremes, their neighbours, and the identities.
    macro_rules! int_corners {
        ($t:ty) => {
            vec![
                <$t>::MIN,
                <$t>::MIN + 1,
                -1,
                0,
                1,
                <$t>::MAX - 1,
                <$t>::MAX,
            ]
        };
    }

    pub fn corner_or_any_i16() -> impl Strategy<Value = i16> {
        // 50% of draws come from the corner list, 50% uniform.
        prop_oneof![
            Select::new(int_corners!(i16)),
            any::<i16>(),
        ]
    }
}
```

and the same for `i8`, `i32`, `i64`, `i128` (`corner_or_any_i8`, … — a small macro that generates all four is fine). `Select::new` takes a `Vec`; `prop_oneof!` weights branches equally. The strategies are **signed-only** — `int_corners!` uses `-1`, which is not an unsigned literal; unsigned corner strategies are out of scope.

## Part B — Heyting gets its first property tests (F8's headline)

In `heyting.rs`, add a `#[cfg(test)] mod law_tests` (the crate convention — `group.rs`, `ring.rs`, `field.rs`, `semiring.rs` all have one) using `crate::test_support::corner_or_any_i16` for `a`, `b`, `c`:

1. `residuation(a, b, c)`: `prop_assert_eq!(c <= a.implies(b), a.meet(c) <= b)` — **the defining law**; this is the one whose corner mutation survived round 1.
2. `implies_identity(a)`: `prop_assert_eq!(a.implies(a), i16::top())`.
3. `modus_ponens(a, b)`: `prop_assert_eq!(a.meet(a.implies(b)), a.meet(b))`.
4. `neg_is_implies_bottom(a)`: `prop_assert_eq!(a.neg(), a.implies(i16::bottom()))`.
5. `double_negation_inflation(a)`: `prop_assert!(a <= a.neg().neg())` — **the corrected F1 direction**.
6. `double_negation_elimination_is_NOT_a_law` — a deterministic `#[test]`, **not** a proptest property (there is no value to sample; the point is the single counterexample): `assert!(!(0i16.neg().neg() <= 0))` with the comment `// ¬¬a ≤ a is double-negation elimination — the Boolean axiom. The integer instance refutes it; the doc says so. This test pins that the instance stays non-Boolean.` **If this test ever fails, someone made the integer instance Boolean by accident — or fixed the doc's counterexample without changing the instance. Both are wrong.**
7. `distributivity(a, b, c)`: `prop_assert_eq!(a.meet(b.join(c)), a.meet(b).join(a.meet(c)))`.

Also cover `bool` with a 2×2×2 exhaustive `#[test]` for residuation (three nested `for` over `[false, true]`) — `bool` is a separate hand-written impl and the macro strategy doesn't reach it.

**Mandatory mutation probe (scratch copy under `/tmp`)**: re-create round 1's surviving mutant — in the `impl_heyting_for_ord!` body, make `implies` return `bottom()` when `a == MIN + 1 && b == MAX` (else the correct value). Run `cargo test -p karpal-algebra heyting` **three times at default case count**. **All three runs must fail** in `residuation`. Report the minimal failing input proptest finds. Restore. Then mutate again — swap the `top()`/`other` branches — confirm the existing fixed-example tests *and* the new proptests fail. Report both results. A corner strategy that doesn't catch the corner mutant on the first run is not a corner strategy.

## Part C — the remaining bounded ranges widen to corners

- `abelian.rs:44` `i16_commutativity(a in -100i16..100i16, b in -100i16..100i16)` → `corner_or_any_i16()` ×2.
- `group.rs:127` `combine_inverse_is_combine_invert(a in -50i16..50i16, …)` → `corner_or_any_i16()` ×2.
- `semiring.rs` and `ring.rs` proptests were widened to `any::<i16>()` in unit 1 — **switch them to `corner_or_any_i16()`** so corners are deterministic (unit 1 established `any` alone misses them). Keep `lattice.rs`/`bounded_lattice.rs`'s `i32` proptests on `any::<i32>()` for now (they test min/max which is total); add one `#[test] fn lattice_corner_grid()` that exhaustively checks the five lattice laws over the 7-element `int_corners!(i32)` × 3 (343 triples — cheap, deterministic).

## Part D — F10: the 18 `bool_assert_comparison` lints

Sites: `bounded_lattice.rs` (2), `heyting.rs` (10), `lattice.rs` (2), `semiring.rs` (4). Mechanical: `assert_eq!(x, true)` → `assert!(x)`; `assert_eq!(x, false)` → `assert!(!x)`. Do not change any *value* compared — only the macro form. After this, `cargo clippy -p karpal-algebra --all-features --all-targets -- -D warnings` must be **0**.

## Part E — CI gates for this crate (mirror core's, scoped)

In `.github/workflows/ci.yml`, duplicate the three karpal-core audit steps for karpal-algebra **in the same jobs**, each scoped `-p karpal-algebra`, each with the comment `# widen to --workspace as the 0.10 crate audit clears each crate`:
- `Clippy (all targets, all features)` → `cargo clippy -p karpal-core -p karpal-algebra --all-features --all-targets -- -D warnings` (extend the existing step's package list rather than adding a near-duplicate step — keep one step, two packages).
- `Docs (deny missing docs)` → `RUSTDOCFLAGS='-D warnings -D missing-docs' cargo doc -p karpal-core -p karpal-algebra --no-deps` (extend the existing step; **the `-D missing-docs` flag must be present** — R5-5).
- `verification.yml`'s `karpal-core no_std library build` → add `-p karpal-algebra` to the same step.

Verify the YAML still parses (`python3 -c "import yaml; yaml.safe_load(open('.github/workflows/ci.yml')); yaml.safe_load(open('.github/workflows/verification.yml'))"`), and that **no existing line was removed** — only package lists extended.

## Verify gate (the implementer's, before reporting)

1. Mutation probe from Part B — both mutants, three runs each, report the minimal inputs.
2. A **second** mutation: in `semiring.rs`'s integer `add`, revert `wrapping_add` → `+`. Run `cargo test -p karpal-algebra semiring` three times at default cases. Report how many of three runs fail (the corner strategy should make it ≥2/3; the deterministic `max_add_one_wraps` from unit 1 makes the *suite* fail 3/3 regardless — report both numbers).
3. All gates: 72 + new tests, all three configs; clippy all-targets **0**; `-D missing-docs` exit 0; fmt; `cargo test --workspace` (expect 1272 + new); `cargo test -p karpal-discovery --features lonis` 150 (the suite the core audit left red — now in every gate).

## Constraints

Test code + `lib.rs` test-support module + CI YAML only. No library code. No doc comments. No `git`. `cargo fmt --all --check` passes.

## Report

Files touched; **all three mutation-probe results with exact outputs**; test counts (all three configs, workspace, discovery-lonis); clippy 0 confirmation; the CI diff (`git diff .github/` pasted — must show only package-list extensions); ambiguities and resolutions.
