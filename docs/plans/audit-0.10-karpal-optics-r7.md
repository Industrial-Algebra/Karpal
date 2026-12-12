# Review Contract — Audit: `karpal-optics`, round 7

**Round:** 7 of ≤12 · **Dispatch class:** Review (floor gpt-6.1-sol) · **Record:** PR #189 (`chore/audit-karpal-optics` → `develop`). **The orchestrator posts this round's report to the PR as one comment, verbatim.** Recording your findings on the PR as inline comments and a summary review, as the reviewer-agent directive requires, is also expected; say in the report which you posted.

**Target:** `/home/lucien/working/industrial-algebra/Karpal`, branch `chore/audit-karpal-optics` at the **docs-only commit that adds this file** (mutants record §15, migration row 4, this file), whose code is **`c97ee6a`** — `3c81545` (round-6 fixes) + four commits of the orchestrator's own findings, `01a526d`, `209ac75`, `fbe3bc5`, `c97ee6a`. Diff that docs commit; it changes no code. Diff base: `develop` at `7bbd428` (`karpal-optics` 0.9.1). **Do not modify the original checkout**; work in `/tmp` copies under `/tmp/optics-r7-evidence/` and remove source and package trees after capturing evidence.

**Numbers (orchestrator-measured, each with the command that produced it — re-measure them):** `karpal-optics` **283** = 196 lib + 49 guard + **38 doctests** (35 in `book-examples.md`, from 12 pages, + 2 on `Lens` + 1 `compile_fail`) (`cargo test -p karpal-optics`) · workspace **1,695** / 0 failed / 12 ignored / 75 suites (`cargo test --workspace --all-features`) · discovery + lonis **150** (`cargo test -p karpal-discovery --features lonis`) · packaged suite **283**, three times: packages built from this tree with `[package.metadata.karpal] workspace = "…"`, with `.workspace` in the description, and plain, each unpacked beside a known optics page and the workspace README (`cargo test -p karpal-optics` in each) · both books by a regex fence counter over every `.md` under `book/src` and `book-ja/src`: **667** runnable `rust` fences, **0** containing the word `mod`, the word `include`, or `path =`, **1** containing `$` · **two toolchains.** `rust-toolchain.toml` is a floating `nightly`; the orchestrator's was `1.101.0-nightly (0abfedbc7 2026-10-02)`; CI's is `1.102.0-nightly (e25a27c33 2026-12-10)`. Since round 6 the orchestrator has CI's version line installed as `nightly-2026-12-10` (`1.102.0-nightly (4d56d8a17 2026-12-09)` — same line, a different build) and runs both before every push. CI, full-SHA queries: `3c81545` two CI + Verification `success`; `01a526d` **two CI `failure`** (one lint the older local nightly did not have) + Verification `success`; `209ac75` three `success`; `fbe3bc5` three `success`; `c97ee6a` three `success`.

---

## What six rounds have shown about this crate's record

**Thirty-eight orchestrator errors** (mutants record §13.5, §13.8, §14.8, §15.6, §15.9, §15.10, §15.11). The compiled facts have held in every round. What fails is the prose; then instruments that report green with nothing behind them; then fixes that close the reported hole and open its mirror image (rounds 5, 6, and — between rounds — twice more); and in round 6 three new kinds: **a refutation recorded without its form** (`mod x;` was refuted inside a block and written down as refuted), **a theorem asserted by analogy** ("a dependency cycle, therefore no dependency can name this crate"), and **a guard kept after its reason was gone**.

So for round 7, four questions about every "fixed":

1. **What is its mirror?** For every rule that now says yes to one thing and no to another, find the input that is wrongly *refused*.
2. **Would it have been red?** For every green gate, say what it prints with the checked thing removed.
3. **What other form does it have?** For every "refuted" or "cannot" on record, the refutation is of the form that was compiled. Name the construct's other forms; compile one.
4. **Which instrument produced the number?** Local nightly or CI's; this suite or that one; a fixture that could fail or one that could not.

The orchestrator found five defects in and around its own round-6 fixes *while writing this contract* (§15.9–§15.12) — a manifest that could not be walked read as a package's; a dependency reader that visited the workspace root; a genuine package refused for a `metadata` key; a proc-macro crate read by one spelling. Assume there are more of the same family.

---

## Part A — verify every round-6 disposition against the tree

