// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Every code block `mdbook test` would run, in the `proof-verification` and
//! `monoidal-diagrams` chapters (EN and JA), passes under rustdoc itself.
//!
//! Rounds 1 F13, 2 R2-4, 3 R3-3, 4 R4-1/R4-2 and 5 R5-1 were one defect at
//! five depths: a book example calling a constructor this crate no longer
//! had, with nothing compiling the *chapter*; a guard that read the chapter
//! with a hand-written scanner and silently skipped three fence forms
//! `mdbook test` compiles; a policy that skipped `text,rust` on its first
//! token, which rustdoc compiles; an example in a chapter no guard read,
//! whose import lived in an earlier fence; and a hand-written imitation of
//! rustdoc's doctest wrapper that rejected a legal `?`-returning body.
//!
//! The lesson of the last is the one the effect audit learned about fence
//! lexers: **do not transcribe the tool; run it.** `mdbook test` hands each
//! chapter to `rustdoc --test`. This guard hands each chapter to rustdoc
//! too — as the crate documentation of a throwaway crate that depends on
//! what the examples import — so rustdoc decides what is Rust, restores
//! hidden lines, wraps the body (including its `Result`-tail and explicit
//! `main` handling), compiles **and runs** it. A failure is reported with the
//! chapter path and line.
//!
//! # What the policy still decides
//!
//! The Markdown is also read by the parser mdBook embeds, in the two versions
//! that matter ([`OPTIONS_DEPLOYED`] for v0.4.40, the release `netlify.toml`
//! deploys, and [`OPTIONS_CURRENT`] for 0.5.3), and both must agree. Each
//! block is classified ([`decide`]): compiled blocks and `ignore`d ones are
//! the tests rustdoc must report, **by line**; a non-Rust language is not;
//! anything else — an unknown language, a second token after a language, a
//! brace attribute, `compile_fail` — is **refused** by name with its line, so
//! a spelling nobody has verified cannot slip past as either a skip or a
//! surprise. Rustdoc's set of tested lines must equal the policy's, which
//! makes each a check on the other: a block rustdoc compiles but the policy
//! skipped, or the reverse, fails the guard.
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
    /// (chapter line of the block, outcome), in rustdoc's order.
    tests: Vec<(usize, Outcome)>,
    /// Whether `cargo test --doc` exited successfully.
    passed: bool,
    output: String,
}

