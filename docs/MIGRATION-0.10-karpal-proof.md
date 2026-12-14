# MIGRATION 0.10 — `karpal-proof` / `karpal-proof-derive`

Audit of crates 9/17 for 0.10.0 (PR #194). The 0.10 audit standard is that
**breaking API changes are acceptable when soundness demands them**; the
changes below close type-level-soundness holes found in Round 1. Every break
is listed with its replacement.

## Summary of breaks

| 0.9.1 | 0.10.0 | Why |
|---|---|---|
| `Proven::from_semigroup`, `from_monoid`, `from_group`, `from_abelian`, `from_semiring`, `from_ring`, `from_field`, `from_lattice`, `from_bounded_lattice` | renamed to `assume_*` | A trait impl provides *operations*, not a proof of the laws. `f64: Field` is approximate IEEE-754 arithmetic; `from_field(1e16)` certified a non-associative "field". The `assume_` prefix names the trust decision. |
| `Monoid`, `Semiring`, `Ring`, `Group`, `AbelianGroup`, `BoundedLattice`, `Field`, `Module`, `VectorSpace` implemented for `Proven<P, T>` | **removed** (only `Semigroup` and `Lattice` remain) | Their nullary constructors (`empty`, `zero`, `one`, `top`, `bottom`) minted `Proven<P, T>` for an **arbitrary** `P` with no input witness: `let _: Proven<False, i32> = Monoid::empty();` compiled. Binary operations (`combine`, `meet`, `join`) preserve an existing witness and are kept. |
| `impl Implies<Q> for P {}` | `unsafe impl Implies<Q> for P {}` | The orphan rule lets any crate add implications for its own marker types; `impl Implies<IsField> for False {}` then manufactured a field proof for `String`. Extending the trusted relation is now an explicit trust decision. |
| `impl Justifies<L, R> for Rule {}` | `unsafe impl Justifies<L, R> for Rule {}` | Same: a safe impl was an unrestricted rewrite axiom (`Justifies<u8, String>`). |
| `Positive::<f32|f64>::reciprocal() -> Positive` | `reciprocal() -> Option<Positive>` | `Positive::try_new(f64::from_bits(1)).unwrap().reciprocal()` was `+inf`, and again `+0.0` — violating strict positivity. Now `None` when the reciprocal is not representable. |
| `#[derive(Verify*)]` on a generic type | **compile error** naming the restriction | Used to emit `<Wrapper as Monoid>::empty()` (E0107). |
| `#[derive(Verify*)]` tested the strategy's element type / inherent methods | tests the annotated type's **trait** operations (UFCS) | `#[verify(strategy = "0i32..100")]` on `struct Broken(i32)` tested `i32` addition; an inherent `combine` shadowed the trait method. Both passed while the real operation was non-associative. |
| `karpal-proof-derive` expansions referencing `karpal_core::…` / `karpal_algebra::…` | resolve via `karpal_proof::__private` | Consumers of the re-exported macros needed an undeclared direct dependency on `karpal-core`. |
| `impl<A, B> Justifies<A, B> for ByNormalization {}`, `… for ByYanking {}` (blanket, `karpal-diagram`) | **removed**; `ByNormalization<A, B>` and `ByYanking<A, B>` are sealed proof types with a private evidence field | `Rewrite::<u8, String, _>::witness()` minted a "normalization proof" for any two types with no diagram ever checked. A `Rewrite` is zero-sized because its justification is a *law* that holds for every instantiation; a runtime check is not a law but a value, so these are no longer `Rewrite`s at all. The types live where the check runs, and only `equivalent_proved` / `prove_yanking` construct them — a public constructor in another crate could not be restricted to the checking function. |
| `equivalent_proved(..) -> Option<Rewrite<A, B, ByNormalization>>`, `prove_yanking(arity) -> Rewrite<A, B, ByYanking>` | `Option<ByNormalization<A, B>>` (evidence: the common normal form), `ByYanking<A, B>` (evidence: the arity checked) | There is no conversion to a `Rewrite`, `unsafe` or otherwise: runtime evidence does not establish a law-justification schema. Both types need the `std` or `alloc` feature, as do the functions. |
| `HexagonIdentity` documented as a braided-category identity | documented as the **symmetric** hexagon | The two paths stated (`braid ; α⁻¹ ; braid ; α⁻¹` vs `α ; braid`) have the same permutation but different writhe, so they agree exactly when the braiding is involutive. `FnA`'s `Braiding` is `swap`, so the identity holds there; a general braided category needs the alternating-orientation hexagon instead. |

## Migrating

### Witnesses from trait impls

```rust
// 0.9.1
let p = Proven::<IsMonoid, i32>::from_monoid(5);

// 0.10.0 — the trait impl is trusted, not checked
let p = Proven::<IsMonoid, i32>::assume_monoid(5);
```

For sampled runtime law validation returning `Result<(), LawViolation>`, use
`karpal_proof::law_check` (which intentionally does not construct a `Proven`
witness); for external prover discharge, use `karpal-verify`.

### Identities of a `Proven` value

`Proven<P, T>` no longer has `empty()`/`zero()`/`one()`/`top()`/`bottom()`.
Construct the identity of `T` and witness it the way you witnessed the other
values:

```rust
// 0.9.1
let e: Proven<IsMonoid, i32> = Proven::empty();

// 0.10.0
let e: Proven<IsMonoid, i32> = Proven::assume_monoid(0);
```

### Extending `Implies` / `Justifies`

```rust
// 0.9.1
impl Implies<MyProperty> for MyStrongerProperty {}

// 0.10.0 — you assert the implication; an unsound impl lets others forge witnesses
// SAFETY: every `MyStrongerProperty` type provably satisfies `MyProperty`.
unsafe impl Implies<MyProperty> for MyStrongerProperty {}
```

Inside the workspace, `karpal-diagram`'s and `karpal-higher`'s coherence
justifications (`PentagonIdentity`, `TriangleIdentity`, `HexagonIdentity`,
`InterchangeIdentity`, …) are now `unsafe
impl`s with a `SAFETY:` comment; they were reviewed as part of this audit.

### `Positive::reciprocal`

```rust
// 0.9.1
let r: Positive<f64> = p.reciprocal();

// 0.10.0
let r: Positive<f64> = p.reciprocal().expect("reciprocal is representable");
```

### Derives

* The `#[verify(strategy = "…")]` strategy must yield the **annotated** type:
  `"(0i32..50).prop_map(MyWrapper)"`, not `"0i32..50"` for `struct MyWrapper(i32)`.
* Generic annotated types are rejected; derive on a concrete instantiation or
  write the law tests by hand.
* An inherent method named `combine`/`add`/`mul`/`invert`/`negate`/`meet`/`join`
  no longer affects what the derive tests.
* An inherent method named `clone` no longer affects what the derive tests
  either: operands are duplicated through `Clone::clone` (UFCS), so
  `fn clone(&self) -> Self` returning something else cannot make an unlawful
  type look lawful.
* `epsilon = "…"` works for `Clone` but not `Copy` carriers: the generated
  assertion subtracts clones and keeps the originals for its diagnostic.

## Non-breaking fixes in the same PR

* Strict rustdoc (`-D warnings -D missing-docs`) now passes in all three
  feature configurations; crate/module/method docs added.
* `alloc`-only and no-default test suites compile and pass (derive tests are
  gated on `derive`; `law_check` tests on `std`/`alloc`).
* README and book examples compile against the current API.
* A test runs every code block `mdbook test` would run in the
  `proof-verification` and `monoidal-diagrams` chapters (EN and JA) through
  **rustdoc itself** — the chapter as a crate's documentation, with the crates
  the examples import — so a book example cannot outlive the constructor it
  calls, borrow an import from an earlier block, or fail an assertion. A
  hand-written imitation of rustdoc's doctest wrapper was tried and rejected a
  legal `?`-returning body; the tool is not transcribed. Blocks are also read
  by the Markdown parser mdBook embeds, in both deployed and current versions,
  and the lines rustdoc tests must equal the lines the policy says to compile
  or `ignore`, while a plain non-Rust block must not be tested at all; a
  spelling nobody has verified — an unknown language, a second token after a
  language such as `text,rust` (which rustdoc compiles), a brace attribute —
  stops the guard by name. Three `monoidal-diagrams` examples that had never
  been valid Rust were rewritten to compile on their own.
  * The examples run in **the edition each book configures**, read from its
    `book.toml` (`[rust] edition`), with mdBook's default when it configures
    none — rustdoc's 2015, under which none of these examples compile. Both
    books now set `edition = "2021"`, the newest the deployed mdBook (v0.4.40)
    accepts; the workspace is Rust 2024. `mdbook test` in this repository
    still cannot supply the workspace crates to rustdoc, whichever edition is
    set: offered a book root with them prebuilt, mdBook 0.4.40 compiled the
    doctests without them under every toolchain here (cargo 1.100 and later
    write artifacts under `target/debug/build/<crate>/`, not
    `target/debug/deps/`). The guard's contract is therefore "what `mdbook
    test` would do, given the crates the examples import".
    Because 2021 is not the workspace's edition, the guard also checks every
    chapter a second time in the edition of `[workspace.package]` — the dialect
    a reader's crate uses; a `gen` identifier, fine in 2021, fails there.
  * Every block with a `derive` at module scope is also built as a real crate
    and tested with `cargo test --lib`, because rustdoc never runs the law
    tests a derive generates into a `#[cfg(test)]` module; the
    `proof-verification` example's generated tests (associativity and the two
    identity laws) are thereby run, and a wrong identity in it fails the
    guard. Which blocks are built does not depend on the derive's name, so a
    renamed or raw-identifier `Verify*` macro cannot slip past; when a
    `Verify*` macro is recognized (by its `Verify` prefix, through any chain
    of import renames), at least one law test must run. A `Verify*` derive
    nested inside a function, block, or expression — where its generated tests
    could not be found — is refused with a diagnostic, as is a nested derive
    in a block that mentions `Verify` (fail closed: the guard does not guess
    which names such a derive might take). The example now derives
    `VerifySemigroup` as well as `VerifyMonoid`, and the chapter says which
    laws each checks.
* The compile-fail and book guards keep their throwaway crates in a directory
  unique to each invocation (`tests/common/mod.rs`), removed when the test
  ends — on success, on a failed assertion, on a refusal, on a panic — and
  share only a cargo cache that cargo itself locks. A package's name ends in
  a hash of its sources, because cargo identifies a package in a target
  directory by name and version: without that, a second same-named package
  built from different sources into the shared cache was reported fresh and
  ran the first's tests. Child-process controls pin both rules: concurrent
  copies of a guard given opposite sources each report their own source's
  verdict, and a test made to fail leaves no directory behind.
* `tests/soundness.rs` asserts, each in its own scratch crate, that the
  removed nullary and unary constructors — and `Default`, `From` — are
  compile errors for `Proven<False, _>`, naming the missing bound, the
  receiver and the trait; an unresolved-name error is reported as a broken
  fixture, never accepted as a rejection.
