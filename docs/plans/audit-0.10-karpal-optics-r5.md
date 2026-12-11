# Review Contract — Audit: `karpal-optics`, round 5

**Round:** 5 of ≤12 · **Dispatch class:** Review (floor gpt-6.1-sol) · **Record:** PR #189 (`chore/audit-karpal-optics` → `develop`). **The orchestrator posts this round's report to the PR as one comment, verbatim.** Recording your findings on the PR as inline comments and a summary review, as the reviewer-agent directive requires, is also expected; say in the report which you posted.

**Target:** `/home/lucien/working/industrial-algebra/Karpal`, branch `chore/audit-karpal-optics` at **`6e2a927`**, plus one docs-only commit (this file, `karpal-profunctor/README.md`, the migration row 3b, mutants record §13.8 item 24). Diff that commit; it changes no code. Diff base: `develop` at `7bbd428` (`karpal-optics` 0.9.1). **Do not modify the original checkout**; work in `/tmp` copies under the repository's pinned nightly, with `export SSH_AUTH_SOCK=/run/user/1000/gcr/ssh` for `gh`.

**Numbers (orchestrator-measured, each with the command that produced it — re-measure them):** `karpal-optics` **267** = 195 lib + 34 guard + **38 doctests** (35 in `book-examples.md`, from 12 pages, + 2 on `Lens` + 1 `compile_fail`) (`cargo test -p karpal-optics`) · workspace **1,679** / 0 failed / 12 ignored / 75 suites (`cargo test --workspace --all-features`; **1,664** at `bd7285f`) · discovery + lonis 150 · packaged suite **267** against the **published** `karpal-core` 0.9.1.

---

## What four rounds have shown about this crate's record

**Twenty-three orchestrator errors** (mutants record §13.5, §13.8). The compiled facts have held; what fails is the prose around them, and — new in round 4 — **instruments that report green with nothing behind them**: a doctest probe whose three bodies were empty; a gate script that passed `-q` to an mdBook that rejects it and counted the argument error as `1` warning; a workspace total carried for three rounds and listed by two parties, measured by none; a classification arm with zero instances that could not have compiled its own match; `assert_eq!` on `()`.

So for round 5 the first question about any green result in this record is **what would it have printed if the thing it checks were absent**.

---

## Part A — verify every round-4 disposition against the tree

Round 4: report (verbatim) 7607165372, triage + addendum **7607175161** on PR #189. Findings **R4-1 … R4-5**, fixed in `320181f`; three of the orchestrator's own (mutants record §13.8), fixed in `6e2a927`. **A "fixed" that is not fixed is P1.**

**A.1 (R4-1) The import boundary.** `UNSUPPORTED_IN_EXAMPLES` in `karpal-optics/tests/book_examples_sync.rs` refuses three constructs — `${`, `#[path`, `include!` — on every runnable fence of every guarded page, and discovery keeps a page carrying one so that it can be refused. The rule is now stated as a **convention**, and the list as *not* a proof of completeness.
 - **Find a fourth route, or show why there is none, for this crate's doctest dependency set** (`karpal_optics`, `karpal-core`, `karpal-profunctor`; dev: `proptest`, `pulldown-cmark` 0.13 and 0.10). Already refuted by compile probe, re-check if you doubt them: `karpal_\u{6f}ptics` (rustc rejects `\u{…}` in a path), `# [path` (rejected), a bare `mod x;` (cannot be declared inside a doctest's block). Not yet tried: a re-export through any *direct* dependency (round 4 found only `karpal-std`, which this crate does not depend on — re-verify), an attribute that pulls items in, anything a doctest can do that a normal crate cannot.
 - **Scope of the refusal.** It fires on *every* runnable fence of a guarded page, optics or not: a `karpal_core` example using `include!` on `examples/basic.md` would be refused by the optics guard. Is that the right scope, or over-reach? What happens on a non-optics page with such a fence (it is kept only if the fence carries a needle — verify).
 - **False positives by design:** a fence whose *string literal* contains `${`. None exists today; decide whether refusing is right and whether the message says what to do.
 - **The needle spellings:** are there parsings of `${`, `#[path`, `include!` the substring test misses (comments between tokens, raw strings, nested macros)?

**A.2 (R4-2) The walk cannot go quiet.** Paths are `Path`s end to end; `read_dir`, entry and resolve failures are returned and fail the guard; symlinked directories are followed with a canonical-identity cycle check and `MAX_DEPTH = 64`.
 - Re-run the reviewer's three reproductions (mode-000 directory; `bad-\xff.md`; non-UTF-8 bytes) — each must **fail**, naming what it could not read.
 - Attack the new machinery: a cycle the canonical check misses; a directory deeper than 64; the "vanished between the walk and the read" branch; a `README.md` that is a directory; a crate directory that cannot be listed; running as root (the test prints a skip — is the skip itself fail-open?).
 - **The checkout/package discriminator for README discovery is "a book root exists".** Attack it: a package unpacked *inside* a checkout; a sparse checkout; `cargo package`'s own layout. Must nothing beside the crate ever be walked in a package, and must every checkout be walked?
 - **Windows** was not certified. Say what you could and could not test.

