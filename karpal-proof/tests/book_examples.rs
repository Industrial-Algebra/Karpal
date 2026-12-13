// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Every code block `mdbook test` would compile, in the `proof-verification`
//! and `monoidal-diagrams` chapters (EN and JA), compiles.
//!
//! Rounds 1 F13, 2 R2-4, 3 R3-3 and 4 R4-1/R4-2 were one defect at four
//! depths: a book example calling a constructor this crate no longer had,
//! with nothing compiling the *chapter*; then a guard that read the chapter
//! with a hand-written scanner, which silently skipped a tilde fence, a fence
//! inside a list item and an unlabelled fence — three forms `mdbook test`
//! compiles; then a policy that skipped `text,rust` on its first token,
//! which rustdoc also compiles; and an example, in a chapter no guard read,
//! whose import lived in an earlier fence.
//!
//! # What is discovered
//!
//! `mdbook test` hands each chapter to `rustdoc --test`. The Markdown is
//! therefore read by the parser mdBook itself embeds, in the two versions
//! that matter ([`OPTIONS_DEPLOYED`] for v0.4.40, the release `netlify.toml`
//! deploys, and [`OPTIONS_CURRENT`] for 0.5.3) — the same two the effect and
//! optics guards pin. Both must agree on the sequence of code blocks; where
//! they differ the guard stops, naming the line, rather than choosing. A
//! block is found wherever CommonMark puts one: a tilde fence, a fence in a
//! list item or a block quote, an indented block.
//!
//! # What is compiled
//!
//! Every block `rustdoc --test` would compile ([`DECISIONS`]):
//!
//! * a fenced block whose first token is `rust`, with only attributes this
//!   guard has verified (`no_run`, `should_panic`, `edition2024`, …), unless
//!   it carries `ignore` as mdBook and rustdoc understand it;
//! * an **unlabelled** fence and an **indented** block, which are Rust for
//!   rustdoc.
//!
//! A block whose only token names a non-Rust language ([`NON_RUST`]) is
//! skipped. Everything else — an unknown language, a second token after a
//! language, a brace attribute, a `tag=value`, `compile_fail` — is **refused**
//! by name with its line: the guard does not guess how a tool reads it. (Transcribing the fence grammar
//! was tried in the effect audit and was wrong five rounds running; the
//! alternative, skipping what one does not recognise, is R3-3.)
//!
//! Each compiled block becomes a real cargo binary — a `fn main` with the
//! body verbatim after rustdoc's hidden-line rule — against this crate,
//! `karpal-core`, `karpal-algebra` and `karpal-verify`, as mdBook's
//! playground would build it. One block cannot see another's items. The
//! number of compiled blocks per chapter is asserted, so a new example
//! cannot be added without passing through here.
//!
//! The check runs when the crate is inside the Karpal source checkout; a
//! published or vendored crate has no book alongside and the test skips.

use std::path::{Path, PathBuf};
use std::process::Command;

/// (chapter label, chapter path relative to the repository root).
const CHAPTERS: &[(&str, &str)] = &[
    ("en", "book/src/reference/proof-verification.md"),
    ("ja", "book-ja/src/reference/proof-verification.md"),
    ("en_monoidal", "book/src/reference/monoidal-diagrams.md"),
    ("ja_monoidal", "book-ja/src/reference/monoidal-diagrams.md"),
];

/// Code blocks compiled per chapter, in file order. Each chapter's JA twin
/// carries the same examples; the prose differs, the code does not.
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

/// What the guard does with a code block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Decision {
    /// Compile it as mdBook would.
    Compile,
    /// Not Rust: leave it alone.
    Skip,
    /// A spelling this guard has not verified: stop, naming it.
    Refuse,
}

/// Info-string tokens, after the language, that do not change *how* a body is
/// compiled. `no_run` and `should_panic` are run-time options; `ignore` is
/// verified too, and [`decide`] then opts the block out, as mdBook and rustdoc
/// do.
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
            match (rest.contains(&"ignore"), rest.contains(&"mdbook-runnable")) {
                // mdBook: `mdbook-runnable` overrides `ignore`.
                (true, false) => Decision::Skip,
                _ => Decision::Compile,
            }
        }
        Some(lang) if NON_RUST.contains(&lang) => {
            // A language tags the whole block. Anything after it is a mixed
            // spelling this guard has not verified — and rustdoc compiles
            // some of them (`text,rust`, see [`ORACLE`]) — so refuse, never
            // skip on the first token alone.
            if tokens.all(|t| t.is_empty()) {
                Decision::Skip
            } else {
                Decision::Refuse
            }
        }
        Some(_) => Decision::Refuse,
        None => Decision::Compile,
    }
}

/// The blocks of `md` to compile, with the decision for each. `Err` names the
/// first refused block.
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

