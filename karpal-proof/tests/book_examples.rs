// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Every code block `mdbook test` would run, in the `proof-verification` and
//! `monoidal-diagrams` chapters (EN and JA), passes under rustdoc itself.
//!
//! Rounds 1 F13, 2 R2-4, 3 R3-3, 4 R4-1/R4-2, 5 R5-1 and 6 R6-1/R6-2 were one
//! defect at six depths: a book example calling a constructor this crate no
//! longer had, with nothing compiling the *chapter*; a guard that read the
//! chapter with a hand-written scanner and silently skipped three fence forms
//! `mdbook test` compiles; a policy that skipped `text,rust` on its first
//! token, which rustdoc compiles; an example in a chapter no guard read,
//! whose import lived in an earlier fence; a hand-written imitation of
//! rustdoc's doctest wrapper that rejected a legal `?`-returning body; and a
//! policy that could not tell a non-Rust block from an ignored Rust test, nor
//! a 2024-edition adapter from a book that runs its examples as Rust 2015.
//!
//! **Do not transcribe the tool; run it.** `mdbook test` hands each chapter to
//! rustdoc. This guard hands each chapter to rustdoc too — as the crate
//! documentation of a throwaway crate that depends on what the examples import
//! and is written in **the edition the book configures** ([`book_edition`]) —
//! and a second time in **the edition the workspace is written in**
//! ([`workspace_edition`]), the dialect a reader's crate uses and the most the
//! deployed mdBook cannot express — so rustdoc decides what is Rust, restores
//! hidden lines, wraps the body, compiles **and runs** it. A failure is
//! reported with the chapter path, the line and the edition. The policy's own work is confined to refusing, by name, what nobody
//! has verified, and to checking, by line, that rustdoc tested exactly the
//! blocks the policy says it should.
//!
//! One thing rustdoc does not do: run the law tests a `Verify*` derive
//! generates, which live in a `#[cfg(test)]` module of the *user's* crate. A
//! block that derives one is therefore also built as a real crate and tested
//! with `cargo test` ([`crate_tests`]), so a wrong law in a book example fails
//! the guard (Round 6 R6-5).
//!
//! # What the policy still decides
//!
//! The Markdown is also read by the parser mdBook embeds, in the two versions
//! that matter ([`OPTIONS_DEPLOYED`] for v0.4.40, the release `netlify.toml`
//! deploys, and [`OPTIONS_CURRENT`] for 0.5.3), and both must agree. Each
//! block is classified ([`decide`]): [`Decision::Compile`] and
//! [`Decision::Ignore`] are the tests rustdoc must report, by line — run or
//! ignored; [`Decision::NotRust`] must not be reported at all; anything else —
//! an unknown language, a second token after a language, a brace attribute,
//! `compile_fail` — is **refused** by name with its line. So rustdoc checks
//! the policy and the policy checks rustdoc: a block rustdoc compiles but the
//! policy skipped, or the reverse, fails the guard.
//!
//! # The contract, stated narrowly
//!
//! This is what `mdbook test` would do with these chapters **given the crates
//! the examples import**. `mdbook test` in this repository cannot supply them
//! today: offered a book root with the workspace crates prebuilt, mdBook 0.4.40
//! still compiled a chapter's doctests without them (`E0432`, `E0433`) under
//! every toolchain here — cargo 1.100 and later write build artifacts under
//! `target/debug/build/<crate>/`, not `target/debug/deps/`. The edition, by
//! contrast, is mirrored exactly, including mdBook's default when the book
//! configures none; and because that edition (2021) is not the workspace's
//! (2024), every chapter is checked in both.
//!
//! The checks run when the crate is inside the Karpal source checkout; a
//! published or vendored crate has no book alongside and the tests skip.
//!
//! # What is pinned, in this file
//!
//! The throwaway packages live one per invocation under `target/`, with names
//! that determine their content ([`common`], the module every scratch-crate
//! guard in this crate shares).
//!
//! [`policy`] pins the parser and the refusals; [`rustdoc_oracle`] pins the
//! adapter on dependency-free chapters — including that a compiled, an
//! ignored and a non-Rust block agree in one chapter, that a failing
//! assertion is reported by its chapter line, and which edition each
//! configuration yields; [`derive_oracle`] pins that the book's derive example
//! passes as a crate and fails with a wrong identity; [`children`] pins that a
//! refused, failing or missing chapter leaves no directory behind.

use common::Scratch;
use std::path::{Path, PathBuf};
use std::process::Command;

mod common;

/// (chapter label, chapter path relative to the repository root).
const CHAPTERS: &[(&str, &str)] = &[
    ("en", "book/src/reference/proof-verification.md"),
    ("ja", "book-ja/src/reference/proof-verification.md"),
    ("en_monoidal", "book/src/reference/monoidal-diagrams.md"),
    ("ja_monoidal", "book-ja/src/reference/monoidal-diagrams.md"),
];

/// Code blocks compiled per chapter, in file order. Each chapter's JA twin
/// carries the same examples; the prose differs, the code does not.
/// Where this guard's packages and cache live, under `target/`.
const AREA: &str = "karpal-proof-book";

const EXPECTED: &[(&str, usize)] = &[("en", 9), ("ja", 9), ("en_monoidal", 6), ("ja_monoidal", 6)];

// ---------------------------------------------------------------------------
// Discovery
// ---------------------------------------------------------------------------

/// The `Options` mdBook v0.4.40 passes: `new_cmark_parser` inserts these five
/// unconditionally, and adds smart punctuation only for a book that enables
/// `output.html.smart-punctuation` — which neither Karpal `book.toml` does.
const OPTIONS_DEPLOYED: pulldown_cmark_0_10::Options = pulldown_cmark_0_10::Options::ENABLE_TABLES
    .union(pulldown_cmark_0_10::Options::ENABLE_FOOTNOTES)
    .union(pulldown_cmark_0_10::Options::ENABLE_STRIKETHROUGH)
    .union(pulldown_cmark_0_10::Options::ENABLE_TASKLISTS)
    .union(pulldown_cmark_0_10::Options::ENABLE_HEADING_ATTRIBUTES);

/// The `Options` mdBook 0.5.3 passes for a book with default settings: the
/// five above, plus smart punctuation, definition lists and GFM (admonitions).
/// Definition lists are the one that reads fences the deployed renderer does
/// not, which is why both parsers run.
const OPTIONS_CURRENT: pulldown_cmark::Options = pulldown_cmark::Options::ENABLE_TABLES
    .union(pulldown_cmark::Options::ENABLE_FOOTNOTES)
    .union(pulldown_cmark::Options::ENABLE_STRIKETHROUGH)
    .union(pulldown_cmark::Options::ENABLE_TASKLISTS)
    .union(pulldown_cmark::Options::ENABLE_HEADING_ATTRIBUTES)
    .union(pulldown_cmark::Options::ENABLE_SMART_PUNCTUATION)
    .union(pulldown_cmark::Options::ENABLE_DEFINITION_LIST)
    .union(pulldown_cmark::Options::ENABLE_GFM);

/// One code block: the 1-based line it opens on, its kind, its body.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Block {
    line: usize,
    kind: Kind,
    /// The body as the parser yields it, without its final newline.
    body: String,
}

/// How the block was written. An unlabelled fence and an indented block are
/// kept apart: both are Rust for rustdoc, but they fail differently.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Kind {
    /// A fenced block with this info string, trimmed.
    Fenced(String),
    /// An indented block (four spaces), which has no info string.
    Indented,
}

/// One extractor per `pulldown-cmark` version, identical apart from the crate
/// it calls — which is what makes the comparison between them mean anything.
macro_rules! extractor {
    ($name:ident, $pc:ident, $options:ident) => {
        /// Every code block in `md`, in document order, whatever container it
        /// is in — because that is how mdBook renders and rustdoc tests it.
        fn $name(md: &str) -> Vec<Block> {
            use $pc::{CodeBlockKind, Event, Parser, Tag, TagEnd};

            let mut out = Vec::new();
            let mut open: Option<Block> = None;
            for (event, range) in Parser::new_ext(md, $options).into_offset_iter() {
                match event {
                    Event::Start(Tag::CodeBlock(kind)) => {
                        open = Some(Block {
                            line: md[..range.start].matches('\n').count() + 1,
                            kind: match kind {
                                CodeBlockKind::Fenced(info) => {
                                    Kind::Fenced(info.trim().to_string())
                                }
                                CodeBlockKind::Indented => Kind::Indented,
                            },
                            body: String::new(),
                        });
                    }
                    Event::End(TagEnd::CodeBlock) => {
                        if let Some(mut block) = open.take() {
                            // the final newline is the block's last line's
                            if block.body.ends_with('\n') {
                                block.body.pop();
                                if block.body.ends_with('\r') {
                                    block.body.pop();
                                }
                            }
                            out.push(block);
                        }
                    }
                    Event::Text(text) => {
                        if let Some(block) = open.as_mut() {
                            block.body.push_str(&text);
                        }
                    }
                    _ => {}
                }
            }
            out
        }
    };
}

extractor!(blocks_deployed, pulldown_cmark_0_10, OPTIONS_DEPLOYED);
extractor!(blocks_current, pulldown_cmark, OPTIONS_CURRENT);

