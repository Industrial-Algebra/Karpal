# Review Contract — Audit: `karpal-core`, round 6 (convergence)

**Round:** 6 of ≤12 · **Dispatch class:** Review (floor gpt-6.1-sol) · **Record:** `report-only`
**Target:** `/home/lucien/working/industrial-algebra/Karpal`, branch `chore/audit-karpal-core` at HEAD `e98371e`. **This round scrutinizes unit 7** (`git show e98371e`) — the fixes for round 5's 2 P1 + 5 P2. Cumulative diff vs develop: 8 commits, units 1–7.
**Settled — do NOT re-raise:** F1–F4, R2-*, R3-*, R4-1, and (now claimed fixed) R5-1…R5-7. F9 → Phase 17-C1; F10 advisory.

## Purpose

Convergence. Unit 7 is the second attempt at the law docs (unit 5's first attempt produced ill-typed laws). The round's job is to **confirm the laws now typecheck as described** and that the gate/feature/test fixes do what they claim.

## Claims under scrutiny (verbatim from `e98371e`)

- **U7-a (R5-1).** Traversable laws: composition "for `f : A -> G<B>` and `g : B -> H<C>`, let `G ∘ H` be the applicative composition … both sides have type `G<H<t::Of<C>>>`"; naturality "for an applicative natural transformation `η : G -> H` … both sides `H<t::Of<B>>`"; a parenthetical states `ComposeF` is `Functor`-only (no `Applicative`). **Verify each claim by probe** (scratch under `/tmp`, crate by path):
  1. `ComposeF` has no `Applicative` impl — `grep -n 'impl.*for ComposeF' karpal-core/src/compose.rs`.
  2. Write the composition law for a composite effect you construct locally (`Option ∘ Result<_, i32>` with a hand-written `Applicative`), `Self = VecF`, concrete `f`/`g` — both sides must typecheck AND be equal on a sample.
  3. Write the naturality law for a concrete `η` (e.g. `Option → Result<_, i32>` via `ok_or`) — typecheck AND equal.
  4. Is the identity law still correct and still consistent with the other two (i.e. is this a coherent law set, or three unrelated equations)?
- **U7-b (R5-2).** ProfunctorAdjunction laws with explicit `F(h)`/`U(h)` actions. Read the new block. Does the implementer's claim hold — "`ProfunctorFunctor` exposes only `Applied`, not the morphism action, so these cannot be written as `impl Trait` arguments"? Confirm by reading the trait. Are the four stated identities (two triangles, two naturality squares) the correct ones for a profunctor adjunction? Reason from the hom-set bijection `Hom(F P, Q) ≅ Hom(P, U Q)`.
- **U7-c (R5-3).** Features list: every named type ungated. The implementer grepped each; **spot-check 5 of them yourself** (`ComposeF`, `ResultBF`, `Sum`, `EnvF`, `TupleF`) — no `#[cfg(any(feature = "std", feature = "alloc"))]` on the definition or its re-export.
- **U7-d (R5-4).** `result_pure` / `result_fmap_ok` ungated with `u8`; no_std count **198**. Verify counts for all three configs. Check no *other* change slipped into `applicative.rs`/`functor.rs` (the dead `String` import removal is the only permitted extra).
- **U7-e (R5-5).** CI step is `RUSTDOCFLAGS='-D warnings -D missing-docs'`. **Prove the gate bites**: scratch copy, add `pub fn r6_probe() {}`, run the exact command → must exit non-zero. Then run the exact command on the clean tree → must exit **0** (the implementer reports the 42 cargo manifest lints don't fail it — confirm the exit code, not the warning count).
- **U7-f (R5-6, R5-7).** `Alt::alt` doc now instance-dependent (Option/Result left-biased; Vec/NonEmptyVec concatenate) — verify `OptionF::alt(Some(1), Some(2)) == Some(1)` AND `VecF::alt(vec![1], vec![2]) == vec![1,2]`. `invmap` doc no longer requires inverse — verify the covariant instance ignoring `g` is described as lawful.

## Fresh pass

Anything six rounds missed in the cumulative diff. In particular: the **crate doc's `# Laws` paragraph** claims "Property tests for each instance live in the trait's module under `law_tests`" — is that true for every trait that has law tests, or do some use `mod tests`? (A false claim about where tests live is a P3.)

## Verification instructions

Read-only in the main tree; scratch copies under `/tmp` for probes. Gates: 336 / 198 / 336; clippy all-targets 0; `-D missing-docs` exit 0; fmt; no_std workspace gate; `cargo test --workspace` 1263.

## Output format

Findings **P1/P2/P3**, `remediation` vs `carryover`. For U7-a: the three probes' typecheck results and the coherence judgment. **Convergence verdict** final line: `CONVERGED` or `NOT CONVERGED` (list). Rule-7 footer.
