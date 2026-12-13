# karpal-effect

Monad transformers and effect system for Rust, built on the Karpal HKT encoding.

## What's inside

### Static-bound functor hierarchy

Parallel trait hierarchy with `'static` bounds, which closure-backed
representations (`Rc<dyn Fn …>`, e.g. the reader and state transformers)
need because a trait object's default lifetime bound is `'static`:

| Trait | Purpose |
|-------|---------|
| `FunctorSt` | `fmap` with `A: 'static, B: 'static` |
| `ApplicativeSt` | `pure` with `A: 'static` |
| `ChainSt` | `chain` (monadic bind) with `A: 'static, B: 'static` |

Instances: `OptionF`, `ResultF<E>`, `VecF`, `IdentityF`.

### Monad transformers

| Transformer | Representation | Effect |
|-------------|---------------|--------|
| `ExceptTF<E, M>` | `M::Of<Result<A, E>>` | Error handling |
| `WriterTF<W, M>` | `M::Of<(A, W)>` | Log accumulation |
| `ReaderTF<E, M>` | `ReaderT<E, M, A>` = `Rc<dyn Fn(E) -> M::Of<A>>` | Shared environment |
| `StateTF<S, M>` | `StateT<S, M, A>` = `Rc<dyn Fn(S) -> M::Of<(S, A)>>` | Mutable state |

Each transformer provides standalone helper functions:

```rust
use karpal_effect::{ReaderTF, MonadTrans, reader_t_ask, reader_t_chain, reader_t_reader, reader_t_run};
use karpal_core::hkt::{HKT, OptionF};

/// A computation of `A` that reads a key-value environment.
type ReaderOpt<E, A> = <ReaderTF<E, OptionF> as HKT>::Of<A>;

// `ask` reads the whole environment; `chain` then looks a key up.
// (The environment type `E` is the *first* type argument, and the element
// type is inferred — there is nothing to annotate here.)
let lookup = reader_t_chain::<&[(&str, &str)], OptionF, _, Option<String>>(
    reader_t_ask::<&[(&str, &str)], OptionF>(),
    |_env: &[(&str, &str)]| {
        reader_t_reader::<&[(&str, &str)], OptionF, _>(|e: &[(&str, &str)]| {
            e.iter().find(|(k, _)| *k == "host").map(|(_, v)| v.to_string())
        })
    },
);

// Run it against a concrete environment. (`run`'s inner-monad parameter is
// not inferable through the `dyn Fn`, so it is named explicitly.)
let env: &[(&str, &str)] = &[("host", "example.org"), ("port", "443")];
let found: Option<Option<String>> = reader_t_run::<_, OptionF, _>(&*lookup, env);
assert_eq!(found, Some(Some("example.org".to_string())));

// The same computation over an inner `Option` short-circuits when lifted from
// `None` — the transformer preserves the inner monad's failure.
let lifted = ReaderTF::<&[(&str, &str)], OptionF>::lift(None::<String>);
let none: Option<String> = reader_t_run::<_, OptionF, _>(&*lifted, env);
assert_eq!(none, None);
```

### MonadTrans

The `MonadTrans` trait lifts computations from an inner monad into a
transformer stack:

```rust
use karpal_effect::MonadTrans;
use karpal_core::hkt::HKT;

// ExceptTF::lift(some_option) wraps Option<A> into Option<Result<A, E>>
```

## Features

| Feature | Default | Description |
|---------|---------|-------------|
| `std`   | yes     | Enables `VecF` instances and transformer implementations |
| `alloc` | no      | Same instances via `alloc` (for `no_std`); all tests and doctests run under it |

## License

Apache-2.0
