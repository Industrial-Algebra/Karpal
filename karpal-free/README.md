# karpal-free

Free constructions for the [Industrial Algebra](https://github.com/Industrial-Algebra) ecosystem.

## What's included

| Type | Description |
|------|-------------|
| `Coyoneda<F, A, B>` | Free functor — makes any type constructor into a Functor by deferring `fmap` |
| `Yoneda<F, A, B>` | Yoneda lemma as a data type — O(1) map fusion via CPS |
| `Free<F, A>` | Free monad — `Pure(A) \| Roll(F<Free<F, A>>)` |
| `Cofree<F, A>` | Free comonad — annotated recursive structure with `head` + `tail` (strict, so finite) |
| `Freer<F, A>` | Freer monad — no `F: Functor` requirement (uses Coyoneda internally) |
| `Lan<G, H, A, B>` | Left Kan extension |
| `Ran` | Right Kan extension (trait-based) |
| `Codensity<F, A>` | CPS shape — no `F` bounds for `pure`/`fmap`/`chain`; no way to introduce an `F` effect |
| `Density<W, A>` | CPS comonad — no `W` bounds for `extract`/`fmap`/`duplicate`/`extend` |
| `Day<F, G, A, B, C>` | Day convolution — combines two functors via a binary function |
| `FreeAp<F, A>` | Free applicative — supports static analysis via `count_effects` |
| `FreeAlt<F, A>` | Free alternative — `Vec<FreeAp<F, A>>` |

Two of these are deliberately narrower than their names suggest, and the
crate-level docs say so at the root: `Codensity` is the pure-and-bind fragment
(not `Ran F F`), and `Cofree` is strict, so it is always finite.

## Usage

Runnable examples live in the crate-level docs; `cargo test --doc -p karpal-free`
runs them. In short:

- `Coyoneda<F, A, B>::lift(fb)` — `fmap` with **no** `Functor` bound on `F`.
- `Yoneda<F, A, B>::lift(fb)` — the same fusion, requiring `F: Functor`.
- `Free::pure(a)` and `Free::lift_f(fa)` — the free monad's two constructors
  (`Free::Roll` is the manual route `lift_f` builds).
- `Cofree::unfold(seed, f)` — the free comonad; the seed must terminate.

## Features

- `std` (default) — enables `alloc` and standard library support
- `alloc` — enables the allocating constructions (`Box<dyn Fn>`, `Box<dyn Trait>`, `Rc`)
- Every module requires `std` or `alloc`; with neither, the crate exports nothing.

## License

Apache-2.0
