//! Guard: the book's runnable examples are the ones `cargo test --doc` compiles.
//!
//! `book/src/reference/free-constructions.md` and its Japanese translation
//! (`book-ja/src/reference/free-constructions.md`) carry examples readers are
//! expected to run. `cargo test --doc -p karpal-free` can only compile code
//! that lives inside the crate, so every example is copied verbatim into
//! `karpal-free/book-examples.md`, which `src/lib.rs` includes as a doctest
//! source under `cfg(doctest)`. This test keeps the two in step.
//!
//! **The rule is opt-out.** Every fence whose info string is exactly `rust`,
//! or begins with `rust,` and does not carry the `ignore` attribute, is a
//! runnable example and must appear in the copy. A schematic — a fence that
//! cannot compile standalone — opts out explicitly, in the book, with
//! ` ```rust,ignore `. Nothing about a fence's *body* decides selection: the
//! first line may be a comment, a blank line, a hidden `#` line, an indented
//! `use`, a `struct`/`fn`/attribute, a fully-qualified expression, or a grouped
//! import, and it is still selected. Selection is by the info string alone.
//!
//! The inventory is **derived** on every run from the books themselves — there
//! is no embedded count to keep in sync. Adding a runnable example to a book
//! without copying it fails here, naming it; leaving an `ignore`-marked fence
//! in the copy fails here too (rustdoc would silently drop it).
//!
//! The books are read from disk at **runtime**, not with `include_str!`: this
//! test also ships in the published crate, where the repository's `book/`
//! directory does not exist. Absent books are skipped with a printed line.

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

/// A fence opening: the fence character, the run length, and the info string.
///
/// Both CommonMark fence styles are recognised — backticks and tildes — so a
/// `~~~rust` block is an example like any ` ```rust ` one (mdBook renders and
/// treats both identically).
fn fence_open(line: &str) -> Option<(char, usize, String)> {
    let trimmed = line.trim_start();
    let ch = trimmed.chars().next()?;
    if ch != '`' && ch != '~' {
        return None;
    }
    let run = trimmed.chars().take_while(|c| *c == ch).count();
    if run < 3 {
        return None;
    }
    Some((ch, run, trimmed[run..].trim().to_string()))
}

/// Every fenced code block in `md`, in order.
fn fences(md: &str) -> Vec<Fence> {
    let lines: Vec<&str> = md.lines().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let Some((ch, run, info)) = fence_open(lines[i]) else {
            i += 1;
            continue;
        };
        let start = i + 1;
        let mut end = start;
        while end < lines.len() {
            let closing = lines[end].trim();
            let ch_run = closing.chars().take_while(|c| *c == ch).count();
            if ch_run >= run && closing.chars().all(|c| c == ch) {
                break;
            }
            end += 1;
        }
        out.push(Fence {
            line: i + 1,
            info,
            body: lines[start..end].join("\n"),
        });
        i = end + 1;
    }
    out
}

/// Is `info` a fence the copy must compile?
///
/// Exactly `rust`, or `rust,<attributes>` that do not include `ignore`.
/// `no_run` is selected: it must still compile.
fn is_runnable(info: &str) -> bool {
    info == "rust" || (info.starts_with("rust,") && !info.contains("ignore"))
}

/// The runnable fences of `md` — the inventory.
fn runnable(md: &str) -> Vec<Fence> {
    fences(md)
        .into_iter()
        .filter(|f| is_runnable(&f.info))
        .collect()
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
    let present: Vec<(&str, String)> = BOOKS
        .iter()
        .filter_map(|p| std::fs::read_to_string(p).ok().map(|md| (*p, md)))
        .collect();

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

    // 1. Every runnable book fence is in the copy, named if it is not.
    for (path, md) in &present {
        let label = book_label(path);
        for f in runnable(md) {
            assert!(
                copy_fences.iter().any(|c| c.body == f.body),
                "{label} {} is runnable (it carries no `ignore` attribute) but is \
                 not copied into karpal-free/book-examples.md — copy it over so \
                 `cargo test --doc` compiles it",
                describe(&f)
            );
        }
    }

    // 2. The copy carries nothing the books do not: no stale copies, and no
    //    fence a book has since marked `ignore`.
    for f in &copy_fences {
        assert!(
            inventory_bodies.iter().any(|b| **b == f.body),
            "book-examples.md {} is not a runnable fence in either book — it was \
             removed from the book or marked `ignore` there; drop it from the copy",
            describe(f)
        );
    }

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
