// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Every runnable example in the two `karpal-effect` book chapters compiles.
//!
//! The crate's README examples are doctests (`#![doc = include_str!]`), so they
//! are compiled by `cargo test`. The mdBook chapters are not: nothing in CI
//! renders them, and a stale example can sit in a reference chapter across a
//! breaking change — which is what happened in 0.10 (the State example kept a
//! `Box<dyn Fn>` continuation after the carrier became `Rc`).
//!
//! # What counts as an example
//!
//! Three tools read a fence's info string, and each has its own rule. The
//! guard's rule is their union, so that nothing a reader can run, or
//! `mdbook test` would compile, escapes it.
//!
//! * **rustdoc** (`mdbook test` hands each chapter to `rustdoc --test`): a
//!   fence whose first token is `rust` is compiled, unless a token is exactly
//!   `ignore` or `compile_fail`. An unlabelled fence is Rust for rustdoc; it is
//!   not an example here, because no reader can run it — the chapters' schematic
//!   fences are unlabelled.
//! * **mdBook v0.4.40** — the release `netlify.toml` deploys — offers a
//!   **playground** when the class string it builds from the info string
//!   (whitespace becomes commas) *contains* `language-rust`, and either contains
//!   none of `ignore`, `noplayground`, `noplaypen` (with the book's playground
//!   runnable, the default), or contains `mdbook-runnable`. Being substring
//!   tests, they also match `rusty`, `ignored` and `ignore-should_panic`.
//! * **mdBook 0.5.3** does the same on a *set* of comma- and whitespace-split
//!   classes, so for it `rusty` is not Rust, `ignored` and `ignore-should_panic`
//!   are not `ignore`, and — in both — `mdbook-runnable` overrides `ignore`.
//!
//! A fence **must compile** when rustdoc would compile it or either renderer
//! would offer it as a playground — with two exceptions, both the author's
//! explicit declaration. `compile_fail` says the code must not compile.
//! `ignore` opts out, as it does for mdBook, unless `mdbook-runnable` overrides
//! it, as it does for mdBook. An attribute that changes *how* a body is compiled
//! — `test_harness`, `standalone_crate`, an edition other than the crate's — is
//! refused by name: this guard compiles a body one way, as mdBook does, inside a
//! `fn main` in edition 2024.
//!
//! Every one of those rules was read off the tool, not off its documentation.
//! [`ATTRIBUTES`] is a chapter of thirty spellings built with `mdbook build`
//! under both mdBooks and with `mdbook test`; [`ORACLE`] is one of sixteen fence
//! spellings given to `mdbook test`. Both are pinned below, with the tools'
//! answers.
//!
//! # What counts as a fence
//!
//! **The Markdown is parsed by the parser mdBook itself renders with** — the
//! same way the `karpal-optics` guard does
//! (`karpal-optics/tests/book_examples_sync.rs`) — in the two versions that
//! matter: [`OPTIONS_DEPLOYED`] is what v0.4.40 embeds (`pulldown-cmark` 0.10)
//! and [`OPTIONS_CURRENT`] what 0.5.3 embeds (`pulldown-cmark` 0.13), each
//! configured as its mdBook configures it by default. A fence inside a block
//! quote or a list item, a tilde fence, a wider fence, a space after the
//! backticks, CRLF, a block left unclosed: each is whatever CommonMark makes
//! it, read by the parser, not by a rule of this file's own.
//!
//! The two parsers must agree on the runnable fences of a chapter
//! ([`disagreement`]). Where they differ, the syntax is one that only the newer
//! mdBook reads — a fence in a definition list, for 0.5.3 enables definition
//! lists and 0.4.40 does not — and the deployed renderer would show it
//! literally; the guard fails, naming the line, rather than choosing. An
//! **indented** code block whose first line looks like a Rust fence
//! ([`fence_look_alikes`]) is refused by its line for the same reason: mdBook
//! shows it literally, backticks and all.
//!
//! Of the fences that must compile, one that **names the crate** (`karpal_effect`)
//! is an example and is compiled, verbatim, as the body of a `main`. The others
//! are schematic (trait outlines, representation notes, law notation, bodyless
//! signatures) and are not compiled. The number of examples per chapter is
//! asserted, so a new one cannot be added without passing through here.
//!
//! # How a body is compiled
//!
//! As mdBook compiles it. Lines rustdoc hides — a `#` alone, or a `#` followed
//! by one space, after any leading whitespace — are restored, `##` loses one
//! `#`, and the rule is line-based exactly as rustdoc's is ([`unhide`]; it does
//! not know a string literal from code, and neither does rustdoc). The leading
//! blank lines and inner attributes then stay outside the `fn main` that
//! receives the rest ([`partition_source`], mdBook's own split).
//!
//! The check runs whenever the crate is inside the Karpal source checkout, as
//! Cargo reports it (see [`common`]); there, a missing chapter is a failure.
//! Outside the checkout — a published crate, or one vendored into another
//! workspace — the book is not alongside and the check skips, saying so.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::Where;

/// (chapter label, chapter path, the mdBook configuration that renders it),
/// paths relative to the repository root.
const CHAPTERS: &[(&str, &str, &str)] = &[
    ("en", "book/src/reference/effect-system.md", "book.toml"),
    (
        "ja",
        "book-ja/src/reference/effect-system.md",
        "book-ja/book.toml",
    ),
];

