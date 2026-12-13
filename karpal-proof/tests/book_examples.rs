// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Every Rust block in the two `proof-verification` chapters compiles, as
//! mdBook would compile it.
//!
//! Round 1 F13 and Round 2 R2-4 were the same defect: a book example calling a
//! constructor this crate no longer has (`Proven::new`, then
//! `Proven::from_monoid`), with no test compiling the *chapter*. This guard
//! reads the chapters the deployed site renders and compiles each Rust fence
//! verbatim as the body of a `main`, against this crate, `karpal-core`,
//! `karpal-algebra` and `karpal-verify` as mdBook's playground would.
//!
//! It is fail-closed. A fence is compiled only when its info string is one
//! of the spellings in [`RUNNABLE`]; any other — a brace attribute, a
//! `tag=value`, an unknown word — stops the test naming the line, rather than
//! being guessed at (the alternative, transcribing mdBook's fence lexer, was
//! tried in the effect audit and found wrong five rounds running; see
//! `karpal-effect/tests/book_examples.rs`). The number of fences per chapter
//! is asserted so a new example cannot be added without passing through here.
//!
//! The check runs when the crate is inside the Karpal source checkout; a
//! published or vendored crate has no book alongside and the test skips.

use std::path::{Path, PathBuf};
use std::process::Command;

/// (chapter label, chapter path relative to the repository root).
const CHAPTERS: &[(&str, &str)] = &[
    ("en", "book/src/reference/proof-verification.md"),
    ("ja", "book-ja/src/reference/proof-verification.md"),
];

/// Runnable fences per chapter, in file order. EN and JA carry the same nine
/// examples; the JA prose differs, the code does not.
const EXPECTED: &[(&str, usize)] = &[("en", 9), ("ja", 9)];

/// The only info strings this guard compiles, each as plain mdBook renders it.
/// Everything else is refused.
const RUNNABLE: &[&str] = &["rust", "rust,ignore", "rust ignore"];

#[test]
fn every_rust_block_in_the_proof_chapters_compiles() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let Some(root) = source_checkout(manifest) else {
        eprintln!("skipping: the crate is not inside the Karpal source checkout");
        return;
    };
    let scratch = scratch_dir("proof-chapters");
    let ws = manifest.parent().unwrap().canonicalize().unwrap();
    std::fs::write(
        scratch.join("Cargo.toml"),
        format!(
            "[package]\nname = \"karpal-proof-book\"\nedition = \"2024\"\npublish = false\n\n[workspace]\n\n\
             [dependencies]\nkarpal-proof = {{ path = {:?}, features = [\"derive\"] }}\n\
             karpal-core = {{ path = {:?} }}\nkarpal-algebra = {{ path = {:?} }}\n\
             karpal-verify = {{ path = {:?} }}\n",
            ws.join("karpal-proof"),
            ws.join("karpal-core"),
            ws.join("karpal-algebra"),
            ws.join("karpal-verify")
        ),
    )
    .unwrap();
    std::fs::create_dir_all(scratch.join("src/bin")).unwrap();
    std::fs::write(scratch.join("src/lib.rs"), "").unwrap();

    let mut failures = Vec::new();
    for (label, rel) in CHAPTERS {
        let text = std::fs::read_to_string(root.join(rel))
            .unwrap_or_else(|e| panic!("the chapter {rel} is missing: {e}"));
        let blocks = rust_fences(&text, rel);
        let expected = EXPECTED
            .iter()
            .find(|(l, _)| l == label)
            .map(|(_, n)| *n)
            .unwrap_or_else(|| panic!("no expected count for chapter {label}"));
        assert_eq!(
            blocks.len(),
            expected,
            "{rel}: the number of Rust fences changed; extend EXPECTED and read the new example"
        );
        for (line, _info, body) in &blocks {
            let name = format!("{label}_{line}");
            std::fs::write(
                scratch.join("src/bin").join(format!("{name}.rs")),
                wrapped(body),
            )
            .unwrap();
            let out = Command::new(env!("CARGO"))
                .current_dir(&scratch)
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
    assert!(
        failures.is_empty(),
        "book examples that do not compile:\n{}",
        failures.join("\n")
    );
}

/// The repository root: the first ancestor of the crate that contains
/// `book/src/reference/proof-verification.md`, or `None` when published.
fn source_checkout(manifest: &Path) -> Option<PathBuf> {
    manifest.ancestors().find_map(|dir| {
        let chapter = dir.join(CHAPTERS[0].1);
        chapter.is_file().then(|| dir.to_path_buf())
    })
}

/// The runnable Rust fences of `text`: (line number of the opening fence, info
/// string, body). Panics on any fence whose info string is not runnable, or
/// is a Rust fence with a spelling this guard has not verified.
fn rust_fences(text: &str, rel: &str) -> Vec<(usize, String, String)> {
    let mut blocks = Vec::new();
    let mut lines = text.lines().enumerate().peekable();
    while let Some((i, line)) = lines.next() {
        let Some(info) = line.trim_start().strip_prefix("```") else {
            continue;
        };
        let info = info.trim();
        if info.is_empty() || NON_RUST.contains(&info) {
            // a non-Rust fence: skip to its close
            for (_, l) in lines.by_ref() {
                if l.trim() == "```" {
                    break;
                }
            }
            continue;
        }
        assert!(
            RUNNABLE.contains(&info),
            "{rel}:{}: fence info string `{info}` is not a spelling this guard has verified; add it to RUNNABLE only after checking how mdBook renders it",
            i + 1
        );
        let mut body = Vec::new();
        let mut closed = false;
        for (_, l) in lines.by_ref() {
            if l.trim() == "```" {
                closed = true;
                break;
            }
            body.push(l.to_string());
        }
        assert!(closed, "{rel}:{}: unclosed fence", i + 1);
        blocks.push((i + 1, info.to_string(), body.join("\n")));
    }
    blocks
}

/// Info strings that are certainly not Rust, so their bodies are skipped.
const NON_RUST: &[&str] = &[
    "text", "toml", "json", "bash", "sh", "console", "lean", "smt2",
];

/// A fence body as mdBook's playground wraps it: rustdoc's hidden-line rule,
/// then the whole body inside a `main`. An inner attribute cannot live inside
/// a `fn`, and no chapter uses one; the guard stops rather than guess.
fn wrapped(body: &str) -> String {
    let mut visible = Vec::new();
    for line in body.lines() {
        let t = line.trim_start();
        if t == "#" {
            continue;
        }
        if let Some(rest) = t.strip_prefix("# ") {
            visible.push(format!("{}{}", &line[..line.len() - t.len()], rest));
        } else {
            visible.push(line.to_string());
        }
    }
    let text = visible.join("\n");
    assert!(
        !text.lines().any(|l| l.trim_start().starts_with("#![")),
        "a book example carries an inner attribute; extend `wrapped` for it"
    );
    format!("fn main() {{\n{text}\n}}\n")
}

/// A throwaway directory for this guard's artifacts, under `target/`.
fn scratch_dir(purpose: &str) -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest.join("..").join("target"));
    let dir = target.join("karpal-proof-book").join(purpose);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
