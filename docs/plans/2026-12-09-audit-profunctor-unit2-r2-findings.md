# Plan — karpal-profunctor audit, unit 2: round-2 findings R2-1 … R2-5

**Unit:** 2 · **Depends on:** unit 1 (`de53224`) · **Dispatch class:** Generation (deepseek) · **Followed by:** round 3 (convergence)
**Origin:** round 2 (`docs/plans/audit-0.10-karpal-profunctor-r2.md`): **2 P1 / 2 P2 / 1 P3.** Two law statements written verbatim from unit 1's contract are **false** (R2-1, R2-2), one is **malformed** and its test asserts a specialization rather than the law (R2-4), two tests leave the coherence domain (R2-3), one law is a slogan (R2-5). The code is sound; the tests are mostly sound; the **prose** is what's wrong.

## Doctrine this unit enforces

R5-1 / F1: a false law statement is a P1 regardless of code. The reviewer has **already derived and probed** the corrected forms below on both `FnP` and `ForgetF`. Use them **verbatim**. Do not rephrase. Where a test must change, change it to instantiate **exactly** the written equation.

## Files

`karpal-profunctor/src/strong.rs`, `traversing.rs` — doc comments and `law_tests` code only. Zero library lines.

## R2-1 (P1) — Strong unit coherence: the written equation returns `(B, ())`

**Defect:** `strong.rs:25–26` — "`|(a, ())| first(p)(a, ())` composed with `|a| (a, ())` is `p`" evaluates to `A -> (B, ())`, not `A -> B`. The test `fnp_first_unit_coherence` correctly projects; the doc doesn't.

**Fix — replace the bullet verbatim:**
```rust
/// - **Unit coherence:** adding and then removing a `()` context recovers `p`:
///   `dimap(|a| (a, ()), |(b, ())| b, first(p)) == p`.
///   (For `ForgetF` the covariant projection is ignored, as always — the law
///   reduces to "reading `(a, ())` is reading `a`".)
```

## R2-2 (P1) — Traversal identity: false for `ForgetF`

**Defect:** `traversing.rs:42–43` — "`wander(get_all, modify_all, |a| a)` updates every focus to itself, leaving the structure unchanged." For `ForgetF<i32>` with the vector traversal, the result is the **sum** `3` for input `[1, 2]` — a number, not a structure.

