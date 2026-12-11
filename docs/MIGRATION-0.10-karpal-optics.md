# karpal-optics 0.10 — breaking changes and downstream fast-follows

**Status: FINAL for 0.10.0** — written against the branch, not a proposal (2026-12-10). Every
change listed here is committed on `chore/audit-karpal-optics` (PR #189); commit shas are given
per section. "Before" is the published surface at develop `7bbd428` (`karpal-optics` 0.9.1),
read from the code at that sha. "After" is read from the code on the branch and, for the
auto-trait table, asserted by the compiler.

**Revised in round 2 (PR #189) after an independent re-derivation of every row from the code at
both ends.** Three rows of the first version were wrong and are corrected below: the
`ComposedLens::from_fns` signature (§2), the number of `'static` clauses removed (§3d — four, not
twenty) and the bounds that remain on `Lens::transform` (§3d).

**Revised again in round 3.** Four passages of the round-2 version were still wrong or overbroad:
the stated *reason* the four clauses could go (§3d — they are not redundant with the result type),
what `Prism::then` does with an unlawful inner (§3f — it rebuilds the inner's residual, it does not
repair it), which book pages the guard compiles (§6 — discovered, not listed), and "no cross-family
`then`" (§7 — a `then` that returns its own family accepts an inner optic of another).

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
| `ComposedLens::from_fns(getter, setter)` | `Lens::new(getter, setter)` | rename the call **and drop the `Box::new`**: `from_fns` took `Box<dyn Fn(&S) -> X>` and `Box<dyn Fn(S, Y) -> T>`; `Lens::new` takes the closures themselves (now `Send + Sync + 'static`) |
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
| A caller handing `Traversal`/`Fold`/`Setter` a closure capturing something `!Send` (an `Rc`, a raw pointer, …) | **newly rejected** (`Send + Sync` is now required; these three stored unsynced closures — `Traversal` two `Rc<dyn Fn>`, `Fold` and `Setter` one `Box<dyn Fn>` — and accepted `!Send` captures) |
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
| `Lens::transform` | inside an `impl<S: Clone>` block; `where S, T, A, B: 'static` | out of the `S: Clone` block; **still** `where S, T, A, B: 'static` (required by `Strong::first` / `Profunctor::dimap`) |
| conversion methods (15 at 0.9.1, 18 now) | 37 `'static` clauses in total | **33 remain** on the same fifteen edges. Four were removed, on two: `Iso → Lens` dropped `S, A` and `Traversal → Fold` dropped `S, A`. Three edges are new (`Iso → Prism`, `Traversal → Setter`, `Getter → Fold`) |

Which clauses a conversion needs is mechanical, and follows from what its closures **capture**,
not from the result type. A callback moved across as-is needs nothing; a fresh closure must
itself be `'static`, so every type parameter in a *captured* callback's type must be `'static`.
`Iso → Lens` builds a setter that captures the backward callback (`B -> T`), so it keeps
`T, B: 'static`, and moves the getter as-is, so it needs nothing of `S, A` — that is the
removal. `Iso → Prism` is the mirror image: `S, A: 'static` kept, nothing of `T, B`. At 0.9.1
`to_lens` captured the two *function pointers* in fresh closures, which is where its `S, A:
'static` came from; with the `Arc` moved instead, those two clauses have nothing to serve.

The removal is caller-visible in one direction only, and nothing that compiled before stops
compiling: an `Iso` whose *source* borrows can now be converted to a `Lens` (and a `Traversal`
whose source borrows to a `Fold`), because the conversion no longer closes over anything of
type `S` or `A`. A lens over a borrowed source type was always constructible with `Lens::new`
— non-capturing closures are `'static` whatever their signatures mention — so no "impossibility"
is being claimed for the result type. All three facts are compiled as doctests on `Lens`: two
that run, and one `compile_fail` for the conversion whose *target* borrows.

An earlier version of this paragraph claimed the removed clauses were "redundant with the
result type", because "a value of `Lens<S, …>` cannot exist for a non-`'static` `S`". That was
false (round 3, R3-1); the count of clauses was right.

Bounds that were **not** removed are listed next.

Bounds that remain on *methods* (unchanged or required by `karpal-profunctor`'s own signatures):
`Prism::preview` — `S: Clone` (it clones the source to match it); `Traversal::set` — `B: Clone`;
`Iso`/`Lens`/`Prism::transform` — `A, B: 'static`; `Traversal::transform` — all four types
`'static` (all four are `Traversing::wander`'s bounds).

### 3e. `then` — bounds

`then` builds closures that capture both optics, so every type parameter is `'static`:
`Iso`/`Lens`/`Prism`/`Traversal`/`Setter::then` — `S, T, A, B, X, Y: 'static`; `Fold::then` and
`Getter::then` — `S, A, B: 'static`; `Review::then` — `T, B, C: 'static`. None of these bounds
is new on a family that had a `then`: 0.9.1's `Lens::then` and `Traversal::then` already required
all six type parameters `'static`, its `Fold::then` and `Getter::then` all three, and
`ComposedLens::then` all four of its own. They are new only for the four families that had no
`then` (`Iso`, `Prism`, `Setter`, `Review`).

### 3f. Behaviour of `Prism::then` (identical for lawful prisms)

Composing `outer.then(inner)`: when the source misses `outer`, the outer residual passes through;
when it matches `outer` but the outer focus misses `inner`, the result is
`outer.build(inner_residual)`. That equals the original source **when both prisms are lawful** —
the inner residual is then the outer focus (inner law 3), which the outer rebuilds to `s`
(outer law 2). For an unlawful `inner`, the composite rebuilds *whatever residual the inner
matcher chose* — it does not repair it. With a lawful `outer = |s: Option<Option<i32>>|
s.ok_or(None)` and `inner = |s: Option<i32>| s.ok_or(Some(99))`, the identity update of
`Some(None)` is `Some(Some(99))` (compiled: `a_lawful_outer_does_not_repair_an_unlawful_inner`).
Source preservation in a composite needs both components lawful. (0.9.1 had no `Prism::then`.
An earlier version of this paragraph said the opposite about the unlawful case; round 3, R3-3.)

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
| The laws on every type's documentation — with each family's *scope* statement (what the laws do and do not say about the mixed instantiations of a polymorphic optic) and the traversal's shape precondition stated as a precondition | `b9d3de7`, `9342933`, round 2 |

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
| 3 | `karpal-discovery` | `data/concepts.toml`, concept `optic`: `symbol_refs = ["karpal-optics::Optic"]`; aliases `lens`/`prism`/`traversal`/`iso`; relation `optic —composes_with→ profunctor` | **prose corrected in this PR (round 2).** The symbol path `karpal-optics::Optic` did not resolve at 0.9.1 (`Optic` sat at `optic::Optic`) and resolves from `9342933`. Its prose called every optic "bidirectional", which is false of `Getter`/`Fold` (read-only), `Review` (construct-only) and `Setter` (modify-only); round 2 rewrote the summary to name all eight families. Goldens index nothing from optics. |
| 3b | `karpal-profunctor/README.md` | prose under `ForgetF` ("used by `Getter`, `Fold`, and read-only optics") and `TaggedF` ("used by `Review`") | **fixed in this PR** (round 4). False at 0.9.1 too: optics never built an optic on a profunctor. Now says what is true — `ForgetF` is how `karpal-optics` reads through an `Iso`, `Prism` or `Traversal` (`transform::<ForgetF<String>>`); `Getter`, `Fold` and `Review` are plain shared closures. The books' `profunctor-family.md` pages hedge correctly ("conceptually") and are unchanged |
| 4 | Book EN / Book JA | `reference/optics.md`, `examples/basic.md`, `examples/domain-model-optics.md`, `examples/data-transformation.md`, `introduction.md`, `guide/feature-flags.md`, `architecture-full.md` | **done in this PR** (`500c063`, `e0c4787`). Prose claims on all seven pages were rewritten on the new API. **Compiled:** every runnable optics example in either book — the guard walks `book/src` and `book-ja/src` for fences that **name** the crate (`karpal_optics`, or `karpal_std` with an optic name), so the set is discovered, not listed; today 11 pages (those five plus the README), 32 distinct bodies (round 3, R3-5: the introduction and two example pages had been outside a hand-maintained list of four). Naming the crate is a convention, not a characterisation of what compiles: the guard refuses the **tokens** through which a fence could reach the crate without its name (a metavariable expression or a macro invoked through one -- raw included; a name with a non-ASCII character beside it is refused as unreadable, since where it ends is not the guard's to know -- file inclusion, a module's path attribute, and an out-of-line module `mod x;`, which rustdoc resolves beside the doctest source); of the dependencies it checks that every crate a doctest can name without naming this one is a workspace crate, not a proc-macro crate (`proc-macro` or `proc_macro` a key of `[lib]`, however spelled, quoted or dotted, or `proc-macro` in its `crate-type` -- read from the parsed manifest), whose sources -- read where each crate's manifest says its library is, and never through `include!` or a path attribute -- neither mention it nor hold a macro expansion or metavariable expression (`${`, `$$`) that could assemble its name, and assumes the same of the registry dev-dependencies (`proptest`, `pulldown-cmark`, `toml`) -- the whole dependency check one function of two directories, through which the real tree and every fabricated tree alike go; a page, directory or README it cannot read -- or cannot even classify as present or absent -- is a failure, never an absence; and a package (the marker beside a manifest `cargo package` wrote) reads nothing beside itself and locates itself in one place, a manifest that is not TOML is not evidence of one (read with a parser, not with a reader written in the guard), and a key called `workspace` under a `metadata` table is a value, not an inheritance (rounds 4--7: a substring rule was walked by a comment between two tokens; the README walk answered "no" where it could not tell; four token sequences were walked by a plain `mod x;`; a package was refused for its unpacker's books, and another for the word `.workspace` in its description; round 7: a combining mark ended a metavariable's name early, a package read its unpacker's `netlify.toml`, a quoted table header, a quoted key and a four-quote string ending `cargo package` writes walked past the hand-written manifest reader, a dependency's macro assembled the crate's name with `${concat(…)}`, and the production filter over dependency sources was exercised by no fixture) |
| 5 | Crate README | family table, composition claim, examples | **done in this PR**; the capturing example is lawful (`9342933`), and the README is one of the pages the book guard compiles (round 2). **Workspace `README.md`** (three optics examples: lens + `FnP` transform, prism, composed lenses): compiled by the same guard since round 4 — until then by nothing, and the composed-lens example had not built since 2026-03-04 (`c.ceo.clone()` on a `Person` without `Clone`); fixed (`#[derive(Clone)]`) |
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
- **No cross-family `then` that picks the join.** Every `then` returns its own family and accepts
  anything that converts *into* it (`impl Into<Family>`), so `lens.then(iso)` compiles — the
  inner `Iso` is taken as a `Lens`. What does not exist is a `then` that returns a family
  neither argument belongs to; composition across families is still a conversion first, and
  the books carry the 8×8 table. (Deliberate: the exact join of `Lens` and `Prism` is an *affine traversal*, which
  is not one of the eight; composing through `Traversal` is a labelled weakening. The exact join
  of `Prism` and `Getter` — either order — is an *affine fold*, likewise unnamed; composing
  through `Fold` is the matching weakening.)
- **No enforcement of the laws or of parametricity.** Each family's documentation states its
  laws and their scope; the types store callbacks and trust the constructor. Round 2 made the
  scope explicit: the laws are per simple instantiation, and coherence of the mixed
  instantiations of a polymorphic optic is an obligation that a `TypeId`-reading callback can
  break (compiled in the crate's tests).
