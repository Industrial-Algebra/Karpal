// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Guard: the books' runnable optics examples are the ones `cargo test --doc` compiles.
//!
//! An **optics example** is a runnable fence that names the crate literally:
//! `karpal_optics`, or `karpal_std` together with an optic name
//! ([`is_optics_example`]). That is a convention the books follow, not a
//! theorem about what compiles. Code *can* reach the crate without the
//! literal -- by assembling the identifier inside a macro, or by importing it
//! from another file. So the books must not, and the **tokens** through which
//! it can be done are refused wherever the walk finds them
//! ([`REFUSED_TOKENS`]): a macro metavariable that assembles or invokes, file
//! inclusion, and an out-of-line module -- by path attribute or by a plain
//! `mod x;`, which rustdoc resolves beside the doctest source. Tokens cannot
//! be split by whitespace or comments, so no spelling escapes by inserting
//! either (round 5, R5-1: a substring `include!` was walked past by
//! `include /* … */ !(…)`; round 6, R6-1: four token sequences were walked
//! past by `mod x;`). What the boundary checks and what it assumes is
//! written beside [`REFUSED_TOKENS`].
//!
//! The guard **finds the pages by walking `book/src` and `book-ja/src`** --
//! ten carry optics examples today ([`KNOWN_OPTICS_PAGES`]: the optics
//! reference, the domain-model example, the basic example, the
//! data-transformation example and the introduction, in both languages). A
//! page that merely mentions an optic type in a fragment or a comment is not
//! an example. Because the pages are discovered rather than listed, an optics
//! example added on any page under either root -- whatever the page is named
//! -- is demanded in the copy without anyone remembering to extend a list;
//! and a directory or page the walk cannot read is a failure, never an empty
//! result. (Round 3: the list was hand-maintained and three pages were not on
//! it. Round 4: the first walk returned early on an unreadable directory,
//! dropped entries it could not read, and opened pages through a lossy string
//! conversion -- so three more cases passed in silence.)
//!
//! Beside the books, in a repository checkout, it also walks the **workspace
//! README and every crate README** one directory below the root. The front
//! page carried three optics examples that no test compiled; one of them had
//! not built since it was written. In a package nothing beside the crate is
//! walked -- there the parent directory belongs to whoever unpacked it.
//!
//! One form is recognised and then refused with its reason: an example that
//! reaches the optics only through `karpal_std`
//! ([`reaches_optics_through_std`]). This crate has no `karpal-std`
//! dependency, so its doctests cannot compile that form.
//!
//! **A package is two facts, read first, and decides everything.** With the
//! package marker [`PACKAGED_MARKER`] beside the crate *and* a manifest
//! `cargo package` wrote (no workspace-inheritance key left), **nothing
//! beside the crate is read** -- not discovered, and not the known pages
//! either: a package's parent directory belongs to whoever unpacked it, and
//! a package unpacked inside a checkout sits beside that checkout's books.
//! A marker without the second fact is refused, so that it can never turn
//! the books off in a checkout. Without both, this is a checkout, and the
//! books and READMEs are discovered. (Round 5, R5-3:
//! discovery used to switch on "a book root exists beside me", so a package
//! unpacked next to an empty `book/src/` failed claiming ten missing pages.)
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
//! Selection happens in two stages, and only the first ignores the body.
//!
//! 1. **Runnable fences.** Every fenced block whose info string's first token
//!    is `rust` (case-sensitive: mdBook's runnable wrapper is produced only for
//!    lowercase `rust`) and that does not carry an `ignore` token is runnable.
//!    Tokens are split on `,` and whitespace, so `rust`, `rust,no_run` and
//!    `rust  ` are all selected, and `rust,ignore` is not. Nothing about the
//!    *body* decides this stage: the first line may be a comment, a blank
//!    line, a hidden `#` line, an indented `use`, a `struct`/`fn`/attribute, a
//!    fully-qualified expression, or a grouped import, and it is still
//!    selected. A schematic -- a fence that cannot compile standalone -- opts
//!    out explicitly, in the book, with ` ```rust,ignore `.
//! 2. **Optics examples.** Of the runnable fences, the guard inventories the
//!    ones that name the crate ([`is_optics_example`]). A `rust` fence holding
//!    only `assert_eq!(1, 1);` is runnable and is *not* inventoried from a
//!    book. In the **copy**, by contrast, every fence must be an inventoried
//!    body, because rustdoc compiles every fence there -- and the copy must
//!    carry no indented code block at all, which rustdoc would also compile
//!    and this guard's fence parser cannot see.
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
//! **unreadable** for any other reason (permissions, bytes that are not UTF-8,
//! a directory in place of the file) is a failure, not a skip -- fail-open
//! would let a guard that cannot read the book report success. So is a
//! directory the walk cannot list, or an entry it cannot read.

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

            /// Opening lines of every **indented** code block in `md`.
            ///
            /// Not a fence, so mdBook does not render it as Rust -- but
            /// rustdoc compiles an indented block inside a doc comment all the
            /// same, so the copy must carry none. Read with the parser, not a
            /// line scanner: whether an indented line is code or a list
            /// continuation is CommonMark's call.
            pub fn indented_code(md: &str) -> Vec<usize> {
                let mut out = Vec::new();
                for (event, range) in Parser::new_ext(md, OPTIONS).into_offset_iter() {
                    if let Event::Start(Tag::CodeBlock(CodeBlockKind::Indented)) = event {
                        out.push(md[..range.start].matches('\n').count() + 1);
                    }
                }
                out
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
/// `Err` is a path that exists but cannot be read -- a permission error, bytes
/// that are not UTF-8, or a directory in place of the page -- a failure,
/// never a skip. Takes a [`Path`], so a page is always read at its real name.
fn read_book(path: impl AsRef<std::path::Path>) -> std::io::Result<Option<String>> {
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
/// recognise -- and it keeps the English and Japanese pages distinct. Only
/// the *label* goes through a lossy conversion; the path itself is never
/// converted in order to be read.
fn book_label(path: &std::path::Path) -> String {
    let path = path.to_string_lossy();
    let marker = if path.contains("/book-ja/") {
        "/book-ja/"
    } else {
        "/book/"
    };
    match path.find(marker) {
        Some(i) => path[i + 1..].to_string(),
        None => path.rsplit('/').next().unwrap_or(&path).to_string(),
    }
}

/// The distinct runnable **optics** examples of `books`, deduplicated by body.
///
/// The two languages translate their comments, so the same example can appear
/// twice with different bodies; both must be copied.
fn inventory(pages: &[(String, String)]) -> Vec<(String, Fence)> {
    let mut inv: Vec<(String, Fence)> = Vec::new();
    for (label, md) in pages {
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
fn uncopied(pages: &[(String, String)], copy: &[Fence]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (label, md) in pages {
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

/// A manifest as `cargo package` writes it: every workspace key resolved. A
/// real packaged `karpal-optics` manifest carries no `.workspace` at all.
const PACKAGED_MANIFEST: &str = "[package]\nname = \"karpal-optics\"\nversion = \"0.9.1\"\n\n[dependencies.karpal-core]\nversion = \"0.9.1\"\n";

/// A manifest as the repository carries it: the keys `cargo package` resolves.
const CHECKOUT_MANIFEST: &str = "[package]\nname = \"karpal-optics\"\nversion.workspace = true\n\n[dependencies]\nkarpal-core.workspace = true\n";

/// The manifest at `path`, parsed. `Err` when it cannot be read, or when it
/// is not TOML -- a string left open, a bare word where a value belongs:
/// nothing after such a thing can be trusted, and unreadable is not "blank".
///
/// Read with a parser. Rounds 6 and 7 read manifests with a blanker and a
/// line reader written in this file; each round the reviewer found the next
/// spelling the reader did not know -- `.workspace` inside a value, a string
/// left open, an empty package name, a quoted table header, a quoted key, a
/// four-quote string ending that `cargo package` really writes. A reader
/// written by hand knows what its author remembered; a parser knows TOML.
fn parse_manifest(path: &std::path::Path) -> Result<toml::Table, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("{} cannot be read ({e})", path.display()))?;
    toml::from_str::<toml::Table>(&text)
        .map_err(|e| format!("{} cannot be parsed as TOML: {e}", path.display()))
}

/// Does the manifest at `path` look packaged -- no workspace-inheritance key
/// left? `Err` when it cannot be read or parsed.
fn manifest_is_normalised(path: &std::path::Path) -> Result<bool, String> {
    Ok(!inherits_from_a_workspace(&parse_manifest(path)?))
}

/// Does a parsed manifest still carry a key that inherits from the workspace
/// -- `name.workspace = true`, or `workspace = true` in a dependency's own
/// table? `cargo package` resolves every such key and writes values out in
/// full.
///
/// Read per table. A `metadata` table is free-form -- `cargo package` writes
/// it out untouched -- so a key called `workspace` in one is a value someone
/// chose, not an inheritance; and a `workspace` table belongs to a workspace
/// root, which is not a package. Whatever the key and the table are called --
/// quoted or not, dotted or not -- the parser has settled that already.
fn inherits_from_a_workspace(manifest: &toml::Table) -> bool {
    fn walk(table: &toml::Table, path: &[&str]) -> bool {
        table.iter().any(|(key, value)| {
            let mut here = path.to_vec();
            here.push(key.as_str());
            let free_form = here.first() == Some(&"workspace") || here.contains(&"metadata");
            match value {
                toml::Value::Boolean(true) if !free_form && key == "workspace" => true,
                toml::Value::Table(inner) => walk(inner, &here),
                _ => false,
            }
        })
    }
    walk(manifest, &[])
}

/// Make the fabricated crate in `crate_rel` a package, as `cargo package`
/// leaves it: the marker beside a normalised manifest.
fn package_crate(root: &std::path::Path, crate_rel: &str) {
    write_under(
        root,
        &format!("{crate_rel}/{PACKAGED_MARKER}"),
        "# the original manifest\n",
    );
    write_under(root, &format!("{crate_rel}/Cargo.toml"), PACKAGED_MANIFEST);
}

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

/// Does `body` name this crate as a crate path -- `karpal_optics::…`,
/// `use karpal_optics…`, `extern crate karpal_optics`?
///
/// `karpal_std::karpal_optics` does **not** count: that path reaches this
/// crate through the umbrella crate, and is [`reaches_optics_through_std`]'s
/// business.
fn names_the_crate_directly(body: &str) -> bool {
    body.replace("karpal_std::karpal_optics", "")
        .contains("karpal_optics")
}

/// Does `body` reach the optics only through `karpal_std` -- naming it, and
/// one of the fourteen optic names it re-exports?
///
/// This crate has no `karpal-std` dependency, not even a dev one, so its
/// doctests cannot compile this form. [`check`] refuses such a fence with that
/// reason rather than demanding a copy that fails to build. No page carried
/// one when the arm was written (round 3) or since; it exists so that the
/// refusal is explicit if one appears.
fn reaches_optics_through_std(body: &str) -> bool {
    !names_the_crate_directly(body)
        && body.contains("karpal_std")
        && OPTIC_NAMES.iter().any(|n| has_word(body, n))
}

/// Is this runnable fence an *optics* example?
///
/// It is one when it **names the crate literally**: `karpal_optics`, or
/// `karpal_std` together with an optic name. This is the convention the books
/// follow, and it is what lets a fence compile standalone against this crate,
/// which is what the copy does with it. It is *not* a characterisation of
/// every fence that could compile: see [`REFUSED_TOKENS`] for the token
/// sequences through which a fence can reach the crate without naming it,
/// which the books therefore may not use.
/// A fragment that merely sketches `pub struct Lens<…> { … }`, an ASCII
/// diagram mis-fenced as `rust`, or a `karpal_core` example with "fold" in a
/// comment is not an example, and is left to its own page.
fn is_optics_example(body: &str) -> bool {
    names_the_crate_directly(body) || reaches_optics_through_std(body)
}

/// The token sequences through which a runnable fence can produce an item its
/// own text does not contain -- and so reach this crate without naming it.
///
/// Each is one token, or a short sequence of tokens that only *trivia*
/// (whitespace and comments) can come between. Trivia cannot split a token,
/// so no spelling escapes by inserting either. (Round 4 refused three
/// *substrings*, and round 5's reviewer walked past `include!` with
/// `include /* … */ !(…)`. Round 5 refused four token sequences, and round
/// 6's reviewer walked past all four with a plain `mod x;` -- a route round 4
/// had written down as refuted, in the one form rustdoc rejects, without
/// noticing the other.) Every entry was compiled as a doctest of a crate
/// depending on this one before it was written down; so was every candidate
/// on the record that ends this comment.
///
/// - **`$ {`** -- a metavariable expression assembles the crate's name.
/// - **`$m!(`** -- a macro invoked through a metavariable can be any macro,
///   including `include`. The identifier may be raw (`$r#m!`). A name this
///   guard cannot read is refused as well: names are read in ASCII
///   ([`is_name_char`]), and a non-ASCII character beside one -- a letter in
///   another script, a combining mark -- is a refusal, not a name
///   ([`unreadable_name`]). (Round 7, R7-1: for a reader that took
///   "alphanumeric" for a name, a combining mark after `$m` ended the name,
///   the `!` after it went unseen, and the module a fence declared through
///   that metavariable was read from a file beside the doctest source.)
/// - **`include`** -- file inclusion, in any spelling.
/// - **`path =`** -- the path attribute of an out-of-line module.
/// - **`mod x;`** -- an out-of-line module, however its path is given. rustdoc
///   resolves it **beside the doctest source**, so `mod x;` reads `x.rs` or
///   `x/mod.rs` from this crate's directory with no attribute at all. (An
///   inline `mod x { … }` is not refused.)
///
/// What makes this a boundary and not a list, as what is **checked** and what
/// is **assumed**:
///
/// 1. *Checked here.* A fence using none of the sequences above brings in no
///    file and expands no metavariable. What it obtains, it obtains through
///    `use` and `extern crate` paths -- which name the crate they reach, and
///    [`is_optics_example`] classifies by that name -- or through what a
///    dependency re-exports, or what a dependency's macro expands to.
/// 2. *Checked by [`dependencies_do_not_reexport_this_crate`].* Every crate a
///    fence can name without naming this one -- this crate's dependencies,
///    and theirs -- is a workspace crate, not a proc-macro crate (by its
///    `[lib]` key or by `crate-type`), whose sources, **read where each
///    crate's manifest says its library is**, neither mention this crate nor
///    hold a metavariable expression or an expansion (`${`, `$$`) from which
///    a macro of theirs could assemble the name where it expands, nor pull
///    text from a file the walk does not read -- `include!`, a `#[path = …]`
///    module. So a `macro_rules!` body in them is fixed text that does not
///    name this crate and cannot compute it. (Round 7, R7-6: the clause about
///    assembling used to be inferred from "does not mention" -- and a
///    dependency's macro holding `${concat(karpal_, optics)}` reached this
///    crate from a source that did not contain the name. Own findings before
///    round 8: a crate made a proc-macro crate by `crate-type` was walked as
///    an ordinary one; `include!("../secret.rs")` carried a macro naming this
///    crate into a dependency from a file the walk never opened, and every
///    crate was read under `src/` whatever its manifest said.) It is checked
///    in [`check_dependency_sources`]: one function of two directories,
///    through which the real tree and every fabricated tree alike go. (Round
///    7, R7-7: the filter over the dependency sources lived only in the test
///    over the real tree; disabled, nothing noticed.)
/// 3. *Assumed, not checked.* Three registry packages are available to
///    doctests as dev-dependencies -- `proptest`, `pulldown-cmark` (under two
///    names, one per version) and `toml` -- four dependencies in all. This
///    guard assumes they do not mention this crate and export no macro that
///    could. The packages are named in [`ASSUMED_REGISTRY_DEV_DEPENDENCIES`];
///    a dev-dependency on a package outside that list fails the test until the
///    assumption is extended on purpose.
///
/// **A convention on the books, enforced where it can be -- not a parser of
/// Rust.** The test runs on raw text and is deliberately conservative: a
/// `$ {` in a string, a variable called `include`, a field assigned
/// `path = …`, or a `mod x;` in a lesson is refused too, and the message says
/// what to do. No runnable fence in either book contains the word `mod`.
///
/// Routes probed and found **not** to compile as doctests of a crate
/// depending on this one, on this toolchain -- on record so that none is
/// "refuted" twice, and so that the form in which each was refuted is stated:
///
/// - `karpal_\u{6f}ptics` in a path -- rustc rejects a `\u{…}` escape there.
/// - `# [path = "…"]` -- rustc rejects an attribute whose `#` and `[` are
///   separate tokens. (Only that spelling: the escaped-doc spelling
///   `## [path = "…"]` compiles, and is refused above by its `path =`.)
/// - `concat_idents!(karpal_, optics)` -- the `concat_idents` feature has been
///   removed from the compiler.
/// - `mod x;` in a fence with no explicit `main` -- rustdoc wraps such a fence
///   in a block, and an out-of-line module cannot be declared in one. The
///   form *with* a `main` compiles, and is refused above.
const REFUSED_TOKENS: [(&str, &str); 5] = [
    (
        "$ {",
        "a macro metavariable expression can assemble the crate's name",
    ),
    (
        "$m!(",
        "a macro invoked through a metavariable can be any macro, including a refused one",
    ),
    (
        "include",
        "file inclusion can carry the import in from another file",
    ),
    (
        "path =",
        "the path attribute of an out-of-line module can carry the import in from another file",
    ),
    (
        "mod x;",
        "an out-of-line module reads a file beside the doctest source -- `x.rs` or `x/mod.rs` \
         from this crate's directory -- with nothing in the fence to say what is in it",
    ),
];

/// Skip the trivia Rust allows between two tokens: whitespace, `//` line
/// comments and `/* … */` block comments, which nest. Returns a byte offset
/// on a char boundary. Not string-aware, on purpose: it is ever only called
/// *between* two tokens of a refused sequence, where valid Rust has trivia
/// alone -- and running on text that is not valid Rust can only over-report.
fn skip_trivia(text: &str, mut at: usize) -> usize {
    loop {
        let rest = &text[at..];
        let trimmed = rest.trim_start();
        at += rest.len() - trimmed.len();
        if trimmed.starts_with("//") {
            at += trimmed.find('\n').map_or(trimmed.len(), |n| n + 1);
        } else if trimmed.starts_with("/*") {
            // Nested block comments; byte comparison is safe because a UTF-8
            // continuation byte never equals ASCII.
            let bytes = trimmed.as_bytes();
            let (mut depth, mut i) = (1usize, 2usize);
            while depth > 0 && i < bytes.len() {
                if bytes[i..].starts_with(b"/*") {
                    depth += 1;
                    i += 2;
                } else if bytes[i..].starts_with(b"*/") {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            // End on a char boundary: step back over any partial character.
            while !text.is_char_boundary(at + i) {
                i -= 1;
            }
            at += i;
        } else {
            return at;
        }
    }
}

/// An identifier character as this guard reads a *name*: ASCII letters,
/// digits, `_` and `#`. Names are read in ASCII on purpose. Rust also lets a
/// name continue with non-ASCII characters -- a letter in another script, a
/// combining mark -- and this guard does not enumerate them: a non-ASCII
/// character next to a name is refused outright ([`unreadable_name`]). That
/// covers every continuation Rust allows, valid or not, and can only
/// over-report. (Round 7, R7-1: names were read as "alphanumeric", which a
/// combining mark is not -- so `$m` followed by U+0301 read as `$m`, the `!`
/// after it was not seen, and the module a macro declared through that
/// metavariable was an ordinary file beside the doctest source.)
fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '#'
}

/// A character that belongs to a word, for the purpose of a word boundary:
/// an identifier character, or any non-ASCII character -- so that a boundary
/// is never taken inside a name this guard does not read.
fn is_word_char(c: char) -> bool {
    is_name_char(c) || !c.is_ascii()
}

/// Is there, at `at`, a character this guard does not read in a name -- that
/// is, a non-ASCII one? `false` at the end of the text.
fn unreadable_name(body: &str, at: usize) -> bool {
    body[at..].chars().next().is_some_and(|c| !c.is_ascii())
}

/// Does `word` occur in `body` at `at`, standing alone -- not glued to a word
/// character on either side?
fn stands_alone(body: &str, at: usize, word: &str) -> bool {
    let end = at + word.len();
    !body[..at].chars().next_back().is_some_and(is_word_char)
        && !body[end..].chars().next().is_some_and(is_word_char)
}

/// Does `first` occur -- as a whole word when `word` -- followed, after trivia
/// only, by `then`?
fn token_then(body: &str, first: &str, then: &str, word: bool) -> bool {
    let mut from = 0;
    while let Some(i) = body[from..].find(first) {
        let at = from + i;
        let end = at + first.len();
        from = end;
        if (!word || stands_alone(body, at, first))
            && body[skip_trivia(body, end)..].starts_with(then)
        {
            return true;
        }
    }
    false
}

/// The length, in bytes, of the run of name characters starting at `at` --
/// where a `$` may stand for the first character (a metavariable used as a
/// name). Zero when there is no such run.
fn ident_run(body: &str, at: usize) -> usize {
    body[at..]
        .chars()
        .scan(true, |first, c| {
            let allowed = is_name_char(c) || (*first && c == '$');
            *first = false;
            Some(allowed.then_some(c.len_utf8()))
        })
        .map_while(|n| n)
        .sum()
}

/// Does `$` occur followed -- after trivia, then one name, then trivia -- by
/// `!`? A macro invoked through a metavariable: `$m!(…)`, `$r#m!(…)`. Also
/// when the name is one this guard cannot read: `$名!` and `$m` continued by
/// a combining mark are refused as well.
fn dollar_ident_bang(body: &str) -> bool {
    let mut from = 0;
    while let Some(i) = body[from..].find('$') {
        let at = from + i;
        from = at + 1;
        let ident_at = skip_trivia(body, at + 1);
        let ident_len = ident_run(body, ident_at);
        // A non-ASCII character where the name continues -- or, when no ASCII
        // name character follows, where it would start.
        if unreadable_name(body, ident_at + ident_len) {
            return true;
        }
        if ident_len > 0 && body[skip_trivia(body, ident_at + ident_len)..].starts_with('!') {
            return true;
        }
    }
    false
}

/// Does `mod` occur -- as a whole word -- followed, after trivia, by a name,
/// then trivia, then `;`? An out-of-line module: `mod x;`. The name may be
/// raw, and a metavariable name (`mod $m;`) counts; a name this guard cannot
/// read is refused like any other. An inline module (`mod x { … }`) does not.
fn out_of_line_module(body: &str) -> bool {
    let mut from = 0;
    while let Some(i) = body[from..].find("mod") {
        let at = from + i;
        let end = at + "mod".len();
        from = end;
        if !stands_alone(body, at, "mod") {
            continue;
        }
        let name_at = skip_trivia(body, end);
        let name_len = ident_run(body, name_at);
        if unreadable_name(body, name_at + name_len) {
            return true;
        }
        if name_len > 0 && body[skip_trivia(body, name_at + name_len)..].starts_with(';') {
            return true;
        }
    }
    false
}

/// The first refused token sequence in `body`, by the name a failure message
/// uses, with its reason ([`REFUSED_TOKENS`] in order).
fn refused_token(body: &str) -> Option<(&'static str, &'static str)> {
    [
        ("$ {", token_then(body, "$", "{", false)),
        ("$m!(", dollar_ident_bang(body)),
        ("include", has_word(body, "include")),
        ("path =", token_then(body, "path", "=", true)),
        ("mod x;", out_of_line_module(body)),
    ]
    .into_iter()
    .zip(REFUSED_TOKENS.iter().map(|(_, why)| *why))
    .find_map(|((name, hit), why)| hit.then_some((name, why)))
}

/// Does `body` contain a token sequence through which it could reach the
/// crate without naming it?
fn hides_the_crate(body: &str) -> bool {
    refused_token(body).is_some()
}

/// The deepest the walk goes: a second guard against cycles the canonical
/// identity check does not catch.
const MAX_DEPTH: u32 = 64;

/// Every `*.{ext}` under `dir`, recursively, sorted by path -- and every
/// place the walk could not go.
///
/// Paths stay [`Path`]s end to end: a page whose name is not UTF-8 is found
/// and read at its real name. An absent `dir` is simply empty (the published
/// crate has no books); a `read_dir` error of any other kind, an entry that
/// cannot be read, or a directory that cannot be resolved for the cycle check
/// is returned, and [`check`] reports it. An unreadable subtree is a failure,
/// not an empty one.
///
/// Symlinked directories are followed (a book whose `src` is a symlink is
/// still a book), with each directory's canonical target remembered so a
/// cycle ends the walk instead of the stack.
fn files_under(dir: &std::path::Path, ext: &str) -> (Vec<std::path::PathBuf>, Vec<String>) {
    fn walk(
        dir: &std::path::Path,
        ext: &str,
        depth: u32,
        visited: &mut Vec<std::path::PathBuf>,
        out: &mut Vec<std::path::PathBuf>,
        errors: &mut Vec<String>,
    ) {
        if depth > MAX_DEPTH {
            errors.push(format!(
                "{}: the walk is more than {MAX_DEPTH} directories deep -- not walked",
                dir.display()
            ));
            return;
        }
        let entries = match std::fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
            Err(e) => {
                errors.push(format!(
                    "{}: cannot be read ({e}) -- an unreadable directory is a guard failure, \
                     not an empty one",
                    dir.display()
                ));
                return;
            }
        };
        match std::fs::canonicalize(dir) {
            Ok(id) => {
                if visited.contains(&id) {
                    return;
                }
                visited.push(id);
            }
            Err(e) => {
                errors.push(format!(
                    "{}: cannot be resolved for the cycle check ({e}) -- not walked",
                    dir.display()
                ));
                return;
            }
        }
        for entry in entries {
            match entry {
                Ok(entry) => {
                    let path = entry.path();
                    if path.is_dir() {
                        walk(&path, ext, depth + 1, visited, out, errors);
                    } else if path.extension().is_some_and(|e| e == ext) {
                        out.push(path);
                    }
                }
                Err(e) => errors.push(format!(
                    "{}: an entry could not be read ({e}) -- not skipped over",
                    dir.display()
                )),
            }
        }
    }
    let (mut pages, mut errors) = (Vec::new(), Vec::new());
    walk(dir, ext, 0, &mut Vec::new(), &mut pages, &mut errors);
    pages.sort();
    (pages, errors)
}

/// Every `*.md` under `dir`, recursively, sorted by path.
fn markdown_pages_under(dir: &std::path::Path) -> (Vec<std::path::PathBuf>, Vec<String>) {
    files_under(dir, "md")
}

/// The directory of the crate this guard ships in, under the repository root.
const CRATE_DIR: &str = "karpal-optics";

/// What sits at `path`: `Some(true)` a directory, `Some(false)` anything
/// else that exists, `None` nothing. An error is anything the guard cannot
/// learn -- reported, never read as "nothing there".
fn classify(path: &std::path::Path) -> Result<Option<bool>, std::io::Error> {
    match std::fs::metadata(path) {
        Ok(md) => Ok(Some(md.is_dir())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Is `path` a README page? `Ok(true)` it is; `Ok(false)` there is none. A
/// directory in its place, or a path the guard cannot classify (a crate
/// directory it may not enter), is an error message.
fn readme_at(path: &std::path::Path) -> Result<bool, String> {
    match classify(path) {
        Ok(Some(false)) => Ok(true),
        Ok(None) => Ok(false),
        Ok(Some(true)) => Err(format!(
            "{} is a directory, not a page -- a README in name only is not an absent README",
            path.display()
        )),
        Err(e) => Err(format!(
            "{}: cannot be classified ({e}) -- a README the guard cannot read is a failure, \
             not an absent one",
            path.display()
        )),
    }
}

/// Reader-facing Markdown beside the books: the workspace README, then every
/// crate README one directory below the repository root, by directory name.
///
/// Called only in a checkout ([`GuardPaths::at`] reads the package marker
/// first), never in a package, where the crate's parent directory belongs to
/// whoever unpacked it -- in a registry it holds thousands of unrelated
/// crates. The crate's own README is not repeated here: [`GuardPaths::readme`]
/// checks it in every layout. Only pages that exist are listed; the fence
/// rule decides what on them is this guard's.
///
/// Every question about the filesystem is asked fallibly. (Round 4: three
/// optics examples on the workspace README compiled in no test at all. Round
/// 5, R5-2: this walk's first version asked with `is_file()` and `is_dir()`,
/// which answer "no" to a crate directory it may not enter -- so an optics
/// README inside a mode-000 directory was silently not a candidate.)
fn readme_pages_under(root: &std::path::Path) -> (Vec<std::path::PathBuf>, Vec<String>) {
    let mut pages = Vec::new();
    let mut errors = Vec::new();
    let own = root.join(CRATE_DIR).join("README.md");
    let workspace = root.join("README.md");
    match readme_at(&workspace) {
        Ok(true) => pages.push(workspace),
        Ok(false) => {}
        Err(m) => errors.push(m),
    }
    match std::fs::read_dir(root) {
        Ok(entries) => {
            let mut crate_readmes = Vec::new();
            for entry in entries {
                let entry = match entry {
                    Ok(entry) => entry,
                    Err(e) => {
                        errors.push(format!(
                            "{}: an entry could not be read ({e}) -- not skipped over",
                            root.display()
                        ));
                        continue;
                    }
                };
                let dir = entry.path();
                match classify(&dir) {
                    Ok(Some(true)) => {}
                    Ok(Some(false)) | Ok(None) => continue,
                    Err(e) => {
                        errors.push(format!(
                            "{}: cannot be classified ({e}) -- not skipped over",
                            dir.display()
                        ));
                        continue;
                    }
                }
                let readme = dir.join("README.md");
                if readme == own {
                    continue;
                }
                match readme_at(&readme) {
                    Ok(true) => crate_readmes.push(readme),
                    Ok(false) => {}
                    Err(m) => errors.push(m),
                }
            }
            crate_readmes.sort();
            pages.extend(crate_readmes);
        }
        Err(e) => errors.push(format!(
            "{}: cannot be read ({e}) -- the READMEs beside the books cannot be discovered; \
             an unreadable directory is a guard failure, not an empty one",
            root.display()
        )),
    }
    (pages, errors)
}

/// Read one discovered page and keep it if the guard has business with it.
fn keep_page(
    page: std::path::PathBuf,
    pages: &mut Vec<std::path::PathBuf>,
    unreadable: &mut Vec<String>,
) {
    if pages.contains(&page) {
        return;
    }
    match read_book(&page) {
        Ok(Some(md)) => {
            let runnable = runnable(&md);
            let inventories = runnable.iter().any(|f| is_optics_example(&f.body));
            let hides = runnable.iter().any(|f| hides_the_crate(&f.body));
            if inventories || hides {
                pages.push(page);
            }
        }
        // The walk has just listed it; if it is gone now, say so rather than
        // conclude it was never there.
        Ok(None) => unreadable.push(format!(
            "{}: vanished between the walk and the read -- discovery does not \
             assume a page is absent because it stopped existing",
            page.display()
        )),
        Err(e) => unreadable.push(format!(
            "{}: {e} -- discovery walked into a page it cannot read",
            page.display()
        )),
    }
}

/// The optics pages under `root`: the known ones, present or not, plus every
/// other page discovery finds -- the two books, then the READMEs beside them
/// -- English first, each once; and every place discovery could not read,
/// which [`check`] reports as failures.
///
/// A discovered page is kept when it carries an optics example, or when any
/// runnable fence on it hides the crate's name ([`hides_the_crate`]): the
/// second kind cannot be inventoried, so it is kept in order to be refused.
fn optic_pages_under(root: &std::path::Path) -> (Vec<std::path::PathBuf>, Vec<String>) {
    let mut pages: Vec<std::path::PathBuf> = KNOWN_OPTICS_PAGES
        .iter()
        .map(|rel| root.join(rel))
        .collect();
    let mut unreadable = Vec::new();
    for rel in BOOK_ROOTS {
        let (found, mut errors) = markdown_pages_under(&root.join(rel));
        unreadable.append(&mut errors);
        for page in found {
            keep_page(page, &mut pages, &mut unreadable);
        }
    }
    let (readmes, mut errors) = readme_pages_under(root);
    unreadable.append(&mut errors);
    for page in readmes {
        keep_page(page, &mut pages, &mut unreadable);
    }
    (pages, unreadable)
}

/// The paths the guard compares, so a test can point it at a fabricated tree.
struct GuardPaths {
    /// The directory the guard is rooted at: the repository for the real
    /// checkout -- and, in a package, **the crate itself**, so that no path
    /// the guard holds names anything beside it. Labels are relative to it.
    root: std::path::PathBuf,
    /// The crate's directory, taken from the manifest.
    crate_dir: std::path::PathBuf,
    /// [`PACKAGED_MARKER`], in the crate root.
    packaged: std::path::PathBuf,
    /// The crate's `Cargo.toml`, read to decide whether this is a package.
    manifest: std::path::PathBuf,
    /// **A package is two facts**: the marker is there, *and* the manifest
    /// beside it is one `cargo package` wrote -- no key left that inherits from
    /// the workspace. A
    /// stray marker in a checkout, where the manifest still says
    /// `karpal-core.workspace = true`, is not a package ([`check`] refuses
    /// it). The marker alone used to turn the books off.
    is_package: bool,
    /// The doctest source rustdoc compiles; always present in the crate.
    copy: std::path::PathBuf,
    /// The crate README; always present in the crate.
    readme: std::path::PathBuf,
    /// The optics pages -- the known ones (present or not) and the discovered
    /// ones -- in the order the inventory is built in.
    books: Vec<std::path::PathBuf>,
    /// Pages and directories discovery could not read. Never skipped over.
    unreadable: Vec<String>,
}

impl GuardPaths {
    /// The real checkout: the repository root, with the crate in a directory
    /// of its own and the books beside it.
    ///
    /// The crate directory is taken from the manifest, never rebuilt from
    /// [`CRATE_DIR`]: an unpacked package is always named `karpal-optics-<version>`.
    fn repository() -> Self {
        let crate_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf();
        let repo_root = crate_dir
            .parent()
            .expect("the crate directory has a parent")
            .to_path_buf();
        Self::in_dirs(&repo_root, crate_dir)
    }

    /// `GuardPaths` for a repository whose crate sits in [`CRATE_DIR`] under
    /// `repo_root`.
    ///
    /// **The package marker is read first, and decides everything.** With
    /// [`PACKAGED_MARKER`] beside the crate, nothing beside it is looked at:
    /// a package's parent directory belongs to whoever unpacked it, and may be
    /// a registry, a temp dir, or -- if someone unpacks a package inside a
    /// checkout -- a repository with books and READMEs of its own. (Round 5,
    /// R5-3: discovery used to switch on "a book root exists beside me", so a
    /// package beside an empty `book/src/` failed claiming ten missing
    /// pages.) Without the marker this is a checkout: the books and the
    /// READMEs are discovered, and [`check`] requires the known pages.
    fn at(repo_root: &std::path::Path) -> Self {
        Self::in_dirs(repo_root, repo_root.join(CRATE_DIR))
    }

    /// [`Self::at`] with the crate directory given: `repo_root` is what
    /// labels are relative to, `crate_dir` where the crate actually is.
    fn in_dirs(repo_root: &std::path::Path, crate_dir: std::path::PathBuf) -> Self {
        let packaged = crate_dir.join(PACKAGED_MARKER);
        let manifest = crate_dir.join("Cargo.toml");
        let is_package = packaged.exists() && manifest_is_normalised(&manifest).unwrap_or(false);
        let (books, unreadable) = if is_package {
            // Nothing beside the crate is read -- not discovered, and not the
            // known pages either. A package unpacked inside a checkout sits
            // beside that checkout's books; they are not its. (Round 5 listed
            // the known pages "present or not" and then read them, so a
            // package beside one was refused: round 6, R6-2.)
            (Vec::new(), Vec::new())
        } else {
            optic_pages_under(repo_root)
        };
        // In a checkout the crate directory is `karpal-optics`; the README
        // walk excludes the crate's own README by that name.
        debug_assert!(packaged.exists() || crate_dir == repo_root.join(CRATE_DIR));
        // In a package the root is the crate: every path the guard holds is
        // inside it. (Round 7, R7-2: the root stayed the parent, and the
        // deployment test read whichever `netlify.toml` stood there.)
        let root = if is_package {
            crate_dir.clone()
        } else {
            repo_root.to_path_buf()
        };
        Self {
            root,
            crate_dir: crate_dir.clone(),
            packaged,
            manifest,
            is_package,
            copy: crate_dir.join("book-examples.md"),
            readme: crate_dir.join("README.md"),
            books,
            unreadable,
        }
    }

    /// What a failure message calls `path`.
    ///
    /// The crate's own README is `README.md`, as it has always been. The
    /// workspace README is `README.md (workspace root)`, so the two are never
    /// confused. Everything else is its path from the repository root.
    fn label(&self, path: &std::path::Path) -> String {
        if path == self.readme {
            return "README.md".to_string();
        }
        match path.strip_prefix(&self.root) {
            Ok(rel) if rel == std::path::Path::new("README.md") => {
                "README.md (workspace root)".to_string()
            }
            Ok(rel) => rel.to_string_lossy().into_owned(),
            Err(_) => book_label(path),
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
fn unreadable(path: impl AsRef<std::path::Path>, e: std::io::Error) -> String {
    let path = path.as_ref();
    format!(
        "cannot read {}: {e} -- the page exists but is unreadable (not UTF-8, or a \
         permission denies the read, or a directory sits in place of the page). An \
         unreadable book is a guard failure, not an absent one; fix it rather than \
         skipping the check",
        path.display()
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
    // A marker without a normalised manifest is not a package. It must never
    // turn the books off in a checkout -- so it is refused before anything is
    // read, whether or not the books are present.
    if paths.packaged.exists() && !paths.is_package {
        let why = match manifest_is_normalised(&paths.manifest) {
            Ok(false) => format!(
                "{} still carries keys that inherit from the workspace (`name.workspace = …`, \
                 or `workspace = true` in an inline table), and `cargo package` resolves \
                 every one of them away",
                paths.manifest.display()
            ),
            Err(e) => e,
            Ok(true) => unreachable!("a normalised manifest beside the marker is a package"),
        };
        return Err(format!(
            "{} is there, but {why}: so this is not a packaged crate. The marker is \
             stray, or the manifest was replaced -- remove whichever is wrong. A package \
             marker must never turn off the books in a checkout",
            paths.packaged.display()
        ));
    }

    let readme = match read_book(&paths.readme) {
        Ok(Some(md)) => md,
        Ok(None) => {
            return Err(format!(
                "{} is missing: the crate README ships with every package, and it is \
                 the one page the guard can always check -- restore it",
                paths.readme.display()
            ));
        }
        Err(e) => return Err(unreadable(&paths.readme, e)),
    };

    // First, everything discovery could not read: an unreadable directory is
    // not an empty one, an unreadable page is not an absent one.
    if !paths.unreadable.is_empty() {
        return Err(paths.unreadable.join("\n"));
    }

    let mut present: Vec<(&std::path::Path, String)> = Vec::new();
    let mut absent: Vec<&std::path::Path> = Vec::new();
    for path in &paths.books {
        match read_book(path) {
            Ok(Some(md)) => present.push((path.as_path(), md)),
            Ok(None) => absent.push(path.as_path()),
            Err(e) => return Err(unreadable(path, e)),
        }
    }

    // Only the known pages can be absent: a discovered page exists by
    // construction.
    let books_skipped = present.is_empty();
    if books_skipped && !paths.is_package {
        return Err(format!(
            "no book page is present in this checkout and {} does not exist, so this \
             is not a packaged crate. A repository checkout carries all {} known \
             optics pages; the guard does not skip because they were removed, \
             renamed or not checked out.",
            paths.packaged.display(),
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
        .map_err(|e| format!("cannot read {}: {e}", paths.copy.display()))?;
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

    // Nor may the copy carry an indented code block: it is not a fence, so no
    // fence parser sees it, and rustdoc compiles it all the same. (Round 4: a
    // four-space-indented block compiled under rustdoc and was invisible to
    // this guard's parser.)
    let indented = [
        parser_0_13::indented_code(&copy),
        parser_0_4_40::indented_code(&copy),
    ];
    if let Some(line) = indented.iter().flatten().min() {
        return Err(format!(
            "book-examples.md line {line} opens an indented code block. rustdoc compiles \
             it and this guard cannot see it; make it a ```rust fence copied from a page, \
             or remove it"
        ));
    }

    // README first, then the books, English first -- the order the inventory has
    // always been built in.
    let mut pages: Vec<(String, String)> = Vec::with_capacity(1 + present.len());
    pages.push((paths.label(&paths.readme), readme));
    pages.extend(
        present
            .iter()
            .map(|(path, md)| (paths.label(path), md.clone())),
    );

    // 0. No page reaches the crate without naming it. This is checked on every
    //    runnable fence, not only the inventoried ones -- a fence that hides
    //    the crate is by construction not inventoried. It does not depend on
    //    the books either: the README is checked in the packaged crate too.
    for (label, md) in &pages {
        for f in runnable(md) {
            if let Some((token, why)) = refused_token(&f.body) {
                return Err(format!(
                    "{label} {} contains `{token}`: {why}. This guard finds optics examples \
                     by the crate's literal name (`karpal_optics`, or `karpal_std` with an \
                     optic name) and cannot see through generated code, so a book example \
                     must not reach the crate that way: write the import out. The test is \
                     on raw text -- if this is a string or a comment, reword it; a schematic \
                     may be marked `ignore` in the book.",
                    describe(&f)
                ));
            }
        }
    }

    // 0b. Nor does a page reach the optics only through `karpal_std`. This
    //     crate's doctests have no `karpal-std` dependency, so the copy could
    //     not compile that form. Said here, where it can be acted on, rather
    //     than left to an unresolved-crate error in `cargo test --doc`.
    for (label, md) in &pages {
        if let Some(f) = runnable(md)
            .into_iter()
            .find(|f| reaches_optics_through_std(&f.body))
        {
            return Err(format!(
                "{label} {} reaches the optics only through `karpal_std`. This crate's \
                 doctests have no `karpal-std` dependency, so the guard cannot compile that \
                 form here: write the example against `karpal_optics` directly, or -- if the \
                 books are to show the umbrella form -- make `karpal-std` a dev-dependency \
                 of this crate and delete this refusal",
                describe(&f)
            ));
        }
    }

    // 1. Every runnable optics example is in the copy. With the books absent
    //    this checks the README alone, which is the only page a packaged crate
    //    has.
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
            .map(|(label, md)| (label.clone(), fences(md).len(), optics_examples(md).len()))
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
        read_book(&missing)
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
    assert!(
        read_book(&path)
            .expect("a readable book is not an error")
            .is_some(),
        "a readable path must classify as present"
    );

    // A directory in place of the page exists but cannot be read as text.
    let err = read_book(&dir)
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

        let err = read_book(&path)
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
    let books: Vec<(String, String)> = vec![(
        "book/src/reference/optics.md".to_string(),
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

    let path = std::path::Path::new("/repo/book-ja/src/reference/optics.md");
    assert_eq!(book_label(path), "book-ja/src/reference/optics.md");
    assert_eq!(
        book_label(std::path::Path::new("/repo/book/src/reference/optics.md")),
        "book/src/reference/optics.md"
    );
    // The label is display only: a name that is not UTF-8 is shown lossily and
    // the path is never converted in order to be read.
    assert_eq!(
        book_label(std::path::Path::new("/repo/README.md")),
        "README.md"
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
/// `GuardPaths` for a fabricated repository: the crate in `karpal-optics/`
/// under `repo_root`, the README and the copy there, the book pages and the
/// READMEs wherever discovery finds them -- or, with the package marker,
/// nothing beside the crate.
fn paths_under(repo_root: &std::path::Path) -> GuardPaths {
    GuardPaths::at(repo_root)
}

/// A path under the fabricated crate directory.
fn crate_file(rel: &str) -> String {
    format!("{CRATE_DIR}/{rel}")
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
    // `cargo package` leaves the marker beside a normalised manifest.
    package_crate(&root, "karpal-optics");
    write_under(
        &root,
        &crate_file("README.md"),
        "```rust\nlet readme = karpal_optics::Lens::<u8, u8, u8, u8>::new(|b: &u8| *b, |_, b| b);\n```\n",
    );
    write_under(
        &root,
        &crate_file("book-examples.md"),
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
        &crate_file("README.md"),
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
/// rather than going quiet, and says why. Only the marker *and* a normalised
/// manifest together turn the same tree into the packaged layout.
#[test]
fn removed_books_do_not_skip_the_guard_without_the_packaged_marker() {
    let root = scratch_dir("books-removed");
    write_under(
        &root,
        &crate_file("README.md"),
        "```rust\nlet readme = karpal_optics::Lens::<u8, u8, u8, u8>::new(|b: &u8| *b, |_, b| b);\n```\n",
    );
    write_under(
        &root,
        &crate_file("book-examples.md"),
        "```rust\nlet readme = karpal_optics::Lens::<u8, u8, u8, u8>::new(|b: &u8| *b, |_, b| b);\n```\n",
    );

    let err = check(&paths_under(&root))
        .expect_err("no book page and no Cargo.toml.orig is a broken checkout, not a crate");
    assert!(
        err.contains(PACKAGED_MARKER),
        "the failure must name the marker: {err}"
    );
    assert!(err.contains("not a packaged crate"), "{err}");

    // The marker alone is not enough (round 5): a package is the marker *and*
    // a manifest `cargo package` wrote. A marker beside the checkout's
    // manifest is refused -- so that it can never turn the books off.
    write_under(
        &root,
        &crate_file(PACKAGED_MARKER),
        "# the original manifest\n",
    );
    write_under(&root, &crate_file("Cargo.toml"), CHECKOUT_MANIFEST);
    let err = check(&paths_under(&root))
        .expect_err("a stray marker beside a checkout manifest is refused");
    assert!(err.contains("must never turn off the books"), "{err}");
    assert!(
        err.contains("still carries keys that inherit from the workspace"),
        "{err}"
    );

    write_under(&root, &crate_file("Cargo.toml"), PACKAGED_MANIFEST);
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
        &crate_file("README.md"),
        "```rust\nlet readme = karpal_optics::Lens::<u8, u8, u8, u8>::new(|b: &u8| *b, |_, b| b);\n```\n",
    );
    write_under(
        &root,
        &crate_file("book-examples.md"),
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
        &crate_file("README.md"),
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
    write_under(&root, &crate_file("book-examples.md"), &copy);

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
    write_under(&root, &crate_file("book-examples.md"), &copy);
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

// --- Round 4 (R4-1, R4-2): the walk cannot go quiet, and naming is a convention ---

/// A tree every test below starts from: the README, the copy and all ten known
/// pages carrying the same single body, so the guard passes before the test
/// adds what it is about.
fn in_step_tree(tag: &str) -> std::path::PathBuf {
    let root = scratch_dir(tag);
    let body = "let readme = karpal_optics::Lens::<u8, u8, u8, u8>::new(|b: &u8| *b, |_, b| b);\n";
    write_under(
        &root,
        &crate_file("README.md"),
        &format!("```rust\n{body}```\n"),
    );
    for rel in KNOWN_OPTICS_PAGES {
        write_under(&root, rel, &format!("```rust\n{body}```\n"));
    }
    write_under(
        &root,
        &crate_file("book-examples.md"),
        &format!("```rust\n{body}```\n"),
    );
    write_under(&root, &crate_file("Cargo.toml"), CHECKOUT_MANIFEST);
    root
}

const NEW_BODY: &str = "use karpal_optics::Lens;\nlet l = Lens::new(|s: &i32| *s, |_, b: i32| b);\nassert_eq!(l.get(&17), 17);\n";

/// (p) An optics page inside a directory the walk cannot list is a failure
/// naming that directory -- not an empty subtree. The first discovery walk
/// returned early on a `read_dir` error, so this page was outside the
/// inventory and the guard passed with **23 of 23**.
#[cfg(unix)]
#[test]
fn an_unreadable_directory_is_a_failure_not_an_empty_subtree() {
    use std::os::unix::fs::PermissionsExt;

    let root = in_step_tree("locked-dir");
    write_under(
        &root,
        "book/src/r4-locked/new.md",
        &format!("Prose.\n\n```rust\n{NEW_BODY}```\n"),
    );
    let locked = root.join("book/src/r4-locked");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).expect("chmod 000");

    let result = check(&paths_under(&root));
    if std::fs::read_dir(&locked).is_ok() {
        println!(
            "skip: mode bits do not deny listing here (running as root, or the filesystem \
             ignores them) -- the unreadable-directory path is not exercisable"
        );
        let _ = std::fs::remove_dir_all(&root);
        return;
    }
    let err = result.expect_err("an unreadable directory must fail the guard");
    assert!(err.contains("r4-locked"), "{err}");
    assert!(err.contains("cannot be read"), "{err}");
    assert!(err.contains("not an empty one"), "{err}");

    // Unlocked, the page is simply discovered and demanded.
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o700)).expect("chmod 700");
    let paths = paths_under(&root);
    assert!(paths.unreadable.is_empty(), "{:?}", paths.unreadable);
    assert!(
        paths.books.iter().any(|p| p.ends_with("r4-locked/new.md")),
        "{:?}",
        paths.books
    );
    let err = check(&paths).expect_err("the page's body is not in the copy");
    assert!(err.contains("r4-locked/new.md line 3"), "{err}");

    let _ = std::fs::remove_dir_all(&root);
}

/// (q) A page whose *name* is not UTF-8 is found and read at its real path.
/// The first walk converted the name with `to_string_lossy()` and then opened
/// the converted string -- a different, nonexistent path -- and dropped the
/// `NotFound`.
#[cfg(unix)]
#[test]
fn a_page_whose_name_is_not_utf8_is_still_read() {
    use std::os::unix::ffi::OsStrExt;

    let root = in_step_tree("non-utf8-name");
    let dir = root.join("book/src");
    let page = dir.join(std::ffi::OsStr::from_bytes(b"bad-\xff.md"));
    std::fs::write(&page, format!("```rust\n{NEW_BODY}```\n")).expect("write the page");

    let paths = paths_under(&root);
    assert!(paths.unreadable.is_empty(), "{:?}", paths.unreadable);
    assert!(
        paths.books.contains(&page),
        "the real path must be in the inventory, lossy label or not: {:?}",
        paths.books
    );
    // The fence is on the page's first line, and the guard says so under a
    // lossy label -- while having read the page at its real, unconvertible name.
    let err = check(&paths).expect_err("not copied yet");
    assert!(
        err.contains("line 1 (starting `use karpal_optics::Lens;`)"),
        "{err}"
    );

    let _ = std::fs::remove_dir_all(&root);
}

/// (q′) A page whose *bytes* are not UTF-8 is reported, not skipped: the guard
/// supports UTF-8 books and says so when it meets anything else.
#[test]
fn a_page_whose_bytes_are_not_utf8_is_reported() {
    let root = in_step_tree("non-utf8-bytes");
    let dir = root.join("book/src");
    std::fs::create_dir_all(&dir).expect("create dir");
    let page = dir.join("odd.md");
    std::fs::write(&page, b"```rust\nuse karpal_optics::Lens;\n\xff\xfe\n```\n").expect("write");

    let paths = paths_under(&root);
    assert_eq!(paths.unreadable.len(), 1, "{:?}", paths.unreadable);
    let err = check(&paths).expect_err("a page the guard cannot decode is a failure");
    assert!(
        err.contains("odd.md") && err.contains("cannot read"),
        "{err}"
    );

    let _ = std::fs::remove_dir_all(&root);
}

/// (r) A symlink cycle ends the walk, and lists each page once.
#[cfg(unix)]
#[test]
fn a_symlink_cycle_ends_the_walk() {
    let root = in_step_tree("symlink-cycle");
    write_under(
        &root,
        "book/src/deep/new.md",
        &format!("```rust\n{NEW_BODY}```\n"),
    );
    std::os::unix::fs::symlink(root.join("book/src"), root.join("book/src/deep/back"))
        .expect("symlink `book/src/deep/back -> book/src`");

    let paths = paths_under(&root);
    assert!(paths.unreadable.is_empty(), "{:?}", paths.unreadable);
    let mut seen = std::collections::HashSet::new();
    for page in &paths.books {
        assert!(seen.insert(page), "`{}` is listed twice", page.display());
    }
    assert!(
        paths.books.iter().any(|p| p.ends_with("deep/new.md")),
        "{:?}",
        paths.books
    );
    let err = check(&paths).expect_err("not copied yet");
    assert!(err.contains("deep/new.md line 1"), "{err}");

    let _ = std::fs::remove_dir_all(&root);
}

/// (s′) A name this guard cannot read is refused, not skipped. Round 7, R7-1:
/// a combining mark (U+0301) continues a metavariable's name, so `ident_run`
/// stopped before it, `$m` read as the whole name, and the `!` after it was
/// not seen. The fence that walked through -- a macro declaring a file module
/// through that metavariable -- is in
/// [`code_that_reaches_the_crate_without_naming_it_is_refused`]; it was a
/// doctest of this crate (39 passed; 38 / 1 with the module file removed)
/// before it was written here. Names are read in ASCII now, and a non-ASCII
/// character next to one is refused.
#[test]
fn names_this_guard_cannot_read_are_refused() {
    for body in [
        "$m\u{301}!(x)", // a combining mark continues the name
        "$\u{540d}!(x)", // a name in another script
        "mod m\u{301};", // ... after `mod`
        "mod \u{540d};",
        "$\u{301}!(x)", // a mark where a name would start
        // ... and whether or not an invocation follows: where such a name
        // ends is not this guard's to know, so `$\u{540d}` is refused as
        // `$\u{540d}!` is. (Round 7's own mutant: with non-ASCII letters read
        // as name characters, these two were the only inputs that told the
        // rules apart.)
        "$\u{540d}:ident => { }",
        "$m\u{301} (x)",
    ] {
        assert!(hides_the_crate(body), "{body:?}");
    }
    // ASCII names are read as far as they go: what follows a name, after
    // trivia, decides -- and a word boundary is never taken inside a
    // non-ASCII word, so `mod名` is not `mod`, and `pathé` is not `path`.
    for body in [
        "$m:ident => { }",
        "$m (x)",
        "mod x { }",
        "let path\u{e9} = 1;",
        "mod\u{540d} x;",
    ] {
        assert!(!hides_the_crate(body), "{body:?}");
    }
    assert!(!token_then("let path\u{e9} = 1;", "path", "=", true));
    assert!(!out_of_line_module("mod\u{540d} x;"));
}

/// (s) Code that reaches the crate without naming it is refused, not ignored.
/// The reviewer's round-4 fence is the first case (R4-1): it compiles as a
/// doctest, matches neither arm of [`is_optics_example`], and left the guard at
/// **23 of 23** on a book page. The other two routes were found by the probes
/// that followed and are compiled in the same way.
#[test]
fn code_that_reaches_the_crate_without_naming_it_is_refused() {
    const MACRO: &str = "#![feature(macro_metavar_expr_concat)]\nmacro_rules! import_optic {\n    ($a:ident, $b:ident) => { use ${concat($a, $b)}::SimpleLens; };\n}\nimport_optic!(karpal_, optics);\nlet l = SimpleLens::new(|s: &i32| *s, |_, b| b);\nassert_eq!(l.get(&7), 7);\n";
    const PATH_ATTR: &str = "#[path = \"/elsewhere/hidden.rs\"]\nmod hidden;\nlet l = hidden::Lens::new(|s: &i32| *s, |_, b: i32| b);\nassert_eq!(l.get(&7), 7);\n";
    const INCLUDE: &str = "include!(\"/elsewhere/hidden.rs\");\nfn main() {\n    let l = Lens::new(|s: &i32| *s, |_, b: i32| b);\n    assert_eq!(l.get(&7), 7);\n}\n";
    // Round 5, R5-1: the reviewer's fence, and the three spellings the probes
    // that followed it compiled. Each was a doctest of this crate before it
    // was written here; each walked past the round-4 substrings.
    const SEPARATED: &str =
        "fn main() { include /* token separator */ ! (\"/elsewhere/hidden.rs\"); }\n";
    const CFG_ATTR: &str = "#[cfg_attr(all(), path = \"/elsewhere/hidden.rs\")]\nmod hidden;\nlet l = hidden::Lens::new(|s: &i32| *s, |_, b: i32| b);\nassert_eq!(l.get(&7), 7);\n";
    const DOLLAR_BRACE: &str = "#![feature(macro_metavar_expr_concat)]\nmacro_rules! import_optic {\n    ($a:ident, $b:ident) => { use $ { concat($a, $b) } ::SimpleLens; };\n}\nimport_optic!(karpal_, optics);\nlet l = SimpleLens::new(|s: &i32| *s, |_, b| b);\nassert_eq!(l.get(&7), 7);\n";
    const INDIRECTION: &str = "macro_rules! call {\n    ($m:ident) => { $m!(\"/elsewhere/hidden.rs\"); };\n}\ncall!(include);\nfn main() {\n    let l = Lens::new(|s: &i32| *s, |_, b: i32| b);\n    assert_eq!(l.get(&7), 7);\n}\n";
    // Round 6, R6-1: a plain out-of-line module, in the form that compiles --
    // rustdoc resolves it beside the doctest source -- and the two
    // metavariable spellings the matcher did not see.
    const MODULE: &str = "mod r6hidden;\nfn main() {\n    r6hidden::check();\n}\n";
    const RAW_IDENT: &str = "macro_rules! invoke {\n    ($r#m:ident, $f:expr) => { $r#m!($f); };\n}\ninvoke!(include, \"/elsewhere/hidden.rs\");\nfn main() {}\n";
    // Round 7, R7-1: a combining mark (U+0301) continues the metavariable's
    // name; the module the macro declares is an ordinary file beside the
    // doctest source. A doctest of this crate before it was written here.
    const COMBINING: &str = "macro_rules! decl {\n    ($m\u{301}:ident) => { mod $m\u{301}; };\n}\ndecl!(r7hidden);\nfn main() {\n    r7hidden::check();\n}\n";
    const UNICODE_IDENT: &str = "macro_rules! invoke {\n    ($名:ident, $f:expr) => { $名!($f); };\n}\ninvoke!(include, \"/elsewhere/hidden.rs\");\nfn main() {}\n";

    // None of them is recognised as an optics example -- that is the hole.
    for body in [
        MACRO,
        PATH_ATTR,
        INCLUDE,
        SEPARATED,
        CFG_ATTR,
        DOLLAR_BRACE,
        INDIRECTION,
        MODULE,
        RAW_IDENT,
        UNICODE_IDENT,
        COMBINING,
    ] {
        assert!(
            !is_optics_example(body),
            "the rule would have to see through generated code: {body}"
        );
        assert_eq!(runnable(&format!("```rust\n{body}```")).len(), 1);
    }

    // ... so discovery keeps such a page for the sake of refusing it ...
    let root = in_step_tree("generated-import");
    write_under(
        &root,
        "book/src/examples/zz.md",
        &format!("Prose.\n\n```rust\n{MACRO}```\n"),
    );
    let paths = paths_under(&root);
    assert!(
        paths.books.iter().any(|p| p.ends_with("zz.md")),
        "{:?}",
        paths.books
    );
    let err = check(&paths).expect_err("a generated import must be refused, not ignored");
    assert!(err.contains("zz.md line 3"), "{err}");
    assert!(err.contains("contains `$ {`"), "{err}");
    assert!(err.contains("cannot see through generated code"), "{err}");

    // Every spelling, each on a newly discovered page, each refused by the
    // token it needs.
    for (body, token) in [
        (PATH_ATTR, "contains `path =`"),
        (CFG_ATTR, "contains `path =`"),
        (INCLUDE, "contains `include`"),
        (SEPARATED, "contains `include`"),
        (DOLLAR_BRACE, "contains `$ {`"),
        (INDIRECTION, "contains `$m!(`"),
        (RAW_IDENT, "contains `$m!(`"),
        (UNICODE_IDENT, "contains `$m!(`"),
        (MODULE, "contains `mod x;`"),
    ] {
        write_under(
            &root,
            "book/src/examples/zz.md",
            &format!("```rust\n{body}```\n"),
        );
        let err = check(&paths_under(&root)).expect_err("a generated import must be refused");
        assert!(err.contains(token), "{token}: {err}");
    }

    // The matcher itself, on trivia that Rust allows between tokens -- and on
    // text that merely looks like it.
    assert_eq!(
        refused_token("path /* a /* b */ c */ = \"x\"").map(|(t, _)| t),
        Some("path =")
    );
    assert_eq!(
        refused_token("$ /* c */ { concat(a, b) }").map(|(t, _)| t),
        Some("$ {")
    );
    assert_eq!(
        refused_token("$m /* c */ ! (x)").map(|(t, _)| t),
        Some("$m!(")
    );
    assert_eq!(
        refused_token("path // c\n = \"x\"").map(|(t, _)| t),
        Some("path =")
    );
    // A metavariable on its own is none of the guard's business.
    assert_eq!(refused_token("($x:expr) => { $x * 3 }"), None);
    assert_eq!(refused_token("($f:expr) => { $f }"), None);
    assert_eq!(refused_token("let price = \"$5\";"), None);
    // ... and neither is a word that merely ends like a refused one, nor a
    // `$` with no identifier after it (round-6 mutants D2 and D3 survived
    // until these two lines).
    assert_eq!(refused_token("filepath.clear();"), None);
    assert_eq!(refused_token("let filepath = 3;"), None);
    assert_eq!(refused_token("$ ! ()"), None);
    // Out-of-line modules, and an inline one.
    for body in [
        "mod x;",
        "pub mod x /* { */ ;",
        "mod\n    x\n    ;",
        "mod r#type;",
        "mod 名;",
        "mod $m;",
    ] {
        assert_eq!(
            refused_token(body).map(|(t, _)| t),
            Some("mod x;"),
            "{body}"
        );
    }
    for body in [
        "mod x { fn f() {} }",
        "let module = 3;",
        "mod",
        "headmod x;",
    ] {
        assert_eq!(refused_token(body), None, "{body}");
    }
    // Raw text, deliberately: a mention in a comment is refused too.
    assert_eq!(
        refused_token("// as in include!(x)").map(|(t, _)| t),
        Some("include")
    );

    // ... and the README is covered in every layout, the packaged one included.
    let pkg = scratch_dir("generated-import-package");
    package_crate(&pkg, "karpal-optics");
    write_under(
        &pkg,
        &crate_file("README.md"),
        &format!("```rust\n{INCLUDE}```\n"),
    );
    write_under(
        &pkg,
        &crate_file("book-examples.md"),
        "```rust\nlet readme = karpal_optics::Lens::<u8, u8, u8, u8>::new(|b: &u8| *b, |_, b| b);\n```\n",
    );
    let err = check(&paths_under(&pkg)).expect_err("the README is always guarded");
    assert!(err.contains("README.md line 1"), "{err}");
    assert!(err.contains("contains `include`"), "{err}");
    let _ = std::fs::remove_dir_all(&pkg);

    // A `macro_rules!` example that assembles nothing is none of the guard's
    // business: three real book pages teach macros.
    write_under(
        &root,
        &crate_file("README.md"),
        "```rust\nlet readme = karpal_optics::Lens::<u8, u8, u8, u8>::new(|b: &u8| *b, |_, b| b);\n```\n",
    );
    write_under(
        &root,
        "book/src/examples/zz.md",
        "```rust\nmacro_rules! triple {\n    ($x:expr) => { $x * 3 };\n}\nassert_eq!(triple!(4), 12);\n```\n",
    );
    let paths = paths_under(&root);
    assert!(
        !paths.books.iter().any(|p| p.ends_with("zz.md")),
        "{:?}",
        paths.books
    );
    check(&paths).expect("a plain macro example on an unregistered page is not the guard's");

    let _ = std::fs::remove_dir_all(&root);
}

/// (t) rustdoc compiles an indented code block in the copy; this guard's fence
/// parser cannot see one. So the copy must carry none.
#[test]
fn an_indented_code_block_in_the_copy_is_refused() {
    assert_eq!(
        parser_0_13::indented_code("Intro.\n\n    let hidden = 1;\n"),
        vec![3]
    );
    assert!(parser_0_13::indented_code("```rust\n    indented inside a fence\n```\n").is_empty());
    // The real copy carries none -- which is why the guard passes on it.
    assert!(
        parser_0_13::indented_code(include_str!("../book-examples.md")).is_empty(),
        "the committed copy must carry no indented code block"
    );

    let root = in_step_tree("indented-copy");
    write_under(
        &root,
        &crate_file("book-examples.md"),
        "Intro.\n\n    let hidden = karpal_optics::Getter::<u8, u8>::new(|b: &u8| *b);\n",
    );
    let err = check(&paths_under(&root)).expect_err("an indented block is a hidden doctest");
    assert!(err.contains("line 3 opens an indented code block"), "{err}");

    let _ = std::fs::remove_dir_all(&root);
}

/// (u) Discovery continues into the Japanese tree: an unregistered Japanese
/// page is found and demanded exactly as an English one is. (The reviewer's
/// round-4 mutant that stopped the walk after `book/src` survived: only
/// English discovery had a test.)
#[test]
fn a_new_japanese_optics_page_is_discovered_too() {
    let root = in_step_tree("new-ja-page");
    write_under(
        &root,
        "book-ja/src/examples/nuevo.md",
        &format!("Prose.\n\n```rust\n{NEW_BODY}```\n"),
    );
    let paths = paths_under(&root);
    assert!(
        paths.books.iter().any(|p| p.ends_with("nuevo.md")),
        "{:?}",
        paths.books
    );
    let err = check(&paths).expect_err("not copied yet");
    assert!(
        err.contains("book-ja/src/examples/nuevo.md line 3"),
        "{err}"
    );

    let _ = std::fs::remove_dir_all(&root);
}

/// (v) The regenerator preserves the hand-written header before the marker.
/// (A round-4 mutant that dropped the header survived: the tool is ignored and
/// no test compared its output.)
#[test]
fn the_regenerator_preserves_the_header() {
    let root = in_step_tree("regen-header");
    let current = "HAND-WRITTEN HEADER\n===============\n\nSome prose that must survive.\n\n<!-- example 1: README.md line 1 -->\n\n```rust\nlet readme = karpal_optics::Lens::<u8, u8, u8, u8>::new(|b: &u8| *b, |_, b| b);\n```\n";
    write_under(&root, &crate_file("book-examples.md"), current);
    assert_eq!(
        render_copy(&paths_under(&root), current).expect("the copy is in step"),
        current,
        "a tree in step regenerates byte-identically, header included"
    );
    let text = render_copy(&paths_under(&root), current).expect("regenerate");
    assert!(text.starts_with("HAND-WRITTEN HEADER\n"), "{text}");
    assert!(text.contains("Some prose that must survive."), "{text}");
    assert!(
        text.contains("<!-- example 1: README.md line 1 -->"),
        "{text}"
    );

    // A copy whose header was deleted is refused: the tool preserves a header,
    // it does not invent one.
    let headerless = current.split_once("<!-- example 1:").expect("marker").1;
    let bare = format!("<!-- example 1:{headerless}");
    assert!(
        render_copy(&paths_under(&root), &bare)
            .expect_err("no header, nothing to preserve")
            .contains("no header above")
    );
}

/// (w) The READMEs beside the books are discovered too, in a checkout: the
/// workspace README first, then every crate README, by directory name. Three
/// optics examples on the real workspace README were compiled by nothing until
/// this -- correctly, by luck.
#[test]
fn readmes_beside_the_books_are_discovered_and_must_be_in_the_copy() {
    let root = in_step_tree("readmes-beside-the-books");
    let other = "use karpal_optics::Prism;\nlet even = Prism::new(|n: i32| if n % 2 == 0 { Ok(n) } else { Err(n) }, |n| n);\nassert_eq!(even.preview(&4), Some(4));\n";
    write_under(&root, "README.md", &format!("```rust\n{NEW_BODY}```\n"));
    write_under(
        &root,
        "karpal-recursion/README.md",
        &format!("Prose.\n\n```rust\n{other}```\n"),
    );
    // A crate README with nothing of this crate's in it is left alone.
    write_under(
        &root,
        "karpal-topos/README.md",
        "```rust\nuse karpal_topos::Presheaf;\nlet _ = Presheaf::<u8, u8>::empty();\n```\n",
    );

    let paths = paths_under(&root);
    assert!(paths.unreadable.is_empty(), "{:?}", paths.unreadable);
    let labels: Vec<String> = paths.books.iter().map(|p| paths.label(p)).collect();
    assert!(
        labels.iter().any(|l| l == "README.md (workspace root)"),
        "{labels:?}"
    );
    assert!(
        labels.iter().any(|l| l == "karpal-recursion/README.md"),
        "{labels:?}"
    );
    assert!(
        !labels.iter().any(|l| l == "karpal-topos/README.md"),
        "{labels:?}"
    );
    // The crate's own README keeps its label, and is not listed twice.
    assert_eq!(paths.label(&paths.readme), "README.md");
    assert_eq!(
        labels.iter().filter(|l| *l == "README.md").count(),
        0,
        "{labels:?}"
    );

    let err = check(&paths).expect_err("two optics examples are not in the copy");
    assert!(err.contains("README.md (workspace root) line 1"), "{err}");
    assert!(err.contains("karpal-recursion/README.md line 3"), "{err}");

    let mut copy = std::fs::read_to_string(&paths.copy).expect("read the copy");
    copy.push_str(&format!(
        "\n```rust\n{NEW_BODY}```\n\n```rust\n{other}```\n"
    ));
    std::fs::write(&paths.copy, &copy).expect("write the copy");
    let outcome = check(&paths).expect("copied, so in step");
    assert_eq!(outcome.inventory, 3, "{outcome:?}");
    // Guard order: the crate README, the known pages, then the discovered
    // READMEs -- the workspace's before any crate's.
    let position = |want: &str| {
        outcome
            .pages
            .iter()
            .position(|(label, _, _)| label == want)
            .unwrap_or_else(|| panic!("{want} missing: {:?}", outcome.pages))
    };
    assert_eq!(outcome.pages[0].0, "README.md");
    assert!(
        position("README.md (workspace root)") < position("karpal-recursion/README.md"),
        "{:?}",
        outcome.pages
    );

    let _ = std::fs::remove_dir_all(&root);
}

/// (w‴) A real package is unpacked into a directory named after the crate
/// *and version* -- `karpal-optics-0.9.1` -- not [`CRATE_DIR`]. The package
/// marker is found there, and the guard is a skip whatever sits beside it.
/// (Round 5: rebuilding the real paths on a helper that assumed the crate
/// directory is `karpal-optics` made this fail -- found by running the guard
/// in a real `cargo package` output, not by any test in the repository.)
#[test]
fn a_package_in_a_versioned_directory_is_recognised_by_its_marker() {
    let root = scratch_dir("package-versioned-directory");
    let versioned = |rel: &str| format!("karpal-optics-0.9.1/{rel}");
    package_crate(&root, "karpal-optics-0.9.1");
    write_under(
        &root,
        &versioned("README.md"),
        "```rust\nlet readme = karpal_optics::Lens::<u8, u8, u8, u8>::new(|b: &u8| *b, |_, b| b);\n```\n",
    );
    write_under(
        &root,
        &versioned("book-examples.md"),
        "```rust\nlet readme = karpal_optics::Lens::<u8, u8, u8, u8>::new(|b: &u8| *b, |_, b| b);\n```\n",
    );
    // The checkout this package was unpacked inside.
    write_under(&root, "README.md", &format!("```rust\n{NEW_BODY}```\n"));
    write_under(
        &root,
        "book/src/anything.md",
        &format!("```rust\n{NEW_BODY}```\n"),
    );

    let crate_dir = root.join("karpal-optics-0.9.1");
    let paths = GuardPaths::in_dirs(&root, crate_dir.clone());
    assert!(paths.packaged.exists(), "{}", paths.packaged.display());
    assert_eq!(paths.readme, crate_dir.join("README.md"));
    let outcome = check(&paths).expect("the packaged layout is a skip");
    assert_eq!(outcome.notice, Some(NO_BOOKS_SKIP));

    let _ = std::fs::remove_dir_all(&root);
}

/// (w⁗) A stray marker in a checkout must not turn the books off -- with the
/// books present or removed. (Round 5: with a stray `Cargo.toml.orig` and the
/// ten known pages missing, the guard printed its skip line and passed. A
/// package is the marker *and* a manifest `cargo package` wrote.)
#[test]
fn a_stray_marker_in_a_checkout_does_not_turn_the_books_off() {
    let root = in_step_tree("stray-marker");
    write_under(
        &root,
        &crate_file(PACKAGED_MARKER),
        "# the original manifest\n",
    );
    let paths = paths_under(&root);
    assert!(paths.packaged.exists() && !paths.is_package);

    // Books present: the checkout's rules apply, and the stray marker is
    // named rather than tolerated.
    let err = check(&paths).expect_err("a stray marker is refused, books or no books");
    assert!(err.contains("must never turn off the books"), "{err}");

    // Manifest missing: the guard cannot say whether this is a package, and
    // "cannot tell" is not "package".
    let manifest = root.join(crate_file("Cargo.toml"));
    std::fs::remove_file(&manifest).expect("remove the manifest");
    let err = check(&paths_under(&root)).expect_err("a marker beside no manifest is refused");
    assert!(
        err.contains("cannot be read") && err.contains("must never turn off the books"),
        "{err}"
    );
    write_under(&root, &crate_file("Cargo.toml"), CHECKOUT_MANIFEST);

    // Books removed: still not a skip. The marker alone decided this before.
    for rel in KNOWN_OPTICS_PAGES {
        std::fs::remove_file(root.join(rel)).expect("remove a known page");
    }
    let err = check(&paths_under(&root))
        .expect_err("a stray marker must not turn a checkout without books into a package");
    assert!(err.contains("must never turn off the books"), "{err}");
    assert!(
        !err.contains("skip: no books"),
        "the books may not be skipped on a marker alone: {err}"
    );

    let _ = std::fs::remove_dir_all(&root);
}

/// A manifest that is not TOML cannot be read, and so is not evidence of
/// anything: a string left open, a bare word where a value belongs -- `Err`,
/// whether what follows would have made the manifest a package's or a
/// checkout's. (Round 6's own fix swallowed the rest of an unclosed string;
/// round 7's blanker read the four-quote string ending that `cargo package`
/// really writes as a string left open, and refused a genuine package. A
/// parser knows both.)
#[test]
fn a_manifest_that_is_not_toml_cannot_be_read() {
    let read = |text: &str| {
        toml::from_str::<toml::Table>(text).map(|table| inherits_from_a_workspace(&table))
    };
    for text in [
        "description = \"open\nkarpal-core.workspace = true\n",
        "description = \"open\nkarpal-core.workspace = true\ntitle = \"x\"\n",
        "description = \"\"\"open\nkarpal-core.workspace = true\n",
        "name = bare\n",
    ] {
        assert!(read(text).is_err(), "{text:?}");
    }
    // Valid TOML that hand-written readers got wrong: the four-quote ending
    // (a content quote then the terminator), in both string kinds; a leading
    // byte-order mark; and, for contrast, a real inheritance key.
    for (text, inherits) in [
        (
            "[package.metadata.karpal]\ntext = \"\"\"first\nlast\"\"\"\"\n",
            false,
        ),
        ("d = '''last''''\n", false),
        ("a = \"\"\"x\nworkspace = true\n\"\"\"\nb = 1\n", false),
        ("\u{feff}[package]\nname = \"x\"\n", false),
        (
            "[package.metadata.karpal]\nworkspace = \"a note\"\n[dependencies]\nkarpal-core = { workspace = true }\n",
            true,
        ),
    ] {
        assert_eq!(read(text).expect("valid TOML"), inherits, "{text:?}");
    }
}

/// (w⁗′) A manifest that cannot be parsed is not evidence of a
/// package. With the marker beside it the refusal is the stray-marker one,
/// naming why -- whether what follows the string left open is a checkout's
/// manifest or a package's.
#[test]
fn a_manifest_that_cannot_be_walked_is_not_evidence_of_a_package() {
    let root = in_step_tree("unwalkable-manifest");
    write_under(
        &root,
        &crate_file(PACKAGED_MARKER),
        "# the original manifest\n",
    );
    for rest in [CHECKOUT_MANIFEST, PACKAGED_MANIFEST] {
        write_under(
            &root,
            &crate_file("Cargo.toml"),
            &format!("description = \"open\n{rest}"),
        );
        let paths = paths_under(&root);
        assert!(paths.packaged.exists() && !paths.is_package);
        let err = check(&paths).expect_err("a manifest that cannot be walked is not a package's");
        assert!(
            err.contains("cannot be parsed as TOML")
                && err.contains("must never turn off the books"),
            "{err}"
        );
        assert!(!err.contains("skip: no books"), "{err}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// (w″) A package unpacked inside a checkout sits beside that checkout's
/// ten known pages. They are not its: nothing beside the crate is read, so
/// the guard is the same skip as alone. (Round 5 refused this as "a marker
/// and a book page cannot both be right", which made a package depend on its
/// unpacker's files: round 6, R6-2. The stray marker that check was really
/// after is (w⁗).)
#[test]
fn a_package_beside_a_checkout_s_pages_is_still_a_package() {
    let root = in_step_tree("package-beside-known-pages");
    package_crate(&root, "karpal-optics");

    let paths = paths_under(&root);
    assert!(paths.is_package, "two facts, both present");
    assert!(
        paths.books.is_empty(),
        "nothing beside the crate is listed: {:?}",
        paths.books
    );
    let outcome = check(&paths).expect("the checkout's pages beside a package are not its");
    assert_eq!(outcome.notice, Some(NO_BOOKS_SKIP));
    assert_eq!(outcome.pages.len(), 1, "only the crate README is compared");

    let _ = std::fs::remove_dir_all(&root);
}

/// (w″′) The same, with the book directory beside the package unreadable --
/// it is not a package's to read.
#[cfg(unix)]
#[test]
fn a_package_beside_an_unreadable_book_is_still_a_package() {
    use std::os::unix::fs::PermissionsExt;

    let root = in_step_tree("package-beside-unreadable-book");
    package_crate(&root, "karpal-optics");
    let book = root.join("book");
    std::fs::set_permissions(&book, std::fs::Permissions::from_mode(0o000)).expect("chmod 000");

    let paths = paths_under(&root);
    let result = check(&paths);
    std::fs::set_permissions(&book, std::fs::Permissions::from_mode(0o700)).expect("chmod 700");
    assert!(
        paths.books.is_empty() && paths.unreadable.is_empty(),
        "the book beside a package was not so much as listed: {:?} {:?}",
        paths.books,
        paths.unreadable
    );
    let outcome = result.expect("an unreadable neighbour is not a package's to read");
    assert_eq!(outcome.notice, Some(NO_BOOKS_SKIP));

    let _ = std::fs::remove_dir_all(&root);
}

/// (w″″) And with the checkout's READMEs beside it too -- the workspace one
/// and crate ones, carrying optics examples that are not in the package's
/// copy.
#[test]
fn a_package_beside_a_checkout_s_readmes_is_still_a_package() {
    let root = in_step_tree("package-beside-readmes");
    package_crate(&root, "karpal-optics");
    write_under(&root, "README.md", &format!("```rust\n{NEW_BODY}```\n"));
    write_under(
        &root,
        "karpal-std/README.md",
        &format!("```rust\n{NEW_BODY}```\n"),
    );

    let outcome = check(&paths_under(&root)).expect("the checkout's READMEs are not its");
    assert_eq!(outcome.notice, Some(NO_BOOKS_SKIP));

    let _ = std::fs::remove_dir_all(&root);
}

/// (w′) In a package nothing beside the crate is walked: there, the parent
/// directory belongs to whoever unpacked the crate.
#[test]
fn in_a_package_nothing_beside_the_crate_is_walked() {
    let root = scratch_dir("package-no-neighbours");
    package_crate(&root, "karpal-optics");
    write_under(
        &root,
        &crate_file("README.md"),
        "```rust\nlet readme = karpal_optics::Lens::<u8, u8, u8, u8>::new(|b: &u8| *b, |_, b| b);\n```\n",
    );
    write_under(
        &root,
        &crate_file("book-examples.md"),
        "```rust\nlet readme = karpal_optics::Lens::<u8, u8, u8, u8>::new(|b: &u8| *b, |_, b| b);\n```\n",
    );
    // Neighbours an unpacked package may have, carrying optics examples --
    // and (round 5, R5-3) a book root beside it, which used to switch the
    // guard into checkout mode and fail claiming ten missing pages.
    write_under(&root, "README.md", &format!("```rust\n{NEW_BODY}```\n"));
    write_under(
        &root,
        "karpal-std/README.md",
        &format!("```rust\n{NEW_BODY}```\n"),
    );
    write_under(
        &root,
        "book/src/anything.md",
        &format!("```rust\n{NEW_BODY}```\n"),
    );
    // And a deployment file pinning a renderer this guard does not know --
    // which a checkout beside it would have to refuse.
    write_under(
        &root,
        "netlify.toml",
        "[build]\ncommand = \"cargo install mdbook --version 9.9.9\"\n",
    );

    let paths = paths_under(&root);
    assert!(paths.unreadable.is_empty(), "{:?}", paths.unreadable);
    // In a package the root is the crate: every path the guard holds is
    // inside it. (Round 7, R7-2.)
    assert_eq!(
        paths.root,
        root.join(CRATE_DIR),
        "a package's root is the crate itself"
    );
    assert!(
        deployment_file(&paths)
            .expect("a package has no deployment file to fail on")
            .is_none(),
        "a package reads no deployment file beside it"
    );
    // A package discovers nothing beside the crate: no page, known or not,
    // and neither README -- beside a known optics page, which a checkout
    // would have demanded. (Round 7, R7-9: this used to say the known pages
    // were "listed present-or-not by construction" and to assert that nothing
    // else appeared -- true of an empty list, which is what a package has.)
    assert!(
        paths.books.is_empty(),
        "a package discovers nothing beside the crate: {:?}",
        paths.books
    );
    let outcome = check(&paths).expect("the packaged layout is a skip");
    assert_eq!(outcome.notice, Some(NO_BOOKS_SKIP));

    let _ = std::fs::remove_dir_all(&root);
}

/// (z) A value is not a key. A genuine package whose description says
/// `.workspace` -- produced by `cargo package` in the round-6 review -- was
/// refused as "not a package" by a substring search. Read from the parsed
/// manifest now: a key is a key however it is written -- quoted, dotted,
/// under a quoted table header -- and a value is never one.
#[test]
fn a_value_mentioning_workspace_is_not_an_inheritance_key() {
    let read = |text: &str| {
        inherits_from_a_workspace(&toml::from_str::<toml::Table>(text).expect("valid TOML"))
    };
    let packaged = format!(
        "{PACKAGED_MANIFEST}description = \"A .workspace value: optics\"\nrepository = \
         \"https://x/y.workspace.git\"\n"
    );
    assert!(!read(&packaged));
    assert!(!read(&format!(
        "{packaged}# karpal-core.workspace = true\n"
    )));
    assert!(!read(
        "description = \"\"\"\nversion.workspace = true\n\"\"\"\n"
    ));
    assert!(read(CHECKOUT_MANIFEST));
    assert!(read("karpal-core = { workspace = true }"));
    assert!(read("version.workspace=true"));
    assert!(
        read("version.\"workspace\" = true"),
        "a quoted key is the key"
    );

    // Per table: under `metadata`, a key called `workspace` is a value.
    for not_inheriting in [
        "[package.metadata.karpal]\nworkspace = \"a note\"\n",
        "[package.metadata]\nworkspace = true\n",
        "[package.metadata.karpal]\nfoo.workspace = \"a note\"\n",
        "[dependencies.foo.metadata]\nworkspace = \"x\"\n",
        // Quoted, it is the same table.
        "[package.\"metadata\"]\nworkspace = true\n",
        // A workspace root's own tables are not a package's.
        "[workspace.foo]\nworkspace = true\n",
        // A key that merely contains the word.
        "[package]\nmy_workspace = true\nworkspaces = 1\n",
        // Not the boolean.
        "[dependencies.foo]\nworkspace = \"true\"\n",
    ] {
        assert!(!read(not_inheriting), "{not_inheriting:?}");
    }
    for inheriting in [
        "[dependencies.foo]\nworkspace = true\n",
        "[package]\nname.workspace = true\n",
        "[package.metadata.karpal]\nworkspace = \"a note\"\n[dependencies]\nkarpal-core = { workspace = true }\n",
        "[target.'cfg(unix)'.dev-dependencies]\nkarpal-core.workspace = true\n",
        "['dependencies']\nkarpal-core = { 'workspace' = true }\n",
    ] {
        assert!(read(inheriting), "{inheriting:?}");
    }

    // And through the real question: both files are read from disk.
    let root = scratch_dir("workspace-in-a-value");
    package_crate(&root, "karpal-optics");
    write_under(&root, &crate_file("Cargo.toml"), &packaged);
    write_under(&root, &crate_file("README.md"), "No examples.\n");
    write_under(&root, &crate_file("book-examples.md"), "");
    assert!(
        GuardPaths::at(&root).is_package,
        "a value is not a key: a package is a package"
    );

    let _ = std::fs::remove_dir_all(&root);
}

/// (z′) The other conjunct, on its own: a normalised manifest with no marker
/// is a checkout, and the checkout's rules apply. (Round 6, mutant D7
/// survived: no fixture had one fact without the other in this direction.)
#[test]
fn a_normalised_manifest_without_the_marker_is_a_checkout() {
    let root = in_step_tree("normalised-without-marker");
    write_under(&root, &crate_file("Cargo.toml"), PACKAGED_MANIFEST);

    let paths = paths_under(&root);
    assert!(!paths.is_package, "one fact is not two");
    let outcome = check(&paths).expect("a checkout with its pages is checked as one");
    assert_eq!(outcome.notice, None, "the books were compared, not skipped");

    for rel in KNOWN_OPTICS_PAGES {
        std::fs::remove_file(root.join(rel)).expect("remove a known page");
    }
    let err = check(&paths_under(&root)).expect_err("no marker, no books: a broken checkout");
    assert!(err.contains("not a packaged crate"), "{err}");

    let _ = std::fs::remove_dir_all(&root);
}

/// (aa) The fifth token sequence, end to end: a page whose fence declares an
/// out-of-line module is discovered and refused, whether or not the module
/// file is beside the copy -- the declaration is what is refused, because the
/// file can always be added.
#[test]
fn an_out_of_line_module_on_a_new_page_is_refused() {
    const PAGE: &str =
        "# Route\n\n```rust\nmod r6hidden;\nfn main() {\n    r6hidden::check();\n}\n```\n";
    const MODULE_FILE: &str = "pub fn check() {\n    let l = karpal_optics::SimpleLens::new(|s: &i32| *s, |_, b| b);\n    \
         assert_eq!(l.get(&7), 7);\n}\n";

    for with_file in [false, true] {
        let root = in_step_tree(&format!("out-of-line-module-{with_file}"));
        write_under(&root, "book/src/r6-route.md", PAGE);
        if with_file {
            write_under(&root, &crate_file("r6hidden.rs"), MODULE_FILE);
        }
        let paths = paths_under(&root);
        assert!(
            paths.books.iter().any(|p| p.ends_with("r6-route.md")),
            "with_file = {with_file}: the page is kept so that it can be refused: {:?}",
            paths.books
        );
        let err = check(&paths).expect_err("an out-of-line module is refused");
        assert!(
            err.contains("r6-route.md line 3"),
            "with_file = {with_file}: {err}"
        );
        assert!(
            err.contains("contains `mod x;`"),
            "with_file = {with_file}: {err}"
        );

        let _ = std::fs::remove_dir_all(&root);
    }
}

/// (y) An optics README inside a crate directory the guard may not enter is a
/// failure naming it -- not a crate without a README. (Round 5, R5-2: the
/// first README walk asked with `is_file()`, which answers "no" to a path it
/// cannot classify, and went quiet.)
#[cfg(unix)]
#[test]
fn an_unreadable_crate_directory_with_a_readme_is_a_failure() {
    use std::os::unix::fs::PermissionsExt;

    let root = in_step_tree("locked-crate-readme");
    write_under(
        &root,
        "karpal-r5-locked/README.md",
        &format!("```rust\n{NEW_BODY}```\n"),
    );
    let locked = root.join("karpal-r5-locked");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).expect("chmod 000");

    let result = check(&paths_under(&root));
    if std::fs::read_dir(&locked).is_ok() {
        println!("skip: mode bits do not deny listing here -- this path is not exercisable");
        let _ = std::fs::remove_dir_all(&root);
        return;
    }
    let err = result.expect_err("a README the guard cannot classify is a failure");
    assert!(
        err.contains("karpal-r5-locked/README.md") && err.contains("cannot be classified"),
        "{err}"
    );

    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o700)).expect("chmod 700");
    let paths = paths_under(&root);
    assert!(paths.unreadable.is_empty(), "{:?}", paths.unreadable);
    assert!(
        paths.books.contains(&locked.join("README.md")),
        "{:?}",
        paths.books
    );

    let _ = std::fs::remove_dir_all(&root);
}

/// (y″) A repository entry the guard cannot classify at all -- here a
/// symbolic link that points at itself -- is a failure naming it. (Round 5:
/// `metadata` on a directory one may not *list* still succeeds, so the locked
/// directory above never reaches this arm.)
#[cfg(unix)]
#[test]
fn an_entry_that_cannot_be_classified_is_a_failure() {
    let root = in_step_tree("unclassifiable-entry");
    std::os::unix::fs::symlink("karpal-r5-loop", root.join("karpal-r5-loop")).expect("a symlink");

    let paths = paths_under(&root);
    assert_eq!(paths.unreadable.len(), 1, "{:?}", paths.unreadable);
    let err = check(&paths).expect_err("an entry that cannot be classified is a failure");
    assert!(
        err.contains("karpal-r5-loop") && err.contains("cannot be classified"),
        "{err}"
    );

    let _ = std::fs::remove_dir_all(&root);
}

/// (y′) A README in name only -- a directory where the page should be -- is
/// said so; it is not an absent README.
#[test]
fn a_readme_that_is_a_directory_is_a_failure() {
    let root = in_step_tree("readme-is-a-directory");
    let dir = root.join("karpal-new/README.md");
    std::fs::create_dir_all(&dir).expect("a directory named README.md");

    let paths = paths_under(&root);
    assert_eq!(paths.unreadable.len(), 1, "{:?}", paths.unreadable);
    let err = check(&paths).expect_err("a directory in place of a README is a failure");
    assert!(err.contains("is a directory, not a page"), "{err}");

    let _ = std::fs::remove_dir_all(&root);
}

/// Fact 2 of the token boundary ([`REFUSED_TOKENS`]), read from the tree
/// rather than argued. Round 5 wrote it as a theorem -- "a dependency of a
/// dependency that named this crate would be a cycle" -- and round 6's
/// reviewer pointed out that a macro can *emit* a name at its expansion site
/// with no dependency edge at all. So what is checked is what makes that
/// impossible here: every crate a doctest of this crate can name without
/// naming this one -- its dependencies, theirs, and its own dev-dependencies
/// -- is either a **workspace crate** that is not a proc-macro crate and
/// whose sources neither mention this crate nor contain a macro expansion or
/// a metavariable expression (`${`, `$$`), or a **registry crate** named in
/// [`ASSUMED_REGISTRY_DEV_DEPENDENCIES`]. Anything else is refused, with the
/// reason: so is a dependency table or value the reader does not know, and a
/// manifest that is not TOML.
///
/// The whole check is a function of two directories
/// ([`check_dependency_sources`]), so that the real tree and a fabricated one
/// go through the same code, and every refusal can be driven on the latter
/// ([`the_dependency_walk_refuses_what_it_cannot_check`]). (Round 7, R7-7:
/// the filter over the dependency sources lived in this test alone; disabled,
/// no fixture noticed.)
#[test]
fn dependencies_do_not_reexport_this_crate() {
    let paths = GuardPaths::repository();
    if paths.is_package {
        println!("skip: a package has no dependencies' sources beside it");
        return;
    }
    let report =
        check_dependency_sources(&paths.crate_dir, &paths.root).unwrap_or_else(|e| panic!("{e}"));
    println!(
        "checked: {} workspace crates ({}), {} source files: none a proc-macro crate, none \
         naming this crate, none able to assemble its name",
        report.workspace.len(),
        report.workspace.join(", "),
        report.files
    );
    println!(
        "assumed, not checked: {} dev-dependencies on {} registry packages: {}",
        report.registry.len(),
        ASSUMED_REGISTRY_DEV_DEPENDENCIES.len(),
        report
            .registry
            .iter()
            .map(|(name, package)| {
                if name == package {
                    name.clone()
                } else {
                    format!("{name} (= {package})")
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    );
}

/// One dependency as a manifest declares it: `(section, name, package, dir)`.
type DeclaredDependency = (String, String, String, Option<std::path::PathBuf>);

/// The registry crates [`REFUSED_TOKENS`] names as its one assumption, as the
/// packages a manifest would name them by. A dev-dependency outside this list
/// fails the test until the assumption is extended on purpose.
const ASSUMED_REGISTRY_DEV_DEPENDENCIES: [&str; 3] = ["proptest", "pulldown-cmark", "toml"];

/// What the walk found: the workspace crates in the closure (by directory),
/// where each one's sources are (its library's directory, as its manifest
/// says), and the registry dev-dependencies as `(name, package)`.
#[derive(Debug)]
struct DependencyClosure {
    workspace: std::collections::BTreeSet<std::path::PathBuf>,
    source_roots: std::collections::BTreeMap<std::path::PathBuf, std::path::PathBuf>,
    registry: Vec<(String, String)>,
}

/// What [`check_dependency_sources`] found.
#[derive(Debug)]
struct DependencyReport {
    /// Workspace crates in the closure, by directory name -- the crate under
    /// test is not among them.
    workspace: Vec<String>,
    /// `.rs` files read under those crates' `src/`.
    files: usize,
    /// Registry dev-dependencies, as `(name, package)`.
    registry: Vec<(String, String)>,
}

/// Does this source contain a macro expansion or a metavariable expression --
/// either of which can assemble a name the text never spells out? `${…}`
/// pastes what it computes; `$$` pastes the identifier its expansion context
/// happens to bind. (Round 7, R7-6: a dependency's macro
/// `macro_rules! reach { () => { ${concat(karpal_, optics)} } }` reached this
/// crate from a source that did not contain the name, and the walk reported
/// that source clean.)
fn can_assemble_a_name(text: &str) -> bool {
    text.contains("${") || text.contains("$$")
}

/// Does this source invoke `include` -- the word, then trivia, then `!`?
/// `include!` makes a file say what another file says, and the other file is
/// wherever the path leads. (Round 7, own finding: `include!("../secret.rs")`
/// in a dependency's `src/lib.rs` pulled in a macro naming this crate from a
/// file the walk never opened; the guard reported "none naming this crate",
/// and a doctest calling that macro compiled.) `include_str!` and
/// `include_bytes!` make strings and bytes, not items, and prose that happens
/// to say "include" does not put a `!` after it.
fn includes_another_file(text: &str) -> bool {
    token_then(text, "include", "!", true)
}

/// Does this source carry a path attribute -- `#[`, then trivia, then `path`
/// as a word? `#[path = "…"] mod x;` reads its module from wherever the path
/// leads. (rustc rejects `# [path`; the contiguous form is the one that
/// compiles.) An ordinary `path = …` assignment is not refused.
fn has_a_path_attribute(text: &str) -> bool {
    let mut from = 0;
    while let Some(i) = text[from..].find("#[") {
        let at = from + i + "#[".len();
        from = at;
        let path_at = skip_trivia(text, at);
        if stands_alone(text, path_at, "path") && text[path_at..].starts_with("path") {
            return true;
        }
    }
    false
}

/// What a dependency's source carries that this guard cannot read past, by
/// name: it mentions this crate; it can assemble the name; it includes
/// another file; it declares a module path.
fn source_offences(text: &str) -> Vec<&'static str> {
    let mut offences = Vec::new();
    if text.contains("karpal_optics") {
        offences.push("names this crate");
    }
    if can_assemble_a_name(text) {
        offences.push("can assemble its name");
    }
    if includes_another_file(text) {
        offences.push("includes another file");
    }
    if has_a_path_attribute(text) {
        offences.push("declares a module path");
    }
    offences
}

/// Fact 2 as one function of two directories, so that the real tree and a
/// fabricated one go through the same code. `Err` names the reason for every
/// refusal: a manifest that cannot be read, a library this walk cannot
/// locate or may not read, a proc-macro crate or an unchecked dependency in
/// the closure, a source that names this crate, can assemble its name,
/// includes another file or declares a module path, a registry
/// dev-dependency the assumption does not name.
fn check_dependency_sources(
    crate_dir: &std::path::Path,
    root: &std::path::Path,
) -> Result<DependencyReport, String> {
    let closure = dependency_closure(crate_dir, root)?;
    let sources = read_closure_sources(&closure, crate_dir)?;
    let culprits: Vec<String> = sources
        .iter()
        .filter_map(|(file, text)| {
            let offences = source_offences(text);
            (!offences.is_empty()).then(|| format!("{} ({})", file.display(), offences.join(", ")))
        })
        .collect();
    if !culprits.is_empty() {
        return Err(format!(
            "a dependency's source cannot be read as what it says: {} -- it names this \
             crate, can assemble its name, or pulls text from a file this walk does not \
             read (`include!`, a path attribute); a dependency of this crate must not \
             re-export it or emit its name, and the token boundary in this guard rests \
             on that",
            culprits.join("; ")
        ));
    }
    let unnamed = unnamed_registry_dev_dependencies(&closure);
    if !unnamed.is_empty() {
        return Err(format!(
            "registry dev-dependencies the boundary does not name: {} -- extend the assumption \
             in `REFUSED_TOKENS` deliberately (after checking the crate), or replace the \
             dependency",
            unnamed.join(", ")
        ));
    }
    // The count and the names in the printed line are one list: the crate
    // under test is not one of its own dependencies.
    let workspace: Vec<String> = crate_names(&closure)
        .into_iter()
        .filter(|n| n.as_str() != "karpal-optics")
        .collect();
    if workspace.len() != closure.workspace.len() {
        return Err(format!(
            "the crate under test is among its own dependencies: {closure:?}"
        ));
    }
    Ok(DependencyReport {
        workspace,
        files: sources.len(),
        registry: closure.registry,
    })
}

/// Walk the dependencies a doctest of the crate at `crate_dir` can name,
/// without naming that crate: its normal and dev dependencies, and every
/// dependency's normal dependencies. A workspace crate is a directory with a
/// `Cargo.toml` where the manifest points (a `path =`, or `<root>/<name>`).
/// Refused, with the reason: a proc-macro crate in the closure; a normal
/// dependency that is not a workspace crate; a dependency table or value this
/// reader does not know.
///
/// Every manifest is read from its parsed form ([`parse_manifest`]), so a
/// quoted table header, a quoted key, a dependency named by a table
/// (`[dev-dependencies.foo]`) and one named inline are the same entry.
/// (Round 7, R7-3: a line reader saw `["dependencies"]` as an empty header
/// and reported "0 workspace crates" -- and passed.)
fn dependency_closure(
    crate_dir: &std::path::Path,
    root: &std::path::Path,
) -> Result<DependencyClosure, String> {
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::{Path, PathBuf};

    /// Where this crate's sources are: the directory of its library target --
    /// `[lib] path`, or `src/` when the manifest does not say. The directory
    /// is the declared path without its last component, joined onto the crate
    /// -- never a step up from anywhere -- and it must exist and lie inside
    /// the crate's own directory once both are resolved; a library outside it
    /// is refused, its files being not this walk's to read. (Round 7, own
    /// finding: every crate was read under `src/` whatever its manifest said.
    /// The scanner below made this function what it is: its first draft went
    /// up with `.parent()`.)
    fn source_root(dir: &Path, manifest: &toml::Table) -> Result<PathBuf, String> {
        let declared = manifest
            .get("lib")
            .and_then(|lib| lib.get("path"))
            .map(|value| match value {
                toml::Value::String(rel) => Ok(rel.as_str()),
                other => Err(format!(
                    "{}: [lib] names its path as {other:?}, not a string",
                    dir.display()
                )),
            })
            .transpose()?;
        let Some(rel) = declared else {
            return Ok(dir.join("src"));
        };
        let root = match rel.rsplit_once('/') {
            Some((head, _)) => dir.join(head),
            None => dir.to_path_buf(),
        };
        let locate = |path: &Path| {
            path.canonicalize()
                .map_err(|e| format!("{} cannot be located ({e})", path.display()))
        };
        let (root, inside) = (locate(&root)?, locate(dir)?);
        if root.strip_prefix(&inside).is_err() {
            return Err(format!(
                "{}: its library is at {rel:?}, outside the crate's own directory -- sources \
                 there are not read by this walk",
                dir.display()
            ));
        }
        Ok(root)
    }

    /// The three dependency tables cargo reads, by the kind a doctest sees.
    const KINDS: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

    /// Is this a proc-macro crate? Cargo makes it one two ways: a `proc-macro`
    /// (or `proc_macro`) key of the `[lib]` table with the value `true` --
    /// however the key and the table are spelled or quoted, and as a dotted
    /// key at the root, which is the same table; or `proc-macro` listed in the
    /// target's `crate-type` (`crate_type` before the 2024 edition), the form
    /// cargo warns about and honours all the same. Read from the parsed
    /// manifest. (Round 7, R7-4: `'proc-macro' = true` and `['lib']
    /// proc-macro = true` compiled as proc-macro crates and walked past a
    /// reader that knew two spellings. Every spelling in the fixture below
    /// was then compiled as a proc-macro crate, a dependent invoking each
    /// macro -- `crate-type` included, found while the next contract was
    /// being written: a proc-macro crate is ordinary Rust and can assemble a
    /// name at run time, so it is refused by what it *is*, whatever its
    /// source says. `proc-macro = false` compiled to an ordinary library and
    /// the same invocation failed.)
    fn declares_proc_macro(manifest: &toml::Table) -> bool {
        let Some(lib) = manifest.get("lib").and_then(toml::Value::as_table) else {
            return false;
        };
        let by_key = ["proc-macro", "proc_macro"]
            .iter()
            .any(|key| lib.get(*key) == Some(&toml::Value::Boolean(true)));
        let by_crate_type = ["crate-type", "crate_type"].iter().any(|key| {
            matches!(
                lib.get(*key),
                Some(toml::Value::Array(types))
                    if types.iter().any(|t| t.as_str() == Some("proc-macro"))
            )
        });
        by_key || by_crate_type
    }

    fn unreadable(dir: &Path, what: &str, detail: &str) -> String {
        format!(
            "{}: {what} this reader does not know -- {detail}; extend the reader, do not let \
             it skip",
            dir.display()
        )
    }

    /// One dependency as its entry says: a version requirement (resolved by
    /// name), or a table with `path`, `package`, `workspace`, `version`, …
    fn read_dependency(
        dir: &Path,
        kind: &'static str,
        name: &str,
        value: &toml::Value,
    ) -> Result<DeclaredDependency, String> {
        let text = |key: &str| -> Result<Option<&str>, String> {
            match value.get(key) {
                None => Ok(None),
                Some(toml::Value::String(s)) => Ok(Some(s.as_str())),
                Some(other) => Err(unreadable(
                    dir,
                    &format!("`{name}` names its `{key}` as"),
                    &format!("{other:?}"),
                )),
            }
        };
        match value {
            toml::Value::String(_) => {
                Ok((kind.to_string(), name.to_string(), name.to_string(), None))
            }
            toml::Value::Table(_) => {
                let path = text("path")?.map(|rel| dir.join(rel));
                // An empty package name would stand for the root itself.
                let package = match text("package")? {
                    Some(package) if !package.is_empty() => package.to_string(),
                    Some(_) => {
                        return Err(format!(
                            "{}: `{name}` names an empty package, which would stand for the root \
                             itself",
                            dir.display()
                        ));
                    }
                    None => name.to_string(),
                };
                Ok((kind.to_string(), name.to_string(), package, path))
            }
            other => Err(unreadable(
                dir,
                &format!("`{name}` is declared as"),
                &format!("{other:?}"),
            )),
        }
    }

    /// Every dependency table in `table` -- the three kinds at this level,
    /// and the same under each target. Any other table whose name says
    /// "dependencies" is refused rather than skipped.
    fn dependency_tables(
        dir: &Path,
        table: &toml::Table,
        prefix: &str,
        out: &mut Vec<DeclaredDependency>,
    ) -> Result<(), String> {
        for key in table.keys() {
            if !KINDS.iter().any(|k| *k == key) && key.contains("dependencies") {
                return Err(unreadable(
                    dir,
                    "a dependency table",
                    &format!("[{prefix}{key}]"),
                ));
            }
        }
        for kind in KINDS {
            match table.get(kind) {
                None => {}
                Some(toml::Value::Table(deps)) => {
                    for (name, value) in deps {
                        out.push(read_dependency(dir, kind, name, value)?);
                    }
                }
                Some(other) => {
                    return Err(unreadable(
                        dir,
                        "a dependency table",
                        &format!("[{prefix}{kind}] = {other:?}"),
                    ));
                }
            }
        }
        Ok(())
    }

    /// The dependencies a parsed manifest declares, as
    /// `(kind, name, package, dir)` -- `dir` the directory a path dependency
    /// points at, `None` for one resolved by name.
    fn dependencies(dir: &Path, manifest: &toml::Table) -> Result<Vec<DeclaredDependency>, String> {
        let mut out = Vec::new();
        dependency_tables(dir, manifest, "", &mut out)?;
        if let Some(targets) = manifest.get("target") {
            let toml::Value::Table(targets) = targets else {
                return Err(unreadable(dir, "a target table", "`target` is not a table"));
            };
            for (cfg, target) in targets {
                let toml::Value::Table(target) = target else {
                    return Err(unreadable(
                        dir,
                        "a target table",
                        &format!("`target.{cfg}` is not a table"),
                    ));
                };
                dependency_tables(dir, target, &format!("target.{cfg}."), &mut out)?;
            }
        }
        Ok(out)
    }

    let mut to_visit = vec![(crate_dir.to_path_buf(), true)];
    let mut seen: BTreeSet<PathBuf> = BTreeSet::new();
    let mut closure = DependencyClosure {
        workspace: BTreeSet::new(),
        source_roots: BTreeMap::new(),
        registry: Vec::new(),
    };
    while let Some((dir, is_the_crate)) = to_visit.pop() {
        if !seen.insert(dir.clone()) {
            continue;
        }
        let manifest_path = dir.join("Cargo.toml");
        let manifest = parse_manifest(&manifest_path)?;
        if declares_proc_macro(&manifest) {
            return Err(format!(
                "{} is a proc-macro crate: it can emit any token into a doctest, and the token \
                 boundary does not cover it",
                dir.display()
            ));
        }
        closure
            .source_roots
            .insert(dir.clone(), source_root(&dir, &manifest)?);
        for (kind, name, package, path) in dependencies(&dir, &manifest)? {
            // Doctests see a crate's normal and dev dependencies, and a
            // dependency's normal dependencies. Never a build dependency, and
            // never a dependency's dev dependencies.
            let visible = kind == "dependencies" || (is_the_crate && kind == "dev-dependencies");
            if !visible {
                continue;
            }
            // One crate, one path: a dependency reached by name and the same
            // one reached by `path = "../…"` are one entry.
            let dep_dir = path.unwrap_or_else(|| root.join(&package));
            let dep_dir = dep_dir.canonicalize().unwrap_or(dep_dir);
            if dep_dir.join("Cargo.toml").is_file() {
                closure.workspace.insert(dep_dir.clone());
                to_visit.push((dep_dir, false));
            } else if is_the_crate && kind == "dev-dependencies" {
                closure.registry.push((name, package));
            } else {
                return Err(format!(
                    "{} depends on `{name}` ({}), which is not a workspace crate: the token \
                     boundary has not been extended to it. Check its sources, or refuse the \
                     route it opens",
                    dir.display(),
                    dep_dir.display()
                ));
            }
        }
    }
    Ok(closure)
}

/// The workspace crates in the closure, by directory name.
fn crate_names(closure: &DependencyClosure) -> Vec<String> {
    closure
        .workspace
        .iter()
        .map(|d| {
            d.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        })
        .collect()
}

/// The closure's `.rs` files, each crate under the directory its manifest
/// says its library is in, excluding the crate under test (which names
/// itself), with every file read: `(files, contents)`.
fn read_closure_sources(
    closure: &DependencyClosure,
    crate_dir: &std::path::Path,
) -> Result<Vec<(std::path::PathBuf, String)>, String> {
    let mut out = Vec::new();
    for dir in &closure.workspace {
        if dir == crate_dir || dir.canonicalize().ok() == crate_dir.canonicalize().ok() {
            continue;
        }
        let sources = closure.source_roots.get(dir).ok_or_else(|| {
            format!(
                "{} is in the closure but where its sources are was not recorded",
                dir.display()
            )
        })?;
        let (files, errors) = files_under(sources, "rs");
        if !errors.is_empty() {
            return Err(errors.join("\n"));
        }
        if files.is_empty() {
            return Err(format!("no sources under {}", dir.display()));
        }
        for file in files {
            let text =
                std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            out.push((file, text));
        }
    }
    Ok(out)
}

/// Registry dev-dependencies in the closure that [`ASSUMED_REGISTRY_DEV_DEPENDENCIES`]
/// does not name.
fn unnamed_registry_dev_dependencies(closure: &DependencyClosure) -> Vec<String> {
    closure
        .registry
        .iter()
        .filter(|(_, package)| !ASSUMED_REGISTRY_DEV_DEPENDENCIES.contains(&package.as_str()))
        .map(|(name, package)| format!("{name} (= {package})"))
        .collect()
}

/// Every refusal arm of the walk, on fabricated trees -- each must fire, and
/// say why. A tree with nothing to refuse must pass, and say what it read.
#[test]
fn the_dependency_walk_refuses_what_it_cannot_check() {
    const CRATE: &str = "[package]\nname = \"karpal-optics\"\n\n[dependencies]\nkarpal-core = { \
                        path = \"../karpal-core\" }\n\n[dev-dependencies]\nproptest.workspace = \
                        true\n";
    const DEP: &str = "[package]\nname = \"karpal-core\"\n";

    /// A tree with the crate, one dependency `karpal-core`, and whatever the
    /// two closures write into their manifests.
    fn tree(
        roots: &mut Vec<std::path::PathBuf>,
        tag: &str,
        crate_manifest: &str,
        dep_manifest: &str,
        dep_source: &str,
    ) -> std::path::PathBuf {
        let root = scratch_dir(tag);
        write_under(&root, &crate_file("Cargo.toml"), crate_manifest);
        write_under(&root, "karpal-core/Cargo.toml", dep_manifest);
        write_under(&root, "karpal-core/src/lib.rs", dep_source);
        roots.push(root.clone());
        root
    }
    let mut roots = Vec::new();

    // Nothing to refuse: one workspace crate, one registry dev-dependency.
    let root = tree(
        &mut roots,
        "dep-closure-clean",
        CRATE,
        DEP,
        "pub fn f() {}\n",
    );
    let closure = dependency_closure(&root.join(CRATE_DIR), &root).expect("a clean closure");
    assert_eq!(crate_names(&closure), vec!["karpal-core"]);
    assert_eq!(
        closure.registry,
        vec![("proptest".to_string(), "proptest".to_string())]
    );
    assert!(unnamed_registry_dev_dependencies(&closure).is_empty());
    assert!(
        read_closure_sources(&closure, &root.join(CRATE_DIR))
            .unwrap()
            .iter()
            .all(|(_, text)| !text.contains("karpal_optics"))
    );

    // A proc-macro crate in the closure -- by any spelling cargo accepts for
    // the `[lib]` key. (Round 7, R7-4: a reader that knew two spellings
    // walked past the third and the fourth.) A dotted key is the `[lib]`
    // table only when it stands before any table header: after one it
    // belongs to that table, and `[package.lib]` is not `[lib]`.
    let after_package = |lines: &str| format!("{DEP}\n{lines}");
    for (tag, manifest) in [
        ("plain", after_package("[lib]\nproc-macro = true\n")),
        ("underscore", after_package("[lib]\nproc_macro = true\n")),
        (
            "single-quoted-key",
            after_package("[lib]\n'proc-macro' = true\n"),
        ),
        (
            "double-quoted-key",
            after_package("[lib]\n\"proc-macro\" = true\n"),
        ),
        (
            "quoted-table",
            after_package("['lib']\nproc-macro = true\n"),
        ),
        ("dotted-at-root", format!("lib.proc-macro = true\n{DEP}")),
        (
            "by-crate-type",
            after_package("[lib]\ncrate-type = [\"proc-macro\"]\n"),
        ),
        (
            "by-crate-type-underscore",
            after_package("[lib]\ncrate_type = [\"proc-macro\"]\n"),
        ),
        (
            "by-crate-type-among-others",
            after_package("[lib]\ncrate-type = [\"lib\", \"proc-macro\"]\n"),
        ),
    ] {
        let root = tree(
            &mut roots,
            &format!("dep-closure-proc-macro-{tag}"),
            CRATE,
            &manifest,
            "pub fn f() {}\n",
        );
        match dependency_closure(&root.join(CRATE_DIR), &root) {
            Err(e) => assert!(e.contains("is a proc-macro crate"), "{tag}: {e}"),
            Ok(c) => panic!("{tag}: a proc-macro crate walked past: {c:?}"),
        }
    }
    // And what is not a proc-macro declaration: the boolean `false`, a string
    // (not a boolean), the key under another table, and a dotted key that
    // lands inside `[package]`.
    for (tag, manifest) in [
        ("false", after_package("[lib]\nproc-macro = false\n")),
        ("string", after_package("[lib]\nproc-macro = \"true\"\n")),
        ("other-table", after_package("[bin]\nproc-macro = true\n")),
        (
            "dotted-inside-package",
            after_package("lib.proc-macro = true\n"),
        ),
        (
            "ordinary-crate-types",
            after_package("[lib]\ncrate-type = [\"lib\", \"rlib\"]\n"),
        ),
        (
            "crate-type-not-a-list",
            after_package("[lib]\ncrate-type = \"proc-macro\"\n"),
        ),
    ] {
        let root = tree(
            &mut roots,
            &format!("dep-closure-not-proc-macro-{tag}"),
            CRATE,
            &manifest,
            "pub fn f() {}\n",
        );
        let closure = dependency_closure(&root.join(CRATE_DIR), &root)
            .unwrap_or_else(|e| panic!("{tag}: not a proc-macro declaration: {e}"));
        assert_eq!(crate_names(&closure), vec!["karpal-core"], "{tag}");
    }

    // A normal dependency that is not a workspace crate.
    // (In `[dependencies]`, not at the end of the manifest, which is
    // `[dev-dependencies]`.)
    let root = tree(
        &mut roots,
        "dep-closure-registry-normal",
        &CRATE.replace("[dev-dependencies]", "serde = \"1\"\n\n[dev-dependencies]"),
        DEP,
        "pub fn f() {}\n",
    );
    let err = dependency_closure(&root.join(CRATE_DIR), &root).expect_err("a registry dependency");
    assert!(
        err.contains("which is not a workspace crate") && err.contains("serde"),
        "{err}"
    );

    // A per-dependency table under a target. (Round 6's line reader refused
    // it as a table it did not read; the parser reads it: a registry
    // dependency a doctest could name on that target, and so refused for the
    // real reason.)
    let root = tree(
        &mut roots,
        "dep-closure-target-table",
        CRATE,
        &format!("{DEP}\n[target.'cfg(unix)'.dependencies.foo]\nversion = \"1\"\n"),
        "pub fn f() {}\n",
    );
    let err = dependency_closure(&root.join(CRATE_DIR), &root).expect_err("a registry dependency");
    assert!(
        err.contains("depends on `foo`") && err.contains("which is not a workspace crate"),
        "{err}"
    );

    // A manifest that is not TOML -- a bare word where a value belongs --
    // cannot be read, and the walk stops there.
    let root = tree(
        &mut roots,
        "dep-closure-not-toml",
        &CRATE.replace("[dev-dependencies]", "karpal-core\n\n[dev-dependencies]"),
        DEP,
        "pub fn f() {}\n",
    );
    let err = dependency_closure(&root.join(CRATE_DIR), &root).expect_err("not TOML");
    assert!(err.contains("cannot be parsed as TOML"), "{err}");

    // Round 7, R7-3: spellings a line reader took for an empty header, or
    // did not know, and on which it reported "0 workspace crates" -- each
    // is the same dependency to the parser.
    let just_proptest = vec![("proptest".to_string(), "proptest".to_string())];
    for (tag, lines, registry) in [
        (
            "dep-closure-quoted-header",
            "[\"dependencies\"]\nkarpal-core = { path = \"../karpal-core\" }\n",
            just_proptest.clone(),
        ),
        (
            "dep-closure-quoted-key",
            "[dependencies]\nkarpal-core = { 'path' = \"../karpal-core\" }\n",
            just_proptest.clone(),
        ),
        (
            "dep-closure-tight",
            "[dependencies]\nkarpal-core={path=\"../karpal-core\"}\n",
            just_proptest.clone(),
        ),
        (
            "dep-closure-inline-across-lines",
            "[dependencies]\nkarpal-core = { path = \"../karpal-core\",\n    version = \"0.9.1\" }\n",
            just_proptest.clone(),
        ),
        (
            "dep-closure-dev-table",
            "[dependencies]\nkarpal-core = { path = \"../karpal-core\" }\n\n[dev-dependencies.renamed]\npackage = \"pulldown-cmark\"\nversion = \"0.10\"\n",
            vec![
                ("proptest".to_string(), "proptest".to_string()),
                ("renamed".to_string(), "pulldown-cmark".to_string()),
            ],
        ),
    ] {
        let root = tree(
            &mut roots,
            tag,
            &format!(
                "[package]\nname = \"karpal-optics\"\n\n{lines}\n[dev-dependencies]\nproptest.workspace = true\n"
            ),
            DEP,
            "pub fn f() {}\n",
        );
        let closure = dependency_closure(&root.join(CRATE_DIR), &root)
            .unwrap_or_else(|e| panic!("{tag}: the parser reads this spelling: {e}"));
        assert_eq!(
            crate_names(&closure),
            vec!["karpal-core"],
            "{tag}: {closure:?}"
        );
        assert_eq!(closure.registry, registry, "{tag}");
    }

    // A build dependency is not a doctest's: a workspace crate reached only
    // that way, whose source names this crate, is neither in the closure nor
    // an error. (Round 7, mutant N7 survived: nothing said so.)
    let root = tree(
        &mut roots,
        "dep-closure-build-only",
        "[package]\nname = \"karpal-optics\"\n\n[build-dependencies]\nkarpal-core = { path = \"../karpal-core\" }\n\n[dev-dependencies]\nproptest.workspace = true\n",
        DEP,
        "// karpal_optics\n",
    );
    let closure =
        dependency_closure(&root.join(CRATE_DIR), &root).expect("a build dependency is invisible");
    assert!(crate_names(&closure).is_empty(), "{closure:?}");

    // The crate under test named as its own dependency -- refused by the
    // whole check, and never walked as a source.
    let root = tree(
        &mut roots,
        "dep-closure-self-dep",
        &CRATE.replace(
            "[dependencies]\n",
            "[dependencies]\nself = { package = \"karpal-optics\", path = \".\" }\n",
        ),
        DEP,
        "pub fn f() {}\n",
    );
    let err = check_dependency_sources(&root.join(CRATE_DIR), &root)
        .expect_err("the crate among its own dependencies");
    assert!(err.contains("among its own dependencies"), "{err}");

    // A path dependency where `<root>/<name>` is not: the directory the
    // manifest points at is the one walked, and so are that crate's own paths.
    let root = scratch_dir("dep-closure-path-elsewhere");
    write_under(
        &root,
        &crate_file("Cargo.toml"),
        "[package]\nname = \"karpal-optics\"\n\n[dependencies]\ncore = { package =          \"karpal-core\", path = \"vendor/core\" }\n",
    );
    write_under(
        &root,
        &crate_file("vendor/core/Cargo.toml"),
        "[package]\nname = \"karpal-core\"\n[dependencies]\ninner = { path = \"../../inner\" }\n",
    );
    write_under(
        &root,
        &crate_file("vendor/core/src/lib.rs"),
        "pub fn f() {}\n",
    );
    write_under(
        &root,
        &crate_file("inner/Cargo.toml"),
        "[package]\nname = \"inner\"\n",
    );
    write_under(&root, &crate_file("inner/src/lib.rs"), "pub fn g() {}\n");
    roots.push(root.clone());
    let closure =
        dependency_closure(&root.join(CRATE_DIR), &root).expect("paths are followed as given");
    let mut names = crate_names(&closure);
    names.sort();
    // By directory name, as the report says -- `vendor/core`, not the package.
    assert_eq!(names, vec!["core", "inner"], "{closure:?}");

    // A table whose name says "dependencies" and is not one of the three
    // cargo reads: refused, never skipped.
    let root = tree(
        &mut roots,
        "dep-closure-unknown-table",
        "[package]\nname = \"karpal-optics\"\n\n[dependencies]\nkarpal-core = { path = \
         \"../karpal-core\" }\n\n[target.'cfg(x)'.dev_dependencies]\nfoo = { path = \"../foo\" }\n",
        DEP,
        "pub fn f() {}\n",
    );
    let err = dependency_closure(&root.join(CRATE_DIR), &root)
        .expect_err("a table this reader does not know");
    assert!(
        err.contains("a dependency table this reader does not know")
            && err.contains("dev_dependencies]"),
        "{err}"
    );

    // A dependency under a target is a dependency.
    let root = tree(
        &mut roots,
        "dep-closure-target-dependency",
        "[package]\nname = \"karpal-optics\"\n\n[target.'cfg(unix)'.dependencies]\nkarpal-core = { \
         path = \"../karpal-core\" }\n",
        DEP,
        "pub fn f() {}\n",
    );
    let closure = dependency_closure(&root.join(CRATE_DIR), &root)
        .expect("a dependency under a target is read");
    assert_eq!(crate_names(&closure), vec!["karpal-core"]);

    // The crate under test is never read as a dependency's source, even when
    // a closure names it. (Round 7, mutant N9 survived: no closure did.)
    let root = tree(
        &mut roots,
        "dep-closure-self",
        CRATE,
        DEP,
        "pub fn f() {}\n",
    );
    let crate_dir = root.join(CRATE_DIR);
    let mut closure = dependency_closure(&crate_dir, &root).expect("a clean closure");
    closure
        .workspace
        .insert(crate_dir.canonicalize().expect("the crate's directory"));
    let sources = read_closure_sources(&closure, &crate_dir).expect("sources");
    assert!(
        sources
            .iter()
            .all(|(file, _)| !file.starts_with(&crate_dir)),
        "{sources:?}"
    );
    assert_eq!(sources.len(), 1, "only the dependency's source is read");

    // A dependency's source that names this crate -- refused by the whole
    // check, the one the real tree goes through. (Round 7, R7-7: this case
    // counted with a filter of its own; the production filter could be
    // disabled and nothing noticed.)
    let root = tree(
        &mut roots,
        "dep-closure-mentions",
        CRATE,
        DEP,
        "// see karpal_optics\npub fn f() {}\n",
    );
    let err = check_dependency_sources(&root.join(CRATE_DIR), &root)
        .expect_err("a source names this crate");
    assert!(
        err.contains("cannot be read as what it says")
            && err.contains("karpal-core/src/lib.rs (names this crate)"),
        "{err}"
    );

    // A dependency's macro that assembles the name. Nothing in the source
    // says `karpal_optics`, and a doctest writing `karpal_core::reach!()`
    // would name this crate. (Round 7, R7-6.) Refused on the token sequences,
    // wherever they stand -- a comment included: tokens, not phrases.
    for (tag, source) in [
        (
            "dep-closure-concat",
            "/// Pastes a name.\n#[macro_export]\nmacro_rules! reach { () => { ${concat(karpal_, \
             optics)} } }\npub fn f() {}\n",
        ),
        (
            "dep-closure-dollar-dollar",
            "macro_rules! reach { ($name:ident) => { $$name } }\npub fn f() {}\n",
        ),
        (
            "dep-closure-expand-in-comment",
            "// prose that says ${…} pastes\npub fn f() {}\n",
        ),
    ] {
        let root = tree(&mut roots, tag, CRATE, DEP, source);
        let closure =
            dependency_closure(&root.join(CRATE_DIR), &root).expect("the walk itself is closed");
        assert!(
            read_closure_sources(&closure, &root.join(CRATE_DIR))
                .expect("sources")
                .iter()
                .all(|(_, text)| !text.contains("karpal_optics")),
            "{tag}: the name is not in the source; that is the point"
        );
        let err = check_dependency_sources(&root.join(CRATE_DIR), &root)
            .expect_err("a source can assemble the name");
        assert!(
            err.contains("karpal-core/src/lib.rs (can assemble its name)"),
            "{tag}: {err}"
        );
    }
    // And a clean tree passes the whole check.
    let root = tree(
        &mut roots,
        "dep-closure-clean-report",
        CRATE,
        DEP,
        "pub fn f() {}\n",
    );
    let report = check_dependency_sources(&root.join(CRATE_DIR), &root).expect("nothing to refuse");
    assert_eq!(report.workspace, vec!["karpal-core"]);
    assert_eq!(report.files, 1);
    assert_eq!(
        report.registry,
        vec![("proptest".to_string(), "proptest".to_string())]
    );

    // A registry dev-dependency under another name, on an assumed package:
    // the assumption is about the package, not the alias. (Round 7's own
    // mutant: matching by alias survived -- nothing drove a renamed assumed
    // package through the whole check.)
    let root = tree(
        &mut roots,
        "dep-closure-renamed-assumed",
        "[package]\nname = \"karpal-optics\"\n\n[dependencies]\nkarpal-core = { path = \
         \"../karpal-core\" }\n\n[dev-dependencies.renamed]\npackage = \"pulldown-cmark\"\nversion \
         = \"0.10\"\n",
        DEP,
        "pub fn f() {}\n",
    );
    let report = check_dependency_sources(&root.join(CRATE_DIR), &root)
        .expect("an assumed package under another name is assumed all the same");
    assert_eq!(
        report.registry,
        vec![("renamed".to_string(), "pulldown-cmark".to_string())]
    );

    // A dependency's source is not only what is under `src/`: a file can be
    // pulled in, and the library can be somewhere else. (Round 7, own
    // finding, before round 8: `include!("../secret.rs")` carried a macro
    // naming this crate into a dependency from a file the walk never opened,
    // the guard reported "none naming this crate", and a doctest calling that
    // macro compiled.) Each is refused by name, through the whole check.
    for (tag, source, offence) in [
        (
            "dep-source-include",
            "include!(\"../secret.rs\");\npub fn f() {}\n",
            "includes another file",
        ),
        (
            "dep-source-path-attribute",
            "#[path = \"../../elsewhere.rs\"]\nmod x;\npub fn f() {}\n",
            "declares a module path",
        ),
    ] {
        let root = tree(&mut roots, tag, CRATE, DEP, source);
        let err = check_dependency_sources(&root.join(CRATE_DIR), &root)
            .expect_err("a source that says what another file says");
        assert!(
            err.contains(&format!("karpal-core/src/lib.rs ({offence})")),
            "{tag}: {err}"
        );
    }
    // And what is not: `include_str!` makes a string; prose that says
    // "include" puts no `!` after it; a variable called `path`; an attribute
    // that merely begins with `path`; a module by name, with no path
    // attribute.
    let root = tree(
        &mut roots,
        "dep-source-ordinary",
        CRATE,
        DEP,
        "/// Instances include identity.\nconst X: &str = include_str!(\"x.md\");\nfn f(path: i32) { let \
         path = path; }\n#[pathological]\nstruct T;\n#[cfg(test)]\nmod tests;\n",
    );
    let report =
        check_dependency_sources(&root.join(CRATE_DIR), &root).expect("ordinary source text");
    assert_eq!(report.files, 1, "the dependency's `src/lib.rs`");

    // The library where its manifest says: read there, and nowhere above the
    // crate's own directory.
    let mut custom = |tag: &str, lib: &str, files: &[(&str, &str)]| {
        let root = scratch_dir(tag);
        write_under(&root, &crate_file("Cargo.toml"), CRATE);
        write_under(&root, "karpal-core/Cargo.toml", &format!("{DEP}\n{lib}"));
        for (rel, text) in files {
            write_under(&root, &format!("karpal-core/{rel}"), text);
        }
        roots.push(root.clone());
        root
    };
    // At the crate's root: every `.rs` file there is read.
    let root = custom(
        "dep-source-lib-at-root",
        "[lib]\npath = \"lib.rs\"\n",
        &[
            ("lib.rs", "pub fn f() {}\n"),
            ("support.rs", "pub fn g() {}\n"),
        ],
    );
    let report = check_dependency_sources(&root.join(CRATE_DIR), &root)
        .expect("a library at the crate's root is read where it is");
    assert_eq!(report.workspace, vec!["karpal-core"]);
    assert_eq!(report.files, 2, "lib.rs and support.rs");
    let root = custom(
        "dep-source-lib-at-root-naming",
        "[lib]\npath = \"lib.rs\"\n",
        &[
            ("lib.rs", "pub fn f() {}\n"),
            ("support.rs", "// karpal_optics\n"),
        ],
    );
    let err = check_dependency_sources(&root.join(CRATE_DIR), &root)
        .expect_err("a file beside the library names this crate");
    assert!(
        err.contains("karpal-core/support.rs (names this crate)"),
        "{err}"
    );
    // In a directory of its own, neither the crate's root nor `src/`.
    let root = custom(
        "dep-source-lib-in-subdir",
        "[lib]\npath = \"lib/core.rs\"\n",
        &[
            ("lib/core.rs", "pub fn f() {}\n"),
            ("lib/extra.rs", "// karpal_optics\n"),
        ],
    );
    let err = check_dependency_sources(&root.join(CRATE_DIR), &root)
        .expect_err("a file beside a library in its own directory names this crate");
    assert!(
        err.contains("karpal-core/lib/extra.rs (names this crate)"),
        "{err}"
    );

    // Above the crate: refused -- with the library really there, beside the
    // crate, so that it is the location and not a missing directory that
    // refuses it. Not a string: refused. Not there: refused.
    let outside = custom(
        "dep-source-lib-outside",
        "[lib]\npath = \"../shared/lib.rs\"\n",
        &[("src/lib.rs", "pub fn f() {}\n")],
    );
    write_under(&outside, "shared/lib.rs", "pub fn f() {}\n");
    let err = dependency_closure(&outside.join(CRATE_DIR), &outside)
        .expect_err("a library above the crate's directory");
    assert!(err.contains("outside the crate's own directory"), "{err}");
    for (tag, lib, expected) in [
        (
            "dep-source-lib-not-a-string",
            "[lib]\npath = 1\n",
            "names its path as",
        ),
        (
            "dep-source-lib-nowhere",
            "[lib]\npath = \"nowhere/lib.rs\"\n",
            "cannot be located",
        ),
    ] {
        let root = custom(tag, lib, &[("src/lib.rs", "pub fn f() {}\n")]);
        let err = dependency_closure(&root.join(CRATE_DIR), &root)
            .expect_err("a library this walk cannot read");
        assert!(err.contains(expected), "{tag}: {err}");
    }
    // A dependency with no source files where its manifest says they are: the
    // walk is closed, and the read refuses -- nothing was checked.
    let empty = custom("dep-source-no-sources", "", &[("README.md", "no code\n")]);
    let err =
        check_dependency_sources(&empty.join(CRATE_DIR), &empty).expect_err("no sources to check");
    assert!(err.contains("no sources under"), "{err}");

    // A dependency's own dev-dependency, a registry crate: not visible to
    // this crate's doctests, so neither followed nor listed.
    let root = tree(
        &mut roots,
        "dep-closure-dep-dev-dep",
        CRATE,
        &format!("{DEP}\n[dev-dependencies]\nrand = \"0.8\"\n"),
        "pub fn f() {}\n",
    );
    let closure =
        dependency_closure(&root.join(CRATE_DIR), &root).expect("dev of a dep is invisible");
    assert_eq!(closure.registry.len(), 1);
    assert_eq!(closure.registry[0].0, "proptest");

    // A registry dev-dependency the assumption does not name.
    let root = tree(
        &mut roots,
        "dep-closure-unnamed-dev-dep",
        &format!("{CRATE}rstest = \"0.1\"\n"),
        DEP,
        "pub fn f() {}\n",
    );
    let err = check_dependency_sources(&root.join(CRATE_DIR), &root)
        .expect_err("an unnamed registry dev-dependency");
    assert!(
        err.contains("registry dev-dependencies the boundary does not name: rstest (= rstest)"),
        "{err}"
    );

    // A dependency whose package name is empty. (Round 7's own finding: the
    // empty name joined to the root *was* the root, and the walk then read
    // the workspace manifest as a crate's.)
    let root = tree(
        &mut roots,
        "dep-closure-empty-package",
        &CRATE.replace(
            "[dev-dependencies]",
            "renamed = { package = \"\" }\n\n[dev-dependencies]",
        ),
        DEP,
        "pub fn f() {}\n",
    );
    let err = dependency_closure(&root.join(CRATE_DIR), &root).expect_err("an empty package name");
    assert!(err.contains("`renamed` names an empty package"), "{err}");

    // A single-quoted path. Round 6's line reader refused it as unreadable;
    // to the parser it is the same string as a double-quoted one, and the
    // workspace crate it names is in the closure.
    let root = tree(
        &mut roots,
        "dep-closure-single-quoted-path",
        "[package]\nname = \"karpal-optics\"\n\n[dependencies]\nkarpal-core = { path = '../karpal-core' }\n",
        DEP,
        "pub fn f() {}\n",
    );
    let closure =
        dependency_closure(&root.join(CRATE_DIR), &root).expect("a single-quoted path is a path");
    assert_eq!(crate_names(&closure), vec!["karpal-core"]);

    // A workspace crate that is itself a workspace root: `[workspace.dependencies]`
    // is its inheritance table, not what it depends on.
    let root = tree(
        &mut roots,
        "dep-closure-workspace-table",
        CRATE,
        &format!("{DEP}\n[workspace.dependencies]\nproptest = \"1\"\n"),
        "pub fn f() {}\n",
    );
    let closure = dependency_closure(&root.join(CRATE_DIR), &root)
        .expect("an inheritance table is not a dependency");
    assert_eq!(crate_names(&closure), vec!["karpal-core"], "{closure:?}");
    assert_eq!(
        closure.registry,
        vec![("proptest".to_string(), "proptest".to_string())]
    );

    // A dependency named by a quoted table header, under a name that is not
    // its directory: the body's `path =` says where it is.
    let root = tree(
        &mut roots,
        "dep-closure-quoted-table",
        "[package]\nname = \"karpal-optics\"\n\n[dependencies.\"core-alias\"]\npath = \"../karpal-core\"\n\n[dev-dependencies]\nproptest.workspace = true\n",
        DEP,
        "pub fn f() {}\n",
    );
    let closure = dependency_closure(&root.join(CRATE_DIR), &root).expect("a quoted table header");
    assert_eq!(crate_names(&closure), vec!["karpal-core"], "{closure:?}");

    // The same by `package =` in the table's body, and inline with another
    // name in front of the path.
    for (tag, lines) in [
        (
            "dep-closure-table-package",
            "[dependencies.core-alias]\npackage = \"karpal-core\"\n\n[dev-dependencies]\nproptest.workspace = true\n",
        ),
        (
            "dep-closure-inline-alias",
            "[dependencies]\ncore-alias = { package = \"karpal-core\", path = \"../karpal-core\" }\n\n[dev-dependencies]\nproptest.workspace = true\n",
        ),
        // A dependency table that ends the manifest has no next header to
        // close it.
        (
            "dep-closure-table-package-last",
            "[dev-dependencies]\nproptest.workspace = true\n\n[dependencies.core-alias]\npackage = \"karpal-core\"\n",
        ),
    ] {
        let root = tree(
            &mut roots,
            tag,
            &format!("[package]\nname = \"karpal-optics\"\n\n{lines}\n"),
            DEP,
            "pub fn f() {}\n",
        );
        let closure =
            dependency_closure(&root.join(CRATE_DIR), &root).expect("an aliased dependency");
        assert_eq!(crate_names(&closure), vec!["karpal-core"], "{closure:?}");
        assert_eq!(
            closure.registry,
            vec![("proptest".to_string(), "proptest".to_string())]
        );
    }

    // A comment is not a key. `path =` inside one is not read -- neither a
    // value-less one after a real path, nor a quoted one on a dependency
    // that has none; a commented-out dependency line is not a dependency; a
    // `package =` in a comment does not rename.
    for (tag, from, to) in [
        (
            "dep-closure-comment-valueless",
            "karpal-core = { path = \"../karpal-core\" }",
            "karpal-core = { path = \"../karpal-core\" } # path = elsewhere, unquoted",
        ),
        (
            "dep-closure-comment-quoted",
            "karpal-core = { path = \"../karpal-core\" }",
            "karpal-core.workspace = true # path = \"../elsewhere\"",
        ),
        (
            "dep-closure-commented-dependency",
            "karpal-core = { path = \"../karpal-core\" }",
            "karpal-core = { path = \"../karpal-core\" }\n# serde = \"1\"",
        ),
        (
            "dep-closure-commented-package",
            "proptest.workspace = true",
            "proptest.workspace = true # package = \"serde\"",
        ),
    ] {
        let root = tree(
            &mut roots,
            tag,
            &CRATE.replace(from, to),
            DEP,
            "pub fn f() {}\n",
        );
        let closure =
            dependency_closure(&root.join(CRATE_DIR), &root).expect("a comment is not a key");
        assert_eq!(
            crate_names(&closure),
            vec!["karpal-core"],
            "{tag}: {closure:?}"
        );
        assert_eq!(
            closure.registry,
            vec![("proptest".to_string(), "proptest".to_string())],
            "{tag}"
        );
    }

    // A proc-macro crate, in the spellings a fixed-substring reading walks
    // past -- no spaces, an underscore, a quoted key -- and the mirror: the
    // same words outside `[lib]` do not make a proc-macro crate.
    for (tag, extra, refused) in [
        (
            "dep-closure-proc-macro-tight",
            "[lib]\nproc_macro=true\n",
            true,
        ),
        (
            "dep-closure-proc-macro-quoted",
            "[lib]\n\"proc-macro\" = true\n",
            true,
        ),
        (
            "dep-closure-proc-macro-spaced",
            "[lib]\nproc-macro   =   true\n",
            true,
        ),
        (
            "dep-closure-proc-macro-false",
            "[lib]\nproc-macro = false\n",
            false,
        ),
        (
            "dep-closure-proc-macro-outside-lib",
            "[package.metadata]\nproc-macro = \"true\"\n",
            false,
        ),
        // Under `[lib]`, the string `"true"` is not the boolean.
        (
            "dep-closure-proc-macro-string",
            "[lib]\nproc-macro = \"true\"\n",
            false,
        ),
        // The boolean outside `[lib]` does not make a proc-macro crate.
        (
            "dep-closure-proc-macro-boolean-outside-lib",
            "[package.metadata]\nproc-macro = true\n",
            false,
        ),
    ] {
        let root = tree(
            &mut roots,
            tag,
            CRATE,
            &format!("{DEP}\n{extra}"),
            "pub fn f() {}\n",
        );
        let outcome = dependency_closure(&root.join(CRATE_DIR), &root);
        if refused {
            let err = outcome.expect_err("a proc-macro crate, however spelled");
            assert!(err.contains("is a proc-macro crate"), "{tag}: {err}");
        } else {
            let closure = outcome.unwrap_or_else(|e| panic!("{tag}: not a proc-macro crate: {e}"));
            assert_eq!(crate_names(&closure), vec!["karpal-core"], "{tag}");
        }
    }

    // A genuine package may carry a key called `workspace` under a
    // `metadata` table: `cargo package` writes it out untouched.
    let root = scratch_dir("package-with-metadata-workspace");
    package_crate(&root, "karpal-optics");
    write_under(
        &root,
        &crate_file("Cargo.toml"),
        &format!("{PACKAGED_MANIFEST}\n[package.metadata.karpal]\nworkspace = \"a note\"\n"),
    );
    write_under(&root, &crate_file("README.md"), "No examples.\n");
    write_under(&root, &crate_file("book-examples.md"), "No examples.\n");
    let paths = paths_under(&root);
    assert!(paths.is_package, "a metadata key is not an inheritance");
    let outcome = check(&paths).expect("a package with a metadata key is a package");
    assert_eq!(outcome.notice, Some(NO_BOOKS_SKIP));
    assert_eq!(outcome.pages.len(), 1, "only the crate README is compared");
    for root in roots {
        let _ = std::fs::remove_dir_all(root);
    }
}
/// (x) The umbrella form is recognised, and refused with its reason: this
/// crate's doctests have no `karpal-std` dependency and could not compile it.
/// The path `karpal_std::karpal_optics` is not the crate's name and does not
/// make a fence an optics example by itself.
#[test]
fn an_umbrella_form_optics_example_is_refused_with_the_reason() {
    const UMBRELLA: &str = "use karpal_std::prelude::*;\nlet t = Traversal::<u8, u8, u8, u8>::new(|v: &u8| vec![*v], |v, k: &dyn Fn(u8) -> u8| k(v));\n";
    const MODULES: &str = "use karpal_std::karpal_core;\nuse karpal_std::karpal_optics;\nuse karpal_std::karpal_profunctor;\n";

    assert!(reaches_optics_through_std(UMBRELLA) && !names_the_crate_directly(UMBRELLA));
    // Naming the crate directly outranks the umbrella, as the rule has always read.
    assert!(names_the_crate_directly("use karpal_optics::Traversal;"));
    assert!(!reaches_optics_through_std("use karpal_optics::Traversal;"));
    // The umbrella crate's own module listing is not an optics example.
    assert!(
        !names_the_crate_directly(MODULES),
        "`karpal_std::karpal_optics` is the umbrella's path"
    );
    assert!(!is_optics_example(MODULES));

    let root = in_step_tree("umbrella-form");
    write_under(
        &root,
        "book/src/examples/umbrella.md",
        &format!("```rust\n{UMBRELLA}```\n"),
    );
    let paths = paths_under(&root);
    assert!(
        paths.books.iter().any(|p| p.ends_with("umbrella.md")),
        "{:?}",
        paths.books
    );
    let err = check(&paths).expect_err("the umbrella form cannot be compiled by this crate");
    assert!(err.contains("examples/umbrella.md line 1"), "{err}");
    assert!(err.contains("only through `karpal_std`"), "{err}");
    assert!(err.contains("no `karpal-std` dependency"), "{err}");

    let _ = std::fs::remove_dir_all(&root);
}

/// The text `book-examples.md` should have: the hand-written header it already
/// carries, then one fenced block per distinct runnable example -- README
/// first, then the pages in guard order.
fn render_copy(paths: &GuardPaths, current: &str) -> Result<String, String> {
    let (header, _) = current.split_once("<!-- example 1:").ok_or_else(|| {
        "book-examples.md has lost its `<!-- example 1:` marker. The header is \
         hand-written and this function preserves it; restore the marker"
            .to_string()
    })?;
    if header.trim().is_empty() {
        return Err(
            "book-examples.md has no header above its `<!-- example 1:` marker. The header \
             says what the file is and why it must not be edited by hand; restore it -- \
             this tool preserves a header, it does not invent one"
                .to_string(),
        );
    }
    let mut pages: Vec<(String, String)> = Vec::new();
    let readme = read_book(&paths.readme)
        .map_err(|e| format!("cannot read {}: {e}", paths.readme.display()))?
        .ok_or_else(|| format!("{} is missing", paths.readme.display()))?;
    pages.push((paths.label(&paths.readme), readme));
    for path in &paths.books {
        match read_book(path) {
            Ok(Some(md)) => pages.push((paths.label(path), md)),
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
        !paths.is_package,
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
            paths.copy.display(),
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
    let mut all: Vec<std::path::PathBuf> = vec![paths.readme.clone()];
    all.extend(paths.books.iter().cloned());

    let mut compared = 0usize;
    for path in &all {
        let md = match read_book(path) {
            Ok(Some(md)) => md,
            Ok(None) => {
                assert!(
                    paths.is_package,
                    "{} is absent and this is not a packaged crate: a checkout must carry \
                     every page the guard compares",
                    path.display(),
                );
                continue;
            }
            Err(e) => panic!(
                "cannot read {}: {e} -- an unreadable page is a failure",
                path.display()
            ),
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
                    book_label(path.as_path()),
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

/// (p) Every path above the crate directory comes from [`GuardPaths`]. In a
/// package its root *is* the crate, so nothing the guard holds a path to is
/// beside it; the one place the crate directory is located is
/// `GuardPaths::repository`. The guard's own source is read here to keep it
/// so -- the claim is checked on every run, not only by a package unpacked
/// beside a neighbour's file.
///
/// What "goes up" can look like in this file, all of it seen: the crate's
/// location read from the environment; a string holding `..`, in any
/// spelling (`".."`, `"../x"`, `x/../y`); `.parent()`, `.ancestors()`,
/// `.pop()`, `Component::ParentDir`. Each was injected into this file as a
/// stray line, and each failed this test naming its line. (Round 7, own
/// finding: the first scanner looked for `".."` and `/..` only -- it would
/// not have seen `join("../netlify.toml")`, a `.parent()`,
/// `format!("{a}..{b}")` or a `PathBuf::pop`, while its comment claimed every
/// path above the crate.) Allowed, each for its reason: `repository`, which
/// locates the crate; `write_under`, the fixture writer, whose parents are
/// of paths under a root it is given; the dependency-walk fixture, whose
/// manifests name fabricated sibling crates; this file's own
/// `include_str!("../book-examples.md")`, which resolves beside `tests/` --
/// inside the crate; and `.pop()` on what is not a path -- `body`, a
/// `String`, in the fence extractor; `to_visit`, the walk's worklist; `out`,
/// the renderer's line list. A `.pop()` on any other name fails here.
#[test]
fn every_path_above_the_crate_comes_from_guard_paths() {
    /// Does `line` hold `..` inside a string literal?
    fn dots_in_a_string(line: &str) -> bool {
        line.contains('"')
            && line
                .split('"')
                .skip(1)
                .step_by(2)
                .any(|part| part.contains(".."))
    }
    let goes_up = |line: &str| {
        line.contains("CARGO_MANIFEST")
            || dots_in_a_string(line)
            || line.contains(".parent()")
            || line.contains(".ancestors()")
            || line.contains(".pop()")
            || line.contains("ParentDir")
    };
    // The rule itself, on one line per way of going up -- and on lines that
    // do not. (On the real file a token the rule lacks sees nothing, so the
    // file alone cannot tell a whole rule from a hollow one.)
    for up in [
        "x.join(\"../netlify.toml\")",
        "x.join(\"..\")",
        "x.parent()",
        "format!(\"{a}..{b}\")",
        "x.ancestors()",
        "q.pop()",
        "std::path::Component::ParentDir",
        "env::var(\"CARGO_MANIFEST_DIR\")",
    ] {
        assert!(goes_up(up), "not seen as going up: {up}");
    }
    for flat in [
        "let n = 1..2;",
        "let r = a..=b;",
        "x.join(\"src\")",
        "x.canonicalize()",
    ] {
        assert!(!goes_up(flat), "seen as going up: {flat}");
    }
    let source = include_str!("book_examples_sync.rs");
    let lines: Vec<&str> = source.lines().collect();
    // Is line `n` inside the item that opens with `opening`?
    let within = |opening: &str, n: usize| -> bool {
        let Some((start, first)) = lines.iter().enumerate().find(|(_, l)| l.contains(opening))
        else {
            return false;
        };
        let indent = first.len() - first.trim_start().len();
        let closing = format!("{}{}", " ".repeat(indent), "}");
        let end = lines
            .iter()
            .enumerate()
            .skip(start + 1)
            .find(|(_, l)| **l == closing)
            .map_or(lines.len(), |(e, _)| e);
        n >= start && n <= end
    };
    /// `.pop()` on a `String` or a `Vec`, by the receiver's name.
    const NOT_A_PATH_POP: [&str; 3] = ["body.pop()", "to_visit.pop()", "out.pop()"];
    const THIS: &str = "fn every_path_above_the_crate_comes_from_guard_paths() {";
    const INSIDE_THE_CRATE: &str = "include_str!(\"../book-examples.md\")";
    let mut checked = 0;
    for (n, line) in lines.iter().enumerate() {
        if line.trim_start().starts_with("//") || !goes_up(line) {
            continue;
        }
        checked += 1;
        let allowed = within("fn repository() -> Self {", n)
            || within(
                "fn write_under(root: &std::path::Path, rel: &str, contents: &str) {",
                n,
            )
            || within("fn the_dependency_walk_refuses_what_it_cannot_check() {", n)
            || (line.contains(INSIDE_THE_CRATE) && !line.contains("const INSIDE_THE_CRATE"))
            || NOT_A_PATH_POP.iter().any(|pop| line.contains(pop))
            || within(THIS, n);
        assert!(
            allowed,
            "line {} goes up a directory, or locates the crate, outside the allowed places: {}",
            n + 1,
            line.trim()
        );
    }
    assert!(
        checked >= 4,
        "the scanner must see at least `repository`, `write_under`, the fixture and itself: \
         {checked}"
    );
}

/// The repository's `netlify.toml`, where [`GuardPaths`] locates it: `None`
/// in a package, whose root is the crate and which has no deployment file;
/// in a checkout the file must be there and readable, and `Err` says which.
/// (Round 7, R7-2: this read computed `../netlify.toml` for itself, so a
/// package beside anyone's `netlify.toml` read it. It is a function of the
/// paths now, so that a fabricated package can be shown not to.)
fn deployment_file(paths: &GuardPaths) -> Result<Option<String>, String> {
    if paths.is_package {
        return Ok(None);
    }
    let path = paths.root.join("netlify.toml");
    match read_book(&path) {
        Ok(Some(toml)) => Ok(Some(toml)),
        Ok(None) => Err(format!(
            "{} is missing from this checkout: removing it must not silence the deployment \
             check",
            path.display()
        )),
        Err(e) => Err(format!(
            "cannot read {}: {e} -- an unreadable netlify.toml is a failure",
            path.display()
        )),
    }
}

/// (o′) The deployment file, located through [`GuardPaths`] in a checkout:
/// read when present, a named failure when missing or unreadable -- never a
/// skip, and never a package's `None`.
#[test]
fn the_deployment_file_is_located_through_guard_paths() {
    let empty = scratch_dir("deployment-missing");
    std::fs::create_dir_all(&empty).expect("an empty root");
    let err = deployment_file(&GuardPaths::at(&empty)).expect_err("no netlify.toml");
    assert!(err.contains("is missing from this checkout"), "{err}");

    let unreadable = scratch_dir("deployment-unreadable");
    std::fs::create_dir_all(unreadable.join("netlify.toml"))
        .expect("a directory in place of the file");
    let err = deployment_file(&GuardPaths::at(&unreadable)).expect_err("a directory");
    assert!(
        err.contains("an unreadable netlify.toml is a failure"),
        "{err}"
    );

    let present = scratch_dir("deployment-present");
    write_under(&present, "netlify.toml", "[build]\ncommand = \"x\"\n");
    assert_eq!(
        deployment_file(&GuardPaths::at(&present)),
        Ok(Some("[build]\ncommand = \"x\"\n".to_string()))
    );

    let _ = std::fs::remove_dir_all(&empty);
    let _ = std::fs::remove_dir_all(&unreadable);
    let _ = std::fs::remove_dir_all(&present);
}

/// (o) The deployment must not drift from the guard: `netlify.toml`'s pinned
/// mdBook release has to be in [`RENDERERS`]. A deployment change fails here
/// until the guard learns the new renderer's parser.
#[test]
fn deployed_mdbook_version_has_a_known_parser() {
    let paths = GuardPaths::repository();
    let Some(toml) = deployment_file(&paths).unwrap_or_else(|e| panic!("{e}")) else {
        println!(
            "skip: a package has no deployment file -- the deployed mdBook version \
             belongs to the repository it was packaged from"
        );
        return;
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
