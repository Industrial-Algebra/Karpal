//! Guard: the book's runnable examples are the ones `cargo test --doc` compiles.
//!
//! `book/src/reference/free-constructions.md` and its Japanese translation
//! (`book-ja/src/reference/free-constructions.md`) carry examples readers are
//! expected to run. `cargo test --doc -p karpal-free` can only compile code
//! that lives inside the crate, so every example is copied verbatim into
//! `karpal-free/book-examples.md`, which `src/lib.rs` includes as a doctest
//! source under `cfg(doctest)`. This test keeps the two in step.
//!
//! **The Markdown is parsed by the parser mdBook itself renders with.**
//! mdBook 0.5.3 embeds `pulldown-cmark 0.13`; this guard depends on the same
//! crate **and configures it the same way** (see [`OPTIONS`]), so the extractor
//! cannot drift from the renderer. A hand-written
//! line scanner was the previous approach and it was wrong twice over: it
//! required a fence to *start* its line, so a blockquoted (`> ```rust`) or
//! list-nested example was invisible to it while mdBook rendered it as a
//! runnable block; and it accepted a four-space-indented ` ```rust ` as a
//! fence when CommonMark makes that an indented code block. `pulldown_cmark`
//! handles containers, fence runs, info-string whitespace, CRLF and
//! unclosed-at-EOF per CommonMark — which is what mdBook renders.
//!
//! **The rule is opt-out.** Every fenced block whose info string's first token
//! is `rust` (case-sensitive: mdBook's runnable wrapper is produced only for
//! lowercase `rust`) and that does not carry an `ignore` token is a runnable
//! example and must appear in the copy. Tokens are split on `,` and
//! whitespace, so `rust`, `rust,no_run` and `rust  ` are all selected, and
//! `rust,ignore` is not. A schematic — a fence that cannot compile standalone
//! — opts out explicitly, in the book, with ` ```rust,ignore `. Nothing about
//! a fence's *body* decides selection: the first line may be a comment, a
//! blank line, a hidden `#` line, an indented `use`, a `struct`/`fn`/
//! attribute, a fully-qualified expression, or a grouped import, and it is
//! still selected. Selection is by the info string alone.
//!
//! The inventory is **derived** on every run from the books themselves — there
//! is no embedded count to keep in sync. Adding a runnable example to a book
//! without copying it fails here, naming it; leaving an `ignore`-marked fence
//! in the copy fails here too (rustdoc would silently drop it).
//!
//! The books are read from disk at **runtime**, not with `include_str!`: this
//! test also ships in the published crate, where the repository's `book/`
//! directory does not exist. Books that are **absent** (`NotFound`) are
//! skipped with a printed line; a book that is present but **unreadable** for
//! any other reason is a failure, not a skip — fail-open would let a guard
//! that cannot read the book report success.

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

/// The parser configuration mdBook 0.5.3 renders with.
///
/// The guard must see what the renderer sees — the same parser crate **and the
/// same configuration**. `Parser::new` is `Options::empty()` (no extensions),
/// but mdBook enables these; a ` ```rust ` fence nested in a footnote
/// definition is a runnable playground block under mdBook's set and invisible
/// to the default one. Keep this set in step with mdBook's own.
const OPTIONS: Options = Options::ENABLE_TABLES
    .union(Options::ENABLE_FOOTNOTES)
    .union(Options::ENABLE_STRIKETHROUGH)
    .union(Options::ENABLE_TASKLISTS)
    .union(Options::ENABLE_HEADING_ATTRIBUTES)
    .union(Options::ENABLE_SMART_PUNCTUATION);

/// Absolute path of the file rustdoc compiles; always present in the crate.
const COPY_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/book-examples.md");

/// The books that carry runnable examples, English first.
const BOOKS: [&str; 2] = [
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../book/src/reference/free-constructions.md"
    ),
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../book-ja/src/reference/free-constructions.md"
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
/// carry no info string and are not fences, so they are not collected.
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
/// The first token — split on `,` and whitespace — must be exactly `rust`;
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

/// The runnable fences of `md` — the inventory.
fn runnable(md: &str) -> Vec<Fence> {
    fences(md)
        .into_iter()
        .filter(|f| is_runnable(&f.info))
        .collect()
}

/// Read a book path, distinguishing "absent" from "unreadable".
///
/// `Ok(None)` is a book this checkout does not have (the published crate).
/// `Err` is a book that exists but cannot be read — a failure, never a skip.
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

