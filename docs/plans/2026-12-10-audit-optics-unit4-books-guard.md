# Unit plan — audit `karpal-optics`, unit 4: both books, and a guard that keeps them true

**Crate 5 of the 0.10 audit · PR #189 · after unit 1 (`b9d3de7`). Runs in parallel with unit 3.**
**Branch:** `chore/audit-karpal-optics` (main working tree; edit directly; **no git state changes**).
**Touch only:** `book/src/reference/optics.md`, `book-ja/src/reference/optics.md`, `book/src/examples/domain-model-optics.md`, `book-ja/src/examples/domain-model-optics.md`, the *optics fences* of `book/src/examples/basic.md`, `book-ja/src/examples/basic.md`, `book/src/examples/data-transformation.md`, `book-ja/src/examples/data-transformation.md`; new files `karpal-optics/book-examples.md`, `karpal-optics/src/book_examples.rs`, `karpal-optics/tests/book_examples_sync.rs`; **one line** added to `karpal-optics/src/lib.rs`; `karpal-optics/Cargo.toml` `[dev-dependencies]`.
**Do not touch (unit 3 owns them):** `karpal-std/**`, root `README.md`, `book/src/guide/feature-flags.md` (+JA), `book/src/introduction.md` (+JA), `book/src/architecture-full.md` (+JA). Do not change any library logic or public doc in `karpal-optics/src/*.rs` other than the one `lib.rs` line.

## 0. What this unit closes

| Finding | Where | What is wrong |
|---|---|---|
| **F1 (P1)** | EN/JA `reference/optics.md:130` | `Lens` is "van Laarhoven-style"; it is a concrete get/set lens whose `transform` is the **profunctor** (`Strong`) representation |
| **F2 (P1)** | EN/JA reference `:18` "every Iso can be used as a Lens or Prism"; no composition section for `Prism`/`Iso`/`Setter`/`Review`; `Composed*` sections | the API is now the lattice — the page describes the old one |
| **F4, F5, F6, R1-19** | EN `#### Laws` sections; JA `:85` | Traversal lacks coherence; Setter lacks Composition; Prism lacks failure preservation; JA lacks Lens laws |
| **F6 / F18** | JA reference (205 lines, 8 fences) | a condensation that must carry the same laws and the same corrected claims as EN |
| **F8 (P2)** | EN reference: 46 ```rust fences, **31 fail**; EN domain-model: 9, **8 fail** (JA same) | API listings and continuation snippets written as runnable ```rust |
| **R1-21 (P1)** | EN reference `:171–182,582`; JA `:190`; `getter.rs` prose | conversion descriptions claim bounds/returns the methods do not have |
| **R1-22 (P1)** | EN/JA domain-model `:105` | `ComposedLens<Order, String>` — wrong arity and a removed type |
| **R1-25** | EN/JA `examples/basic.md:35–49` | a `Prism` whose matcher returns `Err(())` while its builder returns `Option<i32>` — E0308 |
| shared pages | `examples/data-transformation.md` (+JA) | optics fences lack imports / reference out-of-fence values |

**Source of truth is the code at `b9d3de7`.** Copy every law, signature, and bound statement from `karpal-optics/src/*.rs` doc comments — never from memory, never from the old page.

## 1. `book/src/reference/optics.md` — rewrite to the new API

Keep the page's role (the reference for the family) and its reader. Replace its content section by section, in this order:

