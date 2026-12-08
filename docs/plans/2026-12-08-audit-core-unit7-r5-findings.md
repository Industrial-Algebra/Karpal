# Plan — karpal-core audit remediation, unit 7: round-5 findings R5-1 … R5-7

**Unit:** 7 · **Depends on:** units 1–6 (`2aa63c9`) · **Dispatch class:** Generation (deepseek) · **Followed by:** round 6 (convergence)
**Origin:** round 5 (`docs/plans/audit-0.10-karpal-core-r5.md`): **NOT CONVERGED — 2 P1, 5 P2.** The P1s are law statements in the public docs that are **ill-typed**. The P2s are a false feature claim, two wrongly-gated tests, a CI step that does not enforce what its name says, and two method docs that contradict the instances.

## Files

- `karpal-core/src/traversable.rs` — trait doc only (R5-1)
- `karpal-core/src/adjunction.rs` — `ProfunctorAdjunction` doc only (R5-2)
- `karpal-core/src/lib.rs` — crate doc `## Features` paragraph only (R5-3)
- `karpal-core/src/applicative.rs`, `karpal-core/src/functor.rs` — test code (R5-4)
- `.github/workflows/ci.yml` — one line (R5-5)
- `karpal-core/src/alt.rs` — method doc only (R5-6)
- `karpal-core/src/invariant.rs` — method doc only (R5-7)

**Doc comments, the two named tests, and one CI line only.** No impl changes. No other files.

## R5-1 (P1) — Traversable laws must typecheck

**Defect:** the documented composition and naturality laws are ill-typed against `fn traverse<G, A, B, F>(fa: Self::Of<A>, f: F) -> G::Of<Self::Of<B>>`: the left side of "composition" would need `traverse` to accept `G::Of<Self::Of<B>>` as input (it accepts `Self::Of<A>`), and "naturality" applies `g` at two different types. Reviewer's probes fail with E0277.

**Fix — replace the three law lines in `traversable.rs` (lines ~20–22) verbatim with:**

```rust
/// # Laws
///
/// Written for `t : Traversable` with `traverse<G>(fa, f) : G<t::Of<B>>`
/// for `f : A -> G<B>` and any `G : Applicative`. `G::fmap` / `G::pure`
/// are the effect's own operations.
///
/// - **Identity:** `traverse::<G, _, _, _>(fa, G::pure) == G::pure(fa)`
///   — traversing with the effect's own `pure` is wrapping the whole
///   structure in `pure`. (Hand-verified on `VecF` with `G = OptionF`.)
/// - **Composition** (composed effects): for `f : A -> G<B>` and
///   `g : B -> H<C>`, with `G ∘ H` the applicative composition of the two
///   effects (`Compose<G, H>` in `compose.rs`),
///   `traverse::<Compose<G, H>, _, _, _>(fa, |a| G::fmap(f(a), g))
///     == G::fmap(traverse::<G, _, _, _>(fa, f), |tb| traverse::<H, _, _, _>(tb, g))`.
///   Both sides have type `G<H<t::Of<C>>>`.
/// - **Naturality** (of the effect): for an applicative natural
///   transformation `η : G -> H` (`η.or_else`-style: `η(G::pure(a)) == H::pure(a)`
///   and `η(G::ap(gf, ga)) == H::ap(η(gf), η(ga))`),
///   `η(traverse::<G, _, _, _>(fa, f)) == traverse::<H, _, _, _>(fa, |a| η(f(a)))`.
///   Both sides have type `H<t::Of<B>>`.
///
/// These are stated in mathematical notation because `Compose`, the
/// applicative composition, and applicative natural transformations are
/// not all expressible as `impl Trait` arguments of `traverse` itself.
/// The identity law is the one directly expressible and tested; the
/// other two are **not yet witnessed by property tests** — see the
/// audit law inventory.
```

Verify the identity line still names `G::pure` with `fa : Self::Of<A>` — do not alter its meaning. **The implementer MUST verify the two new equations typecheck as described** by writing, in a scratch project under `/tmp` (NOT in the repo), the `Compose<G, H>` composition law for `Self = VecF, G = OptionF, H = ResultF<_, i32>` with concrete functions — if it fails to typecheck, STOP and report; do not ship a law you could not typecheck.

## R5-2 (P1) — Profunctor adjunction laws must state the functor actions

**Defect:** `adjunction.rs` ~612–618 states triangles `counit(unit(pab)) == pab` (identity-specialization only); the general identities require the transformer functor actions `F(η)` and `U(ε)`, which `ProfunctorFunctor` does not expose (only `Applied`). The reviewer's constant-initial/terminal adjunction probe fails E0308 against the displayed form.

**Fix — replace the `# Laws` block on `ProfunctorAdjunction` (lines ~610–620) verbatim with:**

```rust
/// # Laws
///
/// Stated in mathematical notation: `F`, `U` are the transformer
/// functors (profunctor-valued), `η : Id -> U ∘ F` the unit and
/// `ε : F ∘ U -> Id` the counit, and `F(h)` / `U(h)` denote the functor
/// actions on a morphism. `ProfunctorFunctor` currently exposes only
/// `Applied`, not the morphism action, so these identities cannot be
/// written as `impl Trait` arguments here; they are the obligations an
/// instance must satisfy.
///
/// - **Triangle (left):** `ε_(F P) ∘ F(η_P) == id_(F P)` for every `P`.
/// - **Triangle (right):** `U(ε_Q) ∘ η_(U Q) == id_(U Q)` for every `Q`.
/// - **Naturality of `η`:** `U(F(h)) ∘ η_P == η_Q ∘ h` for `h : P -> Q`.
/// - **Naturality of `ε`:** `ε_Q ∘ F(U(h)) == h ∘ ε_P` for `h : P -> Q`.
///
/// For the only current instance (`F = U = Id`, `ProfunctorIdentityAdj`),
/// all functor actions are identities and the two triangles collapse to
/// `counit(unit(pab)) == pab` — a real constraint (it rules out a
/// non-inverse pair), but the specialization, not the general schema.
```