/// Every code block of `md`, as both parsers read it. `Err` names the first
/// block they disagree about: a spelling only the newer mdBook reads would be
/// shown literally by the deployed renderer, so the guard stops.
fn blocks(md: &str) -> Result<Vec<Block>, String> {
    let deployed = blocks_deployed(md);
    let current = blocks_current(md);
    for (d, c) in deployed.iter().zip(&current) {
        if d != c {
            return Err(format!(
                "the two mdBook parsers disagree at line {}:\n  deployed (v0.4.40): {d:?}\n  current (0.5.3):  {c:?}",
                d.line
            ));
        }
    }
    if deployed.len() != current.len() {
        return Err(format!(
            "the two mdBook parsers find {} and {} code blocks",
            deployed.len(),
            current.len()
        ));
    }
    Ok(deployed)
}

// ---------------------------------------------------------------------------
// Policy
// ---------------------------------------------------------------------------

// Policy
// ---------------------------------------------------------------------------

/// What the guard does with a code block, and what rustdoc must then report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Decision {
    /// Rust: rustdoc must compile and run it.
    Compile,
    /// Rust with `ignore`: rustdoc must report it ignored.
    Ignore,
    /// Not Rust: rustdoc must not report it at all.
    NotRust,
    /// A spelling this guard has not verified: stop, naming it.
    Refuse,
}

/// Info-string tokens, after the language, that do not change *how* a body is
/// compiled. `no_run` and `should_panic` are run-time options; with `ignore`
/// among them rustdoc does not run the block at all, whatever else is there
/// ([`ORACLE_IGNORE`]), and [`decide`] follows.
const ALLOWED_RUST_ATTRS: &[&str] = &[
    "ignore",
    "no_run",
    "should_panic",
    "editable",
    "linenums",
    "edition2024",
    "noplaypen",
    "noplayground",
    "mdbook-runnable",
];

/// What `rustdoc --test` — which is what `mdbook test` runs — did with mixed
/// and attributed non-Rust info strings, read off the tool (Round 4 R4-1):
/// both `stable` 1.100.1 and `nightly-2026-12-11` behaved identically.
const ORACLE: &[(&str, &str)] = &[
    ("text,rust", "one doctest ran, failed E0308"),
    ("bash,rust", "one doctest ran, failed E0308"),
    ("text,should_panic", "no doctest ran"),
    ("text,no_run", "no doctest ran"),
    ("text,edition2024", "no doctest ran"),
];

/// The same, for `ignore`: with that token anywhere among a `rust` block's
/// attributes rustdoc reports the block ignored and runs nothing —
/// `mdbook-runnable` does not override it for `mdbook test` (Round 6).
const ORACLE_IGNORE: &[(&str, &str)] = &[
    ("rust,ignore", "one doctest, ignored"),
    ("rust,ignore,mdbook-runnable", "one doctest, ignored"),
];

/// First tokens that are certainly not Rust, so their bodies are skipped —
/// when they are the block's *only* token.
const NON_RUST: &[&str] = &[
    "text", "toml", "json", "yaml", "bash", "sh", "shell", "console", "plain", "diff", "lean",
    "smt2", "markdown", "md",
];

/// The decision for one block.
fn decide(kind: &Kind) -> Decision {
    let Kind::Fenced(info) = kind else {
        return Decision::Compile;
    };
    if info.is_empty() {
        return Decision::Compile;
    }
    let mut tokens = info.split(|c: char| c.is_whitespace() || c == ',');
    match tokens.next() {
        Some("rust") => {
            let rest: Vec<_> = tokens.filter(|t| !t.is_empty()).collect();
            if !rest.iter().all(|t| ALLOWED_RUST_ATTRS.contains(t)) {
                return Decision::Refuse;
            }
            // `ignore` among the tokens is enough for rustdoc, whatever else
            // is there (`ORACLE_IGNORE`).
            if rest.contains(&"ignore") {
                Decision::Ignore
            } else {
                Decision::Compile
            }
        }
        Some(lang) if NON_RUST.contains(&lang) => {
            // A language tags the whole block. Anything after it is a mixed
            // spelling this guard has not verified — and rustdoc compiles
            // some of them (`text,rust`, see [`ORACLE`]) — so refuse, never
            // skip on the first token alone.
            if tokens.all(|t| t.is_empty()) {
                Decision::NotRust
            } else {
                Decision::Refuse
            }
        }
        Some(_) => Decision::Refuse,
        None => Decision::Compile,
    }
}

/// The blocks of `md`, with the decision for each. `Err` names the first
/// refused block.
fn decisions(md: &str, chapter: &str) -> Result<Vec<(usize, Decision, String)>, String> {
    let mut out = Vec::new();
    for block in blocks(md)? {
        let decision = decide(&block.kind);
        if decision == Decision::Refuse {
            let what = match &block.kind {
                Kind::Fenced(info) => format!("info string `{info}`"),
                Kind::Indented => "an indented block".to_string(),
            };
            return Err(format!(
                "{chapter}:{}: code block with {what} is not a spelling this guard has verified; \
                 extend the policy only after checking how `mdbook test` reads it",
                block.line
            ));
        }
        out.push((block.line, decision, block.body));
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// The guard
// ---------------------------------------------------------------------------

/// What rustdoc did with one block: its chapter line and its outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Ok,
    Failed,
    Ignored,
}

/// The doctests rustdoc ran for one chapter.
#[derive(Debug)]
struct RustdocRun {
    /// (chapter line of the block, outcome), in rustdoc's order — which is
    /// completion order, not chapter order.
    tests: Vec<(usize, Outcome)>,
    /// Whether `cargo test --doc` exited successfully.
    passed: bool,
    output: String,
}

/// What `cargo test` did with one block built as a crate.
#[derive(Debug)]
struct CrateRun {
    /// Whether it exited successfully.
    passed: bool,
    /// How many tests passed, summed over the test binaries.
    passed_tests: usize,
    output: String,
}

/// One chapter to check.
struct Chapter<'a> {
    /// Its label in [`EXPECTED`].
    label: &'a str,
    /// Its path relative to the repository root, for messages.
    rel: &'a str,
    text: String,
    /// Its absolute path, for rustdoc — which keeps chapter line numbers.
    path: PathBuf,
    /// The edition its book configures ([`book_edition`]).
    edition: String,
    /// How many blocks the policy must find to compile, when pinned.
    expected: Option<usize>,
}

#[test]
fn every_rust_block_in_the_guarded_chapters_passes_rustdoc() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let Some(root) = source_checkout(manifest) else {
        eprintln!("skipping: the crate is not inside the Karpal source checkout");
        return;
    };
    let deps = book_deps(manifest.parent().unwrap());
    let scratch = Scratch::new(AREA);
    let mut problems = Vec::new();
    for (label, rel) in CHAPTERS {
        let expected = EXPECTED
            .iter()
            .find(|(l, _)| l == label)
            .map(|(_, n)| *n)
            .unwrap_or_else(|| panic!("no expected count for chapter {label}"));
        let chapter = load(&root, label, rel, expected);
        problems.extend(tagged(
            &chapter.edition,
            check_chapter(&chapter, &deps, &scratch),
        ));
        // And once more in the edition the workspace is written in: the
        // dialect a reader's crate uses, which the deployed mdBook cannot
        // express and the book therefore does not configure.
        let workspace = workspace_edition(&root).unwrap_or_else(|e| {
            panic!("cannot tell which edition the workspace is written in: {e}")
        });
        let as_a_reader_writes_it = Chapter {
            label,
            rel,
            text: chapter.text.clone(),
            path: chapter.path.clone(),
            edition: workspace,
            expected: chapter.expected,
        };
        problems.extend(tagged(
            &as_a_reader_writes_it.edition,
            check_chapter(&as_a_reader_writes_it, &deps, &scratch),
        ));
    }
    assert!(
        problems.is_empty(),
        "book examples under rustdoc:\n{}",
        problems.join("\n")
    );
}

/// Each problem tagged with the edition it was found in.
fn tagged(edition: &str, problems: Vec<String>) -> Vec<String> {
    problems
        .into_iter()
        .map(|problem| format!("[edition {edition}] {problem}"))
        .collect()
}

/// The edition the workspace is written in — `[workspace.package] edition`
/// in the root manifest — which is what a reader's crate uses.
fn workspace_edition(root: &Path) -> Result<String, String> {
    let manifest = root.join("Cargo.toml");
    let text =
        std::fs::read_to_string(&manifest).map_err(|e| format!("{}: {e}", manifest.display()))?;
    let value: toml::Value = toml::from_str(&text)
        .map_err(|e| format!("{}: not a valid manifest: {e}", manifest.display()))?;
    match value
        .get("workspace")
        .and_then(|workspace| workspace.get("package"))
        .and_then(|package| package.get("edition"))
    {
        Some(toml::Value::String(edition)) => Ok(edition.clone()),
        Some(other) => Err(format!(
            "{}: `[workspace.package] edition` must be a string; got {other}",
            manifest.display()
        )),
        None => Err(format!(
            "{}: the workspace declares no `[workspace.package] edition`",
            manifest.display()
        )),
    }
}

