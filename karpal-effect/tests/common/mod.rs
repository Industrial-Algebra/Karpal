// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Shared by the tests that read files which exist only in the repository.
//!
//! `book_examples` compiles the mdBook chapters; `catalog_symbols` checks the
//! discovery catalog against the crate's exports. Neither file ships with a
//! published crate, so both must skip there — and both must *not* skip inside
//! a source checkout, where a missing file is exactly the drift they exist to
//! catch. Deciding which situation holds is this module's job.
//!
//! "Which workspace does this crate belong to, and who are its members?" is
//! answered by asking Cargo (`cargo metadata --no-deps`: tens of milliseconds,
//! no dependency resolution). An earlier version parsed the manifest one
//! directory up and compared its `members` strings with crate names; that read
//! a fork using `members = ["karpal-*"]` or `"./karpal-effect"` — both ordinary
//! Cargo — as a published crate, and skipped with a broken chapter in place.
//! Globs, prefixes and nested paths are Cargo's to interpret.
//!
//! * A **single-package workspace** — this crate on its own — is *published*:
//!   that is a crates.io tarball, and equally the isolated copy `cargo package`
//!   verifies.
//! * Otherwise the workspace is **Karpal's** on any one of three independent
//!   kinds of evidence that its root is the Karpal repository, so that no single
//!   edit to the repository's metadata can hide it: its root manifest declares
//!   the Karpal repository URL (*declared*); its members carry the signature
//!   ([`SIGNATURE`]: this crate together with the two proc-macro crates —
//!   *compositional*); or its root holds one of the repository's own files that
//!   neither guard reads — one of its two mdBook configurations, titled Karpal,
//!   or its design note ([`BOOKS`], [`DESIGN_NOTE`] — *physical*).
//!
//! Each kind has failed on its own in an earlier round: a fork edits the URL
//! (round 3); writes its members as a glob or with `./` (round 4 — which is why
//! Cargo, not this file, reads them); or excludes one proc-macro crate from the
//! workspace (round 5 — which is why the member set is no longer the only
//! compositional evidence). For a real checkout to be misread as published it
//! would now take all three: the URL edited, the signature broken, and every
//! marker removed.
//!
//! The error direction is deliberate: a workspace that looks like Karpal's but
//! lacks a required file is reported as a failure naming the file, never as a
//! reason to look published. Nothing here fails silently — if Cargo cannot be
//! run or its answer cannot be read, that is reported too.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The Karpal repository, as a root `Cargo.toml` may declare it.
const REPOSITORY: &str = "https://github.com/Industrial-Algebra/Karpal";

/// Whether a declared repository is the Karpal repository's: the same URL,
/// modulo a trailing slash and a `.git` suffix — the spellings git tooling
/// writes for one location. Compared exactly otherwise.
fn declares_karpal(repository: &str) -> bool {
    let url = repository.trim_end_matches('/');
    let url = url.strip_suffix(".git").unwrap_or(url);
    url == REPOSITORY
}

/// Package names whose joint presence among a workspace's members identifies
/// it as Karpal's, whatever the manifest declares as its repository.
const SIGNATURE: &[&str] = &[
    "karpal-effect",
    "karpal-proof-derive",
    "karpal-verify-derive",
];

/// The mdBook configurations, root-relative, of the repository's two books.
const BOOKS: &[&str] = &["book.toml", "book-ja/book.toml"];

/// What the two books are titled ([book].title in their configurations).
const BOOK_TITLE: &str = "Karpal";

/// A design note of the repository, specific by name alone.
const DESIGN_NOTE: &str = "docs/design/structured-emptiness.md";

/// Whether this crate sits inside the Karpal source checkout.
#[derive(Debug, PartialEq)]
pub enum Where {
    /// Not in the checkout — a published crate, or one vendored into another
    /// workspace. Repository-only files are not alongside; nothing to check.
    Published,
    /// In the checkout, as Cargo sees it.
    Source(Checkout),
}

/// The checkout, as Cargo reports it.
#[derive(Debug, PartialEq)]
pub struct Checkout {
    /// The workspace root.
    pub root: PathBuf,
    /// Each member package by name, and the directory holding its manifest.
    /// Taken from Cargo, so a flat or nested layout needs no special case.
    pub packages: BTreeMap<String, PathBuf>,
}

