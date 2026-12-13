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
//! Rule: a ` ```rust ` fence that names the crate (`karpal_effect`) is an
//! example and must compile, verbatim, as the body of a `main`. Fences that do
//! not name the crate are schematic (trait outlines, representation notes, law
//! notation, bodyless signatures) and are not compiled. The number of examples
//! is asserted, so a new one cannot be added without passing through here.
//!
//! The check runs whenever the crate is inside the Karpal source checkout,
//! which is detected from the workspace manifest directly above the crate (see
//! [`classify`]); there, a missing chapter is a failure. Outside the checkout —
//! a published crate, or one vendored into another workspace — the book is not
//! alongside and the check skips, saying so.

use std::path::{Path, PathBuf};
use std::process::Command;

/// (chapter label, path relative to the repository root)
const CHAPTERS: &[(&str, &str)] = &[
    ("en", "book/src/reference/effect-system.md"),
    ("ja", "book-ja/src/reference/effect-system.md"),
];

/// Runnable examples per chapter, in file order.
const EXPECTED: &[(&str, usize)] = &[("en", 5), ("ja", 1)];

/// Everything this test reads, relative to the checkout root.
const REQUIRED: &[&str] = &[
    "book/src/reference/effect-system.md",
    "book-ja/src/reference/effect-system.md",
    "karpal-core/Cargo.toml",
];

/// The Karpal repository, as the root `Cargo.toml` declares it.
const REPOSITORY: &str = "https://github.com/Industrial-Algebra/Karpal";

#[test]
fn every_runnable_book_example_compiles() {
    let root = match source_checkout() {
        Where::Published => {
            eprintln!("skipping: the crate is not inside the Karpal source checkout");
            return;
        }
        Where::Source(root) => root,
    };
    // Inside the checkout every input of this test is required; a missing one
    // is a failure to report, never a reason to look published.
    for rel in REQUIRED {
        let path = root.join(rel);
        assert!(
            path.exists(),
            "{} is missing from the Karpal checkout at {}",
            path.display(),
            root.display()
        );
    }
    let scratch = scratch_dir();
    write_scratch_manifest(&root, &scratch);

    let mut bins = Vec::new();
    for (label, rel) in CHAPTERS {
        let text = std::fs::read_to_string(root.join(rel)).unwrap_or_else(|e| {
            panic!(
                "{}: {e} (required inside the checkout)",
                root.join(rel).display()
            )
        });
        let examples: Vec<&str> = rust_fences(&text)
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

/// Every ` ```rust ` fence body in `md`.
fn rust_fences(md: &str) -> impl Iterator<Item = &str> {
    let mut rest = md;
    std::iter::from_fn(move || {
        loop {
            let start = rest.find("```")?;
            let after = &rest[start + 3..];
            // the language is `rust` (the book writes "``` rust", with a space)
            if !after.trim_start().starts_with("rust") {
                rest = after;
                continue;
            }
            // info string runs to the end of the line
            let nl = after.find('\n')?;
            let body_start = &after[nl + 1..];
            let end = body_start.find("\n```")?;
            let body = &body_start[..end];
            rest = &body_start[end + 4..];
            // ```rust,no_run / ```rust,ignore are still examples; other info
            // strings (none today) would be skipped explicitly
            return Some(body);
        }
    })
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

fn write_scratch_manifest(root: &Path, scratch: &Path) {
    let effect = root.join("karpal-effect");
    let core = root.join("karpal-core");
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

/// Whether this crate sits inside the Karpal source checkout.
#[derive(Debug, PartialEq)]
enum Where {
    /// Not in the checkout — a published crate, or one vendored into another
    /// workspace. The book is not alongside; there is nothing to compile.
    Published,
    /// In the checkout, rooted at the given path.
    Source(PathBuf),
}

/// Decide from the workspace manifest directly above the crate, if there is
/// one.
///
/// The checkout is identified by that manifest *itself*: it lists
/// `karpal-effect` among its members and declares the Karpal repository URL.
/// No other file is consulted. (An earlier version asked whether
/// `karpal-discovery/data/concepts.toml` existed — an unrelated file, whose
/// absence made an otherwise intact checkout look published, and the check
/// skipped silently with a broken chapter in place.)
fn classify(manifest_above: Option<&str>) -> Where {
    let Some(text) = manifest_above else {
        return Where::Published;
    };
    // `str::parse` reads a bare TOML *value*; a document needs `from_str`
    let Ok(doc) = toml::from_str::<toml::Value>(text) else {
        return Where::Published;
    };
    let workspace = doc.get("workspace");
    let lists_this_crate = workspace
        .and_then(|w| w.get("members"))
        .and_then(toml::Value::as_array)
        .is_some_and(|ms| ms.iter().any(|m| m.as_str() == Some("karpal-effect")));
    let is_karpal = workspace
        .and_then(|w| w.get("package"))
        .and_then(|p| p.get("repository"))
        .and_then(toml::Value::as_str)
        .is_some_and(|r| r.trim_end_matches('/') == REPOSITORY);
    if lists_this_crate && is_karpal {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("the crate directory has a parent")
            .to_path_buf();
        Where::Source(root)
    } else {
        Where::Published
    }
}

fn source_checkout() -> Where {
    let manifest_above = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(|p| p.join("Cargo.toml"));
    classify(
        manifest_above
            .and_then(|m| std::fs::read_to_string(m).ok())
            .as_deref(),
    )
}

#[test]
fn checkout_detection_reads_the_workspace_manifest_itself() {
    use Where::*;
    let vendored = "[workspace]\nmembers = [\"karpal-effect\"]\n[workspace.package]\nrepository = \"https://example.com/other\"\n";
    let not_a_member = format!(
        "[workspace]\nmembers = [\"x\"]\n[workspace.package]\nrepository = \"{REPOSITORY}\"\n"
    );
    let karpal = format!(
        "[workspace]\nmembers = [\"karpal-core\", \"karpal-effect\"]\n[workspace.package]\nversion = \"0.9.1\"\nrepository = \"{REPOSITORY}/\"\n"
    );
    let here = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();

    assert_eq!(classify(None), Published);
    assert_eq!(classify(Some("not toml")), Published);
    // a foreign workspace that merely vendors the crate is not the checkout
    assert_eq!(classify(Some(vendored)), Published);
    // the repository matches but the crate is not a member: not this layout
    assert_eq!(classify(Some(&not_a_member)), Published);
    // what the Karpal root manifest says, abbreviated to the parts read
    assert_eq!(classify(Some(&karpal)), Source(here.clone()));
    // and read from disk rather than assumed — whichever way it goes, a
    // detected checkout is rooted at this crate's parent directory. (This
    // must also hold for a published or vendored crate, where the answer is
    // `Published`; asserting `Source` here would fail there.)
    if let Source(root) = source_checkout() {
        assert_eq!(root, here);
    }
}

#[test]
fn fence_extraction_matches_the_hand_count() {
    let md = "a\n```rust\nlet x = karpal_effect::foo();\n```\nb\n``` rust\nfn schematic() {}\n```\n```text\nnot rust\n```\n";
    let all: Vec<&str> = rust_fences(md).collect();
    assert_eq!(all.len(), 2, "the ```text fence is not a rust fence");
    assert_eq!(all[0].trim(), "let x = karpal_effect::foo();");
    assert!(
        rust_fences(md)
            .filter(|b| b.contains("karpal_effect"))
            .count()
            == 1
    );
    assert_eq!(rust_fences("no fences").count(), 0);
}