/// Read a guarded chapter and the edition its book configures for it.
fn load(root: &Path, label: &'static str, rel: &'static str, expected: usize) -> Chapter<'static> {
    let path = root.join(rel);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("the chapter {rel} is missing: {e}"));
    let edition = book_edition(&path)
        .unwrap_or_else(|e| panic!("cannot tell which edition `{rel}` is written in: {e}"));
    Chapter {
        label,
        rel,
        text,
        path,
        edition,
        expected: Some(expected),
    }
}

/// Check one chapter; every string returned is a problem, none is a panic, so
/// one bad chapter neither hides another nor interrupts cleanup.
fn check_chapter(
    chapter: &Chapter<'_>,
    deps: &[(&str, PathBuf)],
    scratch: &Scratch,
) -> Vec<String> {
    let mut problems = Vec::new();
    let blocks = match decisions(&chapter.text, chapter.rel) {
        Ok(blocks) => blocks,
        Err(refused) => return vec![refused],
    };
    let mut compile = Vec::new();
    let mut ignore = Vec::new();
    for (line, decision, _) in &blocks {
        match decision {
            Decision::Compile => compile.push(*line),
            Decision::Ignore => ignore.push(*line),
            Decision::NotRust | Decision::Refuse => {}
        }
    }
    if chapter
        .expected
        .is_some_and(|expected| compile.len() != expected)
    {
        problems.push(format!(
            "{}: {} code blocks to compile, expected {}; extend EXPECTED and read the new example",
            chapter.rel,
            compile.len(),
            chapter.expected.unwrap_or_default()
        ));
    }

    // The tool decides: the chapter, as a crate's documentation, through
    // rustdoc, in the book's edition, with every crate the examples import.
    let run = rustdoc_tests(
        chapter.label,
        &chapter.path,
        &chapter.edition,
        deps,
        scratch,
    );
    // By line: rustdoc's tested lines are exactly the policy's compiled and
    // ignored ones — a block rustdoc tests that the policy did not compile or
    // ignore, or one it did not test that the policy compiled, is a problem.
    let mut rustdoc: Vec<usize> = run.tests.iter().map(|(line, _)| *line).collect();
    rustdoc.sort_unstable();
    let mut policy = compile.clone();
    policy.extend(ignore.iter().copied());
    policy.sort_unstable();
    let mut failures = Vec::new();
    if rustdoc != policy {
        let only_rustdoc: Vec<_> = rustdoc.iter().filter(|l| !policy.contains(l)).collect();
        let only_policy: Vec<_> = policy.iter().filter(|l| !rustdoc.contains(l)).collect();
        failures.push(format!(
            "rustdoc and the policy disagree on which blocks are Rust — \
             rustdoc tests lines {only_rustdoc:?} the policy does not compile or ignore; \
             the policy expects lines {only_policy:?} rustdoc does not test:\n{}",
            run.output
        ));
    }
    for (line, outcome) in &run.tests {
        if compile.contains(line) {
            if *outcome != Outcome::Ok {
                failures.push(format!(
                    "{line}: rustdoc reports {outcome:?} for a block the policy says to compile and run"
                ));
            }
        } else if ignore.contains(line) && *outcome != Outcome::Ignored {
            failures.push(format!(
                "{line}: rustdoc reports {outcome:?} for a block the policy says to ignore"
            ));
        }
    }
    if !run.passed {
        if failures.is_empty() {
            // Failed outside any named test — a dependency that did not build.
            failures.push(format!("rustdoc did not pass:\n{}", run.output));
        } else if !failures[0].contains(&run.output) {
            failures[0].push_str(&format!("\n{}", run.output));
        }
    }
    problems.extend(
        failures
            .into_iter()
            .map(|failure| format!("{}:{failure}", chapter.rel)),
    );

    // What rustdoc cannot run: the law tests a derive generates into a
    // `#[cfg(test)]` module. Built as a crate, they run — only for blocks
    // that the policy compiles (never `rust,ignore` or non-Rust blocks).
    for (line, _, body) in blocks
        .iter()
        .filter(|(_, decision, _)| matches!(decision, Decision::Compile))
    {
        match classify_derive_example(body) {
            DeriveBlock::None => {}
            DeriveBlock::Refuse(reason) => {
                problems.push(format!(
                    "{}:{line}: refused derive-bearing block: {reason}",
                    chapter.rel
                ));
            }
            DeriveBlock::Crate {
                source,
                laws_expected,
            } => {
                let run = crate_tests(
                    chapter.label,
                    *line,
                    &source,
                    &chapter.edition,
                    deps,
                    scratch,
                );
                let laws_ran = run.passed_tests > 0;
                if run.passed && !laws_ran && laws_expected {
                    problems.push(format!(
                        "{}:{line}: no law test ran for the derive example (a `Verify*` derive \
                         generates at least one):\n{}",
                        chapter.rel, run.output
                    ));
                } else if !(run.passed && (laws_ran || !laws_expected)) {
                    problems.push(format!(
                        "{}:{line}: the derive example's generated law tests did not pass as a crate \
                         ({} tests passed, exit {}):\n{}",
                        chapter.rel,
                        run.passed_tests,
                        if run.passed { "success" } else { "failure" },
                        run.output
                    ));
                }
            }
        }
    }
    problems
}

/// The crates the guarded examples import, by path from the workspace root.
fn book_deps(ws: &Path) -> Vec<(&'static str, PathBuf)> {
    [
        "karpal-proof",
        "karpal-core",
        "karpal-algebra",
        "karpal-verify",
        "karpal-diagram",
        "karpal-arrow",
    ]
    .into_iter()
    .map(|name| (name, ws.join(name)))
    .collect()
}

/// Restore rustdoc's hidden lines (`# ` / bare `#`, and `##` → `#`) so a
/// doctest body can be parsed and compiled as a standalone crate.
fn unhide_rustdoc_lines(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    for line in body.split_inclusive('\n') {
        let (content, newline) = match line.strip_suffix("\r\n") {
            Some(c) => (c, "\r\n"),
            None => match line.strip_suffix('\n') {
                Some(c) => (c, "\n"),
                None => (line, ""),
            },
        };
        let trimmed = content.trim_start_matches([' ', '\t']);
        if content.trim() == "#" {
            out.push_str(newline);
        } else if let Some(rest) = trimmed.strip_prefix("# ") {
            out.push_str(rest);
            out.push_str(newline);
        } else if let Some(rest) = trimmed.strip_prefix("##") {
            out.push('#');
            out.push_str(rest);
            out.push_str(newline);
        } else {
            out.push_str(content);
            out.push_str(newline);
        }
    }
    out
}

/// Classification of a compiled Rust block for generated-law crate testing.
enum DeriveBlock {
    /// No derive at module scope.
    None,
    /// Valid crate `lib.rs` source with a derive at module scope: build it and
    /// run its unit tests. `laws_expected` says a `Verify*` macro was
    /// recognized among the derives, so at least one generated law test must
    /// run.
    Crate { source: String, laws_expected: bool },
    /// A placement or spelling whose generated law tests could not be run —
    /// fail closed.
    Refuse(String),
}

/// Classify a block for derive law testing.
///
/// Unhides rustdoc lines first, then traverses the full parsed AST with
/// `syn::visit::Visit` (`syn::File`, or `syn::Block` when the block has
/// top-level statements).
///
/// **Which blocks are built does not depend on names (Round 12).** Any
/// `derive` attribute — plain or under `cfg_attr` — on an item at module scope
/// makes the block a crate whose `#[cfg(test)]` tests run. Recognizing
/// *whether* a `Verify*` macro is among the derives only decides whether law
/// tests are *required*: a `Verify` prefix, or a local import rename reachable
/// from one through any chain of renames (to a fixed point), with `r#`
/// normalized. A name that resolution cannot follow still gets its generated
/// tests executed. Fail closed: a `Verify*` derive nested in a function,
/// block, or expression; any derive nested in a block whose text mentions
/// `Verify`; a macro invocation mentioning `Verify`; or an unparseable block
/// mentioning `Verify` is refused (Rounds 8–12).
fn classify_derive_example(body: &str) -> DeriveBlock {
    use syn::visit::Visit;

    let source = unhide_rustdoc_lines(body);
    if let Ok(file) = syn::parse_file(&source) {
        let mut renames = CollectRenames::default();
        renames.visit_file(&file);
        let names = verify_names(&renames.edges);
        let mut visitor = DeriveVisitor::new(&names, source.contains("Verify"));
        visitor.visit_file(&file);
        if let Some(reason) = visitor.refusal() {
            return DeriveBlock::Refuse(reason);
        }
        return if visitor.found_module_derive {
            DeriveBlock::Crate {
                source,
                laws_expected: visitor.found_module_verify,
            }
        } else {
            DeriveBlock::None
        };
    }
    if let Ok(block) = syn::parse_str::<syn::Block>(&format!("{{ {source} }}")) {
        let mut renames = CollectRenames::default();
        renames.visit_block(&block);
        let names = verify_names(&renames.edges);
        let mut visitor = DeriveVisitor::new(&names, source.contains("Verify"));
        visitor.visit_block(&block);
        if let Some(reason) = visitor.refusal() {
            return DeriveBlock::Refuse(reason);
        }
        return DeriveBlock::None;
    }
    if source.contains("Verify") {
        DeriveBlock::Refuse(
            "block mentions `Verify` but could not be parsed as a Rust file or doctest body"
                .to_string(),
        )
    } else {
        DeriveBlock::None
    }
}

