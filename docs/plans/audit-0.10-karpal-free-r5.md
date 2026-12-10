# Review Contract — Audit: `karpal-free`, round 5

**Round:** 5 of ≤12 · **Dispatch class:** Review (floor gpt-6.1-sol) · **Record:** `report-only`
**Target:** `/home/lucien/working/industrial-algebra/Karpal`, branch `chore/audit-karpal-free` at HEAD `9dc6627`. **Diff vs develop:** 34 files, +4432/−362 — 16 commits (as of `e38d1d5`, the unit-7 base; 32 files at this round's HEAD `9dc6627`).
**Settled — do NOT re-raise:** r1 F1–F12, r2 R2-1…9, r3 R3-1…5, r4 R4-1…4 as *findings* (all fixed — **verify the fixes**); F2/F5 as claim corrections by operator decision; the construction-table lawfulness grids; **Coyoneda/Lan/Day's "requires" wording** (verified in isolation — their structs declare no bound, so the stored object's default `'static` is the Functor block); the FreeAlt `iff` under "function-major, pairwise-distinguishable outputs" (4,096-shape grid, r4 A2); "active recursive positions" as the reading of "contains" for Cofree (r4 A3).

## The trajectory, and what it means for this round

| Round | Library-claim defects | Auditor-artifact defects |
|---|---|---|
| r2 | 6 P1 + 2 P2 | — |
| r3 | 1 P1 (book import) + 4 P2 (causes/boundaries) | — |
| r4 | **0** | 1 P1 + 2 P2 + 1 P3 (the guard, one sentence) |

The library's claims have been attacked four times and the last pass found nothing in them. **This round is two different jobs**, and the report must keep them separate:

**Job 1 — the library, one last time, with fresh eyes.** Not the fixes — the *whole* cumulative diff of `karpal-free/src/*.rs` as if r1–r4 had never happened. Four rounds have been spent on sentences that were *changed*; what about the sentences nobody touched because nobody flagged them? Read every public doc comment in the crate top to bottom. The failures this audit found had a shape: a universal (*forces, exactly when, only when, means, requires, always, never*) attached to a true observation, written from a model. **Grep every doc comment in `karpal-free/src` for those words. For each hit that is NOT one of the already-verified sentences above: what probe would falsify it, and does the code beneath survive that probe?** This is a census, not a sample — list every hit with its verdict.

**Job 2 — red-team the guard.** It is the newest, least-reviewed artifact, it was written to close a hole the auditor opened, and its own report claims eleven evasions closed. **Assume it has a hole and go looking.**

## Part A — Library census (Job 1)

- **A1 — the universal-claim census.** `grep -nE 'forces|exactly when|only when|iff|means|requires|always|never|every |cannot|must|guarantee' karpal-free/src/*.rs` restricted to `///` and `//!` lines. For **every** hit not in the settled list: (i) quote it; (ii) name the probe; (iii) run the probe or explain why it's a tautology/definition; (iv) verdict. **Table, every row.** Sentences in `#[cfg(test)]` commentary count too — they're read by maintainers.
- **A2 — the r1 construction table, re-derived from the CURRENT code.** The r1 reviewer's lawfulness grid (Option/Vec/Result × 7 interpreters × depth ≥ 3) predates four units of changes. Re-run **five** construction laws of your choosing against the current head — including `Free`/`Freer` `fold_map` bind-preservation with an interpreter that **reorders** (`VecReverse`) and one that **drops** (`OptionDropAll`), and `FreeAp`'s `retract` with an effectful function operand under `VecReverse`. Did unit 1's `FreeAlt` restructure and `Yoneda` rewrite stay lawful? Any P1 here is the most serious possible outcome of this round.
- **A3 — the CHANGELOG as a user reads it.** Read the `[Unreleased]` block cold. For each bullet: would a user upgrading from 0.9.1 know (a) what to change, (b) why, (c) whether their code breaks? The `Yoneda<F, A>` → `Yoneda<F, A, B>` bullet: find a realistic 0.9.1 usage the migration note does **not** cover (a `Yoneda` stored in a struct? returned from a function? a type alias?). Does `FreeAlt::ap`'s bullet tell a user the VecF ordering result they'd be surprised by?
- **A4 — the books' prose, not their code.** The runnable fences compile (guard). **The paragraphs around them** were edited in units 4–6 by three different passes. Read `book/src/reference/free-constructions.md` end to end as a reader meeting the crate for the first time. Internal contradictions between sections? A section that still says X while a later section says not-X? (The Japanese book: three sections, compared paragraph by paragraph to the English — the r3 reviewer found the JA Codensity paragraph repeating a since-corrected error; are there others?)

## Part B — Red-team the guard (Job 2)

Location: `karpal-free/tests/book_examples_sync.rs`, `karpal-free/book-examples.md`, `#[cfg(doctest)]` in `lib.rs`. Read the sync test's code first, then attack:

