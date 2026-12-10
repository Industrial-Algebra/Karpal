# Plan — karpal-free audit, unit 7: round-5 findings

**Unit:** 7 · **Depends on:** `e38d1d5` (code at `9dc6627`) · **Dispatch class:** Generation (deepseek) · **Followed by:** round 6
**Origin:** `audit-0.10-karpal-free-r5.md` — 1 P1 / 3 P2 / 1 P3. **All reproduced by the orchestrator.**

## What round 5 established

The **library is clean**: a full census of every universal in the crate's docs (~70 doc hits + ~25 test-comment hits, each probed) found zero newly falsified; five laws re-derived from current code pass; 4096-case properties pass. The remaining findings are in **the guard** (1 P1, 1 P2) and **published prose nobody read as a whole** (2 P2).

## Files

`karpal-free/tests/book_examples_sync.rs`, `karpal-free/Cargo.toml` (+ `Cargo.lock`), `book/src/reference/free-constructions.md`, `book-ja/src/reference/free-constructions.md`, `docs/plans/audit-0.10-karpal-free-r{2,3,4}.md` (supersession banners), `CHANGELOG.md`. **Zero library logic. Zero changes to `karpal-free/src/`.**

---

## R5-P1 — blockquoted Rust fences bypass the guard; R5-P2b — unreadable book fails open

**One root cause: the hand-written Markdown parser.** It requires the line to *start* with a fence char; a `> ```rust` blockquote (or a list item) isn't seen. mdBook renders it as a runnable Rust block with the invalid code on the page (verified: 60 Rust blocks, `1 * "ten"` rendered). And `read_to_string(p).ok()` turns a permission error into "no book" → skip.

**The fix: extract with the parser mdBook uses.** mdBook 0.5.3 embeds **`pulldown-cmark 0.13.3`** (verified: `strings $(which mdbook) | grep pulldown`). A hand parser — however improved — is a third Markdown implementation that will drift from the renderer. Use the renderer's own.

1. Add `pulldown-cmark = "0.13"` to `karpal-free/[dev-dependencies]` (`workspace = true` style if the workspace has a dependency table; otherwise inline). It is **not** in `Cargo.lock` and **not in the local registry cache** — you need network for `cargo fetch`; say so if it fails, do not work around it with a regex.
2. Rewrite the extractor: parse each book with `pulldown_cmark::Parser`, collect every `Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info)))` … `Event::End(TagEnd::CodeBlock)` **regardless of container** — pulldown handles blockquotes, lists, nested containers, four-backtick outer fences, indented spans, unclosed-at-EOF, CRLF, and info-string whitespace per CommonMark, which is what mdBook renders. Body = the text events joined (preserve interior newlines; drop the final one, as now). Selection rule **unchanged**: info string's first token `rust` (case-sensitive — mdBook's runnable wrapper is only for lowercase `rust`; verify with the binary) and no `ignore` token; `no_run` selected. Tokens split on `,` and whitespace.
3. **Fail closed.** For each `BOOKS` path: `match std::fs::read_to_string(p)`: `Ok` → use; `Err(e) if e.kind() == NotFound` → absent (allowed only if **all** books are absent → skip with the message); **any other error → `panic!` with the path and the error.** An unreadable book in a checkout that has it is a test failure, not a skip.
4. **Regression tests in the sync file** (they run everywhere, including the tarball): (a) blockquoted `rust` fence → selected; (b) list-item-nested `rust` fence → selected; (c) `rust` inside a four-backtick `text` fence → **not** selected; (d) four-space-indented ` ```rust ` (indented code, not a fence) → **not** selected — this was a false *positive* in the old parser; (e) info string `rust  ` (trailing spaces) → selected; (f) `RUST` → not selected (state mdBook's behaviour); (g) a permission error on a path that exists → the test **fails** (use a temp dir with a `000` file; if you can't make it portable, unit-test the error-classification function instead).
5. **Prove it end to end on the real book**: append `> ```rust` / `> let _ = 1 * "ten";` / `> ``` ` to the English book in the working tree, run the sync test → **must FAIL**, naming the fence. Then build with `/nix/store/ggq22qzz6zqahpy8q3l2fgqzpk3v0zz1-mdbook-0.5.3/bin/mdbook` and confirm the rendered page has the block. Restore. Paste both outputs. Then `chmod 000` both books → sync test must **FAIL** (not skip). Restore.
6. Inventory must still be **derived**: 12 EN + 1 JA = 13. The copy must not change.

## R5-P2a — both books recommend a Codensity optimization the type can't perform

