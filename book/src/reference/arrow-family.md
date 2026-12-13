# Arrow Family

Arrows generalize functions to computations with structured inputs and outputs. They extend the [Profunctor](profunctor-family.md) idea -- a two-parameter type constructor with composition -- into a full algebra of composable pipelines with product routing, sum routing, application, looping, and failure.

The arrow family lives in the `karpal-arrow` crate and builds on the `HKT2` encoding from `karpal-core`.

## Trait Hierarchy

``` rust
HKT2
 +-> Semigroupoid          compose(f, g)
     +-> Category           id()
         +-> Arrow           arr(f), first, second, split, fanout
              |-> ArrowChoice    left, right, splat, fanin
              |-> ArrowApply     app  (~ Monad)
              |-> ArrowLoop      loop_seeded  (D: Default)
              +-> ArrowZero      zero_arrow
                   +-> ArrowPlus  plus(f, g)
```

- **Semigroupoid** -- composable morphisms (associative composition).
- **Category** -- adds an identity morphism.
- **Arrow** -- lifts pure functions and routes through products (tuples).
- **ArrowChoice** -- routes through sum types (`Result`).
- **ArrowApply** -- first-class arrow application, equivalent in power to Monad.
- **ArrowLoop** -- single-pass seeded feedback using `D: Default` for strict evaluation (not Paterson's lazy fixpoint/yanking trace; use `loop_fixpoint` for bounded iterative convergence).
- **ArrowZero** -- a failing/empty arrow.
- **ArrowPlus** -- associative choice between arrows.

## Traits


### Semigroupoid

Morphisms that can be composed associatively.


#### Signature

``` rust
/// Semigroupoid: morphisms that can be composed.
///
/// Laws:
/// - Associativity: compose(f, compose(g, h)) == compose(compose(f, g), h)
pub trait Semigroupoid: HKT2 {
    fn compose<A: Clone + 'static, B: Clone + 'static, C: Clone + 'static>(
        f: Self::P<B, C>,
        g: Self::P<A, B>,
    ) -> Self::P<A, C>;
}
```

`compose` chains two morphisms: given `g: A -> B` and `f: B -> C`, produce `f . g: A -> C`. Note the argument order -- `f` comes first, matching mathematical convention (`f` after `g`).

#### Laws


Associativity

Composition is associative:

``` rust
P::compose(f, P::compose(g, h)) == P::compose(P::compose(f, g), h)
```


### Category

A Semigroupoid with an identity morphism.


#### Signature

``` rust
/// Category: a Semigroupoid with an identity morphism.
///
/// Laws:
/// - Left identity:  compose(id(), f) == f
/// - Right identity: compose(f, id()) == f
pub trait Category: Semigroupoid {
    fn id<A: Clone + 'static>() -> Self::P<A, A>;
}
```

`id` produces the identity morphism that, when composed with any other morphism, yields that morphism unchanged.

#### Laws


Left Identity

``` rust
P::compose(P::id(), f) == f
```


Right Identity

``` rust
P::compose(f, P::id()) == f
```


### Arrow

A Category that can lift pure functions and operate on products (tuples).


#### Signature

``` rust
/// Arrow: a Category that can lift pure functions and operate on products.
///
/// Laws (Hughes / Paterson):
/// - Identity: `arr(id) == id()`
/// - Composition: `arr(|a| g(f(a))) == compose(arr(g), arr(f))`
/// - Extension: `first(arr(f)) == arr(|(a, c)| (f(a), c))`
/// - Functoriality: `first(compose(f, g)) == compose(first(f), first(g))`
/// - Projection: `compose(arr(|(b, _)| b), first(f)) == compose(f, arr(|(a, _)| a))`
/// - Naturality: `compose(arr(|(b, c)| (b, g(c))), first(f)) == compose(first(f), arr(|(a, c)| (a, g(c))))`
/// - Associativity: `compose(arr(assoc), first(first(f))) == compose(first(f), arr(assoc))`
pub trait Arrow: Category {
    /// Lift a pure function into an arrow.
    fn arr<A: Clone + 'static, B: Clone + 'static>(
        f: impl Fn(A) -> B + 'static,
    ) -> Self::P<A, B>;

    /// Apply an arrow to the first component of a pair, passing the second through.
    fn first<A: Clone + 'static, B: Clone + 'static, C: Clone + 'static>(
        pab: Self::P<A, B>,
    ) -> Self::P<(A, C), (B, C)>;

    /// Apply an arrow to the second component of a pair.
    fn second<A: Clone + 'static, B: Clone + 'static, C: Clone + 'static>(
        pab: Self::P<A, B>,
    ) -> Self::P<(C, A), (C, B)> { ... }

    /// `***`: apply two arrows in parallel on a product.
    fn split<A: Clone + 'static, B: Clone + 'static, C: Clone + 'static, D: Clone + 'static>(
        f: Self::P<A, B>,
        g: Self::P<C, D>,
    ) -> Self::P<(A, C), (B, D)> { ... }

    /// `&&&`: feed input to two arrows and collect results as a pair.
    fn fanout<A: Clone + 'static, B: Clone + 'static, C: Clone + 'static>(
        f: Self::P<A, B>,
        g: Self::P<A, C>,
    ) -> Self::P<A, (B, C)> { ... }
}
```

`arr` lifts any pure function into the arrow. `first` applies an arrow to the first component of a tuple, passing the second through unchanged. `second`, `split`, and `fanout` have default implementations built from `first`, `compose`, and `arr`.

#### Laws


arr preserves identity

``` rust
P::arr(|a| a) == P::id()
```


arr preserves composition

``` rust
P::arr(|a| g(f(a))) == P::compose(P::arr(g), P::arr(f))
```


first/arr coherence

``` rust
P::first(P::arr(f)) == P::arr(|(a, c)| (f(a), c))
```


first distributes over compose

``` rust
P::first(P::compose(f, g)) == P::compose(P::first(f), P::first(g))
```


#### Derived Operations

- `second(pab)` -- default implementation swaps the tuple components, applies `first`, and swaps back.
- `split(f, g)` -- Haskell's `***` operator. Applies `f` to the first component and `g` to the second: `compose(second(g), first(f))`.
- `fanout(f, g)` -- Haskell's `&&&` operator. Duplicates the input and applies `f` and `g` in parallel: `compose(split(f, g), arr(|a| (a.clone(), a)))`.


### ArrowChoice

An Arrow that can route through sum types (`Result`).


#### Signature

``` rust
/// ArrowChoice: an Arrow that can route through sum types.
///
/// Uses `Result<L, R>` as the sum type, consistent with karpal-profunctor's Choice.
///
/// Laws (Hughes / Paterson):
/// - Extension: `left(arr(f)) == arr(|r| r.map(f))`
/// - Functoriality: `left(compose(f, g)) == compose(left(f), left(g))`
/// - Injection: `compose(arr(Ok), f) == compose(left(f), arr(Ok))`
/// - Naturality: `compose(arr(|r| r.map_err(g)), left(f)) == compose(left(f), arr(|r| r.map_err(g)))`
/// - Associativity: `compose(arr(assocsum), left(left(f))) == compose(left(f), arr(assocsum))`
pub trait ArrowChoice: Arrow {
    /// Route the Ok branch through the arrow, passing Err through.
    fn left<A: Clone + 'static, B: Clone + 'static, C: Clone + 'static>(
        pab: Self::P<A, B>,
    ) -> Self::P<Result<A, C>, Result<B, C>>;

    /// Route the Err branch through the arrow, passing Ok through.
    fn right<A: Clone + 'static, B: Clone + 'static, C: Clone + 'static>(
        pab: Self::P<A, B>,
    ) -> Self::P<Result<C, A>, Result<C, B>> { ... }

    /// `+++`: apply f on Ok, g on Err.
    fn splat<A: Clone + 'static, B: Clone + 'static, C: Clone + 'static, D: Clone + 'static>(
        f: Self::P<A, B>,
        g: Self::P<C, D>,
    ) -> Self::P<Result<A, C>, Result<B, D>> { ... }

    /// `|||`: merge two arrows, one for each branch of Result.
    fn fanin<A: Clone + 'static, B: Clone + 'static, C: Clone + 'static>(
        f: Self::P<A, C>,
        g: Self::P<B, C>,
    ) -> Self::P<Result<A, B>, C> { ... }
}
```

`left` routes the `Ok` branch through the arrow, passing the `Err` branch through unchanged. `right`, `splat`, and `fanin` have default implementations. Karpal uses `Result<L, R>` as the sum type, consistent with [Choice](profunctor-family.md#choice) in `karpal-profunctor`.

#### Laws


left/arr coherence

``` rust
P::left(P::arr(f)) == P::arr(|r| r.map(f))
```


left distributes over compose

``` rust
P::left(P::compose(f, g)) == P::compose(P::left(f), P::left(g))
```


#### Derived Operations

- `right(pab)` -- mirrors the `Result`, applies `left`, and mirrors back.
- `splat(f, g)` -- Haskell's `+++` operator. Applies `f` to `Ok` and `g` to `Err`: `compose(right(g), left(f))`.
- `fanin(f, g)` -- Haskell's `|||` operator. Merges both branches into a single output: `compose(merge, splat(f, g))`.


### ArrowApply

An Arrow that can apply arrows from within the computation. Equivalent in power to Monad.


#### Signature

``` rust
/// ArrowApply: an Arrow that can apply arrows from within the computation.
///
/// Equivalent in power to Monad (ArrowApply ~ Monad via Kleisli).
pub trait ArrowApply: Arrow {
    fn app<A: Clone + 'static, B: Clone + 'static>()
        -> Self::P<(Self::P<A, B>, A), B>;
}
```

`app` takes a pair of an arrow and an input value, and applies the arrow to the value. This gives arrows the ability to choose which arrow to run at runtime, making `ArrowApply` equivalent in power to `Monad` (via the Kleisli correspondence) when `Self::P<A, B>: Clone`.

#### Laws

- **Identity:** `compose(app(), first(arr(|a| arr(move |b| (a, b))))) == id()`
- **Precomposition:** `compose(app(), first(arr(|f| compose(f, g)))) == compose(app(), second(g))`
- **Postcomposition:** `compose(app(), first(arr(|f| compose(h, f)))) == compose(h, app())`


### ArrowLoop

An Arrow with a **single-pass seeded** feedback operation (not Paterson's lazy fixpoint/yanking `ArrowLoop`).


#### Signature

``` rust
/// ArrowLoop: an Arrow with a single-pass seeded feedback operation.
///
/// Takes an arrow from `(A, D)` to `(B, D)` and produces an arrow from `A` to `B`,
/// where `D: Default` supplies the initial feedback seed.
///
/// Does NOT satisfy Paterson's trace yanking law; use `loop_fixpoint` for
/// bounded iterative convergence.
pub trait ArrowLoop: Arrow {
    fn loop_seeded<A: Clone + 'static, B: Clone + 'static, D: Default + Clone + 'static>(
        f: Self::P<(A, D), (B, D)>,
    ) -> Self::P<A, B>;
}
```

`loop_seeded` runs `f((a, D::default()))` once and discards the returned feedback `D` (law: `loop_seeded(f)(a) == f((a, D::default())).0`). It does **not** satisfy Paterson's trace yanking law (`loop(arr(swap)) == id`). For bounded iterative convergence on finite fixpoints, use `karpal_arrow::loop_fixpoint`.


### ArrowZero

An Arrow with a zero (failing/empty) morphism.


#### Signature

``` rust
/// ArrowZero: an Arrow with a zero (failing/empty) morphism.
///
/// Laws:
/// - compose(zero_arrow(), f) == zero_arrow()  (left absorption)
pub trait ArrowZero: Arrow {
    fn zero_arrow<A: Clone + 'static, B: Clone + 'static>() -> Self::P<A, B>;
}
```

`zero_arrow` produces an arrow that always fails or returns empty. It absorbs any composition from the left: composing anything after a `zero_arrow` still yields `zero_arrow`.

#### Laws


Left Absorption

``` rust
P::compose(P::zero_arrow(), f) == P::zero_arrow()
```


### ArrowPlus

An ArrowZero with an associative choice operation.


#### Signature

``` rust
/// ArrowPlus: an ArrowZero with an associative choice operation.
///
/// Laws:
/// - Associativity: plus(plus(f, g), h) == plus(f, plus(g, h))
/// - Left identity:  plus(zero_arrow(), f) == f
/// - Right identity: plus(f, zero_arrow()) == f
pub trait ArrowPlus: ArrowZero {
    fn plus<A: Clone + 'static, B: Clone + 'static>(
        f: Self::P<A, B>,
        g: Self::P<A, B>,
    ) -> Self::P<A, B>;
}
```

`plus` combines two arrows pointwise. For `KleisliF<M>`, it evaluates **both** `f(a)` and `g(a)` eagerly and combines the results with `M::alt`: for `OptionF` this selects the left `Some` result (still evaluating `g`), and for `VecF` it concatenates both vectors. Together with `zero_arrow`, this forms a monoid over arrows.

#### Laws


Associativity

``` rust
P::plus(P::plus(f, g), h) == P::plus(f, P::plus(g, h))
```


Left Identity

``` rust
P::plus(P::zero_arrow(), f) == f
```


Right Identity

``` rust
P::plus(f, P::zero_arrow()) == f
```


## Concrete Implementations


### FnA (Function Arrow)

Marker type whose `P<A, B>` is `Rc<dyn Fn(A) -> B>` -- the canonical function arrow.


#### Definition

``` rust
pub struct FnA;

impl HKT2 for FnA {
    type P<A, B> = Rc<dyn Fn(A) -> B>;
}
```

`FnA` is a zero-sized marker type equivalent to `FnP` in `karpal-profunctor` but independent (no cross-crate dependency). It is the most natural arrow: a boxed function from `A` to `B`.

#### Implemented traits

| Trait          | Method          | Implementation                                                         |
|----------------|-----------------|------------------------------------------------------------------------|
| `Semigroupoid` | `compose(f, g)` | `Rc::new(move |a| f(g(a)))`                                           |
| `Category`     | `id()`          | `Rc::new(|a| a)`                                                      |
| `Arrow`        | `arr(f)`        | `Rc::new(f)`                                                          |
| `Arrow`        | `first(pab)`    | `Rc::new(move |(a, c)| (pab(a), c))`                                  |
| `Arrow`        | `second(pab)`   | `Rc::new(move |(c, a)| (c, pab(a)))`                                  |
| `ArrowChoice`  | `left(pab)`     | `Rc::new(move |r| match r { Ok(a) => Ok(pab(a)), Err(c) => Err(c) })` |
| `ArrowChoice`  | `right(pab)`    | `Rc::new(move |r| match r { Ok(c) => Ok(c), Err(a) => Err(pab(a)) })` |
| `ArrowApply`   | `app()`         | `Rc::new(|(f, a)| f(a))`                                              |
| `ArrowLoop`    | `loop_seeded(f)` | `Rc::new(move |a| { let (b, _) = f((a, D::default())); b })`          |

`FnA` does **not** implement `ArrowZero` or `ArrowPlus` because a plain function `A -> B` has no notion of failure or empty result.

#### Feature gate

`FnA` requires the `alloc` feature because `Rc<dyn Fn>` requires heap allocation.

#### Example

``` rust
use karpal_arrow::{Arrow, ArrowChoice, Category, Semigroupoid, FnA};

// Lift pure functions into arrows
let double = FnA::arr(|x: i32| x * 2);
let add_one = FnA::arr(|x: i32| x + 1);

// Compose: (x * 2) then (+ 1)
let pipeline = FnA::compose(add_one, double);
assert_eq!(pipeline(5), 11); // (5 * 2) + 1

// fanout: feed the same input to two arrows
let double = FnA::arr(|x: i32| x * 2);
let negate = FnA::arr(|x: i32| -x);
let both = FnA::fanout(double, negate);
assert_eq!(both(5), (10, -5));

// split: apply two arrows in parallel on a tuple
let to_str = FnA::arr(|x: i32| x.to_string());
let double = FnA::arr(|x: i32| x * 2);
let par = FnA::split(to_str, double);
assert_eq!(par((42, 5)), ("42".to_string(), 10));

// ArrowChoice: route through Result branches
let double: std::rc::Rc<dyn Fn(i32) -> i32> = std::rc::Rc::new(|x| x * 2);
let routed = FnA::left::<i32, i32, &str>(double);
assert_eq!(routed(Ok(5)), Ok(10));
assert_eq!(routed(Err("nope")), Err("nope"));
```


### KleisliF\<M\> (Kleisli Arrow)

Kleisli arrow for a Monad `M`: `P<A, B> = Rc<dyn Fn(A) -> M::Of<B>>`.


#### Definition

``` rust
pub struct KleisliF<M: HKT>(PhantomData<M>);

impl<M: HKT> HKT2 for KleisliF<M> {
    type P<A, B> = Rc<dyn Fn(A) -> M::Of<B>>;
}
```

`KleisliF<M>` wraps effectful functions `A -> M<B>` as arrows. It implements `Semigroupoid`, `Category`, `Arrow`, `ArrowChoice`, and `ArrowApply` when `M: Chain + Applicative + Functor`, plus `ArrowZero` and `ArrowPlus` when `M: Plus` (it does not implement `ArrowLoop`).

#### Implemented traits

| Trait          | Constraint on `M`               | Key operation                                 |
|----------------|---------------------------------|-----------------------------------------------|
| `Semigroupoid` | `Chain + Applicative`           | `compose(f, g) = |a| M::chain(g(a), |b| f(b))` |
| `Category`     | `Chain + Applicative`           | `id() = |a| M::pure(a)`                       |
| `Arrow`        | `Chain + Applicative + Functor` | `arr(f) = |a| M::pure(f(a))`                  |
| `ArrowChoice`  | `Chain + Applicative + Functor` | `left(pab) = |Ok(a)| M::fmap(pab(a), Ok)`     |
| `ArrowApply`   | `Chain + Applicative + Functor` | `app() = |(f, a)| f(a)`                       |
| `ArrowZero`    | `+ Plus`                        | `zero_arrow() = |_| M::zero()`                |
| `ArrowPlus`    | `+ Plus`                        | `plus(f, g) = |a| M::alt(f(a.clone()), g(a))` |

#### Example

``` rust
use std::rc::Rc;
use karpal_arrow::{Arrow, ArrowZero, ArrowPlus, Semigroupoid, KleisliF};
use karpal_core::hkt::OptionF;

type KOpt = KleisliF<OptionF>;

// Kleisli arrows: functions returning Option (Rc<dyn Fn> is Clone)
let safe_double: Rc<dyn Fn(i32) -> Option<i32>> = Rc::new(|x| Some(x * 2));
let safe_add_one: Rc<dyn Fn(i32) -> Option<i32>> = Rc::new(|x| Some(x + 1));

// Compose: chains through the monad (short-circuits on None)
let pipeline = KOpt::compose(safe_add_one.clone(), safe_double.clone());
assert_eq!(pipeline(5), Some(11)); // Some(10) -> Some(11)

// Short-circuit on failure
let fail: Rc<dyn Fn(i32) -> Option<i32>> = Rc::new(|_| None);
let after_fail = KOpt::compose(safe_add_one, fail.clone());
assert_eq!(after_fail(5), None);

// ArrowZero: an arrow that always returns None
let z = KOpt::zero_arrow::<i32, i32>();
assert_eq!(z(42), None);

// ArrowPlus: eager pointwise Alt combination (left-biased result for OptionF)
let attempt = KOpt::plus(fail, safe_double);
assert_eq!(attempt(5), Some(10)); // first yields None, second yields Some(10)
```


### CokleisliF\<W\> (Cokleisli Arrow)

Cokleisli arrow for a Comonad `W`: `P<A, B> = Rc<dyn Fn(W::Of<A>) -> B>`.


#### Definition

``` rust
pub struct CokleisliF<W: HKT>(PhantomData<W>);

impl<W: HKT> HKT2 for CokleisliF<W> {
    type P<A, B> = Rc<dyn Fn(W::Of<A>) -> B>;
}
```

`CokleisliF<W>` wraps context-consuming functions `W<A> -> B` as arrows. Built-in `Semigroupoid` and `Category` instances are provided for `IdentityF`, `NonEmptyVecF`, and generically for all `EnvF<E>` where `E: Clone + 'static` (including downstream user-defined environment types). `OptionF` is intentionally omitted because it is not a lawful `Comonad` (`extract` would be partial).

#### Implemented traits

| Trait          | Key operation                                               |
|----------------|-------------------------------------------------------------|
| `Semigroupoid` | `compose(f, g) = |wa| f(W::extend(wa, |wa| g(wa.clone())))` |
| `Category`     | `id() = |wa| W::extract(&wa)`                               |

`CokleisliF` currently implements `Semigroupoid` and `Category` only. (`Arrow` is not provided by choice of scope, though for a lawful comonad `arr(h)(w) = h(extract(w))` and `first(f)(w) = (f(fmap(fst, w)), snd(extract(w)))` are definable when `W<A>` is cloneable.)


## Design Notes

### `Clone + 'static` bounds

All type parameters in the arrow hierarchy require `Clone + 'static` bounds. The `'static` bound is necessary because all concrete implementations use `Rc<dyn Fn>`, which requires captured closures (and the types they close over) to be `'static`. Using `Rc<dyn Fn>` makes arrows themselves `Clone`, so they are valid objects in the category and `ArrowApply::app` composes with `arr` and `compose`.

### ArrowLoop, `loop_seeded`, and `loop_fixpoint`

In Haskell, `ArrowLoop`'s `loop` relies on laziness to "tie the knot" -- the feedback value `d` is defined in terms of itself, satisfying Paterson's trace yanking law `loop(arr(swap)) == id`. Rust is strict, so Karpal's `ArrowLoop::loop_seeded` requires `D: Default` and performs **single-pass seeded projection** (`f((a, D::default())).0`), which does not satisfy yanking. For bounded iterative convergence on finite fixpoints (where `loop_fixpoint(swap, 2)(7) == Some(7)`), use `karpal_arrow::loop_fixpoint`.

### CokleisliF and internal `impl_cokleisli!`

The challenge with `CokleisliF<W>` is that composition requires `W::Of<A>: Clone`, but this bound cannot be expressed generically with GATs -- you cannot write `where W::Of<A>: Clone` in a blanket impl because the compiler cannot verify this for all possible `W`. The `impl_cokleisli!` macro solves this by generating implementations for each specific comonad where the `Clone` bound is known to hold.

### Operator naming

Haskell uses symbolic operators for several arrow combinators. Since Rust does not support custom operators, Karpal uses descriptive names:

| Haskell operator | Karpal name | Description                                        |
|------------------|-------------|----------------------------------------------------|
| `>>>`            | `compose`   | Sequential composition (reversed argument order)   |
| `***`            | `split`     | Apply two arrows in parallel on a product          |
| `&&&`            | `fanout`    | Feed one input to two arrows, collect results      |
| `+++`            | `splat`     | Apply two arrows to the two branches of a sum      |
| `|||`            | `fanin`     | Merge two arrows from sum branches into one output |


Karpal is licensed under Apache-2.0 + CLA. [View on GitHub](https://github.com/Industrial-Algebra/Karpal).