## R5-3 (P2) — Features doc: `PredicateF` is NOT allocator-free

**Defect:** the crate doc's no-feature list names `PredicateF`; it is gated (`lib.rs:196–197`, uses `Box<dyn Fn>`). The list is also presented as if exhaustive while omitting `ResultBF`, `TupleF`, `ComposeF`, the newtypes.

**Fix in `lib.rs`** — replace the sentence beginning "With neither feature the crate is `no_std`" through the end of that paragraph verbatim with:

```rust
//! With neither feature the crate is `no_std` with no allocator. The
//! constructors available in that configuration include `OptionF`,
//! `ResultF`, `IdentityF`, `EnvF`, `ResultBF`, `TupleF`, `ComposeF`, the
//! `Sum`/`Product`/`Min`/`Max`/`First`/`Last` newtypes, tuples, and the
//! primitive instances — this list is illustrative, not exhaustive.
//! `PredicateF` and `ContF` are **not** available (they store
//! `Box<dyn Fn>`), nor are `VecF`, `String`, or `NonEmptyVecF`.
```

**The implementer must verify each named type**: for every type in that list, `grep` its definition and confirm it carries no `#[cfg(any(feature = "std", feature = "alloc"))]` above it. If any listed type IS gated, remove it from the list and report; if an ungated constructor is missing, add it and report.

## R5-4 (P2) — Two Result tests wrongly gated

**Fix:** in `applicative.rs` the test `result_pure` (lines ~70–73) and in `functor.rs` the test `result_fmap_ok` (lines ~88–92): remove their `#[cfg(any(feature = "std", feature = "alloc"))]` gate, and change their `ResultF::<String>` (or `String`-typed error) parameter to `ResultF::<u8>` (or `u8` error). Do not change any assertion. Verify: `cargo test -p karpal-core --no-default-features` → **198 passed** (was 196); default stays 336.

## R5-5 (P2) — CI docs step must actually deny missing docs

**Fix in `.github/workflows/ci.yml`** line 34: change

```yaml
        run: RUSTDOCFLAGS='-D warnings' cargo doc -p karpal-core --no-deps
```
to
```yaml
        run: RUSTDOCFLAGS='-D warnings -D missing-docs' cargo doc -p karpal-core --no-deps
```

**The implementer must verify the gate bites**: in a scratch copy under `/tmp` (NOT the repo), add `pub fn r5_probe() {}` to `karpal-core/src/lib.rs`, run the exact new command, and confirm it exits non-zero with a `missing documentation` error. Remove the probe. Report the exit code observed. A gate that cannot fail is not a gate.

## R5-6 (P2) — `Alt::alt` doc contradicts `VecF`

**Fix in `alt.rs`** — replace the method doc (lines ~18–20) verbatim with:

```rust
    /// An associative alternative combination of two values.
    ///
    /// Instance-dependent: `OptionF` and `ResultF` are **left-biased**
    /// (return `fa1` when it has a value, else `fa2`); `VecF` and
    /// `NonEmptyVecF` **concatenate** (`VecF::alt(vec![1], vec![2]) ==
    /// vec![1, 2]`). The laws every instance satisfies are associativity
    /// and `fmap`-distributivity (see the trait docs), not a universal
    /// selection rule.
```

## R5-7 (P2) — `invmap` doc invents an inverse requirement

**Fix in `invariant.rs`** — replace the method doc (lines ~19–22) verbatim with:

```rust
    /// Map with `f` forward and `g` backward between `A` and `B`.
    ///
    /// Returns `Self::Of<B>`. `g` is the backward-direction function;
    /// the Invariant laws (identity and composition, see the trait docs)
    /// do **not** require `g` to be an inverse of `f` — a covariant
    /// instance may ignore `g` entirely, which is lawful. Round-tripping
    /// holds only when the supplied `f` and `g` actually form an inverse
    /// pair, and is not part of the contract.
```

## Constraints

- Doc comments, the two named tests, and the one CI line only. No impl changes. No `git` commands.
- The two verification probes (R5-1 compose-law typecheck; R5-5 gate-bites) run in **scratch copies under `/tmp`** — never in the repo.
- `cargo fmt -p karpal-core -- --check` must pass.

## Completion (filtered)

```bash
cargo test -p karpal-core 2>&1 | grep -E '^test result' | head -1
cargo test -p karpal-core --no-default-features 2>&1 | grep -E '^test result' | head -1
cargo test -p karpal-core --no-default-features --features alloc 2>&1 | grep -E '^test result' | head -1
cargo clippy -p karpal-core --all-features --all-targets -- -D warnings 2>&1 | grep -cE '^error(\[|:)'
RUSTDOCFLAGS='-W missing-docs' cargo doc -p karpal-core --no-deps 2>&1 | grep -cE 'warning: (missing|unresolved)'
cargo fmt -p karpal-core -- --check && echo FMT-OK
```

Expected: **336** / **198** / **336** / clippy **0** / docs **0** / FMT-OK.

## Out of scope

Everything else. F9, F10. Any other doc or test.
