# Plan — karpal-core audit remediation, unit 5: documentation (F5, F7)

**Unit:** 5 · **Depends on:** units 1–4 · **Dispatch class:** Generation (deepseek) · **Parallel with:** unit 6 (no file overlap — unit 5 touches `///` and `//!` lines only; unit 6 touches test code and CI)
**Origin:** F5 (P2): Functor/Traversable/Adjunction law docs absent or incomplete. F7 (P2): `lib.rs` has zero crate docs; 79 `missing-docs` diagnostics; no `//! ## Features` section.

## Files

- `karpal-core/src/lib.rs`
- `karpal-core/src/functor.rs`, `applicative.rs`, `traversable.rs`, `adjunction.rs` (trait doc comments only)
- Every other `karpal-core/src/*.rs` with a `missing-docs` hit (doc comments only): `hkt.rs`, `bifunctor.rs`, `functor_filter.rs`, `foldable.rs`, `extend.rs`, `contravariant_lt.rs`, `comonad_store.rs`, `comonad_env.rs`, `semigroup.rs`, `selective.rs`, and any module in lib.rs's `pub mod` list.

**Doc comments and `#![doc]` attributes ONLY.** Never change an impl, trait signature, type, test, or `Cargo.toml`. If a missing-doc item is a *private* helper misreported as public, report it — don't change visibility.

## Contracts

### 1. `lib.rs` — crate docs + module docs

Insert crate-level docs immediately after the `#![cfg_attr(not(feature = "std"), no_std)]` line (before `extern crate alloc`):

```rust
//! # karpal-core
//!
//! The foundational typeclass layer of [Karpal]: `HKT` constructor
//! markers, the `Functor` → `Applicative` → `Monad` hierarchy, the
//! comonad stack, `Contravariant`/`Invariant`/`Divisible`/`Decide`,
//! `Foldable`/`Traversable`, `Bifunctor`, `Semigroup`/`Monoid`, natural
//! and dinatural transformations, and adjunctions. Every typeclass is
//! `no_std`-first; allocating instances (`VecF`, `String`, `NonEmptyVecF`)
//! live behind the `alloc` feature.
//!
//! # Laws
//!
//! Each typeclass documents its laws on the trait. Property tests for
//! each instance live in the trait's module under `law_tests`; the
//! 0.10 audit's per-trait law inventory (which instances are witnessed,
//! which have `ObligationBundle` constructors) is in
//! `docs/plans/audit-0.10-karpal-core-r1.md`.
//!
//! # Numeric instances
//!
//! Integer `Semigroup`/`Monoid` instances use **wrapping** arithmetic
//! (total and associative in every build profile). Floating-point
//! instances use IEEE-754 arithmetic and are therefore only
//! **approximately** associative — see the caveat on [`Semigroup`].
//!
//! ## Features
//!
//! - `std` (default): enables `std`-only instances (`String`, `VecF`,
//!   `Box<dyn Fn>`-backed constructors) and the `std` prelude.
//! - `alloc`: enables the allocating instances without `std` (pulls
//!   `extern crate alloc`). Implied by `std` for the purposes of the
//!   gated instances.
//!
//! With neither feature the crate is `no_std` with no allocator; only
//! the non-allocating instances (`OptionF`, `ResultF`, `IdentityF`,
//! `EnvF`, tuples, primitives, `PredicateF`) are available.
//!
//! [Karpal]: https://github.com/Industrial-Algebra/Karpal
```

Then give **every** `pub mod X;` line a one-line `///` doc. Pattern (one sentence naming the abstraction and the key types):

```rust
/// The `HKT`/`HKT2` constructor-marker encoding and the concrete
/// constructors (`OptionF`, `ResultF`, `VecF`, `IdentityF`, `EnvF`, …).
pub mod hkt;
```

Do this for all ~35 modules. Read each module's top to write an accurate sentence; **do not invent** — a module doc that misdescribes its contents is worse than none.

### 2. Law docs (F5) — state the laws completely, in the Rust signature's argument order

For each trait below, ensure the `///` block on the trait has a `# Laws` section listing every law with an equation, written **value-first** (matching the Rust method order), and naming inherited laws explicitly. Where the audit's inventory flagged a defect, the fix is named:

- **`Functor`** (`functor.rs`): currently states NO laws. Add:
  ```
  /// # Laws
  ///
  /// - **Identity:** `fmap(fa, |a| a) == fa`
  /// - **Composition:** `fmap(fa, |a| g(f(a))) == fmap(fmap(fa, f), g)`
  ```
  Define extensional equality for function-valued instances in one sentence ("two function-valued results are equal when they agree on every argument").
- **`Traversable`** (`traversable.rs`): currently identity only, and the example passes five generic args while `traverse` declares four. Fix the example's arity. Add composition (`traverse(t.traverse(fa, f), g) == traverse(fa, |a| traverse(f(a), g))`) and naturality (`t.fmap(traverse(fa, f), g) == traverse(fa, |a| t.fmap(f(a), g))`), stated for the effect `T` the trait actually parameterizes over — read the trait's signature first and write the laws against it.
- **`Adjunction`** (`adjunction.rs` ~lines 28–30): the two triangles are stated; add the naturality of `unit`/`counit` explicitly (`fmap(f, unit(a)) == unit(f(a))`-shape, in this trait's method names), written in value-first order.
- **`ContravariantAdjunction`** and **`ProfunctorAdjunction`** (same file): add the triangle identities and naturality, in value-first order.
- **`Bifunctor`**, **`Extend`**: the audit noted function-first notation that doesn't match the signature — rewrite the existing equations value-first without changing their content.
- **`Applicative`**: add the `pure`/`fmap` coherence law (`ap(pure(f), fa) == fmap(fa, f)`), which the audit found missing.

### 3. Remaining `missing-docs` hits (F7)

Run `RUSTDOCFLAGS='-W missing-docs' cargo doc -p karpal-core --no-deps 2>&1 | grep -A3 'missing documentation'` and fix **every** item by adding a `///` doc (one or two sentences: what it is, and for methods, what it returns). The expected count is **79 → 0**. Do not add `#[allow(missing_docs)]` anywhere — that is hiding, not fixing.

## Constraints

- Doc comments only. Zero non-doc lines changed (`git diff` must show only `+`/`-` lines beginning with `///`, `//!`, or blank lines adjacent to them).
- No new dependencies. No `Cargo.toml` changes. No `git` commands.
- `cargo fmt -p karpal-core -- --check` must pass (doc comments are not reformatted; if fmt demands changes to non-doc lines, STOP and report).
- Every doc-comment code span in backticks must reference a real item — `cargo doc` must report **zero** `unresolved link` warnings.
- Do not document tests or private items.

## Completion (filtered)

```bash
RUSTDOCFLAGS='-W missing-docs' cargo doc -p karpal-core --no-deps 2>&1 | grep -cE 'warning: (missing|unresolved)'
cargo doc -p karpal-core --no-deps 2>&1 | grep -cE 'warning.*(unresolved|not rendered)'
cargo test -p karpal-core 2>&1 | grep -E '^test result' | head -1
cargo fmt -p karpal-core -- --check && echo FMT-OK
git diff --stat | tail -1
```

Expected: **0** missing/unresolved; **0** default-doc warnings; **336** tests unchanged; FMT-OK; only doc lines in the diff.

## Out of scope

F6 (no_std test configs), F8 (all-targets clippy) — unit 6. F9 (bundles) — Phase 17. F10. Any impl or signature.
