# Plan — karpal-profunctor audit, unit 1: laws, coherence precondition, no_std tests, docs

**Unit:** 1 · **Depends on:** develop `5749e1e` · **Dispatch class:** Generation (deepseek) · **Followed by:** round 2 (convergence)
**Origin:** round 1 (`docs/plans/audit-0.10-karpal-profunctor-r1.md`): **0 P1 / 4 P2 / 1 P3.** No unlawful instance. Every finding is a *missing* thing: laws (F1), a precondition (F2), test configs (F3), docs (F4), one wrong rationale (F5). One unit because all five are docs-and-tests with no logic change.

**Settled by round 1:** the composition law as documented is **correct** (`D(f∘g, h∘i, p) == D(g, h, D(f, i, p))` with `pab` last — derived from `D(f,g,p) = g∘p∘f`). The composition proptest is **not** a tautology (a wrong-ordering mutant fails at `x=0`). `TaggedF`'s write-only claim is correct in its optic sense. `FnP::wander` ignoring `get_all` is lawful for coherent traversals.

## Files

All 8 modules in `karpal-profunctor/src/` — **doc comments (`///`, `//!`) and `#[cfg(test)]` code only.** Zero library-code lines. The one exception is `#[cfg(...)]` attributes on test items (F3) — attributes on test fns are test code.

## F1 — laws for `Strong`, `Choice`, `Traversing` (P2)

Round 1 derived these (the reviewer's table). Write them **verbatim** as `# Laws` sections. Notation preface on each: "`p` is a value of `Self::P<A, B>`; `id` is the identity function; equality of boxed functions is pointwise equality; all functions are pure and total."

**`strong.rs`** — insert after the trait's existing doc, before `pub trait Strong`:
```rust
/// # Laws
///
/// - **Naturality in the focus:** for `f: A' -> A` and `g: B -> B'`,
///   `first(dimap(f, g, p)) == dimap(|(a', c)| (f(a'), c), |(b, c)| (g(b), c), first(p))`.
///   (`first` commutes with mapping the focused component.)
/// - **The untouched context is untouched:** for any `h: C -> C'`,
///   `|(a, c)| first(p)(a, h(c))` equals `|(a, c)| (|(b, _)| (b, h(c))) ∘ first(p)` —
///   mapping `C` before or after `first(p)` gives the same function.
/// - **`second` via `first`:** `second(p) == dimap(|(c, a)| (a, c), |(b, c)| (c, b), first(p))`.
/// - **Unit coherence:** adding and removing a `()` context recovers `p`:
///   `|(a, ())| first(p)(a, ())` composed with `|a| (a, ())` is `p`.
/// - **Associativity coherence:** nesting `first(first(p))` and `first(p)` on
///   reassociated tuples `((A, C1), C2)` vs `(A, (C1, C2))` agree after reassociation.
```

**`choice.rs`** — insert before `pub trait Choice`:
```rust
/// # Laws
///
/// - **Naturality in the focus:** for `f: A' -> A` and `g: B -> B'`,
///   `left(dimap(f, g, p)) == dimap(|r| r.map(f), |r| r.map(g), left(p))`.
/// - **The untouched branch is untouched:** for any `h: C -> C'`, mapping `Err`
///   through `h` before or after `left(p)` gives the same function — **per
///   representation**: `FnP` passes `Err(h(c))` through; `ForgetF` returns
///   `R::empty()` on the `Err` branch (the monoid unit, *not* a sum value —
///   see the instance); `TaggedF` always constructs `Ok`.
/// - **`right` via `left`:** `right(p) == dimap(|r| r.flip(), |r| r.flip(), left(p))`.
/// - **Unit coherence:** adding and removing an uninhabited `Result<A, Infallible>`
///   branch recovers `p`.
/// - **Associativity coherence:** nested `left(left(p))` agrees under sum
///   reassociation.
```

**`traversing.rs`** — insert before `pub trait Traversing`:
```rust
/// # Laws
///
/// Assume `get_all` and `modify_all` describe the **same** traversal (see
/// *Coherence* below).
///
/// - **Identity traversal:** `wander(|s| vec![s], |s, k| k(s), p) == dimap(|s| s, |b| b, p)`
///   — a single focus that is the whole structure is `dimap`.
/// - **Strength/choice compatibility:** `wander` over the one-element product
///   traversal equals `first(p)`; over the one-element sum traversal, `left(p)`.
/// - **Traversal identity:** `wander(get_all, modify_all, |a| a)` updates every
///   focus to itself, leaving the structure unchanged.
/// - **Traversal composition:** nesting `wander` over composed traversals equals
///   `wander` over the composition.
/// - **Naturality:** mapping each focus with `f` before `p` or after equals
///   `dimap`-ing `p`.
```

**Property tests** — add a `#[cfg(test)] mod law_tests` to `strong.rs`, `choice.rs`, `traversing.rs` testing the laws above on **`FnP` and `ForgetF<i32>`** (and `TaggedF` for Choice). Use `proptest` with `any::<i32>()` for the focus values and small ranges for contexts; **boxed functions compared pointwise on sampled inputs**. At minimum one proptest per bullet. For `ForgetF`, the "untouched branch" law must assert the `R::empty()` behavior (it's the documented representation-dependence). Tagged: test `right`-via-`left` and `left` naturality only (no Strong/Traversing instance — do NOT write tests that would require them).