- **B1 — the extractor vs. real Markdown.** The fence parser is hand-written. Construct markdown that a real renderer treats as one fence and the parser treats as two (or vice versa): a fence body containing a line of three backticks inside an indented code span; a ` ```` ` (four-backtick) outer fence wrapping a ` ```rust ` inner; an info string with trailing whitespace (` ```rust ` + two spaces); ` ```RUST ` (uppercase); a fence that is never closed (EOF); CRLF throughout. For each: does the renderer see a runnable block that the guard does not compile? **A fence mdBook would highlight as Rust but the guard doesn't select is the hole.**
- **B2 — the copy is not the book.** The doctests compile `book-examples.md`; the sync test asserts `copy == union(selected(book))`. **Can they diverge in content while agreeing in count and in the sync test's equality?** What equality — byte-exact body? Normalized? If the sync test trims or normalizes, a difference the doctest *would* care about (a `# hidden` line, a trailing `\`) could pass. Probe: alter one character of whitespace **inside** a copied body only. Pass or fail? Is that the right answer?
- **B3 — `#[cfg(doctest)] #[doc = include_str!("../book-examples.md")] pub struct BookExamples;`** — a doctest per fence. (a) Do the 13 doctests **share a namespace / state**? (b) The JA example — does its body differ from the EN Coyoneda example only by comments? If two doctests are "the same program," does the guard's union collapse them (the r4 implementer says 13 distinct bodies — confirm). (c) `no_run` fences: rustdoc compiles but doesn't run. The book has none now; if one is added, the guard selects it — but does the **doctest** compile it (yes) and does the sync test's selection match rustdoc's? Add a `rust,no_run` fence in scratch: doctest compiles-and-skips-run, sync selects. Consistent?
- **B4 — the skip path.** In the tarball the test prints `skip: no book` and passes. **Is there a state where the book is present but the test still skips** — a path-permission error, a symlink to nowhere, a `CARGO_MANIFEST_DIR` that isn't the crate (a workspace member built from the root)? If the skip condition is `!exists()`, an **unreadable** file takes the biting path and fails with a confusing error — acceptable; but a *present-but-empty* file? Then `selected(book) == []`, `copy == 13`, the count check fails — good. Confirm by truncating the book to 0 bytes in scratch.
- **B5 — CI wiring.** **Answered by the orchestrator before dispatch:** `ci.yml` runs `cargo test --workspace` (line 30) — the guard's integration test and the doctests run in CI. **But the audit found a gate gap while checking:** the all-targets/all-features clippy and `-D missing-docs` steps carried the comment *"widen to --workspace as the 0.10 crate audit clears each crate"* and had been widened for core and algebra only — **never for profunctor** (closed three crates ago) or free. Four units reported "clippy 0, docs 0" from a local command CI did not run. Fixed in this commit: both steps now name core, algebra, profunctor, free. Verified: the exact CI commands pass (clippy 0; docs exit 0); the remaining workspace errors (38 optics, 19 arrow, 11 each recursion/proof/effect) are all in **unreached** crates — the forward schedule, not regressions. **Your job on B5:** (a) confirm the diff to `ci.yml` is exactly that widening and nothing else; (b) confirm no *other* workflow step has a stale per-crate list the audit should have widened (grep every `-p karpal-` in `.github/workflows/`); (c) confirm the 38/19/11/11/11 distribution is real (one `cargo doc --workspace` run) and that **zero** errors are in the four cleared crates.

## Part C — Housekeeping on the branch

- `git diff origin/develop --stat` (at `e38d1d5`): 34 files, 12 of them plan/contract files. Name every file and the finding that justifies it. Anything unexplained?
- The plans directory: 12 plan/contract files for this one crate audit. Are the **historical false statements** in r2/r3 contracts (the Option corner "must fail", the `Rc` premise, "`T: 'static` compiles") clearly marked as superseded, or could a future reader take them as current? (Not a code finding — a record-hygiene finding; P3 at most.)
- Two ancient stashes from Phase 15 / PR #44 era — pre-existing, not this branch's. Ignore.

## Verification

Read-only main tree at `9dc6627`; scratch under `/tmp`. Delete `proptest-regressions/` before every mutation; prove each mutation applied. **mdbook v0.5.3 is at `/nix/store/ggq22qzz6zqahpy8q3l2fgqzpk3v0zz1-mdbook-0.5.3/bin/mdbook`** — use it for B1's renderer-side truth. Gates: 239/6/236; doctests 15 + 1 compile_fail + 4 sync; clippy 0; `-D missing-docs` 0; fmt; workspace 1436; discovery-lonis 150; tarball `cargo test` green.

## Output

P1/P2/P3 with locations. **A1 needs the full census table.** **A2 needs the five re-derived laws with their interpreters.** **B1 needs the parser-vs-renderer table.** **B5 needs the CI grep's answer.** Keep Job 1 and Job 2 findings in separate sections. Final line: `CONVERGED` (zero P1/P2) or `NOT CONVERGED` (list). Rule-7 footer.
