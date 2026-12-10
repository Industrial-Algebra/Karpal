# Plan — karpal-free audit, unit 4: round-2 findings (R2-1 … R2-8)

**Unit:** 4 · **Depends on:** `b4a299f` · **Dispatch class:** Generation (deepseek) · **Followed by:** round 3
**Origin:** `audit-0.10-karpal-free-r2.md` — 6 P1 / 2 P2 / 1 P3. **All reproduced by the orchestrator.** R2-9 (P3) fixed here too.

## The doctrine of this unit — earned the hard way

R2-1 exists because a corrected claim was generalized from **one** compiled probe to five files. **No sentence in this unit ships unless the thing it describes was compiled or executed.** Every fix below carries its verification. Where a claim cannot be made true, say what *is* true.

## Files

`karpal-free/src/{yoneda,codensity,ran,density,cofree,free_alt,day,lib}.rs`, `karpal-free/README.md`, `book/src/reference/free-constructions.md`, `book-ja/src/reference/free-constructions.md`, `ROADMAP.md`, `CHANGELOG.md`. **Zero library logic** except the one test rewrite (R2-8).

---

## R2-1 (P1) — six marker claims still don't compile: ALL bounded markers fail

**Verified:** `type Of<T: 'static> = X<OptionF, T, …>` → **E0310 for Yoneda, Codensity, FreeAp, Freer, FreeAlt, AND Density**. The compiler's suggestion is the impossible `'static + 'static`. Uniform.

**The real mechanism** (state this): each of these structs declares `A: 'static` **on the type parameter itself**. `HKT::Of<T>` is unbounded in core's trait, and an impl may not strengthen a GAT's bounds — so the marker cannot promise what the struct demands. The `'static` originates in each representation's unbounded `Box<dyn Fn(..) -> A>` (Density: `dyn DensityDyn<W, A>`), which forces the struct to require `A: 'static`.

**Fix — every marker note** (`YonedaF`, `CodensityF`, `FreeApF`, `FreerF`, `FreeAltF`, `DensityF`) and the two type-level notes (`Yoneda`, `Density`):
- An `HKT` marker **cannot be written**, with or without `T: 'static` on `Of` — and say why (above).
- Not a GAT limitation: the five markers whose structs do *not* require `'static` (`Lan`, `Day`, `Coyoneda`, `Free`, `Cofree`) compile plainly.
- Keep `Density`'s note but **drop the "unlike the others" framing** — it is not unique in failing; its trait-object cause is a detail, one sentence at most.
- `Functor` block (verified): `Lan`/`Coyoneda` → E0310 on `A`, `B`; `Day`/`Yoneda` → E0310 on `A`, `B` **and** the closure. Keep those, they were right.

**Verification:** the six-marker probe table above, re-run at the end — zero "compiles with `T: 'static`" sentences in the crate.

## R2-4 (P1) — the Yoneda bijection is wrong

**As written:** `Nat(F, G) ≅ Nat(Hom(A, -), G)` — false; RHS is `G(A)`, and `F` isn't in it.
**Fix:** `Nat(Hom(A, -), F) ≅ F(A)`. Then **separate the theorem from this type** (R2-9): this `Yoneda<F, A, B>` is *not* that bijection — it is a base-type-indexed **fusion representation** `(F<B>, B → A)`, the same shape as `Coyoneda`.

**Verified by the orchestrator (read `yoneda.rs:48–56`):** `lift` **never calls `F::fmap`** — it stores the identity function. The `F: Functor` bound is on the *impl block* because that block's other method, `lower`, is the one place `F::fmap` is invoked. So the doc's "`lift` requires `F: Functor` … it needs the functor structure" is **false about `lift`**. Fix the `lift` doc comment ("Requires `F: Functor`." → say why the impl carries it: for `lower`), and in the type doc say plainly: the bound is there so that `lower` is available without adding one at the call site — a capability restriction (R2-9), not the lemma.

## R2-9 (P3) — "the benefit over Coyoneda" is vacuous

**Verified by the reviewer:** no observational distinction on the shared API. **Fix:** "the extra `F: Functor` bound is a *capability restriction*, not an additional guarantee: `Yoneda` and `Coyoneda` store the same `(F<B>, B → A)`, fuse identically, and lower with one `F::fmap`. The bound buys only that `lower` needs no extra bound at the call site." Delete "the benefit over Coyoneda is the same fusion with the stronger guarantee" and "the stronger guarantee" everywhere it appears — crate docs, README, book.

