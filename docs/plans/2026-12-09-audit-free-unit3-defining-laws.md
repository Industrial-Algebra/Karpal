# Plan — karpal-free audit, unit 3: defining-law property tests for all 12 constructions (F8)

**Unit:** 3 · **Depends on:** unit 2 (`6c206b2`) · **Dispatch class:** Generation (deepseek) · **Followed by:** round 2 (convergence)
**Origin:** round 1's F8 (P2). Two scratch mutants passed **all 146 tests**: (a) `Free`'s `Roll` interpreter collects children, returns the last, **never applies `NT`**; (b) `panic!("AUDIT: ApNode never tested")` in `FreeAp`'s `ApNode::retract_node`. The reviewer's construction table showed the defining laws **hold** on a broad grid (Option/Vec/Result × 7 interpreters × depth ≥ 3) — the gap is the **suite** doesn't test them.

**Operator decision (2026-12-09):** defining-law properties for all 12 constructions.

## The doctrine

A **universal property quantifies over the interpreter.** A test with one interpreter on one instance doesn't establish it. Every property below runs over **≥ 2 instances × ≥ 2 interpreters** (natural transformations where the construction takes one; distinct extractors/continuations where it doesn't). And every property is **mutation-probed with the F8 mutants** — the ones that survived.

## Files

All 12 `karpal-free/src/*.rs` — **`law_tests` modules only** (add to existing or create). Zero library logic. One shared test-support module in `lib.rs` (`#[cfg(test)]`) for the interpreters.

## Test support (`lib.rs`, `#[cfg(test)] mod test_support`)