/// Runnable examples per chapter, in file order.
const EXPECTED: &[(&str, usize)] = &[("en", 5), ("ja", 1)];

/// The edition this crate is written in; the examples are compiled in it.
const EDITION: &str = "2024";

#[test]
fn every_runnable_book_example_compiles() {
    let co = match common::source_checkout() {
        Where::Published => {
            eprintln!("skipping: the crate is not inside the Karpal source checkout");
            return;
        }
        Where::Source(co) => co,
    };
    let root = &co.root;
    // Inside the checkout every input of this test is required; a missing one
    // is a failure to report, never a reason to look published. The chapters
    // and configurations are read through `common::require`; the dependency's
    // directory is taken from Cargo's own list of members, so the layout is
    // not assumed.
    let core = co.package_dir("karpal-core").unwrap_or_else(|| {
        panic!(
            "the workspace at {} has no member package `karpal-core`, which the book examples need",
            root.display()
        )
    });
    let scratch = scratch_dir("chapters");
    write_scratch_manifest(Path::new(env!("CARGO_MANIFEST_DIR")), core, &scratch);

    let mut bins = Vec::new();
    for (label, rel, config) in CHAPTERS {
        let text = common::require(root, rel);
        let look_alikes = fence_look_alikes(&text, &indented_deployed(&text));
        assert!(
            look_alikes.is_empty(),
            "{rel}: line(s) {look_alikes:?} look like a Rust fence but are indented code blocks — \
             mdBook shows them literally, backticks and all, so they are not examples; \
             remove the indentation"
        );
        let runnable = playground_runnable(root, config);
        if let Some(why) = disagreement(&text, runnable) {
            panic!("{rel}: {why}");
        }
        let fences = fences_deployed(&text);
        let examples: Vec<&Fence> = fences
            .iter()
            .filter(|f| example(&f.info, runnable, rel) && f.body.contains("karpal_effect"))
            .collect();
        let expected = EXPECTED
            .iter()
            .find(|(l, _)| l == label)
            .map(|(_, n)| *n)
            .unwrap();
        assert_eq!(
            examples.len(),
            expected,
            "{rel}: {expected} examples expected; a new or removed example must update EXPECTED"
        );
        for (i, fence) in examples.iter().enumerate() {
            let name = format!("{}_{}", label, i + 1);
            let path = scratch.join("src/bin").join(format!("{name}.rs"));
            std::fs::write(&path, wrap(&fence.body))
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            bins.push(name);
        }
    }

    // one build for all bins; `-q` keeps the output to diagnostics
    let out = Command::new(env!("CARGO"))
        .current_dir(&scratch)
        .arg("build")
        .arg("--bins")
        .arg("--target-dir")
        .arg(root.join("target/book-examples"))
        .output()
        .expect("spawn cargo");
    assert!(
        out.status.success(),
        "book examples failed to compile:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(bins.len(), EXPECTED.iter().map(|(_, n)| n).sum::<usize>());
}

/// The `Options` mdBook v0.4.40 passes: `new_cmark_parser` inserts these five
/// unconditionally, and adds smart punctuation only for a book that enables
/// `output.html.smart-punctuation` — which neither Karpal `book.toml` does.
const OPTIONS_DEPLOYED: pulldown_cmark_0_10::Options = pulldown_cmark_0_10::Options::ENABLE_TABLES
    .union(pulldown_cmark_0_10::Options::ENABLE_FOOTNOTES)
    .union(pulldown_cmark_0_10::Options::ENABLE_STRIKETHROUGH)
    .union(pulldown_cmark_0_10::Options::ENABLE_TASKLISTS)
    .union(pulldown_cmark_0_10::Options::ENABLE_HEADING_ATTRIBUTES);

/// The `Options` mdBook 0.5.3 passes for a book with default settings
/// (`MarkdownOptions::default`: smart punctuation, definition lists and
/// admonitions all on): the five above, plus `ENABLE_SMART_PUNCTUATION`,
/// `ENABLE_DEFINITION_LIST` and — for admonitions — `ENABLE_GFM`. Definition
/// lists are the one that reads fences the deployed renderer does not.
const OPTIONS_CURRENT: pulldown_cmark::Options = pulldown_cmark::Options::ENABLE_TABLES
    .union(pulldown_cmark::Options::ENABLE_FOOTNOTES)
    .union(pulldown_cmark::Options::ENABLE_STRIKETHROUGH)
    .union(pulldown_cmark::Options::ENABLE_TASKLISTS)
    .union(pulldown_cmark::Options::ENABLE_HEADING_ATTRIBUTES)
    .union(pulldown_cmark::Options::ENABLE_SMART_PUNCTUATION)
    .union(pulldown_cmark::Options::ENABLE_DEFINITION_LIST)
    .union(pulldown_cmark::Options::ENABLE_GFM);

/// One fenced code block: where it opens, its info string, its body.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Fence {
    /// 1-based line number of the opening fence.
    line: usize,
    /// The info string, trimmed (`rust`, `rust,ignore`, `text`, …).
    info: String,
    /// The body, verbatim, without its final newline.
    body: String,
}

