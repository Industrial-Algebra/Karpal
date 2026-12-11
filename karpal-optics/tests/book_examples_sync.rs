// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Guard: the books' runnable optics examples are the ones `cargo test --doc` compiles.
//!
//! Every page whose runnable fences import the crate is an optics page, and the
//! guard **finds them by walking `book/src` and `book-ja/src`** -- ten today
//! ([`KNOWN_OPTICS_PAGES`]: the optics reference, the domain-model example,
//! the basic example, the data-transformation example and the introduction, in
//! both languages). A page that merely mentions an optic type in a fragment or a
//! comment is not an example ([`is_optics_example`]). Because the pages are
//! discovered rather than listed, an optics example added anywhere in either
//! book is demanded in the copy without anyone remembering to extend a list.
//!
//! `cargo test --doc -p karpal-optics` can only compile code that lives inside
//! the crate, so every example is copied verbatim into
//! `karpal-optics/book-examples.md`, which `src/book_examples.rs` includes as a
//! doctest source under `cfg(doctest)`. This test keeps the two in step.
//!
//! **The Markdown is parsed by the renderer that is actually deployed.**
//! `netlify.toml` pins **mdBook v0.4.40** to build the site, and mdBook 0.4.40
//! embeds `pulldown-cmark 0.10.0` (`Cargo.toml:30`). So this guard carries a
//! second dev-dependency, `pulldown_cmark_0_10`, configured with exactly the
//! `Options` mdBook 0.4.40 passes, and *that* extractor defines the inventory.
//! The crate's `pulldown-cmark 0.13` extractor -- the version the mdBook 0.5.3
//! library embeds (`Cargo.toml:54`) -- runs beside it, and
//! `both_renderers_agree_on_every_page` asserts both select the same
//! `(info, body)` lists on every page, which is the parity guarantee.
//! `deployed_mdbook_version_has_a_known_parser` reads the pinned version out of
//! `netlify.toml` and fails unless the guard knows that renderer, so a
//! deployment change forces this file to be updated instead of drifting.
//!
//! The option sets, read from mdBook's own sources:
//!
//! - **v0.4.40**, `src/utils/mod.rs:197-208` (`new_cmark_parser`):
//!   `ENABLE_TABLES`, `ENABLE_FOOTNOTES`, `ENABLE_STRIKETHROUGH`,
//!   `ENABLE_TASKLISTS`, `ENABLE_HEADING_ATTRIBUTES`, and
//!   `ENABLE_SMART_PUNCTUATION` when the book enables
//!   `output.html.smart-punctuation` (`src/config.rs:589-596`: `false` by
//!   default, and neither Karpal `book.toml` sets it). The deployed set for
//!   these books is therefore the five unconditional flags.
//! - **v0.5.3**, `crates/mdbook-markdown/src/lib.rs:44-60`
//!   (`new_cmark_parser`): the same five, plus `ENABLE_SMART_PUNCTUATION`,
//!   `ENABLE_DEFINITION_LIST` and `ENABLE_GFM`, all three `true` in
//!   `MarkdownOptions::default()` (`lib.rs:33-41`). The 0.13 extractor keeps
//!   the option set it has always had -- smart punctuation on, definition lists
//!   and GFM off -- and the parity test pins that the difference does not change
//!   a single selected fence on these pages.
//!
//! A hand-written line scanner was the previous
//! approach in `karpal-free` and it was wrong twice over: it required a fence to
//! *start* its line, so a blockquoted (`> ```rust`) or list-nested example was
//! invisible to it while mdBook rendered it as a runnable block; and it accepted
//! a four-space-indented ` ```rust ` as a fence when CommonMark makes that an
//! indented code block. `pulldown_cmark` handles containers, fence runs,
//! info-string whitespace, CRLF and unclosed-at-EOF per CommonMark -- which is
//! what mdBook renders.
//!
//! **The rule is opt-out.** Every fenced block whose info string's first token
//! is `rust` (case-sensitive: mdBook's runnable wrapper is produced only for
//! lowercase `rust`) and that does not carry an `ignore` token is a runnable
//! example and must appear in the copy. Tokens are split on `,` and whitespace,
//! so `rust`, `rust,no_run` and `rust  ` are all selected, and `rust,ignore` is
//! not. A schematic -- a fence that cannot compile standalone -- opts out
//! explicitly, in the book, with ` ```rust,ignore `. Nothing about a fence's
//! *body* decides selection: the first line may be a comment, a blank line, a
//! hidden `#` line, an indented `use`, a `struct`/`fn`/attribute, a
//! fully-qualified expression, or a grouped import, and it is still selected.
//! Selection is by the info string alone.
//!
//! The inventory is **derived** on every run from the books themselves -- there
//! is no embedded count to keep in sync. Adding a runnable example to a book
//! without copying it fails here, naming it; leaving an `ignore`-marked fence
//! in the copy fails here too (rustdoc would silently drop it). The two books
//! translate their comments, so an example that appears in both appears in the
//! copy once per distinct body.
//!
//! The pages are read from disk at **runtime**, not with `include_str!`: this
//! test also ships in the published crate, where the repository's `book/`
//! directory does not exist. The README is packaged with the crate and is
//! always checked; the book pages exist only in a repository checkout and are
//! **all-or-nothing** for the known ones. All present: both directions are
//! checked across every page. All absent (`NotFound`): this is the published crate,
//! the book comparison is skipped with a printed line, and bodies in the copy
//! that came from book pages are not stale. Some but not all present: a broken
//! checkout, which fails naming each missing page. A page that is present but
//! **unreadable** for any other reason (permissions, a directory in place of the
//! file) is a failure, not a skip -- fail-open would let a guard that cannot
//! read the book report success.

/// The `Options` mdBook v0.4.40 passes for **these** books.
///
/// `new_cmark_parser` (`src/utils/mod.rs:197-208`) inserts these five
/// unconditionally and adds `ENABLE_SMART_PUNCTUATION` only when the book
/// enables `output.html.smart-punctuation` (`src/config.rs:589-596`: `false` by
/// default, and neither Karpal `book.toml` sets it), so the set the deployed
/// renderer actually uses is these five.
const OPTIONS_0_4_40: pulldown_cmark_0_10::Options = pulldown_cmark_0_10::Options::ENABLE_TABLES
    .union(pulldown_cmark_0_10::Options::ENABLE_FOOTNOTES)
    .union(pulldown_cmark_0_10::Options::ENABLE_STRIKETHROUGH)
    .union(pulldown_cmark_0_10::Options::ENABLE_TASKLISTS)
    .union(pulldown_cmark_0_10::Options::ENABLE_HEADING_ATTRIBUTES);

/// The `Options` mdBook v0.5.3 passes.
///
/// `new_cmark_parser` (`crates/mdbook-markdown/src/lib.rs:44-60`) inserts these
/// five plus `ENABLE_SMART_PUNCTUATION`; the 0.5.3 default `MarkdownOptions`
/// (`lib.rs:33-41`) also enables `ENABLE_DEFINITION_LIST` and `ENABLE_GFM`, which
/// this guard does not. The set has not changed since the guard was written and
/// `both_renderers_agree_on_every_page` pins that it selects the same fences.
const OPTIONS_0_13: pulldown_cmark::Options = pulldown_cmark::Options::ENABLE_TABLES
    .union(pulldown_cmark::Options::ENABLE_FOOTNOTES)
    .union(pulldown_cmark::Options::ENABLE_STRIKETHROUGH)
    .union(pulldown_cmark::Options::ENABLE_TASKLISTS)
    .union(pulldown_cmark::Options::ENABLE_HEADING_ATTRIBUTES)
    .union(pulldown_cmark::Options::ENABLE_SMART_PUNCTUATION);

