// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Guard: the books' runnable optics examples are the ones `cargo test --doc` compiles.
//!
//! An **optics example** is a runnable fence that needs this crate to
//! compile, and the guard has two ways of knowing one. A fence that **names
//! the crate literally** -- `karpal_optics`, or `karpal_std` together with an
//! optic name ([`is_optics_example`]) -- is one by convention. Every other
//! runnable fence is decided by the **compiler** ([`guard::reach`]): it is
//! compiled in this crate's doctest environment -- the arguments cargo
//! gives rustdoc, read from cargo -- with and without this crate's name. One
//! that compiles only with it is an optics example, demanded in the copy,
//! where rustdoc then compiles it for real. One that compiles without it
//! cannot use it; one that compiles neither way is an example of another
//! crate, or not valid here; and one the compiler could not be run on --
//! killed, timed out, an environment that could not be read -- is a failure,
//! never a pass. What the compiler said is printed by every run: today the
//! tree's 554 runnable fences that name no crate divide into 93 that compile
//! without it, none that need it, and 461 that compile neither way, so every
//! one of the 35 examples is one by name. The convention stays because it is
//! cheap and cannot under-collect; the compiler is asked because the
//! convention cannot see past the text.
//!
//! Rounds 4 to 8 answered this question by refusing token sequences -- in the
//! fences, then in dependency manifests, then in dependency sources -- and
//! every round's review produced a construct that reached the crate without
//! them: a metavariable expression with a space between its tokens, a macro
//! that receives its own `include` as an argument, a path attribute behind
//! `cfg_attr`, a dependency resolved through the workspace to a directory of
//! the same name. A rule that reads text cannot see what the compiler sees.
//! Nothing is refused by its text now. One token rule is left, the naming
//! convention, and it can only over-collect: a fence it names is copied, and
//! rustdoc compiles it.
//!
//! The guard **finds the pages by walking `book/src` and `book-ja/src`** --
//! twelve pages carry the tree's examples today: the crate's README, the
//! workspace README, and ten book pages ([`KNOWN_OPTICS_PAGES`]: the optics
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
//!    ones that name the crate ([`is_optics_example`]); each of the others it
//!    hands to the compiler, which says whether it needs the crate anyway
//!    ([`guard::reach`]). A `rust` fence holding only `assert_eq!(1, 1);` is
//!    runnable, compiles without this crate, and is *not* inventoried from a
//!    book. In the **copy**, by contrast, every fence must be an optics
//!    example -- by name, or by the compiler's verdict -- because rustdoc
//!    compiles every fence there; and the copy must carry no indented code
//!    block at all, which rustdoc would also compile and this guard's fence
//!    parser cannot see.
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

mod guard;

use guard::reach::{CRATE, DoctestEnvironment, Reach};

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

/// The distinct runnable **optics** examples of `pages`, deduplicated by body.
///
/// An example is a runnable fence that names the crate ([`is_optics_example`])
/// or that the compiler says needs it (`needs`). The two languages translate
/// their comments, so the same example can appear twice with different bodies;
/// both must be copied.
fn inventory(
    pages: &[(String, String)],
    needs: &dyn Fn(&str, &str) -> bool,
) -> Vec<(String, Fence)> {
    let mut inv: Vec<(String, Fence)> = Vec::new();
    for (label, md) in pages {
        for f in runnable(md) {
            let an_example = is_optics_example(&f.body) || needs(&f.info, &f.body);
            let unseen = !inv.iter().any(|(_, g)| g.body == f.body);
            if an_example && unseen {
                inv.push((label.clone(), f));
            }
        }
    }
    inv
}

/// The runnable fences that name no crate, each once, as the compiler is
/// asked about them: from the pages, and from the copy (a body there may
/// need this crate without naming it, and must then count as an example).
fn unnamed(pages: &[(String, String)], copy: &[Fence]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut take = |info: &str, body: &str| {
        if !is_optics_example(body) && !out.iter().any(|(i, b)| i == info && b == body) {
            out.push((info.to_string(), body.to_string()));
        }
    };
    for (_, md) in pages {
        for f in runnable(md) {
            take(&f.info, &f.body);
        }
    }
    for f in copy {
        take(&f.info, &f.body);
    }
    out
}

