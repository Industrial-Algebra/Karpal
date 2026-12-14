// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Shared by this crate's scratch-crate guards (`book_examples`,
//! `soundness`, `derive_soundness`): where their throwaway packages live.
//!
//! Three rules, each learned from a review round.
//!
//! * **A package directory belongs to one invocation.** It is unique per
//!   process and instant and is removed when the [`Scratch`] is dropped — on
//!   success, on a failed assertion, on a refusal, on a panic (Round 4 R4-3:
//!   a fixed name, deleted at start, made two concurrent invocations delete
//!   each other's crates; Round 6 R6-3: with a fixed name and two different
//!   sources, each invocation compiled the other's source; R6-4: an early
//!   refusal left the directory behind).
//!
//! * **A package's name determines its content.** The build cache is shared
//!   and cargo-locked, and cargo identifies a package in a target directory by
//!   name and version: two same-named packages built from different sources
//!   into one cache become one artifact — the second is reported fresh without
//!   compiling and runs the first's tests (Round 6, reproduced standalone).
//!   So [`Scratch::package`] ends every name in a hash of all that determines
//!   the build: the edition, the dependencies, the library source, and
//!   whatever else the caller names. Same name, same build — reuse is then
//!   always correct, and concurrent invocations with identical inputs share
//!   one compile.
//!
//! * **The cache is partitioned by build context.** Artifacts built by one
//!   compiler cannot be used by another, and cargo's lock covers a build, not
//!   a doctest run to its end: two guards under two pinned nightly toolchains
//!   sharing one cache both failed with E0463, a crate "not found" because the
//!   other run had replaced it (Round 7 F4, reproduced). So the cache
//!   directory is keyed on the cargo binary and on every environment variable
//!   that can select a compiler or change a build — `RUSTUP_TOOLCHAIN`,
//!   `RUSTC`, `RUSTFLAGS`, the other `RUST*` and `CARGO*` variables, and
//!   `PATH` ([`cache_key_of`]). Two invocations in one context share; two in
//!   different contexts never meet.

use std::collections::hash_map::DefaultHasher;
use std::ffi::{OsStr, OsString};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;

/// This invocation's throwaway package directory, and the cargo cache it
/// shares with invocations in the same build context.
pub struct Scratch {
    /// Unique to this invocation; removed on drop.
    pub dir: PathBuf,
    cache: PathBuf,
}

