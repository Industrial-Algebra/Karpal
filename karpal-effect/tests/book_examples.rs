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

/// Crates whose joint presence in a workspace's `members` identifies it as
/// Karpal's, whatever the manifest declares as its repository: a fork may edit
/// the URL, but it does not rename or drop these.
const SIGNATURE: &[&str] = &[
    "karpal-effect",
    "karpal-proof-derive",
    "karpal-verify-derive",
];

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
/// The checkout is identified by that manifest *itself*, in either of two
/// independent ways: it declares the Karpal repository URL, or its member list
/// carries Karpal's signature ([`SIGNATURE`]) — so a fork that edits the URL is
/// still recognised, and so is a checkout whose derive crates are one day
/// renamed. No other file is consulted. (An earlier version asked whether
/// `karpal-discovery/data/concepts.toml` existed — an unrelated file, whose
/// absence made an otherwise intact checkout look published, and the check
/// skipped silently with a broken chapter in place.)
///
/// The error direction is deliberate: a manifest that looks like Karpal's but
/// lacks a chapter is reported as a failure naming the chapter, never as a
/// reason to look published.
fn classify(manifest_above: Option<&str>) -> Where {
    let Some(text) = manifest_above else {
        return Where::Published;
    };
    // `str::parse` reads a bare TOML *value*; a document needs `from_str`
    let Ok(doc) = toml::from_str::<toml::Value>(text) else {
        return Where::Published;
    };
    let workspace = doc.get("workspace");
    let members: Vec<&str> = workspace
        .and_then(|w| w.get("members"))
        .and_then(toml::Value::as_array)
        .map(|ms| ms.iter().filter_map(|m| m.as_str()).collect())
        .unwrap_or_default();
    let has_signature = SIGNATURE.iter().all(|c| members.contains(c));
    let declares_karpal = workspace
        .and_then(|w| w.get("package"))
        .and_then(|p| p.get("repository"))
        .and_then(toml::Value::as_str)
        .is_some_and(|r| r.trim_end_matches('/') == REPOSITORY);
    if has_signature || declares_karpal {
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
    let here = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    let manifest = |members: &str, repository: &str| {
        format!(
            "[workspace]\nmembers = [{members}]\n[workspace.package]\nrepository = \"{repository}\"\n"
        )
    };
    let signature = "\"karpal-effect\", \"karpal-proof-derive\", \"karpal-verify-derive\"";
    let foreign = "https://example.com/other";

    // no manifest above the crate, or one that is not TOML: nothing to go on
    assert_eq!(classify(None), Published);
    assert_eq!(classify(Some("not toml")), Published);

    // a foreign workspace that merely vendors the crate (and even a few of its
    // siblings, but not Karpal's signature) is not the checkout
    assert_eq!(
        classify(Some(&manifest("\"karpal-effect\"", foreign))),
        Published
    );
    assert_eq!(
        classify(Some(&manifest(
            "\"karpal-core\", \"karpal-effect\"",
            foreign
        ))),
        Published
    );
    assert_eq!(
        classify(Some(&manifest(
            "\"karpal-effect\", \"karpal-proof-derive\"",
            foreign
        ))),
        Published,
        "two of the three signature crates do not make the signature"
    );

    // Karpal's own manifest, abbreviated to the parts read
    assert_eq!(
        classify(Some(&format!(
            "[workspace]\nmembers = [\"karpal-core\", {signature}]\n[workspace.package]\nversion = \"0.9.1\"\nrepository = \"{REPOSITORY}/\"\n"
        ))),
        Source(here.clone())
    );

    // a fork that edited the repository URL is still the checkout: the member
    // list carries the signature
    assert_eq!(
        classify(Some(&manifest(signature, foreign))),
        Source(here.clone())
    );

    // the loud direction, deliberately: a manifest that declares Karpal but
    // lacks the member list is treated as the checkout, so a missing chapter
    // is reported rather than skipped
    assert_eq!(
        classify(Some(&manifest("\"x\"", REPOSITORY))),
        Source(here.clone()),
        "the declared repository alone identifies the checkout"
    );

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