Define reusable natural transformations as `karpal_core::NaturalTransformation` impls (read `natural.rs` in core for the trait's exact shape — `type Src: HKT; type Tgt: HKT; fn transform<A>(fa: Src::Of<A>) -> Tgt::Of<A>` or similar — **adapt to the real signature**):
- `OptionToVec`: `Some(a) → vec![a]`, `None → vec![]`.
- `VecToFirst`: `v → v.first().cloned()` (Option).
- `VecReverse`: identity on `VecF`, reversed.
- `ResultToOption<E>`: `Ok(a) → Some(a)`, `Err(_) → None`.
- `OptionDropAll`: `Some(_) → None` (the F8 mutant's interpreter — **the one that catches an NT-ignoring `fold_map`**).
- `ResultFixErr`: `Result<A, i32> → Result<A, i32>` mapping every input to `Err(7)`.

Plus a `Free` program builder that produces a `chain` of **depth ≥ 3** with `lift_f` at the leaves (so `Roll` nesting is real): `fn program3(x: i32) -> Free<F, i32>` = `lift_f(fx).chain(|a| lift_f(g(a))).chain(|b| lift_f(h(b)))` — with the three lifted `F` values taken from a prop-generated `Option<i32>`/`Vec<i32>`/`Result<i32,i32>` so the leaves are *effectful* (None / empty / Err are in the generator's range).

## The 12 defining laws — as properties

Each: **name**, the **equation** in the crate's method names, the **instances × interpreters** it runs over.

1. **`yoneda`**: `lift(fa).lower() == fa` (roundtrip) · `fmap(y, h).lower() == F::fmap(y.lower(), h)` (lowering is natural). × `OptionF`, `VecF`, `ResultF<i32>`; × post-lowering NTs `OptionToVec`, `VecToFirst`.
2. **`coyoneda`**: same two equations, **plus** `lower_via(nt)` (if a `lower`/`run` taking an `NT` exists — read the API; Coyoneda is the free functor, so its defining law is "`lower` of a lifted `F` via `nt` equals `nt(fa)`"): `Coyoneda::lift(fa).lower_with(nt) == nt.transform(fa)` for `nt: OptionToVec`, `VecToFirst`.
3. **`lan`**: `Lan::new(hb, f).lower::<NT>() == f(nt(hb))` (the reviewer's stated specialization) × `OptionF`/`VecF`/`ResultF<i32>` sources × NTs `OptionToVec`, `VecReverse`, `ResultToOption`.
4. **`ran`**: `ran_fmap(r, h).run_ran(k) == r.run_ran(|a| k(h(a)))` (the stated mapping equation) × 3 instances × **pure and failing** `k`s (a `k` that returns `None`/`Err(7)` for some inputs).
5. **`density`**: `lift(ws, f).extract() == f(&ws)` (counit) × 3 instances × **2 extraction functions each** (e.g. for `VecF`: `|v| v.len()`, `|v| v.iter().sum()`). Plus the comonad laws already added in unit 1 (keep).
6. **`codensity`**: `c.chain(k).to_monad() == F::chain(c.to_monad(), |a| k(a).to_monad())` × `OptionF`/`VecF`/`ResultF<i32>` (as `Applicative + Chain`) × 2 continuations — **and** the documented fragment limit (unit 2's `codensity_cannot_hold_an_effect`, keep).
7. **`free`** — **the F8 headline**: `fold_map(p.chain(k)) == M::chain(fold_map(p), |a| fold_map(k(a)))` (interpreter commutes with bind) · `fold_map(lift_f(fa)) == nt(fa)` (lift preserved) · `fold_map(pure(a)) == M::pure(a)`. Over programs of depth ≥ 3 with effectful leaves × sources `OptionF`/`VecF`/`ResultF<i32>` × **interpreters `OptionToVec`, `OptionDropAll`, `VecToFirst`, `ResultToOption`, `ResultFixErr`** — each as the `NT` in `fold_map::<M, NT>`.
8. **`freer`**: same three equations for `Freer::fold_map` × same grid. (Unit 1's r1 table says it needs `F: Functor` — fine, all three sources are.)
9. **`free_ap`**: the rebuilt-interpretation route — `retract` after rebuilding each `lift_f` through `nt` equals `M::ap(nt(f), nt(a))` for an effectful function operand × `OptionF`/`VecF` × NTs. **The `ApNode` must be exercised by an effectful function operand** (the r1 finding: `ap_lift_lift` used a *pure* function and bypassed `ApNode`). Read `free_ap.rs` for how `ap` is shaped.
10. **`free_alt`**: unit 1's laws (keep) **plus** `retract` of `alt(lift_f(fa), lift_f(fb)) == F::alt(fa, fb)` for effectful `fa`/`fb` including `None`/empty × `OptionF`/`VecF`.
11. **`cofree`**: coiteration `unfold(s, u) == new(head, F::fmap(tail_seeds, |s'| unfold(s', u)))` observed via `extract` and `extend(…, extract)` at depths 0–3 × `OptionF`/`VecF`/`ResultF<i32>` × 2 seed functions. Finite only (unit 2's strictness doc).
12. **`day`**: `run_day(new(fb, gc, c)) == M::ap(M::fmap(nf(fb), curry(c)), ng(gc))` × `OptionF`/`VecF`/`ResultF<i32>` × **independent left/right NTs** (`OptionToVec` left, `VecToFirst` right, and vice versa).

## The mandatory mutation probes — the F8 mutants, in scratch under `/tmp`, `proptest-regressions/` cleared before each run, 3 runs each

- **M1 — `Free::fold_map`'s `Roll` branch never applies `NT`** (returns the last interpreted child). **Must fail** `free`'s bind-preservation and lift-preservation properties under `OptionDropAll` and `ResultFixErr` — the interpreters whose output differs from the input. Report which tests fail and the minimal input.
- **M2 — `panic!` in `FreeAp`'s `ApNode::retract_node`.** **Must fail** the `free_ap` property with an effectful function operand. Report.
- **M3 — `Lan::lower` ignores `f`** (returns `nt(hb)` directly). Must fail `lan`'s specialization.
- **M4 — `Day::run_day` swaps left/right NTs.** Must fail `day`'s property (this is why left/right must be *independent*).
- **M5 — `Coyoneda::lower` applies `f` twice** (`fmap(fb, |b| f(f(b)))`). Must fail `coyoneda`'s roundtrip.

A property that doesn't fail its mutant **proves nothing** — if one survives, STOP and report which, with the mutant; do not add a stronger mutant to make it fail.

## Constraints

- `law_tests` + one `#[cfg(test)] mod test_support` only. Zero library logic. No `git` mutations.
- Proptest strategies: effectful leaves in range (`any::<Option<i32>>()`, `prop::collection::vec(any::<i32>(), 0..4)`, `any::<Result<i32, i32>>()` with `Err` generated).
- `cargo fmt --all --check`; clippy all-targets 0; all three configs green; workspace ≥ 1374; discovery `--features lonis` 150.

## Completion (filtered)

```bash
rm -rf karpal-free/proptest-regressions
for c in "" "--no-default-features" "--no-default-features --features alloc"; do printf "%-44s" "$(echo free ${c:-(default)}:)"; cargo test -p karpal-free $c 2>&1 | grep -E '^test result' | awk '{p+=$4; f+=$6} END{print p, "passed,", f, "failed"}'; done
cargo clippy -p karpal-free --all-targets --all-features -- -D warnings 2>&1 | grep -cE '^error(\[|:)'
cargo fmt --all --check && echo FMT-OK
cargo test --workspace 2>&1 | grep -E '^test result' | awk '{p+=$4; f+=$6} END{print p, "passed,", f, "failed"}'
```

## Report

Files touched; **the 12-law table** (law → instances × interpreters → holds); **the 5 mutation results** (each: 3 runs, which tests failed, minimal input — or SURVIVED, stated plainly); per-config counts; any construction whose API couldn't express its defining law (say which and why — that's a finding, not a failure); ambiguities.