/// One extractor per parser version, identical apart from the crate it calls.
///
/// Writing it once is what makes the parity test meaningful: the two versions
/// differ only in `Parser`, never in the selection rule.
macro_rules! extractor {
    ($module:ident, $pc:ident, $options:ident) => {
        /// A fence extractor for one `pulldown-cmark` version.
        mod $module {
            use $pc::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

            /// The parser configuration mdBook passes to this version.
            ///
            /// `super::` because a module does not inherit its parent's scope.
            pub const OPTIONS: Options = super::$options;

            /// One fenced code block: where it opens, its info string, its body.
            #[derive(Debug, Clone)]
            pub struct Fence {
                /// 1-based line number of the opening fence.
                pub line: usize,
                /// The info string, trimmed (`rust`, `rust,ignore`, `text`, …).
                pub info: String,
                /// The body, verbatim, with no trailing newline.
                pub body: String,
            }

            /// Every fenced code block in `md`, in document order.
            ///
            /// Fenced blocks are collected **regardless of container**: a fence
            /// inside a blockquote, a list item, or several nested containers is
            /// collected like a top-level one, because that is how mdBook renders
            /// it. Indented code blocks carry no info string and are not fences,
            /// so they are not collected, and a fence is never a block inside a
            /// table cell.
            pub fn fences(md: &str) -> Vec<Fence> {
                let mut out = Vec::new();
                // (opening line, info string) while inside a fenced block.
                let mut open: Option<(usize, String)> = None;
                let mut body = String::new();

                for (event, range) in Parser::new_ext(md, OPTIONS).into_offset_iter() {
                    match event {
                        Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info))) => {
                            let line = md[..range.start].matches('\n').count() + 1;
                            open = Some((line, info.trim().to_string()));
                            body.clear();
                        }
                        Event::End(TagEnd::CodeBlock) => {
                            if let Some((line, info)) = open.take() {
                                // Drop the final newline, as the last line of the block.
                                if body.ends_with('\n') {
                                    body.pop();
                                    if body.ends_with('\r') {
                                        body.pop();
                                    }
                                }
                                out.push(Fence {
                                    line,
                                    info,
                                    body: std::mem::take(&mut body),
                                });
                            }
                        }
                        Event::Text(text) if open.is_some() => body.push_str(&text),
                        _ => {}
                    }
                }
                out
            }

            /// The runnable fences of `md` under this parser version.
            pub fn runnable(md: &str) -> Vec<Fence> {
                fences(md)
                    .into_iter()
                    .filter(|f| super::is_runnable(&f.info))
                    .collect()
            }
        }
    };
}

extractor!(parser_0_13, pulldown_cmark, OPTIONS_0_13);
extractor!(parser_0_4_40, pulldown_cmark_0_10, OPTIONS_0_4_40);

use parser_0_13::Fence;

/// Every fenced code block in `md`, under the parser the crate depends on.
fn fences(md: &str) -> Vec<Fence> {
    parser_0_13::fences(md)
}

/// The runnable fences of `md`, under the parser the crate depends on.
fn runnable(md: &str) -> Vec<Fence> {
    parser_0_13::runnable(md)
}

/// The runnable fences of `md` that are optics examples ([`is_optics_example`]).
///
/// This is the unit the guard works in -- not the page. `examples/basic.md`
/// mixes optics with `karpal_core` and `karpal_diagram` examples, and this
/// crate can compile only its own; a page-level rule would demand the rest.
fn optics_examples(md: &str) -> Vec<Fence> {
    runnable(md)
        .into_iter()
        .filter(|f| is_optics_example(&f.body))
        .collect()
}

/// Is `info` a fence the copy must compile?
///
/// The first token -- split on `,` and whitespace -- must be exactly `rust`;
/// no later token may be `ignore`. `no_run` is selected: it must still
/// compile.
fn is_runnable(info: &str) -> bool {
    let mut tokens = info
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|t| !t.is_empty());
    if tokens.next() != Some("rust") {
        return false;
    }
    !tokens.any(|t| t == "ignore")
}

