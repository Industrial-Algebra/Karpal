# Mutation record — karpal-free unit 3, the three "relative" mutants (M3′, M4′, M5′)

**Why this file exists:** the unit-3 contract named five mutants (M1–M5). Three (M3, M4, M5) are **ill-typed as literally stated** — the API forbids them — and the implementer substituted type-correct *relatives*, described only in its report. Round 2's reviewer rightly asked for the exact definitions. **Reconstructed and re-verified by the orchestrator on 2026-12-09 against HEAD `93aae0f`**, using the implementer's intact scratch harness (`/tmp/karpal-mut`: `pristine/`, `scratch/`, `probe.sh`, `reset.sh`). `proptest-regressions/` deleted before every run.

## Why the literal forms are ill-typed (a fact about the API, not a suite gap)

| Mutant | Why it cannot exist |
|---|---|
| **M3** `Lan::lower` ignores `f` | `A` is reachable **only** through `self.extract_fn`'s application. Dropping `f` leaves no term of type `A`. |
| **M4** `Day::run_day` swaps the two NTs | `NF: NT<F, M>` and `NG: NT<G, M>` — swapping them is `E0308` unless `F = G`, and then a swap of natural NTs commutes with the cartesian product (observationally vacuous). |
| **M5** `Coyoneda::lower` applies `f` twice | `f: Fn(B) -> A`; `f(f(b))` needs `B = A` (`E0308`). With a `B: From<A>` bound the suite stops compiling (3 call sites are `String`↔`i32`). And `f∘f = id` on the roundtrip, so its target would be vacuous anyway. |

## The relatives — exact source edits, each **killed 3/3**

### M3′ — `Lan::lower` applies `NT`, discards the result, returns `A::default()`
`karpal-free/src/lan.rs`:
```rust
    pub fn lower<NT: NaturalTransformation<H, G>>(self) -> A
    where
        A: Default, // MUTANT M3'
    {
        let _ = NT::transform(self.source); // MUTANT M3': applies NT, discards it
        A::default()
    }
```
**Result:** `cargo test -p karpal-free --lib lan` → `FAILED. 4 passed; 8 failed` ×3 runs. Minimal inputs `hb = Some(…)`, `hb = []`, `hb = Err(…)`. (Unit 3's properties: 8 failing, up from the implementer's 4 at unit-3 time — the suite grew.)

### M4′ — `Day::run_day` swaps the *roles*: curry over the right (`C`), apply the left (`B`)
`karpal-free/src/day.rs`, in `run_day`:
```rust
        let combine = Rc::new(self.combine);
        // MUTANT M4': roles swapped — curry over the RIGHT (C), apply the LEFT (B)
        let m_curried: M::Of<Box<dyn Fn(B) -> A>> =
            M::fmap(m_c, move |c: C| -> Box<dyn Fn(B) -> A> {
                let combine = combine.clone();
                Box::new(move |b: B| combine(b.clone(), c.clone()))
            });
        M::ap(m_curried, m_b)
```
**Result:** `--lib day` → `FAILED. 13 passed; 2 failed` ×3 runs. Failing: `run_day_law_two_independent_vec_interpreters`, `swapping_the_left_and_right_interpreters_changes_the_result`. (The implementer's minimal input: `fb=[0,0], gc=[0,0,1]` → `[0,0,1,1]` vs `[0,1,0,1]`.)

### M5′ — `Coyoneda::lower` never applies `f` (maps a constant `A::default()`)
`karpal-free/src/coyoneda.rs`:
```rust
    pub fn lower(self) -> F::Of<A>
    where
        F: Functor,
        A: Default, // MUTANT M5'
    {
        let _ = self.f; // MUTANT M5': never applies f
        F::fmap(self.fb, |_| A::default())
    }
```
**Result:** `--lib coyoneda` → `FAILED. 2 passed; 12 failed` ×3 runs.

## Re-running (the harness)
```sh
cd /tmp/karpal-mut && bash reset.sh                       # pristine → scratch
# apply one of the edits above to scratch/karpal-free/src/<file>
for i in 1 2 3; do rm -rf scratch/karpal-free/proptest-regressions; (cd scratch && cargo test -p karpal-free --lib <filter> 2>&1 | grep -E '^test result'); done
bash reset.sh
```
`scratch/` is a full workspace copy; `pristine/` holds `free.rs, free_ap.rs, lan.rs, day.rs, coyoneda.rs` at `93aae0f`.

## M1 and M2 (the F8 originals — not reconstructed; verified in unit 3 by the implementer, 3/3 each)
- **M1** `Free::fold_map`'s `Roll` branch collects children, returns the last, never applies `NT` (needed scratch-only `F: Foldable` + `A: Default`). Killed 3/3 — 4 tests.
- **M2** `panic!("AUDIT: ApNode never tested")` in `FreeAp`'s `ApNode::retract_node`. Killed 3/3 — and **all 14 pre-existing `free_ap::tests` pass under it** (r1's blind spot, reproduced).
