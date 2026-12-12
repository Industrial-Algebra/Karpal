# Review Contract — Audit: `karpal-optics`, round 4

**Round:** 4 of ≤12 · **Dispatch class:** Review (floor gpt-6.1-sol) · **Record:** PR #189 (`chore/audit-karpal-optics` → `develop`). **The orchestrator posts this round's report to PR #189 as one comment, verbatim, with a disposition per finding.**

**Target:** `/home/lucien/working/industrial-algebra/Karpal`, branch `chore/audit-karpal-optics` at **`8ebb804`** (plus the commit that adds this file — docs only). Diff base: develop `7bbd428`. Since the round-3 code HEAD `f6cbe90`: one commit, `8ebb804`, 10 files. Every bash call needs `export SSH_AUTH_SOCK=/run/user/1000/gcr/ssh`.

**Numbers (orchestrator-measured, re-measure them):** `karpal-optics` **252** = 194 lib + 23 guard + **35 doctests** (32 in `book-examples.md` + 2 on `Lens` + 1 `compile_fail`) · workspace **1,624** · `karpal-discovery --features lonis` 150 · clippy `-D warnings` 0 · rustdoc `-D warnings -D missing-docs` 0 · fmt clean · mdBook EN + JA 0 · **packaged suite** (`cargo package -p karpal-optics --allow-dirty --no-verify`, unpack **outside any workspace**, `cargo test`) 252 against the published `karpal-core` 0.9.1.

---

## What three rounds have shown about this crate's record

**Fifteen orchestrator errors.** The *compiled* facts have held up; what keeps failing is the prose around them. In order of frequency: a **reason** attached to a true compiled fact (R3-1 — written one round after the orchestrator recorded "compile probes before writing reasons"); a **witness that is not total** or fails a second law (R2-5, R3-2 — twice in a row); a **categorical quantifier** ("at all instantiations or none", "does not repair / repairs", "all twenty"); a **coverage claim** (R3-5); a **translation anchor** that matched the wrong paragraph (R3-6). Round 4 therefore reads this round's new prose first, and the new discovery rule hardest.

---

## Part A — verify every round-3 disposition against the tree

Round 3: report (verbatim) 7606342923, triage **7606349889** on PR #189. Findings **R3-1 … R3-7**. **A "fixed" that is not fixed is P1.**

**A.1 (R3-1) The lifetime story, every clause of it.** `lens.rs` now carries three doctests and a paragraph; migration §3d a new paragraph. Claims to test, each by compile: (i) `SimpleLens::new(|s: &Borrowed<'a>| s.0, |_, b| Borrowed(b))` constructs a `Lens` over a borrowed source; (ii) an `Iso<Borrowed<'a>, usize, usize, usize>` converts `into()` a `Lens`; (iii) an `Iso<u8, Borrowed<'a>, u8, u8>` does not; (iv) **the stated mechanism** — "a clause is needed exactly when a fresh closure captures a callback whose type names that parameter" — by removal probes of your own on **at least four more edges** than the orchestrator probed (it probed only `Iso → Lens` and `Iso → Prism`): drop each kept `'static` clause in `lens.rs`, `prism.rs`, `traversal.rs`, `getter.rs`, `fold.rs` `From` impls and confirm each removal is an `E0310` at a *capturing* closure and nowhere else. Is the word "exactly" earned? (v) "the removal is caller-visible in one direction only … nothing that compiled before stops compiling": check against `7bbd428` that claim (ii)'s conversion did **not** compile there. (vi) Is anything in the paragraph still a reason rather than a fact?

**A.2 (R3-2) The new PutGet witness and the proof sketch beside it.** `put_get_only_violator` is `set(s, _) = s`. The doc comment argues: *for a simple lens on a finite type whose setter ignores its source, GetPut makes `get` injective and `f` surjective, hence `f` a bijection with inverse `get`, so PutGet follows; and PutPut forces a source-consulting setter to forget what it learned after one write.* Is the first sentence right? Is the second right as stated, or only for a class of setters? Is the test's domain what its comment says (corners and a range; PutGet failing for any other replacement)?

**A.3 (R3-3, R3-4) The two prism corrections.** `a_lawful_outer_does_not_repair_an_unlawful_inner`, `failure_preservation_is_not_decided_by_parametricity`: does each compiled test assert exactly what its doc comment and the crate doc say? Is the corrected law-3 text (`prism.rs`, both books) true in every clause, including "`A = Infallible`: the only source is `[]`" (is `Vec<Infallible>` really uninhabited apart from `[]`? what about capacity/allocator distinctions — observational equality is assumed)?