/// Read a book path, distinguishing "absent" from "unreadable".
///
/// `Ok(None)` is a book this checkout does not have (the published crate).
/// `Err` is a path that exists but cannot be read -- a permission error, or a
/// directory in place of the page -- a failure, never a skip.
fn read_book(path: &str) -> std::io::Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(md) => Ok(Some(md)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// A one-line description of a fence, for failure messages.
fn describe(f: &Fence) -> String {
    let first = f.body.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    format!("line {} (starting `{}`)", f.line, first.trim())
}

/// A short label for a book path, for failure messages.
///
/// The prefix is the repository root, so the label is the path a reader would
/// recognise -- and it keeps the English and Japanese pages distinct.
fn book_label(path: &str) -> String {
    let marker = if path.contains("/book-ja/") {
        "/book-ja/"
    } else {
        "/book/"
    };
    match path.find(marker) {
        Some(i) => path[i + 1..].to_string(),
        None => path.rsplit('/').next().unwrap_or(path).to_string(),
    }
}

/// The distinct runnable **optics** examples of `books`, deduplicated by body.
///
/// The two languages translate their comments, so the same example can appear
/// twice with different bodies; both must be copied.
fn inventory(books: &[(&str, String)]) -> Vec<(String, Fence)> {
    let mut inv: Vec<(String, Fence)> = Vec::new();
    for (path, md) in books {
        let label = book_label(path);
        for f in optics_examples(md) {
            if !inv.iter().any(|(_, g)| g.body == f.body) {
                inv.push((label.clone(), f));
            }
        }
    }
    inv
}

/// Runnable book fences that never made it into the copy, one message each.
///
/// **All** misses are collected, so one run names every one of them instead of
/// fix-one-see-the-next.
fn uncopied(books: &[(&str, String)], copy: &[Fence]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (path, md) in books {
        let label = book_label(path);
        for f in optics_examples(md) {
            if !copy.iter().any(|c| c.body == f.body) {
                out.push(format!(
                    "{}. {label} {} is runnable (it carries no `ignore` attribute) but \
                     is not copied into karpal-optics/book-examples.md -- copy it over \
                     so `cargo test --doc` compiles it",
                    out.len() + 1,
                    describe(&f)
                ));
            }
        }
    }
    out
}

/// Copy fences that are not runnable examples of the books, one message each.
///
/// Covers both a stale copy (the example was removed from the book) and an
/// `ignore` that was added in the book after the copy was made.
fn stale(inv: &[(String, Fence)], copy: &[Fence]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for f in copy {
        if !inv.iter().any(|(_, g)| g.body == f.body) {
            out.push(format!(
                "{}. book-examples.md {} is not a runnable fence in any of the guarded \
                 pages -- it was removed from the book or marked `ignore` there; drop \
                 it from the copy",
                out.len() + 1,
                describe(f)
            ));
        }
    }
    out
}

/// The line printed when this checkout has no book pages at all.
///
/// That is the published crate: `README.md` and `book-examples.md` ship, the
/// book pages under `../book/` and `../book-ja/` do not.
const NO_BOOKS_SKIP: &str = "skip: no books in this checkout";

/// The file `cargo package` writes beside the normalised `Cargo.toml` of every
/// packaged crate, and that a repository checkout never has.
///
/// It is the one positive sign of the published layout, and **every skip needs
/// it**: the guard skips a comparison only when the input is absent *and* this
/// file is present. Absent without it is a checkout that has lost a page, and
/// that fails -- deleting the books, or `netlify.toml`, must not silence the
/// guard that watches them.
const PACKAGED_MARKER: &str = "Cargo.toml.orig";

/// The book pages known to carry runnable optics examples -- five per language.
///
/// Every one of them must be present in a checkout. They are a floor, not a
/// ceiling: [`optic_pages_under`] also walks both books for *any* page whose
/// runnable fences import the crate. (Round 3, R3-5: the introduction and two
/// example pages carried optics examples that no guard compiled, because the
/// list of pages was hand-maintained and these three were never on it.)
const KNOWN_OPTICS_PAGES: [&str; 10] = [
    "book/src/reference/optics.md",
    "book/src/examples/domain-model-optics.md",
    "book/src/examples/basic.md",
    "book/src/examples/data-transformation.md",
    "book/src/introduction.md",
    "book-ja/src/reference/optics.md",
    "book-ja/src/examples/domain-model-optics.md",
    "book-ja/src/examples/basic.md",
    "book-ja/src/examples/data-transformation.md",
    "book-ja/src/introduction.md",
];

/// Where the guard walks for optics pages, relative to a repository root.
const BOOK_ROOTS: [&str; 2] = ["book/src", "book-ja/src"];

/// The fourteen public optic names, for recognising an example that reaches them
/// through `karpal_std`'s re-export rather than `karpal_optics` directly.
const OPTIC_NAMES: [&str; 14] = [
    "Optic",
    "Lens",
    "Prism",
    "Iso",
    "Traversal",
    "Getter",
    "Setter",
    "Fold",
    "Review",
    "SimpleLens",
    "SimplePrism",
    "SimpleIso",
    "SimpleTraversal",
    "SimpleSetter",
];

/// Is `needle` in `hay` as a whole identifier? (`Fold` is not `Foldable`.)
fn has_word(hay: &str, needle: &str) -> bool {
    let is_ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
    hay.match_indices(needle).any(|(at, _)| {
        let before = !hay[..at].chars().next_back().is_some_and(is_ident);
        let after = !hay[at + needle.len()..]
            .chars()
            .next()
            .is_some_and(is_ident);
        before && after
    })
}

/// Is this runnable fence an *optics* example?
///
/// It is one iff it imports the crate: `karpal_optics`, or `karpal_std`
/// together with an optic name. That is exactly what lets a fence compile
/// standalone against this crate, which is what the copy does with it. A
/// fragment that merely sketches `pub struct Lens<…> { … }`, an ASCII diagram
/// mis-fenced as `rust`, or a `karpal_core` example with "fold" in a comment is
/// not an example, and is left to its own page.
fn is_optics_example(body: &str) -> bool {
    body.contains("karpal_optics")
        || (body.contains("karpal_std") && OPTIC_NAMES.iter().any(|n| has_word(body, n)))
}

/// Every `*.md` under `dir`, recursively, sorted by path.
fn markdown_pages_under(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "md") {
                out.push(path);
            }
        }
    }
    let mut pages = Vec::new();
    walk(dir, &mut pages);
    pages.sort();
    pages
}

/// The optics pages under `root`: the known ones, present or not, plus every
/// other page discovery finds, English tree first, each once -- and the pages
/// discovery could not read, which [`check`] reports as failures.
fn optic_pages_under(root: &std::path::Path) -> (Vec<String>, Vec<String>) {
    let mut pages: Vec<String> = KNOWN_OPTICS_PAGES
        .iter()
        .map(|rel| root.join(rel).to_string_lossy().into_owned())
        .collect();
    let mut unreadable = Vec::new();
    for rel in BOOK_ROOTS {
        for page in markdown_pages_under(&root.join(rel)) {
            let path = page.to_string_lossy().into_owned();
            if pages.contains(&path) {
                continue;
            }
            match read_book(&path) {
                Ok(Some(md)) => {
                    if !optics_examples(&md).is_empty() {
                        pages.push(path);
                    }
                }
                Ok(None) => {}
                Err(e) => unreadable.push(format!(
                    "{path}: {e} -- discovery walked into a page it cannot read"
                )),
            }
        }
    }
    (pages, unreadable)
}

/// The paths the guard compares, so a test can point it at a fabricated tree.
struct GuardPaths {
    /// [`PACKAGED_MARKER`], in the crate root.
    packaged: String,
    /// The doctest source rustdoc compiles; always present in the crate.
    copy: String,
    /// The crate README; always present in the crate.
    readme: String,
    /// The optics pages -- the known ones (present or not) and the discovered
    /// ones -- in the order the inventory is built in.
    books: Vec<String>,
    /// Pages discovery could not read. Never skipped over.
    unreadable: Vec<String>,
}

impl GuardPaths {
    /// The real checkout: `book/` and `book-ja/` beside the crate directory.
    fn repository() -> Self {
        let crate_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let (books, unreadable) = optic_pages_under(
            crate_dir
                .parent()
                .expect("the crate directory has a parent"),
        );
        Self {
            packaged: crate_dir
                .join(PACKAGED_MARKER)
                .to_string_lossy()
                .into_owned(),
            copy: crate_dir
                .join("book-examples.md")
                .to_string_lossy()
                .into_owned(),
            readme: crate_dir.join("README.md").to_string_lossy().into_owned(),
            books,
            unreadable,
        }
    }
}

/// What the guard found, for the caller to print.
#[derive(Debug)]
struct Outcome {
    /// `Some(line)` when the book pages are absent and the comparison is
    /// skipped; `None` in a full checkout.
    notice: Option<&'static str>,
    /// Page label, fenced blocks, runnable examples -- in check order.
    pages: Vec<(String, usize, usize)>,
    /// Distinct runnable examples across the checked pages.
    inventory: usize,
    /// Fences in the copy `cargo test --doc` compiles.
    copy_fences: usize,
}

/// The failure message for a page that exists but cannot be read.
fn unreadable(path: &str, e: std::io::Error) -> String {
    format!(
        "cannot read {path}: {e} -- the page exists but is unreadable. An \
         unreadable book is a guard failure, not an absent one; fix the \
         permissions rather than skipping the check"
    )
}

