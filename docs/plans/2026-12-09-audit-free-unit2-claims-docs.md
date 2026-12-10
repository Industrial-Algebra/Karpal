# Plan — karpal-free audit, unit 2: claim corrections (F2, F5), README (F6), alloc imports (F9), docs (F10), clippy (F11), CHANGELOG

**Unit:** 2 · **Depends on:** unit 1 (`7394684`) · **Dispatch class:** Generation (deepseek) · **Followed by:** unit 3 (F8 defining-law properties ×12), round 2
**Origin:** round 1's F2 (P1), F5 (P1), F6 (P1), F9 (P2), F10 (P2), F11 (P2), F12 (P3). **Doc comments, README, test imports, and two test-code clippy fixes only. Zero library logic lines.**

## The doctrine for F2 and F5

The operator decided *make the claims true in code*. These two are where that meets a design wall — the fix is a **redesign** (a real Kan-extension eliminator; a lazy tail on a public field), not an audit fix. So the **claim is corrected to what the code does**, and the correction is written **without apology and without euphemism**: say what the type is, what it isn't, and precisely why the stronger thing isn't there. A reader must be able to decide from the doc whether this type serves them.

## F2 — Codensity: correct the `Ran F F` claim (P1)

**Defect (`codensity.rs:76–92`):** the public type claims to be the Codensity monad / `Ran F F` and "wrap a free monad for improvement." The API is `pure`/`fmap`/`chain`/`to_monad` only. **No operation introduces an `F` effect** — every terminating computation lowers to `F::pure(a)`. `Codensity<OptionF, A>` cannot represent `None`. The dyn-safety restriction lives on a *private* trait; the public type overclaims.

**Fix — replace the `Codensity` struct doc verbatim:**
```rust
/// Codensity — the CPS *shape* of a computation over `F`, without effects.
///
/// `Codensity<F, A>` is a tree of `pure`, `fmap`, and `chain` nodes. It
/// **cannot introduce an `F` effect**: there is no `lift`/`wrap` constructor,
/// so every value lowers (`to_monad`) to `F::pure(a)` for some `a`. It is
/// therefore the **pure-and-bind fragment** of the Codensity monad — not
/// `Ran F F`, which ranges over all `F`-effectful computations and would
/// let `Codensity<OptionF, A>` stand for `None`.
///
/// What it is good for: building a computation whose *structure* (the bind
/// chain) is reassociated left-nested by construction, with the guarantee
/// `c.chain(k).to_monad() == F::chain(c.to_monad(), |a| k(a).to_monad())`
/// (tested). What it does not do: improve the asymptotics of an existing
/// `F`-computation, because it cannot hold one.
///
/// Why not the full thing: the eliminator of `Ran F F` is `∀R. (Nat(F, R) → R A)`,
/// which is not dyn-safe in this encoding; and an effect-introducing
/// constructor needs an `F::Of<A>` stored existentially alongside a
/// continuation that consumes it — a different representation (see the
/// `Free` module, which does have `lift_f`). A full `Codensity` is a design
/// change, not a doc fix.
```
**Also**: delete or rewrite the private `CodensityInner` trait's doc paragraph about `lower_with` — its content now lives publicly; leave a one-line `// see the public doc` comment. Add a `#[test]` (not proptest) `codensity_cannot_hold_an_effect` documenting the limit: assert that for any `Codensity<OptionF, i32>` built from `pure`/`fmap`/`chain`, `to_monad()` is `Some(_)` — i.e. there is no term whose lowering is `None`. (Build 3 such terms; assert `is_some()`.) Comment: `// Pins the documented fragment: no public constructor introduces an F effect.`

## F5 — Cofree: correct the "infinite stream" claim (P1)

**Defect (`cofree.rs:21–23`, `:95–97`):** the doc says `IdentityF → an infinite stream`; `unfold` recurses eagerly and `Cofree::<IdentityF, u64>::unfold(0, …)` overflows the stack (exit 134). `tail: Box<F::Of<Cofree<F, A>>>` is a public field and strict by type.

**Fix — replace the instance list + add a strictness section verbatim:**
```rust
/// - `OptionF` → a non-empty list (finite stream)
/// - `VecF` → a finitely-branching rose tree
/// - `IdentityF` → a **finite** single branch (see *Strictness*)
///
/// # Strictness
///
/// `Cofree` is **strict**: `tail` is an eagerly constructed
/// `Box<F::Of<Cofree<F, A>>>`, and `unfold` builds every descendant before
/// returning the root. Every `Cofree` value is therefore finite, and
/// `unfold` must be given a **terminating** seed function — a seed that
/// recurses forever (`Cofree::<IdentityF, _>::unfold(0, |s| (*s, s + 1))`)
/// overflows the stack. An infinite stream would need a lazy tail, which
/// `F::Of` — a pure GAT — cannot express without a thunk type; that is a
/// change to the public `tail` field, not a doc fix. For productive
/// infinite structures, use an explicit `Vec`/iterator-based stream type.
```
On `unfold`'s method doc, add: `/// **Terminating seeds only** — see *Strictness* on the type.` Add a `#[test]` `unfold_of_a_nonterminating_seed_is_not_supported` that is `#[ignore]`d with the comment `// Run with --ignored to see the documented stack overflow (exit 134 in debug). Not a passing test by design.` — so the limit is *demonstrable*, not just described.

