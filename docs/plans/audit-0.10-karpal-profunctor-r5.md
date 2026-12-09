# Review Contract — Audit: `karpal-profunctor`, round 5 (convergence)

**Round:** 5 of ≤12 · **Dispatch class:** Review (floor gpt-6.1-sol) · **Record:** `report-only`
**Target:** `/home/lucien/working/industrial-algebra/Karpal`, branch `chore/audit-karpal-profunctor` at HEAD `a4e7f68`. **This round scrutinizes the round-4 fixes only** (`git show a4e7f68` — `strong.rs` one type argument; `traversing.rs` one doc bullet). Rounds 1–4 are settled: the instances are lawful; all 17 laws derived and probed except where noted below; the coherence precondition; all 56 tests.
**Settled — do NOT re-raise:** dinaturality's context types (fixed r3, verified r4 with the swap probe on both instances); the `h = id` relabel; every other law bullet (r4's mathematical pass found no other reversal-shaped ambiguity).

## Claims under scrutiny (`a4e7f68`)

- **U4-a (R4-P2).** `strong.rs:158`: `lmap::<(i32, i32), (i32, i32), (i32, i16)>`. **Confirm the three type args are `A = (i32,i32)`, `B = (i32,i32)`, `C = (i32,i16)`** against `lmap`'s signature `fn lmap<A, B, C>(f: impl Fn(C) -> A, pab: P<A,B>) -> P<C,B>` — i.e. the left composite is `lmap(id×h, first_{C'}(p))` with `first_{C'}(p) : P<(i32,i32),(i32,i32)>` and the result `P<(i32,i16),(i32,i32)>`. Then confirm the **right** composite `rmap::<(i32,i16), (i32,i16), (i32,i32)>` is `rmap(id×h, first_C(p))` with `first_C(p) : P<(i32,i16),(i32,i16)>` → `P<(i32,i16),(i32,i32)>`. Both sides must now be the **same** `P<A×C, B×C'>`. Write the typing of each side out.
- **U4-b.** Did the fix change behavior? (`ForgetF` erases `B`, so the assertion outcome is identical — confirm it passes AND that this is a *description* fix, not a *behavior* one, by checking the test's assertions are byte-identical to r3's.) The swap probe must still fail E0308 — run it once more.
- **U4-c (R4-P3).** `traversing.rs` naturality bullet: `wander(get, mod, dimap(f, g, p)) == rmap(fmap g, wander(get ∘ f, mod ∘ f, p))` with `(get ∘ f)(s)` and `(mod ∘ f)(s, k) = mod(s, |a| k(f(a)))` defined. **Confirm `fnp_wander_naturality` instantiates EXACTLY this** — read the test body: is its LHS `wander(get, mod, dimap(f, g, p))` and RHS `rmap(fmap g, wander(get∘f, mod∘f, p))` with those exact callback definitions? Name any deviation. Then **probe the equation yourself** on `FnP` with a traversal where `f` is non-injective (e.g. `f = |a| a % 3`) — does it still hold? (It should: naturality doesn't need injectivity. If it fails, the written form is wrong.)
- **U4-d.** The bullet says "the `FnP` test instantiates exactly this; `ForgetF`'s reading drops the unobservable `rmap(fmap g)`." Is that an accurate description of `forget_wander_naturality`? Read it.

## Fresh pass (minimal — two hunks)

Anything in `a4e7f68` that isn't what it claims. Then stop. The crate has been reviewed four times; do not re-survey.

## Verification instructions

Read-only main tree (on the branch at `a4e7f68`); scratch copies under `/tmp`. Gates: 56/6/56; clippy 0; `-D missing-docs` 0; fmt; workspace 1343; discovery `--features lonis` 150.

## Output format

Findings **P1/P2/P3**. U4-a needs the **typing of both sides**. U4-c needs the **test-vs-bullet alignment** and the **non-injective probe result**. **Convergence verdict** final line: `CONVERGED` (zero P1/P2) or `NOT CONVERGED` (list). Rule-7 footer.
