# Review Contract — Audit: `karpal-optics`, round 3

**Round:** 3 of ≤12 · **Dispatch class:** Review (floor gpt-6.1-sol) · **Record:** PR #189 (`chore/audit-karpal-optics` → `develop`). **The orchestrator posts this round's report to PR #189 as one comment, verbatim, with a disposition per finding.**

**Target:** `/home/lucien/working/industrial-algebra/Karpal`, branch `chore/audit-karpal-optics` at **`f6cbe90`**. Diff base: develop `7bbd428` — 45 files, +10,177/−1,261. Since the round-2 HEAD `8a512f3`: two commits, `5da0a1f` (book guard, discovery prose) and `f6cbe90` (laws, witnesses, books, migration), 18 files, +1,294/−304. Every bash call needs `export SSH_AUTH_SOCK=/run/user/1000/gcr/ssh`.

**Numbers (orchestrator-measured, re-measure them):** `karpal-optics` **243** = 192 lib + 21 guard + **30 doctests** (29 book/README fences + one `compile_fail`) · workspace **1,615** · `karpal-discovery --features lonis` 150 · clippy `-D warnings` 0 · rustdoc `-D warnings -D missing-docs` 0 · fmt clean · mdBook EN + JA 0 (mdbook 0.5.3 at `/nix/store/ggq22qzz6zqahpy8q3l2fgqzpk3v0zz1-mdbook-0.5.3/bin/mdbook`; never commit `book/book/` or `book-ja/book/`) · **packaged suite** (`cargo package -p karpal-optics --allow-dirty --no-verify`, unpack, `cargo test`) 192 + 21 + 29 + 1 against the **published** `karpal-core` 0.9.1.

---

## Why this round is weighted like the last two

**Eleven orchestrator errors in this crate, every one caught by opening the code or running it — four of them in things this thread had already recorded as fixed.** The last four:

| Statement (as first written) | Why wrong | Found by | Fixed |
|---|---|---|---|
| Both books: "`Lens::new(\|v: &Vec<i32>\| v[i], …)` with a captured `i` is a lawful lens" | a partial function is not a lens on `Vec<T>`; R2-1 had been "removed" once already | round-2 reviewer | `f6cbe90` |
| "the guard cannot fail in a packaged crate" (R1-19, unit 4) | it failed on 23 stale bodies there | round-2 reviewer | `5da0a1f` |
| Guard header: "mdBook 0.5.3 / pulldown 0.13 parity" | `netlify.toml` deploys mdBook **v0.4.40**, which embeds pulldown **0.10** | round-2 reviewer | `5da0a1f` |
| Migration doc: "`from_fns(getter, setter)` → rename the call"; "20 `'static` clauses removed" | `from_fns` took `Box<dyn Fn>`; **four** clauses were removed, on two edges | round-2 reviewer | `f6cbe90` |
| (not reported) the crate's suite proves the crate | two Fold law tests folded arbitrary `i32` under `Sum` and passed only against the branch's `karpal-core`; against the **published** 0.9.1 they panic on overflow | orchestrator, running the whole packaged suite for the first time | `f6cbe90` |

Assume there are more. The plans in `docs/plans/` are not evidence; the tree is.

---

## Part A — verify every round-2 disposition against the tree

Round 2: report (verbatim repost) 7605066997, triage 7605044884, landing **7605620284** on PR #189. Findings **R2-1 … R2-13**. For each: is the disposition true of `f6cbe90`? **A "fixed" that is not fixed is P1.**

**A.1 The witnesses (R2-5).** Each is claimed to satisfy the other laws and fail exactly the one it is named for. Test that claim by attacking the *witness*: for each, look for a second law it also fails, or a law it does not fail on the inputs the test claims.
 - `iso.rs`: `the_two_roundtrip_laws_are_independent` — `SimpleIso<(), bool>` (law 1 only) and `SimpleIso<bool, ()>` (law 2 only).
 - `lens.rs`: `get_put_violator_is_caught` (setter zeroes a hidden field; GetPut only), `put_get_violator_is_caught` (doubles-getter / halves-setter; PutGet on odd replacements only).
 - `traversal.rs`: `diagonal_traversal_passes_laws_1_to_3` + `diagonal_traversal_is_rejected_by_independence`; `residual_mapping_traversal_passes_laws_1_2_and_update_coherence` + `…_is_rejected_by_locality` (enumerates `a` only, maps `k` over a two-cell table).
 The crate doc and both books now carry the residual-mapping witness in prose. Is the prose true, and is the parenthetical ("a residual merely *set* from `k` at a non-focus value does not isolate (b)") true in general?