## F6 — README examples compile (P1)

`karpal-free/README.md:29,51`: `Coyoneda::<OptionF, i32>::lift(Some(1))` → E0107 (needs `Coyoneda::<OptionF, _, _>`); `Free::roll(Some(Free::pure(42)))` → E0599 (no `roll`). **Fix both to the real API** (`Coyoneda::<OptionF, _, _>::lift(Some(1))`; `Free::lift_f(Some(Free::pure(42)))` — check `free.rs` for the public constructor; if `Roll` is the only route, show that and note it). **Convert both examples to doctests** — move them into `lib.rs` as a `# Examples` section with ```` ```rust ```` blocks (or `# ` hidden-setup lines) so `cargo test --doc -p karpal-free` runs them. The README keeps a shortened version pointing at the docs. Also fix the README's "most types require alloc" (F10) → "every module requires `std` or `alloc`; with neither, the crate exports nothing."

## F9 — `alloc` test imports (P2)

The reviewer's exact table, under `#[cfg(all(not(feature = "std"), feature = "alloc"))]` — **core's pattern, never `any(std, alloc)`**:
`codensity` → `format`, `string::ToString` · `coyoneda` → `format`, `vec`, `string::ToString` · `day` → `format`, `string::{String, ToString}` · `density` → `format` · `free_ap` → `format`, `string::String` · `lan` → `format`, `string::{String, ToString}` · `ran` → `vec`, `vec::Vec`, `string::{String, ToString}` · `yoneda` → `format`, `vec`, `string::ToString`. Target: `cargo test -p karpal-free --no-default-features --features alloc` → **174 passed** (all of them). If any test genuinely needs `std` beyond imports, gate that one test `#[cfg(feature = "std")]` and report which.

## F10 — 13 docs (P2)

Crate-level `lib.rs` doc: what the crate is (free constructions: Yoneda/Coyoneda map fusion, Kan extensions `Lan`/`Ran`/`Density`/`Codensity`, free monads/applicatives/alternatives, `Cofree`, Day convolution); the `# Features` section stating **the crate exports nothing with neither feature**; a `# What's here and what isn't` subsection carrying the F2/F5 limits in one line each (so a reader hits them at the crate root); **a `# Examples` section with the two F6 doctests.** Twelve `pub mod` synopses — each one **true** line (R6-2's lesson). Mirror `karpal-core`'s layout.

## F11 — clippy (P2)

`cofree.rs:203` `3 + 0` → `3`; `free.rs:280` `.chain(&f)` → `.chain(f)` (or restructure so the borrow isn't needed). Both in test code. After: `cargo clippy -p karpal-free --all-targets --all-features -- -D warnings` → **0**.

## F12 — manifest (P3)

Remove `homepage.workspace = true` from `karpal-free/Cargo.toml` if the workspace's `homepage` equals `repository` (check `[workspace.package]`; if they differ, leave it and report).

## CHANGELOG

Add an `## [Unreleased]` → `### Changed (0.10 audit)` block to the crate's section of the workspace `CHANGELOG.md` (find how other crates are listed; follow the format): **breaking** — `Yoneda<F, A>` → `Yoneda<F, A, B>` (unit 1); `Yoneda::lift` bounds relaxed; `FreeAlt::ap` added; `Density::{extend, duplicate}` added; `Density` now uses `Rc` internally; docs corrected (Codensity, Cofree, five GAT claims); README examples now doctests; `alloc`-only test configuration builds.

## Constraints

Doc comments, README, CHANGELOG, `Cargo.toml` (F12), test imports, two test-code clippy fixes, two new `#[test]`s. **Zero library logic.** No `git` mutations. fmt; clippy all-targets 0; `-D missing-docs` 0; doctests pass.

## Completion

```bash
rm -rf karpal-free/proptest-regressions
cargo test -p karpal-free 2>&1 | grep -E '^test result' | awk '{p+=$4; f+=$6} END{print p, "passed,", f, "failed"}'   # ≥174 + 2 doctests
cargo test -p karpal-free --no-default-features --features alloc 2>&1 | grep -E '^test result' | head -1 | grep -oE '[0-9]+ passed; [0-9]+ failed'   # 174
cargo clippy -p karpal-free --all-targets --all-features -- -D warnings 2>&1 | grep -cE '^error(\[|:)'   # 0
RUSTDOCFLAGS='-D warnings -D missing-docs' cargo doc -p karpal-free --no-deps >/dev/null 2>&1; echo "exit=$?"   # 0
cargo fmt --all --check && echo FMT-OK
```

## Report

Files touched; the two new limit-pinning tests' results (the `#[ignore]`d one run with `--ignored` and its observed failure mode); alloc-config count; doctest count; the CHANGELOG block as written; any test that genuinely needed `std` (if any); ambiguities.