/// Whether a block has a `Verify*` derive at module scope (used by test
/// helpers).
fn is_law_example(body: &str) -> bool {
    matches!(
        classify_derive_example(body),
        DeriveBlock::Crate {
            laws_expected: true,
            ..
        }
    )
}

/// An identifier as rustc resolves it: `r#VerifyMonoid` and `VerifyMonoid`
/// are one name (Round 12 R12-2).
fn plain_name(ident: &syn::Ident) -> String {
    use syn::ext::IdentExt;
    ident.unraw().to_string()
}

/// Every `use ... as ...` in the block as an edge from the imported name to
/// the local name, both with `r#` removed.
#[derive(Default)]
struct CollectRenames {
    edges: Vec<(String, String)>,
}

impl syn::visit::Visit<'_> for CollectRenames {
    fn visit_use_rename(&mut self, rename: &syn::UseRename) {
        let local = plain_name(&rename.rename);
        if local != "_" {
            self.edges.push((plain_name(&rename.ident), local));
        }
        syn::visit::visit_use_rename(self, rename);
    }
}

/// The local names a `Verify*` macro takes in this block: every rename whose
/// source is a `Verify*` name or itself such a rename, to a fixed point — so
/// `VerifyMonoid as First` followed by `First as Check` both count, in either
/// order. Scope-blind, hence an over-approximation: a name counted here that
/// is not a `Verify*` macro only makes law tests be required, and the crate
/// build then reports the truth.
fn verify_names(edges: &[(String, String)]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    loop {
        let before = names.len();
        for (from, to) in edges {
            let known = from.starts_with("Verify") || names.iter().any(|name| name == from);
            if known && !names.iter().any(|name| name == to) {
                names.push(to.clone());
            }
        }
        if names.len() == before {
            return names;
        }
    }
}

/// The macro names a `derive(...)` attribute lists, following `cfg_attr`.
/// Empty when the attribute derives nothing.
fn derive_names(attr: &syn::Attribute) -> Vec<String> {
    let mut names = Vec::new();
    collect_derive_names(&attr.meta, &mut names);
    names
}

fn collect_derive_names(meta: &syn::Meta, names: &mut Vec<String>) {
    let syn::Meta::List(list) = meta else {
        return;
    };
    if list.path.is_ident("derive") {
        let _ = list.parse_nested_meta(|nested| {
            if let Some(segment) = nested.path.segments.last() {
                names.push(plain_name(&segment.ident));
            }
            Ok(())
        });
    } else if list.path.is_ident("cfg_attr") {
        // `cfg_attr(predicate, attr1, attr2, ...)`: the predicate first.
        if let Ok(metas) = list.parse_args_with(
            syn::punctuated::Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated,
        ) {
            for meta in metas.iter().skip(1) {
                collect_derive_names(meta, names);
            }
        }
    }
}

fn is_verify_name(name: &str, names: &[String]) -> bool {
    name.starts_with("Verify") || names.iter().any(|known| known == name)
}

struct DeriveVisitor<'a> {
    names: &'a [String],
    text_mentions_verify: bool,
    nested_depth: usize,
    found_module_derive: bool,
    found_module_verify: bool,
    found_nested_derive: bool,
    found_nested_verify: bool,
    found_macro_with_verify: bool,
}

impl<'a> DeriveVisitor<'a> {
    fn new(names: &'a [String], text_mentions_verify: bool) -> Self {
        Self {
            names,
            text_mentions_verify,
            nested_depth: 0,
            found_module_derive: false,
            found_module_verify: false,
            found_nested_derive: false,
            found_nested_verify: false,
            found_macro_with_verify: false,
        }
    }

    /// Why this block's generated law tests cannot be run, if they cannot.
    fn refusal(&self) -> Option<String> {
        if self.found_nested_verify {
            Some(
                "a `Verify*` derive is nested inside a function, expression, or macro; move it \
                 to module scope so its generated #[cfg(test)] law tests can run as a crate"
                    .to_string(),
            )
        } else if self.found_nested_derive && self.text_mentions_verify {
            Some(
                "a derive nested inside a function, expression, or macro may be a `Verify*` \
                 macro under a name the guard cannot follow, and the block mentions `Verify`; \
                 move it to module scope so its generated #[cfg(test)] law tests can run as a \
                 crate"
                    .to_string(),
            )
        } else if self.found_macro_with_verify {
            Some(
                "a macro invocation mentions `Verify`; the law tests it may generate cannot be \
                 found and run"
                    .to_string(),
            )
        } else {
            None
        }
    }
}

impl syn::visit::Visit<'_> for DeriveVisitor<'_> {
    fn visit_attribute(&mut self, attr: &syn::Attribute) {
        let names = derive_names(attr);
        if !names.is_empty() {
            let is_verify = names.iter().any(|name| is_verify_name(name, self.names));
            if self.nested_depth == 0 {
                self.found_module_derive = true;
                self.found_module_verify |= is_verify;
            } else {
                self.found_nested_derive = true;
                self.found_nested_verify |= is_verify;
            }
        }
        syn::visit::visit_attribute(self, attr);
    }

    fn visit_block(&mut self, block: &syn::Block) {
        self.nested_depth += 1;
        syn::visit::visit_block(self, block);
        self.nested_depth -= 1;
    }

    fn visit_expr(&mut self, expr: &syn::Expr) {
        self.nested_depth += 1;
        syn::visit::visit_expr(self, expr);
        self.nested_depth -= 1;
    }

    fn visit_macro(&mut self, mac: &syn::Macro) {
        let tokens = mac.tokens.to_string();
        if tokens.contains("Verify") || self.names.iter().any(|name| tokens.contains(name.as_str()))
        {
            self.found_macro_with_verify = true;
        }
        syn::visit::visit_macro(self, mac);
    }
}

/// The edition `mdbook test` would give this chapter's doctests: the one its
/// book configures, under `[rust] edition` in the nearest `book.toml`; when
/// the book configures none, mdBook passes no `--edition` and rustdoc assumes
/// 2015 (mdBook 0.4.40, read off rustdoc's own stderr). The chapter must lie
/// under the book's `src`, or it is not clear which book it belongs to.
fn book_edition(chapter: &Path) -> Result<String, String> {
    let root = chapter
        .ancestors()
        .skip(1)
        .find(|dir| dir.join("book.toml").is_file())
        .ok_or_else(|| format!("no book.toml at or above {}", chapter.display()))?;
    let config = root.join("book.toml");
    let text =
        std::fs::read_to_string(&config).map_err(|e| format!("{}: {e}", config.display()))?;
    let value: toml::Value = toml::from_str(&text).map_err(|e| {
        format!(
            "{}: not a valid mdBook configuration: {e}",
            config.display()
        )
    })?;
    let src = value
        .get("book")
        .and_then(|book| book.get("src"))
        .and_then(toml::Value::as_str)
        .unwrap_or("src");
    if !chapter.starts_with(root.join(src)) {
        return Err(format!(
            "{} is not under `{}` (`[book] src` of {})",
            chapter.display(),
            root.join(src).display(),
            config.display()
        ));
    }
    match value.get("rust").and_then(|rust| rust.get("edition")) {
        None => Ok("2015".to_string()),
        Some(toml::Value::String(edition)) => Ok(edition.clone()),
        Some(other) => Err(format!(
            "{}: `[rust] edition` must be a string, as mdBook reads it; got {other}",
            config.display()
        )),
    }
}

/// Run `chapter` through rustdoc: a throwaway crate whose entire documentation
/// is the chapter file (`#![doc = include_str!(…)]`, which keeps chapter line
/// numbers in rustdoc's test names), written in `edition`, depending on
/// `deps`, tested with `cargo test --doc`. That is what `mdbook test` does,
/// minus mdBook's preprocessors, which these books do not configure.
fn rustdoc_tests(
    label: &str,
    chapter: &Path,
    edition: &str,
    deps: &[(&str, PathBuf)],
    scratch: &Scratch,
) -> RustdocRun {
    // The package's name carries the hash of the chapter too, since that is
    // what rustdoc reads (`common`: a name determines a build).
    let dir = scratch.package(
        label,
        &format!("karpal-book-{label}"),
        edition,
        deps,
        &[],
        &format!("#![doc = include_str!({:?})]\n", chapter),
        &std::fs::read_to_string(chapter).unwrap_or_default(),
    );
    let finished = scratch.cargo(&dir, &["test", "--offline", "--doc"]);
    let output = finished.output();
    let mut tests = Vec::new();
    for line in output.lines() {
        let Some(rest) = line.strip_prefix("test ") else {
            continue;
        };
        let Some((head, verdict)) = rest.rsplit_once(" ... ") else {
            continue;
        };
        let Some((_, at)) = head.rsplit_once("(line ") else {
            continue;
        };
        // `no_run` tests are named `… (line N) - compile`.
        let number: String = at.chars().take_while(char::is_ascii_digit).collect();
        let Ok(number) = number.parse::<usize>() else {
            continue;
        };
        let outcome = match verdict.trim() {
            "ok" => Outcome::Ok,
            "FAILED" => Outcome::Failed,
            "ignored" => Outcome::Ignored,
            _ => continue,
        };
        tests.push((number, outcome));
    }
    if tests.is_empty() && !output.contains("running 0 tests") {
        panic!("could not read rustdoc's test lines from its output:\n{output}");
    }
    RustdocRun {
        tests,
        passed: finished.success,
        output,
    }
}