/// The guard: every runnable example in either book is compiled, and the copy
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
                "cannot read {path}: {e} — the book exists but is unreadable. An \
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
    // fence in the copy must be selected — an `ignore` here is invisible.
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

    // The inventory: each book's runnable fences, deduplicated across books by
    // body (the two books translate their comments, so their examples differ
    // only where the prose does).
    let mut inventory: Vec<(String, Fence)> = Vec::new();
    for (path, md) in &present {
        let label = book_label(path);
        for f in runnable(md) {
            if !inventory.iter().any(|(_, g)| g.body == f.body) {
                inventory.push((label.clone(), f));
            }
        }
    }
    let inventory_bodies: Vec<&String> = inventory.iter().map(|(_, f)| &f.body).collect();

    // 1. Every runnable book fence is in the copy. Collect every miss before
    //    failing, so one run names all of them instead of fix-one-see-the-next.
    let mut uncopied: Vec<String> = Vec::new();
    for (path, md) in &present {
        let label = book_label(path);
        for f in runnable(md) {
            if !copy_fences.iter().any(|c| c.body == f.body) {
                uncopied.push(format!(
                    "{}. {label} {} is runnable (it carries no `ignore` attribute) but \
                     is not copied into karpal-free/book-examples.md — copy it over \
                     so `cargo test --doc` compiles it",
                    uncopied.len() + 1,
                    describe(&f)
                ));
            }
        }
    }
    if !uncopied.is_empty() {
        panic!(
            "{} runnable book example(s) are missing from \
             karpal-free/book-examples.md:\n{}",
            uncopied.len(),
            uncopied.join("\n")
        );
    }

    // 2. The copy carries nothing the books do not: no stale copies, and no
    //    fence a book has since marked `ignore`. Also listed in full.
    let mut stale: Vec<String> = Vec::new();
    for f in &copy_fences {
        if !inventory_bodies.iter().any(|b| **b == f.body) {
            stale.push(format!(
                "{}. book-examples.md {} is not a runnable fence in either book — it \
                 was removed from the book or marked `ignore` there; drop it from \
                 the copy",
                stale.len() + 1,
                describe(f)
            ));
        }
    }
    if !stale.is_empty() {
        panic!(
            "{} fence(s) in karpal-free/book-examples.md are not runnable book \
             examples:\n{}",
            stale.len(),
            stale.join("\n")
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
        "inventory: {} distinct runnable examples from {} book(s); copy: {} fences",
        inventory.len(),
        present.len(),
        copy_fences.len()
    );

    // 3. Counts agree, so duplicates inside the copy cannot hide.
    assert_eq!(
        copy_fences.len(),
        inventory.len(),
        "book-examples.md carries {} fences, the books carry {} runnable examples",
        copy_fences.len(),
        inventory.len()
    );
}

/// A short label for a book path, for failure messages.
fn book_label(path: &str) -> String {
    let short = path.rsplit('/').next().unwrap_or(path);
    if path.contains("book-ja/") {
        format!("book-ja/{short}")
    } else {
        format!("book/{short}")
    }
}

/// The extractor selects every evasion form the old `use karpal_` heuristic
/// skipped: selection depends on the info string, never on the first line.
#[test]
fn every_evasion_form_is_selected() {
    // The invalid line from the round-4 report: `x * "ten"` cannot typecheck.
    const BAD: &str = r#"let _ = Yoneda::<OptionF, i32, i32>::lift(Some(1)).fmap(|x| x * "ten");"#;
    const USES: &str = "use karpal_free::Yoneda;\nuse karpal_core::hkt::OptionF;";

    let forms: [(&str, String); 10] = [
        ("comment-first", format!("```rust\n// a comment comes first\n{USES}\n{BAD}\n```")),
        ("blank-first", format!("```rust\n\n{USES}\n{BAD}\n```")),
        ("hidden-first", format!("```rust\n# let _hidden = 3i32;\n{USES}\n{BAD}\n```")),
        ("indented-import", format!("```rust\n    {}\n{BAD}\n```", USES.replace('\n', "\n    "))),
        ("struct-first", format!("```rust\nstruct Marker;\n{USES}\n{BAD}\n```")),
        ("fn-first", format!("```rust\nfn helper() {{}}\n{USES}\n{BAD}\n```")),
        ("attribute-first", format!("```rust\n#[derive(Debug)]\nstruct Marker;\n{USES}\n{BAD}\n```")),
        (
            "fully-qualified",
            "```rust\nlet _ = karpal_free::Yoneda::<karpal_core::hkt::OptionF, i32, i32>::lift(Some(1)).fmap(|x| x * \"ten\");\n```".to_string(),
        ),
        (
            "grouped-import",
            "```rust\nuse karpal_free::{Yoneda, Coyoneda};\nuse karpal_core::hkt::OptionF;\nlet _ = Yoneda::<OptionF, i32, i32>::lift(Some(1)).fmap(|x| x * \"ten\");\n```".to_string(),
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
            selected[0].body.contains("x * \"ten\""),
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

// --- Regressions: the container and fence shapes the hand parser got wrong ---

/// (a) A blockquoted `rust` fence **is** a runnable block: mdBook renders it
/// with the same `class="playground"` runnable wrapper it gives a top-level
/// one, so it must be selected. The old line scanner required the fence to
/// start its line and missed this entirely.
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
/// must not be selected. The old line scanner false-positived here.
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

/// (g) A book that exists but cannot be read is an **error**, not an absence.
///
/// This is the fail-closed regression: the previous code discarded the read
/// error (`Result::ok`), turning a permission error into "no book" and letting
/// the guard pass. Here the
/// classification function is tested directly, so the assertion holds without
/// depending on the repository's book tree.
#[test]
fn unreadable_book_is_an_error_not_an_absence() {
    // A missing path is an absence.
    let missing = std::env::temp_dir().join("karpal-book-guard-no-such-book.md");
    let _ = std::fs::remove_file(&missing);
    assert!(
        read_book(&missing.to_string_lossy())
            .expect("a missing book is not an error")
            .is_none(),
        "a `NotFound` path must classify as absent"
    );

    // A readable path is the book.
    let dir = std::env::temp_dir().join(format!("karpal-book-guard-{}", std::process::id()));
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

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).expect("chmod 000");
        // Root (and some filesystems) ignore mode bits; a guard that cannot be
        // made unreadable here cannot be exercised, so say so and stop.
        if std::fs::read_to_string(&path).is_ok() {
            println!(
                "skip: chmod 000 does not deny reads here (running as root, or the \
                 filesystem ignores mode bits) — the unreadable-book path is not \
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

/// (h) A `rust` fence nested in a footnote definition **is** a runnable block:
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