Round 6: report (verbatim) **7609439613**, triage + reviewer footer: the round-6 triage comment on PR #189. Findings **R6-1 … R6-3**, fixed in `3c81545`; four of the orchestrator's own, `01a526d`–`fbe3bc5`. **A "fixed" that is not fixed is P1.**

**A.1 (R6-1) Five token sequences, and the argument as checked facts plus one named assumption.** `REFUSED_TOKENS` refuses `$ {`, `$m!(`, `include`, `path =`, and `mod x;` (`out_of_line_module`) on every runnable fence of every guarded page, on raw text; `ident_run` reads a metavariable's name as any alphanumeric, `_`, `#`, or a leading `$`. The header's doc comment lists four routes as refuted, each *in the form compiled*. The completeness argument is: (i) the tokens; (ii) `use`/`extern crate` name what they reach; (iii) `dependency_closure` — every crate a doctest can name without naming this one is a workspace crate, not a proc-macro crate, whose sources do not mention this one; **assumed**: the same of the registry dev-dependencies `proptest` and `pulldown-cmark`, which are named, and a registry dev-dependency outside that name fails the test.

 - **The form question, on every refuted route.** For each of the four on record, and for `mod x;` itself: what other forms does the construct have, and does each either fail to compile or hit a refused token? (`pub mod`, `#[cfg_attr(…, path = "…")] mod`, a module declared inside a `macro_rules!` body defined in the same fence, a module whose file is found through `#[path]` on an inline block…) Compile what you doubt.
 - **Attack the identifier reading.** `ident_run` with `#` in the middle, a name of only `$`, non-ASCII, CRLF between `$` and the name.
 - **Attack the dependency walk as a parser and as a proof.** `dependencies()` in `karpal-optics/tests/book_examples_sync.rs`: keys from the blanked line, values from the raw one; `[workspace…]` is an inheritance table, not a dependency; a per-dependency table (`[dependencies.NAME]`) is read with its body; an unreadable `path =`/`package =`, an empty name, a table it does not recognise, are all refusals. Try: an inline table spanning lines; `[target.'cfg(…)'.dependencies]`; a dependency renamed three ways; a `[dev-dependencies]` entry of a *dependency* (must be invisible to a doctest — is it?); `build-dependencies` (invisible — is it?); a workspace crate whose manifest declares `proc-macro = true` in some spelling not among `proc-macro`, `proc_macro`, quoted, tight, spaced. Then the proof: can a workspace crate's `macro_rules!` emit this crate's name without the literal in its sources? Is "not a proc-macro crate, sources do not mention it" the right predicate, or only evidence about these sources?
 - **The assumption.** Is it acceptable that two registry dev-dependencies are assumed rather than checked? Could a fence use `proptest::…` or `pulldown_cmark::…` to reach an optic without naming this crate? If you think the assumption must go, say what would replace it.
 - **Scope and cost.** The rule fires on every runnable fence of a guarded page. Re-measure **667 / 0 / 0 / 0 / 1** with your own counter and say what it counts; say whether any real fence is refused that should not be.

**A.2 (R6-2) A package reads nothing beside itself — literally.** `GuardPaths::in_dirs` computes `is_package = marker exists && manifest inherits from no workspace key`; with it, the book and README lists are empty.
 - **Read the code for the literal claim.** After the two facts are read, is any path outside the crate directory so much as `stat`ed? (`label`, `repository`, anything under `check`.) If a package's run depends in any way on its parent's contents, that is the finding round 6 filed, again.
 - Real packages, alone and beside a known optics page, a workspace README, a crate README, and an unreadable book directory: the same skip in all. Unpack into a fresh directory each time (renaming a directory with its `target/` inside reuses a binary with the old `CARGO_MANIFEST_DIR` baked in).
 - **The mirrors, both accepted as limits — say if you disagree.** (i) A checkout whose manifest has been hand-normalised *and* carries a stray marker is a package by these two facts. (ii) A package's copied book bodies cannot be checked against books it does not have.

