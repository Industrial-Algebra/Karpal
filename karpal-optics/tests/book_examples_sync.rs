// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Guard: the books' runnable optics examples are the ones `cargo test --doc` compiles.
//!
//! Four pages carry examples readers are expected to run:
//!
//! - `book/src/reference/optics.md`
//! - `book/src/examples/domain-model-optics.md`
//! - `book-ja/src/reference/optics.md`
//! - `book-ja/src/examples/domain-model-optics.md`
//!
//! `cargo test --doc -p karpal-optics` can only compile code that lives inside
//! the crate, so every example is copied verbatim into
//! `karpal-optics/book-examples.md`, which `src/book_examples.rs` includes as a
//! doctest source under `cfg(doctest)`. This test keeps the two in step.
//!
//! **The Markdown is parsed by the parser mdBook itself renders with.**
//! mdBook 0.5.3 embeds `pulldown-cmark 0.13`; this guard depends on the same
//! crate **and configures it the same way** (see [`OPTIONS`]), so the extractor
//! cannot drift from the renderer. A hand-written line scanner was the previous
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
//! The books are read from disk at **runtime**, not with `include_str!`: this
//! test also ships in the published crate, where the repository's `book/`
//! directory does not exist. Books that are **absent** (`NotFound`) are
//! skipped with a printed line; a book that is present but **unreadable** for
//! any other reason (permissions, a directory in place of the file) is a
//! failure, not a skip -- fail-open would let a guard that cannot read the book
//! report success.

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

/// The parser configuration mdBook 0.5.3 renders with.
///
/// The guard must see what the renderer sees -- the same parser crate **and the
/// same configuration**. `Parser::new` is `Options::empty()` (no extensions),
/// but mdBook enables these; a ` ```rust ` fence nested in a footnote definition
/// is a runnable playground block under mdBook's set and invisible to the
/// default one. Keep this set in step with mdBook's own.
const OPTIONS: Options = Options::ENABLE_TABLES
    .union(Options::ENABLE_FOOTNOTES)
    .union(Options::ENABLE_STRIKETHROUGH)
    .union(Options::ENABLE_TASKLISTS)
    .union(Options::ENABLE_HEADING_ATTRIBUTES)
    .union(Options::ENABLE_SMART_PUNCTUATION);

/// Absolute path of the file rustdoc compiles; always present in the crate.
const COPY_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/book-examples.md");

/// The pages that carry runnable optics examples: the crate README, then the
/// books, English first.
const BOOKS: [&str; 5] = [
    concat!(env!("CARGO_MANIFEST_DIR"), "/README.md"),
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../book/src/reference/optics.md"
    ),
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../book/src/examples/domain-model-optics.md"
    ),
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../book-ja/src/reference/optics.md"
    ),
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../book-ja/src/examples/domain-model-optics.md"
    ),
];

/// One fenced code block: where it opens, its info string, and its body.
#[derive(Debug, Clone)]
struct Fence {
    /// 1-based line number of the opening fence.
    line: usize,
    /// The info string, trimmed (`rust`, `rust,ignore`, `text`, …).
    info: String,
    /// The body, verbatim, with no trailing newline.
    body: String,
}

