# Unit plan — audit `karpal-optics`, unit 1: the uniform representation (option B)

**Crate 5 of the 0.10 audit · PR #189 · after r1 triage · 2026-12-10**
**Branch:** `chore/audit-karpal-optics` (checked out in the main working tree — edit it directly; do **not** commit, push, or change git state; the orchestrator verifies and commits).
**Contract:** `docs/plans/audit-0.10-karpal-optics-r1.md` · r1 review + triage: PR #189 comments.

## 0. What was decided, and what this unit is

Two operator decisions govern this unit (PR #189, 2026-12-10):

1. **B — uniform, breaking.** *"What matters is that the category theory is right."*
2. **`Arc<dyn Fn + Send + Sync>`** is the sharing model — every optic becomes `Clone + Send + Sync`.

Today `Lens`, `Prism`, `Iso`, `Getter`, `Review` store `fn` pointers, so they cannot capture runtime data (`E0308: expected fn pointer, found closure`), so composition needs separate `Box<dyn Fn>` types (`ComposedLens`, `ComposedTraversal`, `ComposedFold`, `ComposedGetter`), three of which cannot compose further, and none of the eight types is `Clone`. This unit replaces all of that with one uniform representation in which **the lattice is the API**.

**In scope:** every file under `karpal-optics/src/`, plus `karpal-optics/README.md`.
**Out of scope (other units — do not touch):** `karpal-std/**` (unit 3), `book/**` and `book-ja/**` (unit 4), `docs/MIGRATION-0.10-karpal-optics.md` (unit 5), `.github/**`. The workspace will **not** compile for `karpal-std` when you finish — that is expected and is unit 3's first commit. `cargo test -p karpal-optics` must pass.

## 1. Representation — all eight types

Replace the fields of every concrete optic. All trait objects carry `+ Send + Sync + 'static`.

```rust
#[derive(Clone)]
pub struct Iso<S, T, A, B> {
    forward: Arc<dyn Fn(&S) -> A + Send + Sync>,
    backward: Arc<dyn Fn(B) -> T + Send + Sync>,
}

#[derive(Clone)]
pub struct Lens<S, T, A, B> {
    getter: Arc<dyn Fn(&S) -> A + Send + Sync>,
    setter: Arc<dyn Fn(S, B) -> T + Send + Sync>,
}

#[derive(Clone)]
pub struct Prism<S, T, A, B> {
    /// Attempt to match. `Ok(a)` = matched, `Err(t)` = didn't match (the residual; must be `s` itself — see Laws).
    match_: Arc<dyn Fn(S) -> Result<A, T> + Send + Sync>,
    /// Construct a `T` from the replacement value.
    build: Arc<dyn Fn(B) -> T + Send + Sync>,
}

#[derive(Clone)]
pub struct Traversal<S, T, A, B> {
    get_all: Arc<dyn Fn(&S) -> Vec<A> + Send + Sync>,          // was Rc<dyn Fn>
    modify_all: Arc<dyn Fn(S, &dyn Fn(A) -> B) -> T + Send + Sync>,
}

#[derive(Clone)]
pub struct Setter<S, T, A, B> {
    modify: Arc<dyn Fn(S, &dyn Fn(A) -> B) -> T + Send + Sync>, // was Box<dyn Fn>
}

#[derive(Clone)]
pub struct Fold<S, A> {
    fold_fn: Arc<dyn Fn(&S) -> Vec<A> + Send + Sync>,          // was Box<dyn Fn>
}

#[derive(Clone)]
pub struct Getter<S, A> {
    get: Arc<dyn Fn(&S) -> A + Send + Sync>,                   // was fn(&S) -> A
}

#[derive(Clone)]
pub struct Review<T, B> {
    build: Arc<dyn Fn(B) -> T + Send + Sync>,                  // was fn(B) -> T
}
```

- `use std::sync::Arc;` replaces `use std::rc::Rc;` (`lens.rs:4`, `traversal.rs:6`). No `Rc` remains in the crate.
- **`Debug`:** `Arc<dyn Fn>` is not `Debug`. Write a manual `impl<S, T, A, B> fmt::Debug for Lens<S, T, A, B>` for each of the eight types that prints only the type name (`f.debug_struct("Lens").finish()`); same shape for the rest.
- **`Optic` marker:** `impl Optic` for exactly the eight types. `ComposedLens`, `SimpleComposedLens`, `ComposedTraversal`, `ComposedFold`, `ComposedGetter` and `ComposedLens::from_fns` are **removed**.
- Type aliases kept: `SimpleIso<S, A>`, `SimpleLens<S, A>`, `SimplePrism<S, A>`, `SimpleTraversal<S, A>`, `SimpleSetter<S, A>`.
- **No `Copy`** for any optic (none exists today either — `SimpleLens<i32,i32>: Copy` is E0277 today).

## 2. Constructors — `impl Fn + Send + Sync + 'static`; source-compatible with every existing call site

```rust
impl<S, T, A, B> Iso<S, T, A, B> {
    pub fn new(
        forward: impl Fn(&S) -> A + Send + Sync + 'static,
        backward: impl Fn(B) -> T + Send + Sync + 'static,
    ) -> Self;
}
Lens::new(getter: impl Fn(&S) -> A + Send + Sync + 'static,
          setter: impl Fn(S, B) -> T + Send + Sync + 'static) -> Self
Prism::new(match_: impl Fn(S) -> Result<A, T> + Send + Sync + 'static,
           build: impl Fn(B) -> T + Send + Sync + 'static) -> Self
Getter::new(get: impl Fn(&S) -> A + Send + Sync + 'static) -> Self
Review::new(build: impl Fn(B) -> T + Send + Sync + 'static) -> Self
Traversal::new(get_all: impl Fn(&S) -> Vec<A> + Send + Sync + 'static,
               modify_all: impl Fn(S, &dyn Fn(A) -> B) -> T + Send + Sync + 'static) -> Self
Setter::new(modify: impl Fn(S, &dyn Fn(A) -> B) -> T + Send + Sync + 'static) -> Self
Fold::new(fold_fn: impl Fn(&S) -> Vec<A> + Send + Sync + 'static) -> Self
```
No bounds on **type parameters** in any constructor (`fn` pointers are `Send + Sync`, so all existing call sites — including the books' and `karpal-std`'s — keep compiling).

## 3. The lattice is the API

### 3a. Exact "is-a" conversions — implement as `From`, expose as `to_*`

The left column converts **exactly** into the right (no information lost). Implement each edge as `impl From<Outer> for Inner` **and** a named method `to_<inner>()` that delegates to it. Where-clauses: keep exactly the `'static` bounds the compiler requires for the edge (they exist today on the `to_*` methods); each conversion's doc says why (see §5).

| From \ To | Traversal | Lens | Prism | Getter | Review | Setter | Fold |
|---|---|---|---|---|---|---|---|
| `Iso` | ✓ (`to_traversal`) | ✓ (`to_lens` — now returns `Lens`) | ✓ **`to_prism` — NEW** | ✓ | ✓ | ✓ | ✓ |
| `Lens` | ✓ | — | — | ✓ | — | ✓ | ✓ |
| `Prism` | ✓ | — | — | — | ✓ | ✓ | ✓ |
| `Traversal` | — | — | — | — | — | ✓ **`to_setter` — NEW** | ✓ |
| `Getter` | — | — | — | — | — | — | ✓ **`to_fold` — NEW** |
| `Setter` | — | — | — | — | — | — | — |
| `Review` | — | — | — | — | — | — | — |
| `Fold` | — | — | — | — | — | — | — |

Definitions that are new:
- `Iso::to_prism`: `match_ = move |s| Ok(forward(&s))`, `build = backward`. (Lawful: `preview(review b) = Some(fwd(bwd b)) = Some b` by law 1; always matches, and `review(a) = bwd(a) = bwd(fwd(s)) = s` by law 2.)
- `Traversal::to_setter`: `modify = move |s, f| modify_all(s, f)` (a traversal is a setter).
- `Getter::to_fold`: `fold_fn = move |s| vec![get(s)]`.
- `Iso::to_lens`: `getter = forward`, `setter = move |_s, b| backward(b)`.

### 3b. Composition — `then` on every family, same-family result

```rust
Lens::then<I>(self, inner: I)       -> Lens<S, T, X, Y>        where I: Into<Lens<A, B, X, Y>>
Prism::then<I>(self, inner: I)      -> Prism<S, T, X, Y>       where I: Into<Prism<A, B, X, Y>>      // NEW
Iso::then<I>(self, inner: I)        -> Iso<S, T, X, Y>         where I: Into<Iso<A, B, X, Y>>        // NEW
Traversal::then<I>(self, inner: I)  -> Traversal<S, T, X, Y>   where I: Into<Traversal<A, B, X, Y>>
Fold::then<I>(self, inner: I)       -> Fold<S, Y>              where I: Into<Fold<A, Y>>
Getter::then<I>(self, inner: I)     -> Getter<S, Y>            where I: Into<Getter<A, Y>>
Setter::then<I>(self, inner: I)     -> Setter<S, T, X, Y>      where I: Into<Setter<A, B, X, Y>>     // NEW  (inner acts on the focus A producing B)
Review::then<I>(self, inner: I)     -> Review<T, C>            where I: Into<Review<B, C>>           // NEW
```
(`std`'s blanket `impl<T> From<T> for T` makes every family `Into` itself, so `lens.then(other_lens)` still works. Type-variable names must line up per family as today: `Lens<S, T, A, B>` source `S`, focus `A`, replacement `B`, modified source `T`.)

**Bodies** (`outer` = `self`, `inner` = the converted argument):

- `Lens ∘ Lens`: `getter = move |s| inner.getter(outer.getter(s))`; `setter = move |s, y| outer.setter(s, inner.setter(outer.getter(&s), y))`.
- `Prism ∘ Prism`: `match_ = move |s| match (outer.match_)(s) { Ok(a) => (inner.match_)(a), Err(t) => Err(t) }`; `build = move |b| (outer.build)((inner.build)(b))`.
- `Iso ∘ Iso`: `forward = move |s| (inner.forward)((outer.forward)(s))`; `backward = move |b| (outer.backward)((inner.backward)(b))`.
- `Traversal ∘ Into<Traversal>`: as today's `Traversal::then` (`get_all` flat-maps outer then inner; `modify_all = |s, f| outer.modify_all(s, &|a| inner.modify_all(a, f))`).
- `Fold ∘ Fold`, `Getter ∘ Getter`: as today.
- `Setter ∘ Setter`: `modify = move |s, f| outer.modify(s, &|a| inner.modify(a, f))`.
- `Review ∘ Review`: `build = move |c| (outer.build)((inner.build)(c))`.

Each `then` carries the `'static` where-clauses the compiler requires on its type parameters (they are real — E0309, removal-probe verified for all 19 existing clauses; a closure stored behind `Arc<dyn Fn … + 'static>` that captures an `Arc<dyn Fn(&S) -> A …>` needs `S: 'static`, and likewise for each parameter the captured signature mentions). **Do not add or drop any without a removal probe** (delete → `cargo build -p karpal-optics` → record).

### 3c. Cross-family composition — the doctrine the docs teach

> **Weaken the outer optic to the result family, then compose same-family.** This is exact wherever the join has a name: `Lens ∘ Getter = Getter` (`lens.to_getter().then(g)`), `Lens ∘ Fold = Fold`, `Lens ∘ Setter = Setter`, `Prism ∘ Review = Review` (`prism.to_review().then(r)`), `Iso ∘ X = X`, `X ∘ Iso = X` (`Iso: Into` every family), `Traversal ∘ Getter = Fold`, `Prism ∘ Getter` → Fold. For `Lens ∘ Prism` and `Prism ∘ Lens` the exact join is an **affine traversal** (at most one focus; `Strong + Choice`) — a family this crate does not name — so compose through `Traversal`, a deliberate weakening: `lens.to_traversal().then(prism)`.

Put this paragraph (or its content) in the crate-level docs and in `Lens::then`'s / `Traversal::then`'s docs. **Never call `Traversal` "the join" of Lens and Prism** (r1 R1-20).

The full table for the docs (rows outer, columns inner; `A` = affine traversal, unnamed; `Q` = affine fold, unnamed; `—` = no meaningful composite):

| ∘ | Iso | Lens | Prism | Traversal | Getter | Review | Setter | Fold |
|---|---|---|---|---|---|---|---|---|
| **Iso** | Iso | Lens | Prism | Traversal | Getter | Review | Setter | Fold |
| **Lens** | Lens | Lens | A→Traversal | Traversal | Getter | — | Setter | Fold |
| **Prism** | Prism | A→Traversal | Prism | Traversal | Q→Fold | Review | Setter | Fold |
| **Traversal** | Traversal | Traversal | Traversal | Traversal | Fold | — | Setter | Fold |
| **Getter** | Getter | Getter | Q→Fold | Fold | Getter | — | — | Fold |
| **Review** | Review | — | Review | — | — | Review | — | — |
| **Setter** | Setter | Setter | Setter | Setter | — | — | Setter | — |
| **Fold** | Fold | Fold | Fold | Fold | Fold | — | — | Fold |

(`Iso ∘ Review = Review`, `Prism ∘ Review = Review`, `Review ∘ Iso = Review`, `Review ∘ Prism = Review` all go through `Review::then` with `From<Iso>`/`From<Prism> for Review`.)

## 4. Laws — on every public type, in the crate's method names

Write these as `/// # Laws` sections on the struct docs. Scope: **simple optics** (`Simple*`), with the polymorphic caveat stated once. Assume pure, total callbacks and observational equality — say so. Copy the text; do not paraphrase the equations.

**Iso**
```
/// # Laws
///
/// For a simple iso (`SimpleIso<S, A>`), with `s: S`, `a: A`:
///
/// 1. `iso.review(iso.get(&s)) == s`
/// 2. `iso.get(&iso.review(a)) == a`
///
/// A polymorphic iso (`S ≠ T`, `A ≠ B`) must be one coherent family of isomorphisms: every
/// instantiation at `S == T`, `A == B` satisfies both equations. `set`, `over` and `transform`
/// are defined from `get`/`review` and inherit them. The representation enforces neither
/// equation — `new` trusts its caller.
```

**Lens**
```
/// # Laws
///
/// For a simple lens (`SimpleLens<S, A>`), with `s: S`, `a, b: A`:
///
/// 1. GetPut:  `lens.set(s.clone(), lens.get(&s)) == s`
/// 2. PutGet:  `lens.get(&lens.set(s, a)) == a`
/// 3. PutPut:  `lens.set(lens.set(s, a), b) == lens.set(s, b)`
///
/// `over(s, f)` is `set(s, f(get(&s)))` by definition. A polymorphic lens must restrict to a
/// simple lens satisfying the three laws. None of the three is enforced.
```

**Prism** — the third law is r1's R1-19; the orchestrator's first draft wrongly called it definitional
```
/// # Laws
///
/// Let `m` be the constructor's matcher and `build` its builder. For a simple prism
/// (`SimplePrism<S, A>`), with `s: S`, `a: A`:
///
/// 1. ReviewPreview: `prism.preview(&prism.review(a)) == Some(a)`  (`m(build(a)) == Ok(a)`)
/// 2. PreviewReview: `prism.preview(&s) == Some(a) ⟹ prism.review(a) == s`
/// 3. Failure preservation: the matcher's residual is the source itself — for a simple prism,
///    `m(s) == Err(t) ⟹ t == s`.
///
/// Law 3 is what makes `set` and `over` pass an unmatched source through *unchanged*: they
/// return the `Err` residual, and only law 3 says that residual is `s`. A matcher such as
/// `|s: Option<i32>| s.ok_or(Some(99))` satisfies laws 1–2 and violates law 3 — `over(None,
/// |x| x)` would return `Some(99)`. None of the three is enforced.
```

**Traversal** — r1's F4/R1-20 shape
```
/// # Laws
///
/// Assume pure, total callbacks and observational equality. For a simple traversal
/// (`SimpleTraversal<S, A>`), with `s: S` and `f, g: A -> A`:
///
/// 1. Identity:     `trav.over(s, |x| x) == s`
/// 2. Composition:  `trav.over(trav.over(s, f), g) == trav.over(s, |x| g(f(x)))`
/// 3. Coherence:    `get_all(&s)` enumerates exactly the foci `over(s, k)` updates — same
///    order, same multiplicity — and the result of `over(s, k)` depends on `s` only through
///    the values `k` returns for those foci.
///
/// Laws 1–2 constrain `modify_all` alone: a pair with an arbitrary `get_all` satisfies them.
/// Law 3 is a precondition on `new`'s caller — the type stores two independent closures and
/// cannot enforce their agreement (`Traversing::wander` states the same precondition). A
/// lawful traversal is a stable *shape*: a residual recording how many foci `s` has
/// (`Σₙ Xₙ × Aⁿ`), the foci in order, and a rebuild from the residual and the updated foci.
```

**Setter** — r1's F5/R1-24
```
/// # Laws
///
/// `over` is an action of the monoid `(A -> A, composition, identity)` on `S`. For a simple
/// setter (`SimpleSetter<S, A>`), with `s: S` and `f, g: A -> A`:
///
/// 1. Identity:     `setter.over(s, |x| x) == s`
/// 2. Composition:  `setter.over(setter.over(s, f), g) == setter.over(s, |x| g(f(x)))`
///
/// Identity alone does not suffice — `|s, f| s + 2 * (f(s) - s)` satisfies it and fails law 2.
/// A setter is *modify-only* and may have zero, one, or many foci; `Review` is the
/// construction-only optic. Neither law is enforced.
```

**Fold**
```
/// # Laws
///
/// `get_all` is a pure, total, ordered, finite enumeration; `fold_map` is its left monoidal
/// fold, hence a monoid morphism in the mapped function:
/// `fold_map(&s, |a| f(a).combine(g(a))) == fold_map(&s, f).combine(fold_map(&s, g))`
/// for a lawful `Monoid`. `any`, `all`, `find` and `length` are derived from `get_all`.
```

**Getter, Review:** `/// # Laws — none beyond being a pure, total function. `then` is ordinary function composition, with its identity and associativity. (A `Getter` is read-only and has exactly one focus; a `Review` is write-only construction.)`

**On `then` (every family):** `/// # Law — associativity: `(a.then(b)).then(c)` and `a.then(b.then(c))` agree observationally (same `get`/`set`/`preview`/`get_all`/`over` on every input) whenever the components satisfy their laws.`

**On the crate (`lib.rs`, crate-level `//!`):** one paragraph on the family, one on the representation (`Arc<dyn Fn + Send + Sync>`; every optic is `Clone + Send + Sync`; constructors take `impl Fn`), the cross-family doctrine of §3c, and the table.

## 5. Bounds — every one explained where it stands

Keep only what the compiler requires; say why at each site.

- **Remove `S: Clone`** from `Iso::over`, `Lens::over` (removal-probe verified: the crate compiles and tests without them). `Lens::transform` must leave the `impl<S: Clone, …>` block — it never used it.
- **Keep `S: Clone`** on `Prism::preview`, `Prism::to_traversal`, `Prism::to_fold`, with: `// The matcher consumes `S` so the unmatched branch can return `T` without cloning; `preview` has no use for `T`, so it clones `S` to feed the matcher.`
- **Keep `B: Clone`** on `Traversal::set` and `Setter::set`: `// the constant is supplied through `Fn(A) -> B`, called once per focus`.
- **Every `'static` where-clause** on `then`/`transform`/`to_*`/`From` gets a one-line cause: one of
  - `// Required by <Trait>::<method>'s own bounds.` (for `transform`: `Profunctor::dimap` bounds `A, B`; `Strong::first`/`Choice::right` bound all three; `Traversing::wander` bounds all four)
  - `// A closure stored behind `Arc<dyn Fn … + 'static>` that captures a callback whose signature mentions `X` needs `X: 'static`.`
  Do **not** write "every boxed function requires `'static`" — it is not a rule; each clause has a cause.
- No bounds on type parameters in any constructor (§2).

## 6. README (`karpal-optics/README.md`)

- Fix the family table (r1 R1-24): `Getter` — "exactly one, read-only"; `Review` — "construction only"; **`Setter` — "zero, one, or many — modify-only"**; keep `Iso`/`Lens`/`Prism`/`Traversal`/`Fold` rows accurate.
- Replace `All optics support composition and implement the `Optic` marker trait.` (line 182) with the §3c doctrine in two or three sentences and a pointer to the crate docs for the full table.
- The three examples must **compile** as written when wrapped in `fn main` with the shown `struct`/`enum` definitions. In the "Lens composition" section, the result of `ceo.then(name)` is a `Lens` now (not `ComposedLens`): update the sentence and keep the example. Replace the "For profunctor-level composition, use nested transform calls" paragraph: composition no longer loses `transform` — say that a composed `Lens` supports `transform` like any other.
- Add one short example: a lens that **captures** runtime data (the capability this unit adds), e.g. a `Lens<u32, u32, u32, u32>` whose setter adds a run-time `bump`.

## 7. Tests this unit must add (in the crate's `#[cfg(test)]` modules)

Adapt every existing test to the new API (`ComposedLens` → `Lens`, etc.). Keep all existing law tests. Add:

1. **Capturing lens, prism, iso, getter, review** — one test each constructing with a `move` closure that captures a local value, and asserting the capture is used. (Today these are E0308.)
2. **`Send + Sync` and `Clone` for all eight types** — `fn assert_send_sync_clone<T: Send + Sync + Clone + 'static>() {}` invoked for a monomorphic instance of each type.
3. **`Iso::to_prism`** — `preview(&review(b)) == Some(b)`; `over(s, f) == over via lens`.
4. **`Traversal::to_setter`, `Getter::to_fold`** — behaviour on a 3-element traversal and a getter.
5. **Composition, per family** (Lens, Prism, Iso, Traversal, Fold, Getter, Setter, Review): a 2-deep and a 3-deep composite checked on a fixed example, **and** an associativity test `(a.then(b)).then(c)` vs `a.then(b.then(c))` observing `get`/`set` (Lens, Iso via `get`/`review`), `preview`/`review`/`set` on both match and non-match (Prism), `get_all`/`over` (Traversal, Fold via `get_all`, Getter via `get`), `over` (Setter), `review` (Review).
6. **`then` accepting a weaker inner through `Into`**: `lens.then(iso)`, `prism.then(iso)`, `trav.then(lens)`, `trav.then(prism)`, `getter.then(lens)`? — no: `Getter::then` takes `Into<Getter<A, Y>>`; test `lens.to_getter().then(getter)` and `iso.then(iso)`, `fold.then(getter.to_fold())`, `setter.then(lens.to_setter())`, `review.then(prism.to_review())`.
7. **Cross-family idiom**: `lens.to_traversal().then(prism)` gives a 0-or-1 traversal (match and non-match cases).
8. **Setter Composition law** (r1 F5): a proptest on `point_x_setter` with two generated functions drawn from a small closed set (e.g. `|x| x + k`, `|x| x.wrapping_mul(k)` for generated `k`).
9. **Prism failure preservation** (r1 R1-19): a proptest on `circle_prism` with generated non-matching `Shape::Rectangle(w, h)`: `set(s, b) == s` and `over(s, f) == s`. Plus a test named `failure_preservation_is_an_obligation_not_enforced` that builds `Prism::new(|s: Option<i32>| s.ok_or(Some(99)), Some)` and asserts `over(None, |x| x) == Some(99)` — pinning, in the suite, that the type does not enforce law 3 (the doc cites this example).
10. **Every existing test that mentioned a `Composed*` type** keeps its assertions, now against the plain type.
11. Fix the two clippy errors in test code (`getter.rs:59` dead field `y` — read it in the assertion; `review.rs:59` `3.14` → `std::f64::consts::PI` or an integer fixture).

Not in this unit (unit 2): the coherence harness, iso-fixture replacement, generator repair, mutation record.

## 8. Gates — run all; report the numbers

```sh
cargo fmt --all --check
cargo clippy -p karpal-optics --all-targets --all-features -- -D warnings      # 0 warnings
RUSTDOCFLAGS="-D warnings -D missing-docs" cargo doc -p karpal-optics --no-deps  # 0 errors
cargo test -p karpal-optics                                                     # all pass; report count (was 72)
cargo test -p karpal-optics --doc                                               # doctests run
grep -rn 'Rc\b\|ComposedLens\|ComposedTraversal\|ComposedFold\|ComposedGetter\|from_fns\|SimpleComposedLens' karpal-optics/src karpal-optics/README.md   # no hits
cargo build --no-default-features -p karpal-core -p karpal-profunctor -p karpal-topos   # untouched no_std gate, must pass
```
`cargo build -p karpal-std` **will fail** (unit 3) — report the failing lines verbatim; they are unit 3's checklist.

## 9. Report (your final message)

1. Per file: what changed, in two or three lines.
2. The final public surface of `karpal-optics/src/lib.rs` (the re-export list) verbatim — unit 3 depends on it.
3. The **removal-probe table for every `'static`/`Clone` clause you kept**: clause → what the compiler said when you deleted it (E0309 + which parameter, or "compiles"). A clause you did not probe must be marked unprobed.
4. Gate outputs with numbers.
5. Anything in this plan that turned out to be wrong or impossible, with the compiler's words — do not work around a wrong instruction silently.
6. No `git add`, `git commit`, `git push`, `git stash`, `git checkout` — the orchestrator commits.
