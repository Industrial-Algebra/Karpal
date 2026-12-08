# Review Contract — Audit: `karpal-core` v0.9.1, round 3 (convergence round)

**Round:** 3 of ≤12 · **Dispatch class:** Review (floor gpt-6.1-sol) · **Record:** `report-only`; orchestrating session posts dispositions to PR #184.
**Target:** `/home/lucien/working/industrial-algebra/Karpal`, branch `chore/audit-karpal-core` at HEAD `121c579`. **Cumulative diff:** `git diff origin/develop...HEAD` — 17 files, +1271/−21 (units 1, 2, 3 + plan contracts).
**Settled — do NOT re-raise without new evidence (new reproduction or changed line):**

| Finding | Disposition |
|---|---|
| F1, F2, F3 (round 1) | Fixed `4175993` |
| F4 (round 1) | Fixed `01ffb31` + `121c579` |
| F5, F6, F7, F8 | **Deferred** — units 4/5 (docs, no_std tests, gates). Still open; not this round's target, but a *new* observation about them is in scope |
| F9 | Deferred — Phase 17-C1 |
| F10 | Advisory |
| R2-1 | Fixed `121c579` — orchestrator re-ran the reviewer's exact mutation: now **2 tests red** (was 0) |
| R2-2 | Fixed `121c579` — doc inverted a second time by the author; now states Ok=apply/Err=resolved |
| R2-3 | Fixed `121c579` — successor in reduced domain; boundary test |
| R2-4 | Fixed `121c579` — signed-zero doc corrected |
| R2-5 | Record corrected |

## Purpose

**Convergence test.** Round 3 passes if it posts zero P1/P2. Its primary scrutiny target is **unit 3** (`121c579`) — the fixes for round 2. Its secondary target: the sampling weaknesses round 2 *recorded but did not flag* — judge whether any of them is actually a P2 (a wrong impl could survive) rather than a P3 (test is weaker than ideal but still catches realistic bugs).

## Claims under scrutiny (verbatim from `121c579`)

- **U3-a (R2-1).** "Callbacks return generated nonempty tails (n ∈ 1..4) and the reviewer's exact probe is pinned." Verify: (i) `chain.rs::nonempty_vec_associativity_law` and `monad.rs::nonempty_vec_left_identity_law` callbacks build `NonEmptyVec::new(h, vec![…])` with tail length ≥ 1; (ii) `nonempty_vec_chain_concatenates_returned_tails` asserts `head == 1` AND `tail == vec![2]`; (iii) **re-run the round-2 mutation** (in a scratch copy under `/tmp`): discard returned tails in `NonEmptyVecF::chain` — confirm ≥ 2 failures. Then **run one different mutation**: make `chain` keep only the *first* element of each returned tail (`.take(1)` instead of `.extend`) — do the associativity and left-identity laws catch a *partial* tail loss, or only total loss?
- **U3-b (R2-3).** "`g = pick_fn((idx + 1) % 3)` … successor is a different function." Verify `pick_fn_successor_is_distinct_at_i32_max` asserts `f(0) != g(0)` AND that all three call sites use the reduced form. Is there any `k` for which `(k.rem_euclid(3)) as u8 + 1` could overflow before the `% 3`? (`rem_euclid` returns `0..=2`, so `(idx+1) ≤ 3` fits `u8` — confirm, and confirm `(3 % 3) == 0` wraps as intended.)
- **U3-c (R2-2).** Selective doc now: "Identity (resolved): `select(fmap(x, Err), f) == x`" and "Application: `select(fmap(x, Ok), f) == fmap(x, f)`." Verify BOTH against the impl for `x = Some(3)` and `x = None`, by reading `selective.rs:28–39` and by a scratch probe if needed. Also: is "Application" actually a *law* of Selective functors or a consequence of this specific encoding? If it's encoding-specific, the doc should say so — judge.
- **U3-d (R2-4).** "`0.0 + (-0.0) == -0.0` is `true`; `0.0 + (-0.0)` is `+0.0`." Verify both claims numerically in a scratch probe.
- **U3-e.** No impl, trait, or non-targeted doc line changed in `121c579`: `git show 121c579 --stat` and `git show 121c579 -- karpal-core/src/selective.rs karpal-core/src/semigroup.rs | grep '^[+-]' | grep -v '///'` must be empty.

## Secondary target — the recorded sampling weaknesses (judge severity)

Round 2 recorded these without flagging. For each, **decide: P3 (weaker than ideal, still a realistic-bug guard) or P2 (a plausible wrong impl survives)** — and if P2, supply the surviving mutation:

1. **Functor composition samples are translations** (`f = +k`, `g = ×2` or `-1`): round 2 says they commute, so reversed application order is undetectable by `fmap(x, g∘f) == fmap(fmap(x, f), g)`. Construct the mutation `fmap(fmap(x, f), g)` vs a wrongly-ordered impl — does any Functor test fail?
2. **Result Chain callbacks always succeed**: a mutation where `chain` mis-handles `Err` *produced by the callback* (not the input) — does any test catch it?
3. **EnvF callbacks ignore the environment**: a mutation where `EnvF::extend` corrupts the environment component — does any test catch it?

## Verification instructions

- Read-only in the main tree. Scratch copies under `/tmp` for mutations (`cp -r karpal-core /tmp/core-r3 && cargo test --manifest-path /tmp/core-r3/Cargo.toml -p karpal-core`).
- Run: `cargo test -p karpal-core` (expect 335), `cargo clippy -p karpal-core --all-features --all-targets -- -D warnings 2>&1 | grep -cE '^error(\[|:)'` (expect 33, none in lines added by `121c579`), `RUSTDOCFLAGS='-W missing-docs' cargo doc -p karpal-core --no-deps 2>&1 | grep -cE 'warning: (missing|unresolved)'` (expect 79), `cargo build -p karpal-core --no-default-features`.
- Fresh pass over the cumulative diff for anything rounds 1–2 missed.

## Output format

Findings tagged **P1/P2/P3**, `remediation` vs `carryover`, with `file:line`, exact reproduction, suggested fix. For the three sampling weaknesses: explicit P2-or-P3 verdict each, with the mutation result that justifies it. **Convergence verdict** as the final line: `CONVERGED` (zero P1/P2) or `NOT CONVERGED` (list outstanding). Rule-7 footer.