**A.3 (R6-3 and its two mirrors) Inheritance is read per table; a manifest that cannot be walked is not evidence.** `without_strings_and_comments` blanks strings and comments, keeps line breaks, and is `Err` on a string never closed (a newline inside a single-line string is that error). `inherits_from_a_workspace` reads `workspace` standing alone before `=` in every table except a `metadata` table (any depth) and a workspace root's own; `manifest_is_normalised` is `Err` on an unwalkable manifest, and `check` refuses a marker beside one as a stray marker.
 - **Attack the blanker.** All four TOML string forms; a line-ending backslash in a multi-line basic string; escapes; `'''` and `"""`; CRLF; a BOM; `#` inside each string form; a comment ending the file without a newline. For each, say what the function returns and whether that is fail-closed.
 - **Attack the table reading.** `workspace = true` under `[dependencies.NAME]` (inheritance), under `[package.metadata]` (not), under a `[workspace.metadata]` table; a dotted key `x.workspace` under `metadata`; a quoted table header `[package."metadata"]` (the quotes are blanked — is the table still recognised?); a table header inside a multi-line string.
 - **Is "per table" cargo's rule?** Build real packages: with a `metadata` key called `workspace` (must pass — the orchestrator's did), with anything else you think cargo would write into a package that this reading calls inheritance.
 - The three cases round 6 filed — the out-of-line module on a real checkout, a real package beside a known page, a real package with `.workspace` in its description — replayed on this code: refused by name / skipped / **283 / 0**.

**A.4 CI, with two toolchains.** Query the **full** SHAs of `3c81545`, `01a526d`, `209ac75`, `fbe3bc5`, `c97ee6a`: expect 3 / 3 / 3 / 3 / 3 runs; `success` everywhere except **two `failure` on `01a526d`**, whose cause was `assigning a new empty collection` under CI's nightly. Read the CI logs' `rustc` lines. The orchestrator now runs CI's version line locally before every push; say whether the two `1.102.0-nightly` builds differ in any lint that matters here. **`rust-toolchain.toml` is a floating `nightly`** — forwarded as a repository-wide decision; say whether you agree it is out of this PR's scope.

**A.5 The three survivors (D2, D3, D7)** and every mutant of record since: M17–M30, M31–M44, M45–M51. Each killed by a named test on this code, or (M47) **equivalent** — the orchestrator's claim is that the value read from the raw line instead of the blanked one gives the same answer on every valid `key = value` line, and that no test in the suite can tell them apart. **Check the claim, not just the suite**: find an input on which the two differ, or say why there is none.

---

## Part B — every sentence written in rounds 6 and 7, as a mathematician and as a reader

Everything below was written since `baade95`. Read it against the tree, not the diff.

 - `karpal-optics/tests/book_examples_sync.rs`: the module header; `REFUSED_TOKENS`' documentation, including the four **refuted routes** — each claim "compiles"/"does not compile" is of the form compiled; `out_of_line_module`, `ident_run`, `stands_alone`; the `dependency_closure` documentation (what a doctest can see; the one assumption); `declares_proc_macro`; `without_strings_and_comments`, `inherits_from_a_workspace`, `is_free_form_table`; every failure message in `check` and in the walk; the documentation of each new test.
 - `karpal-optics/book-examples.md`: the header (it ships in the package) — in particular the sentence that splits what is **checked** from what is **assumed**.
 - `docs/MIGRATION-0.10-karpal-optics.md` row 4 — it is now one long sentence of rounds; is every clause still true?
 - `docs/plans/audit-0.10-karpal-optics-mutants.md` **§15 — every number, counted with a script.** §15.5 and §15.9 state how many mutant runs were void or surviving before they were valid; §15.6, §15.9, §15.10 and §15.11 count the orchestrator's errors at 36, then 37, then 38 — check the arithmetic of that sequence against the numbered items.
 - Commit messages `3c81545`, `01a526d`, `209ac75`, `fbe3bc5`, `c97ee6a`; PR comments — the round-6 report verbatim **7609439613**, and the round-6 triage (its ID is in the dispatch addendum on that comment).

**Japanese:** no Japanese book text changed in rounds 6–7. Confirm by diff (`git diff baade95 HEAD -- book-ja book` is empty); re-open only if something did.

---

## Part C — laws, examples, lattice: confirm nothing regressed

`git diff baade95 c97ee6a -- karpal-optics/src` should be **empty**: rounds 6–7 changed tests and documents only. Confirm by diff, and that the only changed paths under `karpal-optics/` are `tests/book_examples_sync.rs` and `book-examples.md`'s header. The **35** copied bodies are unchanged: run the regenerator (`cargo test -p karpal-optics --test book_examples_sync -- --ignored write_the_copy_from_the_pages --nocapture`) in a copy and `git diff --exit-code` the copy — with a check that the file you diff is not empty.

