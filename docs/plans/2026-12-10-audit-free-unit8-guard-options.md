# Plan — karpal-free audit, unit 8: the guard's last two shapes

**Unit:** 8 · **Depends on:** `439822b` · **Dispatch class:** Generation (deepseek) · **Followed by:** round 6
**Origin:** found by the orchestrator **while verifying unit 7** — both reproduced on the real book with the real `mdbook`. Small, surgical. **Only `karpal-free/tests/book_examples_sync.rs` changes.** Nothing else.

## Finding 1 (P1-class) — the parser's *options* don't match the renderer's

Unit 7 switched the extractor to `pulldown_cmark::Parser::new(md)`. That is `Options::empty()` — **no extensions.** mdBook parses with its extension set **on** (the binary carries `FootnoteDefinition`, `Table`, `Strikethrough`, `TaskListMarker`, `DefinitionList`… event names). The consequence, measured on the real book + one injected fence:

| Parser options | runnable `rust` fences seen |
|---|---|
| `Options::empty()` (the guard today) | **59** |
| mdBook's set (`ENABLE_TABLES \| ENABLE_FOOTNOTES \| ENABLE_STRIKETHROUGH \| ENABLE_TASKLISTS \| ENABLE_HEADING_ATTRIBUTES \| ENABLE_SMART_PUNCTUATION`) | **60** |

The 60th is a ` ```rust ` fence nested in a **footnote definition** (`[^f]: ```rust … `). mdBook **renders it as a runnable playground block** (verified: `5 * "ten"` on the built page). The guard's parser never emits the event. **Evasion.**

**Fix:** `Parser::new_ext(md, OPTIONS)` where `OPTIONS` is exactly mdBook's set above. State in a comment *why* (the guard must see what the renderer sees — same crate **and same configuration**).

**Verify, on the real book:** append
```
Here.[^f]

[^f]: ```rust
    let _ = 5 * "ten";
    ```
```
→ sync **must FAIL** naming the fence; `mdbook build` → the page contains `5 * "ten"` in a playground block. Restore. Also re-run the **table-cell** shape from the orchestrator's probe and confirm agreement (mdBook renders **no** runnable block for a fence inside a table cell; the guard must select none — if it now selects one, that's a false positive and the options are wrong).

**Regression test:** `(h) footnote_nested_rust_fence_is_selected`.

## Finding 2 (P2-class) — the sync assertion reports one uncopied fence per run

`every_runnable_book_example_is_compiled` `panic!`s on the **first** uncopied runnable fence. With two bad shapes appended (blockquote + tilde), one run reports only the blockquote — fix it, re-run, learn about the tilde. Fix-one-see-the-next.

**Fix:** collect **all** uncopied fences across both books, and if the vec is non-empty, `panic!` once with a numbered list (file, line, first line) — same wording per item as today. Same for the reverse direction (a copied fence that is no longer runnable in either book): list all.

**Verify:** append the two shapes → one run, **both** named in one message. Paste it.

---

## Constraints

- Only `karpal-free/tests/book_examples_sync.rs`. No `src/`. No book edits that persist (restore after every probe). No git mutations.
- Inventory must stay **13**; the copy must not change.
- Gates: three configs (expect 247 / 14 / 244 ± the new regression test); clippy all-targets 0; fmt; workspace ≥ 1443; discovery-lonis 150; tarball `cargo test` green; mdBook build clean (`/nix/store/ggq22qzz6zqahpy8q3l2fgqzpk3v0zz1-mdbook-0.5.3/bin/mdbook`).

## Report

The options table re-measured (59 → 60) **after** the fix (expect 60 == 60). The footnote end-to-end proof (sync fails + page renders). The table-cell agreement check. The two-shapes-one-run message, pasted. Regression test (h) per config. Inventory 13. Tarball output.