1. **Intro** — the family in one paragraph; the lattice sentence corrected: "every `Iso` converts into every other family (`to_lens`, `to_prism`, …); every `Lens` into `Getter`, `Setter`, `Traversal`, `Fold`; every `Prism` into `Review`, `Setter`, `Traversal`, `Fold`; every `Traversal` into `Setter`, `Fold`; every `Getter` into `Fold`." `Optic` marker paragraph kept (true).
2. **Per kind — `Iso`, `Lens`, `Prism`, `Traversal`, `Setter`, `Fold`, `Getter`, `Review`** — for each:
   - what it is, stated correctly (**no "van Laarhoven"**; for `Lens`: "a concrete get/set lens; `transform` is its profunctor representation `P<A, B> → P<S, T>` for any `Strong` profunctor `P` — the encoding that composes with `karpal-profunctor`'s hierarchy");
   - **representation** — the struct definition in a ` ```rust,ignore ` fence (it is a listing, not a program);
   - **methods** — signatures in a ` ```rust,ignore ` fence, copied from the code (`then` takes `impl Into<…>`; constructors take `impl Fn … + Send + Sync + 'static`; no `Composed*`);
   - **how `transform` works** — keep the existing correct prose for `Lens` (`Strong::first` + `dimap`), `Prism` (`Choice::right`, arm swap), `Traversal` (`Traversing::wander`), `Iso` (`dimap`); verify each step against the code;
   - **`# Laws`** — prose list copied verbatim from the type's doc comment (all of them: Iso 2, Lens 3, **Prism 3**, **Traversal 3**, **Setter 2**, Fold morphism, Getter/Review "none beyond being a function"); keep the simple-optic scope sentence;
   - **one standalone runnable example** — a ` ```rust ` fence that compiles **on its own** under rustdoc's implicit-`main` rules (all `use`s and type definitions inside the fence, or on `# ` hidden lines).
