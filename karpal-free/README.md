# karpal-free

Free constructions for the [Industrial Algebra](https://github.com/Industrial-Algebra) ecosystem.

## What's included

| Type | Description |
|------|-------------|
| `Coyoneda<F, A, B>` | Free functor — makes any type constructor into a Functor by deferring `fmap` |
| `Yoneda<F, A, B>` | Yoneda lemma as a data type — the fusion representation `(F<B>, B → A)`; one `F::fmap` at `lower` |
| `Free<F, A>` | Free monad — `Pure(A) \| Roll(F<Free<F, A>>)` |
| `Cofree<F, A>` | Free comonad — annotated recursive structure with `head` + `tail` (eager tail; finiteness is a property of how `F` uses it) |
| `Freer<F, A>` | Freer monad — no `F: Functor` requirement (uses Coyoneda internally) |
| `Lan<G, H, A, B>` | Left Kan extension |
| `Ran` | Right Kan extension (trait-based) |
| `Codensity<F, A>` | CPS shape — no `F` bounds for `pure`/`fmap`/`chain`; no way to introduce an `F` effect |
| `Density<W, A>` | CPS comonad — no `W` bounds for `extract`/`fmap`/`duplicate`/`extend` |
| `Day<F, G, A, B, C>` | Day convolution — combines two functors via a binary function |
| `FreeAp<F, A>` | Free applicative — supports static analysis via `count_effects` |
| `FreeAlt<F, A>` | Free alternative — zero or more `FreeAp` branches, interpreted with `F::alt` |

Two of these are deliberately narrower than their names suggest, and the
crate-level docs say so at the root: `Codensity` is the pure-and-bind fragment
(not `Ran F F`), and `Cofree` keeps its tail eagerly — every child position
`F::Of` *contains* is built with the node. What `F` does with its `Cofree`
argument decides the shape: `Option`/`Vec` contain it (finite, given a
terminating seed), `PhantomData` discards it (no children), a thunk
(`Of<T> = fn() -> T`) defers it (an infinite branch can be built), and
`Cofree<IdentityF, _>` is uninhabited.

## Usage

Runnable examples live in the crate-level docs; `cargo test --doc -p karpal-free`
runs them. In short:

- `Coyoneda<F, A, B>::lift(fb)` — `fmap` with **no** `Functor` bound on `F`.
- `Yoneda<F, A, B>::lift(fb)` — the same fusion; the impl carries `F: Functor`
  so that `lower` needs no extra bound at the call site.
- `Free::pure(a)` and `Free::lift_f(fa)` — the free monad's two constructors
  (`Free::Roll` is the manual route `lift_f` builds).
- `Cofree::unfold(seed, f)` — the free comonad; the seed must terminate.

## Features

- `std` (default) — enables `alloc` and standard library support
- `alloc` — enables the allocating constructions (`Box<dyn Fn>`, `Box<dyn Trait>`, `Rc`)
- Every module requires `std` or `alloc`; with neither, the crate exports nothing.

## License

Apache-2.0