**A.2 Shape as a precondition (R2-3).** Law 4 is stated as a precondition, "not a consequence of 1–3". (i) Is the diagonal's `modify_all = |s, k| k(s)` an honest violator — it calls `k` once for two enumerated foci? (ii) Is "the foci are independent slots" the right formalisation for a **polymorphic** traversal (`S ≠ T`, `A ≠ B`), where foci of type `A` are replaced by values of type `B`? (iii) The probe `assert_foci_are_independently_settable` assumes the fixtures hand `k` each focus exactly once, in order. Is that assumption true of all ten call sites, and is it labelled as an assumption wherever the probe is described? (iv) Does any remaining text still present laws 1–3 as a characterisation?

**A.3 Scope (R2-4).** (i) `scope_diagonal_laws_do_not_pin_mixed_instantiations`: the family is called "lawful at every diagonal" — check PutPut at the diagonals and PutGet exhaustively, and check that the mixed result `(7, 2)` is what the code computes, not what the test asserts by construction. (ii) The `compile_fail` doctest on `Lens` says a *value* of `Lens<S, …>` cannot exist for non-`'static` `S` and gives the reason (the field type). Is the reason right? (iii) Every family now has a Scope paragraph (Iso, Lens, Prism, Traversal, Setter; `Fold`, `Getter`, `Review` have none). Is that the right set — does `Review`'s one law (`review` is the only operation) have a mixed-instantiation question at all?

**A.4 The migration document (R2-9), re-derived again.** `docs/MIGRATION-0.10-karpal-optics.md` says, among other things: 37 `'static` clauses on the fifteen 0.9.1 conversion methods, **33 remain**, four removed (`Iso → Lens` dropped `S, A`; `Traversal → Fold` dropped `S, A`); `Lens::transform` still `where S, T, A, B: 'static`; `from_fns` took `Box<dyn Fn>`; the removed clauses are "redundant with the result type". The orchestrator computed the bounds table **with a regex over signatures** — re-derive it by reading `git show 7bbd428:karpal-optics/src/*.rs` and `HEAD`. Write the "old valid consumer" the round-2 reviewer wrote, apply the document's mechanical fixes, and compile it against the branch.