/// Build `body` as the root of a real package and test it with `cargo test`:
/// the `#[cfg(test)]` law tests a derive generates compile and run here.
fn crate_tests(
    label: &str,
    line: usize,
    body: &str,
    edition: &str,
    deps: &[(&str, PathBuf)],
    scratch: &Scratch,
) -> CrateRun {
    let dir = scratch.package(
        &format!("{label}-derive-{line}"),
        &format!("karpal-book-{label}-derive-{line}"),
        edition,
        deps,
        &[("proptest", "1")],
        body,
        "",
    );
    let finished = scratch.cargo(&dir, &["test", "--offline", "--lib"]);
    let output = finished.output();
    let passed_tests = output
        .lines()
        .filter_map(|line| line.strip_prefix("test result: ok. "))
        .filter_map(|rest| rest.split(' ').next())
        .filter_map(|count| count.parse::<usize>().ok())
        .sum();
    CrateRun {
        passed: finished.success,
        passed_tests,
        output,
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// The repository root: the first ancestor of the crate that contains the
/// English chapter, or `None` when the crate is published or vendored.
fn source_checkout(manifest: &Path) -> Option<PathBuf> {
    manifest
        .ancestors()
        .find_map(|dir| dir.join(CHAPTERS[0].1).is_file().then(|| dir.to_path_buf()))
}

// ---------------------------------------------------------------------------
// Fixtures for the oracle tests
// ---------------------------------------------------------------------------

/// `md` under a two-line title, written as `chapter.md` in `scratch`: a
/// chapter with no dependencies, whose fences are at body line plus two.
fn oracle_chapter(scratch: &Scratch, md: &str, edition: &str) -> Chapter<'static> {
    let path = scratch.dir.join("chapter.md");
    let text = format!("# t\n\n{md}\n");
    std::fs::write(&path, &text).unwrap();
    Chapter {
        label: "oracle",
        rel: "chapter.md",
        text,
        path,
        edition: edition.to_string(),
        expected: None,
    }
}

fn fence(info: &str, body: &str) -> String {
    format!("```{info}\n{body}\n```")
}

mod policy {
    use super::*;

    fn compiled(md: &str) -> Vec<usize> {
        decisions(md, "chapter.md")
            .expect("no block is refused")
            .into_iter()
            .filter(|(_, d, _)| *d == Decision::Compile)
            .map(|(line, _, _)| line)
            .collect()
    }

    #[test]
    fn top_level_fence() {
        assert_eq!(compiled("```rust\nlet x = 1;\n```\n"), vec![1]);
    }

    #[test]
    fn tilde_fence() {
        assert_eq!(compiled("~~~rust\nlet x = 1;\n~~~\n"), vec![1]);
    }

    #[test]
    fn fence_in_a_list_item() {
        assert_eq!(compiled("- ```rust\n  let x = 1;\n  ```\n"), vec![1]);
    }

    #[test]
    fn fence_in_a_block_quote() {
        assert_eq!(compiled("> ```rust\n> let x = 1;\n> ```\n"), vec![1]);
    }

    #[test]
    fn unlabelled_fence_is_rust() {
        assert_eq!(compiled("```\nlet x = 1;\n```\n"), vec![1]);
    }

    #[test]
    fn indented_block_is_rust() {
        assert_eq!(compiled("prose\n\n    let x = 1;\n\nmore\n"), vec![3]);
    }

    #[test]
    fn leading_spaces_before_backticks() {
        assert_eq!(compiled("   ``` rust\nlet x = 1;\n   ```\n"), vec![1]);
    }

    #[test]
    fn trailing_spaces_in_info_string() {
        assert_eq!(compiled("```rust  \nlet x = 1;\n```\n"), vec![1]);
    }

    #[test]
    fn no_run_compiles() {
        assert_eq!(compiled("```rust,no_run\nlet x = 1;\n```\n"), vec![1]);
    }

    #[test]
    fn ignore_is_ignored_whatever_else_is_there() {
        for (info, _) in ORACLE_IGNORE {
            let d = decisions(&format!("```{info}\nlet x = 1;\n```\n"), "c.md").unwrap();
            assert_eq!(d.len(), 1);
            assert_eq!(d[0].1, Decision::Ignore, "{info}");
        }
    }

    #[test]
    fn non_rust_language_is_not_rust() {
        let d = decisions("```text\nnot rust\n```\n", "c.md").unwrap();
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].1, Decision::NotRust);
        assert_eq!(compiled("```text\nnot rust\n```\n"), Vec::<usize>::new());
    }

    #[test]
    fn a_non_rust_language_must_be_the_only_token() {
        // Round 4 R4-1: `text,rust` was skipped on its first token although
        // rustdoc compiles it (ORACLE). A language tag owns the whole info
        // string; anything after it is refused, never skipped.
        for (info, _) in ORACLE {
            let md = format!("```{info}\nlet bad: () = 123;\n```\n");
            let err = decisions(&md, "c.md").expect_err(info);
            assert!(err.contains("c.md:1"), "{info}: {err}");
        }
        assert!(decisions("```rust,text\nlet x = 1;\n```\n", "c.md").is_err());
        // empty separators leave no token, as in rustdoc's tokenizer
        assert_eq!(compiled("```text,\nnot rust\n```\n"), Vec::<usize>::new());
        assert_eq!(compiled("```text,,\nnot rust\n```\n"), Vec::<usize>::new());
    }

    #[test]
    fn unverified_spellings_are_refused_by_name() {
        for md in [
            "``` {.rust}\nlet x = 1;\n```\n",
            "```rust,compile_fail\nlet x = 1;\n```\n",
            "```python\nx = 1\n```\n",
            "```rust,key=value\nlet x = 1;\n```\n",
        ] {
            let err = decisions(md, "c.md").expect_err(md);
            assert!(err.contains("c.md:1"), "{md}: {err}");
        }
    }
}

// ---------------------------------------------------------------------------
// The adapter and the by-line check, pinned against rustdoc on
// dependency-free chapters (Round 5 R5-1: a hand-written wrapper rejected a
// legal `?`-returning body; Round 6 R6-1, R6-2, R6-4). `run` asks rustdoc what
// it did with a chapter; `problems` runs the whole guard over one.
// ---------------------------------------------------------------------------

mod rustdoc_oracle {
    use super::*;

    fn run(md: &str) -> RustdocRun {
        let scratch = Scratch::new(AREA);
        rustdoc_tests(
            "oracle",
            &oracle_chapter(&scratch, md, "2021").path,
            "2021",
            &[],
            &scratch,
        )
    }

    fn problems(md: &str, edition: &str) -> Vec<String> {
        let scratch = Scratch::new(AREA);
        check_chapter(&oracle_chapter(&scratch, md, edition), &[], &scratch)
    }

    fn sorted(mut tests: Vec<(usize, Outcome)>) -> Vec<(usize, Outcome)> {
        tests.sort_by_key(|(line, _)| *line);
        tests
    }

    // --- what rustdoc does with a body ------------------------------------

    #[test]
    fn a_question_mark_body_with_a_result_tail_passes() {
        // The R5-1 body: rustdoc wraps it in a `Result`-returning main.
        let r = run(&fence(
            "rust",
            "let x: Result<(), std::io::Error> = Ok(());\nx?;\nOk::<(), std::io::Error>(())",
        ));
        assert!(r.passed, "{}", r.output);
        assert_eq!(sorted(r.tests), vec![(3, Outcome::Ok)]);
    }

    #[test]
    fn an_explicit_main_is_used_as_is() {
        let r = run(&fence(
            "rust",
            "fn main() -> Result<(), std::io::Error> { Ok(()) }",
        ));
        assert!(r.passed, "{}", r.output);
        assert_eq!(sorted(r.tests), vec![(3, Outcome::Ok)]);
    }

    #[test]
    fn hidden_lines_are_restored_by_rustdoc() {
        let r = run(&fence(
            "rust",
            "# fn helper() -> i32 { 1 }\nassert_eq!(helper(), 1);",
        ));
        assert!(r.passed, "{}", r.output);
        assert_eq!(sorted(r.tests), vec![(3, Outcome::Ok)]);
    }

    #[test]
    fn ignore_is_ignored() {
        let r = run(&fence("rust,ignore", "let bad: () = 123;"));
        assert!(r.passed, "{}", r.output);
        assert_eq!(sorted(r.tests), vec![(3, Outcome::Ignored)]);
    }

    #[test]
    fn no_run_is_compiled_and_not_run() {
        let r = run(&fence("rust,no_run", "fn main() { panic!() }"));
        assert!(r.passed, "{}", r.output);
        assert_eq!(sorted(r.tests), vec![(3, Outcome::Ok)]);
    }

    #[test]
    fn an_unlabelled_fence_is_rust_and_text_is_not() {
        assert_eq!(
            sorted(run(&fence("", "let x = 1;")).tests),
            vec![(3, Outcome::Ok)]
        );
        let r = run(&fence("text", "let bad: () = 123;"));
        assert!(r.passed, "{}", r.output);
        assert!(r.tests.is_empty(), "{}", r.output);
    }

