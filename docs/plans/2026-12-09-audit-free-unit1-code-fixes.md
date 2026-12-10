# Plan — karpal-free audit, unit 1: the three code-fixable P1s (F1 Yoneda fusion, F3 FreeAp `ap`, F7 Density `extend`)

**Unit:** 1 · **Depends on:** develop `bf74e2a` · **Dispatch class:** Generation (deepseek) · **Followed by:** unit 2 (F2/F5/F4 claim corrections, F6 README, F9 alloc, F10 docs, F11 clippy), unit 3 (F8 defining-law properties ×12), round 2
**Operator decision (2026-12-09):** *make the claims true in code.* This unit does so for the three findings where the fix is a bounded implementation with an in-crate precedent. **F2 (Codensity) and F5 (Cofree) are claim corrections, not code** — the operator is told so explicitly on the PR: Codensity's real eliminator is a Kan-extension redesign the module documents as unable to have; Cofree's productivity needs a lazy tail, a breaking change to the public `tail` field. Unit 2 corrects those two claims.

**This is the first audit unit that changes library logic.** Every previous unit was docs + tests. The verify gate is correspondingly stricter: each change is pinned by a *defining-law* property test with a mandatory mutation probe, and the construction table's equations (r1) must still hold after the change.

## F1 — Yoneda performs map fusion (P1)

**Defect (`yoneda.rs:36–47`):** `YonedaMap::lower` calls `F::fmap` per layer. Three chained `fmap`s = three traversals of `F`. Coyoneda, in the same crate, fuses correctly: it holds one `F<B>` and one composed `Fn(B) -> A`, and calls `F::fmap` once at `lower`.

**Fix — change Yoneda's representation to Coyoneda's shape** (with `Functor` required at `lift`, which is already the case):

```rust
/// Yoneda — the Yoneda lemma as a data type. `Yoneda<F, A, B>` holds a
/// value `F<B>` and a function `B -> A`. `fmap` composes functions without
/// touching `F`; `lower` applies `F::fmap` exactly once with the composed
/// function. Chaining N maps is N function compositions and ONE traversal.
///
/// Unlike `Coyoneda`, `lift` requires `F: Functor` (the Yoneda lemma's
/// bijection is `Nat(F, G) ≅ Nat(Hom(A, -), G)` — it needs the functor
/// structure); the benefit over Coyoneda is the same fusion with the
/// stronger guarantee.
pub struct Yoneda<F: HKT + Functor + 'static, A: 'static, B: 'static> {
    f: Box<dyn Fn(B) -> A>,
    fb: F::Of<B>,
    _marker: PhantomData<F>,
}
```
- `lift(fa: F::Of<A>) -> Yoneda<F, A, A>`: `f = |a| a`.
- `fmap<C: 'static>(self, g: impl Fn(A) -> C + 'static) -> Yoneda<F, C, B>`: compose `g ∘ self.f`; keep `fb`.
- `lower(self) -> F::Of<A>`: `F::fmap(self.fb, self.f)` — **once**.
- Delete `YonedaLower`/`YonedaLift`/`YonedaMap` (private; gone).
- Keep the existing `A: Clone` bound on `lift` only if the current API has it and callers need it — check; Coyoneda doesn't need it. If removing it is non-breaking (it's a *relaxation*), remove it and say so.

**Breaking change:** `Yoneda` gains a type parameter `B`. Every `Yoneda<F, A>` becomes `Yoneda<F, A, A>` at lift sites; `fmap` changes `A` only. Update all in-crate uses and tests. Document in the crate's CHANGELOG entry (unit 2).

**Defining-law test (mandatory, `law_tests`)** — on `OptionF`, `VecF`, `ResultF<_, i32>`:
1. `lower(lift(fa)) == fa` (roundtrip — exists as fixed example; make it a property).
2. `lower(fmap(y, h)) == F::fmap(lower(y), h)` (naturality of lowering).
3. **Fusion — counted:** with a test-local counting functor (`struct Counting; impl HKT { Of<T> = Vec<T> } impl Functor { fmap increments a thread_local Cell }`), chain 3 maps then `lower` — assert `COUNT == 1`. **Mutation probe:** revert `lower` to fmap-per-layer (or fmap twice) → test must fail with `COUNT == 3` (or 2). Report.

## F3 — `FreeAlt` gets `ap` (P1)

**Defect (`free_alt.rs:17–21`):** the doc says "free `Alternative` instance for any functor `F`" — but there is no `ap`. `FreeAlt` stores `Vec<FreeAp<F, A>>`; `FreeAp` has `ap` (check `free_ap.rs` for its signature — inherent method).

