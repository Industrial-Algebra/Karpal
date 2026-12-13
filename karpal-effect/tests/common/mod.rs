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
//! * Otherwise the workspace is **Karpal's** if its members carry the signature
//!   ([`SIGNATURE`]: this crate together with the two proc-macro crates, which
//!   a fork keeps even when it edits its URL) or its root manifest declares the
//!   Karpal repository URL.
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

/// Package names whose joint presence among a workspace's members identifies
/// it as Karpal's, whatever the manifest declares as its repository.
const SIGNATURE: &[&str] = &[
    "karpal-effect",
    "karpal-proof-derive",
    "karpal-verify-derive",
];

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
/// this crate's directory, `members` the member package names, and
/// `repository` what the root manifest declares (if anything).
pub fn is_karpal(root: &Path, here: &Path, members: &[String], repository: Option<&str>) -> bool {
    if root == here {
        // The crate is the whole workspace: a published crate verifies and
        // tests exactly like this.
        return false;
    }
    let has_signature = SIGNATURE.iter().all(|c| members.iter().any(|m| m == c));
    let declares_karpal = repository.is_some_and(|r| r.trim_end_matches('/') == REPOSITORY);
    has_signature || declares_karpal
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
    if is_karpal(&root, here, &members, repository.as_deref()) {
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

        // the crate on its own: a tarball, or the copy `cargo package` verifies
        assert!(!is_karpal(
            here,
            here,
            &members(&["karpal-effect"]),
            Some(REPOSITORY)
        ));

        // Karpal's workspace
        assert!(is_karpal(root, here, &signature, Some(REPOSITORY)));
        // a fork that edited the URL: the member list still carries the signature
        assert!(is_karpal(root, here, &signature, Some(fork)));
        // no `repository` declared at all
        assert!(is_karpal(root, here, &signature, None));
        // the URL with a trailing slash
        assert!(is_karpal(root, here, &[], Some(&format!("{REPOSITORY}/"))));

        // a foreign workspace that merely vendors this crate and a sibling
        assert!(!is_karpal(
            root,
            here,
            &members(&["karpal-core", "karpal-effect"]),
            Some(fork)
        ));
        // two of the three signature crates do not make the signature
        assert!(
            !is_karpal(
                root,
                here,
                &members(&["karpal-effect", "karpal-proof-derive"]),
                Some(fork)
            ),
            "two of three is not the signature"
        );
        // unrelated workspace, no repository declared
        assert!(!is_karpal(root, here, &members(&["karpal-effect"]), None));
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
}
