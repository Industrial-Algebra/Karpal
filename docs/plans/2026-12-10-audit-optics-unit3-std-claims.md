# Unit plan — audit `karpal-optics`, unit 3: `karpal-std`, the examples, and every `no_std`/`Copy` claim

**Crate 5 of the 0.10 audit · PR #189 · after unit 1 (the uniform representation) has landed.**
**Branch:** `chore/audit-karpal-optics` (checked out in the main working tree — edit directly; **no git state changes**; the orchestrator commits).
**Runs in parallel with unit 4** (books). Touch **only** the files listed in §1. Do not edit `karpal-optics/src/**`, `karpal-optics/README.md`, `book/src/reference/optics.md`, `book/src/examples/**`, `book-ja/**` counterparts of those, or `docs/**`.

## 0. What this unit closes

| Finding | Claim today | Truth |
|---|---|---|
| **F3 (P1)** | `book/src/guide/feature-flags.md:46` (and JA): `karpal-optics \| no_std (core only) ✅ \| alloc ✅ \| std ✅` | std-only: `features: {}` before unit 1; 116 errors on `aarch64-unknown-none` with the dependencies' `std` off; `karpal_profunctor::Traversing` is itself alloc-gated |
| **F3** | `feature-flags.md:3` (and JA): "Each crate supports `std` and `alloc` feature gates" | only the ✅ rows do |
| **F3** | `feature-flags.md` footer: "CI verifies this via `cargo build --no-default-features -p karpal-core -p karpal-profunctor` on every push" | stale — `ci.yml` has **13** no_std build lines over 10 crates (core, profunctor, arrow, free, recursion, algebra, effect, proof, verify, verify+alloc, diagram, topos, topos+alloc). Optics is correctly absent |
| **F3** | root `README.md:13–14`: "…all with `no_std` support and property-based law verification" | contradicts the same file's line 40, which correctly lists the `no_std` crates and omits optics |
| **F3** | `book/src/introduction.md:20` + JA `:20`: "All with `no_std` support…" directly under a list naming "Profunctor optics" | false for optics (and for any crate not in README:40's list) |
| **F7 (P1)** | `book/src/introduction.md:35–40` + JA: `address_lens.compose(street_name_lens)` | no `compose` on any optic; it is `then` — and under unit 1 it returns a `Lens` |
| **R1-23 (P1)** | `book/src/architecture-full.md:146` + JA: "This keeps `Lens` `Copy`-able…When lenses are composed via `Lens::then()`, the result is a `ComposedLens`…" | `Lens` has never been `Copy` (E0277). Under unit 1 every optic is `Clone + Send + Sync` and `Lens::then` returns a `Lens` |
| **R1-25 (P2)** | `karpal-std/src/lib.rs:63–71` re-export nine module paths incl. `ComposedLens`, `SimpleComposedLens`, `ComposedTraversal`, `ComposedFold`, `ComposedGetter` | those types no longer exist after unit 1 — the workspace does not compile until this unit |
| **R1-25** | `karpal-std/examples/domain_model_optics.rs` (2 `Composed*`, 6 `.then()`), `data_transformation.rs:72–80` | first map missed the four `karpal-std/examples/*.rs` entirely |

## 1. Files and exact edits

### 1a. `karpal-std/src/lib.rs`
- Lines 63–71: replace the nine module-path re-exports with the **root** re-export of unit 1's final public surface. Take the list verbatim from `karpal-optics/src/lib.rs` at the current HEAD (the unit-1 report and the file itself). Keep `pub use karpal_optics;` (line 204). Prefer a single `pub use karpal_optics::{…};` so the surface cannot drift from the crate. `Optic` **is** root-re-exported by unit 1 — confirm in `karpal-optics/src/lib.rs` before relying on it.
- Lines 234 and 240 (doc examples): constructors are source-compatible — expected unchanged. Run the doctests.
- Line 7 (comment listing bundled crates): unchanged unless it mentions `Composed*`.

### 1b. `karpal-std/examples/`
- `domain_model_optics.rs`: `ComposedLens<…>`/`SimpleComposedLens<…>` → `Lens<…>`/`SimpleLens<…>` (same parameters); `.then(…)` calls keep working and now return `Lens`. If the example *prose* (doc comments) describes composed lenses as a different type, update it. Run: `cargo run -p karpal-std --example domain_model_optics`.
- `data_transformation.rs`: expected unchanged. Run it. `config_pipeline.rs`, `cellular_automaton.rs`: untouched; they must still build.

### 1c. `karpal-std/README.md`
- Line 40: the family list — drop "and composed variants" if present; otherwise unchanged.

### 1d. `book/src/guide/feature-flags.md` and `book-ja/src/guide/feature-flags.md`
- `:3`: "Each crate supports `std` and `alloc` feature gates for `no_std` compatibility." → "The crates marked ✅ below support `std` and `alloc` feature gates for `no_std` compatibility; the others require `std`." (JA: equivalent sentence in Japanese, matching the page's register.)
- Table row for `karpal-optics`: `| \`karpal-optics\` | ❌ | ❌ | ✅ | Std-only: \`Arc\`/\`Vec\` throughout, and \`karpal-profunctor\`'s \`Traversing\` (needed by \`Traversal::transform\`) is alloc-gated |`.
- Footer: replace the stale two-crate sentence with: "CI builds the ✅ rows without default features on every push (see `.github/workflows/ci.yml` — core, profunctor, arrow, free, recursion, algebra, effect, proof, verify (+`alloc`), diagram, topos (+`alloc`))." **Verify this list against `ci.yml` yourself before writing it** — the r1 orchestrator repeated this footer without opening the file and was wrong.
- **Do not** change any other row. If you notice a row that disagrees with `ci.yml` (e.g. `karpal-verify` is built `--no-default-features` in CI but marked ❌ here), **report it; do not fix it** — that crate's audit owns its row.

### 1e. Root `README.md`
- Lines 13–14: "…`do_!`/`ado_!` notation macros — all with `no_std` support and property-based law verification." → "…notation macros — with `no_std` support where the crates allow it (see below) and property-based law verification." Line 40 stays as is (it is correct).

### 1f. `book/src/introduction.md` and `book-ja/src/introduction.md`
- `:20` "All with `no_std` support and property-based law verification." → "`no_std` support where the crates allow it (see [Feature Flags](guide/feature-flags.md)) and property-based law verification throughout." (JA equivalent.)
- `:35–40` (EN; JA `:40`): the "Composable lenses" example calls `.compose(`. Rewrite as a **standalone, compiling** ```rust example:

```rust
use karpal_optics::{Lens, SimpleLens};

struct Address { street: String, city: String }
struct Company { name: String, hq: Address }

let hq: SimpleLens<Company, Address> = Lens::new(
    |c: &Company| c.hq.clone(),
    |c, hq| Company { hq, ..c },
);
let street: SimpleLens<Address, String> = Lens::new(
    |a: &Address| a.street.clone(),
    |a, street| Address { street, ..a },
);

// compose: a Company lens focusing on the street, two levels deep
let hq_street: SimpleLens<Company, String> = hq.then(street);

let co = Company { name: "Acme".into(), hq: Address { street: "1 Main St".into(), city: "Springfield".into() } };
let updated = hq_street.over(co, |s| format!("{s} (HQ)"));
assert_eq!(updated.hq.street, "1 Main St (HQ)");
```
  `format!("{s} …")` inline args need edition 2021+ — the workspace is edition 2024; keep it. **Compile this block yourself** (paste into a scratch `fn main` crate depending on `karpal-optics` by path) before writing it. (JA: translate the two comments; code identical.)

### 1g. `book/src/architecture-full.md` and `book-ja/src/architecture-full.md`
- `:146` (EN): "This keeps `Lens` `Copy`-able and avoids lifetime complications. When lenses are composed via `Lens::then()`, the result is a `ComposedLens` that uses `Box<dyn Fn>` closures…" → rewrite the paragraph to describe the post-unit-1 design: every optic stores its callbacks as `Arc<dyn Fn + Send + Sync>`; every optic is `Clone + Send + Sync`; constructors take `impl Fn`, so a lens may capture runtime data; `Lens::then` returns a `Lens`; there is no `Composed*` family. Read the surrounding section first and keep its argument intact — change only what is false. (JA equivalent.)

## 2. Gates

```sh
cargo test -p karpal-std                  # lib, doctests, and all four examples build
cargo run -p karpal-std --example domain_model_optics
cargo run -p karpal-std --example data_transformation
cargo build --workspace                   # must now compile again
cargo test --workspace                    # report the count
cargo test -p karpal-discovery --features lonis    # 150
cargo fmt --all --check                   # format only your files with `cargo fmt -p karpal-std`; never standalone rustfmt
cargo clippy -p karpal-std --all-targets -- -D warnings
mdbook build book && mdbook build book-ja  # /nix/store/ggq22qzz6zqahpy8q3l2fgqzpk3v0zz1-mdbook-0.5.3/bin/mdbook; both exit 0; never commit book/book/ or book-ja/book/
grep -rn 'no_std' README.md book/src/introduction.md book-ja/src/introduction.md book/src/guide/feature-flags.md book-ja/src/guide/feature-flags.md   # every remaining mention is true for optics
grep -rn 'compose(\|Copy.-able\|ComposedLens\|Composed' README.md book/src/introduction.md book-ja/src/introduction.md book/src/architecture-full.md book-ja/src/architecture-full.md karpal-std/   # no hits in the files you own
```

## 3. Report (final message)

1. The exact diff summary per file (what changed, 1–3 lines each).
2. The `ci.yml` no_std line list you verified, verbatim.
3. Gate numbers (workspace test count; discovery-lonis; both mdBook exits).
4. Any table row in the feature guide that disagrees with `ci.yml` and was **not** touched.
5. Anything in this plan that was wrong, with the compiler's or the book's exact words.
6. No `git add/commit/push/stash/checkout/reset`.