/// Every fenced code block in `md`, in document order.
///
/// Fenced blocks are collected **regardless of container**: a fence inside a
/// blockquote, a list item, or several nested containers is collected like a
/// top-level one, because that is how mdBook renders it. Indented code blocks
/// carry no info string and are not fences, so they are not collected, and a
/// fence is never a block inside a table cell.
fn fences(md: &str) -> Vec<Fence> {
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

/// The runnable fences of `md` -- the inventory of one page.
fn runnable(md: &str) -> Vec<Fence> {
    fences(md)
        .into_iter()
        .filter(|f| is_runnable(&f.info))
        .collect()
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

/// The distinct runnable examples of `books`, deduplicated by body.
///
/// The two languages translate their comments, so the same example can appear
/// twice with different bodies; both must be copied.
fn inventory(books: &[(&str, String)]) -> Vec<(String, Fence)> {
    let mut inv: Vec<(String, Fence)> = Vec::new();
    for (path, md) in books {
        let label = book_label(path);
        for f in runnable(md) {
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
        for f in runnable(md) {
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

/// The guard: every runnable example in the guarded pages is compiled, and the copy
/// carries nothing else.
#[test]
fn every_runnable_book_example_is_compiled() {
    let mut present: Vec<(&str, String)> = Vec::new();
    for path in BOOKS {
        match read_book(path) {
            Ok(Some(md)) => present.push((path, md)),
            // Absent: this is the published crate, not a checkout.
            Ok(None) => {}
            Err(e) => panic!(
                "cannot read {path}: {e} -- the page exists but is unreadable. An \
                 unreadable book is a guard failure, not an absent one; fix the \
                 permissions rather than skipping the check"
            ),
        }
    }

    if present.is_empty() {
        println!("skip: no book in this checkout");
        return;
    }

    let copy = std::fs::read_to_string(COPY_PATH)
        .unwrap_or_else(|e| panic!("cannot read {COPY_PATH}: {e}"));
    let copy_fences = fences(&copy);

    // rustdoc only collects what the copy's info strings select, so every
    // fence in the copy must be selected -- an `ignore` here is invisible.
    for f in &copy_fences {
        assert!(
            is_runnable(&f.info),
            "book-examples.md {} is marked `{}`; rustdoc would skip it. Copy \
             runnable fences over bare (```rust) and drop ones the book marks \
             `ignore`.",
            describe(f),
            f.info
        );
    }

    let inv = inventory(&present);

    // 1. Every runnable book fence is in the copy.
    let missing = uncopied(&present, &copy_fences);
    if !missing.is_empty() {
        panic!(
            "{} runnable book example(s) are missing from \
             karpal-optics/book-examples.md:\n{}",
            missing.len(),
            missing.join("\n")
        );
    }

    // 2. The copy carries nothing the books do not: no stale copies, and no
    //    fence a book has since marked `ignore`.
    let extra = stale(&inv, &copy_fences);
    if !extra.is_empty() {
        panic!(
            "{} fence(s) in karpal-optics/book-examples.md are not runnable book \
             examples:\n{}",
            extra.len(),
            extra.join("\n")
        );
    }

    // Printed for the record: the inventory is derived, never embedded.
    for (path, md) in &present {
        println!(
            "{}: {} fenced blocks, {} runnable",
            book_label(path),
            fences(md).len(),
            runnable(md).len()
        );
    }
    println!(
        "inventory: {} distinct runnable examples from {} page(s); copy: {} fences",
        inv.len(),
        present.len(),
        copy_fences.len()
    );

    // 3. Counts agree, so duplicates inside the copy cannot hide.
    assert_eq!(
        copy_fences.len(),
        inv.len(),
        "book-examples.md carries {} fences, the books carry {} runnable examples",
        copy_fences.len(),
        inv.len()
    );
}

/// A page the checkout does not have is a **skip**, not a failure: this test
/// ships in the published crate, where `../book/` does not exist.
#[test]
fn an_absent_book_is_a_skip_not_a_failure() {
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
        "```rust\nlet a = 1;\n```\n\n```rust\nlet b = 2;\n```\n".to_string(),
    )];
    let missing = uncopied(&books, &[]);
    assert_eq!(missing.len(), 2, "both missing copies must be reported");
    assert!(missing[0].contains("let a = 1;"), "{}", missing[0]);
    assert!(missing[1].contains("let b = 2;"), "{}", missing[1]);
    assert!(missing[0].starts_with("1. "), "{}", missing[0]);
    assert!(missing[1].starts_with("2. "), "{}", missing[1]);

    // The same in the other direction: two stale copy fences, both named.
    let copy = fences("```rust\nlet c = 3;\n```\n\n```rust\nlet d = 4;\n```\n");
    let extra = stale(&[], &copy);
    assert_eq!(extra.len(), 2, "both stale copies must be reported");
    assert!(extra[0].contains("let c = 3;"), "{}", extra[0]);
    assert!(extra[1].contains("let d = 4;"), "{}", extra[1]);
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