**Mandatory mutation probes (scratch copy under `/tmp`, cache cleared before each run):** (a) in `FnP::first`, swap to `|(a, c)| (pab(a), pab(c))` — the "untouched context" law's proptest must fail; (b) in `ForgetF::left`, return `pab(a)` on the `Err` branch instead of `R::empty()` — the Choice untouched-branch test must fail; (c) in `FnP::wander`, ignore `modify_all` and return `|_| panic`-free garbage (e.g. `Box::new(|s| modify_all(s, &|a| a))` — identity update regardless of `pab`) — the identity-traversal law must fail. Report each result.

## F2 — the coherence precondition (P2)

In `traversing.rs`'s trait doc (the existing paragraph about `wander`), add before the `# Laws` section:
```rust
/// # Coherence (a precondition, not a law)
///
/// `get_all` and `modify_all` are two views of **one** traversal and must agree:
/// `get_all(&s)` enumerates exactly the foci that `modify_all(s, k)` updates,
/// in the same order and multiplicity, for every `s`. The trait cannot
/// enforce this — the two callbacks are independent arguments — so an
/// incoherent pair is a caller bug, not an instance failure: with
/// `get_all = |_| vec![]` and a `modify_all` that maps every element,
/// `FnP::wander` updates everything while `ForgetF::wander` summarizes
/// nothing, and the two halves of the traversal disagree.
```
Add a `#[test]` (not proptest) `incoherent_callbacks_disagree_is_documented` that constructs exactly that pair and asserts `FnP::wander(..)(vec![1,2]) == vec![10, 13]` with `p = |x| 3x+7` AND `<ForgetF<i32>>::wander(..)(vec![1,2]) == 0` — pinning the disagreement the doc describes, so the doc stays true.

## F3 — no_std test configs (P2)

Round 1 established the exact imports; **core's pattern, not `any(std, alloc)`**:
- `tagged.rs` tests: `#[cfg(all(not(feature = "std"), feature = "alloc"))] use alloc::{string::String, vec::Vec};` — AND `tagged_phantom_a_verification` uses `String`/`Vec` types in a way that needs the types even without alloc? Round 1 said gating that one test with `#[cfg(feature = "alloc")]` OR allocation-free phantoms both work — **prefer the import** (keeps the test in the no_std config if it only *names* the types; if it *constructs* a `String`, gate the test). Check which.
- `fn_profunctor.rs` tests: `#[cfg(all(not(feature = "std"), feature = "alloc"))] use alloc::string::ToString;`
- `forget.rs` tests: `#[cfg(all(not(feature = "std"), feature = "alloc"))] use alloc::{format, vec, string::{String, ToString}};`
- Round 1's scratch result: **4 tests pass with neither feature; 20 with alloc.** Target those numbers (plus the F1/F2 additions where they don't allocate — `TaggedF`'s tests need no allocation; `FnP`/`ForgetF` tests all box, so they're alloc-only).

## F4 — 16 docs (P2)

- Crate-level (`lib.rs`): what the crate is (the profunctor hierarchy `Profunctor → Strong → Traversing ← Choice`; three instances and what each is *for* — `FnP` the function arrow, `ForgetF<R>` read-only summarizing, `TaggedF` write-only construction); `# Laws` pointer (each trait carries its own); `# Features` (`std` default; `alloc`; with neither, only `TaggedF` is usable — it allocates nothing — and the `FnP`/`ForgetF` instances require `alloc` because they box). Mirror `karpal-core`'s layout.
- Each `pub mod`: one true line. (`profunctor` — "`Profunctor`: a bifunctor contravariant in its first argument."; `strong` — "Profuntors that act on a product focus."; `choice` — "…on a sum focus."; `traversing` — "…on zero or more foci."; `fn_profunctor`/`forget`/`tagged` — the instance descriptions above.)
- Each trait method: one line on what it does + the representation-dependent behavior where it exists (`Choice::left` on `ForgetF` → "`Err` yields `R::empty()`").

## F5 — `TaggedF` rationale (P3)

In `tagged.rs`'s comment block ("TaggedF is NOT Strong — this is deliberate"), replace the line saying Strong's lifted type "would be `(A,C) -> (B,C)`" with: `// Strong requires first: P<A,B> -> P<(A,C),(B,C)>, which for P<X,Y> = Y is B -> (B, C): producing an arbitrary C from a B. No lawful instance exists.`

## Constraints

- Doc comments + test code + cfg attributes on tests only. No library logic. No `git`.
- `cargo fmt --all --check`, clippy `--all-targets` 0, `-D missing-docs` 0.

## Verify gate (the implementer's)

1. Three mutation probes from F1 — report each.
2. `for c in "" "--no-default-features" "--no-default-features --features alloc"`: all pass. Report counts (expect ≥ 4 / ≥ 20 + new tests).
3. Clippy all-targets 0; `-D missing-docs` 0; fmt; workspace (expect 1307 + new); discovery `--features lonis` 150.

## Report

Files touched; **three mutation results**; counts ×3; the `tagged_phantom_a_verification` decision (import vs gate) and why; any ambiguity.
