# Optics

Profunctor optics: first-class field accessors, pattern matchers, and read/write views.

Optics let you focus on parts of a data structure -- reading, writing, and transforming nested fields or enum variants -- without breaking encapsulation. Karpal provides eight optic families, each constrained by a different profunctor class:

| Optic                   | Focus                   | Profunctor constraint | Read | Write |
|-------------------------|-------------------------|-----------------------|------|-------|
| [Iso](#iso)             | Exactly 1 (isomorphism) | Profunctor            | yes  | yes   |
| [Lens](#lens)           | Exactly 1 (field)       | Strong                | yes  | yes   |
| [Prism](#prism)         | 0 or 1 (variant)        | Choice                | yes  | yes   |
| [Traversal](#traversal) | 0 to many               | Traversing            | yes  | yes   |
| [Getter](#getter)       | Exactly 1 (read-only)   | --                    | yes  | no    |
| [Review](#review)       | Construction only       | --                    | no   | yes   |
| [Setter](#setter)       | Modify only             | --                    | no   | yes   |
| [Fold](#fold)           | 0 to many (read-only)   | --                    | yes  | no    |

Every optic answers the same question -- "where does a structure keep the part I care about?" -- and differs in how much it can do with the answer. The lattice *is* the API: every `Iso` converts into every other family (`to_lens`, `to_prism`, `to_traversal`, `to_getter`, `to_review`, `to_setter`, `to_fold`); every `Lens` into `Getter`, `Setter`, `Traversal`, `Fold`; every `Prism` into `Review`, `Setter`, `Traversal`, `Fold`; every `Traversal` into `Setter`, `Fold`; every `Getter` into `Fold`. Each edge is available both as an `impl From<Outer> for Inner` and as a named `to_*` method -- see [Composition and the lattice](#composition-and-the-lattice) and [Conversions](#conversions).

Every optic stores its callbacks as `Arc<dyn Fn … + Send + Sync>`, so every optic is `Clone + Send + Sync`, and every constructor takes `impl Fn … + Send + Sync + 'static`. A callback may therefore capture run-time data -- a configured index, a threshold, a calibration constant -- instead of being restricted to a `fn` pointer, and no constructor constrains its type parameters. Composition shares the stored callbacks (`Arc::clone`) and returns the same family, so composition never loses `transform`.

All optic types live in the `karpal-optics` crate and implement the [`Optic`](#optic) marker trait.


### Optic

Marker trait for the optic family.


#### Signature

```rust,ignore
/// Marker trait for all optics.
///
/// Exactly the eight optic types implement it: Iso, Lens, Prism, Traversal,
/// Setter, Fold, Getter and Review. It carries no methods.
pub trait Optic {}
```

`Optic` carries no methods. It exists solely to classify types as optics, which is useful for trait bounds and documentation. Exactly eight types implement it: `Iso`, `Lens`, `Prism`, `Traversal`, `Setter`, `Fold`, `Getter` and `Review`. There are no other optic types: composition returns one of these eight, never a separate "composed" type.


### Iso

An isomorphism: a lossless, reversible conversion between two representations. The weakest optic of the family -- it requires only `Profunctor`, with no `Strong` or `Choice` -- and the reason it converts into every other family.


#### Struct definition

```rust,ignore
pub struct Iso<S, T, A, B> {
    forward: Arc<dyn Fn(&S) -> A + Send + Sync>,
    backward: Arc<dyn Fn(B) -> T + Send + Sync>,
}

pub type SimpleIso<S, A> = Iso<S, S, A, A>;
```

An `Iso` witnesses that `S` and `A` carry the same information. `S` is the source, `T` the modified source, `A` the focus and `B` the replacement. Because an `Iso` may stand in for any family it converts into, `X ∘ Iso = X` and `Iso ∘ X = X` hold in the cross-family table.


#### Methods

```rust,ignore
impl<S, T, A, B> Iso<S, T, A, B> {
    pub fn new(
        forward: impl Fn(&S) -> A + Send + Sync + 'static,
        backward: impl Fn(B) -> T + Send + Sync + 'static,
    ) -> Self;
    pub fn get(&self, s: &S) -> A;
    pub fn review(&self, b: B) -> T;
    pub fn set(&self, _s: S, b: B) -> T;                    // ignores the source
    pub fn over(&self, s: S, f: impl FnOnce(A) -> B) -> T;
    pub fn then<X, Y, I>(self, inner: I) -> Iso<S, T, X, Y>
    where
        I: Into<Iso<A, B, X, Y>>,
        S: 'static, T: 'static, A: 'static, B: 'static,
        X: 'static, Y: 'static;
    pub fn transform<P: Profunctor>(&self, pab: P::P<A, B>) -> P::P<S, T>
    where
        A: 'static, B: 'static, S: 'static, T: 'static;

    // Conversions -- see the bounds table under "Conversions"
    pub fn to_lens(&self) -> Lens<S, T, A, B> where T: 'static, B: 'static;
    pub fn to_prism(&self) -> Prism<S, T, A, B> where S: 'static, A: 'static;
    pub fn to_traversal(&self) -> Traversal<S, T, A, B>
    where S: 'static, T: 'static, A: 'static, B: 'static;
    pub fn to_getter(&self) -> Getter<S, A>;
    pub fn to_review(&self) -> Review<T, B>;
    pub fn to_setter(&self) -> Setter<S, T, A, B>
    where S: 'static, T: 'static, A: 'static, B: 'static;
    pub fn to_fold(&self) -> Fold<S, A> where S: 'static, A: 'static;
}
```


#### How `transform` works (Profunctor)

`transform` needs only `Profunctor`. Given any profunctor `P` and a value `pab: P<A, B>`, it produces `P<S, T>` by a single `P::dimap`: pre-compose with the forward direction (`S -> A`) and post-compose with the backward direction (`B -> T`). No `Strong` and no `Choice` is involved -- an isomorphism does not need to decompose a product or a coproduct.


#### Laws

For a simple iso (`SimpleIso<S, A>`), with `s: S`, `a: A`:

1. `iso.review(iso.get(&s)) == s`
2. `iso.get(&iso.review(a)) == a`

A polymorphic iso (`S ≠ T`, `A ≠ B`) must be one coherent family of isomorphisms: every instantiation at `S == T`, `A == B` satisfies both equations. `set`, `over` and `transform` are defined from `get`/`review` and inherit them. The representation enforces neither equation -- `new` trusts its caller. **Scope.** Those equations are stated per simple instantiation. Coherence of the *mixed* instantiations is a further obligation: it holds for a parametric family -- callbacks that never inspect their type parameters -- and is not enforced (with `'static` type parameters a callback can read `TypeId`; the `Lens` laws say what that means). The crate neither states equations for mixed instantiations nor tests them.


#### Example

```rust
use karpal_optics::Iso;

// `String` <-> `Vec<char>`: a string *is* its sequence of characters, so this
// is a genuine isomorphism, and both of its laws are exact equalities.
let chars: Iso<String, String, Vec<char>, Vec<char>> = Iso::new(
    |s: &String| s.chars().collect::<Vec<char>>(),    // forward: String -> chars
    |v: Vec<char>| v.into_iter().collect::<String>(), // backward: chars -> String
);

assert_eq!(chars.get(&"karpal".to_string()), vec!['k', 'a', 'r', 'p', 'a', 'l']);
assert_eq!(chars.review(vec!['i', 's', 'o']), "iso");

// `set` ignores the source: the focus determines the result completely.
assert_eq!(chars.set("anything".to_string(), vec!['n', 'e', 'w']), "new");

// `over` modifies the focus in the other representation.
assert_eq!(chars.over("ab".to_string(), |mut v| { v.push('c'); v }), "abc");

// An iso converts into every other family. As a lens it is a lens whose setter
// ignores the source; as a prism it is a prism that always matches.
let lens = chars.to_lens();
assert_eq!(lens.get(&"karpal".to_string()), vec!['k', 'a', 'r', 'p', 'a', 'l']);
let prism = chars.to_prism();
assert_eq!(prism.preview(&"karpal".to_string()), Some(vec!['k', 'a', 'r', 'p', 'a', 'l']));
```

**Not every reversible-looking conversion is an isomorphism.** Temperature conversion is the standard trap — it is total, it is invertible on paper, and its round trip still fails on everyday values, so it is not an `Iso` (an `Iso`'s laws are equalities, not tolerances):

```rust
// Celsius <-> Fahrenheit on `f64` is often written as an `Iso`. It is not one:
// rounding breaks the round trip, so `review(get(&s)) == s` fails.
let celsius = 1.0f64;
let fahrenheit = celsius * 9.0 / 5.0 + 32.0;
let back = (fahrenheit - 32.0) * 5.0 / 9.0;
assert_eq!(back, 0.9999999999999984);
assert_ne!(back, celsius);
```


### Lens

A concrete get/set lens: a getter paired with a setter, focusing on one field of a product. `transform` is its profunctor representation -- `P<A, B> → P<S, T>` for any [`Strong`](profunctor-family.md) profunctor `P`, the encoding that composes with the [`karpal-profunctor`](profunctor-family.md) hierarchy. It is not a van Laarhoven encoding: the lens stores a getter and a setter, and `transform` *derives* the profunctor action from them.


#### Struct definition

```rust,ignore
pub struct Lens<S, T, A, B> {
    getter: Arc<dyn Fn(&S) -> A + Send + Sync>,
    setter: Arc<dyn Fn(S, B) -> T + Send + Sync>,
}

pub type SimpleLens<S, A> = Lens<S, S, A, A>;
```

The four type parameters support **polymorphic update**: you can replace a field of type `A` with a value of type `B`, changing the source from `S` to `T`. In practice most lenses are *simple* (monomorphic), where `S == T` and `A == B`; `SimpleLens` covers that case. A lens may capture run-time data: *which field it focuses on* can be decided at run time -- `Lens::new(move |p: &Pair| if first { p.a } else { p.b }, move |mut p: Pair, x| { if first { p.a = x } else { p.b = x }; p })` is a lawful lens for every `first`, which a `fn`-pointer representation cannot express. The laws still demand total callbacks: a getter that indexes a `Vec` out of range (`v[i]`) is not a lens on `Vec<T>`.


#### Methods

```rust,ignore
impl<S, T, A, B> Lens<S, T, A, B> {
    pub fn new(
        getter: impl Fn(&S) -> A + Send + Sync + 'static,
        setter: impl Fn(S, B) -> T + Send + Sync + 'static,
    ) -> Self;
    pub fn get(&self, s: &S) -> A;
    pub fn set(&self, s: S, b: B) -> T;
    pub fn over(&self, s: S, f: impl FnOnce(A) -> B) -> T;  // set(s, f(get(&s)))
    pub fn then<X, Y, I>(self, inner: I) -> Lens<S, T, X, Y>
    where
        I: Into<Lens<A, B, X, Y>>,
        S: 'static, T: 'static, A: 'static, B: 'static,
        X: 'static, Y: 'static;
    pub fn transform<P: Strong>(&self, pab: P::P<A, B>) -> P::P<S, T>
    where
        A: 'static, B: 'static, S: 'static, T: 'static;

    // Conversions -- see the bounds table under "Conversions"
    pub fn to_getter(&self) -> Getter<S, A>;
    pub fn to_setter(&self) -> Setter<S, T, A, B>
    where S: 'static, T: 'static, A: 'static, B: 'static;
    pub fn to_traversal(&self) -> Traversal<S, T, A, B>
    where S: 'static, T: 'static, A: 'static, B: 'static;
    pub fn to_fold(&self) -> Fold<S, A> where S: 'static, A: 'static;
}
```

`then` accepts anything that converts into a `Lens<A, B, X, Y>` -- a `Lens`, or an [`Iso`](#iso) (a lens whose setter ignores the source) -- and returns a `Lens`, so a composite still supports `transform`.


#### How `transform` works (Strong)

`transform` connects a concrete lens to the profunctor hierarchy through the [`Strong`](profunctor-family.md) trait. Given any `Strong` profunctor `P` and a value `pab: P<A, B>`, it produces `P<S, T>` by:

1.  `P::first(pab)` lifts to `P<(A, S), (B, S)>`
2.  `P::dimap` pre-composes with `|s| (get(s), s)` and post-composes with `|(b, s)| set(s, b)`

Both halves of the lens are used exactly once, which is what makes the result a lawful `P<S, T>` for a lawful lens. The bounds are `A: 'static, B: 'static, S: 'static, T: 'static`: the two closures are stored behind `Arc<dyn Fn … + 'static>`.


#### Laws

For a simple lens (`SimpleLens<S, A>`), with `s: S`, `a, b: A`:

1. GetPut: `lens.set(s.clone(), lens.get(&s)) == s`
2. PutGet: `lens.get(&lens.set(s, a)) == a`
3. PutPut: `lens.set(lens.set(s, a), b) == lens.set(s, b)`

`over(s, f)` is `set(s, f(get(&s)))` by definition. A polymorphic lens must restrict to a simple lens satisfying the three laws. None of the three is enforced. **Scope.** The equations are stated per simple instantiation, and they do not by themselves fix the *mixed* instantiations of a polymorphic family. A parametric family -- callbacks that never inspect their type parameters -- has nothing its mixed instantiations could disagree about, so for one of those the simple laws are the whole obligation. The representation does not enforce parametricity: with `'static` type parameters a callback can read `TypeId` and change behaviour per instantiation. The crate's tests include such a lens -- lawful at every diagonal, a write through `u8 → u16 → u8` reaching `(7, 2)` where the direct `u8 → u8` write reaches `(7, 0)`. Coherence of mixed instantiations is therefore an obligation on the constructor's caller; the crate neither states equations for them nor tests them.


#### Example

```rust
use karpal_optics::{Lens, SimpleLens};
use karpal_profunctor::FnP;

#[derive(Debug, Clone, PartialEq)]
struct Person {
    name: String,
    age: u32,
}

let age_lens: SimpleLens<Person, u32> = Lens::new(
    |p: &Person| p.age,
    |p, age| Person { age, ..p },
);

let alice = Person { name: "Alice".into(), age: 30 };

assert_eq!(age_lens.get(&alice), 30);
assert_eq!(age_lens.set(alice.clone(), 31).age, 31);
assert_eq!(age_lens.over(alice.clone(), |a| a + 1).age, 31);

// `transform` lifts an `A -> B` function into a reusable `S -> T` one.
let increment: Box<dyn Fn(u32) -> u32> = Box::new(|age| age + 1);
let birthday = age_lens.transform::<FnP>(increment);
assert_eq!(birthday(alice).age, 31);
```


### Prism

A pattern matcher for focusing on one variant of a sum type. Where a `Lens` uses `Strong` to decompose products, a `Prism` uses [`Choice`](profunctor-family.md) to decompose coproducts: the matcher returns `Ok(a)` on a match and `Err(t)` on a non-match, allowing the original value to pass through unchanged.


#### Struct definition

```rust,ignore
pub struct Prism<S, T, A, B> {
    /// Attempt to match. `Ok(a)` = matched, `Err(t)` = didn't match
    /// (the residual; must be `s` itself -- see Laws).
    match_: Arc<dyn Fn(S) -> Result<A, T> + Send + Sync>,
    /// Construct a `T` from the replacement value.
    build: Arc<dyn Fn(B) -> T + Send + Sync>,
}

pub type SimplePrism<S, A> = Prism<S, S, A, A>;
```

The matcher **consumes** `S`, which is what lets a non-match return `T` without cloning. Reads therefore need `S: Clone`: `preview` (and anything built on it, such as `to_traversal` and `to_fold`) clones the source to feed the matcher.


#### Methods

```rust,ignore
impl<S, T, A, B> Prism<S, T, A, B> {
    pub fn new(
        match_: impl Fn(S) -> Result<A, T> + Send + Sync + 'static,
        build: impl Fn(B) -> T + Send + Sync + 'static,
    ) -> Self;
    pub fn preview(&self, s: &S) -> Option<A> where S: Clone;
    pub fn review(&self, b: B) -> T;
    pub fn set(&self, s: S, b: B) -> T;                     // pass through on a miss
    pub fn over(&self, s: S, f: impl FnOnce(A) -> B) -> T;  // pass through on a miss
    pub fn then<X, Y, I>(self, inner: I) -> Prism<S, T, X, Y>
    where
        I: Into<Prism<A, B, X, Y>>,
        S: 'static, T: 'static, A: 'static, B: 'static,
        X: 'static, Y: 'static;
    pub fn transform<P: Choice>(&self, pab: P::P<A, B>) -> P::P<S, T>
    where
        A: 'static, B: 'static, T: 'static, S: 'static;

    // Conversions -- see the bounds table under "Conversions"
    pub fn to_review(&self) -> Review<T, B>;
    pub fn to_setter(&self) -> Setter<S, T, A, B>
    where S: 'static, T: 'static, A: 'static, B: 'static;
    pub fn to_traversal(&self) -> Traversal<S, T, A, B>
    where S: Clone + 'static, T: 'static, A: 'static, B: 'static;
    pub fn to_fold(&self) -> Fold<S, A>
    where S: Clone + 'static, T: 'static, A: 'static;
}
```


#### How `transform` works (Choice)

`transform` connects a concrete prism to the profunctor hierarchy through the [`Choice`](profunctor-family.md) trait. Given any `Choice` profunctor `P` and a value `pab: P<A, B>`, it produces `P<S, T>` by:

1.  `P::right(pab)` lifts to `P<Result<T, A>, Result<T, B>>`
2.  `P::dimap` pre-composes with the matcher (swapping the `Ok`/`Err` arms) and post-composes with the builder (reassembling)

The arm-swapping (`Ok` to `Err`, `Err` to `Ok` in the pre-composition) is necessary because `Choice::right` acts on the `Err` branch of `Result`.


#### Laws

Let `m` be the constructor's matcher and `build` its builder. For a simple prism (`SimplePrism<S, A>`), with `s: S`, `a: A`:

1. ReviewPreview: `prism.preview(&prism.review(a)) == Some(a)` (`m(build(a)) == Ok(a)`)
2. PreviewReview: `prism.preview(&s) == Some(a) ⟹ prism.review(a) == s`
3. Failure preservation: the matcher's residual is the source itself -- for a simple prism, `m(s) == Err(t) ⟹ t == s`. For a polymorphic prism (`S ≠ T`) the residual cannot literally be `s`; the obligation is that the matcher carries the source through *unchanged* -- and it has to be checked at each instantiation. A uniform, parametric definition can satisfy the law at one type and fail it at another: `|mut s: Vec<A>| if s.len() == 1 { Ok(s.pop().unwrap()) } else { Err(Vec::new()) }` preserves failure for `A = Infallible` (the only source is `[]`, whose residual is `[]`) and violates it for `A = bool` (`[false, false]` is replaced by `[]`). Uniformity is not a proof.

Law 3 is what makes `set` and `over` pass an unmatched source through *unchanged*: they return the `Err` residual, and only law 3 says that residual is `s`. A matcher such as `|s: Option<i32>| s.ok_or(Some(99))` satisfies laws 1-2 and violates law 3 -- `over(None, |x| x)` would return `Some(99)`. None of the three is enforced. The laws are stated per simple instantiation, and each instantiation owes its own check -- law 3 above is not decided by uniformity. Coherence of the mixed instantiations of a polymorphic prism is a further obligation and is not enforced (see the `Lens` laws).


#### Example

```rust
use karpal_optics::{Prism, SimplePrism};

#[derive(Debug, Clone, PartialEq)]
enum Shape {
    Circle(f64),
    Rectangle(f64, f64),
}

// The matcher returns the source itself as the residual on a miss (law 3).
let circle: SimplePrism<Shape, f64> = Prism::new(
    |s| match s {
        Shape::Circle(r) => Ok(r),
        other => Err(other),
    },
    Shape::Circle,
);

// preview -- extract if the variant matches
assert_eq!(circle.preview(&Shape::Circle(5.0)), Some(5.0));
assert_eq!(circle.preview(&Shape::Rectangle(3.0, 4.0)), None);

// review -- construct the variant
assert_eq!(circle.review(10.0), Shape::Circle(10.0));

// set / over -- replace or modify the focus if it matched, pass through if not
assert_eq!(circle.set(Shape::Circle(5.0), 10.0), Shape::Circle(10.0));
assert_eq!(
    circle.set(Shape::Rectangle(3.0, 4.0), 10.0),
    Shape::Rectangle(3.0, 4.0),
);
assert_eq!(
    circle.over(Shape::Circle(5.0), |r| r * 2.0),
    Shape::Circle(10.0),
);
```


### Traversal

A multi-focus optic that reads and modifies zero or more foci. A `Prism` is a 0-or-1 traversal and a `Lens` a 1-element traversal, so both convert into one.


#### Struct definition

```rust,ignore
pub struct Traversal<S, T, A, B> {
    get_all: Arc<dyn Fn(&S) -> Vec<A> + Send + Sync>,
    modify_all: Arc<dyn Fn(S, &dyn Fn(A) -> B) -> T + Send + Sync>,
}

pub type SimpleTraversal<S, A> = Traversal<S, S, A, A>;
```

The two callbacks are independent: the type stores them and **cannot** check that they agree (law 3 below is a precondition on `new`'s caller). `Traversing::wander` states the same precondition at the profunctor level.


#### Methods

```rust,ignore
impl<S, T, A, B> Traversal<S, T, A, B> {
    pub fn new(
        get_all: impl Fn(&S) -> Vec<A> + Send + Sync + 'static,
        modify_all: impl Fn(S, &dyn Fn(A) -> B) -> T + Send + Sync + 'static,
    ) -> Self;
    pub fn get_all(&self, s: &S) -> Vec<A>;
    pub fn over(&self, s: S, f: impl Fn(A) -> B) -> T;
    pub fn set(&self, s: S, b: B) -> T where B: Clone;
    pub fn then<X, Y, I>(self, inner: I) -> Traversal<S, T, X, Y>
    where
        I: Into<Traversal<A, B, X, Y>>,
        S: 'static, T: 'static, A: 'static, B: 'static,
        X: 'static, Y: 'static;
    pub fn transform<P: Traversing>(&self, pab: P::P<A, B>) -> P::P<S, T>
    where
        S: 'static, T: 'static, A: 'static, B: 'static;

    // Conversions -- see the bounds table under "Conversions"
    pub fn to_setter(&self) -> Setter<S, T, A, B>;
    pub fn to_fold(&self) -> Fold<S, A>;
}
```

`then` accepts anything that converts into a `Traversal<A, B, X, Y>` -- a `Traversal`, a [`Lens`](#lens) or a [`Prism`](#prism) (each a 0-or-1 traversal).


#### How `transform` works (Traversing)

`transform` connects a traversal to the profunctor hierarchy through [`Traversing`](profunctor-family.md), which is `Strong + Choice`. It calls `P::wander(get_all, modify_all, pab)` -- each profunctor instance decides how to interpret the traversal:

- `FnP` uses `modify_all` to apply the function to every focus
- `ForgetF<R: Monoid>` uses `get_all` to extract every focus, maps each through the profunctor, and combines the results with `Monoid`

Both callbacks are needed because Rust has no rank-2 types here; that is why coherence between them is a precondition rather than something the type can enforce.


#### Laws

Assume pure, total callbacks and observational equality. For a simple traversal (`SimpleTraversal<S, A>`), with `s: S` and `f, g: A -> A`:

1. Identity: `trav.over(s, |x| x) == s`
2. Composition: `trav.over(trav.over(s, f), g) == trav.over(s, |x| g(f(x)))`
3. Coherence — two equations tie `modify_all` to `get_all`, for every `k, k': A -> A`:

   **(a) update coherence:** `get_all(&trav.over(s, k)) == get_all(&s).into_iter().map(k).collect::<Vec<_>>()` — `over` updates every enumerated focus and enumerates nothing else.

   **(b) locality:** for a fixed `s`, `over(s, k)` depends on `k` only through `k`'s values at those foci: if `k` and `k'` agree on every focus, `over(s, k) == over(s, k')`.

Neither implies the other. A `modify_all` that calls `k` on every focus and returns `s` unchanged satisfies (b) — it does not depend on `k` at all — and fails (a): its `set` is a no-op. A traversal can also *update* unenumerated data: one on `(a, [x, y])` focusing `a` alone, whose `over` maps `k` over the table too, satisfies 1, 2 and (a) and fails (b). (A residual merely *set* from `k` at a non-focus value does not isolate (b): the second pass of law 2 sees the residual the first pass changed.) Which values `k` is *called* on is not a law: under pure callbacks a lawful traversal may call `k` anywhere, and a degenerate one may call it on exactly the foci.

4. **Shape** -- a precondition, **not** a consequence of 1-3. A lawful traversal is a stable shape: `s` factors as a residual and an ordered list of foci (`Σₙ Xₙ × Aⁿ`), and `over(s, k)` rebuilds from the *same* residual with each focus replaced by its own image under `k` -- the foci are **independent slots**. Laws 1-3 do not imply this: the diagonal `get_all = |s| vec![s, s]`, `modify_all = |s, k| k(s)` satisfies all of them and cannot set two foci to different values. Like law 3 it is a precondition on `new`'s caller -- the type stores two independent closures and cannot enforce it (`Traversing::wander` states the same precondition). The crate's harness probes it with a stateful `k`.

Laws 1-2 constrain `modify_all` alone: a pair with an arbitrary `get_all` satisfies them, and so does a `modify_all` that ignores `k`.

**Scope.** The laws are stated per simple instantiation. Coherence of the mixed instantiations of a polymorphic traversal is a further obligation -- it holds for a parametric family (callbacks that never inspect their type parameters) and is not enforced; see the `Lens` laws.


#### Example

```rust
use karpal_optics::{SimpleTraversal, Traversal};
use karpal_profunctor::{FnP, ForgetF};

// Traverse all elements of a Vec
let each: SimpleTraversal<Vec<i32>, i32> = Traversal::new(
    |v: &Vec<i32>| v.clone(),
    |v: Vec<i32>, f: &dyn Fn(i32) -> i32| v.into_iter().map(f).collect(),
);

assert_eq!(each.get_all(&vec![1, 2, 3]), vec![1, 2, 3]);
assert_eq!(each.over(vec![1, 2, 3], |x| x * 10), vec![10, 20, 30]);
assert_eq!(each.set(vec![1, 2, 3], 0), vec![0, 0, 0]);

// FnP interprets the traversal as an update: apply the function to every focus.
let double: Box<dyn Fn(i32) -> i32> = Box::new(|x| x * 2);
assert_eq!(each.transform::<FnP>(double)(vec![1, 2, 3]), vec![2, 4, 6]);

// ForgetF interprets the same traversal as a read: summaries, no update.
let to_str: Box<dyn Fn(i32) -> String> = Box::new(|x| x.to_string());
assert_eq!(each.transform::<ForgetF<String>>(to_str)(vec![1, 2, 3]), "123");
```


### Setter

A modify-only optic: it can apply a function to its foci but cannot read them out or construct a value from scratch. A setter may have zero, one, or many foci.


#### Struct definition

```rust,ignore
pub struct Setter<S, T, A, B> {
    modify: Arc<dyn Fn(S, &dyn Fn(A) -> B) -> T + Send + Sync>,
}

pub type SimpleSetter<S, A> = Setter<S, S, A, A>;
```


#### Methods

```rust,ignore
impl<S, T, A, B> Setter<S, T, A, B> {
    pub fn new(
        modify: impl Fn(S, &dyn Fn(A) -> B) -> T + Send + Sync + 'static,
    ) -> Self;
    pub fn over(&self, s: S, f: impl Fn(A) -> B) -> T;
    pub fn set(&self, s: S, b: B) -> T where B: Clone;
    pub fn then<X, Y, I>(self, inner: I) -> Setter<S, T, X, Y>
    where
        I: Into<Setter<A, B, X, Y>>,
        S: 'static, T: 'static, A: 'static, B: 'static,
        X: 'static, Y: 'static;
}
```

A `Setter` has no `transform`: it stores one callback and is not a profunctor-encoded optic. Every family that can modify converts into one (`Iso::to_setter`, `Lens::to_setter`, `Prism::to_setter`, `Traversal::to_setter`), and `then` accepts anything that converts into a `Setter<A, B, X, Y>`, so `Setter ∘ Lens` or `Setter ∘ Prism` works by conversion of the inner optic.


#### Laws

`over` is an action of the monoid `(A -> A, composition, identity)` on `S`. For a simple setter (`SimpleSetter<S, A>`), with `s: S` and `f, g: A -> A`:

1. Identity: `setter.over(s, |x| x) == s`
2. Composition: `setter.over(setter.over(s, f), g) == setter.over(s, |x| g(f(x)))`

Identity alone does not suffice -- `|s, f| s + 2 * (f(s) - s)` satisfies it and fails law 2. A setter is *modify-only* and may have zero, one, or many foci; `Review` is the construction-only optic. Neither law is enforced. The laws are stated per simple instantiation; coherence of the mixed instantiations of a polymorphic setter is a further obligation (see the `Lens` laws).


#### Example

```rust
use karpal_optics::{Lens, SimpleLens};

#[derive(Debug, Clone, PartialEq)]
struct Counter {
    value: i32,
}

let value: SimpleLens<Counter, i32> = Lens::new(
    |c: &Counter| c.value,
    |c, value| Counter { value, ..c },
);

// A lens converts into a setter...
let setter = value.to_setter();
assert_eq!(setter.over(Counter { value: 1 }, |v| v + 41).value, 42);
assert_eq!(setter.set(Counter { value: 1 }, 7).value, 7);

// ...and `then` stays in the family: a setter of setters is a setter.
let first: SimpleLens<(Counter, Counter), Counter> = Lens::new(
    |p: &(Counter, Counter)| p.0.clone(),
    |p, c| (c, p.1),
);
let both = first.to_setter().then(value.to_setter());
assert_eq!(
    both.over((Counter { value: 1 }, Counter { value: 2 }), |v| v * 10),
    (Counter { value: 10 }, Counter { value: 2 }),
);
```


### Fold

A read-only multi-focus optic: like a `Traversal` without the ability to modify, with the aggregation methods that read-only access makes possible.


#### Struct definition

```rust,ignore
pub struct Fold<S, A> {
    fold_fn: Arc<dyn Fn(&S) -> Vec<A> + Send + Sync>,
}
```


#### Methods

```rust,ignore
impl<S, A> Fold<S, A> {
    pub fn new(fold_fn: impl Fn(&S) -> Vec<A> + Send + Sync + 'static) -> Self;
    pub fn get_all(&self, s: &S) -> Vec<A>;
    pub fn fold_map<R: Monoid>(&self, s: &S, f: impl Fn(A) -> R) -> R;
    pub fn any(&self, s: &S, f: impl Fn(&A) -> bool) -> bool;
    pub fn all(&self, s: &S, f: impl Fn(&A) -> bool) -> bool;
    pub fn find(&self, s: &S, f: impl Fn(&A) -> bool) -> Option<A>;
    pub fn length(&self, s: &S) -> usize;
    pub fn then<B, I>(self, inner: I) -> Fold<S, B>
    where
        I: Into<Fold<A, B>>,
        S: 'static, A: 'static, B: 'static;
}
```

`fold_map` maps each focus to a `Monoid` value and combines them; `any`, `all`, `find` and `length` are convenience wrappers over the same enumeration. Folds are obtained from `Lens::to_fold`, `Prism::to_fold`, `Traversal::to_fold`, `Getter::to_fold` and `Iso::to_fold`, and `then` accepts anything that converts into a `Fold<A, B>`.


#### Laws

`get_all` is a pure, total, ordered, finite enumeration, and `fold_map` folds exactly that enumeration, from the left. Two facts say so, for every lawful `Monoid` `R`:

1. **Enumeration**: `fold_map(&s, |a| vec![a]) == get_all(&s)`, in the `Vec<A>` monoid. `Vec<A>` is the free monoid on the foci and its concatenation is not commutative, so this one equation pins which foci are folded and in which order.
2. **Homomorphism**: `fold_map` respects every monoid homomorphism `h: R → Q` (a function with `h(R::empty()) == Q::empty()` and `h(x.combine(y)) == h(x).combine(h(y))`): `h(fold_map(&s, f)) == fold_map(&s, |a| h(f(a)))`.

Together they fix `fold_map` on every `f`: "fold `f` over a list" is a monoid homomorphism `Vec<A> → R`, so apply 2 to it and then 1 — `fold_map(&s, f)` is the left fold of `f` over `get_all(&s)`.

If `R` is *commutative*, the fold also splits pointwise:

`fold_map(&s, |a| f(a).combine(g(a))) == fold_map(&s, f).combine(fold_map(&s, g))`.

Without commutativity that equation is false: for `String` with foci `[1, 2]`, `f(a) = "<a>"` and `g(a) = "[a]"`, the left side is `"<1>[1]<2>[2]"` and the right side is `"<1><2>[1][2]"`. `any`, `all`, `find` and `length` are derived from `get_all`.


#### Example

```rust
use karpal_optics::Fold;

let fold = Fold::new(|v: &Vec<i32>| v.clone());
assert_eq!(fold.get_all(&vec![1, 2, 3]), vec![1, 2, 3]);

// fold_map: i32's Monoid is additive
let sum: i32 = fold.fold_map(&vec![1, 2, 3], |x| x);
assert_eq!(sum, 6);

// fold_map: String's Monoid is concatenation
let s: String = fold.fold_map(&vec![1, 2, 3], |x| x.to_string());
assert_eq!(s, "123");

// Derived queries
assert!(fold.any(&vec![1, 2, 3], |x| *x > 2));
assert!(fold.all(&vec![1, 2, 3], |x| *x > 0));
assert_eq!(fold.find(&vec![1, 2, 3], |x| *x > 1), Some(2));
assert_eq!(fold.length(&vec![1, 2, 3]), 3);

// `then` composes folds: a fold of vectors, flattened, is a fold.
let nested = Fold::new(|v: &Vec<Vec<i32>>| v.clone());
let flat = nested.then(fold);
assert_eq!(flat.get_all(&vec![vec![1, 2], vec![3]]), vec![1, 2, 3]);
```


### Getter

A read-only optic that extracts exactly one focus from a source -- the getter half of a lens, without any modification capability. It has no `transform`.


#### Struct definition

```rust,ignore
pub struct Getter<S, A> {
    get: Arc<dyn Fn(&S) -> A + Send + Sync>,
}
```


#### Methods

```rust,ignore
impl<S, A> Getter<S, A> {
    pub fn new(get: impl Fn(&S) -> A + Send + Sync + 'static) -> Self;
    pub fn get(&self, s: &S) -> A;
    pub fn then<B, I>(self, inner: I) -> Getter<S, B>
    where
        I: Into<Getter<A, B>>,
        S: 'static, A: 'static, B: 'static;
    pub fn to_fold(&self) -> Fold<S, A> where S: 'static, A: 'static;
}
```


#### Laws

None beyond being a pure, total function. `then` is ordinary function composition, with its identity and associativity. (A `Getter` is read-only and has exactly one focus; a `Review` is write-only construction.)


#### Example

```rust
use karpal_optics::{Getter, Lens, SimpleLens};

#[derive(Debug, Clone, PartialEq)]
struct Config {
    host: String,
    port: u16,
}

let host: SimpleLens<Config, String> = Lens::new(
    |c: &Config| c.host.clone(),
    |c, host| Config { host, ..c },
);

// A getter reads without being able to write.
let getter = host.to_getter();
let cfg = Config { host: "localhost".into(), port: 8080 };
assert_eq!(getter.get(&cfg), "localhost");

// Getters compose with getters: a getter of getters is a getter.
let len: Getter<String, usize> = Getter::new(|s: &String| s.len());
assert_eq!(host.to_getter().then(len).get(&cfg), 9);
```


### Review

A write-only optic that constructs a target from a value -- the construction half of a prism or an iso, without any matching capability. It has no `transform`.


#### Struct definition

```rust,ignore
pub struct Review<T, B> {
    build: Arc<dyn Fn(B) -> T + Send + Sync>,
}
```


#### Methods

```rust,ignore
impl<T, B> Review<T, B> {
    pub fn new(build: impl Fn(B) -> T + Send + Sync + 'static) -> Self;
    pub fn review(&self, b: B) -> T;
    pub fn then<C, I>(self, inner: I) -> Review<T, C>
    where
        I: Into<Review<B, C>>,
        T: 'static, B: 'static, C: 'static;
}
```


#### Laws

None beyond being a pure, total function. `then` is ordinary function composition, with its identity and associativity. (A `Getter` is read-only and has exactly one focus; a `Review` is write-only construction.)


#### Example

```rust
use karpal_optics::{Prism, Review, SimplePrism};

#[derive(Debug, Clone, PartialEq)]
enum Event {
    Click(i32),
    Scroll(i32, i32),
}

let click: SimplePrism<Event, i32> = Prism::new(
    |e| match e {
        Event::Click(x) => Ok(x),
        other => Err(other),
    },
    Event::Click,
);

// A prism converts into a review: construction, no matching.
let review: Review<Event, i32> = click.to_review();
assert_eq!(review.review(3), Event::Click(3));

// Reviews compose with reviews: the inner build runs first. The builder must be
// total -- `char as i32` is the code point, defined for every `char`.
let code: Review<i32, char> = Review::new(|c: char| c as i32);
assert_eq!(click.to_review().then(code).review('A'), Event::Click(65));
```


## Composition and the lattice

`then` is the composition operator, and it is **closed in the family**: on every family it returns that same family, and it accepts anything that converts into it (`impl Into<Family>`). A `Lens::then` returns a `Lens`, a `Prism::then` a `Prism`, a `Traversal::then` a `Traversal`, and so on -- so a composite never loses `transform`, and there is no separate "composed" type to learn. `Lens::then` takes `impl Into<Lens<A, B, X, Y>>`; because `Iso` converts into every family, `lens.then(iso)` is a `Lens`. Composition is associative: `(a.then(b)).then(c)` and `a.then(b.then(c))` agree observationally whenever the components satisfy their laws.

Composition **across** families does not have a single answer, because the exact join of two families is often a family this crate does not name. The doctrine is:

**Weaken the outer optic to the result family, then compose same-family.**

This is exact wherever the join has a name:

- `Lens ∘ Getter = Getter` -- `lens.to_getter().then(getter)`
- `Lens ∘ Fold = Fold`, `Lens ∘ Setter = Setter` -- likewise through `to_fold` / `to_setter`
- `Prism ∘ Review = Review` -- `prism.to_review().then(review)`
- `Traversal ∘ Getter = Fold` -- `trav.to_fold().then(getter.to_fold())`
- `Iso ∘ X = X` and `X ∘ Iso = X` -- an `Iso` converts into every family

For `Lens ∘ Prism` and `Prism ∘ Lens` the exact join is an **affine traversal** -- at most one focus, `Strong + Choice` -- and for `Prism ∘ Getter` and `Getter ∘ Prism` it is an **affine fold** -- at most one focus, read-only. Both are families this crate does not name. Those compose through `Traversal` and `Fold` respectively, and that is a *deliberate weakening*, not a claim of exactness: `lens.to_traversal().then(prism)`, `prism.to_fold().then(getter.to_fold())`. `Traversal` is not "the join" of `Lens` and `Prism`, and `Fold` is not the join of `Prism` and `Getter`; they are the families we have that can express the composites, at the cost of the "at most one focus" information.

Rows are the outer optic and columns the inner one. `A` marks an affine traversal and `Q` an affine fold (both unnamed here); `—` marks no meaningful composite.

```text
          | Iso       | Lens      | Prism     | Traversal | Getter | Review | Setter | Fold
----------+-----------+-----------+-----------+-----------+--------+--------+--------+-----
Iso       | Iso       | Lens      | Prism     | Traversal | Getter | Review | Setter | Fold
Lens      | Lens      | Lens      | A→Trav    | Traversal | Getter | —      | Setter | Fold
Prism     | Prism     | A→Trav    | Prism     | Traversal | Q→Fold | Review | Setter | Fold
Traversal | Traversal | Traversal | Traversal | Traversal | Fold   | —      | Setter | Fold
Getter    | Getter    | Getter    | Q→Fold    | Fold      | Getter | —      | —      | Fold
Review    | Review    | —         | Review    | —         | —      | Review | —      | —
Setter    | Setter    | Setter    | Setter    | Setter    | —      | —      | Setter | —
Fold      | Fold      | Fold      | Fold      | Fold      | Fold   | —      | —      | Fold
```

Two composed examples. First, `Lens ∘ Lens`, closed in the family:

```rust
use karpal_optics::{Lens, SimpleLens};

#[derive(Debug, Clone, PartialEq)]
struct Address {
    street: String,
    city: String,
}

#[derive(Debug, Clone, PartialEq)]
struct Customer {
    name: String,
    address: Address,
}

#[derive(Debug, Clone, PartialEq)]
struct Order {
    id: u32,
    customer: Customer,
}

let customer: SimpleLens<Order, Customer> = Lens::new(
    |o: &Order| o.customer.clone(),
    |o, customer| Order { customer, ..o },
);
let address: SimpleLens<Customer, Address> = Lens::new(
    |c: &Customer| c.address.clone(),
    |c, address| Customer { address, ..c },
);
let city: SimpleLens<Address, String> = Lens::new(
    |a: &Address| a.city.clone(),
    |a, city| Address { city, ..a },
);

// The composite is a `Lens`, so the annotation is the plain alias.
let order_city: SimpleLens<Order, String> = customer.then(address).then(city);

let order = Order {
    id: 1,
    customer: Customer {
        name: "Alice".into(),
        address: Address {
            street: "1 Main St".into(),
            city: "Springfield".into(),
        },
    },
};

assert_eq!(order_city.get(&order), "Springfield");
assert_eq!(
    order_city.set(order.clone(), "Shelbyville".into()).customer.address.city,
    "Shelbyville",
);
assert_eq!(
    order_city.over(order, |c| c.to_uppercase()).customer.address.city,
    "SPRINGFIELD",
);
```

Then `Lens ∘ Prism`, which weakens through `Traversal` -- with both a match and a non-match:

```rust
use karpal_optics::{Lens, Prism, SimpleLens, SimplePrism};

#[derive(Debug, Clone, PartialEq)]
struct Frame {
    body: Body,
}

#[derive(Debug, Clone, PartialEq)]
enum Body {
    Text(String),
    Bytes(Vec<u8>),
}

let body: SimpleLens<Frame, Body> = Lens::new(
    |f: &Frame| f.body.clone(),
    |f, body| Frame { body },
);

let text: SimplePrism<Body, String> = Prism::new(
    |b| match b {
        Body::Text(s) => Ok(s),
        other => Err(other),
    },
    Body::Text,
);

// `Lens ∘ Prism` is an affine traversal, which this crate does not name: weaken
// the outer optic to `Traversal` and compose there.
let body_text = body.to_traversal().then(text);

let matched = Frame { body: Body::Text("hello".into()) };
let unmatched = Frame { body: Body::Bytes(vec![1, 2, 3]) };

// Match: one focus out, one focus updated.
assert_eq!(body_text.get_all(&matched), vec!["hello".to_string()]);
assert_eq!(
    body_text.over(matched, |s| s.to_uppercase()).body,
    Body::Text("HELLO".into()),
);

// Non-match: no focus, and the source passes through unchanged (law 3).
assert_eq!(body_text.get_all(&unmatched), Vec::<String>::new());
assert_eq!(body_text.over(unmatched.clone(), |s| s.to_uppercase()), unmatched);
```


## Conversions

Optics form a lattice, and every edge of it is available twice: as `impl From<Outer> for Inner` (so `Inner::from(outer)` and `.into()` work) and as a named `to_*` method on the outer type. The two agree in result -- a `to_*` method either delegates to the `From` edge or shares the same stored callback directly -- so the bounds below cover both.

| From        | To          | Bound on the edge                                              | Method         |
|-------------|-------------|----------------------------------------------------------------|----------------|
| `Iso`       | `Lens`      | `T: 'static, B: 'static`                                       | `to_lens`      |
| `Iso`       | `Prism`     | `S: 'static, A: 'static`                                       | `to_prism`     |
| `Iso`       | `Traversal` | `S: 'static, T: 'static, A: 'static, B: 'static`               | `to_traversal` |
| `Iso`       | `Getter`    | none                                                          | `to_getter`    |
| `Iso`       | `Review`    | none                                                          | `to_review`    |
| `Iso`       | `Setter`    | `S: 'static, T: 'static, A: 'static, B: 'static`               | `to_setter`    |
| `Iso`       | `Fold`      | `S: 'static, A: 'static`                                       | `to_fold`      |
| `Lens`      | `Getter`    | none                                                          | `to_getter`    |
| `Lens`      | `Setter`    | `S: 'static, T: 'static, A: 'static, B: 'static`               | `to_setter`    |
| `Lens`      | `Traversal` | `S: 'static, T: 'static, A: 'static, B: 'static`               | `to_traversal` |
| `Lens`      | `Fold`      | `S: 'static, A: 'static`                                       | `to_fold`      |
| `Prism`     | `Review`    | none                                                          | `to_review`    |
| `Prism`     | `Setter`    | `S: 'static, T: 'static, A: 'static, B: 'static`               | `to_setter`    |
| `Prism`     | `Traversal` | `S: Clone + 'static, T: 'static, A: 'static, B: 'static`       | `to_traversal` |
| `Prism`     | `Fold`      | `S: Clone + 'static, T: 'static, A: 'static`                   | `to_fold`      |
| `Traversal` | `Setter`    | none                                                          | `to_setter`    |
| `Traversal` | `Fold`      | none                                                          | `to_fold`      |
| `Getter`    | `Fold`      | `S: 'static, A: 'static`                                       | `to_fold`      |

The rule behind the bounds is mechanical. Constructors place **no** bounds on the type parameters (`new` takes `impl Fn … + Send + Sync + 'static` and the closure's own signature does the rest). A conversion needs `'static` exactly when it builds a **new** closure whose signature mentions those types -- for instance `Lens -> Setter` builds a modifier from the getter and the setter, so all four types must be `'static`. When a conversion only *shares* an already-stored callback, no bound is needed at all: `Traversal::to_setter` and `Traversal::to_fold` move one stored `Arc`, and so do `Iso::to_getter`, `Iso::to_review`, `Lens::to_getter` and `Prism::to_review`; `Iso::to_lens` moves its forward callback untouched (so its `S` and `A` are unconstrained) and `Iso::to_prism` moves its backward callback untouched (so its `T` and `B` are unconstrained).

`Prism`'s read-only edges are the one place a conversion asks for `Clone`, and it is the **source** that must be cloneable, not the optic's other type parameters: the matcher consumes `S`, so every read path (`preview`, `to_traversal`, `to_fold`) clones the source to feed it. No conversion in this crate asks for `Clone` on any type parameter other than that, and none of them asks for `Clone` on the optic itself -- cloning an optic only shares its `Arc`s and is bounded by nothing.


Karpal is licensed under Apache-2.0 + CLA. [View on GitHub](https://github.com/Industrial-Algebra/Karpal).