**A.3 (R4-3) The corrected reason.** `put_get_only_violator`'s comment now claims only: *`S = A` finite, setter ignoring the source, GetPut ⟹ PutGet*. **Check the proof** (injection + surjection between finite sets of equal size → inverse → PutGet). `put_get_only_shapes`: is `SimpleLens<bool, u8>` with the truncating setter law-tested **exhaustively** (2 × 256 × 256) as claimed, and is the parity lens (`(s & 1) | (b & !1)`) total and correctly characterised ("PutGet fails whenever the parities differ")? Is there any other sentence in the crate, the books or the migration document that equates "simple" with `S = A`?

**A.4 (R4-4, and the sweep it triggered) Total fixtures.** `put_put_only_violator` wraps; corners asserted at `0`, `1`, `MAX − 1`, `MAX`. `fold::BadMonoid` is `a.wrapping_mul(b).wrapping_add(1)`, documented as non-associative (`abc + c + 1` vs `abc + a + 1`) with `0` not an identity. The `Setter` composition violator wraps all three operations.
 - Verify each algebraic claim, by proof and by exhaustive small cases.
 - **Read every teeth fixture again** (`*_violator`, `*_only`, the `law_teeth` modules, the `scope_*` witnesses) for arithmetic that can leave its declared domain, and for a universal claim ("holds", "total") not backed by a corner in the same test. A fourth one is a finding against the sweep.

**A.5 (R4-5)** The guard header's two stages: does each sentence match the code?

