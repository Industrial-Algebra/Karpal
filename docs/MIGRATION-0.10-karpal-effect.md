# karpal-effect 0.10 — breaking changes and downstream fast-follows

**Status: FINAL for 0.10.0** — written against the branch (2026-12-13). Every change listed
here is committed on `chore/audit-karpal-effect` (PR #191). "Before" is the published surface
at develop `6b19b67` (`karpal-effect` 0.9.1), read from the code at that sha; "After" is read
from the code on the branch. The audit record is the PR #191 thread.

**Why breaking changes are here.** Operator directive: *breaking API changes are acceptable —
what matters is that the category theory is right.* The one design change (§1) was a Round-1
finding: the `Box<dyn Fn>` carrier made `ReaderTF::Of<A>` / `StateTF::Of<A>` **not `Clone`**,
which (a) contradicted the sibling crate `karpal-arrow`, whose arrows are `Rc<dyn Fn>` since
#190, and (b) made `MonadTrans::lift` — which requires `M::Of<A>: Clone` — unusable over
`ReaderTF`/`StateTF`, so the crate's own advertised purpose (stacking) failed for exactly the
two closure-backed transformers.

**Semver posture.** The workspace is pre-1.0; 0.x minor bumps carry breaking changes by
convention. 0.10.0 ships these together with `karpal-optics` (PR #189) and `karpal-arrow`
(PR #190).

---

## 1. `ReaderT` / `StateT` computations are `Rc<dyn Fn …>`, not `Box<dyn Fn …>`

**Before** (`6b19b67`):

```rust
impl<E: 'static, M: HKT + 'static> HKT for ReaderTF<E, M> {
    type Of<A> = Box<dyn Fn(E) -> M::Of<A>>;
}
impl<S: 'static, M: HKT + 'static> HKT for StateTF<S, M> {
    type Of<A> = Box<dyn Fn(S) -> M::Of<(S, A)>>;
}
```

**After:** both associated types are the new public aliases

```rust
pub type ReaderT<E, M, A> = Rc<dyn Fn(E) -> <M as HKT>::Of<A>>;
pub type StateT<S, M, A> = Rc<dyn Fn(S) -> <M as HKT>::Of<(S, A)>>;
```

re-exported at the crate root. Every *computation-producing* `reader_t_*` / `state_t_*` helper
returns the alias. The two runners do not: `reader_t_run` returns the inner monad's result
`M::Of<A>` for a given environment, and `state_t_run` returns `M::Of<(S, A)>` for a given initial
state — they take the computation by `&dyn Fn` and hand back what the inner monad produced.

### What changes for a consumer

| You wrote | Now write | Why |
|---|---|---|
| `Box::new(move \|e\| …)` as a `ReaderTF::Of<A>` / `StateTF::Of<A>` value | `Rc::new(move \|e\| …)` | the carrier type changed |
| `-> Box<dyn Fn(E) -> M::Of<A>>` in your own signatures | `-> ReaderT<E, M, A>` (or `Rc<dyn Fn(E) -> M::Of<A>>`) | same |
| `fa: Box<dyn Fn(S) -> M::Of<(S, A)>>` parameter | `fa: StateT<S, M, A>` | same |
| `reader_t_run(&*r, env)` / `state_t_run(&*s, s0)` | unchanged | both take `&dyn Fn`, which derefs from `Rc` too |
| a `Box<dyn Fn>` stored in your own struct alongside a `ReaderTF` value | `Rc<dyn Fn>` or `ReaderT<…>` | same |

**Behavioural consequence (the point of the change):** `ReaderTF::Of<A>` and `StateTF::Of<A>`
now implement `Clone` (a refcount bump). So this compiles, where before it was E0277:

```rust
use karpal_effect::*;
use karpal_core::hkt::OptionF;

let r = reader_t_ask::<i32, OptionF>();
let lifted = <ExceptTF<i32, ReaderTF<i32, OptionF>> as MonadTrans<ReaderTF<i32, OptionF>>>::lift(r);
assert_eq!(lifted(7), Some(Ok(7)));
```

This is asserted by `lift_over_reader_and_state` in `tests/transformer_laws.rs`.

### What does *not* change

* **`ApplicativeSt` is still not implemented for `ReaderTF`/`StateTF`.** `Rc` shares the
  *closure*, not the ability to produce an owned `A` on every call; `pure_st<A>` has no
  `A: Clone`, so a reusable `pure` remains impossible for any carrier. The standalone
  `reader_t_pure` / `state_t_pure` (with `A: Clone`) are still the way to write `pure`.
* `ExceptTF::Of<A> = M::Of<Result<A, E>>` and `WriterTF::Of<A> = M::Of<(A, W)>` are untouched.

## 2. Five unused `Clone` bounds removed

These bounds were never used by the bodies (each moves its `S`/`E` exactly once); they only
rejected non-`Clone` state/environment types.

**They are pinned by `tests/non_clone_witness.rs`, which compiles only because the bounds are
gone.** Each witness there instantiates one of the five items at a state/environment type that
deliberately implements neither `Clone` nor `Copy`. Restoring all five bounds makes that file
fail to compile with seven errors — one per witness plus the `ChainSt`-impl witness's second
derivation — and the source is otherwise unchanged. (`tests/transformer_laws.rs` does **not**
pin these bounds: every law suite uses `i32` state and environment, so an earlier claim that
restoring the bounds would break the suite was wrong. At the reviewed commit `7197b6e`, restoring
all five bounds left 118/118 tests passing.)

| Item | Before | After |
|---|---|---|
| `reader_t_ask` | `E: Clone + 'static` | `E: 'static` |
| `state_t_pure` | `S: Clone + 'static` | `S: 'static` |
| `state_t_chain` | `S: Clone + 'static` | `S: 'static` |
| `state_t_modify` | `S: Clone + 'static` | `S: 'static` |
| `ChainSt for StateTF<S, M>` | `S: Clone + 'static` | `S: 'static` |

**Kept, because they are used:** `state_t_get` (`S: Clone` — it returns the state twice),
`state_t_put` (`S: Clone` — the captured replacement is reused on every call), and
`MonadTrans for StateTF<S, M>` (`S: Clone` — `lift` tags every inner result with the incoming
state). `reader_t_chain` keeps `E: Clone` (the environment is reused by every continuation).

**Effect:** purely a relaxation. No code that compiled before stops compiling.

## 3. Helper functions are re-exported at the crate root

**Before:** the crate root exported four marker types (`ExceptTF`, `ReaderTF`, `StateTF`,
`WriterTF`), the three `St` traits, and `MonadTrans`; the 27 `*_t_*` functions (6 for `ExceptT`,
7 each for `ReaderT`, `StateT`, `WriterT`) lived only in their modules
(`karpal_effect::reader_t::reader_t_ask`).

**After:** every public helper is at the root — `except_t_{pure,fmap,chain,throw,catch,run}`,
`reader_t_{pure,fmap,chain,ask,local,reader,run}`, `state_t_{pure,fmap,chain,get,put,modify,run}`,
`writer_t_{pure,fmap,chain,tell,listen,pass,run}` — plus the two aliases `ReaderT`, `StateT`
(that is, the same 27 functions: the `…_run` entry of each list is counted in the 27).

**Effect:** additive. `karpal_effect::reader_t::reader_t_ask` still works.

This also repairs `karpal-discovery/data/concepts.toml`, whose fourteen
`"karpal-effect::<helper>"` symbol paths named items that did not exist at that path. A new
test (`tests/catalog_symbols.rs`) compiles a `use` of each catalog path and asserts the catalog
and the witness list are the same set, so the metadata cannot drift again.

## 4. The README example is a doctest now

The crate-level docs `include_str!` the README, so `cargo test -p karpal-effect --doc` compiles
it. The previous example did not compile (wrong imports, a mistyped element, `.iter()` on
`&str`). If you copied it, replace it with the current one.

## 5. Feature flags

| Feature | 0.9.1 | 0.10.0 |
|---|---|---|
| `std` (default) | transformers + `St` hierarchy | same |
| `alloc` | **declared, did not build** (48 errors: `Box` unimported under `no_std`) | builds; all tests and doctests run under it |
| neither | `MonadTrans` only | same |

CI now builds `--no-default-features --features alloc -p karpal-effect` and runs the strict
clippy and rustdoc gates on this crate (`.github/workflows/ci.yml`).

## 6. Not API, but worth knowing

* `FunctorSt`'s documentation no longer claims all four transformers "cannot implement base
  `Functor`". Only `ReaderTF`/`StateTF` cannot (closure-backed, `'static` needed); `ExceptTF`
  and `WriterTF` *could* and implement the `St` traits directly so they stack on `St`-only
  inner monads.
* `MonadReader`/`MonadWriter`/`MonadState`/`MonadError` do not exist as traits. The ROADMAP now
  marks them *planned*; the per-transformer functions are what the crate provides.
* A new property suite, `tests/transformer_laws.rs` (40 tests: 39 property tests and one
  reachability check), runs the functor and monad laws, the `MonadTrans` laws, and the
  per-transformer effect laws over `IdentityF`/`OptionF`/`ResultF<i32>`/`VecF`, every
  transformer, and two- and three-deep stacks — on effectful, failing, branching computations,
  not `pure`. `ReaderT` is run over `OptionF`, `ResultF<i32>`, `VecF`, `IdentityF` and
  `ExceptTF<i32, OptionF>`; `StateT` over `OptionF`, `ResultF<i32>`, `VecF` and
  `WriterTF<String, OptionF>` — all five laws each, built from the transformers' own
  `fmap`/`chain`, at an environment / initial state generated independently of the law's value.

## Downstream checklist

- [ ] `karpal-std` re-exports the four marker types, the three `St` traits, and `MonadTrans`;
      none of those paths changed, so it is unchanged and its tests pass.
- [ ] Any IA consumer that **constructs** a `ReaderTF`/`StateTF` value with `Box::new` must
      switch to `Rc::new` (§1).
- [ ] Any consumer that **annotates** the carrier as `Box<dyn Fn …>` should use `ReaderT` /
      `StateT` (§1).
- [ ] Consumers that only *consume* the transformers through the helper functions need no
      change.
