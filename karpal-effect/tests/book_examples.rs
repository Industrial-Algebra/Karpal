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
//! **The Markdown is parsed by the parser mdBook itself renders with** — the
//! same way the `karpal-optics` guard does
//! (`karpal-optics/tests/book_examples_sync.rs`), and for the reason its
//! rounds recorded. Two versions are used, because two mdBooks matter:
//! [`OPTIONS_DEPLOYED`] is what mdBook **v0.4.40** embeds (`pulldown-cmark`
//! 0.10) — the release `netlify.toml` installs to build the site — and that is
//! the one that selects the examples; [`OPTIONS_CURRENT`] is what mdBook
//! **0.5.3** embeds (`pulldown-cmark` 0.13), and the guard asserts that it
//! selects the very same fences. A fence inside a block quote or a list item,
//! a tilde fence, a wider fence, a space after the backticks, CRLF, a block
//! left unclosed: each is whatever CommonMark makes it, read by the parser,
//! not by a rule of this file's own.
//!
//! **Which fences are examples is mdBook's rule.** A fence is runnable when
//! its info string's first token is `rust` and it carries no `ignore` token
//! ([`runnable`]); tokens are split on commas and whitespace. The rule was
//! read off the tool, not off its documentation: a chapter of sixteen
//! spellings ([`ORACLE`]) was given to `mdbook test` under each installed
//! mdBook, v0.4.40 and 0.5.3, and both agreed on every *fenced* block —
//! compiling ` ```rust `, a tilde fence, a four-backtick fence, `rust,no_run`,
//! `rust,noplaypen`, `rust,should_panic`, a fence inside `>`, a fence inside a
//! list item, ` ``` rust `, and a fence left unclosed at the end; ignoring
//! `rust,ignore`, `rust, ignore` and `ignore,rust`; and seeing neither `
//! ```Rust ` nor ` ```rusty ` as Rust. (`mdbook test` hands each chapter to
//! `rustdoc --test` rather than to the renderer's parser, so it follows
//! rustdoc where the two differ: it also compiles an indented code block, as
//! the literal text it is.) The corpus is pinned for both parsers.
//!
//! One authoring mistake is refused by name: an **indented** code block whose
//! first line looks like a Rust fence ([`fence_look_alikes`]). mdBook shows
//! such a block literally, backticks and all, so it is not an example; the
//! count would drop, and this says why.
//!
//! Of the runnable fences, one that **names the crate** (`karpal_effect`) is
//! an example and must compile, verbatim, as the body of a `main`. Runnable
//! fences that do not name the crate are schematic (trait outlines,
//! representation notes, law notation, bodyless signatures) and are not
//! compiled. The number of examples per chapter is asserted, so a new one
//! cannot be added without passing through here.
//!
//! The check runs whenever the crate is inside the Karpal source checkout, as
//! Cargo reports it (see [`common`]); there, a missing chapter is a failure.
//! Outside the checkout — a published crate, or one vendored into another
//! workspace — the book is not alongside and the check skips, saying so.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::Where;

/// (chapter label, path relative to the repository root)
const CHAPTERS: &[(&str, &str)] = &[
    ("en", "book/src/reference/effect-system.md"),
    ("ja", "book-ja/src/reference/effect-system.md"),
];

