# Plan — karpal-free audit, unit 6: round-4 findings (R4-1, R4-2, R4-3, R4-4)

**Unit:** 6 · **Depends on:** `122f0d3` (code at `7160474`) · **Dispatch class:** Generation (deepseek) · **Followed by:** round 5
**Origin:** `audit-0.10-karpal-free-r4.md` — 1 P1 / 2 P2 / 1 P3. **All reproduced by the orchestrator.** R4-4 (P3) fixed too.

## What round 4 established

The reviewer's probes came back **clean on the mathematics** — the removal table held with the whole crate tested, the 4,096-shape grid held with nesting and collisions, the `ResultF` answer was "active recursive positions," the `Rc` route was refuted. **Every finding is in the artifacts I added last unit** — the guard (R4-1, R4-2) and a sentence (R4-3). When the audit starts converging on the library, it converges on the auditor.

## Files

`karpal-free/src/lib.rs` (guard **removed**), `karpal-free/book-examples.md` (**deleted**), `karpal-free/src/codensity.rs`, `book/src/reference/free-constructions.md`, `book-ja/src/reference/free-constructions.md`, **new:** a workspace-level guard (location in R4-1), `CHANGELOG.md`. Zero library logic.

---

## R4-2 (P2) — the published crate's tests don't compile — **fix first; it changes where R4-1 lives**

**Verified.** `cargo package` → extract → `cargo test --lib` → `couldn't read src/../../book/src/reference/free-constructions.md`, exit 101. The sync test `include_str!`s a repo file from inside the packaged crate.

**Fix:** the **sync** guard (book ↔ copy drift) moves **out of `karpal-free/`** to a workspace-only location. The **doctests** of the examples stay compiled (R4-1 below) but from a source that ships or isn't needed in the tarball. Then **prove it**: `cargo package -p karpal-free --no-verify --allow-dirty` → extract to `/tmp/x` → `cd /tmp/x/karpal-free-* && cargo test` → **must pass**. Paste the output. This is the gate unit 5's caveat was warning about; it is now a hard requirement.

## R4-1 (P1) — runnable examples can silently bypass the guard

**Verified by the orchestrator** (comment-first 13th fence with `x * "ten"` → sync passes) **and characterized by the reviewer**: evasion whenever the info string isn't exactly `rust` or the first body line isn't a column-0 `use karpal_`. Also skips `rust,no_run` and `~~~` fences. All 47 unselected fences are genuinely schematic (each fails standalone — 12 type sketches, 11 API sketches, 22 laws, 2 design excerpts).

**The design — opt-OUT, not opt-in.** The reviewer's recommendation, and the book already uses bare ` ```rust ` with no info strings anywhere, so the slate is clean:

1. **Every ` ```rust ` fence in the book's `free-constructions.md` is runnable by default.** The 47 schematics get an explicit opt-out **in the info string**: ` ```rust,ignore ` — a form mdBook renders (it passes unknown info strings to syntaxhighlight unharmed — **verify this**: `mdbook build` is unavailable here, so instead confirm against mdBook's documented behaviour and/or check that `highlight.js` ignores comma-separated extra classes; if you cannot verify, use ` ```text ` for schematics that are pure pictures and ` ```rust,ignore ` only where rust highlighting matters, and say which you chose and why). The 12 runnable examples stay bare ` ```rust `.
2. **The compiled copy lives where it ships; the sync test reads the book at RUNTIME.** `karpal-free/book-examples.md` stays (it ships; harmless) and the `#[cfg(doctest)] #[doc = include_str!]` on it stays — that part was never the bug. The bug is the sync test's **compile-time** `include_str!("../../book/…")` from inside the packaged crate. Fix: the sync test moves to **`karpal-free/tests/book_examples_sync.rs`** and reads the book with `std::fs::read_to_string` **after** a runtime existence check on `concat!(env!("CARGO_MANIFEST_DIR"), "/../book/src/reference/free-constructions.md")`. If the book isn't there (published tarball), the test **returns early with a printed `skip: no book in this checkout`** — it passes in the tarball and bites in the repo. Prove both.
3. **Selection rule:** extract **every** fence whose info string is exactly `rust`, or starts with `rust,` and does not contain `ignore`. (`no_run` still **compiles** — it is selected.) info string is exactly `rust`, or starts with `rust,` and does not contain `ignore`. First body line is irrelevant. **Remove the `use karpal_` heuristic entirely.**
4. **Inventory is derived, not hardcoded.** No `12`. The doctest module includes the copy; the sync test asserts `selected(book) == fences(copy)` **as sets of bodies** and that the copy's fence count equals the selected count. Adding a runnable example to the book and not copying it → fails, naming it. Marking a fence `ignore` in the book but leaving it in the copy → fails.
5. **Prove the new rule closes the surface** — re-run the evasion matrix: comment-first, blank-first, hidden-line-first (`# `), indented import, `struct`-first, `fn`-first, attribute-first, fully-qualified (no `use` at all), grouped import (`use karpal_free::{…}` first), `rust,no_run`, `~~~` fence. **Each must now be selected** (and so must appear in the copy or fail sync) — with the invalid `x * "ten"` body each must **fail** somewhere (doctest or sync). Paste a 10-row table: form → selected? → fails where?
6. **R4-4 (P3):** the JA book's one runnable fence (line 64) joins the same inventory. Same copy, same rule. Its `x * 10` → `x * "ten"` must now fail.

**If mdBook rendering of `rust,ignore` can't be verified**, the fallback is ` ```text ` for all 47 — loses highlighting on the schematics but is unambiguous; state the trade and pick.

## R4-3 (P2) — "an effect constructor would need `F::Of<A>` stored existentially alongside a continuation"

**Verified by building the counterexample.** `CodensityInner` has **one** method, `to_monad(self: Box<Self>) -> F::Of<A>`. An effect leaf is `struct Effect<F, A> { value: F::Of<A> }` with `to_monad → self.value` and a constructor `Codensity { inner: Box::new(Effect { value: fa }) }`. In scratch: `lift_effect(None).to_monad() == None`, `lift_effect(Some(3)).fmap(+5).to_monad() == Some(8)`. **No existential intermediate. No stored continuation.**

**Fix (doc, `codensity.rs:95–99`):** delete the prescribed representation. Say what's true and no more:
- *"No public constructor takes an `F::Of<A>` (the three are `pure`/`fmap`/`chain`), so `to_monad` always yields `F::pure(a)` and `Codensity<OptionF, A>` cannot stand for `None`."* (unchanged — true)
- Replace the rest with: *"Adding one is a small change to the representation — the inner trait's only obligation is `to_monad`, so a leaf holding just an `F::Of<A>` suffices — but it changes what every existing law means (`to_monad` would no longer be a pure-value computation), so it is an API decision, not a doc fix. See the `Free` module for a type that does have `lift_f`."*
- **Do not** say "would need", "different representation" in the sense of a redesign, or name any required storage. The reviewer's probe and mine both show the storage requirement was imagined.

---

## Constraints

- Zero library logic. The guard's **removal** from `karpal-free/src/lib.rs` and its **re-addition** as `karpal-free/tests/book_examples_sync.rs` is the one structural change; it is test-only.
- Every claim in this plan about the guard ("skips in the tarball", "selects all ten forms") must be **demonstrated**, not asserted.
- No git mutations. fmt; clippy all-targets 0; `-D missing-docs` 0; three configs; workspace ≥ 1432; discovery-lonis 150; **`cargo package` + extract + `cargo test` passes**.

## Completion (filtered)

```bash
rm -rf karpal-free/proptest-regressions
grep -c 'include_str!("../../book' karpal-free/src/lib.rs                         # → 0
grep -c 'starts_with("use karpal_")' karpal-free/tests/book_examples_sync.rs     # → 0
grep -rn "stored existentially alongside\|would need an" karpal-free/src/codensity.rs | wc -l   # → 0
for c in "" "--no-default-features" "--no-default-features --features alloc"; do printf "%-28s" "free ${c:-(default)}:"; cargo test -p karpal-free $c 2>&1 | grep -E '^test result' | awk '{p+=$4; f+=$6} END{print p, "passed,", f, "failed"}'; done
cargo clippy -p karpal-free --all-targets --all-features -- -D warnings 2>&1 | grep -cE '^error(\[|:)'
RUSTDOCFLAGS='-D warnings -D missing-docs' cargo doc -p karpal-free --no-deps >/dev/null 2>&1; echo "docs exit $?"
cargo fmt --all --check && echo FMT-OK
rm -rf /tmp/pub && cargo package -q -p karpal-free --no-verify --allow-dirty && mkdir -p /tmp/pub && tar -xzf target/package/karpal-free-0.9.1.crate -C /tmp/pub && (cd /tmp/pub/karpal-free-0.9.1 && cargo test 2>&1 | grep -E '^test result|error' | head -4)   # → all ok, no error
```

## Report

R4-2: the tarball `cargo test` output. R4-1: the **10-row evasion matrix** under the new rule; the fence-classification count (runnable / `rust,ignore` / `text`); the mdBook-rendering decision and its basis; proof that adding an un-copied runnable example fails sync **naming it**, and that an `ignore`-marked fence left in the copy fails. R4-3: before/after. Per-config counts; the tarball result; ambiguities. **If any step of the guard design turns out not to work as this plan assumes, STOP on that step, report what you found, and do the rest** — a half-true guard report is the thing this unit exists to end.