## R2-5 (P1) — Codensity's eliminator formula is wrong

**As written:** `∀R. (Nat(F, R) → R A)`. **Correct:** `Ran_F F` at `A` is `∀R. (A → F R) → F R` — literally line 37 of the same file (`∀R. (A → G R) → H R`).
**Fix:** correct the formula; explain the real limit in those terms: an eliminator `(A → F R) → F R` requires the *caller* to supply the continuation into `F`, i.e. the value must **store an `F`-effect to hand to it** — which this effect-free fragment never has. That is the honest reason, and it's better than "not dyn-safe". Update `ran.rs`'s cross-reference to match.

## R2-6 (P1) — FreeAlt's distributive equation is false for VecF

**Verified by execution.** The doc's `ap(alt_i f_i, alt_j a_j) = alt_{i,j} ap(f_i, a_j)`, with f-branches `[[10,100]]`, a-branches `[[1],[2]]`:
```
LHS  FreeAlt::ap(..).retract() = [11, 12, 101, 102]
RHS  alt_ij ap(f_i, a_j)      = [11, 101, 12, 102]
```
`ProductNode` computes `F::ap(fold(ff), fold(fa))`, which equals the equation **only when every branch yields exactly one element**. The contract's Option corner does *not* fail (`Some(11)`) — confirmed.

**Fix (doc, not logic):** state precisely what holds —
- Always: `retract(ap(ff, fa)) == F::ap(ff.retract(), fa.retract())` (the definition; test it as a property — **add** `ap_retracts_to_target_ap_over_folded_alternatives`, 3 instances).
- When each branch of both sides yields ≤ 1 element (`OptionF`, or singleton `VecF` branches): this is the branch-distributive product.
- Otherwise (`VecF` with multi-element branches): `F::ap` of the *folded* alternatives, which interleaves differently from the per-branch expansion and can differ as a vector — **state the `[11,12,101,102]` vs `[11,101,12,102]` example in the doc.**
- Delete "For cartesian targets (`VecF`) that is exactly the distributive product" — false.
- Count functions: say they count the **expanded tree** (`|ff|·|fa|`), not effects evaluated.

## R2-2 (P1) — Density's mutation claim is false

**Verified by reading + reviewer's mutant surviving 3/3.** `duplicate_over_vector_source` observes `duplicate().extract().extract()` — one scalar; `[2,2,2]` and `[8]` both give 8. "Every type-correct `extend` is observationally equivalent" is too strong (calling `k` twice is type-correct; distinguishable with a `Cell`).

**Fix (doc + the one test):**
- Replace the "# What the comonad laws pin here" section: `extract` is the **only** public observation; it applies one stored function to one source, so a mutant that preserves that scalar is invisible to the public API. Do not claim "empty mutation space". Say: the laws are checked by the `law_tests` properties; the internals are pinned only as far as `extract` can see.
- Rename `duplicate_over_vector_source` → what it actually checks (`duplicate_then_extract_twice_yields_the_extracted_value`), or **strengthen it**: add a public-surface observation that distinguishes sources — can `extend` with a function that inspects the inner `Density` (`|w| w.extract()`) reveal it? If no public observation can, say so in the test's comment and keep it as a regression check, not "the one with teeth".
- Add a proptest that `k` is called exactly once per `extend` (a `Cell` counter) — that **is** publicly observable and kills the "call `k` twice" mutant. Verify it does (3 runs, cache cleared).

## R2-3 (P1) — Cofree's strictness description

**Verified by execution.** (a) `Cofree<IdentityF, i32>::new(1, 2)` → E0308: `IdentityF` has **no finite inhabitant** — `tail` must already be a `Cofree`. (b) `struct ThunkF; type Of<T> = fn() -> T` — `Cofree::new(1, infinite as fn() -> _)` builds a value from a **non-terminating** seed, no overflow.