**Verified.** `book/src/…:604` ends a correct paragraph with *"Wrapping a free monad in Codensity can improve asymptotic performance of left-associated binds."* The type has no effect constructor; `Codensity<FreeF<OptionF>, i32>::pure(1).to_monad()` is E0277 (`FreeF` isn't `Applicative + Chain`), and storing a `Free` as a *result* optimizes nothing. The JA paragraph (line ~158) keeps the same recommendation.

**Fix (both languages):** delete the recommendation. In its place, one sentence that is true: *"The classical Codensity trick — wrapping a free monad to make left-nested binds cheap — needs a constructor that lifts an `F` computation; this fragment has none (see above), so the trick does not apply to this type. What `chain` does buy here is a bound on `F` only at `to_monad`, not asymptotics."* Japanese: equivalent meaning, not a literal gloss.

## R5-P2c — Design Notes classify Yoneda as existentially type-erased

**Verified.** `book/src/…:1063`: *"**Trait objects with dyn-safe traits** (Yoneda, Codensity, Density, Freer, FreeAp, FreeAlt): These types erase an internal type parameter behind `Box<dyn Trait>`…"* — but unit 1 made `Yoneda<F, A, B>`'s `B` a **visible** parameter (the book's own Yoneda section says so). The boxed closure erases the *function's type*, not `B`.

**Fix:** move Yoneda to the "Exposed type parameters" family (with Coyoneda, Lan, Day — "keeps `B` visible; stores `F::Of<B>` plus a `Box<dyn Fn(B) -> A>`, which erases the function's type, not `B`"). Keep it out of the `'static`-limitation explanation that follows — **but note**: `Yoneda` *does* declare `A: 'static`, so the paragraph about which types carry the explicit bound must still list it. Two classifications, two lists: representation (where `B` lives) vs. declared bounds (which structs carry `A: 'static`). Check the JA book carries the same section; fix if so.

## R5-P3 — historical contracts need supersession banners

`audit-0.10-karpal-free-r2.md:15–17` (the Option corner "must fail" — refuted), `r4.md:18` (the `Rc` premise — wrong module), `r3.md`/`r5.md` (premises later corrected). **Fix:** a short banner at the top of each historical contract: `> **Historical record.** Premises below were later refuted — see <file>. Do not read as current.` Preserve the text; link to the correcting round. Also fix the inventory numbers in `r5.md` (34 files, 12 plan files).

---

## Constraints

- `karpal-free/src/` untouched. `Cargo.lock` changes only by adding `pulldown-cmark` and its deps.
- Every claim in this plan about the guard is **demonstrated** in the report, not asserted.
- No git mutations. fmt; clippy all-targets 0 (now includes the new dev-dep); `-D missing-docs` 0; three configs; workspace ≥ 1436; discovery-lonis 150; **tarball `cargo test` green**; mdBook build clean with the nix-store binary.

## Completion (filtered)

```bash
rm -rf karpal-free/proptest-regressions
grep -c 'pulldown' karpal-free/tests/book_examples_sync.rs karpal-free/Cargo.toml          # ≥ 1 each
grep -c '\.ok()' karpal-free/tests/book_examples_sync.rs                                   # 0 on the book read
grep -c 'improve asymptotic performance' book/src/reference/free-constructions.md book-ja/src/reference/free-constructions.md   # 0
grep -c 'Historical record' docs/plans/audit-0.10-karpal-free-r2.md docs/plans/audit-0.10-karpal-free-r4.md                 # ≥ 1 each
for c in "" "--no-default-features" "--no-default-features --features alloc"; do printf "%-28s" "free ${c:-(default)}:"; cargo test -p karpal-free $c 2>&1 | grep -E '^test result' | awk '{p+=$4; f+=$6} END{print p, "passed,", f, "failed"}'; done
cargo clippy -p karpal-free --all-targets --all-features -- -D warnings 2>&1 | grep -cE '^error(\[|:)'
cargo fmt --all --check && echo FMT-OK
rm -rf /tmp/pub7 && cargo package -q -p karpal-free --no-verify --allow-dirty && mkdir -p /tmp/pub7 && tar -xzf target/package/karpal-free-0.9.1.crate -C /tmp/pub7 && (cd /tmp/pub7/karpal-free-0.9.1 && cargo test 2>&1 | grep -E '^test result|^error' | head -5)
/nix/store/ggq22qzz6zqahpy8q3l2fgqzpk3v0zz1-mdbook-0.5.3/bin/mdbook build -d /tmp/mb7 2>&1 | grep -ciE 'error|warn'
```

## Report

The extractor rewrite: what pulldown sees that the hand parser didn't (table). **The two end-to-end proofs on the real book** (blockquote → fails; `chmod 000` → fails). The regression tests (g) list with pass/fail per config. Inventory unchanged (13). Tarball output. The book-prose before/after in both languages. The supersession banners. Ambiguities — **and if `cargo fetch` cannot reach the network, STOP on step 1 and report; do not substitute a hand parser.**