impl Scratch {
    /// A new invocation directory under `target/<area>/`, sharing
    /// `target/<area>/cache-<key>` with every other invocation in the same
    /// build context.
    pub fn new(area: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base = target_dir().join(area);
        let dir = base.join(format!("run-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let vars: Vec<_> = std::env::vars_os().collect();
        Scratch {
            dir,
            cache: base.join(format!("cache-{:016x}", cache_key_of(env!("CARGO"), &vars))),
        }
    }

    /// Write a standalone package in `self.dir/<sub>`: `[package]` with a
    /// name ending in the content hash (see the module documentation),
    /// `edition`, `publish = false`, an empty `[workspace]` so the package is
    /// its own root, `[dependencies]` on `deps` by path, `[dev-dependencies]`
    /// on `dev`, and `src/lib.rs` set to `lib_source`. `also` names anything
    /// else that determines the build (a chapter an `include_str!` reads).
    /// Returns the package directory.
    #[allow(clippy::too_many_arguments)]
    pub fn package(
        &self,
        sub: &str,
        base: &str,
        edition: &str,
        deps: &[(&str, PathBuf)],
        dev: &[(&str, &str)],
        lib_source: &str,
        also: &str,
    ) -> PathBuf {
        let mut hash = DefaultHasher::new();
        base.hash(&mut hash);
        edition.hash(&mut hash);
        for (name, path) in deps {
            name.hash(&mut hash);
            path.hash(&mut hash);
        }
        for (name, version) in dev {
            name.hash(&mut hash);
            version.hash(&mut hash);
        }
        lib_source.hash(&mut hash);
        also.hash(&mut hash);
        let dir = self.dir.join(sub);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        let deps: String = deps
            .iter()
            .map(|(name, path)| format!("{name} = {{ path = {:?} }}\n", path))
            .collect();
        let dev: String = dev
            .iter()
            .map(|(name, version)| format!("{name} = \"{version}\"\n"))
            .collect();
        std::fs::write(
            dir.join("Cargo.toml"),
            format!(
                "[package]\nname = \"{base}-{:016x}\"\nedition = \"{edition}\"\npublish = false\n\n\
                 [workspace]\n\n[dependencies]\n{deps}\n[dev-dependencies]\n{dev}",
                hash.finish()
            ),
        )
        .unwrap();
        std::fs::write(dir.join("src/lib.rs"), lib_source).unwrap();
        dir
    }

    /// Run `cargo` with `args` in `dir`, against the shared cache. The
    /// toolchain is whatever `RUSTUP_TOOLCHAIN` pins for this process,
    /// inherited.
    pub fn cargo(&self, dir: &Path, args: &[&str]) -> Finished {
        let out = Command::new(env!("CARGO"))
            .current_dir(dir)
            .env("CARGO_TARGET_DIR", &self.cache)
            .args(args)
            .output()
            .unwrap_or_else(|e| panic!("spawn cargo {}: {e}", args.join(" ")));
        Finished {
            success: out.status.success(),
            stdout: out.stdout,
            stderr: out.stderr,
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// What a finished `cargo` run produced.
pub struct Finished {
    pub success: bool,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

impl Finished {
    /// Stdout then stderr, lossily decoded.
    pub fn output(&self) -> String {
        format!(
            "{}{}",
            String::from_utf8_lossy(&self.stdout),
            String::from_utf8_lossy(&self.stderr)
        )
    }
}

/// The target directory this test binary was built into: `CARGO_TARGET_DIR`
/// when set, else the workspace's `target/`.
fn target_dir() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest.join("..").join("target"))
}

/// Whether an environment variable can select a compiler or change a build:
/// `PATH`, `CARGO`, and everything under `RUST*` or `CARGO_*`.
fn selects_context(name: &OsStr) -> bool {
    let name = name.to_string_lossy();
    name == "PATH" || name == "CARGO" || name.starts_with("RUST") || name.starts_with("CARGO_")
}

/// The cache's key: the cargo binary and the context-selecting variables,
/// independent of their order.
fn cache_key_of(cargo: &str, vars: &[(OsString, OsString)]) -> u64 {
    let mut selected: Vec<&(OsString, OsString)> = vars
        .iter()
        .filter(|(name, _)| selects_context(name))
        .collect();
    selected.sort();
    let mut hash = DefaultHasher::new();
    cargo.hash(&mut hash);
    for (name, value) in selected {
        name.hash(&mut hash);
        value.hash(&mut hash);
    }
    hash.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn var(name: &str, value: &str) -> (OsString, OsString) {
        (OsString::from(name), OsString::from(value))
    }

    fn key(vars: &[(OsString, OsString)]) -> u64 {
        cache_key_of("/toolchain/bin/cargo", vars)
    }

    #[test]
    fn one_context_one_key_whatever_the_order() {
        let a = [
            var("RUSTUP_TOOLCHAIN", "x"),
            var("PATH", "/bin"),
            var("HOME", "/h"),
        ];
        let mut b = a.clone();
        b.reverse();
        assert_eq!(key(&a), key(&b));
    }

    #[test]
    fn another_compiler_or_build_context_is_another_cache() {
        let base = [var("RUSTUP_TOOLCHAIN", "nightly-a"), var("PATH", "/bin")];
        for other in [
            vec![var("RUSTUP_TOOLCHAIN", "nightly-b"), var("PATH", "/bin")],
            vec![
                var("RUSTUP_TOOLCHAIN", "nightly-a"),
                var("RUSTC", "/elsewhere/rustc"),
            ],
            vec![
                var("RUSTUP_TOOLCHAIN", "nightly-a"),
                var("RUSTFLAGS", "-C opt-level=3"),
            ],
            vec![
                var("RUSTUP_TOOLCHAIN", "nightly-a"),
                var("CARGO_ENCODED_RUSTFLAGS", "-Ccodegen-units=1"),
            ],
            vec![
                var("RUSTUP_TOOLCHAIN", "nightly-a"),
                var("CARGO_BUILD_TARGET", "wasm32-unknown-unknown"),
            ],
            vec![
                var("RUSTUP_TOOLCHAIN", "nightly-a"),
                var("PATH", "/other/bin"),
            ],
        ] {
            assert_ne!(key(&base), key(&other), "{other:?}");
        }
        // What does not select a context does not partition.
        let unrelated = [
            var("RUSTUP_TOOLCHAIN", "nightly-a"),
            var("PATH", "/bin"),
            var("HOME", "/elsewhere"),
        ];
        assert_eq!(key(&base), key(&unrelated));
        // And the cargo binary itself does.
        assert_ne!(
            cache_key_of("/toolchain-a/bin/cargo", &base),
            cache_key_of("/toolchain-b/bin/cargo", &base)
        );
    }
}
