# karpal-optics 0.10 — breaking changes and downstream fast-follows

**Status: FINAL for 0.10.0** — written against the branch, not a proposal (2026-12-10). Every
change listed here is committed on `chore/audit-karpal-optics` (PR #189); commit shas are given
per section. "Before" is the published surface at develop `7bbd428` (`karpal-optics` 0.9.1),
read from the code at that sha. "After" is read from the code on the branch and, for the
auto-trait table, asserted by the compiler.

This is the account the operator asked for: every breaking change to `karpal-optics` in 0.10.0,
*and* every known downstream surface it touches, so each IA consumer can fast-follow.

**Why breaking changes are here.** Operator directive (2026-12-10): *breaking API changes are
acceptable — what matters is that the category theory is right.* The decision recorded on PR #189
(comment 7602590077) is **option B, uniform**: one representation for all eight optics, the
conversion lattice as the API. The audit record is the PR thread; findings are in
`docs/plans/audit-0.10-karpal-optics-r1.md`.

**Semver posture.** The workspace is pre-1.0; 0.x minor bumps carry breaking changes by
convention. 0.10.0 ships these together with `karpal-free`'s `Yoneda<F, A>` → `Yoneda<F, A, B>`.

---

## 1. The design in one paragraph

An optic is two callbacks (one for `Getter`, `Review`, `Fold`, `Setter`), each stored as an
`Arc<dyn Fn(…) -> … + Send + Sync>`. So every optic is `Clone + Send + Sync` (`Clone` is a
refcount bump), every constructor accepts any `impl Fn … + Send + Sync + 'static` — including
closures that capture run-time data — and **composition stays inside the family**: `then` on a
`Lens` returns a `Lens`. There are exactly eight optic types. The four `Composed*` types that the
old design needed to store boxed closures no longer exist, because every type now stores them.
Between families there are 18 explicit `From` conversions (`to_*` methods); composing across
families means converting the outer optic to the result family first (the books state the
doctrine and the 8×8 table).

---

## 2. Removed — will not compile

| Removed (0.9.1) | Replacement | Mechanical fix |
|---|---|---|
| `ComposedLens<S, T, A, B>` | `Lens<S, T, A, B>` | type substitution |
| `SimpleComposedLens<S, A>` | `SimpleLens<S, A>` | type substitution |
| `ComposedLens::from_fns(getter, setter)` | `Lens::new(getter, setter)` | rename the call |
| `ComposedTraversal<S, T, A, B>` | `Traversal<S, T, A, B>` | type substitution |
| `ComposedFold<S, A>` | `Fold<S, A>` | type substitution |
| `ComposedGetter<S, A>` | `Getter<S, A>` | type substitution |

Landed in `b9d3de7`. All six names are absent from `karpal-optics/src` and from `karpal-std`.

## 3. Changed signatures

### 3a. Return types (source-compatible at the call site, breaking in a named type)

| Method | Returned (0.9.1) | Returns (0.10.0) |
|---|---|---|
| `Lens::then` | `ComposedLens<S, T, X, Y>` | `Lens<S, T, X, Y>` |
| `Traversal::then` | `ComposedTraversal<S, T, X, Y>` | `Traversal<S, T, X, Y>` |
| `Fold::then` | `ComposedFold<S, B>` | `Fold<S, B>` |
| `Getter::then` | `ComposedGetter<S, B>` | `Getter<S, B>` |
| `Iso::to_lens` | `ComposedLens<S, T, A, B>` | `Lens<S, T, A, B>` |

`Lens::then`, `Traversal::then`, `Fold::then`, `Getter::then` took a concrete optic by value; they
now take `impl Into<Family>` — so an `Iso`, a `Lens` or a `Prism` can be passed to `Traversal::then`
directly.

### 3b. Constructors — representation change

Every constructor took a `fn` pointer (`Lens::new(getter: fn(&S) -> A, setter: fn(S, B) -> T)`) or
stored a boxed closure (`Traversal`: two `Rc<dyn Fn>`; `Fold`, `Setter`: one `Box<dyn Fn>` each).
All eight now take
`impl Fn(…) -> … + Send + Sync + 'static`:

```rust
Iso::new(forward: impl Fn(&S) -> A + Send + Sync + 'static, backward: impl Fn(B) -> T + Send + Sync + 'static)
Lens::new(getter: impl Fn(&S) -> A + Send + Sync + 'static, setter: impl Fn(S, B) -> T + Send + Sync + 'static)
Prism::new(match_: impl Fn(S) -> Result<A, T> + Send + Sync + 'static, build: impl Fn(B) -> T + Send + Sync + 'static)
Traversal::new(get_all: impl Fn(&S) -> Vec<A> + Send + Sync + 'static,
               modify_all: impl Fn(S, &dyn Fn(A) -> B) -> T + Send + Sync + 'static)
Setter::new(modify: impl Fn(S, &dyn Fn(A) -> B) -> T + Send + Sync + 'static)
Fold::new(fold_fn: impl Fn(&S) -> Vec<A> + Send + Sync + 'static)
Getter::new(get: impl Fn(&S) -> A + Send + Sync + 'static)
Review::new(build: impl Fn(B) -> T + Send + Sync + 'static)
```

| Who | Effect |
|---|---|
| Call sites passing `fn` items / non-capturing closures to `Iso`, `Lens`, `Prism`, `Getter`, `Review` | **compile unchanged** (a `fn` pointer coerces to `impl Fn`) |
| The same, to `Traversal::new`, `Fold::new`, `Setter::new` | compile unchanged **if** the value is `Send + Sync` — a `fn` pointer always is |
| A caller handing `Traversal`/`Fold`/`Setter` a closure capturing something `!Send` (an `Rc`, a raw pointer, …) | **newly rejected** (`Send + Sync` is now required; these three stored `Rc<dyn Fn>` and accepted `!Send` captures) |
| Anyone wanting a capturing closure in `Iso`, `Lens`, `Prism`, `Getter`, `Review` | newly **possible** (was `E0308`) |

### 3c. Auto traits — compiler-asserted

| Type | 0.9.1 | 0.10.0 |
|---|---|---|
| `Iso`, `Lens`, `Prism`, `Getter`, `Review` | `Send + Sync`; not `Clone`; not `Copy`; not `Debug` | `Clone + Send + Sync + Debug`; not `Copy` |
| `Traversal`, `Fold`, `Setter` | **not** `Clone`, `Send`, `Sync`, `Debug`, `Copy` (held `Rc<dyn Fn>` / `Box<dyn Fn>` without `+ Send + Sync`) | `Clone + Send + Sync + Debug`; not `Copy` |

No optic was ever `Copy` — not `Lens` at 0.9.1 (`E0277`), and none is now (8 × `E0277` on the
branch). A document that told you a `Lens` is `Copy` was wrong then and is wrong now.

### 3d. Bounds removed (strictly widening — existing code keeps compiling)

| Surface | 0.9.1 | 0.10.0 |
|---|---|---|
| `Iso::over`, `Lens::over` | `S: Clone` | no bound |
| `Lens::transform` | inside an `impl<S: Clone>` block | no bound beyond `Strong`'s own (`A, B: 'static`) |
| conversion methods | carried 20 `'static` clauses that only served moving a stored pointer | all 20 removed — each by a removal probe (the crate compiles without it) |

Bounds that remain on *methods* (unchanged or required by `karpal-profunctor`'s own signatures):
`Prism::preview` — `S: Clone` (it clones the source to match it); `Traversal::set` — `B: Clone`;
`Iso`/`Lens`/`Prism::transform` — `A, B: 'static`; `Traversal::transform` — all four types
`'static` (all four are `Traversing::wander`'s bounds).

### 3e. `then` — bounds

`then` builds closures that capture both optics, so every type parameter is `'static`:
`Iso`/`Lens`/`Prism`/`Traversal`/`Setter::then` — `S, T, A, B, X, Y: 'static`; `Fold::then` and
`Getter::then` — `S, A, B: 'static`; `Review::then` — `T, B, C: 'static`. This is not new on
`Lens`: 0.9.1's `Lens::then` and `ComposedLens::then` already required all six type parameters
`'static`. It is new for the four families that had no `then`.

### 3f. Behaviour of `Prism::then` (identical for lawful prisms)

Composing `outer.then(inner)`: when the source matches `outer` but the outer focus does not match
`inner`, the result is `outer.build(inner.build-miss residual)`. Prism laws 2 and 3 make that equal
to the original source for lawful prisms; for an unlawful `inner` it is the residual law 3 demands,
not whatever the inner's matcher chose to return. (0.9.1 had no `Prism::then`.)

---

## 4. Added — non-breaking

| Addition | Where |
|---|---|
| `Clone`, `Debug` on all eight types | `b9d3de7` |
| `Iso::then`, `Prism::then`, `Setter::then`, `Review::then` (same family, `impl Into<Family>`) | `b9d3de7` |
| `Iso::to_prism` (the books already promised it) | `b9d3de7` |
| `Traversal::to_setter`, `Getter::to_fold` | `b9d3de7` |
| 18 `From` impls — `.into()` and `then(impl Into<_>)` — with exactly the bounds in the book's table (`book/src/reference/optics.md`, "Conversions") | `b9d3de7` |
| `Optic` re-exported at the crate root (`karpal_optics::Optic`; it was reachable only as `karpal_optics::optic::Optic`) | `9342933` |
| The laws, complete, on every type's documentation | `b9d3de7`, `9342933` |

The 18 edges: `Iso` → `Lens`, `Prism`, `Traversal`, `Setter`, `Getter`, `Review`, `Fold` ·
`Lens` → `Getter`, `Setter`, `Traversal`, `Fold` · `Prism` → `Review`, `Setter`, `Traversal`,
`Fold` · `Traversal` → `Setter`, `Fold` · `Getter` → `Fold`.

---

## 5. Costs, per layout

- **Allocations per construction:** two `Arc`s for `Iso`, `Lens`, `Prism`, `Traversal` (two
  callable fields); one for `Setter`, `Fold`, `Getter`, `Review`. (0.9.1: zero for the five
  `fn`-pointer types; two `Rc`s for `Traversal`; one `Box` each for `Fold` and `Setter`.)
  `Clone` allocates nothing.
- **Dispatch:** every `get`/`set` is an indirect call through a trait object. 0.9.1's `fn`-pointer
  calls were indirect as well; the change is fat-pointer vs thin-pointer, not indirect vs direct.
- **Thread-safety is now required of every capture** (§3b) — the price of all eight being
  `Send + Sync`.

---

## 6. Downstream consumers — final state

Measured at develop `7bbd428`; status at `9342933`.

| # | Consumer | Surface | Status |
|---|---|---|---|
| 1 | **`karpal-std`** (this workspace) | `src/lib.rs`: one `pub use karpal_optics::{Fold, Getter, Iso, Lens, Optic, Prism, Review, Setter, SimpleIso, SimpleLens, SimplePrism, SimpleSetter, SimpleTraversal, Traversal}` — the crate root, verbatim | **done in this PR** (`e0c4787`, `9342933`); 9 tests + doctests pass |
| 1b | `karpal-std/examples/` | `domain_model_optics.rs` (was 2 `Composed*`, 6 `.then()`), `data_transformation.rs` | **done in this PR**; all four examples build and run |
| 2 | **Orlando** (external IA repo) | `Cargo.toml` `karpal-optics = "0.2"` (caret → `< 0.3`: will not see 0.10 until bumped); `src/lib.rs` `pub use karpal_optics::{Getter, Review, Setter};` — **zero call sites** (Orlando has its own prism in `src/optics.rs`) | one commit, on its own schedule — checklist below |
| 3 | `karpal-discovery` | `data/concepts.toml`, concept `optic`: `symbol_refs = ["karpal-optics::Optic"]`; aliases `lens`/`prism`/`traversal`/`iso`; relation `optic —composes_with→ profunctor` | **no action.** The symbol path `karpal-optics::Optic` did not resolve at 0.9.1 (`Optic` sat at `optic::Optic`) and resolves from `9342933`. Goldens index nothing from optics. |
| 4 | Book EN / Book JA | `reference/optics.md`, `examples/basic.md`, `examples/domain-model-optics.md`, `examples/data-transformation.md`, `introduction.md`, `guide/feature-flags.md`, `architecture-full.md` | **done in this PR** (`500c063`, `e0c4787`); every runnable fence is compiled by `cargo test --doc` through a guard |
| 5 | Crate README | family table, composition claim, examples | **done in this PR**; the capturing example is lawful (`9342933`) |
| 6 | crates.io dependents | — | **unknowable from here**; this document is for them |

Not downstream (checked at `7bbd428`): the root `README.md` `no_std` list omits optics (correct —
optics is std-only); `CHANGELOG.md` carried no optics claims.

### Orlando — checklist

```sh
# in Orlando, on a branch:
sed -i 's/karpal-optics = "0.2"/karpal-optics = "0.10"/' Cargo.toml
cargo update -p karpal-optics
cargo build            # expected: unchanged — {Getter, Review, Setter} and their names are kept
cargo test
```

Nothing else to touch: Orlando only re-exports the three names and never calls a constructor, so
neither the `Send + Sync` requirement on `Setter::new` nor the return-type changes can reach it.
If Orlando's own `optics.rs` has superseded them, delete the re-export and the dependency instead.

### A generic downstream, in order

1. Replace the six removed names (§2). The compiler names every site.
2. `match`/`let` on `then`/`to_lens` results: fix the named types (§3a).
3. If you stored `Traversal`/`Fold`/`Setter` built from `!Send` captures: wrap the state
   differently or drop those captures (§3b).
4. If you relied on `Iso::over`/`Lens::over`/`Lens::transform` *requiring* `S: Clone` to rule out
   a type at compile time: that gate is gone (§3d) — nothing else changes.
5. `cargo build && cargo test`. Expected: green after step 1–2 for a caller that only composed
   same-family optics.

---

## 7. What this crate is *not* changing in 0.10

- **No `no_std`/`alloc` gate.** `karpal-profunctor::Traversing` (which `Traversal::transform`
  needs) is alloc-gated and the crate is `Vec`/`Arc` throughout. The 0.10 fix is that the
  documentation stopped claiming it (`e0c4787`).
- **No `Copy` optics.** They hold `Arc`s.
- **No cross-family `then`.** Composition across families is a conversion first; the books carry
  the 8×8 table. (Deliberate: the exact join of `Lens` and `Prism` is an *affine traversal*, which
  is not one of the eight; composing through `Traversal` is a labelled weakening.)