/// One extractor per `pulldown-cmark` version, identical apart from the crate
/// it calls — which is what makes the comparison between them mean anything.
macro_rules! extractor {
    ($fences:ident, $indented:ident, $pc:ident, $options:ident) => {
        /// Every fenced code block in `md`, in document order.
        ///
        /// Fences are collected regardless of container — one inside a block
        /// quote or a list item like a top-level one, because that is how
        /// mdBook renders it.
        fn $fences(md: &str) -> Vec<Fence> {
            use $pc::{CodeBlockKind, Event, Parser, Tag, TagEnd};

            let mut out = Vec::new();
            // the opening line while inside a fenced block
            let mut open: Option<usize> = None;
            let mut info = String::new();
            let mut body = String::new();
            for (event, range) in Parser::new_ext(md, $options).into_offset_iter() {
                match event {
                    Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(i))) => {
                        open = Some(md[..range.start].matches('\n').count() + 1);
                        info = i.trim().to_string();
                        body.clear();
                    }
                    Event::End(TagEnd::CodeBlock) => {
                        if let Some(line) = open.take() {
                            // the final newline is the block's last line's
                            if body.ends_with('\n') {
                                body.pop();
                                if body.ends_with('\r') {
                                    body.pop();
                                }
                            }
                            out.push(Fence {
                                line,
                                info: std::mem::take(&mut info),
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

        /// 1-based opening lines of every **indented** code block in `md`.
        fn $indented(md: &str) -> Vec<usize> {
            use $pc::{CodeBlockKind, Event, Parser, Tag};

            Parser::new_ext(md, $options)
                .into_offset_iter()
                .filter(|(event, _)| {
                    matches!(event, Event::Start(Tag::CodeBlock(CodeBlockKind::Indented)))
                })
                .map(|(_, range)| md[..range.start].matches('\n').count() + 1)
                .collect()
        }
    };
}

extractor!(
    fences_deployed,
    indented_deployed,
    pulldown_cmark_0_10,
    OPTIONS_DEPLOYED
);
extractor!(
    fences_current,
    indented_current,
    pulldown_cmark,
    OPTIONS_CURRENT
);

// ---------------------------------------------------------------------------------------
// The rule: which fences must compile
// ---------------------------------------------------------------------------------------

/// The tokens of an info string: split on commas and whitespace.
fn tokens(info: &str) -> impl Iterator<Item = &str> {
    info.split([',', ' ', '\t']).filter(|t| !t.is_empty())
}

/// Non-Rust languages that may appear as a single-token info string and are
/// skipped by all three tools (rustdoc, mdBook v0.4.40, mdBook 0.5.3).
/// Any extra token (e.g. `text,language-rust,ignored` or `text,rust`) is NOT
/// skipped — it is refused loudly.
const NON_RUST_LANGS: &[&str] = &[
    "text", "toml", "bash", "sh", "shell", "json", "yaml", "markdown", "md", "console", "plain",
    "diff", "dot", "mermaid",
];

/// Rust/mdBook attributes that this guard understands and accepts on a `rust`
/// fence. Anything outside this allow-list (including pandoc `{...}` brace
/// syntax, `ignore-*`, `test_harness`, `standalone_crate`, other editions, or
/// unknown classes) is refused loudly rather than guessed at.
const ALLOWED_RUST_ATTRS: &[&str] = &[
    "no_run",
    "should_panic",
    "editable",
    "linenums",
    "edition2024",
    "noplaypen",
    "noplayground",
    "mdbook-runnable",
    "ignore",
    "compile_fail",
];

/// What this guard does with a fence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Decision {
    /// Compile it.
    Compile,
    /// Not an example: unlabelled, a plain non-Rust language, or the author's
    /// explicit opt-out (`rust,ignore` without `mdbook-runnable`, or `rust,compile_fail`).
    NotAnExample,
    /// An info string outside the verified allow-list; refused loudly by name.
    Refuse,
}

/// Fail-closed classification of a fence info string.
///
/// Rather than re-implementing rustdoc's and mdBook's info-string lexers and
/// error-recovery paths, this guard accepts only a small verified allow-list
/// where all three tools (rustdoc, mdBook v0.4.40, mdBook 0.5.3) agree:
/// - empty `""` → `NotAnExample` (unlabelled schematic fence)
/// - single token in [`NON_RUST_LANGS`] → `NotAnExample`
/// - `rust` followed only by tokens in [`ALLOWED_RUST_ATTRS`]:
///   - `compile_fail` → `NotAnExample`
///   - `ignore` without `mdbook-runnable` → `NotAnExample`
///   - otherwise → `Compile`
/// - everything else → `Refuse` (panics loudly naming the chapter and info string).
fn classify(info: &str) -> Decision {
    let trimmed = info.trim();
    if trimmed.is_empty() {
        return Decision::NotAnExample;
    }
    // Reject brace/quote syntax immediately — never split `{...}` into tokens.
    if trimmed.contains(['{', '}', '"', '\'']) {
        return Decision::Refuse;
    }
    let ts: Vec<&str> = tokens(trimmed).collect();
    if ts.len() == 1 && NON_RUST_LANGS.contains(&ts[0]) {
        return Decision::NotAnExample;
    }
    if ts[0] != "rust" || !ts[1..].iter().all(|t| ALLOWED_RUST_ATTRS.contains(t)) {
        return Decision::Refuse;
    }
    if ts.contains(&"compile_fail") {
        return Decision::NotAnExample;
    }
    if ts.contains(&"ignore") && !ts.contains(&"mdbook-runnable") {
        return Decision::NotAnExample;
    }
    Decision::Compile
}

/// Whether a fence with this info string must compile here; refuses any
/// unknown or unsupported info string loudly, naming `where_` and `info`.
fn example(info: &str, _runnable: bool, where_: &str) -> bool {
    match classify(info) {
        Decision::Compile => true,
        Decision::NotAnExample => false,
        Decision::Refuse => panic!(
            "{where_}: fence info string `{info}` is outside this guard's verified allow-list \
             (use `rust` with standard attributes, a plain non-Rust language, or teach the guard)"
        ),
    }
}

/// The book's `output.html.playground.runnable`, default `true`, from its
/// configuration; required, and required to parse, inside the checkout.
fn playground_runnable(root: &Path, config: &str) -> bool {
    let text = common::require(root, config);
    let value: toml::Value = toml::from_str(&text)
        .unwrap_or_else(|e| panic!("{config}: not a valid mdBook configuration: {e}"));
    value
        .get("output")
        .and_then(|o| o.get("html"))
        .and_then(|h| h.get("playground"))
        .and_then(|p| p.get("runnable"))
        .and_then(toml::Value::as_bool)
        .unwrap_or(true)
}

// ---------------------------------------------------------------------------------------
// The two renderers must read the chapter alike
// ---------------------------------------------------------------------------------------

/// The examples each parser finds in `md` — runnable by the module's rule —
/// as (line, info string, body).
fn examples_as_read(fences: &[Fence], runnable: bool) -> Vec<(usize, &str, &str)> {
    fences
        .iter()
        .filter(|f| example(&f.info, runnable, "the chapter"))
        .map(|f| (f.line, f.info.as_str(), f.body.as_str()))
        .collect()
}

/// Why the mdBook Netlify deploys and the current mdBook would not read the
/// same examples off this chapter, if they would not. The examples only the
/// newer mdBook sees are the ones the deployed renderer shows literally.
fn disagreement(md: &str, runnable: bool) -> Option<String> {
    let deployed_fences = fences_deployed(md);
    let current_fences = fences_current(md);
    let deployed = examples_as_read(&deployed_fences, runnable);
    let current = examples_as_read(&current_fences, runnable);
    let only_current: Vec<usize> = current
        .iter()
        .filter(|k| !deployed.contains(k))
        .map(|k| k.0)
        .collect();
    let only_deployed: Vec<usize> = deployed
        .iter()
        .filter(|k| !current.contains(k))
        .map(|k| k.0)
        .collect();
    if only_current.is_empty() && only_deployed.is_empty() {
        return None;
    }
    Some(format!(
        "mdBook v0.4.40 (the deployed renderer) and 0.5.3 do not read the same examples: \
         line(s) {only_current:?} are runnable fences only under mdBook 0.5.3 — v0.4.40 shows \
         them literally, so write them in a syntax both read (a fence at the top level, or in a \
         block quote or list item); line(s) {only_deployed:?} only under v0.4.40"
    ))
}

// ---------------------------------------------------------------------------------------
// Fences that are not fences
// ---------------------------------------------------------------------------------------

/// Of the indented code blocks opening at `lines` in `md`, those whose first
/// line looks like a runnable or refused fence: what an author wrote meaning an example.
fn fence_look_alikes(md: &str, lines: &[usize]) -> Vec<usize> {
    lines
        .iter()
        .copied()
        .filter(|&n| {
            md.lines().nth(n - 1).is_some_and(|l| {
                let t = l.trim_start();
                (t.starts_with("```") || t.starts_with("~~~"))
                    && classify(t.trim_start_matches(['`', '~']).trim()) != Decision::NotAnExample
            })
        })
        .collect()
}

// ---------------------------------------------------------------------------------------
// Compiling a body as mdBook does
// ---------------------------------------------------------------------------------------

/// The lines rustdoc hides, restored. A `#` alone on a line (after any leading
/// whitespace, with any trailing whitespace) becomes an empty line `""`; `# `
/// (after any leading whitespace) strips both the leading whitespace and `# `.
/// `##` loses one `#` while keeping its leading whitespace. `#[…]` and `#`
/// followed by a tab and non-whitespace are not markers. Line-based, as
/// rustdoc's rule is — inside a string literal too.
fn unhide(body: &str) -> String {
    let kept: Vec<String> = body
        .split('\n')
        .map(|line| {
            let indent = line.len() - line.trim_start().len();
            let t = &line[indent..];
            if t.trim_end() == "#" {
                String::new()
            } else if let Some(rest) = t.strip_prefix("# ") {
                rest.to_owned()
            } else if let Some(rest) = t.strip_prefix("##") {
                [&line[..indent], "#", rest].concat()
            } else {
                line.to_owned()
            }
        })
        .collect();
    kept.join("\n")
}

/// mdBook's own split of an example: the leading blank lines and inner
/// attributes stay outside `fn main`; everything from the first other line on
/// goes inside.
fn partition_source(s: &str) -> (String, String) {
    let mut after_header = false;
    let mut before = String::new();
    let mut after = String::new();
    for line in s.lines() {
        let trimline = line.trim();
        let header = trimline.chars().all(char::is_whitespace) || trimline.starts_with("#![");
        if !header || after_header {
            after_header = true;
            after.push_str(line);
            after.push('\n');
        } else {
            before.push_str(line);
            before.push('\n');
        }
    }
    (before, after)
}

fn wrap(body: &str) -> String {
    let (before, after) = partition_source(&unhide(body));
    format!(
        "// generated by tests/book_examples.rs — the verbatim body of a book fence, \
         its hidden lines restored\n\
         #![allow(unused_variables, unused_imports, unused_must_use, dead_code, unused_mut)]\n\
         {before}fn main() {{\n{after}}}\n"
    )
}

// ---------------------------------------------------------------------------------------
// The fail-closed allow-list, pinned
// ---------------------------------------------------------------------------------------

/// Fence info strings and what this guard decides:
/// - `Compile`: `rust` with verified attributes
/// - `NotAnExample`: unlabelled `""`, a single plain non-Rust language, or
///   explicit `rust,ignore` (without `mdbook-runnable`) / `rust,compile_fail`
/// - `Refuse`: everything outside the allow-list (panics loudly naming the
///   chapter and info string)
const ATTRIBUTES: &[(&str, Decision)] = &[
    ("rust", Decision::Compile),
    (" rust", Decision::Compile),
    ("rust,no_run", Decision::Compile),
    ("rust ,no_run", Decision::Compile),
    ("rust,should_panic", Decision::Compile),
    ("rust,editable", Decision::Compile),
    ("rust,linenums", Decision::Compile),
    ("rust,edition2024", Decision::Compile),
    ("rust,noplaypen", Decision::Compile),
    ("rust,noplayground", Decision::Compile),
    ("rust,mdbook-runnable", Decision::Compile),
    ("rust,ignore,mdbook-runnable", Decision::Compile),
    ("rust,ignore,mdbook-runnable,editable", Decision::Compile),
    // Author opt-outs and plain non-Rust languages
    ("rust,ignore", Decision::NotAnExample),
    ("rust, ignore", Decision::NotAnExample),
    ("rust,compile_fail", Decision::NotAnExample),
    ("text", Decision::NotAnExample),
    ("toml", Decision::NotAnExample),
    ("bash", Decision::NotAnExample),
    ("", Decision::NotAnExample),
    // Everything outside the allow-list is refused loudly — never silently skipped
    ("Rust", Decision::Refuse),
    ("rs", Decision::Refuse),
    ("rusty", Decision::Refuse),
    ("ignore,rust", Decision::Refuse),
    ("no_run,rust", Decision::Refuse),
    ("text,rust", Decision::Refuse),
    ("text,language-rust", Decision::Refuse),
    ("text,language-rust,ignored", Decision::Refuse),
    ("no_run", Decision::Refuse),
    ("should_panic", Decision::Refuse),
    ("edition2024", Decision::Refuse),
    ("no_run,text", Decision::Refuse),
    ("should_panic,text", Decision::Refuse),
    ("rust,ignored", Decision::Refuse),
    ("rust,ignore-should_panic", Decision::Refuse),
    ("ignore-should_panic", Decision::Refuse),
    ("ignore,ignore-should_panic", Decision::Refuse),
    ("ignore-unix", Decision::Refuse),
    ("rust,allow_fail", Decision::Refuse),
    ("allow_fail", Decision::Refuse),
    ("rust,custom-class", Decision::Refuse),
    ("rust,test_harness", Decision::Refuse),
    ("rust,standalone_crate", Decision::Refuse),
    ("rust,edition2021", Decision::Refuse),
    // Pandoc `{...}` brace syntax and recovery paths (F35–F37) — all refused loudly
    ("{.rust}", Decision::Refuse),
    ("{.rust .no_run}", Decision::Refuse),
    ("{.rust .ignore}", Decision::Refuse),
    ("{.rust .compile_fail}", Decision::Refuse),
    ("{.rust .custom}", Decision::Refuse),
    ("{.rust;}", Decision::Refuse),
    ("{.rust .no_run}{.ignore}", Decision::Refuse),
    ("{.rust key=\"hello world\"}", Decision::Refuse),
    ("{.rust no_run}", Decision::Refuse),
    ("{rust}", Decision::Refuse),
];

#[test]
fn the_attribute_oracle_pins_both_renderers_and_the_guard() {
    for &(info, decision) in ATTRIBUTES {
        let info = info.trim();
        assert_eq!(classify(info), decision, "classify({info:?})");
        match decision {
            Decision::Refuse => {
                let msg = std::panic::catch_unwind(|| example(info, true, "chapter.md"))
                    .expect_err("an info string outside the allow-list must panic");
                let msg = msg.downcast_ref::<String>().cloned().unwrap_or_default();
                assert!(msg.contains(info) && msg.contains("chapter.md"), "{msg}");
            }
            Decision::Compile => {
                assert!(example(info, true, "chapter.md"), "guard: {info:?}");
                assert!(example(info, false, "chapter.md"), "guard: {info:?}");
            }
            Decision::NotAnExample => {
                assert!(!example(info, true, "chapter.md"), "guard: {info:?}");
                assert!(!example(info, false, "chapter.md"), "guard: {info:?}");
            }
        }
    }
}

/// A fence in a definition list: a playground under mdBook 0.5.3, which reads
/// definition lists; under the deployed v0.4.40 the paragraph is shown
/// literally and the stray closing fence swallows what follows.
const DEFINITION_LIST: &str =
    "Term\n: ```rust\n  compile_error!(\"in a definition list\");\n  ```\n";

#[test]
fn the_newer_mdbook_reads_fences_the_deployed_one_shows_literally() {
    // v0.4.40 reads no definition list: the paragraph is shown literally, and
    // the stray closing fence opens an unlabelled one that runs to the end
    assert_eq!(seen(&fences_deployed(DEFINITION_LIST)), [(4, "")]);
    let current = fences_current(DEFINITION_LIST);
    assert_eq!(
        seen(&current),
        [(2, "rust")],
        "0.5.3 reads the definition list"
    );
    assert_eq!(current[0].body, "compile_error!(\"in a definition list\");");
    let why = disagreement(DEFINITION_LIST, true).expect("the renderers disagree");
    assert!(
        why.contains("[2]") && why.contains("only under mdBook 0.5.3"),
        "{why}"
    );
}

#[test]
fn a_block_quoted_fence_is_a_fence_for_both() {
    let md = "> ```rust,ignore,mdbook-runnable\n> compile_error!(\"in a block quote\");\n> ```\n";
    for fences in [fences_deployed(md), fences_current(md)] {
        assert_eq!(fences.len(), 1);
        assert_eq!(fences[0].info, "rust,ignore,mdbook-runnable");
        assert_eq!(fences[0].body, "compile_error!(\"in a block quote\");");
    }
    assert_eq!(disagreement(md, true), None);
    assert!(example("rust,ignore,mdbook-runnable", true, "c"));
}

/// A chapter of sixteen fence spellings, each body naming its block, given to
/// `mdbook test` under mdBook v0.4.40 and 0.5.3: both compiled 01, 02, 03, 06,
/// 07, 08, 09, 10, 12, 13 and 16, and ignored 05, 14 and 15. Block 10 is not a
/// fence: indented past three spaces at the top level, it is an indented code
/// block that begins like a Rust fence.
const ORACLE: &str = concat!(
    "# Oracle\n\n",
    "```rust\nlet block_01: () = \"block 01\";\n```\n\n",
    "~~~rust\nlet block_02: () = \"block 02\";\n~~~\n\n",
    "````rust\nlet block_03: () = \"block 03\";\n````\n\n",
    "```Rust\nlet block_04: () = \"block 04\";\n```\n\n",
    "```rust,ignore\nlet block_05: () = \"block 05\";\n```\n\n",
    "```rust,no_run\nlet block_06: () = \"block 06\";\n```\n\n",
    "```rust,noplaypen\nlet block_07: () = \"block 07\";\n```\n\n",
    "> ```rust\n> let block_08: () = \"block 08\";\n> ```\n\n",
    "- item\n\n  ```rust\n  let block_09: () = \"block 09\";\n  ```\n\n",
    "A paragraph after the list, at the left margin, ends it.\n\n",
    "    ```rust\n    let block_10: () = \"block 10\";\n    ```\n\n",
    "```rusty\nlet block_11: () = \"block 11\";\n```\n\n",
    "``` rust\nlet block_12: () = \"block 12\";\n```\n\n",
    "```rust, ignore\nlet block_14: () = \"block 14\";\n```\n\n",
    "```ignore,rust\nlet block_15: () = \"block 15\";\n```\n\n",
    "```rust,should_panic\nlet block_16: () = \"block 16\";\n```\n\n",
    "```rust\nlet block_13: () = \"block 13\";\n",
);

/// The blocks of [`ORACLE`] that compile under the fail-closed allow-list.
const ORACLE_EXAMPLES: &[&str] = &[
    "block_01", "block_02", "block_03", "block_06", "block_07", "block_08", "block_09", "block_12",
    "block_16", "block_13",
];

/// The blocks of [`ORACLE`] whose info strings are outside the allow-list and
/// therefore refused loudly (`Rust`, `rusty`, `ignore,rust`).
const ORACLE_REFUSED: &[&str] = &["block_04", "block_11", "block_15"];

/// Where each fence opens and with what info string: the shape of a chapter's
/// fences, for comparison.
fn seen(fences: &[Fence]) -> Vec<(usize, &str)> {
    fences.iter().map(|f| (f.line, f.info.as_str())).collect()
}

/// The block each fence of the oracle names.
fn block_name(fence: &Fence) -> &str {
    fence
        .body
        .split([':', ' '])
        .find(|t| t.starts_with("block_"))
        .expect("an oracle body names its block")
}

#[test]
fn the_fence_oracle_selects_what_mdbook_compiles() {
    for (which, fences) in [
        ("deployed", fences_deployed(ORACLE)),
        ("current", fences_current(ORACLE)),
    ] {
        let selected: Vec<&str> = fences
            .iter()
            .filter(|f| classify(&f.info) == Decision::Compile)
            .map(block_name)
            .collect();
        assert_eq!(
            selected,
            ORACLE_EXAMPLES.to_vec(),
            "{which} parser: the rule on the oracle"
        );
        let refused: Vec<&str> = fences
            .iter()
            .filter(|f| classify(&f.info) == Decision::Refuse)
            .map(block_name)
            .collect();
        assert_eq!(
            refused,
            ORACLE_REFUSED.to_vec(),
            "{which} parser: refused blocks on the oracle"
        );
    }
    assert_eq!(
        fences_deployed(ORACLE),
        fences_current(ORACLE),
        "the two parsers read the oracle alike"
    );

    // the indented block is not a fence, and is refused for looking like one
    let refused = fence_look_alikes(ORACLE, &indented_deployed(ORACLE));
    assert_eq!(
        refused.len(),
        1,
        "exactly one indented code block in the oracle"
    );
    assert_eq!(
        ORACLE.lines().nth(refused[0] - 1),
        Some("    ```rust"),
        "the indented block opens on block 10's fence line"
    );
    assert!(
        ORACLE.lines().nth(refused[0]).unwrap().contains("block_10"),
        "and holds block 10's body"
    );
    assert_eq!(indented_deployed(ORACLE), indented_current(ORACLE));
}

#[test]
fn fence_extraction_matches_the_hand_count() {
    let md = "a\n```rust\nlet x = karpal_effect::foo();\n```\nb\n``` rust\nfn schematic() {}\n```\n```text\nnot rust\n```\n```rust,ignore\nlet y = karpal_effect::ignored();\n```\n```rust,ignore,mdbook-runnable\nlet z = karpal_effect::overridden();\n```\n";
    let all = fences_deployed(md);
    assert_eq!(all.len(), 5, "the ```text fence is not a rust fence");
    assert_eq!(
        all[0].body, "let x = karpal_effect::foo();",
        "verbatim, no final newline"
    );
    assert_eq!(all[0].line, 2);
    assert_eq!(all[1].info, "rust", "``` rust: the info string is trimmed");
    assert_eq!(all[2].info, "text");
    assert_eq!(all[3].info, "rust,ignore");
    assert_eq!(all[4].info, "rust,ignore,mdbook-runnable");
    let examples: Vec<&Fence> = all
        .iter()
        .filter(|f| example(&f.info, true, "hand count") && f.body.contains("karpal_effect"))
        .collect();
    assert_eq!(
        examples.len(),
        2,
        "not the rust,ignore fence; yes the one mdBook is told to run anyway"
    );
    assert!(fences_deployed("no fences").is_empty());
    assert!(indented_deployed("no code").is_empty());
    assert!(
        fence_look_alikes(
            "    let plain = 1;\n",
            &indented_deployed("    let plain = 1;\n")
        )
        .is_empty()
    );
    assert_eq!(disagreement(md, true), None);
}

/// Hidden lines, as rustdoc restores them.
///
/// The rule was read off `rustdoc --test`, on nightly and on stable, which
/// agreed: the rows below marked as run there say whether rustdoc compiled
/// them. This guard must compile exactly what rustdoc compiled, so every row's
/// restored body is compiled here too, with `rustc --emit=metadata`, and must
/// agree with the last column.
#[test]
fn hidden_lines_are_restored_as_rustdoc_does() {
    // (what, the body as the parser yields it, the same body restored, compiles)
    let cases: &[(&str, &str, &str, bool)] = &[
        (
            "`# ` at column 0",
            "fn main() {\n# let x: u32 = 1;\n    x;\n}",
            "fn main() {\nlet x: u32 = 1;\n    x;\n}",
            true,
        ),
        (
            "`# ` after spaces",
            "fn main() {\n    # let x: u32 = 1;\n    x;\n}",
            "fn main() {\nlet x: u32 = 1;\n    x;\n}",
            true,
        ),
        (
            "`# ` after a tab",
            "fn main() {\n\t# let x: u32 = 1;\n    x;\n}",
            "fn main() {\nlet x: u32 = 1;\n    x;\n}",
            true,
        ),
        (
            "a bare `#` line",
            "fn main() {\n#\n    let y = 2;\n}",
            "fn main() {\n\n    let y = 2;\n}",
            true,
        ),
        (
            "F31: bare `#` inside a multiline string keeps its newline",
            "const _: [(); 2] = [(); \"\n#\n\".len()];",
            "const _: [(); 2] = [(); \"\n\n\".len()];",
            true,
        ),
        (
            "F31: indented `# ` inside a multiline string strips its indent",
            "const _: [(); 8] = [(); \"\n  # hidden\n\".len()];",
            "const _: [(); 8] = [(); \"\nhidden\n\".len()];",
            true,
        ),
        (
            "F32: bare `#` with trailing spaces inside a multiline string",
            "const _: [(); 4] = [(); \"a\n#   \nb\".len()];",
            "const _: [(); 4] = [(); \"a\n\nb\".len()];",
            true,
        ),
        (
            "F32: bare `#` with trailing tab inside a multiline string",
            "const _: [(); 4] = [(); \"a\n#\t\nb\".len()];",
            "const _: [(); 4] = [(); \"a\n\nb\".len()];",
            true,
        ),
        (
            "`##` loses one `#`",
            "##![allow(unused_doc_comments)]\nfn main() {}",
            "#![allow(unused_doc_comments)]\nfn main() {}",
            true,
        ),
        (
            "an attribute is not a marker",
            "#[allow(unused_variables)]\nfn main() {}",
            "#[allow(unused_variables)]\nfn main() {}",
            true,
        ),
        (
            "`#` then a tab is not a marker",
            "fn main() {\n#\tlet x: u32 = 1;\n    x;\n}",
            "fn main() {\n#\tlet x: u32 = 1;\n    x;\n}",
            false,
        ),
        (
            "a hidden import",
            "# use std::collections::HashMap;\nfn main() { let _m = HashMap::<u8, u8>::new(); }",
            "use std::collections::HashMap;\nfn main() { let _m = HashMap::<u8, u8>::new(); }",
            true,
        ),
        (
            "the rule is line-based: inside a string literal too",
            "fn main() {\n    let s = \"\n# not hidden\n\";\n    let _ = s;\n}",
            "fn main() {\n    let s = \"\nnot hidden\n\";\n    let _ = s;\n}",
            true,
        ),
        (
            "`# ` not at a line start is untouched",
            "fn main() {\n    let s = \"# visible\";\n    let _ = s;\n}",
            "fn main() {\n    let s = \"# visible\";\n    let _ = s;\n}",
            true,
        ),
        (
            "`## let` is a visible `# let`",
            "## let x: u32 = 1;\nfn main() { let _ = x; }",
            "# let x: u32 = 1;\nfn main() { let _ = x; }",
            false,
        ),
        (
            "leading blank lines and inner attributes stay outside `fn main`",
            "#![allow(unused)]\n# #![allow(dead_code)]\n\nlet a = 1;",
            "#![allow(unused)]\n#![allow(dead_code)]\n\nlet a = 1;",
            true,
        ),
        (
            "only a hidden line, and no newline after it",
            "fn main() {\n# }",
            "fn main() {\n}",
            true,
        ),
        (
            "a hidden line in the middle",
            "fn main() {\n    let a = 1;\n    # let c = a;\n    let d = c;\n}",
            "fn main() {\n    let a = 1;\nlet c = a;\n    let d = c;\n}",
            true,
        ),
        (
            "a hidden first line",
            "# let hidden = 1;\nlet visible = hidden;",
            "let hidden = 1;\nlet visible = hidden;",
            true,
        ),
        (
            "hidden lines among visible ones",
            "fn main() {\n# let a = 1;\n    let b = a;\n# let c = b;\n    let d = c;\n}",
            "fn main() {\nlet a = 1;\n    let b = a;\nlet c = b;\n    let d = c;\n}",
            true,
        ),
        (
            "a hidden line that is not a statement",
            "fn main() {\n    let a = 1;\n    # a comment();\n    let b = a;\n}",
            "fn main() {\n    let a = 1;\na comment();\n    let b = a;\n}",
            false,
        ),
        ("a bare `#` that is the whole body", "#", "", true),
    ];

    let dir = scratch_dir("hidden-lines");
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_owned());
    for (i, (what, body, restored, compiles)) in cases.iter().enumerate() {
        assert_eq!(unhide(body), *restored, "{what}: the restored body");
        let wrapped = wrap(body);
        assert_eq!(
            wrapped,
            format!(
                "// generated by tests/book_examples.rs — the verbatim body of a book fence, \
                 its hidden lines restored\n\
                 #![allow(unused_variables, unused_imports, unused_must_use, dead_code, unused_mut)]\n\
                 {before}fn main() {{\n{after}}}\n",
                before = partition_source(restored).0,
                after = partition_source(restored).1
            ),
            "{what}: the wrapped source"
        );
        let file = dir.join(format!("case_{i}.rs"));
        std::fs::write(&file, &wrapped).unwrap();
        let out = Command::new(&rustc)
            .arg("--edition")
            .arg(EDITION)
            .arg("--crate-type")
            .arg("bin")
            .arg("--emit=metadata")
            .arg("-o")
            .arg(dir.join(format!("case_{i}.meta")))
            .arg(&file)
            .output()
            .unwrap_or_else(|e| panic!("spawn {rustc}: {e}"));
        assert_eq!(
            out.status.success(),
            *compiles,
            "{what}: this guard {} the body, but it must do exactly what rustdoc did\n{}",
            if out.status.success() {
                "compiles"
            } else {
                "rejects"
            },
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A fresh scratch directory for one test, under a name that names it: two
/// tests of this binary run at once, and one must not delete the other's
/// files.
fn scratch_dir(purpose: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "karpal-effect-book-examples-{purpose}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src/bin")).expect("create scratch crate");
    dir
}

fn write_scratch_manifest(effect: &Path, core: &Path, scratch: &Path) {
    let manifest = format!(
        "[package]\nname = \"book-examples\"\nversion = \"0.0.0\"\nedition = \"{EDITION}\"\n\n\
         [dependencies]\n\
         karpal-effect = {{ path = {:?} }}\n\
         karpal-core = {{ path = {:?} }}\n\n\
         [workspace]\n",
        effect.display().to_string(),
        core.display().to_string()
    );
    std::fs::write(scratch.join("Cargo.toml"), manifest).expect("write scratch manifest");
}