---

## Part D — mutants

At least **six** in code not mutated before, each run separately; a kill is a **named failing test**, and a compile failure is not a kill. Sites not yet mutated:

 - `out_of_line_module`'s requirement that a name stand between `mod` and `;` · `ident_run`'s acceptance of `#` · `skip_trivia` on an unterminated block comment · `without_strings_and_comments`' `#`-comment branch · `inherits_from_a_workspace`'s trivia between the key and `=` · `declares_proc_macro`'s second spelling (`proc_macro`) · `dependencies()`'s `visible` rule for build dependencies and for a dependency's dev-dependencies · `read_closure_sources`' exclusion of the crate under test · `crate_names`' use of the directory name.
 - State, for each survivor, what blind spot it documents — and for each you believe **equivalent**, the argument, since an equivalent mutant is neither. If your tooling refuses to apply a mutant, say so rather than recording a run.

---

## Part E — documents, whole

Guard header against code, claim by claim. Copy header. Mutants record §15, number by number. Migration row 4. The crate README and the discovery concept are unchanged since round 2 (confirm by diff against `f6cbe90`); the workspace README's optics examples unchanged since `6e2a927` (confirm).

---

## Part F — downstream and CI

CI at all five SHAs (full-SHA queries), with the one expected red. The five-of-seventeen comments in `.github/workflows/ci.yml`. Other crates' READMEs: optics claims (`grep` the fourteen names across `karpal-*/README.md`). `karpal-discovery` with `--features lonis`.

---

## What the orchestrator believes but has not verified

 - (a) The five refused token sequences are **necessary** for every route by which a runnable fence reaches this crate without naming it, for this dependency set, given (iii) and the assumption.
 - (b) The matcher over-refuses only on raw text and says so; it under-refuses nowhere among identifier spellings or module forms.
 - (c) A package reads nothing beside itself — after the two facts, no path outside the crate directory is read or `stat`ed.
 - (d) Inheritance is read exactly where cargo reads it — a key called `workspace`, outside `metadata` tables — and nowhere else; and a manifest that cannot be walked to its end is never a package's.
 - (e) The dependency reader reads every form the workspace manifests use, refuses the rest, and its proc-macro reading is by key under `[lib]`, in every spelling.
 - (f) CI is green at `3c81545`, `209ac75`, `fbe3bc5` and `c97ee6a`; red at `01a526d` by one lint; and both toolchains were run before the last two pushes.
 - (g) Every number in mutants record §15 and in the round-6 triage comment is right.
 - (h) Refusing the umbrella form remains better than a `karpal-std` dev-dependency (unchanged since round 5).
 - (i) The **74** `karpal_std` book fences are still compiled by no test in the repository (forwarded).
 - (j) Mutant M47 is **equivalent**, by the argument in §15.11.

Attack (a)–(j) first.

---

## Convergence and conduct

 - **Convergence is zero P1 and zero P2.** P3s do not block; fix them anyway. Severities: **P1** a false mathematical, categorical, or public claim, or a guard/claim mismatch; **P2** invalid evidence for a true claim, or a test that does not test what it says; **P3** stale or unclear prose.
 - Reproduce every finding before filing it; give the reproduction (command, input, observed vs expected). For anything about what compiles: **compile it**.
 - **A green result is evidence only if it would have been red.** For every gate you re-measure, say what it would print with the checked thing removed.
 - Evidence under `/tmp/optics-r7-evidence/`: report as `report.md` — verdict first line in the form `**HEAD <sha> — X P1 / Y P2 / Z P3 — CONVERGED | NOT CONVERGED.**`, findings table (id, severity, title, location, reproduction, requested fix), exact reproductions, Parts A–F, mutant table, re-measured numbers against this contract, and an **ambiguity footer** listing how you read each ambiguous term and what you did not certify. The orchestrator posts it verbatim and carries the footer into the triage.
 - Do not modify the original checkout; remove temporary source and package trees after capturing evidence. If a provider error interrupts you, leave your scratch under `/tmp/optics-r7-evidence/` so you can be resumed. Round 6 was interrupted once by a provider-side classifier on security-flavoured wording; describe probes plainly ("a module file beside the doctest source", "a directory without read permission") — it costs nothing and keeps the review running.
