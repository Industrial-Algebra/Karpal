# karpal-arrow

A complete category and arrow hierarchy for Rust: Semigroupoid, Category, Arrow,
ArrowChoice, ArrowApply, ArrowLoop, ArrowZero, ArrowPlus, and three concrete
implementations.

## What's inside

### Trait hierarchy

```
HKT2
 └→ Semigroupoid          compose(f, g)
     └→ Category           id()
         └→ Arrow           arr(f), first, second, split, fanout
              ├→ ArrowChoice    left, right, splat, fanin
              ├→ ArrowApply     app  (≅ Monad)
              ├→ ArrowLoop      loop_seeded (D: Default)
              └→ ArrowZero      zero_arrow
                   └→ ArrowPlus  plus(f, g)
```

### Semigroupoid and Category

Composable morphisms with an identity:

```rust
use std::rc::Rc;
use karpal_arrow::{Semigroupoid, Category, FnA};

let f: Rc<dyn Fn(i32) -> i32> = Rc::new(|x| x + 1);
let g: Rc<dyn Fn(i32) -> i32> = Rc::new(|x| x * 2);

// compose: apply g then f
let fg = FnA::compose(f, g);
assert_eq!(fg(3), 7); // (3 * 2) + 1

// identity
let id = FnA::id::<i32>();
assert_eq!(id(42), 42);
```

### Arrow

Lift pure functions and operate on products:

```rust
use karpal_arrow::{Arrow, Semigroupoid, FnA};

// arr: lift a function into an arrow
let double = FnA::arr(|n: i32| n * 2);
let show = FnA::arr(|n: i32| format!("result: {}", n));
let pipeline = FnA::compose(show, double);
assert_eq!(pipeline(21), "result: 42");

// first: apply to the first component of a pair
let f = FnA::first::<i32, i32, &str>(FnA::arr(|x| x * 2));
assert_eq!(f((5, "hi")), (10, "hi"));

// split (***): two arrows in parallel
let f = FnA::split(
    FnA::arr(|n: i32| n * 2),
    FnA::arr(|s: String| s.len()),
);
assert_eq!(f((5, "hello".into())), (10, 5));

// fanout (&&&): feed one input to two arrows
let bounds = FnA::fanout(
    FnA::arr(|n: i32| n - 5),
    FnA::arr(|n: i32| n + 5),
);
assert_eq!(bounds(100), (95, 105));
```

### ArrowChoice

Route through sum types (`Result<L, R>`):

```rust
use karpal_arrow::{ArrowChoice, Arrow, FnA};

// left: route Ok through the arrow, pass Err through
let f = FnA::left::<i32, i32, &str>(FnA::arr(|x| x * 2));
assert_eq!(f(Ok(5)), Ok(10));
assert_eq!(f(Err("nope")), Err("nope"));

// fanin (|||): merge two arrows, one for each branch
let handle: std::rc::Rc<dyn Fn(Result<i32, String>) -> String> = FnA::fanin(
    FnA::arr(|n: i32| format!("ok: {}", n)),
    FnA::arr(|e: String| format!("err: {}", e)),
);
assert_eq!(handle(Ok(42)), "ok: 42");
assert_eq!(handle(Err("bad".into())), "err: bad");
```

### ArrowApply

Apply arrows from within a computation (equivalent in power to Monad):

```rust
use std::rc::Rc;
use karpal_arrow::{ArrowApply, FnA};

let app = FnA::app::<i32, i32>();
let double: Rc<dyn Fn(i32) -> i32> = Rc::new(|x| x * 2);
assert_eq!(app((double, 5)), 10);
```

### ArrowLoop

Single-pass seeded feedback with `D: Default` as the initial feedback seed
(note: this is single-pass projection, **not** Paterson's lazy fixpoint/yanking
`ArrowLoop`; for convergent iterative fixpoints use `loop_fixpoint`):

```rust
use std::rc::Rc;
use karpal_arrow::{ArrowLoop, FnA};

let f = FnA::loop_seeded::<i32, i32, i32>(
    Rc::new(|(a, d)| (a + d, d)),
);
assert_eq!(f(5), 5); // 5 + 0 (i32::default())
```

### Concrete implementations