/// Run the guard against `paths`.
///
/// The README and the book pages are checked **independently**. The README is
/// always packaged, so every runnable fence in it must appear in the copy. The
/// book pages are all-or-nothing: every known page present, both directions are
/// checked across every page, discovered ones included; all absent *and*
/// [`PACKAGED_MARKER`] present, this is the published crate and the book
/// comparison is skipped; all absent with no marker, or any known page missing,
/// is a broken checkout and fails, naming what is missing.
fn check(paths: &GuardPaths) -> Result<Outcome, String> {
    let readme = match read_book(&paths.readme) {
        Ok(Some(md)) => md,
        Ok(None) => {
            return Err(format!(
                "{} is missing: the crate README ships with every package, and it is \
                 the one page the guard can always check -- restore it",
                paths.readme
            ));
        }
        Err(e) => return Err(unreadable(&paths.readme, e)),
    };

    if !paths.unreadable.is_empty() {
        return Err(paths.unreadable.join("\n"));
    }

    let mut present: Vec<(&str, String)> = Vec::new();
    let mut absent: Vec<&str> = Vec::new();
    for path in &paths.books {
        match read_book(path) {
            Ok(Some(md)) => present.push((path.as_str(), md)),
            Ok(None) => absent.push(path.as_str()),
            Err(e) => return Err(unreadable(path, e)),
        }
    }

    // Only the known pages can be absent: a discovered page exists by
    // construction.
    let books_skipped = present.is_empty();
    if books_skipped && !std::path::Path::new(&paths.packaged).exists() {
        return Err(format!(
            "no book page is present in this checkout and {} does not exist, so this \
             is not a packaged crate. A repository checkout carries all {} known \
             optics pages; the guard does not skip because they were removed, \
             renamed or not checked out.",
            paths.packaged,
            KNOWN_OPTICS_PAGES.len()
        ));
    }
    if !books_skipped && !absent.is_empty() {
        return Err(format!(
            "{} of the {} known optics book pages are missing from this checkout:\n{}\nA \
             repository checkout must carry all of them; only the published crate, \
             which has none, skips the book comparison. Restore the page(s) rather \
             than leaving the guard half-blind.",
            absent.len(),
            KNOWN_OPTICS_PAGES.len(),
            absent
                .iter()
                .map(|path| format!("  - {} is absent", book_label(path)))
                .collect::<Vec<_>>()
                .join("\n")
        ));
    }

    let copy = std::fs::read_to_string(&paths.copy)
        .map_err(|e| format!("cannot read {}: {e}", paths.copy))?;
    let copy_fences = fences(&copy);

    // rustdoc only collects what the copy's info strings select, so every fence
    // in the copy must be selected -- an `ignore` here is invisible. This does
    // not depend on the book pages, so it holds in the packaged crate too.
    for f in &copy_fences {
        if !is_runnable(&f.info) {
            return Err(format!(
                "book-examples.md {} is marked `{}`; rustdoc would skip it. Copy \
                 runnable fences over bare (```rust) and drop ones the book marks \
                 `ignore`.",
                describe(f),
                f.info
            ));
        }
    }

    // README first, then the books, English first -- the order the inventory has
    // always been built in.
    let mut pages: Vec<(&str, String)> = Vec::with_capacity(1 + present.len());
    pages.push((paths.readme.as_str(), readme));
    pages.extend(present);

    // 1. Every runnable page fence is in the copy. With the books absent this
    //    checks the README alone, which is the only page a packaged crate has.
    let missing = uncopied(&pages, &copy_fences);
    if !missing.is_empty() {
        return Err(format!(
            "{} runnable book example(s) are missing from \
             karpal-optics/book-examples.md:\n{}",
            missing.len(),
            missing.join("\n")
        ));
    }

    let inv = inventory(&pages);

    // 2. The copy carries nothing the pages do not: no stale copies, and no
    //    fence a page has since marked `ignore`. Without the book pages there is
    //    nothing to prove that a body sourced from a book is stale, so this
    //    direction is skipped rather than guessed.
    if !books_skipped {
        let extra = stale(&inv, &copy_fences);
        if !extra.is_empty() {
            return Err(format!(
                "{} fence(s) in karpal-optics/book-examples.md are not runnable \
                 book examples:\n{}",
                extra.len(),
                extra.join("\n")
            ));
        }

        // 3. Counts agree, so duplicates inside the copy cannot hide.
        if copy_fences.len() != inv.len() {
            return Err(format!(
                "book-examples.md carries {} fences, the books carry {} runnable \
                 examples",
                copy_fences.len(),
                inv.len()
            ));
        }
    }

    Ok(Outcome {
        notice: books_skipped.then_some(NO_BOOKS_SKIP),
        pages: pages
            .iter()
            .map(|(path, md)| {
                (
                    book_label(path),
                    fences(md).len(),
                    optics_examples(md).len(),
                )
            })
            .collect(),
        inventory: inv.len(),
        copy_fences: copy_fences.len(),
    })
}

/// The guard: every runnable example in the guarded pages is compiled, and the copy
/// carries nothing else.
#[test]
fn every_runnable_book_example_is_compiled() {
    let outcome = check(&GuardPaths::repository()).unwrap_or_else(|e| panic!("{e}"));

    // The published crate has no book pages: the book comparison is skipped.
    if let Some(notice) = outcome.notice {
        println!("{notice}");
        return;
    }

    // Printed for the record: the inventory is derived, never embedded.
    for (label, fenced, runnable) in &outcome.pages {
        println!("{label}: {fenced} fenced blocks, {runnable} runnable");
    }
    println!(
        "inventory: {} distinct runnable examples from {} page(s); copy: {} fences",
        outcome.inventory,
        outcome.pages.len(),
        outcome.copy_fences
    );
}

/// A path that does not exist classifies as **absent**, not as a read error.
/// Whether absence is a skip or a failure is `check`'s decision -- a skip also
/// needs [`PACKAGED_MARKER`], which only the published crate has.
#[test]
fn a_missing_page_classifies_as_absent_not_unreadable() {
    let missing = std::env::temp_dir().join("karpal-optics-guard-no-such-page.md");
    let _ = std::fs::remove_file(&missing);
    assert!(
        read_book(&missing.to_string_lossy())
            .expect("a missing page is not an error")
            .is_none(),
        "a `NotFound` path must classify as absent"
    );
}

/// The extractor selects every evasion form the old `use karpal_` heuristic
/// skipped: selection depends on the info string, never on the first line.
#[test]
fn every_evasion_form_is_selected() {
    // The invalid line: `x * "ten"` cannot typecheck.
    const BAD: &str =
        r#"let _ = Lens::new(|v: &i32| *v, |_old: i32, b: i32| b).set(1, 2) * "ten";"#;
    const USES: &str = "use karpal_optics::Lens;";

    let forms: [(&str, String); 10] = [
        (
            "comment-first",
            format!("```rust\n// a comment comes first\n{USES}\n{BAD}\n```"),
        ),
        ("blank-first", format!("```rust\n\n{USES}\n{BAD}\n```")),
        (
            "hidden-first",
            format!("```rust\n# let _hidden = 3i32;\n{USES}\n{BAD}\n```"),
        ),
        (
            "indented-import",
            format!("```rust\n    {}\n{BAD}\n```", USES.replace('\n', "\n    ")),
        ),
        (
            "struct-first",
            format!("```rust\nstruct Marker;\n{USES}\n{BAD}\n```"),
        ),
        ("fn-first", format!("```rust\nfn helper() {{}}\n{USES}\n{BAD}\n```")),
        (
            "attribute-first",
            format!("```rust\n#[derive(Debug)]\nstruct Marker;\n{USES}\n{BAD}\n```"),
        ),
        (
            "fully-qualified",
            "```rust\nlet _ = karpal_optics::Lens::new(|v: &i32| *v, |_o: i32, b: i32| b).set(1, 2) * \"ten\";\n```".to_string(),
        ),
        (
            "grouped-import",
            "```rust\nuse karpal_optics::{Lens, Prism};\nlet _ = Lens::new(|v: &i32| *v, |_o: i32, b: i32| b).set(1, 2) * \"ten\";\n```".to_string(),
        ),
        ("rust,no_run", format!("```rust,no_run\n{USES}\n{BAD}\n```")),
    ];

    for (name, md) in &forms {
        let selected = runnable(md);
        assert_eq!(
            selected.len(),
            1,
            "the `{name}` fence must be selected as a runnable example; got {}",
            selected.len()
        );
        assert!(
            selected[0].body.contains("* \"ten\""),
            "the `{name}` fence was selected but its body came out wrong"
        );
    }
}

