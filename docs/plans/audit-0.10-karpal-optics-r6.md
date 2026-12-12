# Review Contract — Audit: `karpal-optics`, round 6

**Round:** 6 of ≤12 · **Dispatch class:** Review (floor gpt-6.1-sol) · **Record:** PR #189 (`chore/audit-karpal-optics` → `develop`). **The orchestrator posts this round's report to the PR as one comment, verbatim.** Recording your findings on the PR as inline comments and a summary review, as the reviewer-agent directive requires, is also expected; say in the report which you posted.

**Target:** `/home/lucien/working/industrial-algebra/Karpal`, branch `chore/audit-karpal-optics` at the **docs-only commit that adds this file** (mutants record §14, migration row 4, this file), whose code is **`baade95`** (`9863c58` + the two-fact package rule). Diff that docs commit; it changes no code. Diff base: `develop` at `7bbd428` (`karpal-optics` 0.9.1). **Do not modify the original checkout**; work in `/tmp` copies under `/tmp/optics-r6-evidence/` and remove source and package trees after capturing evidence.

**Numbers (orchestrator-measured, each with the command that produced it — re-measure them):** `karpal-optics` **275** = 196 lib + 41 guard + **38 doctests** (35 in `book-examples.md`, from 12 pages, + 2 on `Lens` + 1 `compile_fail`) (`cargo test -p karpal-optics`) · workspace **1,687** / 0 failed / 12 ignored / 75 suites (`cargo test --workspace --all-features`) · discovery + lonis **150** (`cargo test -p karpal-discovery --features lonis`) · packaged suite **275** (`cargo test -p karpal-optics` in an unpacked `cargo package -p karpal-optics`) · both books by script: **667** runnable `rust` fences on **81** pages, **0** containing a refused token, **1** containing a `$` · CI on `9863c58` and on `baade95`: both CI runs and Verification `success`, on `rustc 1.102.0-nightly (e25a27c33 2026-12-10)`; the orchestrator's installed nightly is `1.101.0-nightly (0abfedbc7 2026-10-02)` — **a local Clippy green is not evidence about CI**.

---

## What five rounds have shown about this crate's record