| Type | Representation | Traits |
|------|---------------|--------|
| **FnA** | `Rc<dyn Fn(A) -> B>` | `Semigroupoid`, `Category`, `Arrow`, `ArrowChoice`, `ArrowApply`, `ArrowLoop` (single-pass seeded) |
| **KleisliF\<M\>** | `Rc<dyn Fn(A) -> M::Of<B>>` | `Semigroupoid`, `Category`, `Arrow`, `ArrowChoice`, `ArrowApply`; `ArrowZero` + `ArrowPlus` when `M: Plus` (no `ArrowLoop`) |
| **CokleisliF\<W\>** | `Rc<dyn Fn(W::Of<A>) -> B>` | `Semigroupoid`, `Category` (for `IdentityF`, `NonEmptyVecF`, and all `EnvF<E>`) |

### KleisliF — arrows for monadic effects

```rust
use std::rc::Rc;
use karpal_arrow::{Arrow, ArrowPlus, ArrowZero, Semigroupoid, KleisliF};
use karpal_core::hkt::OptionF;

type KOpt = KleisliF<OptionF>;

// Compose monadic functions with automatic short-circuiting
let safe_recip: Rc<dyn Fn(f64) -> Option<f64>> =
    Rc::new(|x| if x != 0.0 { Some(1.0 / x) } else { None });
let double: Rc<dyn Fn(f64) -> Option<f64>> = Rc::new(|x| Some(x * 2.0));

let pipeline = KOpt::compose(double, safe_recip);
assert_eq!(pipeline(4.0), Some(0.5));  // 1/4 * 2
assert_eq!(pipeline(0.0), None);        // short-circuits

// ArrowPlus: eager pointwise Alt combination (for OptionF, left-biased result selection)
let primary: Rc<dyn Fn(i32) -> Option<i32>> = Rc::new(|_| None);
let fallback: Rc<dyn Fn(i32) -> Option<i32>> = Rc::new(|x| Some(x * 10));
let combined = KOpt::plus(primary, fallback);
assert_eq!(combined(5), Some(50));
```

### CokleisliF — arrows from comonadic contexts

```rust
use std::rc::Rc;
use karpal_arrow::{Semigroupoid, Category, CokleisliF};
use karpal_core::hkt::{NonEmptyVec, NonEmptyVecF};

type CoNev = CokleisliF<NonEmptyVecF>;

// Extract head (identity for NonEmptyVec comonad)
let id = CoNev::id::<i32>();
let nev = NonEmptyVec::new(42, vec![1, 2]);
assert_eq!(id(nev), 42);

// Compose context-aware functions
let sum: Rc<dyn Fn(NonEmptyVec<i32>) -> i32> =
    Rc::new(|nev| nev.iter().sum());
let show: Rc<dyn Fn(NonEmptyVec<i32>) -> String> =
    Rc::new(|nev| format!("head={}", nev.head));
let pipeline = CoNev::compose(show, sum);
// extend applies sum to each suffix, then show reads the head
```

Built-in `CokleisliF` instances are provided for `IdentityF`, `NonEmptyVecF`,
and generically for all `EnvF<E>` where `E: Clone + 'static` (including
downstream user-defined environment types). `OptionF` is intentionally omitted
because it is not a lawful `Comonad` (`extract` would be partial).

## Design notes

- **`Clone + 'static` bounds**: All type parameters require `Clone + 'static`.
  `'static` for `Rc<dyn Fn>` representations; `Clone` so arrows themselves
  (`Rc<dyn Fn>`) are objects in the category (enabling compositional `ArrowApply`)
  and for KleisliF's `first`.

- **ArrowLoop and strict evaluation**: Haskell's `loop` relies on laziness to
  tie the knot. Rust is strict, so `loop_seeded` requires `D: Default` and uses
  single-pass seeded projection with `D::default()` (not a fixpoint). Use
  `loop_fixpoint` for bounded iterative convergence.

- **Operator naming**: Haskell's symbolic operators are mapped to descriptive names:
  `***` → `split`, `&&&` → `fanout`, `+++` → `splat`, `|||` → `fanin`.

## Features

| Feature | Default | Description |
|---------|---------|-------------|
| `std`   | yes     | Implies `alloc`; enables FnA, KleisliF, CokleisliF |
| `alloc` | no      | Same instances (for `no_std` with allocator) |

## License

Apache-2.0