    #[test]
    fn the_examples_are_run_not_only_compiled() {
        let r = run(&fence("rust", "assert_eq!(1, 2);"));
        assert!(!r.passed, "{}", r.output);
        assert_eq!(sorted(r.tests), vec![(3, Outcome::Failed)]);
    }

    #[test]
    fn the_line_in_rustdoc_s_name_is_the_chapter_line() {
        // `oracle_chapter` adds a two-line title, so these fences open at
        // chapter lines 5 and 9. rustdoc lists tests in completion order.
        let r = run("# h\n\n```rust\nlet a = 1;\n```\n\n```rust\nlet bad: () = 123;\n```\n");
        assert_eq!(
            sorted(r.tests),
            vec![(5, Outcome::Ok), (9, Outcome::Failed)]
        );
    }

    #[test]
    fn ignore_wins_over_mdbook_runnable() {
        // The policy once read `mdbook-runnable` as overriding `ignore`. For
        // `mdbook test` — rustdoc — it does not (`ORACLE`).
        let r = run(&fence("rust,ignore,mdbook-runnable", "let bad: () = 123;"));
        assert!(r.passed, "{}", r.output);
        assert_eq!(sorted(r.tests), vec![(3, Outcome::Ignored)]);
    }

    // --- the by-line check ------------------------------------------------

    #[test]
    fn compiled_ignored_and_non_rust_blocks_agree_in_one_chapter() {
        // Round 6 R6-1: a `text` block is not a test rustdoc skipped; it is
        // no test at all, and must not be demanded of rustdoc.
        let problems = problems(
            &format!(
                "{}\n\n{}\n\n{}",
                fence("rust", "assert_eq!(1, 1);"),
                fence("rust,ignore", "let bad: () = 123;"),
                fence("text", "This is not Rust."),
            ),
            "2021",
        );
        assert!(problems.is_empty(), "{problems:#?}");
    }

    #[test]
    fn a_failing_assertion_is_reported_by_its_chapter_line() {
        let problems = problems(&fence("rust", "assert_eq!(1, 2);"), "2021");
        assert_eq!(problems.len(), 1, "{problems:#?}");
        assert!(problems[0].contains("chapter.md:3:"), "{problems:#?}");
        assert!(problems[0].contains("Failed"), "{problems:#?}");
    }

    #[test]
    fn a_block_rustdoc_does_not_see_is_a_disagreement() {
        // pulldown-cmark splits on non-ASCII whitespace; rustdoc does not, so
        // for rustdoc `rust<NBSP>no_run` is one unknown language. The policy
        // compiles it; the guard must say so rather than pass.
        let problems = problems("```rust\u{a0}no_run\nassert_eq!(1, 2);\n```\n", "2021");
        assert!(
            problems.iter().any(|p| p.contains("disagree")),
            "{problems:#?}"
        );
    }

    #[test]
    fn a_refused_block_is_one_problem_and_nothing_is_run() {
        let scratch = Scratch::new(AREA);
        let chapter = oracle_chapter(
            &scratch,
            &format!(
                "{}\n\n{}",
                fence("rust", "assert_eq!(1, 2);"),
                fence("rust,compile_fail", "fn f() {}")
            ),
            "2021",
        );
        let problems = check_chapter(&chapter, &[], &scratch);
        assert_eq!(problems.len(), 1, "{problems:#?}");
        assert!(problems[0].contains("`rust,compile_fail`"), "{problems:#?}");
        assert!(problems[0].contains("chapter.md:7"), "{problems:#?}");
        // Nothing was handed to rustdoc: no package was written.
        let written: Vec<_> = std::fs::read_dir(&scratch.dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(
            written,
            vec![std::ffi::OsString::from("chapter.md")],
            "the guard wrote a package for a refused chapter"
        );
    }

    #[test]
    fn the_count_of_blocks_to_compile_is_checked() {
        let scratch = Scratch::new(AREA);
        let mut chapter = oracle_chapter(
            &scratch,
            &format!(
                "{}\n\n{}",
                fence("rust", "let a = 1;"),
                fence("rust", "let b = 2;")
            ),
            "2021",
        );
        chapter.expected = Some(1);
        let problems = check_chapter(&chapter, &[], &scratch);
        assert!(
            problems
                .iter()
                .any(|p| p.contains("2 code blocks to compile, expected 1")),
            "{problems:#?}"
        );
    }

    // --- the edition ------------------------------------------------------

    #[test]
    fn without_a_configured_edition_examples_are_rust_2015() {
        // mdBook passes no `--edition` when the book configures none, and
        // `async fn` is not Rust 2015.
        let body = fence("rust", "async fn demo() {}");
        let at_2015 = problems(&body, "2015");
        assert_eq!(at_2015.len(), 1, "{at_2015:#?}");
        assert!(at_2015[0].contains("E0670"), "{at_2015:#?}");
        assert!(problems(&body, "2018").is_empty());
        assert!(problems(&body, "2024").is_empty());
    }

    #[test]
    fn the_workspace_edition_catches_what_the_book_s_cannot_express() {
        // `gen` is a keyword in Rust 2024 and an identifier before it: valid
        // where the deployed mdBook runs the book, wrong in a reader's crate.
        let body = fence("rust", "let gen = 1;");
        assert_eq!(problems(&body, "2021"), Vec::<String>::new());
        let at_2024 = problems(&body, "2024");
        assert_eq!(at_2024.len(), 1, "{at_2024:#?}");
        assert!(at_2024[0].contains("keyword"), "{at_2024:#?}");
    }

    #[test]
    fn the_edition_comes_from_the_book_configuration() {
        let scratch = Scratch::new(AREA);
        let book = |name: &str, config: &str, chapter: &str| {
            let root = scratch.dir.join(name);
            std::fs::create_dir_all(root.join("src")).unwrap();
            std::fs::write(root.join("book.toml"), config).unwrap();
            std::fs::write(root.join(chapter), "# c\n").unwrap();
            root.join(chapter)
        };
        assert_eq!(
            book_edition(&book("none", "[book]\nsrc = \"src\"\n", "src/ch.md")).unwrap(),
            "2015"
        );
        assert_eq!(
            book_edition(&book(
                "configured",
                "[book]\nsrc = \"src\"\n\n[rust]\nedition = \"2021\"\n",
                "src/ch.md"
            ))
            .unwrap(),
            "2021"
        );
        // mdBook reads the edition as a string; so must the guard.
        let not_a_string = book_edition(&book(
            "integer",
            "[book]\nsrc = \"src\"\n\n[rust]\nedition = 2024\n",
            "src/ch.md",
        ))
        .unwrap_err();
        assert!(not_a_string.contains("must be a string"), "{not_a_string}");
        // A chapter outside the book's `src` belongs to no book this guard can name.
        let outside =
            book_edition(&book("elsewhere", "[book]\nsrc = \"other\"\n", "src/ch.md")).unwrap_err();
        assert!(outside.contains("is not under"), "{outside}");
        // `src` defaults to `src`, as in mdBook.
        assert_eq!(
            book_edition(&book("default_src", "[book]\ntitle = \"t\"\n", "src/ch.md")).unwrap(),
            "2015"
        );
        // No book at all above the chapter (a relative path resolves against
        // the crate directory, which has no book.toml).
        let no_book = book_edition(Path::new("nowhere/ch.md")).unwrap_err();
        assert!(no_book.starts_with("no book.toml at or above"), "{no_book}");
    }
}

// ---------------------------------------------------------------------------
// The book's derive example, as a crate (Round 6 R6-5). rustdoc runs a block's
// own statements but never the law tests a `Verify*` derive generates into a
// `#[cfg(test)]` module; the guard builds every block with a module-scope
// derive as a real crate and tests it. Pinned on the example itself, with its
// identity made wrong, and on the spellings and placements Rounds 7–12 showed
// a name-based detector must not depend on: multiline and `cfg_attr` derives,
// hidden lines, import renames and chains of them, raw identifiers, and
// derives nested in functions, expressions, and macro calls.
// ---------------------------------------------------------------------------

mod derive_oracle {
    use super::*;

    #[test]
    fn the_workspace_edition_is_read_from_the_root_manifest() {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
        let Some(root) = source_checkout(manifest) else {
            eprintln!("skipping: the crate is not inside the Karpal source checkout");
            return;
        };
        let edition = workspace_edition(&root).unwrap();
        assert!(
            edition == "2021" || edition == "2024",
            "an edition the book guard's oracle bodies know: {edition}"
        );
    }

    /// The first block of the English `proof-verification` chapter that
    /// derives a `Verify*` macro: (chapter line, body). `None` outside the
    /// source checkout.
    fn derive_block() -> Option<(usize, String)> {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
        let root = source_checkout(manifest)?;
        let text = std::fs::read_to_string(root.join(CHAPTERS[0].1)).unwrap();
        decisions(&text, CHAPTERS[0].1)
            .unwrap()
            .into_iter()
            .find(|(_, _, body)| is_law_example(body))
            .map(|(line, _, body)| (line, body))
    }

    fn problems_for(body: &str) -> Vec<String> {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
        let deps = book_deps(manifest.parent().unwrap());
        let scratch = Scratch::new(AREA);
        check_chapter(
            &oracle_chapter(&scratch, &fence("rust", body), "2021"),
            &deps,
            &scratch,
        )
    }

