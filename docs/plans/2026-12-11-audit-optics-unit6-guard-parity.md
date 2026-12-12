# Audit `karpal-optics` — unit 6: the guard's packaged skip, renderer parity, discovery prose (round-2 findings R2-7, R2-8, R2-12)

Branch `chore/audit-karpal-optics`. Findings reproduced by the orchestrator; the reviewer's evidence is at `/tmp/karpal-optics-r2-evidence/`. **Edit the main working tree directly; NO git state changes of any kind** (no add, commit, stash, checkout, reset, push). The orchestrator reviews the diff and commits.

## Files you may touch — nothing else

- `karpal-optics/tests/book_examples_sync.rs`
- `karpal-optics/Cargo.toml` (dev-dependencies only), `Cargo.lock` (by cargo only)
- `karpal-discovery/data/concepts.toml` (the `optic` concept's prose fields only)

Do **not** touch `karpal-optics/src/**`, `karpal-optics/book-examples.md`, `karpal-optics/README.md`, any book page, or any other crate. Another unit is editing those concurrently in the same tree. If a change outside this list seems necessary, STOP and report it with the compiler's or the test's exact words.

## R2-7 — the packaged guard must skip, not fail

Reproduce first: `cargo package -p karpal-optics --allow-dirty`, unpack `target/package/karpal-optics-0.9.1.crate` into a scratch dir under `/tmp`, and run `cargo test --test book_examples_sync` there. Today: **15 passed / 1 failed**. Cause: the README is packaged, so "no books" is no longer detected, and the 23 bodies copied from the absent book pages are reported as stale. This regression was introduced at `133a4b0`, when the README became the guard's fifth page.

Required behaviour:

1. The README and the four book pages are checked **independently**.
   - README present (it always is in the crate): every runnable README fence must appear in `book-examples.md`; a README fence missing from the copy fails, naming it and its line.
   - All four book pages **absent** (the packaged crate): the book comparison is skipped — exactly one line on stdout containing `skip: no books in this checkout` — and the test passes. Bodies in the copy whose source is a book page are **not** stale in this state.
   - Some but not all book pages absent: **fail closed**, naming each missing page (a repository checkout must have all four).
   - A page present but unreadable for any reason other than `NotFound`: fail closed (unchanged).
2. In the full checkout the guard behaves exactly as today (16 tests pass; both directions checked across all five pages).
3. Add a regression test that builds the **packaged layout** in a temp dir the way the existing layout tests do (see the tests around `"/repo/book/src/reference/optics.md"`): `README.md` + `book-examples.md` present, the four book paths absent → the check reports the skip and no failure. And one for "one book page missing" → failure naming that page.
4. Verify by actually packaging again: unpack, run the guard in the unpacked crate → passes with the skip line. Report the exact output line.

If the check is currently a single function that mixes path resolution with comparison, refactor so the path set is an argument (the existing tests already lean that way); do not change the selection semantics, the parser options, or the fail-closed read behaviour.

## R2-8 — parse with the renderer that is actually deployed

Reproduce first: `netlify.toml` line 2 downloads **mdBook v0.4.40**. The guard's header (`tests/book_examples_sync.rs:17–22`) claims parity with mdBook 0.5.3 / `pulldown-cmark 0.13`, and the workspace dependency is 0.13. The claim "cannot drift from the renderer" is false for the deployed renderer.

Required:

1. Add a **second** dev-dependency to `karpal-optics/Cargo.toml` under a rename — `pulldown_cmark_0_10 = { package = "pulldown-cmark", version = "0.10" }` with whatever feature set matches the 0.13 workspace entry (read it in the root `Cargo.toml`). Do **not** change the workspace dependency or `karpal-free`'s guard.
2. Read mdBook **v0.4.40**'s renderer source and record the exact `Options` it passes (`https://raw.githubusercontent.com/rust-lang/mdBook/v0.4.40/src/utils/render_markdown.rs` — fetch with `curl -sSL`; if the network is unavailable say so and stop this item). Configure the 0.10 extractor with those options. The 0.13 extractor keeps the options it has (verify those against v0.5.3's source the same way and record both).
3. Extract the five pages' fences under **both** parsers and add a test `both_renderers_agree_on_every_page` asserting the selected `(info, body)` lists are identical for all five pages. It must fail naming the page and line if they ever differ.
4. Add a test that reads `netlify.toml`, extracts the mdBook version from the build command, and fails with a precise message unless that version is in the guard's table of known renderer versions (`0.4.40 → pulldown-cmark 0.10`, `0.5.3 → 0.13`) — so a deployment change forces the guard to be updated instead of silently drifting. In the packaged crate `netlify.toml` is absent: that test must skip with a line saying so, not fail.
5. Rewrite the guard's header to state the truth: which renderer is deployed (by version, read from `netlify.toml`), which parser versions the guard uses, and that the test in (3) is the parity guarantee.

The reviewer has already confirmed the current 29 bodies agree under pulldown 0.10 — so (3) should pass immediately; if it does not, report the difference rather than adjusting either extractor.

## R2-12 — discovery prose

`karpal-discovery/data/concepts.toml`, concept `optic` (≈ line 859): the summary calls the whole family "Bidirectional focus … get/put-style access composed profunctorially (lenses, prisms, traversals as specializations)". Four of the eight families do not fit that: `Getter` and `Fold` are read-only, `Review` is construction-only, `Setter` is modify-only, and only `Iso`, `Lens`, `Prism` and `Traversal` expose a profunctor `transform`. Rewrite `summary`, `math_concepts` and `problem_shapes` so they are true of all eight (the `Optic` marker trait is unsealed and empty: it certifies neither laws nor auto traits — do not claim it does). Keep `id`, `name`, `aliases`, `symbol_refs` (`karpal-optics::Optic` resolves from this branch), `stability`, `cost`.

Then run `cargo test -p karpal-discovery --features lonis` and `cargo test --workspace`. If a golden or derived output changes, **report which and why** and leave the golden untouched unless it is a pure restatement of the summary text — in which case regenerate it with the crate's own regeneration command and name that command.

## Gates (all must be green; report numbers)

```sh
cargo fmt --all --check
cargo clippy -p karpal-optics --all-targets --all-features -- -D warnings
cargo test -p karpal-optics            # lib + guard + doctests
cargo test --workspace
cargo test -p karpal-discovery --features lonis
# and the packaged run from R2-7, with its skip line
```

`cargo fmt -p karpal-optics` only; never standalone `rustfmt`. Pipe long output through `grep`/`tail`; ≤ 600 s per cargo invocation. Leave no scratch directories inside the repository.

## Report (your final message)

For each of R2-7, R2-8, R2-12: what you reproduced (exact output), what you changed (file, function, line), how you verified (command + result), and the mdBook options you recorded for each version with the source line you read them from. Then gate numbers, the packaged run's exact output line, anything you could not verify, and any plan defect with the compiler's or the test's exact words. Complete, compact.