#[test]
fn every_rust_block_in_the_guarded_chapters_passes_rustdoc() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let Some(root) = source_checkout(manifest) else {
        eprintln!("skipping: the crate is not inside the Karpal source checkout");
        return;
    };
    let (scratch, cache) = scratch_dirs();
    let ws = manifest.parent().unwrap().canonicalize().unwrap();
    let deps = [
        ("karpal-proof", ws.join("karpal-proof")),
        ("karpal-core", ws.join("karpal-core")),
        ("karpal-algebra", ws.join("karpal-algebra")),
        ("karpal-verify", ws.join("karpal-verify")),
        ("karpal-diagram", ws.join("karpal-diagram")),
        ("karpal-arrow", ws.join("karpal-arrow")),
    ];
    let deps: Vec<_> = deps.iter().map(|(n, p)| (*n, p.as_path())).collect();

    let mut problems = Vec::new();
    for (label, rel) in CHAPTERS {
        let chapter = root.join(rel);
        let text = std::fs::read_to_string(&chapter)
            .unwrap_or_else(|e| panic!("the chapter {rel} is missing: {e}"));
        let blocks = decisions(&text, rel)
            .unwrap_or_else(|e| panic!("the book guard refuses a block:\n{e}"));
        let mut compile = Vec::new();
        let mut skip = Vec::new();
        for (line, d, _) in &blocks {
            match d {
                Decision::Compile => compile.push(*line),
                Decision::Skip => skip.push(*line),
                Decision::Refuse => unreachable!("refused above"),
            }
        }
        let expected = EXPECTED
            .iter()
            .find(|(l, _)| l == label)
            .map(|(_, n)| *n)
            .unwrap_or_else(|| panic!("no expected count for chapter {label}"));
        if compile.len() != expected {
            problems.push(format!(
                "{rel}: {} code blocks to compile, expected {expected}; extend EXPECTED and read the new example",
                compile.len()
            ));
        }

        // The tool decides: the chapter, as a crate's documentation, through
        // rustdoc, with every crate the examples import.
        let run = rustdoc_tests(label, &chapter, &deps, &scratch, &cache);
        if !run.passed {
            problems.push(format!("{rel}: rustdoc did not pass:\n{}", run.output));
        }
        // By line: rustdoc's tested lines are exactly the policy's compiled
        // and `ignore`d ones — no block rustdoc runs that the policy skipped,
        // none the policy compiles that rustdoc ignores.
        let tested: Vec<usize> = run.tests.iter().map(|(l, _)| *l).collect();
        let mut policy = compile.clone();
        policy.extend(skip.iter().copied());
        policy.sort_unstable();
        let mut rustdoc = tested.clone();
        rustdoc.sort_unstable();
        if rustdoc != policy {
            let only_rustdoc: Vec<_> = rustdoc.iter().filter(|l| !policy.contains(l)).collect();
            let only_policy: Vec<_> = policy.iter().filter(|l| !rustdoc.contains(l)).collect();
            problems.push(format!(
                "{rel}: rustdoc and the policy disagree on which blocks are Rust — \
                 rustdoc tests lines {only_rustdoc:?} the policy does not compile; \
                 the policy compiles/skips lines {only_policy:?} rustdoc does not test:\n{}",
                run.output
            ));
        }
        for (line, outcome) in &run.tests {
            let should_be_ok = compile.contains(line);
            match (should_be_ok, outcome) {
                (true, Outcome::Ok) => {}
                (false, Outcome::Ignored) => {}
                (true, Outcome::Ignored) => problems.push(format!(
                    "{rel}:{line}: rustdoc ignored a block the policy compiles"
                )),
                (true, Outcome::Failed) | (false, Outcome::Ok) | (false, Outcome::Failed) => {
                    problems.push(format!(
                        "{rel}:{line}: rustdoc reports {outcome:?} for a block the policy says to {}",
                        if should_be_ok { "compile and run" } else { "skip" }
                    ))
                }
            }
        }
    }
    // Only this invocation's own directory is removed; the shared cache stays.
    let _ = std::fs::remove_dir_all(&scratch);
    assert!(
        problems.is_empty(),
        "book examples under rustdoc:\n{}",
        problems.join("\n")
    );
}

/// Run `chapter` through rustdoc: a throwaway crate whose entire documentation
/// is the chapter file (`#![doc = include_str!(…)]`, which keeps chapter line
/// numbers in rustdoc's test names), depending on `deps`, tested with
/// `cargo test --doc`. That is what `mdbook test` does, minus mdBook's
/// preprocessors, which these books do not configure.
fn rustdoc_tests(
    label: &str,
    chapter: &Path,
    deps: &[(&str, &Path)],
    scratch: &Path,
    cache: &Path,
) -> RustdocRun {
    let dir = scratch.join(label);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("Cargo.toml"),
        format!(
            "[package]\nname = \"karpal-book-{label}\"\nedition = \"2024\"\npublish = false\n\n[workspace]\n\n[dependencies]\n{}",
            deps.iter()
                .map(|(name, path)| format!("{name} = {{ path = {:?} }}\n", path))
                .collect::<String>()
        ),
    )
    .unwrap();
    std::fs::write(
        dir.join("src/lib.rs"),
        format!("#![doc = include_str!({:?})]\n", chapter),
    )
    .unwrap();
    let out = Command::new(env!("CARGO"))
        .current_dir(&dir)
        .env("CARGO_TARGET_DIR", cache)
        .args(["test", "--offline", "--doc"])
        .output()
        .unwrap_or_else(|e| panic!("spawn cargo test --doc: {e}"));
    let output = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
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
        passed: out.status.success(),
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
}