impl Checkout {
    /// The directory of the member package `name`, if the workspace has it.
    pub fn package_dir(&self, name: &str) -> Option<&Path> {
        self.packages.get(name).map(PathBuf::as_path)
    }
}

/// The decision, from what Cargo reports: `root` is the workspace root, `here`
/// this crate's directory, `members` the member package names, `repository`
/// what the root manifest declares (if anything), and `marker` whether the root
/// holds one of the repository's own files (see [`has_repository_marker`]).
pub fn is_karpal(
    root: &Path,
    here: &Path,
    members: &[String],
    repository: Option<&str>,
    marker: bool,
) -> bool {
    if root == here {
        // The crate is the whole workspace: a published crate verifies and
        // tests exactly like this.
        return false;
    }
    let has_signature = SIGNATURE.iter().all(|c| members.iter().any(|m| m == c));
    let declared = repository.is_some_and(declares_karpal);
    has_signature || declared || marker
}

/// Whether `root` holds one of the repository's marker files: one of its two
/// books, or its design note.
///
/// A marker is positive evidence only: a file that cannot be read contributes
/// nothing, and is not an error (no guard reads these files).
fn has_repository_marker(root: &Path) -> bool {
    BOOKS.iter().any(|book| titles_karpal(root, book)) || root.join(DESIGN_NOTE).is_file()
}

/// Whether the mdBook configuration at `root/book` has `[book].title` equal to
/// [`BOOK_TITLE`].
///
/// The configuration is read as TOML, never searched as text: a comment quoting
/// the upstream title does not title the book, and the spelling of the quotes or
/// of the whitespace around `=` does not matter.
fn titles_karpal(root: &Path, book: &str) -> bool {
    std::fs::read_to_string(root.join(book))
        .ok()
        .and_then(|text| toml::from_str::<toml::Value>(&text).ok())
        .is_some_and(|config| {
            config
                .get("book")
                .and_then(|b| b.get("title"))
                .and_then(toml::Value::as_str)
                == Some(BOOK_TITLE)
        })
}

/// Ask Cargo, then decide with [`is_karpal`].
pub fn source_checkout() -> Where {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let cargo = cargo_binary();
    let out = Command::new(&cargo)
        .current_dir(here)
        .args(["metadata", "--no-deps", "--format-version", "1"])
        .output()
        .unwrap_or_else(|e| {
            panic!(
                "could not run {} to identify the workspace: {e}",
                cargo.display()
            )
        });
    assert!(
        out.status.success(),
        "`cargo metadata --no-deps` failed in {}:\n{}",
        here.display(),
        String::from_utf8_lossy(&out.stderr)
    );
    let doc: serde_json::Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("`cargo metadata` printed invalid JSON: {e}"));
    let root = PathBuf::from(
        doc["workspace_root"]
            .as_str()
            .expect("cargo metadata reports `workspace_root`"),
    );
    let member_ids: Vec<&str> = doc["workspace_members"]
        .as_array()
        .expect("cargo metadata reports `workspace_members`")
        .iter()
        .filter_map(|id| id.as_str())
        .collect();
    let mut packages = BTreeMap::new();
    for p in doc["packages"]
        .as_array()
        .expect("cargo metadata reports `packages`")
    {
        let Some(id) = p["id"].as_str() else { continue };
        if !member_ids.contains(&id) {
            continue;
        }
        let name = p["name"].as_str().expect("a member package has a name");
        let manifest = PathBuf::from(
            p["manifest_path"]
                .as_str()
                .expect("a member has a manifest_path"),
        );
        packages.insert(
            name.to_owned(),
            manifest
                .parent()
                .expect("a manifest has a directory")
                .to_path_buf(),
        );
    }
    // Cargo has just parsed this manifest; failing to read it here is a fault
    // of this file, and is reported rather than taken as "no repository".
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).unwrap_or_else(|e| {
        panic!(
            "{}: {e} (Cargo identified it as the workspace root)",
            root.join("Cargo.toml").display()
        )
    });
    let repository = toml::from_str::<toml::Value>(&manifest)
        .expect("the workspace root manifest is valid TOML (Cargo parsed it)")
        .get("workspace")
        .and_then(|w| w.get("package"))
        .and_then(|p| p.get("repository"))
        .and_then(|r| r.as_str())
        .map(str::to_owned);
    let members: Vec<String> = packages.keys().cloned().collect();
    if is_karpal(
        &root,
        here,
        &members,
        repository.as_deref(),
        has_repository_marker(&root),
    ) {
        Where::Source(Checkout { root, packages })
    } else {
        Where::Published
    }
}