/// A tilde fence is a fence: `~~~rust` is selected, `~~~rust,ignore` is not.
#[test]
fn tilde_fences_follow_the_same_rule() {
    assert_eq!(runnable("~~~rust\nlet x = 1;\n~~~").len(), 1);
    assert_eq!(runnable("~~~ rust\nlet x = 1;\n~~~").len(), 1);
    assert!(runnable("~~~rust,ignore\nlet x = 1;\n~~~").is_empty());
    assert!(runnable("~~~text\nlet x = 1;\n~~~").is_empty());
}

/// The opt-out is explicit and by info string; nothing else deselects.
#[test]
fn ignore_is_the_only_opt_out() {
    assert!(is_runnable("rust"));
    assert!(is_runnable("rust,no_run"));
    assert!(is_runnable("rust, no_run"));
    assert!(!is_runnable("rust,ignore"));
    assert!(!is_runnable("rust,no_run,ignore"));
    assert!(!is_runnable("text"));
    assert!(!is_runnable(""));
    assert!(!is_runnable("rustx"));
}

// --- Regressions: the container and fence shapes a hand parser gets wrong ---

/// (a) A blockquoted `rust` fence **is** a runnable block: mdBook renders it
/// with the same `class="playground"` runnable wrapper it gives a top-level
/// one, so it must be selected. A line scanner that requires the fence to start
/// its line misses this entirely.
#[test]
fn blockquoted_rust_fence_is_selected() {
    let md = "> ```rust\n> let _ = 1 * \"ten\";\n> ```\n";
    let selected = runnable(md);
    assert_eq!(
        selected.len(),
        1,
        "a blockquoted `rust` fence is rendered as a runnable example by mdBook \
         and must be selected"
    );
    assert_eq!(selected[0].body, "let _ = 1 * \"ten\";");
}

/// (b) A `rust` fence nested in a list item is a runnable block too.
#[test]
fn list_nested_rust_fence_is_selected() {
    let md = "1. Step one:\n\n   ```rust\n   let _ = 1 * \"ten\";\n   ```\n";
    let selected = runnable(md);
    assert_eq!(
        selected.len(),
        1,
        "a list-nested `rust` fence is rendered as a runnable example by mdBook \
         and must be selected"
    );
    assert_eq!(selected[0].body, "let _ = 1 * \"ten\";");
}

/// (c) A `rust` fence quoted inside a four-backtick `text` fence is literal
/// text, not a code block: it is not selected.
#[test]
fn rust_inside_a_longer_text_fence_is_not_selected() {
    let md = "````text\n```rust\nlet _ = 1 * \"ten\";\n```\n````\n";
    assert!(
        runnable(md).is_empty(),
        "a ```rust fence inside a four-backtick `text` block is literal text"
    );
    // ...and the outer `text` block is the only fence seen.
    let all = fences(md);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].info, "text");
}

/// (d) Four-space-indented ` ```rust ` is an *indented code block*, not a
/// fence: CommonMark gives it no info string, mdBook renders it inert, and it
/// must not be selected. A line scanner false-positives here.
#[test]
fn indented_fence_like_text_is_not_selected() {
    let md = "    ```rust\n    let _ = 1;\n    ```\n";
    assert!(
        fences(md).is_empty(),
        "four-space indentation makes this an indented code block, not a fence"
    );
    assert!(runnable(md).is_empty());
}

/// (e) Trailing whitespace in the info string does not deselect a fence.
#[test]
fn info_string_trailing_space_still_selects() {
    let md = "```rust  \nlet _ = 1;\n```\n";
    let selected = runnable(md);
    assert_eq!(selected.len(), 1);
    assert_eq!(selected[0].info, "rust");
}

/// (f) `RUST` is not selected. mdBook emits `class="language-RUST"` with no
/// runnable wrapper for an uppercase info string, so rustdoc would not compile
/// it either; `rust` is case-sensitive on both sides.
#[test]
fn uppercase_info_string_is_not_selected() {
    let md = "```RUST\nlet _ = 1;\n```\n";
    let all = fences(md);
    assert_eq!(all.len(), 1, "the block is still a fence");
    assert_eq!(all[0].info, "RUST");
    assert!(
        runnable(md).is_empty(),
        "mdBook gives `RUST` no runnable wrapper, so it is not an example"
    );
}

/// (g) A fence cannot be a block inside a table cell: CommonMark has no block
/// structure there, so the rows are inline text and there is no runnable
/// example to copy. `ENABLE_TABLES` is what makes this a table at all.
#[test]
fn table_cell_rust_is_not_a_fence() {
    let md = "| a | b |\n|---|---|\n| ```rust | let _ = 1; |\n";
    assert!(
        fences(md).is_empty(),
        "a ```rust inside a table row is inline text, not a code block"
    );
    assert!(runnable(md).is_empty());
}