/// Runnable examples per chapter, in file order.
const EXPECTED: &[(&str, usize)] = &[("en", 5), ("ja", 1)];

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
    // are read through `common::require`; the dependency's directory is taken
    // from Cargo's own list of members, so the layout is not assumed.
    let core = co.package_dir("karpal-core").unwrap_or_else(|| {
        panic!(
            "the workspace at {} has no member package `karpal-core`, which the book examples need",
            root.display()
        )
    });
    let scratch = scratch_dir();
    write_scratch_manifest(Path::new(env!("CARGO_MANIFEST_DIR")), core, &scratch);

    let mut bins = Vec::new();
    for (label, rel) in CHAPTERS {
        let text = common::require(root, rel);
        let look_alikes = fence_look_alikes(&text, &indented_deployed(&text));
        assert!(
            look_alikes.is_empty(),
            "{rel}: line(s) {look_alikes:?} look like a Rust fence but are indented code blocks — \
             mdBook shows them literally, backticks and all, so they are not examples; \
             remove the indentation"
        );
        let fences = fences_deployed(&text);
        let examples: Vec<&Fence> = fences
            .iter()
            .filter(|f| runnable(&f.info) && f.body.contains("karpal_effect"))
            .collect();
        assert_renderers_agree(rel, &text);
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

/// The `Options` mdBook 0.5.3 passes: the same five plus smart punctuation.
/// The parity asserted below is what shows the difference changes no selected
/// fence on these chapters.
const OPTIONS_CURRENT: pulldown_cmark::Options = pulldown_cmark::Options::ENABLE_TABLES
    .union(pulldown_cmark::Options::ENABLE_FOOTNOTES)
    .union(pulldown_cmark::Options::ENABLE_STRIKETHROUGH)
    .union(pulldown_cmark::Options::ENABLE_TASKLISTS)
    .union(pulldown_cmark::Options::ENABLE_HEADING_ATTRIBUTES)
    .union(pulldown_cmark::Options::ENABLE_SMART_PUNCTUATION);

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
/// it calls — which is what makes the parity assertion mean anything.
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

/// Whether mdBook renders a fence as a runnable Rust block: the first token
/// of its info string is `rust`, and no token is `ignore`. Tokens are split on
/// commas and whitespace; the language is case-sensitive.
fn runnable(info: &str) -> bool {
    let mut tokens = info.split([',', ' ', '\t']).filter(|t| !t.is_empty());
    tokens.next() == Some("rust") && !tokens.any(|t| t == "ignore")
}

/// Of the indented code blocks opening at `lines` in `md`, those whose first
/// line looks like a runnable fence: what an author wrote meaning an example.
fn fence_look_alikes(md: &str, lines: &[usize]) -> Vec<usize> {
    lines
        .iter()
        .copied()
        .filter(|&n| {
            md.lines().nth(n - 1).is_some_and(|l| {
                let t = l.trim_start();
                (t.starts_with("```") || t.starts_with("~~~"))
                    && runnable(t.trim_start_matches(['`', '~']).trim())
            })
        })
        .collect()
}

/// The runnable fences of a chapter, for comparison: where each opens, its
/// info string, and its body.
fn runnable_as_read(fences: &[Fence]) -> Vec<(usize, &str, &str)> {
    fences
        .iter()
        .filter(|f| runnable(&f.info))
        .map(|f| (f.line, f.info.as_str(), f.body.as_str()))
        .collect()
}

/// That the mdBook Netlify deploys and the current mdBook read the same
/// runnable fences off one chapter. If they ever differ, the selection above
/// follows the deployed one and this says so.
fn assert_renderers_agree(rel: &str, text: &str) {
    let deployed = fences_deployed(text);
    let current = fences_current(text);
    assert_eq!(
        runnable_as_read(&deployed),
        runnable_as_read(&current),
        "{rel}: mdBook v0.4.40 and 0.5.3 disagree on the runnable fences"
    );
}

/// The corpus `mdbook test` was run on: sixteen fence spellings, each body
/// naming its block. Block 10 is the one that is not a fence: indented past
/// three spaces at the top level, it is an indented code block that begins
/// like a Rust fence.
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

/// The blocks of [`ORACLE`] that are runnable fences, in document order, as
/// mdBook renders them: what `mdbook test` compiled under both 0.4.40 and
/// 0.5.3, less block 10, which it compiled only because it hands the chapter
/// to `rustdoc --test`.
const ORACLE_RUNNABLE: &[&str] = &[
    "block_01", "block_02", "block_03", "block_06", "block_07", "block_08", "block_09", "block_12",
    "block_16", "block_13",
];

/// The block each fence of the oracle names.
fn block_name(fence: &Fence) -> &str {
    fence
        .body
        .split([':', ' '])
        .find(|t| t.starts_with("block_"))
        .expect("an oracle body names its block")
}

#[test]
fn the_oracle_selects_what_mdbook_renders() {
    for (which, fences) in [
        ("deployed", fences_deployed(ORACLE)),
        ("current", fences_current(ORACLE)),
    ] {
        let selected: Vec<&str> = fences
            .iter()
            .filter(|f| runnable(&f.info))
            .map(block_name)
            .collect();
        assert_eq!(
            selected,
            ORACLE_RUNNABLE.to_vec(),
            "{which} parser: mdBook's rule on the oracle"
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
    let md = "a\n```rust\nlet x = karpal_effect::foo();\n```\nb\n``` rust\nfn schematic() {}\n```\n```text\nnot rust\n```\n```rust,ignore\nlet y = karpal_effect::ignored();\n```\n";
    let all = fences_deployed(md);
    assert_eq!(all.len(), 4, "the ```text fence is not a rust fence");
    assert_eq!(
        all[0].body, "let x = karpal_effect::foo();",
        "verbatim, no final newline"
    );
    assert_eq!(all[0].line, 2);
    assert_eq!(all[1].info, "rust", "``` rust: the info string is trimmed");
    assert_eq!(all[2].info, "text");
    assert_eq!(all[3].info, "rust,ignore");
    let examples: Vec<&Fence> = all
        .iter()
        .filter(|f| runnable(&f.info) && f.body.contains("karpal_effect"))
        .collect();
    assert_eq!(
        examples.len(),
        1,
        "a rust,ignore fence is not runnable for mdBook, nor here"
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
    assert_eq!(fences_deployed(md), fences_current(md));
    assert_eq!(indented_deployed(md), indented_current(md));
}

fn wrap(body: &str) -> String {
    format!(
        "// generated by tests/book_examples.rs — the verbatim body of a book fence\n\
         #![allow(unused_variables, unused_imports, unused_must_use, dead_code, unused_mut)]\n\
         fn main() {{\n{body}\n}}\n"
    )
}

fn scratch_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "karpal-effect-book-examples-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src/bin")).expect("create scratch crate");
    dir
}

fn write_scratch_manifest(effect: &Path, core: &Path, scratch: &Path) {
    let manifest = format!(
        "[package]\nname = \"book-examples\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n\
         [dependencies]\n\
         karpal-effect = {{ path = {:?} }}\n\
         karpal-core = {{ path = {:?} }}\n\n\
         [workspace]\n",
        effect.display().to_string(),
        core.display().to_string()
    );
    std::fs::write(scratch.join("Cargo.toml"), manifest).expect("write scratch manifest");
}
