# Review Contract — Audit: `karpal-profunctor`, round 2 (convergence)

**Round:** 2 of ≤12 · **Dispatch class:** Review (floor gpt-6.1-sol) · **Record:** `report-only`
**Target:** `/home/lucien/working/industrial-algebra/Karpal`, branch `chore/audit-karpal-profunctor` at HEAD `de53224`. **Diff vs develop:** 10 files, +982/−2 — one unit (`docs/plans/2026-12-09-audit-profunctor-unit1-laws-coherence-nostd-docs.md`), **doc comments + test code only**.
**Settled — do NOT re-raise:** the composition law is correct as documented; the composition proptest is not a tautology; `TaggedF`'s write-only claim holds in its optic sense; `FnP::wander` ignoring `get_all` is lawful for coherent traversals; the instances are lawful (round 1's 11 grid suites).

## Purpose

Convergence. Unit 1 added ~980 lines of **laws and their tests** in one pass. The risk in that shape is the algebra audit's R5-1 lesson: **a law statement that is false** — and its mirror, **a property test that asserts a different equation than the law it's named for**. This round checks both, law by law, test by test.

## Claims under scrutiny

### U1-a — every written law is TRUE (the heart)
The `# Laws` blocks on `Strong`, `Choice`, `Traversing` were written verbatim from round 1's derivation. **Verify each bullet independently** by (i) deriving it from the typeclass definition and (ii) probing it on `FnP`, `ForgetF<i32>`, `TaggedF` where the instance exists. Specific bullets to attack:
- Strong "the untouched context is untouched" — as written it's a *dinaturality* statement. Is the exact equation in the doc the right one? (Two functions composed in two orders.) Write it out in pointfree form and confirm the two sides are genuinely the same function for a lawful `first`, and **not** the same for an unlawful one (mutation).
- Strong "unit coherence" — `first(p)(a, ())` then re-pair with `()`: is this `p` for `ForgetF`? (ForgetF's `P<A,B> = Box<dyn Fn(A) -> R>` — `first(p)` on `(A, ())` is `p(a)`, re-pairing is the identity on `R`. Confirm the law is meaningful for a read-only profunctor.)
- Choice "the untouched branch is untouched" — the doc says this is **per representation** (FnP passes `Err(h(c))`; ForgetF returns `R::empty()`; TaggedF constructs `Ok`). Is "untouched" even the right word for ForgetF/TaggedF, where the branch is *replaced*, not passed? Is the doc honest, or does it paper over a representation difference with a shared label? Verdict with reasoning.
- Traversing "strength/choice compatibility" — "`wander` over the one-element product traversal equals `first(p)`": for `FnP`, `wander(|s| vec![(s, c)], …)` — is there actually a one-element product traversal whose `wander` IS `first`? Write it and confirm.
- Traversing "traversal composition" — the doc says nesting `wander` over composed traversals equals `wander` over the composition. Is this law **stated precisely enough to be tested**, or is it a slogan? If it's a slogan, that's a P3 (vague law) — say so.

### U1-b — every `*_corner`/law test asserts the equation its name claims
List every proptest added (32) with a one-line statement of what it actually asserts, and mark ✓ (matches the law) / ✗ (asserts something else) / ~ (degenerate form — e.g. ForgetF's "read-only reading" of a write-shaped law, per the implementer's ambiguity #2). **A test named `fnp_first_untouched_context` that doesn't test the untouched-context law is worse than no test.** For the `~` ones: is the degenerate reading *documented in the test* (the implementer says each has a rationale comment) and is it the *right* degenerate reading?

### U1-c — the mutation results
The implementer reported all three of the contract's literal mutations are **ill-typed** (generic over `A`/`B`/`C`), and used `core::mem::zeroed` stand-ins. **Confirm the ill-typedness** (try to compile the literal mutations yourself — if one DOES typecheck, the implementer's report is wrong). Then confirm the three stand-in mutations fail the named tests, **cache cleared before each run**, 3 runs each. Report the table.

### U1-d — F3 no_std
`--no-default-features`: **6 pass**. Which 6? Confirm they're the non-allocating tests (TaggedF's 4 + 2 new TaggedF Choice laws). Is `tagged_phantom_a_verification` correctly gated — it only *names* `String`/`Vec`; could it be rewritten with allocation-free types (`Box`? no — `&str`? `'static`?) to run bare? Verdict: is the gate a choice or a necessity?

### U1-e — F4 docs true?
The crate doc's `# Features` claims "with neither feature, only `TaggedF` is usable — it allocates nothing." **Probe**: `cargo build -p karpal-profunctor --no-default-features` then use `TaggedF` in a scratch `no_std` binary — does it link? Do `FnP`/`ForgetF` *fail* without alloc (they `Box`)? Spot-check 5 method docs for truth.

### U1-f — the two `#[allow]`s
`#![allow(clippy::ptr_arg)]` on traversing's `law_tests` — the implementer says `wander`'s callback is `Fn(&S) -> Vec<A>` with `S: Sized`, so clippy's `&[i32]` suggestion can't typecheck. Confirm. Any other `#[allow]` added?

## Fresh pass

Over the cumulative diff (one unit): anything the implementer's 7 ambiguities papered over. Especially #3 (ForgetF's naturality "encoded" a certain way — is the encoding lawful, or does it test a tautology?) and #2 (the degenerate readings). The crate's *code* was cleared in round 1 — don't re-survey it; survey the **new prose and the new tests**.

## Verification instructions

Read-only main tree (on the branch at `de53224`); scratch copies under `/tmp`. **Delete `proptest-regressions/` before every mutation run.** Gates: 55/6/55; clippy 0; `-D missing-docs` 0; fmt; workspace 1342; discovery `--features lonis` 150.

## Output format

Findings **P1/P2/P3**. U1-a needs the **law table** (bullet → derived? → holds on which instances → any that is false or vague). U1-b needs the **32-test table** (name → asserts → ✓/✗/~). U1-c needs the **mutation table**. **Convergence verdict** final line: `CONVERGED` (zero P1/P2) or `NOT CONVERGED` (list). Rule-7 footer.
