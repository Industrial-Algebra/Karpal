# Review Contract — Audit: `karpal-algebra`, round 2 (convergence)

**Round:** 2 of ≤12 · **Dispatch class:** Review (floor gpt-6.1-sol) · **Record:** `report-only`
**Target:** `/home/lucien/working/industrial-algebra/Karpal`, branch `chore/audit-karpal-algebra` at HEAD `18f0578`. **Cumulative diff:** `git diff origin/develop...HEAD` — 4 commits (plans + units 1–3), 17 files, +1039/−52. Round 1 (`docs/plans/audit-0.10-karpal-algebra-r1.md`) found **7 P1 / 3 P2**; units 1–3 claim all ten fixed.
**Settled — do NOT re-raise:** the operator decisions — **integers wrap** (full-domain laws), **floats stay as approximate instances with every exception documented**. Whether floats *should* be instances is decided; whether the docs *tell the truth* about them is not.

## Purpose

Convergence. Three units, three different defect classes: **code totality** (unit 1), **law-doc truth** (unit 2), **test bite** (unit 3). This round verifies each claim by probe and then does the fresh pass that round 1 did — because round 1's fresh pass found 4 P1s my survey missed.

## Claims under scrutiny

### Unit 1 — totality (`8ae15cf`)
- **U1-a (F2/F3/F4).** `i16::MIN.invert() == i16::MIN`, `i16::MAX.add(1) == -32768`, `i16::MAX.mul(2) == -2`, `i16::MIN.negate() == i16::MIN`, `0i16.sub(i16::MIN) == i16::MIN` — all in **debug** (no panic). **Probe every signed type** `i8..i128` at `MIN` and `MAX` for `invert`, `negate`, `add(1)`, `mul(2)`, `sub(MIN)`. Report any panic or wrong value. Also **unsigned**: `u8::MAX.add(1) == 0`, `u8::MAX.mul(2) == 254` (wrapping must hold for the unsigned types too — they were in the same macro).
- **U1-b (F7).** `f64::from_bits(1).div(f64::from_bits(1)) == 1.0`; `0.0f64.div(f64::from_bits(1)) == 0.0`; same for `f32`. And `reciprocal` still `1.0 / self` (unchanged).
- **U1-c.** The float/instance split is complete: `grep -n 'f32\|f64' karpal-algebra/src/*.rs | grep -v test | grep -v approx` — every float impl line is either an `_approx` macro invocation or a hand-written `impl ... for f32/f64` with an `// Approximate` marker. **Report any float impl without a marker.**
- **U1-d.** `f64_div_is_mul_reciprocal` tolerance changed from absolute `1e-6` to relative `max(|l|,|r|)·1e-12`. **Is this a weakening?** Reason about it: at what magnitude does the new tolerance exceed the old? Are the test's inputs in that range? Is the *relative* form the correct one for a test comparing two roundings of the same quotient? Give a verdict with reasoning, not a hunch.