/// The compiler's answers about the fences that name no crate, each beside
/// its question: asked once per run, by [`Verdicts::ask`], and read by
/// [`Verdicts::needs`]. No caller supplies a default answer.
struct Verdicts {
    /// The fences asked about ([`unnamed`]), each once.
    fences: Vec<(String, String)>,
    /// One answer per fence, in that order: `Some(true)` compiles only with
    /// this crate, `Some(false)` compiles without it, `None` compiles neither way.
    answers: Vec<Option<bool>>,
}

impl Verdicts {
    /// Ask `reach` about every fence of `pages` and `copy` that names no crate.
    fn ask(reach: &dyn Reach, pages: &[(String, String)], copy: &[Fence]) -> Result<Self, String> {
        let fences = unnamed(pages, copy);
        let answers = reach.verdicts(&fences).map_err(|e| {
            format!("the compiler could not say whether a fence needs this crate:\n{e}")
        })?;
        Ok(Self { fences, answers })
    }

    /// Does the fence need this crate to compile, by what the compiler said?
    fn needs(&self, info: &str, body: &str) -> bool {
        self.fences
            .iter()
            .position(|(i, b)| i == info && b == body)
            .is_some_and(|at| self.answers[at] == Some(true))
    }

    /// The counts, for the record.
    fn tally(&self) -> ReachCounts {
        ReachCounts {
            judged: self.answers.len(),
            without: self.answers.iter().filter(|a| **a == Some(false)).count(),
            needs: self.answers.iter().filter(|a| **a == Some(true)).count(),
            nowhere: self.answers.iter().filter(|a| a.is_none()).count(),
        }
    }
}

/// What the compiler said of the fences that name no crate ([`unnamed`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct ReachCounts {
    /// Distinct fences judged.
    judged: usize,
    /// Of those, the ones that compile without this crate.
    without: usize,
    /// The ones that compile only with it.
    needs: usize,
    /// The ones that compile neither way.
    nowhere: usize,
}

