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
//! Rule: a fenced code block whose language is `rust` — read as CommonMark
//! reads fences, backtick or tilde, so that no spelling of a fence can hide an
//! example from this check — that names the crate (`karpal_effect`) is an
//! example and must compile, verbatim, as the body of a `main`. Blocks that do
//! not name the crate are schematic (trait outlines, representation notes, law
//! notation, bodyless signatures) and are not compiled. The number of examples
//! is asserted, so a new one cannot be added without passing through here.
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
        let examples: Vec<&str> = rust_fences(&text)
            .into_iter()
            .filter(|b| b.contains("karpal_effect"))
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
        for (i, body) in examples.iter().enumerate() {
            let name = format!("{}_{}", label, i + 1);
            let path = scratch.join("src/bin").join(format!("{name}.rs"));
            std::fs::write(&path, wrap(body)).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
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
}

/// The body of every fenced code block in `md` whose language is `rust`.
///
/// Fences are read as CommonMark reads them, which is how mdBook renders them:
/// opened by a line of at least three backticks or tildes, indented by at most
/// three spaces, whose info string — the rest of the line — has `rust` for its
/// language (the text before the first comma; mdBook's attributes such as
/// `no_run` and `ignore` may follow); and closed by a line of at least as many
/// of the same character and nothing else. Backticks and tildes open different
/// kinds of fence, so a fence written inside a block of the other kind is
/// content, never an example of its own. A block that is never closed runs to
/// the end of the chapter.
///
/// Stricter than mdBook in one respect, on purpose: mdBook does not compile a
/// `rust,ignore` block, and this does. A counter-example that must not compile
/// belongs in a fence of another language.
fn rust_fences(md: &str) -> Vec<&str> {
    let mut bodies = Vec::new();
    let mut pos = 0;
    while pos < md.len() {
        let line_end = newline_after(md, pos);
        if let Some((fence_char, width, rust)) = opening_fence(&md[pos..line_end]) {
            let body_start = line_end;
            let mut cursor = body_start;
            let (body_end, after) = loop {
                let l_end = newline_after(md, cursor);
                if closes(&md[cursor..l_end], fence_char, width) {
                    break (cursor, l_end);
                }
                if l_end == md.len() {
                    break (md.len(), md.len()); // never closed
                }
                cursor = l_end;
            };
            if rust {
                bodies.push(&md[body_start..body_end]);
            }
            pos = after;
        } else {
            pos = line_end;
        }
    }
    bodies
}

/// The offset just past the next newline at or after `at`, or the end of `md`.
fn newline_after(md: &str, at: usize) -> usize {
    md[at..].find('\n').map_or(md.len(), |n| at + n + 1)
}

/// Whether a line opens a code fence: if so, with which character, how wide,
/// and whether its language is `rust`.
fn opening_fence(line: &str) -> Option<(char, usize, bool)> {
    let content = unindented(line)?;
    let content = content.trim_end_matches(['\r', '\n']);
    let fence_char = content.chars().next()?;
    if fence_char != '`' && fence_char != '~' {
        return None;
    }
    let width = content.chars().take_while(|c| *c == fence_char).count();
    if width < 3 {
        return None;
    }
    let info = content[width..].trim();
    if fence_char == '`' && info.contains('`') {
        // CommonMark: the info string of a backtick fence holds no backtick
        return None;
    }
    let language = info.split(',').next().unwrap_or("").trim();
    Some((fence_char, width, language == "rust"))
}

/// Whether a line closes a fence of `fence_char` that was opened `width` wide.
fn closes(line: &str, fence_char: char, width: usize) -> bool {
    let Some(content) = unindented(line) else {
        return false;
    };
    let content = content.trim_end_matches(['\r', '\n']);
    let n = content.chars().take_while(|c| *c == fence_char).count();
    n >= width && content[n..].trim().is_empty()
}

/// A line without its leading spaces, if it has at most three of them (more is
/// an indented code block, which is not a fence).
fn unindented(line: &str) -> Option<&str> {
    let content = line.trim_start_matches(' ');
    (line.len() - content.len() <= 3).then_some(content)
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

#[test]
fn fences_are_read_as_markdown_reads_them() {
    let md = concat!(
        "~~~rust\nlet a = karpal_effect::A;\n~~~\n",
        "````rust\nlet b = \"```\";\n````\n",
        "  ```rust,no_run\nlet c = karpal_effect::C;\n   ```\n",
        "```text\n```rust\nlet inside_other_language = 1;\n```\n",
        "````\n~~~~rust\nlet inside_other_width = 1;\n````\n",
        "```rusty\nlet not_a_language = 1;\n```\n",
        "```Rust\nlet not_case_insensitive = 1;\n```\n",
        "```\nlet no_language = 1;\n```\n",
        "    ```rust\n    let indented_code_block = 1;\n    ```\n",
        "```rust\r\nlet d = karpal_effect::D;\r\n```\r\n",
        "```rust\nlet e = karpal_effect::E;\n",
    );
    let bodies = rust_fences(md);
    assert_eq!(
        bodies.iter().map(|b| b.trim()).collect::<Vec<_>>(),
        [
            "let a = karpal_effect::A;",
            "let b = \"```\";",
            "let c = karpal_effect::C;",
            "let d = karpal_effect::D;",
            "let e = karpal_effect::E;",
        ],
        "tilde and four-backtick fences, attributes and CRLF are read; a rust \
         fence inside another block, another language, or an indented code \
         block is not; an unclosed fence runs to the end"
    );

    // a chapter may end on its closing fence, with no newline after it
    assert_eq!(
        rust_fences("```rust\nlet z = karpal_effect::Z;\n```"),
        ["let z = karpal_effect::Z;\n"]
    );
    assert_eq!(
        rust_fences("```rust\nlet unclosed = 1;"),
        ["let unclosed = 1;"]
    );
}

#[test]
fn fence_extraction_matches_the_hand_count() {
    let md = "a\n```rust\nlet x = karpal_effect::foo();\n```\nb\n``` rust\nfn schematic() {}\n```\n```text\nnot rust\n```\n";
    let all = rust_fences(md);
    assert_eq!(all.len(), 2, "the ```text fence is not a rust fence");
    assert_eq!(all[0].trim(), "let x = karpal_effect::foo();");
    assert!(
        rust_fences(md)
            .into_iter()
            .filter(|b| b.contains("karpal_effect"))
            .count()
            == 1
    );
    assert!(rust_fences("no fences").is_empty());
}
