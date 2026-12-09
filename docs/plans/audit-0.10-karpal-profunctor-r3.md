# Review Contract — Audit: `karpal-profunctor`, round 3 (convergence)

**Round:** 3 of ≤12 · **Dispatch class:** Review (floor gpt-6.1-sol) · **Record:** `report-only`
**Target:** `/home/lucien/working/industrial-algebra/Karpal`, branch `chore/audit-karpal-profunctor` at HEAD `697ac6a`. **This round scrutinizes unit 2** (`git show 697ac6a` — `strong.rs` + `traversing.rs`, doc comments + `law_tests` only). Cumulative: 12 files, +1237/−2 over develop.
**Settled — do NOT re-raise:** the instances are lawful (r1's 11 grid suites + r2's); the composition law is correct; `TaggedF`'s write-only claim; `FnP::wander` ignoring `get_all`; the coherence precondition's existence; r2's 30 ✓/~ tests not touched by unit 2.

## Purpose

Convergence. Unit 2 corrected the two false laws **from the reviewer's own probed forms**, and for the first time in this audit carried **verify-before-ship**: 11 equations × 2 instances × 3 inputs, all evaluated before any doc landed. This round checks (a) that those corrections are the *right* equations, not just *a* consistent pair, and (b) that the rewritten tests instantiate **exactly** the written equations — the R2-4 failure was a test asserting a specialization under a law's name.

## Claims under scrutiny (`697ac6a`)

- **U2-a (R2-1).** Strong unit coherence: `dimap(|a| (a, ()), |(b, ())| b, first(p)) == p`. **Derive** it from `first`'s type (`P<A,B> -> P<(A,C),(B,C)>`) and the Profunctor laws. Probe on `FnP` with a non-trivial `p` (`|a| a - 11`) and on `ForgetF<i32>`. Confirm the ForgetF reading in the doc ("reading `(a, ())` is reading `a`") is what the equation *reduces to*, not a different equation.
- **U2-b (R2-2).** Traversal identity per representation: `FnP` returns the structure unchanged; `ForgetF<i32>` on `[1,2]` yields `3`. **Probe both.** Then the adversarial question: the doc says "neither is a law of the trait in structural terms." Is there *any* representation-independent statement of traversal identity the trait could make? (E.g. in terms of `wander(get, mod, p)` commuting with something?) If yes, the doc is weaker than it could be — P3. If no, the doc is exactly right.
- **U2-c (R2-4) — the heart.** The dinaturality equation `lmap(|(a,c)| (a,h(c)), first_C(p)) == rmap(|(b,c)| (b,h(c)), first_C'(p))`. **Three checks:** (i) **is it the right law?** Derive: for a strong profunctor, `first` is a natural transformation `P[A,B] -> P[A×C, B×C]`; dinaturality in `C` says the two ways of extending `h: C -> C'` agree. Confirm the written equation is that. (ii) **does the test instantiate exactly it?** Read `fnp_first_untouched_context`: both sides use `h: i32 -> i32` (so `C = C' = i32`). Is the test, with `C = C'`, **still a non-trivial check** — i.e. are the two sides genuinely different compositions that could disagree? Construct a mutant where they DO disagree and the test catches it (beyond the context-zeroing one already probed — e.g. `first` that applies `h` itself: `|(a,c)| (pab(a), h(c))` — wait, `h` isn't in scope in `first`; find a mutant that breaks dinaturality but preserves context-preservation, if one exists; if the specialization at `C = C'` is all the type system lets you distinguish at `i32`, say so). (iii) **`fnp_first_preserves_context`** — is its comment honest that it's the `h = id` specialization?
- **U2-d (R2-3).** Both `wander_naturality` tests now have coherent RHS callbacks, **asserted** via a `RefCell` recording that `get_all∘f` equals the foci `modify_all` visits. **Read the recorded assertion** — does it actually compare the two enumerations, or does it compare one against a constant? Then: the `FnP` equation as instantiated is `rmap(fmap g, dimap(id, id, wander(get∘f, mod∘f, p)))` on the RHS (the implementer lifted `g` over `Vec`). Is that the correct naturality statement — or should `g` be applied *per focus* (inside `mod∘f`) rather than *per output structure*? Reason from the traversing law: `wander(get, mod, dimap(f, g, p)) == rmap(g, wander(get, mod, p))` is the usual form. Which does the test instantiate? If it's a different-but-valid equation, name it precisely; if it's the usual form with `g` lifted, confirm `fmap g = rmap(g)` for `Vec` as a functor.
- **U2-e (R2-5).** The composition bullet now defines `get''` and `mod''`. Confirm `fnp_traversal_composition` instantiates exactly `wander(get'', mod'', p) == wander(get, mod, wander(get', mod', p))` with those definitions (the implementer says the body already did). **Probe** the composed `mod''` on a case where the inner traversal visits zero foci in one branch and several in another — does the equation hold?
- **U2-f.** Verify-before-ship table: 11 equations, all ✓. **Re-run 4 of them independently** (one per finding) and confirm the printed values.

## Fresh pass (light — one small commit)

Anything in `697ac6a` that isn't what it claims. Especially: `use core::cell::RefCell;` in `traversing.rs`'s test module — is `core::cell::RefCell` available in the `no_std` configs the tests run under (the 6 bare tests don't include traversing, so probably moot — confirm). Did `cargo fmt` change anything semantic (it rewrapped long closures — confirm the expressions are identical)?

## Verification instructions

Read-only main tree (on the branch at `697ac6a`); scratch copies under `/tmp`. **Delete `proptest-regressions/` before every mutation run.** Gates: 56/6/56; clippy 0; `-D missing-docs` 0; fmt; workspace 1343; discovery `--features lonis` 150.

## Output format

Findings **P1/P2/P3**. U2-c needs the **derivation + the mutant result** (dinaturality-breaking-but-context-preserving mutant: exists? caught?). U2-d needs the **naturality form identified** precisely. **Convergence verdict** final line: `CONVERGED` (zero P1/P2) or `NOT CONVERGED` (list). Rule-7 footer.