**Fix — replace the bullet verbatim:**
```rust
/// - **Traversal identity (per representation):** with `p = |a| a`,
///   `wander(get_all, modify_all, p)` is the identity **update** for `FnP` —
///   the structure is returned unchanged. For `ForgetF<R>` it is the identity
///   **summary**: the fold of `get_all` over the monoid, with no per-focus
///   change (`ForgetF<i32>` on `[1, 2]` yields `3`, not `[1, 2]`). These are
///   different equations because the two instances interpret the same
///   traversal differently (update vs. read); neither is a law of the trait
///   in structural terms.
```
Confirm the existing test `forget_traversal_identity_reads_every_focus` asserts the **sum** (it's named for it) — it does; leave it.

## R2-4 (P2) — Strong context law malformed; test asserts a specialization

**Defect:** `strong.rs:21–23` — the written RHS is `|(a, c)| (|(b, _)| (b, h(c))) ∘ first(p)`, which doesn't parse as the dinaturality equation. The test (`fnp_first_untouched_context`, lines 108–112) discards the returned context and rebuilds `h(c)` from the *input* — a context-preservation specialization, not dinaturality.

**Fix — replace the bullet verbatim with the pointfree form:**
```rust
/// - **The untouched context is untouched (dinaturality):** for any
///   `h: C -> C'`, `lmap(|(a, c)| (a, h(c)), first(p)) ==
///   rmap(|(b, c)| (b, h(c)), first(p))` — where the `first` on each side is
///   instantiated at the context type that makes the sides meet (`C` on the
///   left's `first`, `C'` on the right's). Mapping the context before or after
///   `first(p)` gives the same function `A × C -> B × C'`.
```

**Fix the test** `fnp_first_untouched_context` to instantiate **exactly that equation**:
```rust
        #[test]
        fn fnp_first_untouched_context(a in any::<i32>(), c in any::<i32>()) {
            let h = |c: i32| c.wrapping_add(1);
            // LHS: lmap(id × h, first_C(p))   — map context IN
            let lhs = FnP::lmap(|(a, c): (i32, i32)| (a, h(c)), FnP::first::<i32, i32, i32>(fnp_p()));
            // RHS: rmap(id × h, first_C'(p)) — map context OUT. Since h: i32 -> i32 here,
            // both firsts are at i32; the equation is still the dinaturality one (the
            // two sides are DIFFERENT compositions that must agree pointwise).
            let rhs = FnP::rmap(|(b, c): (i32, i32)| (b, h(c)), FnP::first::<i32, i32, i32>(fnp_p()));
            prop_assert_eq!(lhs((a, c)), rhs((a, c)));
        }
```
Keep the existing context-preservation assertion as a **separate** test `fnp_first_preserves_context` (renamed from the current body) with a comment: "specialization of dinaturality at `h = id`; kept as the direct statement that `first(p)` leaves `C` alone."

`forget_first_untouched_context` — update to the dinaturality **read-only reading**: `lmap(id × h, first(p)) == first(p)` composed with `|a| (a, h(anything))`? For `ForgetF`, `rmap` is unobservable, so the law reduces to: **reading `(a, h(c))` equals reading `(a, c)` for any `h`** — the summary is independent of the context *and of any map on it*. Assert that with the comment "the read-only degenerate reading of dinaturality: both `lmap(id×h)` and `rmap(id×h)` collapse to 'context ignored'."

**Mutation probe**: the context-zeroing stand-in (`first` → `|(a, c)| (pab(a), zeroed::<C>())`) must fail the **new** `fnp_first_untouched_context` (the reviewer confirmed it fails the corrected equation). 3 runs, cache cleared.

## R2-3 (P2) — the two `wander_naturality` tests leave the coherence domain

**Defect:** `traversing.rs:295–299, 315–317` — on the RHS, `get_all` and `modify_all` don't describe the same traversal (getter enumerates `0`, modifier supplies `7` for input `[0]`). The tests pass only because each instance ignores one callback.

**Fix:** make both RHS callbacks describe the **same** mapped traversal.
- `fnp_wander_naturality`: RHS `get_all = |s| s.iter().map(|&a| f(a)).collect()` AND `modify_all = |s, k| s.iter().map(|&a| k(f(a))).collect()` — both apply `f` to each focus; `p` applied to the mapped focus; then `g` on the result (via `rmap`). The equation: `wander(get_all, modify_all, dimap(f, g, p)) == rmap(g, dimap(|s| s, |s| s, wander(get_all∘f, modify_all∘f, p)))` — **state this equation in the test's doc comment** and instantiate it.
- `forget_wander_naturality`: RHS getter enumerates `f`-mapped foci; the modifier (ignored by ForgetF but must still be coherent) maps `f` over foci too. Equation: `wander(get_all, modify_all, lmap(f, p)) == wander(get_all∘f, modify_all∘f, p)` (for ForgetF, `g` is unobservable). State it in the doc comment.

**Verify coherence in-test**: add to each a one-line assertion that for the sample `s`, `rhs_get_all(&s)` equals the foci `rhs_modify_all` would visit — (you can check this by making `modify_all` record the foci it sees into a `RefCell<Vec<_>>` and comparing). If that's too heavy, at minimum assert `rhs_get_all(&s) == s.iter().map(f).collect::<Vec<_>>()` explicitly.

## R2-5 (P3) — traversal composition is a slogan

**Fix — replace the bullet verbatim:**
```rust
/// - **Traversal composition:** for traversals `t = (get, mod)` on `S` yielding
///   foci `A` and `u = (get', mod')` on `A` yielding foci `B`, their
///   composition is `(get ∘⃗ get', mod ∘ mod')` where
///   `get''(s) = get(s).flat_map(get')` and
///   `mod''(s, k) = mod(s, |a| mod'(a, k))`. Then
///   `wander(get'', mod'', p) == wander(get, mod, wander(get', mod', p))`.
///   (Tested on nested `Vec<Vec<i32>>`.)
```
Confirm `fnp_traversal_composition` instantiates **that** equation (nested vectors, flattened vs. nested `wander`). If it instantiates something slightly different, align the test to the equation — or report the difference.

## Verify-before-ship (mandatory)

For each corrected law, in a scratch crate: evaluate both sides on 3 sample inputs for `FnP` and `ForgetF<i32>` and print them. **Every equation must hold.** Report the table. If any corrected equation fails on an instance, STOP — report; do not ship.

## Constraints

Doc comments + `law_tests` only. No library lines. No `git` mutations. `cargo fmt`, clippy 0, `-D missing-docs` 0.

## Completion

```bash
rm -rf karpal-profunctor/proptest-regressions
for c in "" "--no-default-features" "--no-default-features --features alloc"; do cargo test -p karpal-profunctor $c 2>&1 | grep -E '^test result' | head -1 | grep -oE '[0-9]+ passed; [0-9]+ failed'; done
cargo clippy -p karpal-profunctor --all-targets --all-features -- -D warnings 2>&1 | grep -cE '^error(\[|:)'
RUSTDOCFLAGS='-D warnings -D missing-docs' cargo doc -p karpal-profunctor --no-deps >/dev/null 2>&1; echo "exit=$?"
cargo fmt --all --check && echo FMT-OK
```

## Report

Files touched; the **verify-before-ship table** (equation × instance × 3 inputs → holds?); the **mutation result** (3 runs, cache cleared); counts ×3; whether `fnp_traversal_composition` already matched the R2-5 equation; ambiguities.