/// (h) A book that exists but cannot be read is an **error**, not an absence.
///
/// This is the fail-closed regression: discarding the read error
/// (`Result::ok`) turns a permission error into "no book" and lets the guard
/// pass. A directory in place of the page is the same failure, without needing
/// a mode bit.
#[test]
fn unreadable_book_is_an_error_not_an_absence() {
    // A readable path is the book.
    let dir = std::env::temp_dir().join(format!("karpal-optics-guard-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let path = dir.join("book.md");
    std::fs::write(&path, "```rust\nlet _ = 1;\n```\n").expect("write temp book");
    let path_str = path.to_string_lossy().to_string();
    assert!(
        read_book(&path_str)
            .expect("a readable book is not an error")
            .is_some(),
        "a readable path must classify as present"
    );

    // A directory in place of the page exists but cannot be read as text.
    let in_place = dir.to_string_lossy().to_string();
    let err = read_book(&in_place)
        .expect_err("a directory in place of the page must be an error, not an absence");
    assert_ne!(
        err.kind(),
        std::io::ErrorKind::NotFound,
        "a directory that exists must not classify as absent, got {err:?}"
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).expect("chmod 000");
        // Root (and some filesystems) ignore mode bits; a guard that cannot be
        // made unreadable here cannot be exercised, so say so and stop.
        if std::fs::read_to_string(&path).is_ok() {
            println!(
                "skip: chmod 000 does not deny reads here (running as root, or the \
                 filesystem ignores mode bits) -- the unreadable-book path is not \
                 exercisable on this platform"
            );
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
                .expect("restore mode");
            let _ = std::fs::remove_dir_all(&dir);
            return;
        }

        let err = read_book(&path_str)
            .expect_err("a `chmod 000` book is unreadable and must be an error, not an absence");
        assert_eq!(
            err.kind(),
            std::io::ErrorKind::PermissionDenied,
            "an unreadable book must classify as an error, got {err:?}"
        );

        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
            .expect("restore mode");
    }

    #[cfg(not(unix))]
    println!("skip: file modes are not settable on this platform");

    let _ = std::fs::remove_dir_all(&dir);
}

/// (i) A `rust` fence nested in a footnote definition **is** a runnable block:
/// mdBook parses with `ENABLE_FOOTNOTES` and renders it as a playground block,
/// so the guard's parser must be configured the same way or it misses it. With
/// the default `Options::empty()` the footnote is not parsed and the event is
/// never emitted.
#[test]
fn footnote_nested_rust_fence_is_selected() {
    let md = "Here.[^f]\n\n[^f]: ```rust\n    let _ = 5 * \"ten\";\n    ```\n";
    let selected = runnable(md);
    assert_eq!(
        selected.len(),
        1,
        "a `rust` fence nested in a footnote definition is rendered as a runnable \
         example by mdBook and must be selected"
    );
    assert_eq!(selected[0].body, "let _ = 5 * \"ten\";");
}

/// (j) Every missing copy is reported, not just the first.
///
/// One run must name all of them: fixing one and re-running to find the next is
/// the failure mode this test pins down.
#[test]
fn every_missing_copy_is_reported() {
    let books: Vec<(&str, String)> = vec![(
        "/repo/book/src/reference/optics.md",
        "```rust\nlet a = karpal_optics::Getter::<u8, u8>::new(|b: &u8| *b);\n```\n\n```rust\nlet b = karpal_optics::Review::<u8, u8>::new(|b| b);\n```\n".to_string(),
    )];
    let missing = uncopied(&books, &[]);
    assert_eq!(missing.len(), 2, "both missing copies must be reported");
    assert!(
        missing[0].contains("let a = karpal_optics::Getter::<u8, u8>::new(|b: &u8| *b);"),
        "{}",
        missing[0]
    );
    assert!(
        missing[1].contains("let b = karpal_optics::Review::<u8, u8>::new(|b| b);"),
        "{}",
        missing[1]
    );
    assert!(missing[0].starts_with("1. "), "{}", missing[0]);
    assert!(missing[1].starts_with("2. "), "{}", missing[1]);

    // The same in the other direction: two stale copy fences, both named.
    let copy = fences(
        "```rust\nlet c = karpal_optics::Fold::<u8, u8>::new(|b: &u8| vec![*b]);\n```\n\n```rust\nlet d = karpal_optics::Setter::<u8, u8, u8, u8>::new(|s, k: &dyn Fn(u8) -> u8| k(s));\n```\n",
    );
    let extra = stale(&[], &copy);
    assert_eq!(extra.len(), 2, "both stale copies must be reported");
    assert!(
        extra[0].contains("let c = karpal_optics::Fold::<u8, u8>::new(|b: &u8| vec![*b]);"),
        "{}",
        extra[0]
    );
    assert!(
        extra[1].contains(
            "let d = karpal_optics::Setter::<u8, u8, u8, u8>::new(|s, k: &dyn Fn(u8) -> u8| k(s));"
        ),
        "{}",
        extra[1]
    );
}

/// (k) Line numbers are counted through multi-byte text, which matters on the
/// Japanese page: the count is over `\n` in the byte slice before the fence, so
/// a CJK paragraph must not shift it.
#[test]
fn line_numbers_survive_multibyte_prose() {
    let md = "# オプティクス\n\nこれは日本語の散文です。\n\n```rust\nlet _ = 1;\n```\n";
    let all = fences(md);
    assert_eq!(all.len(), 1);
    assert_eq!(
        all[0].line, 5,
        "the fence opens on line 5 even though the prose above is multi-byte"
    );

    let path = "/repo/book-ja/src/reference/optics.md";
    assert_eq!(book_label(path), "book-ja/src/reference/optics.md");
    assert_eq!(
        book_label("/repo/book/src/reference/optics.md"),
        "book/src/reference/optics.md"
    );
}

// --- Regressions: the packaged layout, and renderer parity (R2-7, R2-8) ---

/// The mdBook releases whose markdown renderer this guard knows, and the
/// `pulldown-cmark` each one embeds.
///
/// `0.4.40` is what `netlify.toml` deploys (`Cargo.toml:30` pins
/// `pulldown-cmark 0.10.0`); `0.5.3` is the library the old header cited
/// (`Cargo.toml:54` pins `pulldown-cmark 0.13.3`).
const RENDERERS: [(&str, &str); 2] = [
    ("0.4.40", "pulldown-cmark 0.10"),
    ("0.5.3", "pulldown-cmark 0.13"),
];

/// The pinned mdBook release download `netlify.toml` builds the site with.
const MDBOOK_RELEASE_URL: &str = "https://github.com/rust-lang/mdBook/releases/download/v";

/// A scratch directory under the system temp dir, emptied first.
fn scratch_dir(tag: &str) -> std::path::PathBuf {
    let dir =
        std::env::temp_dir().join(format!("karpal-optics-guard-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

/// `GuardPaths` rooted at `root`, with the README and the copy at its top and
/// the book pages wherever discovery finds them.
fn paths_under(root: &std::path::Path) -> GuardPaths {
    let (books, unreadable) = optic_pages_under(root);
    GuardPaths {
        packaged: root.join(PACKAGED_MARKER).to_string_lossy().into_owned(),
        copy: root.join("book-examples.md").to_string_lossy().into_owned(),
        readme: root.join("README.md").to_string_lossy().into_owned(),
        books,
        unreadable,
    }
}

/// Write `rel` (creating parents) under `root`.
fn write_under(root: &std::path::Path, rel: &str, contents: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("create parent dirs");
    }
    std::fs::write(&path, contents).expect("write fixture file");
}

/// A one-line rendering of a fence from either parser version.
fn show(f: Option<&(usize, String, String)>) -> String {
    match f {
        Some((line, info, body)) => format!("line {line}, info `{info}`, body {body:?}"),
        None => "no such fence".to_string(),
    }
}

/// The mdBook version `netlify.toml` deploys, from its build command.
fn deployed_mdbook_version(toml: &str) -> Result<String, String> {
    let at = toml.find(MDBOOK_RELEASE_URL).ok_or_else(|| {
        format!(
            "netlify.toml's build command carries no `{MDBOOK_RELEASE_URL}<version>` \
             download, so the guard cannot tell which mdBook renders the site; \
             restore the pinned release URL"
        )
    })?;
    let version: String = toml[at + MDBOOK_RELEASE_URL.len()..]
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    if version.is_empty() {
        return Err(format!(
            "netlify.toml's build command has `{MDBOOK_RELEASE_URL}` with no version \
             after it; the guard cannot tell which mdBook renders the site"
        ));
    }
    Ok(version)
}

/// (l) The published crate: `README.md` and `book-examples.md` are packaged, the
/// book pages are not. The book comparison is skipped with one line, the
/// copy's book-sourced bodies are not reported stale -- and the README is still
/// checked, so a README fence missing from the copy fails naming it.
#[test]
fn packaged_crate_skips_the_book_comparison() {
    let root = scratch_dir("packaged-layout");
    // `cargo package` leaves this beside the normalised manifest in every crate.
    write_under(
        &root,
        PACKAGED_MARKER,
        "# the original manifest
",
    );
    write_under(
        &root,
        "README.md",
        "```rust\nlet readme = karpal_optics::Lens::<u8, u8, u8, u8>::new(|b: &u8| *b, |_, b| b);\n```\n",
    );
    write_under(
        &root,
        "book-examples.md",
        "```rust\nlet readme = karpal_optics::Lens::<u8, u8, u8, u8>::new(|b: &u8| *b, |_, b| b);\n```\n\n```rust\nlet only_in_the_book = karpal_optics::Review::<u8, u8>::new(|b| b);\n```\n",
    );

    let outcome = check(&paths_under(&root))
        .unwrap_or_else(|e| panic!("a packaged crate is a skip, not a failure:\n{e}"));

    assert_eq!(
        outcome.notice,
        Some(NO_BOOKS_SKIP),
        "the packaged crate must report `{NO_BOOKS_SKIP}`"
    );
    assert!(
        outcome
            .notice
            .unwrap()
            .contains("skip: no books in this checkout"),
        "the skip line must say so"
    );
    assert_eq!(
        outcome.pages.len(),
        1,
        "only the README is compared when the books are absent"
    );
    assert_eq!(outcome.pages[0].0, "README.md");
    assert_eq!(
        outcome.copy_fences, 2,
        "the copy's book-sourced body is not stale in this state"
    );

    // The README direction is independent of the books: a README fence missing
    // from the copy still fails, naming it and its line.
    write_under(
        &root,
        "README.md",
        "```rust\nlet readme = karpal_optics::Lens::<u8, u8, u8, u8>::new(|b: &u8| *b, |_, b| b);\n```\n\n```rust\nlet readme_again = karpal_optics::Getter::<u8, u8>::new(|b: &u8| *b);\n```\n",
    );
    let err = check(&paths_under(&root))
        .expect_err("a README fence missing from the copy must fail in any layout");
    assert!(err.contains("README.md line 5"), "{err}");
    assert!(
        err.contains("let readme_again = karpal_optics::Getter::<u8, u8>::new(|b: &u8| *b);"),
        "{err}"
    );

    let _ = std::fs::remove_dir_all(&root);
}

/// (l′) Absence alone is not a skip. A checkout with every book page removed
/// and no [`PACKAGED_MARKER`] is a checkout that lost its books: the guard fails
/// rather than going quiet, and says why. Creating the marker -- and nothing
/// else -- is what turns the same tree into the packaged layout.
#[test]
fn removed_books_do_not_skip_the_guard_without_the_packaged_marker() {
    let root = scratch_dir("books-removed");
    write_under(
        &root,
        "README.md",
        "```rust\nlet readme = karpal_optics::Lens::<u8, u8, u8, u8>::new(|b: &u8| *b, |_, b| b);\n```\n",
    );
    write_under(
        &root,
        "book-examples.md",
        "```rust\nlet readme = karpal_optics::Lens::<u8, u8, u8, u8>::new(|b: &u8| *b, |_, b| b);\n```\n",
    );

    let err = check(&paths_under(&root))
        .expect_err("no book page and no Cargo.toml.orig is a broken checkout, not a crate");
    assert!(
        err.contains(PACKAGED_MARKER),
        "the failure must name the marker: {err}"
    );
    assert!(err.contains("not a packaged crate"), "{err}");

    write_under(&root, PACKAGED_MARKER, "# the original manifest\n");
    let outcome = check(&paths_under(&root))
        .unwrap_or_else(|e| panic!("with the marker this is the packaged layout:\n{e}"));
    assert_eq!(outcome.notice, Some(NO_BOOKS_SKIP));

    let _ = std::fs::remove_dir_all(&root);
}

/// (m) One of the known optics pages missing is a broken checkout, not a partial
/// skip: the failure names the page that is missing, and only it.
#[test]
fn a_partially_missing_book_tree_fails_closed() {
    let root = scratch_dir("one-book-missing");
    write_under(
        &root,
        "README.md",
        "```rust\nlet readme = karpal_optics::Lens::<u8, u8, u8, u8>::new(|b: &u8| *b, |_, b| b);\n```\n",
    );
    write_under(
        &root,
        "book-examples.md",
        "```rust\nlet readme = karpal_optics::Lens::<u8, u8, u8, u8>::new(|b: &u8| *b, |_, b| b);\n```\n",
    );
    let missing = "book-ja/src/examples/domain-model-optics.md";
    for rel in KNOWN_OPTICS_PAGES {
        if rel != missing {
            write_under(
                &root,
                rel,
                "```rust\nlet readme = karpal_optics::Lens::<u8, u8, u8, u8>::new(|b: &u8| *b, |_, b| b);\n```\n",
            );
        }
    }

    let err =
        check(&paths_under(&root)).expect_err("one missing book page must fail closed, not skip");

    assert!(
        err.contains(&format!(
            "1 of the {} known optics book pages",
            KNOWN_OPTICS_PAGES.len()
        )),
        "{err}"
    );
    assert!(
        err.contains(missing),
        "the failure must name the missing page: {err}"
    );
    assert!(
        !err.contains("- book/src/reference/optics.md"),
        "a page that is present must not be reported missing: {err}"
    );

    let _ = std::fs::remove_dir_all(&root);
}

/// (m2) Discovery, not a list: an optics example on a page nobody registered is
/// found by the walk and demanded in the copy -- the round-3 finding (R3-5),
/// where `introduction.md` and two example pages carried uncompiled optics.
#[test]
fn a_new_optics_page_is_discovered_and_must_be_in_the_copy() {
    let root = scratch_dir("new-optics-page");
    write_under(
        &root,
        "README.md",
        "```rust\nlet readme = karpal_optics::Lens::<u8, u8, u8, u8>::new(|b: &u8| *b, |_, b| b);\n```\n",
    );
    let mut copy = String::from(
        "```rust\nlet readme = karpal_optics::Lens::<u8, u8, u8, u8>::new(|b: &u8| *b, |_, b| b);\n```\n",
    );
    for rel in KNOWN_OPTICS_PAGES {
        write_under(
            &root,
            rel,
            "```rust\nlet readme = karpal_optics::Lens::<u8, u8, u8, u8>::new(|b: &u8| *b, |_, b| b);\n```\n",
        );
    }
    let new_page = "book/src/examples/new.md";
    let body = "use karpal_optics::SimpleLens;\nlet doubled: SimpleLens<u8, u8> = SimpleLens::new(|b: &u8| b * 2, |_, b| b / 2);\nassert_eq!(doubled.get(&3), 6);\n";
    write_under(&root, new_page, &format!("Prose.\n\n```rust\n{body}```\n"));
    write_under(&root, "book-examples.md", &copy);

    let paths = paths_under(&root);
    assert!(
        paths.books.iter().any(|p| p.ends_with(new_page)),
        "discovery must list the unregistered page: {:?}",
        paths.books
    );
    let err = check(&paths).expect_err("an optics example on any page must be in the copy");
    assert!(err.contains("examples/new.md line 3"), "{err}");
    assert!(err.contains("use karpal_optics::SimpleLens;"), "{err}");

    copy.push_str(&format!("\n```rust\n{body}```\n"));
    write_under(&root, "book-examples.md", &copy);
    let outcome = check(&paths_under(&root)).unwrap_or_else(|e| panic!("copied, so in step:\n{e}"));
    assert_eq!(
        outcome.inventory, 2,
        "the README body and the new one: {outcome:?}"
    );
    assert!(
        outcome.pages.iter().any(|(label, _, _)| label == new_page),
        "{:?}",
        outcome.pages
    );

    let _ = std::fs::remove_dir_all(&root);
}

/// (m3) What counts as an optics example: an import of the crate. A struct
/// sketch, a diagram mis-fenced as `rust`, a `karpal_core` example with "fold"
/// in a comment, and a non-optics `karpal_std` user do not -- each of those is
/// on a real book page today.
#[test]
fn discovery_recognises_exactly_an_import_of_the_crate() {
    assert!(is_optics_example(
        "use karpal_optics::{Lens, SimpleLens};\nlet l: SimpleLens<u8, u8> = Lens::new(|b: &u8| *b, |_, b| b);"
    ));
    assert!(is_optics_example(
        "use karpal_std::prelude::*;\nlet t = Traversal::<u8, u8, u8, u8>::new(|v: &u8| vec![*v], |v, k: &dyn Fn(u8) -> u8| k(v));"
    ));
    assert!(!is_optics_example(
        "pub struct Lens<S, T, A, B> {\n    getter: Arc<dyn Fn(&S) -> A + Send + Sync>,\n}"
    ));
    assert!(!is_optics_example(
        "HKT2\n  |\nProfunctor          -- dimap, lmap, rmap            (Iso)\nStrong     Choice                                   (Lens / Prism)"
    ));
    assert!(!is_optics_example(
        "use karpal_core::{Sum, Product, Monoid};\n// Fold a list as a product instead of a sum\nassert_eq!(Sum(3i32).combine(Sum(4)), Sum(7));"
    ));
    assert!(!is_optics_example(
        "use karpal_core::hkt::VecF;\nlet v: VecF<u8> = VecF(vec![1u8]);"
    ));
    assert!(is_optics_example(
        "use karpal_std::{Fold, Monoid};\n// Fold is the read-only family"
    ));
    assert!(!has_word("struct Foldable;", "Fold") && has_word("Fold::new", "Fold"));
}

/// The text `book-examples.md` should have: the hand-written header it already
/// carries, then one fenced block per distinct runnable example -- README
/// first, then the pages in guard order.
fn render_copy(paths: &GuardPaths, current: &str) -> Result<String, String> {
    let (header, _) = current.split_once("<!-- example 1:").ok_or_else(|| {
        "book-examples.md has lost its `<!-- example 1:` marker. The header is          hand-written and this function preserves it; restore the marker"
            .to_string()
    })?;
    let mut pages: Vec<(&str, String)> = Vec::new();
    let readme = read_book(&paths.readme)
        .map_err(|e| format!("cannot read {}: {e}", paths.readme))?
        .ok_or_else(|| format!("{} is missing", paths.readme))?;
    pages.push((paths.readme.as_str(), readme));
    for path in &paths.books {
        match read_book(path) {
            Ok(Some(md)) => pages.push((path.as_str(), md)),
            Ok(None) => {}
            Err(e) => return Err(unreadable(path, e)),
        }
    }
    let mut out = String::from(header.trim_end());
    out.push_str("\n\n");
    for (n, (label, f)) in inventory(&pages).iter().enumerate() {
        out.push_str(&format!(
            "<!-- example {}: {label} line {} -->\n\n```rust\n{}\n```\n\n",
            n + 1,
            f.line,
            f.body
        ));
    }
    while out.ends_with("\n\n") {
        out.pop();
    }
    Ok(out)
}

/// Rewrite `book-examples.md` from the pages. Ignored: it is a tool, not a
/// check. `cargo test -p karpal-optics --test book_examples_sync -- --ignored
/// write_the_copy_from_the_pages --nocapture`
#[test]
#[ignore = "regenerates karpal-optics/book-examples.md; run deliberately"]
fn write_the_copy_from_the_pages() {
    let paths = GuardPaths::repository();
    assert!(
        !std::path::Path::new(&paths.packaged).exists(),
        "the copy is written from a checkout, never from a package"
    );
    let current = std::fs::read_to_string(&paths.copy).expect("read the copy");
    let text = render_copy(&paths, &current).unwrap_or_else(|e| panic!("{e}"));
    if text == current {
        println!("book-examples.md is already in step with the pages");
    } else {
        std::fs::write(&paths.copy, &text).expect("write the copy");
        println!(
            "rewrote {}: {} -> {} bytes, {} examples",
            paths.copy,
            current.len(),
            text.len(),
            text.matches("<!-- example ").count()
        );
    }
}

/// (n) The deployed renderer and the library renderer must select the same
/// `(info, body)` lists on every page, or the guard checks a different set of
/// examples than the site renders.
#[test]
fn both_renderers_agree_on_every_page() {
    let paths = GuardPaths::repository();
    let mut all: Vec<String> = vec![paths.readme];
    all.extend(paths.books);

    let mut compared = 0usize;
    for path in &all {
        let md = match read_book(path) {
            Ok(Some(md)) => md,
            Ok(None) => {
                assert!(
                    std::path::Path::new(&paths.packaged).exists(),
                    "{path} is absent and {} does not exist, so this is not a packaged \
                     crate: a checkout must carry every page the guard compares",
                    paths.packaged
                );
                continue;
            }
            Err(e) => panic!("cannot read {path}: {e} -- an unreadable page is a failure"),
        };

        let library: Vec<(usize, String, String)> = parser_0_13::runnable(&md)
            .into_iter()
            .map(|f| (f.line, f.info, f.body))
            .collect();
        let deployed: Vec<(usize, String, String)> = parser_0_4_40::runnable(&md)
            .into_iter()
            .map(|f| (f.line, f.info, f.body))
            .collect();

        for i in 0..library.len().max(deployed.len()) {
            let (a, b) = (library.get(i), deployed.get(i));
            match (a, b) {
                (Some(a), Some(b)) if a.1 == b.1 && a.2 == b.2 => {}
                _ => panic!(
                    "{}: the two parsers disagree at runnable fence #{}:\n  deployed \
                     mdBook v0.4.40 (pulldown-cmark 0.10): {}\n  library mdBook \
                     v0.5.3 (pulldown-cmark 0.13): {}\nThe guard must select what \
                     the deployed renderer renders; fix the page or the options, not \
                     this test.",
                    book_label(path),
                    i + 1,
                    show(a),
                    show(b)
                ),
            }
        }
        compared += 1;
    }

    if compared == 0 {
        println!("skip: no pages in this checkout -- renderer parity is not exercisable");
        return;
    }
    println!("renderer parity: {compared} page(s) agree under pulldown-cmark 0.10 and 0.13");
}

/// (o) The deployment must not drift from the guard: `netlify.toml`'s pinned
/// mdBook release has to be in [`RENDERERS`]. A deployment change fails here
/// until the guard learns the new renderer's parser.
#[test]
fn deployed_mdbook_version_has_a_known_parser() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../netlify.toml");
    let toml = match read_book(path) {
        Ok(Some(toml)) => toml,
        Ok(None) => {
            let marker = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml.orig");
            assert!(
                std::path::Path::new(marker).exists(),
                "{path} is absent from this checkout and {marker} does not exist, so this \
                 is not a packaged crate: the guard cannot skip the deployment check \
                 because netlify.toml was removed"
            );
            println!(
                "skip: no netlify.toml in this checkout -- the packaged crate cannot \
                 see the deployed mdBook version"
            );
            return;
        }
        Err(e) => panic!("cannot read {path}: {e} -- an unreadable netlify.toml is a failure"),
    };

    let version = deployed_mdbook_version(&toml).unwrap_or_else(|e| panic!("{e}"));
    let known: Vec<&str> = RENDERERS.iter().map(|(v, _)| *v).collect();
    assert!(
        RENDERERS.iter().any(|(v, _)| *v == version),
        "netlify.toml deploys mdBook v{version}, which is not in the guard's table \
         of known renderers {known:?}. Read mdBook v{version}'s markdown renderer, \
         add the version and the pulldown-cmark release it embeds to RENDERERS, add \
         a parser for that version with the Options mdBook passes, and extend \
         both_renderers_agree_on_every_page -- otherwise the guard is checking a \
         different renderer than the site deploys."
    );
    println!("deployed renderer: mdBook v{version}, pinned in netlify.toml");
}
