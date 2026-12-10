# Plan — karpal-free audit, unit 5: round-3 findings (R3-1 … R3-5)

**Unit:** 5 · **Depends on:** `f11f790` (code at `5595aeb`) · **Dispatch class:** Generation (deepseek) · **Followed by:** round 4
**Origin:** `audit-0.10-karpal-free-r3.md` — 1 P1 / 4 P2. **All reproduced by the orchestrator** (evidence in each section).

## The doctrine of this unit — round 3's lesson

Rounds 2 and 3 falsified **eleven** claims. The last five were not observations — they were **causes and boundaries attached to true observations**: "the trait object *forces* `'static`" (false: delete the struct bound and it compiles), "*exactly when* every branch yields ≤ 1 element" (false: a two-element branch can still agree), "*only when* `F::Of<T>` is strict in `T`" (false: `PhantomData` isn't strict and has no children), "*means* storing an `F`-effect" (false: the continuation consumes an `A`).

So for this unit, beyond *compile the claim*:

1. **A causal claim needs a probe that would FAIL if the cause were removed.** "X forces Y" → delete X, see whether Y still holds. If it does, X wasn't the cause.
2. **A boundary claim ("exactly when", "only when", "iff") needs a search for a counterexample on BOTH sides** — something inside the claimed boundary that fails, and something outside that succeeds. Report both searches. If you can't produce an iff, write a **sufficient** condition and say it's sufficient.
3. **Prefer the weaker true statement.** "Each branch ≤ 1 element is sufficient" is true; "exactly when" was false. Write the true one.
4. **Verify the mutation is present before trusting a mutant's result.** (`grep -c MUTANT` → ≥ 1, *then* build.) A no-op edit produced a false "✅ reproduced" this round.

## Files

`karpal-free/src/{yoneda,codensity,density,cofree,free_alt,free_ap,freer,ran}.rs`, `karpal-free/README.md`, `CHANGELOG.md`, `book/src/reference/free-constructions.md`, `book-ja/src/reference/free-constructions.md`. **Zero library logic. Zero test changes** except one added (R3-3 witness).

---

## R3-1 (P1) — published Ran example doesn't compile

**Verified.** `book/src/reference/free-constructions.md:557` imports `karpal_free::ran_fmap`; `lib.rs` re-exports only `{Ran, RanMapped}`.
**Fix:** `use karpal_free::{Ran, ran::ran_fmap};` (`ran` is a `pub mod` — legal for users). Verified: compiles, asserts `Some(84)`.
**Also:** the Japanese book has no Ran example (0 sites) — confirm, don't assume. **And add a guard so this can't recur:** a workspace test that extracts every ` ```rust ` fence from `book/src/reference/free-constructions.md` that starts with `use karpal_` (i.e. runnable examples, not schematics) and compiles each as a `#[rustify]`/`trybuild`-style check — OR, lighter and with no new dependency: a `tests/book_examples.rs` in `karpal-free` that includes each runnable example via `include_str!` + `#[doc = include_str!]` in a hidden `mod` with `#[cfg(doctest)]`. Pick whichever compiles all **12 runnable** blocks the reviewer identified (lines 64, 139, 241, 355, 449, 511, 556, 647, 719, 797, 905, 1022) and fails if any stops compiling. If neither approach is clean, say so and add the 12 as explicit `include_str!` doctests under a `#[cfg(doctest)]` module in `lib.rs`. **The runnable examples in a published book must be compiled by CI.**

## R3-2 (P2) — "the trait object forces `A: 'static`" is false

**Verified by the removal probe.** With **only** `A: 'static` deleted from `pub struct Yoneda<…, A: 'static, …>` (the `Box<dyn Fn(B) -> A>` field untouched), `type Of<T> = Yoneda<OptionF, T, i32>` with unbounded `T` **compiles, exit 0**. The trait object forces nothing. **The explicit struct bound is the entire cause.**

**Fix — five marker notes** (`YonedaF`, `CodensityF`, `FreeApF`, `FreerF`, `FreeAltF`; `DensityF`'s phrasing differs — check it) and the book's design note (line ~1051):
- Replace the causal paragraph with: *"`Yoneda<F, A, B>` declares `A: 'static` on the type parameter itself (so its stored closure and `F::Of<B>` can be held behind a `dyn`/boxed boundary without a lifetime parameter). `HKT::Of<T>` is unbounded, so a marker threading `T` through `A` must promise more than the trait asks — E0276 from outside, E0310 from inside.*" **Do NOT say the boxed `Fn` forces it.** If you want to say why the bound is *there*, say what it *buys* (no lifetime parameter on the type) — that's a design statement, true by inspection of the struct's parameter list, not a causal claim about trait objects.
- **For each of the six, do the removal probe yourself** (delete only `A: 'static` from the struct; build the unbounded marker). Record exit code per construction. If any construction still fails with the bound removed, *that* one may have a trait-object cause — report it separately; do not generalize.
- **A sentence about `Density` specifically:** its stored object is `dyn DensityDyn<W, A>`, not a boxed `Fn` — the note must name the right thing, and still must not claim it *forces* the bound unless your removal probe for Density shows it does.

## R3-3 (P2) — FreeAlt's "exactly when" boundary

**Verified.** `f=[[10]]`, `a=[[1,2]]` → folded `[11,12]` == per-branch `[11,12]`, with a two-element branch. The reviewer's 729-case grid gives the real boundary (function-major `(i,j)` expansion, distinguishable outputs): agreement **iff** every function branch has ≤ 1 function **or** at most one argument branch is nonempty.

**Fix (doc):**
- Replace "only when each branch yields ≤ 1 element" with the weaker-true statement first: *"Singleton branches are a **sufficient** condition for the per-branch equation."*
- Then the exact ordering boundary, as the reviewer stated it, labelled as **about ordering with distinguishable outputs**: *"More precisely (function-major expansion, distinguishable outputs), the two orders agree iff every function branch holds one function, or at most one argument branch is nonempty. Argument branches may be any length."*
- Add the `[[10]]`/`[[1,2]]` witness as a **test** (`ap_singleton_function_branch_agrees_with_per_branch_expansion_over_a_long_argument_branch`) — asserts equality for this case (the case the old text excluded).
- `CHANGELOG.md:13,18` and the English book carry the same boundary — fix all three.

## R3-4 (P2) — Cofree's "only when `F::Of<T>` is strict in `T`"

**Verified.** `struct Phantom; type Of<T> = PhantomData<T>` — `Cofree::<Phantom, i32>::new(1, PhantomData)` builds; `F` is not strict in `T`; there are no children. And a **diverging** thunk: the node builds and `head` is `7`; invoking the tail times out.

**Fix (doc):** delete "strict in `T`". Say what the code does:
- *"`tail` is an eager `Box<F::Of<Cofree<F, A>>>`: every child position that `F::Of` **contains** is materialized when the node is built."*
- *`OptionF`/`VecF`: each `Some`/element is a child → finite trees, provided the seed terminates.*
- *`IdentityF`: no finite inhabitant (E0308).*
- *Arbitrary `F`: what `F::Of<Cofree<…>>` **does with** `Cofree` is up to `F`. `PhantomData<T>` discards it — no children. A thunk (`fn() -> T`) **defers** it — an infinite branch can be **built** (the tail is never forced) but observing it at depth `n` requires `n` productive steps; a thunk that diverges builds and yields `head`, and hangs on `tail`.*
- **No "strict", no "only when".** "Finite" is a property of how `F` uses its argument *and* of the seed's termination — state both.

## R3-5 (P2) — "the eliminator requires storing an `F`-effect"

**Verified by reading `run_ran`.** The continuation is `A → F R`: it **consumes an `A`**, produces `F R`. Anything with an `A` can answer it — the book's own `SimpleRan(i32)` does `k(self.0)`.

**Fix (doc, `codensity.rs` + both books):** keep the *true* restriction and drop the false reason:
- True: *"This `Codensity` has no constructor that introduces an `F` effect (`pure`/`fmap`/`chain` only), so `to_monad` always yields `F::pure(a)` and `Codensity<OptionF, A>` cannot stand for `None`."*
- Drop: *"Answering it means handing the caller's continuation an `F` value, so the value would have to store an `F`-effect."* False — the continuation takes an `A`.
- If you explain the relationship to `Ran F F`, say only what's verified: the eliminator *type* is the `G = H = F` instance of `run_ran` (A3 ✔), and this type does not *implement* `Ran` — **check whether it could** (`impl Ran<F, F> for Codensity<F, A>` with `run_ran` = the Cayley/`.to_monad()`-style loop — does the representation support it? Try to write it in scratch). If it compiles and is lawful, that's a **finding** (a missing instance), not a doc fix — report it, don't add it.

---

## Constraints

- Doc comments, README, CHANGELOG, both books; **one new test** (R3-3 witness) and **one new CI guard** (R3-1 book examples). Nothing else.
- Every causal claim: removal probe, exit code recorded. Every boundary: counterexample search on both sides, recorded. Every "✅": preceded by proof the edit applied.
- No git mutations. fmt; clippy all-targets 0; `-D missing-docs` 0; three configs; workspace ≥ 1418; discovery-lonis 150; both `mdbook build`s clean (**`mdbook` may be unavailable — if so, say so; don't fake it**).

## Completion (filtered)

```bash
rm -rf karpal-free/proptest-regressions
grep -rn "originates in the representation\|forces \`A: 'static\`\|only when each branch\|is itself strict in" karpal-free/src karpal-free/README.md CHANGELOG.md book/src book-ja/src | wc -l   # → 0
grep -rn "store an \`F\`-effect\|handing the caller's continuation an \`F\`" karpal-free/src book/src book-ja/src | wc -l   # → 0
grep -n 'use karpal_free::{Ran, ran_fmap}' book/src/reference/free-constructions.md | wc -l   # → 0
for c in "" "--no-default-features" "--no-default-features --features alloc"; do printf "%-28s" "free ${c:-(default)}:"; cargo test -p karpal-free $c 2>&1 | grep -E '^test result' | awk '{p+=$4; f+=$6} END{print p, "passed,", f, "failed"}'; done
cargo clippy -p karpal-free --all-targets --all-features -- -D warnings 2>&1 | grep -cE '^error(\[|:)'
RUSTDOCFLAGS='-D warnings -D missing-docs' cargo doc -p karpal-free --no-deps >/dev/null 2>&1; echo "docs exit $?"
cargo fmt --all --check && echo FMT-OK
command -v mdbook >/dev/null && (mdbook build 2>&1 | grep -ciE 'error|warn'; mdbook build book-ja 2>&1 | grep -ciE 'error|warn') || echo "mdbook unavailable — book fences compiled by the new CI guard instead"
```

## Report

Per finding: before/after text; **the probe** (command + exit code) that would have failed if the new text were false; for R3-2 the **six-row removal-probe table** (construction → exit code with `A: 'static` deleted); for R3-3 the two-sided counterexample search; for R3-5 the `impl Ran for Codensity` attempt (compiles? lawful? → finding or not); the R3-1 CI guard's design and the 12 blocks it covers; ambiguities.