#[test]
fn every_rust_block_in_the_guarded_chapters_compiles() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let Some(root) = source_checkout(manifest) else {
        eprintln!("skipping: the crate is not inside the Karpal source checkout");
        return;
    };
    let (scratch, cache) = scratch_dirs();
    let ws = manifest.parent().unwrap().canonicalize().unwrap();
    std::fs::create_dir_all(scratch.join("src/bin")).unwrap();
    std::fs::write(scratch.join("src/lib.rs"), "").unwrap();
    std::fs::write(
        scratch.join("Cargo.toml"),
        format!(
            "[package]\nname = \"karpal-proof-book\"\nedition = \"2024\"\npublish = false\n\n[workspace]\n\n\
             [dependencies]\nkarpal-proof = {{ path = {:?}, features = [\"derive\"] }}\n\
             karpal-core = {{ path = {:?} }}\nkarpal-algebra = {{ path = {:?} }}\n\
             karpal-verify = {{ path = {:?} }}\nkarpal-diagram = {{ path = {:?} }}\n\
             karpal-arrow = {{ path = {:?} }}\n",
            ws.join("karpal-proof"),
            ws.join("karpal-core"),
            ws.join("karpal-algebra"),
            ws.join("karpal-verify"),
            ws.join("karpal-diagram"),
            ws.join("karpal-arrow")
        ),
    )
    .unwrap();

    let mut failures = Vec::new();
    for (label, rel) in CHAPTERS {
        let text = std::fs::read_to_string(root.join(rel))
            .unwrap_or_else(|e| panic!("the chapter {rel} is missing: {e}"));
        let blocks = decisions(&text, rel)
            .unwrap_or_else(|e| panic!("the book guard refuses a block:\n{e}"));
        let compiled: Vec<_> = blocks
            .iter()
            .filter(|(_, d, _)| *d == Decision::Compile)
            .collect();
        let expected = EXPECTED
            .iter()
            .find(|(l, _)| l == label)
            .map(|(_, n)| *n)
            .unwrap_or_else(|| panic!("no expected count for chapter {label}"));
        assert_eq!(
            compiled.len(),
            expected,
            "{rel}: the number of compiled code blocks changed; extend EXPECTED and read the new example"
        );
        for (line, _, body) in compiled {
            let name = format!("{label}_{line}");
            std::fs::write(
                scratch.join("src/bin").join(format!("{name}.rs")),
                wrapped(body),
            )
            .unwrap();
            let out = Command::new(env!("CARGO"))
                .current_dir(&scratch)
                .env("CARGO_TARGET_DIR", &cache)
                .args(["build", "--offline", "--bin", &name])
                .output()
                .unwrap_or_else(|e| panic!("spawn cargo build: {e}"));
            if !out.status.success() {
                failures.push(format!(
                    "{rel}:{line}\n{}\n{}",
                    String::from_utf8_lossy(&out.stdout),
                    String::from_utf8_lossy(&out.stderr)
                ));
            }
        }
    }
    // Only this invocation's own directory is removed; the shared cache stays.
    let _ = std::fs::remove_dir_all(&scratch);
    assert!(
        failures.is_empty(),
        "book examples that do not compile:\n{}",
        failures.join("\n")
    );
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

/// A fence body as mdBook's playground wraps it: rustdoc's hidden-line rule
/// ([`unhide`], which is the rule the effect audit read off rustdoc), then
/// the leading blank lines and inner attributes outside the `fn main` that
/// receives the rest ([`partition_source`], mdBook's own split).
fn wrapped(body: &str) -> String {
    let (before, after) = partition_source(&unhide(body));
    format!(
        "// generated by tests/book_examples.rs — the verbatim body of a book fence, \
             its hidden lines restored\n\
             #![allow(unused_variables, unused_imports, unused_must_use, dead_code, unused_mut)]\n\
             {before}fn main() {{\n{after}}}\n"
    )
}

/// rustdoc's hidden-line rule, line-based exactly as rustdoc's is: a line that
/// is `#` after leading whitespace and before trailing whitespace becomes
/// empty; `# ` loses the marker and the indent; `##` loses one `#` and keeps
/// its indent; everything else is verbatim.
fn unhide(body: &str) -> String {
    body.split('\n')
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
        .collect::<Vec<_>>()
        .join("\n")
}

/// mdBook's own split: leading blank lines and inner attributes stay outside
/// the `main`; everything from the first other line on goes inside it.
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

/// This invocation's throwaway package directory and the shared cargo cache,
/// both under `target/`.
///
/// The package directory is unique per process and instant (Round 4 R4-3: a
/// fixed name, deleted at start, made two concurrent invocations delete each
/// other's crates). The cache is never deleted by the guard; cargo's own
/// build-directory lock serializes concurrent use of it.
fn scratch_dirs() -> (PathBuf, PathBuf) {
    let base = book_target();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let scratch = base.join(format!("run-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    let cache = base.join("cache");
    (scratch, cache)
}

/// `target/karpal-proof-book`, wherever this test's target directory is.
fn book_target() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest.join("..").join("target"));
    target.join("karpal-proof-book")
}

// ---------------------------------------------------------------------------
// Policy, pinned (Round 3 R3-3: three compilable spellings were skipped)
// ---------------------------------------------------------------------------

#[cfg(test)]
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
    fn ignore_is_skipped() {
        let d = decisions("```rust,ignore\nlet x = 1;\n```\n", "c.md").unwrap();
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].1, Decision::Skip);
    }

    #[test]
    fn non_rust_language_is_skipped() {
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

    #[test]
    fn hidden_lines_follow_rustdoc_rule() {
        assert_eq!(
            unhide("# use x;\n# \n    # let y = 2;\n## not hidden\nlet a = 1;"),
            "use x;\n\nlet y = 2;\n# not hidden\nlet a = 1;"
        );
    }

    #[test]
    fn inner_attributes_stay_outside_main() {
        let (before, after) = partition_source("\n#![allow(unused)]\nlet a = 1;\n#![allow(x)]");
        assert_eq!(before, "\n#![allow(unused)]\n");
        assert_eq!(after, "let a = 1;\n#![allow(x)]\n");
    }
}