**A.4 (R3-5) The discovery rule.** `karpal-optics/tests/book_examples_sync.rs`: `is_optics_example` says a runnable fence is an optics example iff it contains `karpal_optics`, or `karpal_std` together with one of fourteen names as a whole word. Attack it:
 - **Can a fence compile standalone against this crate without matching the rule?** Enumerate every path by which an optic name can reach a doctest: `use karpal_optics…`, `use karpal_std…`, `extern crate`, a third crate in this workspace that re-exports `karpal_optics` items (grep the workspace for `pub use karpal_optics` / `pub use karpal_std`), edition-2015 paths, macro-generated uses. If any exists, the rule has a hole — demonstrate it with a page in a `/tmp` copy.
 - **False negatives by construction:** `rust,ignore` (deselected, by design), `text`/`sh` fences, indented code blocks (rustdoc runs those — does the guard's parser? does mdBook? say which and whether it matters), fences inside HTML.
 - **Determinism and portability of `optic_pages_under`:** sort order with path separators, non-UTF-8 file names, symlinks, a symlinked book directory, hidden directories.
 - **The regenerator** `write_the_copy_from_the_pages` (ignored): in a `/tmp` copy, run it; is the result byte-identical to the committed `book-examples.md`? If you delete the copy's header or its `<!-- example 1:` marker, does it fail as its message says?
 - **The three examples that were unguarded** (`introduction.md:39`, `examples/basic.md:34`, `examples/data-transformation.md:105`, and their Japanese twins): read them as a reader would — is every assertion in them true, and is each one a *lawful* optic as the surrounding prose claims?
 - **The floor:** remove one of `KNOWN_OPTICS_PAGES` from a `/tmp` copy → must fail. Remove the floor from the guard (mutant) → must be killed — by which test?

**A.5 (R3-6, R3-7)** The Japanese Setter paragraph: is it now byte-identical to its `8dbbeef` text plus one appended sentence? Does every section changed in rounds 2 **and** 3 say the same thing in both languages (list them; the orchestrator cannot read Japanese)?

---

## Part B — every sentence written in round 3, as a mathematician and as a reader

Not as a diff. Each of these is new text by the orchestrator and has had no review:

- `lens.rs`: the paragraph above the three doctests; the PutGet witness's doc comment (A.2).
- `prism.rs`: law 3 (the `Infallible`/`bool` example in a doc comment), the Scope sentence, `then`'s doc, the inline comment in `then`, the two new tests' doc comments.
- `tests/book_examples_sync.rs`: the module header, `KNOWN_OPTICS_PAGES`' doc, `is_optics_example`'s doc, `check`'s doc, every failure message (do they name what a maintainer must do?).
- `book-examples.md`: the header (it states the rule and the page set).
- Migration doc: the round-3 preface, §3d (two paragraphs), §3f, §6 row 4, §7 first bullet.
- Mutants record §12: every named test exists and asserts what §12 says; every number; the claims in §12.1's table.
- Both books: the new law-3 text; the Prism and Setter scope sentences; EN against JA.
- `ci.yml`: the "5 of 17" comments against the commands they annotate.

---

## Part C — laws, examples, lattice: confirm nothing regressed

All 35 doctests; every Laws block in the crate and both books; the 8×8 table and the prose above it. Unchanged material that you confirmed in round 3 need only be confirmed unchanged — say which, and how you checked.

---

## Part D — mutants

**At least six of your own in code no previous round mutated**, each against the crate's real suite, each recorded killed (test named) or survived (argument). Candidates: `Lens::then`, `Prism::preview` / `Prism::over`, `Getter::then`, `Fold::then`, `Setter::then`, `Review::then`; in the guard: `render_copy` (drop dedupe; drop the header), `optic_pages_under` (drop the floor; skip `book-ja`), `has_word` (substring instead of word), `is_optics_example` (drop the `karpal_std` arm). A guard mutant counts as killed only if a guard test fails.

Clear `proptest-regressions/` between runs.

---

## Part E — documents, whole

- **Migration doc**, row by row, a third time — it has been wrong twice in rows that had been "re-derived".
- **README**, the discovery prose in the crate docs, `karpal-std` re-exports (fourteen names, verbatim), the four `karpal-std` examples.
- **Discovery data** (`karpal-discovery/data/concepts.toml`, concept `optic`) — unchanged since round 2; confirm.

---

## Part F — downstream and CI

CI at `8ebb804` (all workflows); the two `pulldown-cmark` dev-dependencies (dev-only; workspace untouched); the packaged suite against the published core.

---

## What the orchestrator believes but has not verified

To attack first: (a) that the finite-type argument in the PutGet witness's doc comment is stated correctly; (b) that the import rule cannot miss a compilable optics example (no third crate re-exports optic names into a doctest without naming `karpal_optics` or `karpal_std`); (c) that `optic_pages_under` is deterministic and portable; (d) that the regenerator reproduces the committed copy byte for byte; (e) the "caller-visible in one direction" claim — the orchestrator probed it at `7bbd428` in a clean worktree *after drafting this list*: `to_lens` on an iso with a borrowed source fails there with `'a must outlive 'static`, while `Lens::new` over a borrowed source compiles there; re-check both independently; (f) that "a clause is needed exactly when a fresh closure captures a callback naming that parameter" holds on all eighteen edges, not the two probed; (g) JA ≡ EN for every paragraph of round 3; (h) that the three formerly unguarded book examples are lawful optics; (i) mutants record §12's numbers and attributions; (j) that the failure messages in the guard tell a maintainer what to do.

---

## Convergence and conduct

**Converged = zero P1 and zero P2.** P3s are non-gating; list them anyway. A finding must be **reproduced** — by a command, a compile, or a line you can quote — and labelled with the standing definitions (false law or false categorical claim on a public surface: P1; a true claim whose stated evidence does not establish it, or a toothless test on a public law: P2; wording, bookkeeping: P3).

Read-only. No `git add/commit/stash/checkout/reset/push`; do not rename, move or delete anything under the repository directory. Copies and detached worktrees under `/tmp` only, removed afterwards. Pipe long cargo output through `grep`/`tail`; ≤ 600 s per cargo invocation. End with your ambiguity footer: what you read a phrase to mean, where you could not decide, and what you did not check.