/// Read a file that must exist in a source checkout, or fail naming it.
pub fn require(root: &Path, rel: &str) -> String {
    let path = root.join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "{}: {e} — required inside the Karpal checkout at {}",
            path.display(),
            root.display()
        )
    })
}

/// The cargo that built this test, falling back to whatever is on `PATH`.
fn cargo_binary() -> PathBuf {
    let built_with = PathBuf::from(env!("CARGO"));
    if built_with.exists() {
        built_with
    } else {
        PathBuf::from("cargo")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn members(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_decision_reads_what_cargo_reports() {
        let root = Path::new("/repo");
        let here = Path::new("/repo/karpal-effect");
        let signature = members(&[
            "karpal-core",
            "karpal-effect",
            "karpal-proof-derive",
            "karpal-verify-derive",
        ]);
        let fork = "https://example.org/my-fork";

        // the crate on its own is never the checkout, whatever else is true:
        // a tarball, or the copy `cargo package` verifies
        assert!(!is_karpal(
            here,
            here,
            &members(&["karpal-effect"]),
            Some(REPOSITORY),
            true
        ));

        // Karpal's workspace: each kind of evidence on its own suffices …
        assert!(is_karpal(root, here, &signature, Some(REPOSITORY), true));
        assert!(
            is_karpal(root, here, &signature, Some(fork), false),
            "signature alone"
        );
        assert!(
            is_karpal(root, here, &[], Some(&format!("{REPOSITORY}/")), false),
            "URL alone, slash tolerated"
        );
        assert!(
            is_karpal(root, here, &[], Some(&format!("{REPOSITORY}.git")), false),
            "URL alone, .git suffix tolerated"
        );
        assert!(
            !declares_karpal(&format!("{REPOSITORY}-mirror")),
            "another repository is not this one"
        );
        assert!(
            is_karpal(root, here, &[], None, true),
            "a repository file alone"
        );
        // … and none of them is required
        assert!(is_karpal(root, here, &signature, None, false));

        // round 5, F24: a fork that edits the URL and excludes one proc-macro
        // crate from the workspace is still the checkout — the books are right
        // there, and so is the repository's own material
        let without_proof_derive = members(&[
            "karpal-core",
            "karpal-effect",
            "karpal-verify-derive",
            "karpal-discovery",
        ]);
        assert!(
            is_karpal(root, here, &without_proof_derive, Some(fork), true),
            "exclusion of one signature crate must not hide the checkout"
        );

        // nothing that says Karpal: not the checkout
        assert!(!is_karpal(
            root,
            here,
            &without_proof_derive,
            Some(fork),
            false
        ));
        assert!(!is_karpal(
            root,
            here,
            &members(&["karpal-core", "karpal-effect"]),
            Some(fork),
            false
        ));
        assert!(!is_karpal(
            root,
            here,
            &members(&["karpal-effect", "karpal-proof-derive"]),
            Some(fork),
            false
        ));
        assert!(!is_karpal(
            root,
            here,
            &members(&["karpal-effect"]),
            None,
            false
        ));
    }

    /// The markers are files of this repository, not names any Rust project
    /// might have — and a title is a value in a configuration, not a line of
    /// text. A downstream adapting Karpal's mdBook configuration keeps its own
    /// title; a retained comment quoting the upstream one is not a declaration.
    #[test]
    fn a_book_is_karpal_s_when_its_title_is_and_only_then() {
        let tmp =
            std::env::temp_dir().join(format!("karpal-effect-markers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("docs/design")).unwrap();
        let book = tmp.join("book.toml");
        assert!(!has_repository_marker(&tmp), "an empty root has no marker");

        let not_karpal = [
            "[book]\ntitle = \"Someone Else's Book\"\n",
            "[book]\ntitle = \"Consumer Manual\"\n\n# Adapted from upstream: title = \"Karpal\"\n",
            "# title = \"Karpal\"\n[book]\ntitle = \"Consumer Manual\"\n",
            "[book]\nauthors = [\"title = \\\"Karpal\\\"\"]\n",
            "[other]\ntitle = \"Karpal\"\n",
            "[book]\ntitle = 42\n",
            "[book]\ntitle = \"Karpal\"\ntrailing garbage =\n",
            "",
        ];
        for text in not_karpal {
            std::fs::write(&book, text).unwrap();
            assert!(!has_repository_marker(&tmp), "not evidence: {text:?}");
        }

        let karpal = [
            "[book]\ntitle = \"Karpal\"\n",
            "[book]\ntitle = 'Karpal'\n",
            "[book]\r\ntitle=\"Karpal\"\r\n",
            "[book]\nauthors = []\nlanguage = \"en\"\ntitle   =   \"Karpal\"   # the title\n",
            "[output.html]\ndefault-theme = \"light\"\n\n[book]\ntitle = \"Karpal\"\n",
        ];
        for text in karpal {
            std::fs::write(&book, text).unwrap();
            assert!(
                has_repository_marker(&tmp),
                "the book is titled Karpal: {text:?}"
            );
        }
        std::fs::remove_file(&book).unwrap();
        assert!(!has_repository_marker(&tmp));

        std::fs::create_dir_all(tmp.join("book-ja")).unwrap();
        std::fs::write(
            tmp.join("book-ja/book.toml"),
            "[book]\ntitle = \"Karpal\"\n",
        )
        .unwrap();
        assert!(
            has_repository_marker(&tmp),
            "the Japanese book alone is evidence"
        );
        std::fs::remove_dir_all(tmp.join("book-ja")).unwrap();

        std::fs::write(tmp.join(DESIGN_NOTE), "# Structured emptiness\n").unwrap();
        assert!(
            has_repository_marker(&tmp),
            "the design note alone is evidence"
        );
        std::fs::remove_file(tmp.join(DESIGN_NOTE)).unwrap();
        std::fs::create_dir(tmp.join(DESIGN_NOTE)).unwrap();
        assert!(
            !has_repository_marker(&tmp),
            "a directory of that name is not the note"
        );
        std::fs::remove_dir_all(&tmp).unwrap();
    }

    /// The decision as actually made for this test's own situation: whichever
    /// way it goes, a detected checkout is rooted above this crate, is not the
    /// crate directory itself, and lists this crate among its members. (Must
    /// hold for a published crate too, where the answer is `Published`;
    /// asserting `Source` here would fail there.)
    #[test]
    fn the_checkout_asked_of_cargo_is_this_crate_s_workspace_or_nothing() {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        if let Where::Source(co) = source_checkout() {
            assert_ne!(co.root, here);
            assert_eq!(co.package_dir("karpal-effect"), Some(here));
            assert!(
                co.package_dir("karpal-core").is_some(),
                "Karpal's workspace has karpal-core"
            );
        }
    }

    /// The wiring, checked where it can be checked independently of the
    /// detector: when the manifest directly above this crate declares the
    /// Karpal repository — read here with plain TOML, no Cargo — the detector
    /// must report the checkout, rooted exactly there. (Round 5's finding
    /// showed every test can pass while the guards skip; this one cannot.)
    /// In any other situation — a fork's URL, a published crate — it asserts
    /// nothing, because nothing can be established without the detector.
    #[test]
    fn where_the_manifest_above_declares_karpal_the_checkout_is_recognised() {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        let above = here.parent().map(|p| p.join("Cargo.toml"));
        let declares = above
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|t| toml::from_str::<toml::Value>(&t).ok())
            .and_then(|d| {
                d.get("workspace")?
                    .get("package")?
                    .get("repository")?
                    .as_str()
                    .map(declares_karpal)
            })
            .unwrap_or(false);
        if !declares {
            eprintln!(
                "the manifest above does not declare the Karpal repository; nothing to assert"
            );
            return;
        }
        match source_checkout() {
            Where::Source(co) => assert_eq!(co.root, here.parent().unwrap()),
            Where::Published => panic!(
                "the manifest directly above declares the Karpal repository, \
                 yet the crate was taken for published"
            ),
        }
    }
}