    #[test]
    fn the_books_derive_example_passes_as_a_crate() {
        let Some((line, body)) = derive_block() else {
            eprintln!("skipping: the crate is not inside the Karpal source checkout");
            return;
        };
        let problems = problems_for(&body);
        assert!(
            problems.is_empty(),
            "the block at line {line}: {problems:#?}"
        );
    }

    #[test]
    fn a_wrong_identity_in_the_derive_example_fails_the_generated_law_tests() {
        let Some((line, body)) = derive_block() else {
            eprintln!("skipping: the crate is not inside the Karpal source checkout");
            return;
        };
        // The reviewer's mutation: `Monoid::empty` returns the identity 1.
        assert!(
            body.contains("SumI32(0)") && !body.contains("SumI32(1)"),
            "the example at line {line} no longer has `SumI32(0)` as its identity; update this oracle"
        );
        let problems = problems_for(&body.replace("SumI32(0)", "SumI32(1)"));
        assert!(
            problems
                .iter()
                .any(|p| p.contains("chapter.md:3:")
                    && p.contains("generated law tests did not pass")),
            "{problems:#?}"
        );
    }

    #[test]
    fn multiline_and_leading_attribute_derives_are_detected_and_fail_on_false_laws() {
        let broken = |header: &str| {
            format!(
                r#"use karpal_core::Semigroup;
use karpal_proof_derive::VerifySemigroup;

{header}
pub struct SubI32(pub i32);

impl Semigroup for SubI32 {{
    fn combine(self, other: Self) -> Self {{
        SubI32(self.0.wrapping_sub(other.0))
    }}
}}"#
            )
        };
        let multiline =
            broken("#[derive(\n    Debug, Clone, PartialEq, Eq,\n    VerifySemigroup,\n)]");
        let leading =
            broken("#[allow(dead_code)] #[derive(Debug, Clone, PartialEq, Eq, VerifySemigroup)]");
        for (label, body) in [("multiline", multiline), ("leading", leading)] {
            assert!(is_law_example(&body), "{label} must be detected");
            let problems = problems_for(&body);
            assert!(
                problems.iter().any(|p| p.contains("chapter.md:3:")
                    && p.contains("generated law tests did not pass")),
                "{label}: {problems:#?}"
            );
        }
    }

    #[test]
    fn ignored_and_non_rust_derive_blocks_are_not_executed_as_crates() {
        let Some((_, body)) = derive_block() else {
            eprintln!("skipping: the crate is not inside the Karpal source checkout");
            return;
        };
        let broken = body.replace("SumI32(0)", "SumI32(1)");
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
        let deps = book_deps(manifest.parent().unwrap());
        let scratch = Scratch::new(AREA);
        for info in ["rust,ignore", "text"] {
            let problems = check_chapter(
                &oracle_chapter(&scratch, &fence(info, &broken), "2021"),
                &deps,
                &scratch,
            );
            assert!(problems.is_empty(), "{info}: {problems:#?}");
        }
    }

    #[test]
    fn hidden_rustdoc_lines_in_a_derive_example_are_restored_for_crate_tests() {
        let Some((_, body)) = derive_block() else {
            eprintln!("skipping: the crate is not inside the Karpal source checkout");
            return;
        };
        let hidden = body.replace(
            "use karpal_core::{Monoid, Semigroup};",
            "# use karpal_core::{Monoid, Semigroup};",
        );
        assert_ne!(hidden, body);
        let problems = problems_for(&hidden);
        assert!(problems.is_empty(), "{problems:#?}");
        // Escaped `##` becomes a literal `#`.
        assert_eq!(
            unhide_rustdoc_lines("##[allow(dead_code)]\n# use a::b;\n#\nfn f() {}\n"),
            "#[allow(dead_code)]\nuse a::b;\n\nfn f() {}\n"
        );
    }

    /// The book's derive attribute, exactly as the chapter spells it.
    const BOOK_DERIVE: &str =
        "#[derive(Clone, Debug, PartialEq, Eq, VerifySemigroup, VerifyMonoid)]";

    #[test]
    fn cfg_attr_derive_is_detected_and_fails_on_false_laws() {
        let Some((_, body)) = derive_block() else {
            eprintln!("skipping: the crate is not inside the Karpal source checkout");
            return;
        };
        for conditional in [
            "#[derive(Clone, Debug, PartialEq, Eq)]\n#[cfg_attr(all(), derive(VerifySemigroup, VerifyMonoid))]",
            "#[derive(Clone, Debug, PartialEq, Eq)]\n#[cfg_attr(all(), cfg_attr(all(), derive(VerifySemigroup, VerifyMonoid)))]",
        ] {
            let wrong = body
                .replace("SumI32(0)", "SumI32(1)")
                .replace(BOOK_DERIVE, conditional);
            assert!(wrong.contains("cfg_attr"), "the substitution did not take");
            assert!(is_law_example(&wrong), "{conditional}");
            let problems = problems_for(&wrong);
            assert!(
                problems.iter().any(|p| p.contains("chapter.md:3:")
                    && p.contains("generated law tests did not pass")),
                "{conditional}: {problems:#?}"
            );
            // The same spelling with the true identity passes.
            let right = body.replace(BOOK_DERIVE, conditional);
            assert!(right.contains("cfg_attr"), "the substitution did not take");
            assert!(problems_for(&right).is_empty(), "{conditional}");
        }
    }

    #[test]
    fn an_unparseable_block_mentioning_verify_is_refused_not_skipped() {
        // Malformed derive attribute: neither a crate file nor a doctest body.
        let broken = "use karpal_proof::VerifyMonoid;\n#[derive(VerifyMonoid]\nstruct S;";
        assert!(matches!(
            classify_derive_example(broken),
            DeriveBlock::Refuse(_)
        ));
        let problems = problems_for(broken);
        assert!(
            problems
                .iter()
                .any(|p| p.contains("chapter.md:3:") && p.contains("refused derive-bearing block")),
            "{problems:#?}"
        );
        // Unparseable, but no `Verify` in sight: rustdoc's own diagnostic is
        // the report; nothing is refused here.
        assert!(matches!(
            classify_derive_example("let x = ;"),
            DeriveBlock::None
        ));
    }

    #[test]
    fn mixed_item_and_statement_derive_block_is_refused() {
        let Some((_, body)) = derive_block() else {
            eprintln!("skipping: the crate is not inside the Karpal source checkout");
            return;
        };
        let wrong = format!(
            "{}\nlet _unused = 1;\n",
            body.replace("SumI32(0)", "SumI32(1)")
        );
        assert!(matches!(
            classify_derive_example(&wrong),
            DeriveBlock::Refuse(_)
        ));
        let problems = problems_for(&wrong);
        assert!(
            problems
                .iter()
                .any(|p| p.contains("chapter.md:3:") && p.contains("refused derive-bearing block")),
            "{problems:#?}"
        );
    }

    #[test]
    fn function_scoped_derive_is_refused() {
        let Some((_, body)) = derive_block() else {
            eprintln!("skipping: the crate is not inside the Karpal source checkout");
            return;
        };
        let broken = body.replace("SumI32(0)", "SumI32(1)");
        for (label, wrapped) in [
            ("fn_main", format!("fn main() {{\n{broken}\n}}\n")),
            (
                "parenthesized",
                format!("fn main() {{ let _ = ({{\n{broken}\n}}); }}\n"),
            ),
            ("doctest_body", format!("let _ = {{\n{broken}\n}};\n")),
            (
                "call_argument",
                format!("fn main() {{ std::hint::black_box({{\n{broken}\n}}); }}\n"),
            ),
        ] {
            assert!(
                matches!(classify_derive_example(&wrapped), DeriveBlock::Refuse(_)),
                "{label}"
            );
            let problems = problems_for(&wrapped);
            assert!(
                problems
                    .iter()
                    .any(|p| p.contains("chapter.md:3:")
                        && p.contains("refused derive-bearing block")),
                "{label}: {problems:#?}"
            );
        }
    }

    #[test]
    fn renamed_verify_derive_imports_are_detected_and_nested_refused() {
        let Some((_, body)) = derive_block() else {
            eprintln!("skipping: the crate is not inside the Karpal source checkout");
            return;
        };
        let aliased = body
            .replace(
                "use karpal_proof::{VerifyMonoid, VerifySemigroup};",
                "use karpal_proof::{VerifyMonoid as CheckMonoid, VerifySemigroup as CheckSemigroup};",
            )
            .replace(
                BOOK_DERIVE,
                "#[derive(Clone, Debug, PartialEq, Eq, CheckSemigroup, CheckMonoid)]",
            );
        assert!(
            aliased.contains("CheckMonoid"),
            "the substitution did not take"
        );
        // True identity passes.
        assert!(problems_for(&aliased).is_empty());
        // False identity fails generated law tests.
        let wrong = aliased.replace("SumI32(0)", "SumI32(1)");
        assert!(matches!(
            classify_derive_example(&wrong),
            DeriveBlock::Crate {
                laws_expected: true,
                ..
            }
        ));
        let problems = problems_for(&wrong);
        assert!(
            problems
                .iter()
                .any(|p| p.contains("chapter.md:3:")
                    && p.contains("generated law tests did not pass")),
            "{problems:#?}"
        );
        // Nested alias inside a function is refused.
        let nested = format!("fn main() {{\n{wrong}\n}}\n");
        assert!(matches!(
            classify_derive_example(&nested),
            DeriveBlock::Refuse(_)
        ));
        let nested_problems = problems_for(&nested);
        assert!(
            nested_problems
                .iter()
                .any(|p| p.contains("chapter.md:3:") && p.contains("refused derive-bearing block")),
            "{nested_problems:#?}"
        );
    }