**Fix (doc):** three separate statements —
- `OptionF` / `VecF`: finite (non-empty list / rose tree); `unfold` needs a terminating seed.
- `IdentityF`: **uninhabited** — no value can be constructed; delete "finite single branch".
- Arbitrary `F`: "`Cofree` is strict in the sense that `tail` is an eager `Box<F::Of<…>>`; whether values are finite is a property of **`F`**. A strict tail makes infinite structures impossible **only when `F::Of<T>` is itself strict in `T`** — `Option`/`Vec` are; a thunk-shaped `F` (`type Of<T> = fn() -> T`) is not, and `Cofree<ThunkF, A>` holds an infinite branch."
- Sync `lib.rs`'s "What's here and what isn't" and README's Cofree row.
- Add test `cofree_over_a_thunk_functor_holds_an_infinite_branch` (the probe above; asserts root and child heads) and `#[test] fn identity_cofree_is_uninhabited()` — a **compile-fail** assertion can't be a test; instead document with a `compile_fail` doctest: ```` ```compile_fail ```` on `Cofree::<IdentityF, i32>::new(1, 2)`. Verify the doctest fails to compile.

## R2-8 (P2) — Day's independence test asserts a false universal

**Verified by reading.** `fb=[0,0], gc=[0,0]` → both `[0,0]`. **Fix:** rewrite as a **deterministic witness**: `fb=[1,2], gc=[3,4]`, combine `b*10+c` — `as_given` vs `swapped` computed independently, assert the two concrete vectors **and** that they differ. Drop the proptest universal. Also fix `option_views` redundancy noted by the reviewer if it's in this file (check).

## R2-7 (P2) — published book + roadmap carry the removed API

**Verified: 8 sites** in `book/src`, `book-ja/src`, `ROADMAP.md` (the reviewer's 11 includes `Yoneda<F, _>` forms — fix every one). Update signatures to `Yoneda<F, A, B>`, the `lift`/`fmap`/`lower` signatures to the real ones (**read `yoneda.rs`**), the turbofish example to 3 params, and the prose that repeats R2-4/R2-9's "stronger guarantee". Also fix the book's **Codensity = Ran F F** (line ~573) and **IdentityF → infinite stream** (line ~260) — unit 2 flagged these as residual. `book-ja` gets the same corrections in Japanese. Run `mdbook build` for both; any Rust block in the books that is marked executable must compile (`mdbook test` if configured — check `book.toml`).

---

## Constraints

- Doc comments, tests, book/README/ROADMAP/CHANGELOG. The **only** non-doc library-adjacent changes: the R2-8 test rewrite, the R2-2 test rename/strengthen + `k`-count proptest, the R2-6 property, the R2-3 thunk test + `compile_fail` doctest.
- Every new claim: **compile it or run it**, and paste the evidence in the report.
- No git mutations. fmt; clippy all-targets 0; `-D missing-docs` 0; three configs; workspace 1414; discovery-lonis 150.

## Completion (filtered)

```bash
rm -rf karpal-free/proptest-regressions
grep -rn "compiles with \`T: 'static\`\|with \`T: 'static\` on" karpal-free/src | wc -l   # → 0
for c in "" "--no-default-features" "--no-default-features --features alloc"; do printf "%-28s" "free ${c:-(default)}:"; cargo test -p karpal-free $c 2>&1 | grep -E '^test result' | awk '{p+=$4; f+=$6} END{print p, "passed,", f, "failed"}'; done
cargo clippy -p karpal-free --all-targets --all-features -- -D warnings 2>&1 | grep -cE '^error(\[|:)'
RUSTDOCFLAGS='-D warnings -D missing-docs' cargo doc -p karpal-free --no-deps >/dev/null 2>&1; echo "docs exit $?"
cargo fmt --all --check && echo FMT-OK
mdbook build 2>&1 | grep -ciE "error|warn"; mdbook build book-ja 2>&1 | grep -ciE "error|warn"   # book.toml is at the repo root; book-ja/book.toml
grep -nE 'Yoneda<[A-Za-z_]+, *[A-Za-z_]+>' book/src/reference/free-constructions.md book-ja/src/reference/free-constructions.md ROADMAP.md | grep -vE '<F, *A, *B>|<F, *T, *B>' | wc -l   # → 0
```

## Report

Per finding: the **before/after text**, the **evidence** (command + output) that the new text is true, files touched. The R2-6 property's 3-instance result. The `k`-count proptest's mutation result (call-`k`-twice mutant: must be killed 3/3). The `compile_fail` doctest result. mdBook build results. Ambiguities.