**Thirty-one orchestrator errors** (mutants record §13.5, §13.8, §14.8). The compiled facts have held in every round. What fails is the prose around them; then instruments that report green with nothing behind them (§13); and in round 5 two new kinds: **a fix that closed the reported hole and opened its mirror image** (the package marker that could turn a checkout's books off), and **not looking** (CI was red at a pushed HEAD for a day).

So for round 6, two questions about every "fixed":

1. **What is its mirror?** For every rule that now says yes to one thing and no to another, find the input that is wrongly refused, not only the one that is wrongly accepted.
2. **Would it have been red?** For every green gate, say what it prints with the checked thing removed.

---

## Part A — verify every round-5 disposition against the tree

Round 5: report (verbatim) **7608487574**, triage + reviewer footer **7608495933** on PR #189. Findings **R5-1 … R5-6**, fixed in `9863c58`; one hole the R5-3 fix left open, fixed in `baade95`. **A "fixed" that is not fixed is P1.**

**A.1 (R5-1) The token boundary.** `REFUSED_TOKENS` in `karpal-optics/tests/book_examples_sync.rs` refuses four token sequences — `$ {`, `$m!(`, `include`, `path =` — on every runnable fence of every guarded page, on raw text; `skip_trivia` moves over whitespace and (nested) comments between the tokens of a sequence; `keep_page` retains a page carrying one so that it can be refused. The rule is stated as a **convention** with a one-sentence argument: without those tokens a fence can obtain items only through `use`/`extern crate` paths, which name the crate — and nothing this crate depends on can name it back.

 - **Find a fifth token or sequence that some route needs, or a route that needs none of the four**, for this doctest dependency set (`karpal_optics`, `karpal-core`, `karpal-profunctor`; dev: `proptest`, `pulldown-cmark` 0.13 and 0.10). Candidates worth a compile probe: a macro or attribute **exported by a direct dependency** whose expansion names this crate — the new `dependencies_do_not_reexport_this_crate` reads the repository's copies of those sources for the literal `karpal_optics`; is that the right predicate (could a dependency assemble the name at expansion time without the literal)? A dependency's trait whose **associated type** is an optic — does the fence then use optics without the crate's name? `extern crate` under a rename. An identifier that resolves to the crate through a prelude or through `crate::`/`super::` tricks available to a doctest.
 - **Attack the matcher.** `skip_trivia`: nested block comments, an unterminated one, `*/` inside a string between two tokens, non-ASCII and CRLF trivia, a BOM. `dollar_ident_bang`: `$m !`, `$ m !`, `$m//c⏎!`, a raw identifier after `$`. `token_then` for `path`: `path` as a struct field or variable followed by `=` is refused — a false positive by design; is the message right for it? `include` in a string or comment — same question.
 - **Scope and cost.** The rule fires on *every* runnable fence of a guarded page. A blanket refusal of `$` was rejected because three book pages teach macros: verify **667 / 81 / 0 / 1** with your own script, and say whether any real fence is refused that should not be.
 - The seven spellings in `code_that_reaches_the_crate_without_naming_it_is_refused` were each compiled as doctests of a scratch crate depending on this one (`/tmp/optics-r4-fix/spellings_lib.rs`, if it survives); the test's bodies carry unresolvable paths because the guard reads text. Compile any you doubt.

**A.2 (R5-2) README discovery cannot say "no" when it cannot tell.** `classify` returns absent / directory / other / error; `readme_at` turns the last two into failure messages. Re-run on the real checkout: a crate directory in mode `000` holding a README; a README that is a directory; a root entry that is a symlink loop. Each must **fail, naming the path**. Then attack: an entry that vanishes between `read_dir` and `metadata` (deterministic branch — is it tested?); a README that is a symlink to a directory; a symlink to a file outside the root; running as root (the permissions test prints a skip — is the skip fail-open?); **Windows** (not certified — say what you could and could not test).

**A.3 (R5-3, and its mirror) A package is two facts.** `GuardPaths::in_dirs` computes `is_package = marker exists && manifest has no ".workspace"`; with it, nothing beside the crate is looked at; without it, the checkout's rules apply. `check` refuses, **first**, a marker that is not backed by a normalised manifest.
 - Real packages, both layouts: `cargo package -p karpal-optics --allow-dirty --no-verify`, unpack, and run the guard (a) alone, (b) beside a `../book/src/` with an optics fence, a `../README.md` with one, and a `../karpal-std/README.md`. Expect the same skip in all. The crate directory will be `karpal-optics-0.9.1/`; also try it renamed to `karpal-optics/` **in a fresh build** (renaming a directory with its `target/` inside reuses a binary with the old `CARGO_MANIFEST_DIR` baked in — the orchestrator lost an hour to that; use a fresh extraction).
 - **The mirror.** (i) A *package* whose manifest contains the text `.workspace` in some value (a description, a repository URL): refused as "not a package"? That would fail closed, but with a message that is wrong about why — is it? (ii) A checkout whose `Cargo.toml` has been hand-normalised **and** carries a stray marker is indistinguishable from a package by these two facts: accepted as a limitation, or a finding? (iii) A marker elsewhere than the crate root (a nested directory, a parent) — ignored, as it should be? (iv) A package unpacked under a parent directory in mode `000` — nothing beside is read, so it passes? (v) A symlinked crate directory. (vi) `is_package` when the manifest is a directory.
 - **`.workspace` as the discriminator.** Is "no `.workspace` key anywhere" exactly what `cargo package` guarantees, on this toolchain, for this crate? Check the packaged manifest (0 occurrences; the checkout's has 11) and say what a future manifest field could do to that count.

**A.4 (R5-4) Corners.** `bad_monoid_corners_wrap_as_claimed` (fold) and the six `(s, f)` pairs in `setter::tests::law_teeth::composition_violator_is_caught`. Recompute each asserted value independently (wrapping `i32`). Restore the two checked-arithmetic mutants separately; each must die at a corner, by overflow, in that test. Read every other teeth fixture once more for a universal claim without a corner in the same test.

**A.5 (R5-5) CI.** Query the **full** SHAs of `9863c58` and `baade95`: expect two CI runs and one Verification run each, all `success`, on `1.102.0-nightly`. The three `contains(&…to_string())` calls are gone from the guard. **`rust-toolchain.toml` is a floating `nightly`.** The orchestrator forwards that as a repository-wide decision and has not touched it; say whether you agree that it is out of this PR's scope.

**A.6 (R5-6)** The copy's header states the unreadable-page guarantee once. Does each sentence of it match the code, including "or cannot even classify as present or absent"?

---

## Part B — every sentence written in round 5, as a mathematician and as a reader

Everything below was written in round 5. Read it against the tree, not the diff.

 - `karpal-optics/tests/book_examples_sync.rs`: the module header (convention, the four tokens, marker-first, two facts, READMEs, fail-closed); `REFUSED_TOKENS`' documentation (every claim: "each compiled", "trivia cannot split a token", the cycle argument); `skip_trivia`, `token_then`, `dollar_ident_bang`, `refused_token`; `classify`, `readme_at`, `readme_pages_under`; `GuardPaths` (`at`, `in_dirs`, `repository`, `label`), `manifest_is_normalised`, `package_crate`; every failure message in `check`; the documentation of each new test.
 - `karpal-optics/book-examples.md`: the header (it ships in the package).
 - `karpal-optics/src/fold.rs`: `bad_monoid_corners_wrap_as_claimed` and `BadMonoid`'s comment (`abc + c + 1` vs `abc + a + 1` mod 2^32). `karpal-optics/src/setter.rs`: the corner loop and the witness comment (`2f(s) − s` mod 2^32).
 - `docs/MIGRATION-0.10-karpal-optics.md` row 4.
 - `docs/plans/audit-0.10-karpal-optics-mutants.md` **§14 — every number, counted with a script.** Three were wrong or unmeasured when first written in rounds 4–5; two mutation runs in §14.7 were invalid before they were valid.
 - PR comments **7608487574** and **7608495933**; commit messages `9863c58`, `baade95`.

**Japanese:** no Japanese book text changed in round 5. Confirm by diff (`git diff a93f507 baade95 -- book-ja book` is empty); re-open only if something did.

---

## Part C — laws, examples, lattice: confirm nothing regressed

`git diff a93f507 baade95 -- karpal-optics/src` touches `fold.rs` and `setter.rs` only, each hunk below that file's `#[cfg(test)]` line (confirm by line number, not by eye). The **35** copied bodies are unchanged: run the regenerator (`cargo test -p karpal-optics --test book_examples_sync -- --ignored write_the_copy_from_the_pages --nocapture`) in a copy and `git diff --exit-code` the copy. Read the bodies once more as a mathematician only if Part B gives you a reason to.

---

## Part D — mutants

At least **six** in code not mutated before, each run separately; a kill is a **named failing test**, and a compile failure is not a kill. Sites not yet mutated:

 - `skip_trivia`'s block-comment branch (depth handling) · `dollar_ident_bang` without its `ident_len > 0` guard · `token_then` with `word` ignored · `classify`'s `NotFound` arm returning `Ok(Some(false))` · `readme_at`'s `Ok(Some(false))` arm · `manifest_is_normalised` returning `Ok(true)` unconditionally · `in_dirs` computing `is_package` from the manifest alone (no marker) · `label`'s workspace-README arm · one asserted corner constant in each of fold and setter (must fail exactly its own test) · `is_optics_example` without `names_the_crate_directly`.
 - State, for each survivor, what blind spot it documents. If your tooling refuses to apply a mutant, say so rather than recording a run.

---

## Part E — documents, whole

Guard header against code, claim by claim. Copy header. Mutants record §14, number by number. Migration row 4. The crate README and the discovery concept are unchanged since round 2 (confirm by diff against `f6cbe90`); the workspace README's optics examples unchanged since `6e2a927` (confirm).

---

## Part F — downstream and CI

CI at both fixing SHAs (full-SHA queries). The five-of-seventeen comments in `.github/workflows/ci.yml`. Other crates' READMEs: optics claims (`grep` the fourteen names across `karpal-*/README.md`) — re-check `karpal-recursion`'s "Fold" (a recursion-scheme verb) and `karpal-std`'s family list and its `karpal_std::karpal_optics` module listing. `karpal-discovery` with `--features lonis`.

---

## What the orchestrator believes but has not verified

 - (a) The four refused token sequences are **necessary** for every route by which a runnable fence reaches this crate without naming it, for this dependency set.
 - (b) The matcher over-refuses only on raw text and says so; it under-refuses nowhere among token sequences.
 - (c) A package is exactly {marker present, manifest with no `.workspace`} — no checkout looks like one, and no real package fails to.
 - (d) The corner values asserted in `fold.rs` and `setter.rs` are right, and they kill the two checked-arithmetic mutants.
 - (e) `dependencies_do_not_reexport_this_crate`'s predicate and its manifest parse are right, and fail closed.
 - (f) CI is green at both fixing SHAs on CI's toolchain.
 - (g) Every number in mutants record §14 and in the triage comment 7608495933 is right.
 - (h) Refusing the umbrella form remains better than a `karpal-std` dev-dependency (round 5, A.7: the reviewer supported it; nothing has changed).
 - (i) The **74** `karpal_std` book fences are still compiled by no test in the repository (forwarded).

Attack (a)–(i) first.

---

## Convergence and conduct

 - **Convergence is zero P1 and zero P2.** P3s do not block; fix them anyway. Severities: **P1** a false mathematical, categorical, or public claim, or a guard/claim mismatch; **P2** invalid evidence for a true claim, or a test that does not test what it says; **P3** stale or unclear prose.
 - Reproduce every finding before filing it; give the reproduction (command, input, observed vs expected). For anything about what compiles: **compile it**.
 - **A green result is evidence only if it would have been red.** For every gate you re-measure, say what it would print with the checked thing removed.
 - Evidence under `/tmp/optics-r6-evidence/`: report as `report.md` — verdict first line in the form `**HEAD <sha> — X P1 / Y P2 / Z P3 — CONVERGED | NOT CONVERGED.**`, findings table (id, severity, title, location, reproduction, requested fix), exact reproductions, Parts A–F, mutant table, re-measured numbers against this contract, and an **ambiguity footer** listing how you read each ambiguous term and what you did not certify. The orchestrator posts it verbatim and carries the footer into the triage.
 - Do not modify the original checkout; remove temporary source and package trees after capturing evidence. If a provider error interrupts you, leave your scratch under `/tmp/optics-r6-evidence/` so you can be resumed.