/// Runnable book fences that never made it into the copy, one message each.
///
/// **All** misses are collected, so one run names every one of them instead of
/// fix-one-see-the-next. A fence is missed when it names the crate, or when
/// the compiler says it needs the crate to compile (`needs`), and the copy
/// does not carry it.
fn uncopied(
    pages: &[(String, String)],
    copy: &[Fence],
    needs: &dyn Fn(&str, &str) -> bool,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (label, md) in pages {
        for f in runnable(md) {
            let by_name = is_optics_example(&f.body);
            let by_compile = !by_name && needs(&f.info, &f.body);
            if (by_name || by_compile) && !copy.iter().any(|c| c.body == f.body) {
                let why = if by_name {
                    "is runnable (it carries no `ignore` attribute) but is not copied"
                } else {
                    "compiles only when `karpal_optics` is nameable -- the compiler says it \
                     needs this crate -- but is not copied"
                };
                out.push(format!(
                    "{}. {label} {} {why} into karpal-optics/book-examples.md -- copy it over \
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
/// `ignore` that was added in the book after the copy was made. A fence the
/// compiler says needs the crate (`needs`) is an example whatever it names.
fn stale(
    inv: &[(String, Fence)],
    copy: &[Fence],
    needs: &dyn Fn(&str, &str) -> bool,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for f in copy {
        if !inv.iter().any(|(_, g)| g.body == f.body) && !needs(&f.info, &f.body) {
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
/// every fence that could compile: a fence that reaches the crate without
/// naming it is an optics example too, and [`guard::reach`] finds it by
/// compiling it.
/// A fragment that merely sketches `pub struct Lens<…> { … }`, an ASCII
/// diagram mis-fenced as `rust`, or a `karpal_core` example with "fold" in a
/// comment is not an example, and is left to its own page.
fn is_optics_example(body: &str) -> bool {
    names_the_crate_directly(body) || reaches_optics_through_std(body)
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
            // Kept when it carries any runnable fence: whether a fence needs
            // this crate is the compiler's verdict, taken in `check`, and a
            // fence that names no crate may need it all the same.
            if !runnable(&md).is_empty() {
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
/// A discovered page is kept when it carries a runnable fence, whatever it
/// names: one that names no crate may still need this one, and only the
/// compiler can say so ([`guard::reach`]). (Rounds 4 to 8 kept a page when it
/// named the crate or carried a refused token; round 8's review carried the
/// crate in through a dependency macro that did neither.)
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
    /// Page label, fenced blocks, optics examples on it -- in check order.
    pages: Vec<(String, usize, usize)>,
    /// Pages that carry at least one optics example.
    example_pages: usize,
    /// Distinct runnable examples across the checked pages.
    inventory: usize,
    /// Fences in the copy `cargo test --doc` compiles.
    copy_fences: usize,
    /// What the compiler said of the fences that name no crate.
    reach: ReachCounts,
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
    check_with(paths, real_reach())
}

/// The compiler-backed rule for this crate ([`guard::reach`]), learned once
/// per process. Every caller of [`check`] gets it -- a fixture's fences are
/// compiled exactly as the tree's are; nothing answers for the compiler.
fn real_reach() -> &'static DoctestEnvironment {
    DoctestEnvironment::of_this_crate(GuardPaths::repository().crate_dir)
        .unwrap_or_else(|e| panic!("the guard could not learn its compiler environment:\n{e}"))
}

/// [`check`], with the verdicts supplied by something else: a fixture scripts
/// them to test one branch of the guard. The real tree never does.
fn check_with(paths: &GuardPaths, reach: &dyn Reach) -> Result<Outcome, String> {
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

    // 1. Every runnable optics example is in the copy. An optics example
    //    names the crate, or needs its name to compile; the second is the
    //    compiler's verdict, asked of every runnable fence of the pages -- and
    //    of the copy -- that names no crate. A fence the compiler cannot judge
    //    is a failure: the guard does not pass on an unanswered question. With
    //    the books absent this checks the README alone, which is the only page
    //    a packaged crate has.
    let verdicts = Verdicts::ask(reach, &pages, &copy_fences)?;
    let needs = |info: &str, body: &str| verdicts.needs(info, body);
    let tally = verdicts.tally();
    let missing = uncopied(&pages, &copy_fences, &needs);
    if !missing.is_empty() {
        return Err(format!(
            "{} runnable book example(s) are missing from \
             karpal-optics/book-examples.md:\n{}",
            missing.len(),
            missing.join("\n")
        ));
    }

    let inv = inventory(&pages, &needs);

    // 1b. Every example stands on its own text. rustdoc compiles the copy's
    //     doctests with the crate root as the working directory, so a fence
    //     could read a file of this crate -- `include_str!("src/lib.rs")` --
    //     and compile under `cargo test --doc` while compiling nowhere a
    //     reader tries it. Each example is therefore compiled by the guard
    //     too, in cargo's doctest environment for this crate, from an empty
    //     directory, its text handed to the compiler through standard input:
    //     no file is beside it, and a relative path cannot resolve. (Round 8:
    //     the token rules for `include` and for path attributes were deleted
    //     with the rest; the compiler is asked what they tried to read.)
    let mut dependent = Vec::new();
    for (label, f) in &inv {
        match reach.stands_alone(&f.info, &f.body) {
            Ok(None) => {}
            Ok(Some(why)) => dependent.push(format!(
                "{}. {label} {} does not compile from its own text in this crate's doctest \
                 environment, from an empty directory -- the compiler says: {why}. An example \
                 must need nothing but its text and what the crate's doctests are given; inline \
                 what it reads",
                dependent.len() + 1,
                describe(f)
            )),
            Err(e) => {
                return Err(format!(
                    "the compiler could not be run on {label} {}:\n{e}",
                    describe(f)
                ));
            }
        }
    }
    if !dependent.is_empty() {
        return Err(format!(
            "{} runnable example(s) do not stand on their own text:\n{}",
            dependent.len(),
            dependent.join("\n")
        ));
    }
    // 2. The copy carries nothing the pages do not: no stale copies, and no
    //    fence a page has since marked `ignore`. Without the book pages there is
    //    nothing to prove that a body sourced from a book is stale, so this
    //    direction is skipped rather than guessed.
    if !books_skipped {
        let extra = stale(&inv, &copy_fences, &needs);
        if !extra.is_empty() {
            return Err(format!(
                "{} fence(s) in karpal-optics/book-examples.md are not runnable \
                 book examples:\n{}",
                extra.len(),
                extra.join("\n")
            ));
        }

        // 3. Counts agree, so duplicates inside the copy cannot hide. The copy
        //    may carry one fence no page has: one the compiler says needs this
        //    crate (it is an example wherever it is, and [`stale`] spares it).
        let only_in_copy = copy_fences
            .iter()
            .filter(|f| needs(&f.info, &f.body) && !inv.iter().any(|(_, g)| g.body == f.body))
            .count();
        if copy_fences.len() != inv.len() + only_in_copy {
            return Err(format!(
                "book-examples.md carries {} fences, the pages carry {} runnable \
                 examples",
                copy_fences.len(),
                inv.len() + only_in_copy
            ));
        }
    }

    let pages: Vec<(String, usize, usize)> = pages
        .iter()
        .map(|(label, md)| {
            let examples = runnable(md)
                .iter()
                .filter(|f| is_optics_example(&f.body) || needs(&f.info, &f.body))
                .count();
            (label.clone(), fences(md).len(), examples)
        })
        .collect();
    let example_pages = pages
        .iter()
        .filter(|(_, _, examples)| *examples > 0)
        .count();
    Ok(Outcome {
        notice: books_skipped.then_some(NO_BOOKS_SKIP),
        pages,
        example_pages,
        inventory: inv.len(),
        copy_fences: copy_fences.len(),
        reach: tally,
    })
}

/// The guard: every runnable example in the guarded pages is compiled, and the copy
/// carries nothing else.
#[test]
fn every_runnable_book_example_is_compiled() {
    let paths = GuardPaths::repository();
    let outcome = check(&paths).unwrap_or_else(|e| panic!("{e}"));

    // The published crate has no book pages: the book comparison is skipped.
    if let Some(notice) = outcome.notice {
        println!("{notice}");
        return;
    }

    // Printed for the record: the inventory is derived, never embedded.
    for (label, fenced, examples) in &outcome.pages {
        println!("{label}: {fenced} fenced blocks, {examples} optics examples");
    }
    println!(
        "inventory: {} distinct runnable examples on {} page(s) that carry one, of {} \
         walked; copy: {} fences",
        outcome.inventory,
        outcome.example_pages,
        outcome.pages.len(),
        outcome.copy_fences
    );
    let t = outcome.reach;
    let arguments = real_reach().arguments();
    let (paired, _) = arguments.with_crate.as_chunks::<2>();
    let count = |flag: &str| paired.iter().filter(|[f, _]| f == flag).count();
    let mine = paired
        .iter()
        .filter(|[flag, value]| {
            flag == "--extern" && value.to_string_lossy().starts_with(&format!("{CRATE}="))
        })
        .count();
    println!(
        "cargo gave rustdoc for this crate's doctests: {}; {} --extern entries, {} of them \
         this crate; {} search directories; {} --cfg",
        arguments.edition.to_string_lossy(),
        count("--extern"),
        mine,
        count("-L"),
        count("--cfg")
    );
    println!(
        "compiler: {} distinct runnable fence(s) that name no crate were compiled in this \
         crate's doctest environment (the arguments cargo gives rustdoc) with and without its \
         name: {} compile without it, {} need it, {} compile neither way (examples of other \
         crates, or not valid here)",
        t.judged, t.without, t.needs, t.nowhere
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
    let missing = uncopied(&books, &[], &|_: &str, _: &str| false);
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
    let extra = stale(&[], &copy, &|_: &str, _: &str| false);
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
/// The example every page of an in-step tree carries.
const IN_STEP_BODY: &str =
    "let readme = karpal_optics::Lens::<u8, u8, u8, u8>::new(|b: &u8| *b, |_, b| b);\n";

fn in_step_tree(tag: &str) -> std::path::PathBuf {
    let root = scratch_dir(tag);
    let body = IN_STEP_BODY;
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

/// (s) A runnable fence that needs this crate without naming it is an optics
/// example, and is demanded in the copy -- by the compiler's verdict
/// ([`guard::reach`]), which the check takes as a parameter so that a
/// fixture can script one. Rounds 4 to 8 refused token sequences for this,
/// in the fence and then in the dependency tree, and round 8's review
/// produced a fifth form that walked past them. The real verdict is tested
/// against real fences in `book_examples_reach`; here it is the check's use
/// of a verdict that is under test.
#[test]
fn a_fence_that_needs_the_crate_without_naming_it_is_demanded_in_the_copy() {
    const CARRIED: &str = "# Route\n\n```rust\nkarpal_core::carried!();\n```\n";
    const PLAIN: &str = "# Plain\n\n```rust\nassert_eq!(1 + 1, 2);\n```\n";
    let root = in_step_tree("reach-demanded");
    write_under(&root, "book/src/r8-route.md", CARRIED);
    write_under(&root, "book/src/r8-plain.md", PLAIN);
    let paths = paths_under(&root);
    // The page is discovered at all: it names no crate and carries no token
    // (round 8's page carried one fence calling a dependency's macro).
    assert!(
        paths.books.iter().any(|p| p.ends_with("r8-route.md")),
        "{:?}",
        paths.books
    );

    // Asked about exactly the two fences that name no crate, once each.
    let asked = std::cell::RefCell::new(Vec::new());
    let err = check_with(&paths, &|info: &str, body: &str| {
        asked
            .borrow_mut()
            .push((info.to_string(), body.to_string()));
        Ok::<bool, String>(body.contains("carried"))
    })
    .expect_err("a fence that needs the crate is demanded");
    assert!(err.contains("r8-route.md line 3"), "{err}");
    assert!(
        err.contains("compiles only when `karpal_optics` is nameable"),
        "{err}"
    );
    assert!(!err.contains("r8-plain.md"), "{err}");
    let reach = |_: &str, body: &str| Ok::<bool, String>(body.contains("carried"));
    let mut wanted = [
        ("rust".to_string(), "karpal_core::carried!();".to_string()),
        ("rust".to_string(), "assert_eq!(1 + 1, 2);".to_string()),
    ];
    let mut got = asked.into_inner();
    wanted.sort();
    got.sort();
    assert_eq!(got, wanted, "each unnamed runnable fence, once");

    // Nothing needs it: both pages are left alone, and the tally says so.
    let outcome =
        check_with(&paths, &|_: &str, _: &str| Ok(false)).expect("nothing needs the crate");
    assert_eq!(
        outcome.reach,
        ReachCounts {
            judged: 2,
            without: 2,
            ..ReachCounts::default()
        }
    );

    // The compiler cannot say: a failure, never a pass -- and its reason is
    // carried through.
    let err = check_with(&paths, &|_: &str, body: &str| {
        if body.contains("carried") {
            Err("the compiler did not finish within 1 ms".to_string())
        } else {
            Ok(false)
        }
    })
    .expect_err("an unjudged fence is a refusal");
    assert!(
        err.contains("the compiler could not say whether a fence needs this crate"),
        "{err}"
    );
    assert!(err.contains("did not finish"), "{err}");

    // Copied, so in step: the verdict makes it an example, so the inventory --
    // by name or by the compiler's verdict -- counts it, the copy may carry
    // it, and the two counts agree.
    let copy = std::fs::read_to_string(&paths.copy).expect("read the copy");
    std::fs::write(
        &paths.copy,
        format!("{copy}\n```rust\nkarpal_core::carried!();\n```\n"),
    )
    .expect("write the copy");
    let outcome = check_with(&paths, &reach).expect("copied, so in step");
    // Judged once: the copy's fence is the page's fence again.
    assert_eq!(
        outcome.reach,
        ReachCounts {
            judged: 2,
            without: 1,
            needs: 1,
            nowhere: 0
        }
    );
    assert_eq!(
        outcome.inventory, 2,
        "the inventory is by name or by the compiler's verdict: both fences are examples"
    );
    // With no scripted verdict -- the real compiler -- the same copy is stale:
    // no macro `carried` exists in `karpal_core`, so the fence compiles neither
    // way and is no example.
    let err = check(&paths).expect_err("the copied fence is not an example for the compiler");
    assert!(err.contains("are not runnable book examples"), "{err}");

    let _ = std::fs::remove_dir_all(&root);
}

/// (v) A fence the copy carries and no page does is an example if the
/// compiler says it needs this crate -- wherever it is, it is one -- and then
/// is not stale, and is counted; by any other verdict it is stale. (Round 8:
/// the compiler is asked of the copy's fences too, since a body there may
/// need the crate without naming it.)
#[test]
fn a_fence_only_in_the_copy_is_an_example_by_the_compiler_s_verdict_alone() {
    let root = in_step_tree("only-in-the-copy");
    let carried = "karpal_core::carried!();\n";
    let copy = std::fs::read_to_string(paths_under(&root).copy).expect("read the copy");
    write_under(
        &root,
        &crate_file("book-examples.md"),
        &format!("{copy}\n```rust\n{carried}```\n"),
    );
    let says = |needs: bool| move |_: &str, body: &str| Ok(needs && body.contains("carried"));
    let outcome = check_with(&paths_under(&root), &says(true))
        .expect("the copy may carry a fence the compiler says needs this crate");
    assert_eq!(outcome.inventory, 1, "{outcome:?}");
    assert_eq!(outcome.copy_fences, 2, "{outcome:?}");
    assert_eq!(outcome.reach.needs, 1, "{outcome:?}");
    // Any other verdict -- compiles without the crate, or neither way, which
    // a closure cannot script and which the guard reads the same -- is stale.
    let err = check_with(&paths_under(&root), &says(false))
        .expect_err("by any other verdict the fence is stale");
    assert!(err.contains("are not runnable book examples"), "{err}");
    let _ = std::fs::remove_dir_all(&root);
}

/// (u) An example stands on its own text. rustdoc compiles the copy's doctests
/// with the crate root as the working directory (measured: a doctest reading
/// `src/helper.rs` compiled), so a fence could read a file of this crate and
/// compile under `cargo test --doc` while compiling nowhere a reader tries
/// it. Every fence that names the crate is therefore compiled by the guard
/// too, in cargo's doctest environment for this crate, from an empty
/// directory, its text handed to the compiler through standard input: one
/// that fails there is refused with the compiler's reason. A relative path
/// cannot resolve in a source that is no file, so every relative read is
/// refused by the compiler itself -- more than the old token rule, which
/// knew the spellings `include`, `#[path` and `mod x;` and nothing else.
/// (Round 8 deleted those token rules with the rest. A plain `mod x;` needs
/// no successor: rustdoc wraps a fence in a block, where a file module is an
/// error -- measured. An absolute path is read by this compile as by
/// rustdoc's, and is not claimed.)
#[test]
fn an_example_that_does_not_compile_from_its_own_text_is_refused() {
    let root = in_step_tree("reads-a-file");
    let body = IN_STEP_BODY;
    let reading = "```rust\nuse karpal_optics::SimpleLens;\nconst SOURCE: &str = include_str!(\"src/lib.rs\");\nfn main() {\n    let l = SimpleLens::new(|s: &i32| *s, |_, b: i32| b);\n    let _ = (SOURCE, l.get(&7));\n}\n```\n";
    // In the README, after an example that stands alone; and in the copy, so
    // that nothing is missing and only this rule can refuse it.
    write_under(
        &root,
        &crate_file("README.md"),
        &format!("```rust\n{body}```\n\n{reading}"),
    );
    let copy = std::fs::read_to_string(paths_under(&root).copy).expect("read the copy");
    write_under(
        &root,
        &crate_file("book-examples.md"),
        &format!("{copy}\n{reading}"),
    );
    let err = check(&paths_under(&root))
        .expect_err("an example that reads a file of this crate is refused");
    assert!(err.contains("README.md line 5"), "{err}");
    assert!(err.contains("does not compile from its own text"), "{err}");
    // The compiler's own words: handed the text through standard input, it has
    // no file beside it, so a relative path cannot resolve at all.
    assert!(
        err.contains("cannot resolve relative path in non-file source"),
        "{err}"
    );

    // The same text without the read stands alone, so the refusal is the
    // read's and nothing else's.
    let standing = reading
        .replace("const SOURCE: &str = include_str!(\"src/lib.rs\");\n", "")
        .replace("(SOURCE, l.get(&7))", "l.get(&7)");
    write_under(
        &root,
        &crate_file("README.md"),
        &format!("```rust\n{body}```\n\n{standing}"),
    );
    write_under(
        &root,
        &crate_file("book-examples.md"),
        &format!("{copy}\n{standing}"),
    );
    check(&paths_under(&root)).expect("the same example without the read stands alone");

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
    // A crate README with nothing of this crate's in it is discovered with the
    // rest, judged like any page, and left alone.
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
        labels.iter().any(|l| l == "karpal-topos/README.md"),
        "discovery keeps every page with a runnable fence, whatever it names: {labels:?}"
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
    // The topos README's one fence named no crate, so the compiler judged it:
    // an example of a crate this crate's doctest environment lacks, it compiles
    // neither way -- not an optics example, and left alone. (Until round 8 a
    // fixture's unnamed fences were answered "compiles without" by a closure
    // that never asked; this one is not one of those.)
    assert_eq!(
        outcome.reach,
        ReachCounts {
            judged: 1,
            nowhere: 1,
            ..ReachCounts::default()
        },
        "{outcome:?}"
    );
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
    let verdicts = Verdicts::ask(real_reach(), &pages, &[])?;
    let mut out = String::from(header.trim_end());
    out.push_str("\n\n");
    for (n, (label, f)) in inventory(&pages, &|i, b| verdicts.needs(i, b))
        .iter()
        .enumerate()
    {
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

/// (p) The ways of going up a directory that this guard can name appear in
/// its own source only where they are allowed. In a package its root *is*
/// the crate, so nothing the guard holds a path to is beside it; the one
/// place the crate directory is located is `GuardPaths::repository`. The
/// guard's source -- this file and `guard/reach.rs` -- is read on every run
/// to keep it so: the check is made here, not only by a package unpacked
/// beside a neighbour's file.
///
/// **This is a source lint, not a proof.** It sees a named list of forms,
/// and a way up written without them is not seen: round 8's reviewer compiled
/// seven past a list of six -- a path from bytes, from an iterator, from the
/// working directory, from a variable whose name `concat!` assembled, from
/// `concat!`, from `option_env!`, from `concat_bytes!` -- while this comment
/// claimed every path above the crate. The seven are in the list now
/// ([`WAYS_UP`]). Each was injected into this file as a stray line and
/// failed this test naming its line; on the real files a form the list lacks
/// sees nothing, so the list is closed by attention. The rule is applied
/// below to one line per form, and to lines that do not go up, because the
/// files alone cannot tell a whole list from a hollow one. Not seen, and
/// known: a path spelled as a bare byte array (`[46u8, 46]`), and one read
/// from a file.
///
/// Allowed, each for its reason: `repository`, which locates the crate;
/// `write_under`, the fixture writer, whose parents are of paths under a
/// root it is given; this file's own `include_str!("../book-examples.md")`,
/// which resolves beside `tests/` -- inside the crate; `.pop()` on what is
/// not a path -- `body`, a `String`, in the fence extractor; `out`, the
/// renderer's line list; and in `reach.rs` ([`ALLOWED_IN_REACH`]) the two
/// programs cargo runs, read from the variables cargo itself reads, and an
/// argument's bytes read back as bytes or as text -- none a path. Anything
/// else that goes up, pops a path, reads a variable, or assembles bytes
/// fails here, naming its line. So does **an allowance that answers no
/// line**: two were left here after round 8 removed what they had allowed
/// (a walk's worklist, a fence's text written as bytes), and an allowance
/// that admits nothing today would admit whatever was added under it
/// tomorrow, unseen.
#[test]
fn the_named_ways_up_appear_only_where_they_are_allowed() {
    the_lint(
        include_str!("book_examples_sync.rs"),
        include_str!("guard/reach.rs"),
        &[],
    )
    .unwrap_or_else(|e| panic!("{e}"));
}

/// An allowance that answers no line is refused. Shown with one that is in
/// neither file, because the two real leftovers this rule was written for
/// are gone, and a rule with nothing left to refuse needs a way to be seen.
#[test]
fn an_allowance_that_answers_no_line_is_refused() {
    let err = the_lint(
        include_str!("book_examples_sync.rs"),
        include_str!("guard/reach.rs"),
        &["no_such_line_is_in_either_file()"],
    )
    .expect_err("an allowance in neither file");
    assert!(
        err.contains("guard/reach.rs: allowance 4 answered no line -- a leftover"),
        "{err}"
    );
}

/// The lint over the two files' text. `extra` names further allowances for
/// `reach.rs` -- none, in the test of record; one that matches no line, in the
/// test of this rule itself.
fn the_lint(this_file: &str, reach_file: &str, extra: &[&str]) -> Result<(), String> {
    /// Every form the lint names.
    const WAYS_UP: [&str; 13] = [
        ".parent()",
        ".ancestors()",
        ".pop()",
        "ParentDir",
        "CARGO_MANIFEST",
        "current_dir()",
        "from_iter(",
        "env::var",
        "option_env!",
        "concat!",
        "concat_bytes!",
        "from_utf8(",
        "from_vec(",
    ];
    /// Lines in `guard/reach.rs` that carry a form and are not paths.
    const ALLOWED_IN_REACH: [&str; 4] = [
        "let cargo = std::env::var_os(\"CARGO\")",
        "let rustc = std::env::var_os(\"RUSTC\")",
        "OsString::from_vec(bytes.to_vec())",
        "String::from_utf8(bytes.to_vec())",
    ];

    /// Does `line` hold `..` inside a string literal?
    fn dots_in_a_string(line: &str) -> bool {
        line.contains('"')
            && line
                .split('"')
                .skip(1)
                .step_by(2)
                .any(|part| part.contains(".."))
    }
    let goes_up =
        |line: &str| dots_in_a_string(line) || WAYS_UP.iter().any(|way| line.contains(way));
    // The rule itself, on one line per way of going up -- and on lines that
    // do not.
    for up in [
        "x.join(\"../netlify.toml\")",
        "x.join(\"..\")",
        "x.parent()",
        "format!(\"{a}..{b}\")",
        "x.ancestors()",
        "q.pop()",
        "std::path::Component::ParentDir",
        "env::var(\"CARGO_MANIFEST_DIR\")",
        // The seven of round 8, R8-6.
        "PathBuf::from(OsString::from(String::from_utf8(vec![46, 46]).unwrap()))",
        "PathBuf::from_iter([String::from_utf8(vec![46, 46]).unwrap()])",
        "std::env::current_dir().unwrap()",
        "std::env::var_os(concat!(\"CARGO_\", \"MANIFEST_DIR\")).map(PathBuf::from)",
        "PathBuf::from(option_env!(concat!(\"CARGO_\", \"MANIFEST_DIR\")).unwrap())",
        "PathBuf::from(concat!(\".\", \".\"))",
        "OsStr::from_bytes(concat_bytes!(b\".\", b\".\"))",
    ] {
        assert!(goes_up(up), "not seen as going up: {up}");
    }
    for flat in [
        "let n = 1..2;",
        "let r = a..=b;",
        "x.join(\"src\")",
        "x.canonicalize()",
        "command.current_dir(&dir)",
        "std::env::temp_dir()",
    ] {
        assert!(!goes_up(flat), "seen as going up: {flat}");
    }

    /// `.pop()` on a `String` or a `Vec`, by the receiver's name.
    const NOT_A_PATH_POP: [&str; 2] = ["body.pop()", "out.pop()"];
    const THIS: &str = "fn the_lint(";
    const INSIDE_THE_CRATE: &str = "include_str!(\"../book-examples.md\")";
    let mut seen = [0usize; 2];
    // How many lines each allowance answered -- in this file: `repository`,
    // `write_under`, the copy read from inside the crate, each receiver of
    // `NOT_A_PATH_POP`, then this test; in `reach.rs`: each of
    // `ALLOWED_IN_REACH`.
    let mut answered = [
        vec![0usize; 3 + NOT_A_PATH_POP.len() + 1],
        vec![0usize; ALLOWED_IN_REACH.len() + extra.len()],
    ];
    let files = [
        (this_file, "book_examples_sync.rs"),
        (reach_file, "guard/reach.rs"),
    ];
    for (index, (source, file)) in files.iter().enumerate() {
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
        for (n, line) in lines.iter().enumerate() {
            if line.trim_start().starts_with("//") || !goes_up(line) {
                continue;
            }
            seen[index] += 1;
            // The first allowance that answers this line, if one does.
            let answer = if index == 0 {
                let mut rules = vec![
                    within("fn repository() -> Self {", n),
                    within(
                        "fn write_under(root: &std::path::Path, rel: &str, contents: &str) {",
                        n,
                    ),
                    line.contains(INSIDE_THE_CRATE) && !line.contains("const INSIDE_THE_CRATE"),
                ];
                rules.extend(NOT_A_PATH_POP.iter().map(|pop| line.contains(pop)));
                rules.push(within(THIS, n));
                rules.iter().position(|rule| *rule)
            } else {
                ALLOWED_IN_REACH
                    .iter()
                    .copied()
                    .chain(extra.iter().copied())
                    .position(|allowed| line.contains(allowed))
            };
            let Some(rule) = answer else {
                return Err(format!(
                    "{file}:{} goes up a directory, or locates the crate, or assembles bytes \
                     or reads a variable, outside the allowed places: {}",
                    n + 1,
                    line.trim()
                ));
            };
            answered[index][rule] += 1;
        }
    }
    // The lint must see something in each file, or it is not looking.
    if !(seen[0] >= 3 && seen[1] >= 2) {
        return Err(format!(
            "the scanner must see `repository`, `write_under` and itself here, and the two \
             programs in reach.rs: {seen:?}"
        ));
    }
    // Every allowance answers some line, or it is a leftover.
    for (counts, (_, file)) in answered.iter().zip(files.iter()) {
        for (rule, count) in counts.iter().enumerate() {
            if *count == 0 {
                return Err(format!(
                    "{file}: allowance {rule} answered no line -- a leftover"
                ));
            }
        }
    }
    Ok(())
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