    #[test]
    fn chained_import_aliases_are_detected_in_any_order() {
        let Some((_, body)) = derive_block() else {
            eprintln!("skipping: the crate is not inside the Karpal source checkout");
            return;
        };
        let import = "use karpal_proof::{VerifyMonoid, VerifySemigroup};";
        assert!(
            body.contains(import),
            "the example no longer imports as this oracle expects"
        );
        for (label, imports) in [
            (
                "in order",
                "use karpal_proof::VerifySemigroup;\nuse karpal_proof::VerifyMonoid as First;\nuse First as Check;",
            ),
            (
                "reversed",
                "use First as Check;\nuse karpal_proof::VerifyMonoid as First;\nuse karpal_proof::VerifySemigroup;",
            ),
        ] {
            let aliased = body
                .replace(import, imports)
                .replace(BOOK_DERIVE, "#[derive(Clone, Debug, PartialEq, Eq, Check)]");
            assert!(
                matches!(
                    classify_derive_example(&aliased),
                    DeriveBlock::Crate {
                        laws_expected: true,
                        ..
                    }
                ),
                "{label}"
            );
            assert!(problems_for(&aliased).is_empty(), "{label}");
            let wrong = aliased.replace("SumI32(0)", "SumI32(1)");
            let problems = problems_for(&wrong);
            assert!(
                problems.iter().any(|p| p.contains("chapter.md:3:")
                    && p.contains("generated law tests did not pass")),
                "{label}: {problems:#?}"
            );
            // Nested under a chained alias: still refused.
            let nested = format!("fn main() {{\n{wrong}\n}}\n");
            assert!(
                matches!(classify_derive_example(&nested), DeriveBlock::Refuse(_)),
                "{label}"
            );
        }
    }

    #[test]
    fn raw_identifiers_are_detected() {
        let Some((_, body)) = derive_block() else {
            eprintln!("skipping: the crate is not inside the Karpal source checkout");
            return;
        };
        let import = "use karpal_proof::{VerifyMonoid, VerifySemigroup};";
        for (label, spelling) in [
            (
                "qualified path",
                body
                    .replace(&format!("{import}\n"), "")
                    .replace(BOOK_DERIVE, "#[derive(Clone, Debug, PartialEq, Eq, karpal_proof::r#VerifySemigroup, karpal_proof::r#VerifyMonoid)]"),
            ),
            (
                "imported raw",
                body
                    .replace(import, "use karpal_proof::r#VerifySemigroup;\nuse karpal_proof::r#VerifyMonoid;")
                    .replace(BOOK_DERIVE, "#[derive(Clone, Debug, PartialEq, Eq, r#VerifySemigroup, r#VerifyMonoid)]"),
            ),
        ] {
            assert!(spelling.contains("r#Verify"), "{label}: the substitution did not take");
            assert!(
                matches!(
                    classify_derive_example(&spelling),
                    DeriveBlock::Crate {
                        laws_expected: true,
                        ..
                    }
                ),
                "{label}"
            );
            assert!(problems_for(&spelling).is_empty(), "{label}");
            let wrong = spelling.replace("SumI32(0)", "SumI32(1)");
            let problems = problems_for(&wrong);
            assert!(
                problems.iter().any(|p| p.contains("chapter.md:3:")
                    && p.contains("generated law tests did not pass")),
                "{label}: {problems:#?}"
            );
        }
    }

    #[test]
    fn a_nested_derive_in_a_block_mentioning_verify_is_refused_conservatively() {
        // The guard cannot follow every name a `Verify*` macro may take, so a
        // derive nested in executable scope inside a block that mentions
        // `Verify` is refused rather than guessed about (fail closed) ...
        let mentioned =
            "use karpal_proof::VerifyMonoid;\nfn main() {\n    #[derive(Debug)] struct S;\n}";
        assert!(matches!(
            classify_derive_example(mentioned),
            DeriveBlock::Refuse(_)
        ));
        let problems = problems_for(mentioned);
        assert!(
            problems
                .iter()
                .any(|p| p.contains("chapter.md:3:") && p.contains("refused derive-bearing block")),
            "{problems:#?}"
        );
        // ... while a nested plain derive in a block with no such mention is
        // left to rustdoc.
        let unmentioned = "fn main() {\n    #[derive(Debug)] struct S;\n}";
        assert!(matches!(
            classify_derive_example(unmentioned),
            DeriveBlock::None
        ));
        assert!(problems_for(unmentioned).is_empty());
    }

    #[test]
    fn every_module_scope_derive_block_is_built_whatever_it_derives() {
        // Round 12: which blocks are built no longer depends on the derive's
        // name. A plain derive is built (and compiles, with no tests) ...
        let plain = "#[derive(Debug)] struct Plain;";
        assert!(matches!(
            classify_derive_example(plain),
            DeriveBlock::Crate {
                laws_expected: false,
                ..
            }
        ));
        assert!(problems_for(plain).is_empty());
        // ... and a plain derive that does not compile is reported, where a
        // name-based detector would have skipped the block entirely.
        let broken = "#[derive(Debug)] struct Plain(NotFound);";
        let problems = problems_for(broken);
        assert!(
            problems
                .iter()
                .any(|p| p.contains("chapter.md:3:") && p.contains("did not pass as a crate")),
            "{problems:#?}"
        );
    }

    #[test]
    fn bare_hidden_hash_with_trailing_whitespace_is_restored() {
        let Some((_, body)) = derive_block() else {
            eprintln!("skipping: the crate is not inside the Karpal source checkout");
            return;
        };
        let wrong = format!("#\t\n{}", body.replace("SumI32(0)", "SumI32(1)"));
        assert!(is_law_example(&wrong));
        let problems = problems_for(&wrong);
        assert!(
            problems
                .iter()
                .any(|p| p.contains("chapter.md:3:")
                    && p.contains("generated law tests did not pass")),
            "{problems:#?}"
        );
    }
}

// ---------------------------------------------------------------------------
// Cleanup, proven by child processes (Round 6 R6-4: an early refusal left the
// invocation directory behind). Each child is made to fail — a refusal, a
// failing assertion, a missing chapter — so the parent proves the directory is
// removed on a failed assertion and on a panic too, not only on success.
// ---------------------------------------------------------------------------

mod children {
    use super::*;

    /// What the child prints before it is made to fail: its invocation directory.
    const DIR_MARKER: &str = "KARPAL_BOOK_CHILD_DIR=";

    /// Child half of `a_refused_failing_or_missing_chapter_leaves_no_directory_behind`.
    /// Runs only when the parent sets `KARPAL_BOOK_CHILD`.
    #[test]
    fn book_child() {
        let Ok(mode) = std::env::var("KARPAL_BOOK_CHILD") else {
            return;
        };
        let scratch = Scratch::new(AREA);
        println!("{}{}", DIR_MARKER, scratch.dir.display());
        let problems = match mode.as_str() {
            "refuse" => check_chapter(
                &oracle_chapter(&scratch, &fence("rust,compile_fail", "fn f() {}"), "2021"),
                &[],
                &scratch,
            ),
            "assert" => check_chapter(
                &oracle_chapter(&scratch, &fence("rust", "assert_eq!(1, 2);"), "2021"),
                &[],
                &scratch,
            ),
            "missing" => {
                let root = scratch.dir.join("root");
                std::fs::create_dir_all(&root).unwrap();
                load(&root, "en", "book/src/reference/nowhere.md", 0);
                unreachable!("`load` must panic on a missing chapter")
            }
            other => panic!("unknown KARPAL_BOOK_CHILD {other}"),
        };
        assert!(
            problems.is_empty(),
            "the child was meant to fail:\n{}",
            problems.join("\n")
        );
    }

    #[test]
    fn a_refused_failing_or_missing_chapter_leaves_no_directory_behind() {
        let exe = std::env::current_exe().unwrap();
        for mode in ["refuse", "assert", "missing"] {
            let out = Command::new(&exe)
                .args(["--exact", "children::book_child", "--nocapture"])
                .env("KARPAL_BOOK_CHILD", mode)
                .output()
                .unwrap_or_else(|e| panic!("spawn the test binary for {mode}: {e}"));
            let stdout = String::from_utf8_lossy(&out.stdout);
            let stderr = String::from_utf8_lossy(&out.stderr);
            assert_eq!(
                out.status.code(),
                Some(101),
                "{mode}: the child must fail its assertion\n{stdout}\n{stderr}"
            );
            let dir = stdout
                .split(DIR_MARKER)
                .nth(1)
                .and_then(|rest| rest.lines().next())
                .unwrap_or_else(|| {
                    panic!("{mode}: the child did not name its directory\n{stdout}\n{stderr}")
                });
            assert!(
                !Path::new(dir).exists(),
                "{mode}: the child left {dir} behind"
            );
        }
    }
}
