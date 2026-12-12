# Review Contract — Audit: `karpal-optics`, round 2

**Round:** 2 of ≤12 · **Dispatch class:** Review (floor gpt-6.1-sol) · **Record:** PR #189 (`chore/audit-karpal-optics` → `develop`). **The orchestrator posts this round's report to PR #189 as one comment** — `## Round 2 — HEAD <sha> — X P1 / Y P2 / Z P3 — verdict`, a dispositions table (`| # | Sev | Finding | Reproduced | Disposition |`, *Reproduced* = by what check), and your ambiguity footer **verbatim** — and replies inline to each finding you confirm. **You do not post to GitHub and you change no git state.** Your final message is the report.

**Target:** `/home/lucien/working/industrial-algebra/Karpal`, branch `chore/audit-karpal-optics` at **`133a4b0`**. Diff base: develop `7bbd428`. 42 files, +9,098/−1,257. Every bash call needs `export SSH_AUTH_SOCK=/run/user/1000/gcr/ssh`.

**Numbers (orchestrator-measured, re-measure them):** `karpal-optics` 232 = 187 lib + 16 guard + 29 doctests (baseline 72, zero doctests) · workspace 1,604 (baseline 1,444) · `karpal-discovery --features lonis` 150 · clippy `-D warnings` 0 (baseline 2) · rustdoc `-D warnings -D missing-docs` 0 (baseline 37) · mdBook EN+JA exit 0.

---

## Why this round is weighted differently from round 1

Round 1 reviewed a lawful crate with wrong *statements*. Since then the orchestrator has **rewritten the API** (uniform `Arc<dyn Fn + Send + Sync>`, 18 `From` edges, `then` on all eight) and **written the laws** — and has then found, by attacking its own work, that **three of the law statements it wrote were false or insufficient**, each corrected in a later commit:

| Statement (as first written) | Why wrong | Found by | Fixed |
|---|---|---|---|
| `Fold`: `fold_map(s, \|a\| f(a)++g(a)) == fold_map(s,f) ++ fold_map(s,g)` for every lawful `Monoid` | false for every non-commutative monoid | unit 2's implementer | `b1b91bb` |
| … first repair: the homomorphism law as *the* law | true but toothless — any positional fold satisfies it | orchestrator, by mutation | `b1b91bb` (law 1 is `fold_map(s, \|a\| vec![a]) == get_all(s)`) |
| `Traversal` law 3: "the result depends on `s` only through the values `k` returns for the foci" | false — it depends on `s` through the residual | orchestrator, re-deriving | `c2f9d5b` |
| … second repair: "applies `k` to exactly the foci … depends on `k` only through them" | insufficient — a `modify_all` that ignores `k`'s results satisfies it; its `set` is a no-op | orchestrator, by probe | `79fe97c` ((a) update coherence + (b) locality) |
| The books' showcase `Iso` was Celsius↔Fahrenheit on `f64` | not an isomorphism: `review(get(s)) == s` fails for 19,146 of 100,001 everyday temperatures | orchestrator, by probe | `133a4b0` |

**Seven orchestrator errors in this crate, all caught by opening the code or running it.** Assume there are more. The plans in `docs/plans/` are not evidence; the tree is.

---

## Part A — verify every round-1 disposition against the tree

Round 1: report 7602665098, triage 7602782696, landings 7603472442 / 7603743785 / 7604207091 / 7604475761 on PR #189. Findings **F1–F16** and **R1-19 … R1-26**. For each: is the disposition true of `133a4b0`? Name the file and line you checked. A disposition that says "fixed" and is not is a **P1** (false record). In particular:

- **F1** was wrongly recorded closed once already (the `Lens` label survived unit 1). Grep every optics-owned surface — crate docs, README, EN+JA pages, `karpal-optics/book-examples.md` — for each round-1 claim's residue.
- **R1-25/26** (costs per layout): re-derive from the struct fields at `7bbd428` and at `HEAD`.
- **F13** (non-iso "iso" fixtures): fixed in tests (`b1b91bb`) and in the books (`133a4b0`) — is any *other* example in any compiled fence an instance that violates its type's laws? The guard compiles fences; it does not check that what they claim is true. **Read every one of the 29 compiled examples as a mathematician.**

## Part B — the laws, re-derived from scratch

Read the `# Laws` block of each of `iso.rs`, `lens.rs`, `prism.rs`, `traversal.rs`, `setter.rs`, `fold.rs`, `getter.rs`, `review.rs` **before reading anything else in the file**, and for each:

1. Is every statement **true** of the construction it describes? Hidden hypotheses (commutativity, purity, totality, simplicity)?
2. Is the set **complete** — does it characterise the type up to what the doc says — and **independent**?
3. Do the tests **instantiate the written equation**, or a proxy? (`traversal.rs`'s harness deliberately checks one thing that is *not* a law — the call probe — and is labelled so; is that label right?)
4. Is every fixture used in a law test a **lawful instance**? (Unit 1's capturing fixtures were not. Unit 2 replaced them. Check the replacements. Check the new `Pair`/`Either` fixtures, `succ_iso`, `swap_iso`, `offset_iso`, `neg_iso`, `wrapping_succ_iso`, the `Shape` prism, every `Fold` fixture.)
5. The Traversal pair: are (a) and (b) independent, and is the doc's independence example for (a)-without-(b) (`over(s,k) = (k(a), if k(0) > 5 {'z'} else {c})`) correct — does it really satisfy laws 1–2 and (a)?
6. `Getter`/`Review`: "# Laws — none beyond being a pure, total function". Is that right? Is "exactly one focus" a law, a remark, or a false claim?

## Part C — the lattice

Eighteen `From` impls: `Iso` → `Lens, Prism, Traversal, Setter, Getter, Review, Fold`; `Lens` → `Getter, Setter, Traversal, Fold`; `Prism` → `Review, Setter, Traversal, Fold`; `Traversal` → `Setter, Fold`; `Getter` → `Fold`.

1. **Soundness:** each edge must carry lawful instances to lawful instances. Derive the target's laws from the source's laws for each construction — at least `Prism → Traversal` (laws 1, 2, **3a, 3b** from prism laws 1–3), `Lens → Traversal`, `Lens → Fold`, `Iso → Prism` (failure preservation), `Traversal → Setter`.
2. **Completeness:** is any mathematically valid edge missing? Is any present edge invalid? (The orchestrator believes `Getter → Traversal` is invalid — a getter's `over` must be the identity to be lawful, which fails update coherence — and argued it in its head only.)
3. **Bounds:** every `where` clause minimal? Run removal probes. The book's 18-row table must equal the code's where-clauses edge for edge — verify independently.
4. **`then`:** semantics per family. `Prism::then` on an inner non-match rebuilds through the **outer** builder — lawful by prism laws 2+3; confirm, and confirm the doc says so. `Traversal::then` accepts `impl Into<Traversal>` — do `Lens`/`Prism`/`Iso` compose correctly through it (order, multiplicity)? `Fold::then` and `Getter::then` order.

## Part D — tests and teeth

- Mutation: unit 2's 17 + the orchestrator's 9 are recorded in `docs/plans/audit-0.10-karpal-optics-mutants.md` (§6, §10.1). **Choose at least six of your own**, in code neither list touches. Detached worktree only (`git worktree add --detach /tmp/<name> HEAD`; remove after). Exact replace with `count == 1`; clear `proptest-regressions/` between runs and leave none. A survivor is a finding.
- The `#[ignore]`d assertion-rate probes: run them (`--ignored --nocapture`, `PROPTEST_CASES=4096`). Is every rate ≥ 99 %?
- Exhaustive `u8` corners: exhaustive over what, and does the domain actually include the corners?
- Harness honesty: `assert_over_updates_the_foci` uses `k = const a0` — what does a vacuous pass look like (all foci already `a0`) and how likely is it under the generators?

## Part E — documents

- **`docs/MIGRATION-0.10-karpal-optics.md`** — every row against the code at `7bbd428` and at `HEAD`. The "before" column was read by grep, not by compiling a 0.9.1 consumer; the Orlando checklist was never executed.
- **Books EN/JA** — the JA pages are hand-translated by implementers; **the orchestrator does not read Japanese and has not verified that JA says what EN says.** If you read Japanese, compare claim by claim on `reference/optics.md`. If you do not, say so in the ambiguity footer rather than guessing.
- **README** — now the guard's fifth page. Claims in prose: "Every optic implements the `Optic` marker trait, is `Clone + Send + Sync`"; the composition paragraph; "The crate docs carry the full composition table" — do they?
- **Crate docs** (`lib.rs`): the cross-family doctrine, the 8×8 table, the `Lens ∘ Prism` weakening note. True? Consistent with `traversal.rs`'s law text?
- **Feature guide** row, both introductions, `architecture-full` (both languages).
- **The guard** (`tests/book_examples_sync.rs`): parser options = mdBook's; selection semantics; fail-closed reads; runtime skip; `book-examples.md` was **rebuilt by a script** from the pages — verify fidelity by independent extraction (29 bodies, byte-identical, nothing missing in either direction).

## Part F — downstream

`karpal-std/src/lib.rs`: the re-export is claimed to be "the crate root, verbatim" — is it (13 names + `Optic`)? Its four examples build and run? `karpal-discovery`'s `data/concepts.toml` concept `optic`: is its summary prose true of the new API?

---

## What the orchestrator believes but has not verified

Listed so you can attack them first: (a) JA prose ≡ EN prose; (b) the migration doc's "before" column; (c) lattice completeness (Part C.2); (d) that the call probe is merely "stronger than the law" and harmless; (e) the `Setter` doc's counterexample numbers (`f = +1`, `h = ×2` → 6 vs 4); (f) that `Prism::preview`'s `S: Clone` and `Traversal::set`'s `B: Clone` are load-bearing (not re-probed by the orchestrator); (g) what the `Optic` marker trait is *for*.

## Convergence and conduct

**Converged = zero P1 and zero P2.** P3s are non-gating; list them anyway. A finding must be **reproduced** — by a command, a compile, or a line you can quote — and labelled with the severity definitions of round 1 (false law or false categorical claim on a public surface = P1; missing law, wrong example that misleads, or an untested claim = P2). Do not adopt any orchestrator statement on my say-so; seven of them have been wrong this crate.

Read-only. No `git add/commit/stash/checkout/reset/push`; detached worktrees under `/tmp` are the only sanctioned git command, and you remove them. Pipe long cargo output through `grep`/`tail`; ≤ 600 s per cargo invocation. End with your ambiguity footer: what you could not check, and why.
