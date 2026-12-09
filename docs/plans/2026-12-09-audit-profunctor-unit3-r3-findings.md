# Plan — karpal-profunctor audit, unit 3: round-3 findings R3-1 (P1), R3-2 (P2)

**Unit:** 3 · **Depends on:** unit 2 (`697ac6a`) · **Dispatch class:** Generation (deepseek) · **Followed by:** round 4 (convergence)
**Origin:** round 3: **1 P1 / 1 P2.** Both in `strong.rs`'s dinaturality law and its tests.

## The lesson this unit exists to enforce

Unit 2 verified the dinaturality equation before shipping — and it **passed**, because it was verified at `C = C' = i32`, where the two context-type assignments are indistinguishable. **A verification at equal types is consistent with the wrong equation; it does not establish the right one.** Verify-before-ship must use *heterogeneous* types wherever the law mentions two types.

## File

`karpal-profunctor/src/strong.rs` — doc comments + `law_tests` only. Zero library lines.

## R3-1 (P1) — dinaturality names the context types backwards

**Defect (`strong.rs:21–26`):** for `h: C -> C'`, both sides of dinaturality live in `P<A×C, B×C'>`. The left side is `lmap(id × h, ·)`, which **consumes** `C` and needs a `first` already at `C'`; the right side is `rmap(id × h, ·)`, which **produces** `C'` from a `first` at `C`. The written annotation puts `C` on the left's `first` and `C'` on the right's — reversed. At `i32 = i32` it typechecks anyway; at `C = i16, C' = i32` the documented form fails E0308.

**Fix — replace the bullet verbatim:**
```rust
/// - **The untouched context is untouched (dinaturality):** for any
///   `h: C -> C'`, `lmap(|(a, c)| (a, h(c)), first(p)) ==
///   rmap(|(b, c)| (b, h(c)), first(p))`, where **both sides have type
///   `P<A × C, B × C'>`** and the two `first`s are instantiated at
///   different context types: the **left** `first` is at `C'` (it consumes
///   what `id × h` produces), the **right** `first` is at `C` (it produces
///   what `id × h` consumes). Mapping the context before or after `first(p)`
///   gives the same function `A × C -> B × C'`.
```

**Fix the test** `fnp_first_untouched_context` — it currently instantiates `h: i32 -> i32`, which cannot detect the reversal. **Replace with a heterogeneous instantiation**, `C = i16`, `C' = i32`:
```rust
        #[test]
        fn fnp_first_untouched_context(a in any::<i32>(), c in any::<i16>()) {
            // Dinaturality in the context, at DISTINCT context types so the
            // two `first`s' types are pinned by the compiler:
            //   lmap(id × h, first_{C'}(p)) == rmap(id × h, first_C(p))
            // with h: i16 -> i32. Both sides: (i32, i16) -> (i32, i32).
            let h = |c: i16| i32::from(c).wrapping_add(1);
            let lhs = FnP::lmap(
                move |(a, c): (i32, i16)| (a, h(c)),
                FnP::first::<i32, i32, i32>(fnp_p()), // first at C' = i32
            );
            let rhs = FnP::rmap(
                move |(b, c): (i32, i16)| (b, h(c)),
                FnP::first::<i32, i32, i16>(fnp_p()), // first at C = i16
            );
            prop_assert_eq!(lhs((a, c)), rhs((a, c)));
        }
```
**The types in the two `first` calls are the finding.** If you find yourself able to swap them and still compile, you've instantiated `C = C'` — stop. (At `i16 ≠ i32` the swap fails E0308 — confirm that by trying it once in scratch and report the error.)

**`forget_first_untouched_context`** — give it the same heterogeneous treatment: `lmap(id × h, first_{i32}(p))` vs `rmap(id × h, first_{i16}(p))` on `ForgetF<i32>`, plus the existing read-of-`(a, h(c))` equality.

## R3-2 (P2) — "the `h = id` specialization" is a false label

**Defect (`strong.rs:124–135`):** substituting `h = id` into dinaturality gives `lmap(id, first(p)) == rmap(id, first(p))` — **tautological** under the Profunctor identity laws, true for any `first` whatsoever, including a context-corrupting one. The test `fnp_first_preserves_context` actually asserts something *stronger and different*: that `first(p)` returns the context unchanged **and** the focused output is independent of the context. That's a legitimate direct assertion — it just isn't a specialization of dinaturality.

**Fix — replace the test's doc comment verbatim:**
```rust
        /// Direct context-preservation: `first(p)` returns the context
        /// unchanged and its focused output does not depend on the context.
        /// This is NOT a specialization of dinaturality — `h = id` there
        /// collapses to `lmap(id, x) == rmap(id, x)`, a tautology. It is a
        /// separate, stronger statement about `first` itself, kept because
        /// it is the direct optic-level guarantee ("the untouched part is
        /// untouched") that dinaturality only implies indirectly.
```
Leave the body as is.

## Verify-before-ship — heterogeneous, mandatory

In a scratch crate:
1. Instantiate the **corrected** equation at `C = i16, C' = i32` on `FnP` — must compile and hold on 3 inputs. Print both sides.
2. Instantiate the **reversed** assignment (left `first` at `i16`, right at `i32`) — must **fail to compile** (E0308). Report the error. This proves the test's types are load-bearing.
3. Same corrected equation on `ForgetF<i32>` — holds.
4. `FnP` at `C = C' = i32` as a sanity check — holds (and note that it would ALSO have held with the reversed assignment — that is the R3-1 lesson).

## Mutation probe

`first(p)(a, c) = (p(a) + c, c)` — the reviewer's context-preserving-but-dinaturality-breaking mutant (type-erased at `i32 = i32`, so it only instantiates in a same-type scratch; that's fine, the *test* at `i16/i32` still rejects it because the mutant can't be written heterogeneously without panicking on the `i16` path — **report what actually happens**: does the heterogeneous test fail to compile against the mutant, or fail at runtime? Either is a rejection; say which). 3 runs, cache cleared.

## Constraints

`strong.rs` doc comments + `law_tests` only. No `git` mutations. fmt, clippy 0, `-D missing-docs` 0.

## Completion

```bash
rm -rf karpal-profunctor/proptest-regressions
for c in "" "--no-default-features" "--no-default-features --features alloc"; do cargo test -p karpal-profunctor $c 2>&1 | grep -E '^test result' | head -1 | grep -oE '[0-9]+ passed; [0-9]+ failed'; done
cargo clippy -p karpal-profunctor --all-targets --all-features -- -D warnings 2>&1 | grep -cE '^error(\[|:)'
RUSTDOCFLAGS='-D warnings -D missing-docs' cargo doc -p karpal-profunctor --no-deps >/dev/null 2>&1; echo "exit=$?"
cargo fmt --all --check && echo FMT-OK
```

## Report

The **verify-before-ship table** (step 1–4, with the E0308 text from step 2); the mutation result (compile-rejected or runtime-rejected, 3 runs); counts ×3; ambiguities.