**A.5 Prose.** R2-2 (`Prism ∘ Getter` and `Getter ∘ Prism` as affine folds: true? the composite of a prism and a getter has *at most one* focus — check both orders), R2-6 (the Review showcase is total), R2-12 (discovery prose: exactly `Iso`/`Lens`/`Prism`/`Traversal` expose `transform`), R2-13 (`to_prism`'s citations).

---

## Part B — attack the book guard

`karpal-optics/tests/book_examples_sync.rs` changed substantially in `5da0a1f`, then again in the orchestrator's hardening. It is 21 tests and it is the only thing standing between the books and a compiled copy that lies.

**B.1 Make it pass when it should fail.** In a copy of the crate under `/tmp` (never the checkout), try at least: a README fence altered; a JA-only page change; a fence marked `ignore` in a book while the copy keeps it; a fence added to a book and not the copy; the same body in two pages; ```` ``` rust ```` (space after the backticks); a fence inside a block quote, a list item, a footnote; CRLF line endings; a UTF-8 BOM; a page that is a directory. Each must fail, naming the page and line.

**B.2 The skip rule.** A skip now requires `Cargo.toml.orig`. (i) Is that marker sound — does `cargo package` always write it for this crate, and does any legitimate layout run these tests **without** the books **and without** the marker (a sparse CI checkout, `cargo publish --dry-run`, a vendored tree)? (ii) The orchestrator's red-team renamed `book/`, `book-ja/` and `netlify.toml` in the real checkout and reports all three skip-capable tests failed. Reproduce it in a `/tmp` copy; do not touch the checkout. (iii) `an_absent_book_…` was renamed `a_missing_page_classifies_as_absent_not_unreadable` — is any remaining test still asserting the old fail-open behaviour?

**B.3 The renderer claims (R2-8).** Read them yourself at the tag, not from the guard's comments: `https://raw.githubusercontent.com/rust-lang/mdBook/v0.4.40/src/utils/mod.rs` (`new_cmark_parser`) and `…/v0.4.40/src/config.rs` (`smart_punctuation` default). Then: does `netlify.toml` really pin v0.4.40 today; does either `book.toml` set `smart-punctuation`; does the guard's `OPTIONS_0_4_40` match; and does `both_renderers_agree_on_every_page` compare what matters (selected `(info, body)` lists — or something weaker)?

**B.4 The packaged suite as a gate.** Package, unpack, `cargo test` the whole crate. Two Fold tests were bounded to `±1_000` so that no `combine` can overflow. (i) Is the bound sufficient for every generated case (at most twelve terms; `mul` up to 1_000)? (ii) Did bounding hide a real defect in `fold_map` — mutate `fold_map` (drop an element for large values; combine in the wrong order; start from a non-empty accumulator) and confirm the bounded tests still kill each mutant.

---

## Part C — the laws and the lattice, re-read at `f6cbe90`

Every Laws block in the crate docs and in both books gained text this round. Read all of them again, in full, as a mathematician — not as a diff. Then read **all 30 compiled examples** (29 fences + the `compile_fail`) and ask of each: what does it claim, and is that true?

- `Traversal`: laws 1–4, the independence paragraph, Scope. Is law 4 stated so that a reader can check a candidate traversal against it?
- `Lens`/`Iso`/`Prism`/`Setter`: Scope paragraphs. Same content in the crate and in both books?
- `Fold`: law 1 (enumeration), law 2 (homomorphism), the commutative corollary. Unchanged this round — confirm nothing regressed.
- The 8×8 table (`lib.rs`, both books): the prose above it changed; the cells did not. Re-derive any cells you doubt.
- `then` semantics on all eight families; `Prism::then`'s "identical for lawful prisms" paragraph in the migration doc.

---

## Part D — tests and teeth

**At least six mutants of your own, in code no previous round mutated**, each run against the crate's real suite (not only your own probes), each recorded as killed or survived with the killing test's name. Candidates: `Traversal::then` and `Traversal::set`; the `Iso → Prism` / `Iso → Lens` `From` bodies; `Prism::preview`; the marker check in the guard; the new witnesses themselves (a witness that is wrong in a way its test cannot see is a finding); `fold_map` (Part B.4).

Run `cargo test -p karpal-optics --lib -- --ignored law_evaluation_count_report --nocapture` (six probes; renamed in R2-10) and judge whether their new description is true.

Clear `proptest-regressions/` between mutation runs. Report any survivor with an argument for why it is equivalent or why the suite is blind.

---

## Part E — documents

- **Books EN/JA** — every paragraph added or changed in round 2, side by side. **The orchestrator does not read Japanese.** The JA pages were hand-written by it this round; a JA sentence that says something different from its EN counterpart — weaker, stronger, or unrelated — is a finding. Include the law-4 paragraph, the Scope paragraphs (Iso, Lens, Prism, Traversal, Setter), the weakening paragraph and its bullet list, the Review fence comment, and the residual-mapping sentence.
- **`docs/plans/audit-0.10-karpal-optics-mutants.md` §11** — it names tests and states what each asserts, gives counts (ten coherence sites, nine `i32` and one `u8`), and tells the packaged-suite story. Does every named test exist and assert what §11 says? Are the counts right?
- **Migration doc** — Part A.4, plus its new "Revised in round 2" preface and §7's two new bullets.
- **README** — the composition paragraph now names the affine-fold weakening; the capturing example; the family table.
- **Discovery prose** (`karpal-discovery/data/concepts.toml`, concept `optic`) — every clause against the code.

---

## Part F — downstream

`karpal-std` re-exports (verbatim, all fourteen names); the four `karpal-std` examples; CI at `f6cbe90` (all three workflows); `karpal-optics/Cargo.toml` dev-dependencies (two `pulldown-cmark` versions, dev-only; workspace untouched).

---

## What the orchestrator believes but has not verified

Listed so you can attack them first: (a) JA prose ≡ EN prose; (b) that `Cargo.toml.orig` is a sound packaged-crate marker in every layout that runs these tests; (c) that "the foci are independent slots" is the right formalisation of shape for polymorphic traversals; (d) that bounding the Fold generators loses nothing; (e) the 37/33/4 bounds table, computed by regex; (f) the counts and test attributions in mutants record §11; (g) that the `Lens` `compile_fail` doctest's stated *reason* is right (the fact is compiled; the reason is prose); (h) that the residual-mapping witness is total on every input the tests generate.

---

## Convergence and conduct

**Converged = zero P1 and zero P2.** P3s are non-gating; list them anyway. A finding must be **reproduced** — by a command, a compile, or a line you can quote — and labelled with the severity definitions of round 1 (false law or false categorical claim on a public surface: P1; a true claim whose stated evidence does not establish it, or a toothless test on a public law: P2; wording, bookkeeping: P3).

Read-only. No `git add/commit/stash/checkout/reset/push`; detached worktrees and copies under `/tmp` are the only sanctioned scratch, and you remove them. **Do not rename or remove anything in the checkout itself** — the orchestrator's red-team did, with a trap to restore; you work in a copy. Pipe long cargo output through `grep`/`tail`; ≤ 600 s per cargo invocation. End with your ambiguity footer: what you read a phrase to mean, where you could not decide, and what you did not check.