**A.6 (Orchestrator's own) The README walk.** `readme_pages_under`: workspace README, then every crate README one directory below the root, only when a book root exists. `GuardPaths::label`: `README.md` is the crate's; `README.md (workspace root)` is the front page's; everything else is its root-relative path.
 - The front page's third optics example **did not build** (`c.ceo.clone()` on a `Person` without `Clone`, since `10fbfbb`, 2026-03-04) and is fixed with `#[derive(Clone)]`. Is that the right fix (a lawful lens either way — is the getter `|c: &Company| c.ceo.clone()` lawful? is `set` `|c, ceo| Company { ceo, ..c }`?), and are all three front-page examples lawful optics as written?
 - Are the other READMEs now walked free of optics claims that the new API makes false? (`grep` optic names across `karpal-*/README.md`; read what you find.)
 - Copy: **35** bodies from **12** pages. Does the regenerator reproduce `book-examples.md` byte-for-byte? Does `include_str!` of the real copy contain no indented code block?

**A.7 (Orchestrator's own) The umbrella arm.** `reaches_optics_through_std` recognises `karpal_std` + an optic name; `check` **refuses** it, because this crate has no `karpal-std` dependency. `karpal_std::karpal_optics` no longer counts as naming the crate.
 - Is refusing right, or should `karpal-std` be a dev-dependency (a dev-cycle: `karpal-std` depends on this crate)? What would that cost the packaged suite (it would resolve **published** `karpal-std` 0.9.1, whose optics is the published 0.9.1 — not the crate under test)?
 - Is the forwarded count right — **74** runnable fences in the two books use `karpal_std` (37 per language), compiled by no test in the repository? Count them yourself, with a script. The first number written was 62, eyeballed.

---

## Part B — every sentence written in round 4, as a mathematician and as a reader

Everything below was written in rounds 4a/4b. Read it against the tree, not the diff.

 - `karpal-optics/tests/book_examples_sync.rs`: the module header (every claim: convention, boundary, walk, READMEs, two stages, fail-closed, packaged marker), `is_optics_example`, `names_the_crate_directly`, `reaches_optics_through_std`, `UNSUPPORTED_IN_EXAMPLES`, `markdown_pages_under`, `readme_pages_under`, `keep_page`, `GuardPaths::label`, `render_copy`, and every failure message (does each one tell the reader what to do, and is each true?).
 - `karpal-optics/book-examples.md`: the header (it ships in the package).
 - `karpal-optics/src/lens.rs`: the PutGet witness comment, `put_get_only_shapes`, `put_put_only_violator` and its test; `fold.rs` `BadMonoid`; `setter.rs` composition violator.
 - `README.md` (workspace): the three optics examples and the prose around them.
 - `docs/MIGRATION-0.10-karpal-optics.md` rows 4 and 5.
 - `docs/plans/audit-0.10-karpal-optics-mutants.md`: §12.2 and §12.4 corrections, **all of §13**. **Every number in §13 — count it with a script.** Two were wrong when first written ("forty guard attacks"; "62 fences").
 - PR comments 7607165372 (the round-4 report, verbatim) and **7607175161** (triage + addendum); commit messages `320181f`, `6e2a927`.

**Japanese:** no Japanese book text changed in round 4. Confirm that by diff (`git diff 8ebb804 6e2a927 -- book-ja book`), and re-open only if something did.

---

## Part C — laws, examples, lattice: confirm nothing regressed

The production code changed in exactly three places this round (`fold.rs`, `lens.rs`, `setter.rs` — test modules and doc comments only). Confirm `git diff bd7285f 6e2a927 -- karpal-optics/src` against that; `git diff 320181f 6e2a927 -- karpal-optics/src` is empty. The 32 previously compiled bodies are unchanged; 3 are new (front page). Read all 35 as a mathematician: lawful optics, correct assertions, total callbacks.

---

## Part D — mutants

At least **six** in code not mutated before, each run separately, compiled failures not counted as kills:

 - `names_the_crate_directly` without the `karpal_std::karpal_optics` exclusion · `reaches_optics_through_std` returning `false` unconditionally (the refusal becomes dead — which test notices?) · `readme_pages_under` skipping the workspace README · returning without the book-root check (walks in a package) · `label` returning `README.md` for both READMEs · `MAX_DEPTH` → 0 · the canonical-identity check removed (needs a cycle fixture) · `indented_code` returning empty · the `0b` refusal loop reduced to the first page.
 - `put_put_only_violator` with `+ 1` restored (must be killed at a corner — by which assertion?) · `BadMonoid` with checked arithmetic · the Setter violator with checked arithmetic · `put_get_only_shapes` with the truncating setter's `== 1` changed.
 - State, for each survivor, what blind spot it documents.

---

## Part E — documents, whole

Guard header against code, claim by claim. Copy header. Mutants record §13, number by number. Migration rows 4–5. **The workspace README, whole**: its optics sections and the family table — anything else there false on the new API? The crate README and the discovery concept are unchanged since round 2 (confirm by diff).

---

## Part F — downstream and CI

CI at `6e2a927` (query the full SHA). The five-of-seventeen comments in `.github/workflows/ci.yml`. Other crates' READMEs: optics claims (`grep` the fourteen names across `karpal-*/README.md`). The orchestrator's pass found one false (`karpal-profunctor`, fixed) and left `karpal-recursion`'s "Fold" (a recursion-scheme verb, not the optic) and `karpal-std`'s family list; re-check both readings. `karpal-discovery`'s concept `optic` (unchanged since round 2). Orlando: unchanged.

---

## What the orchestrator believes but has not verified

 - (a) No fourth route to the crate without its name exists for this doctest dependency set.
 - (b) The refusal's scope — every runnable fence of a guarded page — is the right one.
 - (c) "A book root exists" is a sound checkout/package discriminator for the README walk.
 - (d) The conditional in A.3 is a theorem; `put_get_only_shapes` is exhaustive where it says so.
 - (e) No teeth fixture with a universal claim remains non-total.
 - (f) `#[derive(Clone)]` is the right fix for the front page, and all three front-page examples are lawful.
 - (g) Refusing the umbrella form is better than a `karpal-std` dev-dependency.
 - (h) 74 umbrella-form book fences are compiled by no test in the repository.
 - (i) Every number in mutants record §13 and in the triage 7607175161 is right. (Two were wrong when first written.)

Attack (a)–(i) first.

---

## Convergence and conduct

 - **Convergence is zero P1 and zero P2.** P3s do not block; fix them anyway. Severities: **P1** a false mathematical, categorical, or public claim, or a guard/claim mismatch; **P2** invalid evidence for a true claim, or a test that does not test what it says; **P3** stale or unclear prose.
 - Reproduce every finding before filing it; give the reproduction (command, input, observed vs expected). For anything about what compiles: **compile it**.
 - **A green result is evidence only if it would have been red.** For every gate you re-measure, say what it would print with the checked thing removed.
 - Evidence under `/tmp/optics-r5-evidence/`: report as `report.md` — verdict line, findings table (id, severity, title, location, reproduction, requested fix), exact reproductions, Parts A–F, mutant table, re-measured numbers vs this contract, and an **ambiguity footer** listing how you read each ambiguous term and what you did not certify. The orchestrator posts it verbatim and carries the footer into the triage.
 - Do not modify the original checkout; remove temporary source and package trees after capturing evidence.
