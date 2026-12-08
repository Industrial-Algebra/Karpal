# Review Contract — Audit: `karpal-core` v0.9.1, round 2

**Round:** 2 of ≤12 · **Dispatch class:** Review (floor gpt-6.1-sol) · **Record:** PR #184 (`chore/audit-karpal-core` → `develop`) — this is `report-only` for the moment; findings steer back and the orchestrating session posts them as inline PR comments with dispositions.
**Target:** `/home/lucien/working/industrial-algebra/Karpal`, branch `chore/audit-karpal-core` at HEAD `01ffb31`. **Cumulative diff under review:** `git diff origin/develop...HEAD` — 15 files, +985/−21: units 1 and 2 of the remediation plus their plan contracts under `docs/plans/`.
**Settled from round 1 — do NOT re-raise** (dispositions recorded on PR #184; new evidence means a new reproduction or a changed line, not disagreement):

| Round-1 finding | Disposition |
|---|---|
| F1 (P1) float Semigroup non-associative | **Fixed** `4175993` — operator decision: floats kept with documented caveat; counterexample pinned as test |
| F2 (P1) `i32::MAX.combine(1)` panics; law test called `wrapping_add` | **Fixed** `4175993` — integers wrap; tests exercise `combine`; boundary test verified red-before-green |
| F3 (P2) Selective doc says `Right`, impl resolves `Err` | **Fixed** `4175993` |
| F4 (P2) law tests only Option/Result/Vec | **Fixed** `01ffb31` — 33 property tests, unit 2 (this round's primary scrutiny target) |
| F5 (P2) Functor/Traversable/Adjunction law docs | **Deferred** — unit 3 |
| F6 (P2) `--no-default-features` test build 188 errors | **Deferred** — unit 4 |
| F7 (P2) zero crate docs, 79 missing-doc | **Deferred** — unit 3 |
| F8 (P2) all-targets clippy 32 errors; CI gates missing | **Deferred** — unit 4 |
| F9 (P2) 33/35 traits no bundle path | **Deferred** — Phase 17-C1 worklist |
| F10 (P3) Foldable consistency definitional | **Advisory**, recorded |

## Purpose

Round 2 scrutinizes the **remediation itself**: are units 1 and 2 correct, complete against their contracts, and free of the defect classes generation introduces (silently weakened specs, vacuous tests, author-side contract errors)? Then a fresh pass over the **unchanged** surface for anything round 1 missed.

## Claims under scrutiny (verbatim from the commits)

- **U1-a.** "`i32::MAX.combine(1) == i32::MIN` and `i32::MIN.combine(-1) == i32::MAX`" — integer instances are `wrapping_add` for all 10 integer types. Verify the macro list is exactly `i8,i16,i32,i64,i128,u8,u16,u32,u64,u128` and that **no** integer type was dropped or duplicated.
- **U1-b.** "f32/f64 satisfy the Semigroup laws only approximately" — the doc caveat on `impl_additive_semigroup_approx!` claims `(1e20 + -1e20) + 3.0 == 3.0` while `1e20 + (-1e20 + 3.0) == 0.0`, AND claims the identity law "`0.0 + x == x` holds for all finite `x`; fails for `-0.0` versus `0.0` only in sign." **Attack the second half**: under Rust's `==`, `-0.0 == 0.0` is `true`, so `0.0 + (-0.0) == -0.0` is `true` by `==`. Is the hedge wrong (the identity law does NOT fail), and if so is the doc stating a falsehood?
- **U1-c.** `Sum<T>`/`Product<T>` are now closed enumerations over primitives (ints wrapping, floats plain). Verify `Sum` and `Product` have **identical** derive lines (`Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash`) — round-2 author-side catch: a plan contract briefly dropped three derives from `Sum`; confirm the revert was complete and `Product` was never touched.
- **U1-d.** Selective's rewritten doc states `Left = Err`, `Right = Ok`, identity `select(fmap(x, Ok), f) == x`. Verify against the impl in `selective.rs` and the test at the `option_identity`-style fn: does the implementation *actually* satisfy `select(fmap(x, Ok), f) == x` for `x = Some(v)` and `x = None`? Both cases.
- **U2-a.** "33 property tests … every test exercises the actual trait method … with nontrivial function samples." **This is the primary target.** For each of the 8 files, pick at least 2 new tests and answer: (i) does both sides of the asserted equality route through the real trait method, or does one side compute the expected value by a parallel/hand-written path that mirrors the impl (definitional)? (ii) could the function samples make a wrong impl pass (e.g. `f == g`, or a constant function on one side)? Name any test that fails (i) or (ii).
- **U2-b.** "`pick_fn(k)` yields three distinct affine functions, `f ≠ g` by construction (`k` vs `k+1`)." Verify: `pick_fn(k)` and `pick_fn(k.wrapping_add(1))` — are they **always** distinct across `k.rem_euclid(3) ∈ {0,1,2}`? (0→1, 1→2, 2→0: all distinct — confirm, and confirm the three functions are pairwise non-equal as functions on `i32`, not just as closures.)
- **U2-c.** The `EnvF` tests use `EnvF::<i32>::Of<T> = (i32, T)` and call `EnvF::<i32>::extend(w, f)` with `f: Fn(&(i32, A)) -> B`. Verify the Extend associativity test's right-hand side `f(&EnvF::extend(*w, g))` is type-correct AND is the correct instantiation of the law (the closure receives the extended env — mirror `extend.rs`'s trait doc). Is the EnvF Extend instance *actually* associative for env-sensitive `f`, or does `(E, A)` with `E` fixed make associativity trivially true? If trivially true, say so — a trivially-true law test is still a regression guard but should not be counted as a witness of non-trivial structure.
- **U2-d.** ResultF tests "over both branches": verify the generators actually produce `Err` cases (not `Ok`-only via a `.prop_map` that can't yield `Err`). Cite the generator.
- **U2-e.** "`#[cfg(any(feature = "std", feature = "alloc"))]` gates consistent with the instance" — verify every `NonEmptyVecF`/`VecF` new test carries the same gate the instance uses, and that `cargo build -p karpal-core --no-default-features` still passes (it should — tests aren't compiled by `build`).

## Verification instructions

- Work **read-only in the main tree** (the branch is checked out there): no file modifications, no `git` state changes. Use `git diff origin/develop...HEAD`, `cargo test -p karpal-core`, `cargo clippy -p karpal-core --all-features --all-targets -- -D warnings 2>&1 | grep -c '^error'` (expect 33 — all pre-existing; any hit inside a line range added by `01ffb31` is a finding).
- **Mutation check (do it):** the orchestrator ran two — `NonEmptyVec::extend` dropping its last suffix → 4 red; `VecF::ap` reversing order → 4 red. Run **one different mutation of your choosing** on a unit-2-covered instance (e.g. `ResultF::chain` returning `Err` on `Ok`, or `IdentityF::pure` applying a function, or `EnvF::extend` dropping the env) — in a **scratch copy** (`cp -r karpal-core /tmp/core-mut && patch there && cargo test --manifest-path /tmp/core-mut/Cargo.toml` or equivalent; do not modify the repo). Report which new tests caught it, or report that none did (a finding).
- Run `RUSTDOCFLAGS='-W missing-docs' cargo doc -p karpal-core --no-deps 2>&1 | grep -c warning` — expect the round-1 baseline (79) plus/minus zero: units 1–2 added doc comments, not public items; any increase is a finding.
- Fresh pass: anything in the cumulative diff that round 1's checklist would have flagged and didn't.

## Output format

Findings tagged **P1/P2/P3**, each with `file:line`, exact reproduction, suggested fix. Tag each as `remediation` (defect in units 1–2) or `carryover` (pre-existing, round 1 missed it). For U2-a, include the per-test (i)/(ii) table for the 16 tests you examined. Rule-7 footer: *ambiguities I resolved and how*.