3. **Composition and the lattice** — replaces the `ComposedLens`, `ComposedTraversal`, `ComposedFold`, `ComposedGetter` and "No `transform` on ComposedLens" sections. Content: `then` on every family returns the same family and accepts `impl Into<Family>`; the **cross-family doctrine** ("weaken the outer optic to the result family, then compose same-family"), the 8×8 table as ` ```text ` (copy from `karpal-optics/src/lib.rs`), and the affine-traversal paragraph *stating that `Traversal` is a deliberate weakening there, not "the join"*. Two runnable examples: `Lens ∘ Lens`, and `lens.to_traversal().then(prism)` with match and non-match.
4. **Conversions** — the `From`/`to_*` table (18 edges) **with the bounds as the code has them**: constructors have no bounds on type parameters; conversions that build a new closure need the involved types `'static` (each code doc says which); conversions that only share a stored callback need none (`Traversal::{to_fold,to_setter}`, `Iso::to_lens`'s `S`/`A`, `Iso::to_prism`'s `T`/`B`). Delete every claim that `Lens` conversions "require `Clone`" or that a conversion returns a `ComposedGetter`.
5. **Fence policy for the whole page** — every ` ```rust ` fence that is not a standalone program becomes ` ```rust,ignore ` (keeps highlighting, loses mdBook's run button). After the rewrite, **every plain ` ```rust ` fence on the page must compile standalone.** Target: ≤ 12 runnable fences, all in the guard (§4).

## 2. `book-ja/src/reference/optics.md`

Bring it to the **same section set, the same laws, and the same corrected claims** as EN (F6/F18) — not necessarily the same length. Code fences identical to EN's; prose in Japanese matching the page's register. Same fence policy.

## 3. Examples pages

- `examples/domain-model-optics.md` (EN + JA): `ComposedLens<…>`/`SimpleComposedLens` → `Lens<…>`/`SimpleLens<…>`; **`order_city` has type `SimpleLens<Order, String>`** (R1-22); each example fence standalone-runnable (define `Order`/`Customer`/`Address` in the fence or on `# ` hidden lines); the prose's type annotations must be ones you have compiled.
- `examples/basic.md` (EN + JA): fix **only the optics fences** — the `Prism` with `Err(())` becomes a lawful, compiling prism, e.g. `Prism::new(|o: Option<i32>| o.ok_or(None), Some)` (law 3 holds: the only non-matching source is `None`, whose residual `None` is the source). Fences belonging to other crates are **not yours**: leave them exactly as they are, even if they fail.
- `examples/data-transformation.md` (EN + JA): only the optics fences — add the missing `use karpal_optics::…`, make each standalone or mark `rust,ignore`; leave other crates' fences alone.

## 4. The guard — port `karpal-free`'s, do not reinvent it

Source (read all of it first): `karpal-free/src/lib.rs:360–375` (the `#[cfg(doctest)] #[doc = include_str!("../book-examples.md")]` item), `karpal-free/book-examples.md` (the copy file's format), `karpal-free/tests/book_examples_sync.rs` (the sync test: `pulldown-cmark` with **mdBook's exact `Options`** — `ENABLE_TABLES | ENABLE_FOOTNOTES | ENABLE_STRIKETHROUGH | ENABLE_TASKLISTS | ENABLE_HEADING_ATTRIBUTES | ENABLE_SMART_PUNCTUATION`; selection = every `rust` fence without `ignore`; **fail-closed** reads — only `ErrorKind::NotFound` means "no book in this checkout" and only when *all* books are absent; **all** mismatches reported per run, both directions; **runtime** read of the books so the published tarball skips; its **11 regression tests**).

Port it to `karpal-optics` with these parameters:
- Copy file: `karpal-optics/book-examples.md` — one section per runnable example, bodies **byte-identical** to the book fences (CRLF-normalized, final newline dropped — the sync test defines equality; obey it).
- Doctest item: `karpal-optics/src/book_examples.rs` containing the module doc + `#[doc = include_str!("../book-examples.md")] pub struct BookExamples;`; add **exactly one line** to `karpal-optics/src/lib.rs`: `#[cfg(doctest)]\nmod book_examples;` (use an exact-insert edit; never rewrite `lib.rs`).
- Sync test: `karpal-optics/tests/book_examples_sync.rs`, covering **exactly these pages**: `book/src/reference/optics.md`, `book/src/examples/domain-model-optics.md`, `book-ja/src/reference/optics.md`, `book-ja/src/examples/domain-model-optics.md`. Inventory is **derived from the copy file**, never hardcoded. Keep every regression test from the free version that still applies (blockquote, tilde, list-nested, footnote-nested, table-cell non-selection, `rust,norun` selected-and-executed, fail-closed `chmod 000` / directory-in-place, multi-failure reporting, UTF-8 line numbers on the JA page, tarball skip).
- `karpal-optics/Cargo.toml`: add `pulldown-cmark.workspace = true` to `[dev-dependencies]` (same declaration as `karpal-free/Cargo.toml:24`).
- `Cargo.lock`: commit nothing by hand — if `cargo` changes it, leave the change in the tree and say so in the report.

Invariants the guard must establish on this crate (and that you must show in the report):
1. Every plain ` ```rust ` fence on the four pages compiles standalone (rustdoc runs the copy as doctests: `cargo test -p karpal-optics --doc`).
2. `cargo test -p karpal-optics --test book_examples_sync` passes in-repo and **skips** (`skip: no book in this checkout`) in a `cargo package` tarball.
3. Red-team it once yourself and report: append to the EN reference a blockquoted `> ````rust` fence with `1 * "ten"` → sync must fail naming it; then remove the probe.

## 5. Gates

```sh
export PATH=/nix/store/ggq22qzz6zqahpy8q3l2fgqzpk3v0zz1-mdbook-0.5.3/bin:$PATH
mdbook build book && mdbook build book-ja          # both exit 0; NEVER commit book/book/ or book-ja/book/ (gitignored)
cargo test -p karpal-optics                        # lib + doctests (the book examples) + sync test — report counts
cargo test -p karpal-optics --doc                  # > 0 now
cargo fmt --all --check                            # format only karpal-optics: `cargo fmt -p karpal-optics`; never standalone rustfmt
cargo clippy -p karpal-optics --all-targets --all-features -- -D warnings
RUSTDOCFLAGS="-D warnings -D missing-docs" cargo doc -p karpal-optics --no-deps   # still 0
cargo package -p karpal-optics --allow-dirty 2>&1 | tail -3   # then: tar xzf target/package/karpal-optics-*.crate -C /tmp/optics-pkg && (cd /tmp/optics-pkg/karpal-optics-* && cargo test --test book_examples_sync) → skip
```
(`karpal-std` may or may not compile during your run — unit 3 is fixing it in parallel; do not run workspace-wide gates that depend on it, and do not fix it.)

## 6. Report (final message)

1. Per page: sections rewritten; fence census **before → after** (`rust` / `rust,ignore` / `text` / other), and the list of runnable fences now in the guard.
2. Every claim you changed, as `old → new` with the line (so the reviewer can audit the prose).
3. The red-team result (§4.3) verbatim.
4. Gate numbers; the tarball skip line verbatim; whether `Cargo.lock` changed.
5. Any place the code contradicted this plan, with the compiler's or rustdoc's words.
6. No git state changes.