### Unit 2 — law docs (`0acf3db`)
- **U2-a (F1) — the Heyting block.** Read the corrected law list. For each stated law, **derive it from residuation** (`c ≤ a→b ⟺ a∧c ≤ b`) and the bounded-lattice laws — or mark it as *not derivable* (i.e. an independent axiom). The doc claims "every other law here follows from [residuation]" — **is that true of every bullet?** Distributivity in particular: is it a consequence of residuation in a lattice, or an independent requirement? (A Heyting algebra is a *residuated* bounded lattice; is distributivity automatic? Reason it through; if the doc overclaims, that's a P2.)
- **U2-b (F1).** The direction is `a ≤ a.neg().neg()`. Confirm `¬¬a ≤ a` appears **only** inside the sentence explaining it is NOT a law. Probe: `0i32.neg().neg() == i32::MAX` (the doc's counterexample) — run it.
- **U2-c (F5/F6).** The float caveat block — **every numeric claim must be true**. The implementer ran 16 expressions; you run them independently: `(MAX·2)·0.5 = inf`; `MAX·(2·0.5) = MAX`; `MAX·(2+-2) = 0.0`; `MAX·2 + MAX·-2 = NaN`; `INFINITY.combine(INFINITY.invert()) = NaN`; `from_bits(1).mul(from_bits(1).reciprocal()) = inf`; `NaN.join(NaN.meet(1.0)) = 1.0`; `(MAX.scale(2.0)).scale(0.5) = inf`; `MAX.scale(1.0) = MAX`. Report any that disagree.
- **U2-d.** Is the caveat block **on every float-bearing trait**? Floats implement: `Lattice`, `Semiring`, `Ring`, `Field`, `Group`, `AbelianGroup`, `Module`, `VectorSpace`. Check each has the block or an explicit pointer. Is there a float impl *anywhere* in the crate whose trait has neither?
- **U2-e (F9).** `-D missing-docs` exit 0. Spot-check 5 of the new method docs for **truth** (R6-2's lesson: a synopsis that contradicts the method). `invert`'s doc says "Integer instances wrap (`i16::MIN.invert() == i16::MIN`)" — true (U1-a). `join`'s says "max on ordered instances" — check `impl Lattice for i32` actually uses `max`. The crate doc's `# Features` claims all instances are available in every configuration — verify: do any impls carry a `#[cfg(feature)]`? (`grep -n 'cfg(feature' karpal-algebra/src`.)

### Unit 3 — tests (`18f0578`)
- **U3-a (F8) — the corner strategy bites.** Re-run round 1's surviving mutant yourself: `implies` returns `bottom()` when `a == MIN+1 && b == MAX`. **Three runs at default cases** — all must fail in `residuation`. Report the minimal inputs. Then the **adversarial** question: construct a mutant that is wrong at a corner **not in the 7-element list** (e.g. `a == MIN+2`, or `a == MAX-2`) — does `corner_or_any` catch it in 3 runs? (It may not — corners are injected, interior values are uniform. Report honestly; this bounds what the strategy proves.)
- **U3-b.** The double-negation pin test: `0i16.neg().neg() <= 0` is asserted **false**. Confirm it's `false` and that the test's comment explains *why* pinning a law's failure is correct (it's pinning non-Boolean-ness).
- **U3-c.** `int_corners!` is a `const &'static [T]` — **verify it compiles in all three configs** (the implementer said `vec!` is unavailable in no_std — is `alloc` not enough? `vec!` needs `alloc::vec!` import; with `--features alloc` it would be available — was avoiding it a choice for the `no-default-features` config? Confirm which config actually lacks `vec!`).
- **U3-d (F10).** clippy `--all-targets --all-features -D warnings` on `-p karpal-core -p karpal-algebra` → 0. Confirm no lint was *allowed* rather than fixed: `grep -rn '#\[allow' karpal-algebra/src` — the implementer added `#[allow(dead_code)]` on unused corner strategies and `#[allow(non_snake_case)]` on one test name. Are those acceptable (test-only, scoped) or should the unused strategies be deleted / the test renamed? Give a verdict.
- **U3-e.** CI diff: the three steps extended with `-p karpal-algebra`, nothing removed, `-D missing-docs` present, YAML valid.

## Fresh pass — the real job

Round 1's fresh pass found F3, F4, F5, F6, F7 — five of seven P1s — that the orchestrator's survey missed. **Do the same against the fixed code.** Over all 10 modules and the cumulative diff:
- Any **instance** still unlawful for its trait on a corner grid (now including `MIN`/`MAX` for every integer type, since wrapping made those reachable).
- Any **doc statement** false about the code beneath it — including the *new* docs (units 2's text was verified by the implementer; verify it independently).
- The `Module`/`VectorSpace` instances — round 1 said their float laws fail at overflow (now documented). Do their **integer** instances (if any — check) satisfy the four stated laws on the corner grid? `module.rs:15`'s doc was just written — is it true?
- Tuple instances (`(A, B)`) — round 1 assessed them structurally. With wrapping, do tuple `Group`/`Ring` instances now hold at `MIN` coordinatewise? One probe.
- Anything in the **three test-support ambiguities** the implementer resolved (`items_after_test_module` placement, `pub(crate) use` re-export, the two `#[allow]`s) that is a smell rather than a choice.

## Verification instructions

Read-only main tree (on the branch at `18f0578`); scratch copies under `/tmp`. A scratch crate depending on `karpal-algebra` by path is the fastest harness for the corner probes. Gates: 81/81/81; clippy 0; `-D missing-docs` 0; fmt; workspace 1281; discovery `--features lonis` 150.

## Output format

Findings **P1/P2/P3**, `remediation` vs `carryover`, `file:line`, reproduction, fix. U2-a needs the **derivation table** (law → derived from residuation / independent axiom / not derivable). U3-a needs the **mutant table** (mutant → runs failed of 3 → minimal input). U1-d needs the **tolerance verdict with reasoning**. **Convergence verdict** final line: `CONVERGED` (zero P1/P2) or `NOT CONVERGED` (list). Rule-7 footer.