**Fix — add inherent `ap`:**
```rust
    /// Apply: `self` supplies functions, `other` supplies arguments, across
    /// every alternative pair (the free Alternative's distributive `ap`).
    /// `retract` of the result equals the target's `alt` over every
    /// `ap(f_i, a_j)` — the Alternative law `ap` distributes over `alt`.
    pub fn ap<B: 'static>(self, other: FreeAlt<F, B>) -> FreeAlt<F, B>
    where
        A: Fn(B) -> C, C: 'static,   // ← use the shape FreeAp::ap uses; adapt to its actual generics
    {
        let mut out = Vec::new();
        for ff in self.alternatives { for fa in &other.alternatives { out.push(ff.ap(fa.clone())) } }
        FreeAlt { alternatives: out }
    }
```
Adapt to `FreeAp::ap`'s real signature (read it — it may be `ap<B, C>(self, fb: FreeAp<F, B>) -> FreeAp<F, C> where A: Fn(B) -> C`). If `FreeAp` isn't `Clone`, make the branches `Arc`/clone-able or restructure — **report which**. **Defining-law tests:** `ap(pure(f), pure(a)).retract() == pure(f(a))`; `ap(zero, x).retract() == zero`; `ap(lift_f(ff), lift_f(fa)).retract() == F::ap(ff, fa)` where the target has `Applicative + Alt` (use `OptionF`, `VecF`). **Mutation probe:** make `ap` ignore `other` and return `pure`-only → the `lift_f` law must fail.

## F7 — `Density` gets `extend` (P2, promoted to code by the operator decision)

**Defect (`density.rs:48–61`):** "Density Comonad" with `lift`/`extract`/`fmap` and no `extend`/`duplicate` — the comonad laws are unexpressible.

**Fix — add inherent `extend` and `duplicate`:**
```rust
    /// Extend: build a new `Density` from this one — `extend(d, k).extract() == k(&d)`.
    pub fn extend<B: 'static>(self, k: impl Fn(&Density<W, A>) -> B + 'static) -> Density<W, B> {
        Density::lift(self, |d| k(d))   // Density<W, A> is a W-like container of A? NO — see below
    }
```
**Careful — this is the one with a design subtlety.** `Density::lift` needs a `W::Of<S>` as source; `Density<W, A>` is not a `W::Of<_>`. The comonad structure of Density needs `W: Comonad` (`extract`/`extend` on `W`). **Read `density.rs`'s private `DensityDyn` and `cofree.rs`'s `extend` (which IS implemented, on a `Comonad` instance) and implement `extend` the way `Density`'s type actually permits**: `extend(d, k)` = a node whose `extract` is `k(&d_as_w)` — if `W: Comonad`, then `Density<W, A>` with `inner: Box<dyn DensityDyn<W, A>>` can hold a `DensityExtend { inner: Box<Density<W, A>>, k }` whose extract applies `k` to the inner reconstructed as a `Density`. Implement it that way. If the types genuinely don't permit it without `W: Comonad`, add that bound on `extend` only (not on the struct) and **document why**.

**Defining-law tests:** `extend(d, extract).extract() == d.extract()`; `extend(d, |d'| d'.extract()).extract() == d.extract()` (counit law); `extend(extend(d, f), g).extract() == extend(d, |d'| g(extend(d', f))).extract()` (associativity — the comonad law). On `OptionF`, `VecF` (both `Comonad` in core — check). **Mutation probe:** make `extend` return `self` unchanged → counit law must fail.

## Constraints

- Library changes are confined to `yoneda.rs`, `free_alt.rs`, `density.rs`. Every other file touched only to update `Yoneda` call sites (`Yoneda<F, A>` → `Yoneda<F, A, A>`).
- Every new/changed operation gets a defining-law property test + a mutation probe (3 runs, `proptest-regressions/` cleared before each).
- **Regression gate:** the r1 construction table's equations for these three constructions must still hold — the reviewer's grid (`/tmp/karpal-free-r1/probe`, if present) is the seed; otherwise re-derive from the table in `docs/plans/audit-0.10-karpal-free-r1.md`.
- `cargo fmt --all --check`; clippy `--lib` 0; **all 146 existing tests still pass** (update only the ones that break on the `Yoneda` type change — and only their types, not their assertions).

## Completion (filtered)

```bash
rm -rf karpal-free/proptest-regressions
cargo test -p karpal-free 2>&1 | grep -E '^test result' | head -1 | grep -oE '[0-9]+ passed; [0-9]+ failed'   # ≥146, 0 failed
cargo clippy -p karpal-free --lib --all-features -- -D warnings 2>&1 | grep -cE '^error(\[|:)'                  # 0
cargo build -p karpal-free --no-default-features --features alloc 2>&1 | grep -cE '^error(\[|:)'                # 0
cargo fmt --all --check && echo FMT-OK
cargo test --workspace 2>&1 | grep -E '^test result' | awk '{p+=$4; f+=$6} END{print p, "passed,", f, "failed"}'   # ≥1343
```

## Report

Files touched; for each of the three: the **defining-law test results** and the **mutation-probe result** (3 runs, exact failure); the fusion **count** observed (`COUNT == 1`); any bound you had to add and why (especially Density's `W: Comonad`); the `Yoneda` call sites updated; ambiguities.