// ---------------------------------------------------------------------------
// The adapter, pinned against rustdoc (Round 5 R5-1: a hand-written wrapper
// rejected a legal `?`-returning body). Each case is a one-block chapter run
// through the same `rustdoc_tests` the guard uses, with no dependencies.
// ---------------------------------------------------------------------------

mod rustdoc_oracle {
    use super::*;

    fn run(body_md: &str) -> RustdocRun {
        let (scratch, cache) = scratch_dirs();
        let chapter = scratch.join("chapter.md");
        std::fs::write(&chapter, format!("# t\n\n{body_md}\n")).unwrap();
        let r = rustdoc_tests("oracle", &chapter, &[], &scratch, &cache);
        let _ = std::fs::remove_dir_all(&scratch);
        r
    }

    fn fence(info: &str, body: &str) -> String {
        format!("```{info}\n{body}\n```")
    }

    #[test]
    fn a_question_mark_body_with_a_result_tail_passes() {
        // The R5-1 body: rustdoc wraps it in a `Result`-returning main.
        let r = run(&fence(
            "rust",
            "let x: Result<(), std::io::Error> = Ok(());\nx?;\nOk::<(), std::io::Error>(())",
        ));
        assert!(r.passed, "{}", r.output);
        assert_eq!(r.tests, vec![(3, Outcome::Ok)]);
    }

    #[test]
    fn an_explicit_main_is_used_as_is() {
        let r = run(&fence(
            "rust",
            "fn main() -> Result<(), std::io::Error> { Ok(()) }",
        ));
        assert!(r.passed, "{}", r.output);
        assert_eq!(r.tests, vec![(3, Outcome::Ok)]);
    }

    #[test]
    fn hidden_lines_are_restored_by_rustdoc() {
        let r = run(&fence(
            "rust",
            "# fn helper() -> i32 { 1 }\nassert_eq!(helper(), 1);",
        ));
        assert!(r.passed, "{}", r.output);
        assert_eq!(r.tests, vec![(3, Outcome::Ok)]);
    }

    #[test]
    fn ignore_is_ignored_and_no_run_compiles() {
        assert_eq!(
            run(&fence("rust,ignore", "let bad: () = 123;")).tests,
            vec![(3, Outcome::Ignored)]
        );
        let r = run(&fence("rust,no_run", "fn main() { panic!() }"));
        assert!(r.passed, "{}", r.output);
        assert_eq!(r.tests, vec![(3, Outcome::Ok)]);
    }

    #[test]
    fn an_unlabelled_fence_is_rust_and_text_is_not() {
        assert_eq!(run(&fence("", "let x = 1;")).tests, vec![(3, Outcome::Ok)]);
        let r = run(&fence("text", "let bad: () = 123;"));
        assert!(r.passed, "{}", r.output);
        assert!(r.tests.is_empty(), "{}", r.output);
    }

    #[test]
    fn the_examples_are_run_not_only_compiled() {
        let r = run(&fence("rust", "assert_eq!(1, 2);"));
        assert!(!r.passed, "{}", r.output);
        assert_eq!(r.tests, vec![(3, Outcome::Failed)]);
    }

    #[test]
    fn the_line_in_rustdoc_s_name_is_the_chapter_line() {
        // `run` adds a two-line title, so these fences open at chapter lines 5
        // and 9. rustdoc lists tests in completion order; the guard sorts.
        let r = run("# h\n\n```rust\nlet a = 1;\n```\n\n```rust\nlet bad: () = 123;\n```\n");
        let mut tests = r.tests;
        tests.sort_by_key(|(line, _)| *line);
        assert_eq!(tests, vec![(5, Outcome::Ok), (9, Outcome::Failed)]);
    }
}
