// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Two questions, asked of the compiler in the arguments cargo gives this
//! crate's doctests: does a runnable fence need this crate's name to
//! compile, and does an example stand on its own text?
//!
//! The guard keeps a copy of the books' optics examples inside the crate,
//! where `cargo test --doc` compiles them. For a runnable fence on a guarded
//! page that is **not** in the copy, the question is whether it is an optics
//! example at all. Rounds 4 to 8 answered it by reading text: tokens in the
//! fence, then tokens in dependency manifests, then tokens in dependency
//! sources -- and each round's review produced another construct that reaches
//! the crate without those tokens (a metavariable continued by a combining
//! mark, a `crate-type` list, a macro that receives its own `include` as a
//! metavariable, a path attribute behind `cfg_attr`, a library file with
//! another extension, a workspace-inherited dependency). A rule that reads
//! text for tokens cannot see what the compiler sees, and macros compute
//! tokens.
//!
//! So this module asks the compiler. **A fence needs this crate when it
//! compiles in this crate's doctest environment and does not compile in the
//! same environment less this crate's name** ([`DoctestEnvironment`]). That
//! is the whole rule; its three outcomes are [`Reach`]:
//!
//! - **Compiles without the crate.** Nothing it refers to resolves to this
//!   crate: whatever it is an example of, it is not this crate.
//! - **Needs the crate.** It compiles only when `karpal_optics` is nameable:
//!   it is an optics example, and the guard demands it in the copy, where
//!   rustdoc then compiles it for real.
//! - **Compiles neither way.** An example of a crate this environment does
//!   not have, or not valid Rust here. Not this crate's example.
//!
//! **A second question, of the examples themselves.** A fence that names the
//! crate is an example by convention and is copied; the guard does not ask
//! whether it needs the crate, because it says so. It asks whether the
//! example **stands on its own text** ([`Reach::stands_alone`]): does it
//! compile in the doctest environment, from an empty directory, its text
//! handed to the compiler directly? A source that is no file can resolve no
//! relative path, so an example that reads one -- `include_str!("src/lib.rs")`,
//! which rustdoc would resolve, compiling the copy from the crate root --
//! is refused with the compiler's reason. Round 8 deleted the token rules
//! that once refused `include` and path attributes by their spelling; this
//! asks the compiler what they read. A plain `mod x;` needed no successor:
//! rustdoc wraps a fence in a block, where a file module is an error.
//!
//! **Why that is sound.** A doctest can use an item of another crate only by
//! a path that resolves to that crate -- in its own tokens or in tokens a
//! macro expands to at that call site -- or through an impl the crate defines
//! for a type that exists without it. A path that resolved to this crate
//! would fail to resolve without it. An impl changes a compile's outcome only
//! where method resolution had failed (inherent methods come first; two
//! crates cannot both implement one trait for one type), and a fence that
//! compiled without the crate resolved everything it uses. So a fence that
//! compiles without it cannot use it with it.
//!
//! **The environment is cargo's, read from cargo.** The guard runs
//! `cargo test --workspace --all-features --doc` with `RUSTDOC` set to a
//! two-line script that records its arguments and runs nothing
//! ([`RECORDER`]). Cargo therefore builds what those doctests need and hands
//! over the exact arguments it gives rustdoc for this crate -- the widest
//! environment this workspace ever gives them, since every crate's features
//! are on. From those arguments the guard keeps the edition, the `--cfg`
//! flags, the `-L` search directories and the `--extern` entries
//! ([`DoctestEnvironment::cut`]); the environment *without* the crate is the
//! same list with `--extern karpal_optics=…` pointing at a library that is
//! not there, so that the crate can be neither named nor searched for. Every
//! search directory stays, because where cargo puts all the build's libraries
//! in one directory (cargo 1.98: one `deps/`; cargo 1.102: one per crate),
//! removing the one holding this crate removed every crate's dependencies
//! with it. Nothing is parsed out of prose: the arguments arrive as an array.
//!
//! **The instrument checks itself before it is trusted.** Learning the
//! environment ends by compiling probes ([`DoctestEnvironment::calibrate`]):
//! one that names this crate must compile with its name and fail without; one
//! that loads `karpal_core` must compile without it; and every other crate
//! the environment names must still load without this one. A verdict is then
//! evidence only because the instrument would have said otherwise -- and the
//! third probe exists because the first two did not notice a cut that took
//! the other crates' dependencies out (round 8, on a stable compiler).
//!
//! **How a fence is compiled.** As rustdoc would compile it, in the two
//! shapes rustdoc uses: the text with its hidden lines (`# ` and a bare `#`)
//! unmarked ([`unhidden`]); and, should that not compile, the same wrapped in
//! a generated `main`, its leading inner attributes hoisted before it
//! ([`wrapped_in_main`]). Each shape is offered to `rustc` on standard input,
//! as a library whose metadata alone is emitted, with lints capped, in an
//! empty directory of the guard's own, with a time limit
//! ([`DoctestEnvironment::reach_of`]). The exit status is the verdict; when
//! it is a failure, the first line of the compiler's complaint is kept, for a
//! refusal to quote. A compiler that ends by a signal has no exit status, and
//! is refused as unreadable -- not read as a failure, which would pass for
//! "does not compile".
//!
//! **What is not claimed.** (1) A fence that needs the crate and does not
//! compile with it either -- an indirect example with a typo in it -- is
//! classed as compiling nowhere, and is demanded only if it names the crate,
//! in which case the copy compiles it for real and fails there. (1b) An
//! example that reads a file by an **absolute** path is read by this compile
//! as by rustdoc's; only relative reads are refused. (1c) A compile here
//! emits a library's metadata, not a test binary: whether an example *runs*
//! is rustdoc's to say, in the copy. (2) The environment is the one cargo gives under
//! `--workspace --all-features`; a doctest environment with other features
//! has other items, and a fence that used one to reach this crate is outside
//! the rule. (3) The guard writes a shell script and runs `sh`; where there
//! is none, the guard refuses rather than skips. (4) Paths are compared as
//! text; an argument that is not UTF-8 is passed on untouched, never
//! interpreted. (5) Rustdoc's own handling of a fence's info string is
//! followed for `edition…` tokens alone. (6) The environment is read through
//! cargo's `RUSTDOC` variable, which this toolchain honours; `RUSTDOC_WRAPPER`
//! it does not (measured, round 8). A cargo that gave rustdoc no edition or
//! no `--extern karpal_optics=…` is refused, not guessed at. (7) Should a
//! dependency ever depend on this crate, the environment without it could
//! not load that dependency either: the calibration probe would refuse the
//! environment, and no fence would be judged.

use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::Mutex;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// The crate under guard, as cargo names it to rustdoc.
pub const CRATE: &str = "karpal_optics";

/// How long one compilation may take before the guard refuses the fence.
pub const TIMEOUT: Duration = Duration::from_secs(240);

/// Where the environment without this crate says its library is: a path that
/// exists on no machine, so that `karpal_optics::…` and `extern crate
/// karpal_optics` both fail to find it, and nothing else is touched. The
/// directory is what tells the two environments apart by text.
pub fn library_that_is_not_there() -> String {
    format!("/nonexistent/karpal-optics-guard/lib{CRATE}-is-not-here.rlib")
}

/// The `--extern` value the environment without this crate carries.
pub fn dangling_extern() -> String {
    format!("{CRATE}={}", library_that_is_not_there())
}

/// How long to wait before running again a file this process has just
/// written and found busy -- a file open for writing cannot be executed.
/// Three waits, then whatever the last attempt returned.
pub const BUSY_WAITS: [Duration; 3] = [
    Duration::from_millis(20),
    Duration::from_millis(60),
    Duration::from_millis(200),
];

/// Where the recorder puts what it is given.
pub const ARGUMENTS: &str = "KARPAL_GUARD_RUSTDOC_ARGUMENTS";

/// What cargo is given as `RUSTDOC` while the guard listens: a shell script
/// that writes the arguments of one invocation to a file of its own and
/// exits, having run nothing. (Cargo does not route doctests through
/// `RUSTDOC_WRAPPER` on this toolchain; `RUSTDOC` it honours.)
pub const RECORDER: &str = "#!/bin/sh
# Written by karpal-optics' guard (tests/guard/reach.rs): records what cargo gives
# rustdoc for one crate -- one file per invocation, arguments NUL-separated --
# and runs nothing.
printf '%s\\0' \"$@\" > \"$KARPAL_GUARD_RUSTDOC_ARGUMENTS/argv.$$\"
";

/// How many compilers run at once.
const COMPILERS: usize = 8;

/// A probe that names this crate through an item of its public surface.
const NAMES_THE_CRATE: &str = "fn main() {\n    let l = karpal_optics::SimpleLens::new(|s: &i32| *s, |_, b: i32| b);\n    let _ = l.get(&7);\n}\n";

/// A probe that loads a dependency and nothing of this crate.
const LOADS_A_DEPENDENCY: &str = "extern crate karpal_core;\nfn main() {}\n";

/// What one runnable fence does in this crate's doctest environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// It compiles without this crate's name.
    CompilesWithout,
    /// It compiles only when this crate's name is available.
    NeedsTheCrate,
    /// It compiles neither way.
    CompilesNowhere,
}

/// What the guard's check asks of every runnable fence that names no crate:
/// what does it do in this crate's doctest environment?
///
/// Implemented by [`DoctestEnvironment`] for the real tree, and by any
/// `Fn(&str, &str) -> Result<bool, String>` for fixtures that script their
/// verdicts (`true`: needs the crate; `false`: compiles without it).
impl Verdict {
    /// What [`Reach::verdict`] reports: `Some(true)`, `Some(false)` or `None`.
    pub fn reported(self) -> Option<bool> {
        match self {
            Verdict::NeedsTheCrate => Some(true),
            Verdict::CompilesWithout => Some(false),
            Verdict::CompilesNowhere => None,
        }
    }
}

pub trait Reach {
    /// `Some(true)` when the fence with info string `info` and body `body`
    /// compiles only when this crate's name is available; `Some(false)` when
    /// it compiles without it; `None` when it compiles neither way.
    fn verdict(&self, info: &str, body: &str) -> Result<Option<bool>, String>;

    /// The same for many fences at once, in the order given.
    fn verdicts(&self, fences: &[(String, String)]) -> Result<Vec<Option<bool>>, String> {
        fences
            .iter()
            .map(|(info, body)| self.verdict(info, body))
            .collect()
    }

    /// Does the fence compile from its own text -- in this crate's doctest
    /// environment, from an empty directory? `Ok(None)`: it does. `Ok(Some(
    /// reason))`: it does not, and `reason` is the compiler's. `Err`: the
    /// compiler could not be run to an answer.
    ///
    /// A rule that compiles nothing vouches (`Ok(None)`): only the real rule
    /// can show it, and a fixture that scripts verdicts tests another branch
    /// of the guard.
    fn stands_alone(&self, _info: &str, _body: &str) -> Result<Option<String>, String> {
        Ok(None)
    }
}

impl<F> Reach for F
where
    F: Fn(&str, &str) -> Result<bool, String>,
{
    fn verdict(&self, info: &str, body: &str) -> Result<Option<bool>, String> {
        self(info, body).map(Some)
    }
}

/// The two environments, cut from what cargo gave rustdoc.
#[derive(Debug, Clone)]
pub struct Arguments {
    /// What every fence is compiled with when this crate's name is available:
    /// the edition's companions -- `--cfg`, `-L` and `--extern` pairs -- as
    /// cargo gave them.
    pub with_crate: Vec<OsString>,
    /// The same, with every `--extern karpal_optics=…` replaced by one whose
    /// library is not there ([`library_that_is_not_there`]): the crate can be
    /// neither named nor searched for, and nothing else changes.
    pub without_crate: Vec<OsString>,
    /// `--edition=…` as cargo gave it, unless a fence names another.
    pub edition: OsString,
}

/// Temporary `-L` directories holding symlinks to every library except this
/// crate's own, removed when the last clone of [`DoctestEnvironment`] drops.
#[derive(Debug)]
struct FilteredSearchDirs(Vec<PathBuf>);

impl Drop for FilteredSearchDirs {
    fn drop(&mut self) {
        for dir in &self.0 {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// This crate's doctest environment as cargo states it, and the compiler it
/// names.
#[derive(Debug, Clone)]
pub struct DoctestEnvironment {
    /// `RUSTC`, as cargo reads it -- the compiler that built the libraries
    /// the arguments point at.
    rustc: OsString,
    /// The two environments.
    arguments: Arguments,
    /// Symlink-filtered `-L` directories backing `arguments.without_crate`.
    _filtered_dirs: Option<std::sync::Arc<FilteredSearchDirs>>,
}

impl DoctestEnvironment {
    /// The environment of the crate in `crate_dir` -- the directory the
    /// guard's own paths located -- learned once per process.
    pub fn of_this_crate(crate_dir: PathBuf) -> Result<&'static Self, String> {
        static LEARNED: OnceLock<Result<DoctestEnvironment, String>> = OnceLock::new();
        LEARNED
            .get_or_init(|| {
                let cargo = std::env::var_os("CARGO").unwrap_or_else(|| OsString::from("cargo"));
                let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| OsString::from("rustc"));
                Self::learn(crate_dir, cargo, rustc)
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    /// Ask cargo for the arguments it gives rustdoc to this crate's doctests,
    /// cut the two environments from them, and prove the instrument.
    ///
    /// `crate_dir` is cargo's working directory -- inside the crate, so that
    /// `--workspace` means *this* workspace; `cargo` and `rustc` are the
    /// programs cargo itself names.
    pub fn learn(crate_dir: PathBuf, cargo: OsString, rustc: OsString) -> Result<Self, String> {
        let scratch = new_scratch("learn");
        let learned = (|| -> Result<Arguments, String> {
            std::fs::create_dir_all(&scratch)
                .map_err(|e| format!("could not create {}: {e}", scratch.display()))?;
            let dir = scratch.join("arguments");
            let script = scratch.join("record-rustdoc-arguments.sh");
            std::fs::write(&script, RECORDER)
                .map_err(|e| format!("could not write {}: {e}", script.display()))?;
            make_executable(&script)?;
            // Each attempt records into an empty directory, so that a failed one
            // leaves nothing for a later one to be chosen among.
            let mut waited = 0;
            let output = loop {
                let _ = std::fs::remove_dir_all(&dir);
                std::fs::create_dir_all(&dir)
                    .map_err(|e| format!("could not create {}: {e}", dir.display()))?;
                let mut cmd = Command::new(&cargo);
                cmd.args(["test", "--workspace", "--all-features", "--doc"])
                    .current_dir(&crate_dir)
                    .env("RUSTDOC", &script)
                    .env(ARGUMENTS, &dir)
                    .stdin(Stdio::null());
                let run = output_written(&mut cmd)
                    .map_err(|e| format!("could not run cargo ({}): {e}", cargo.display()))?;
                let busy = !run.status.success() && said_busy(&run.stderr);
                if busy && waited < BUSY_WAITS.len() {
                    std::thread::sleep(BUSY_WAITS[waited]);
                    waited += 1;
                } else {
                    if waited > 0 {
                        eprintln!(
                            "cargo could not run the recorder {} time(s) -- the file was busy \
                             -- before it ran; the waits are BUSY_WAITS",
                            waited
                        );
                    }
                    break run;
                }
            };
            let recorded = recorded_in(&dir)?;
            if recorded.is_empty() {
                return Err(format!(
                    "cargo ({} test --workspace --all-features --doc, in {}) ran nothing in \
                     rustdoc's place: no arguments were recorded; its stderr ends: {}",
                    cargo.display(),
                    crate_dir.display(),
                    tail(&output.stderr)
                ));
            }
            let ours: Vec<&Vec<OsString>> =
                recorded.iter().filter(|a| names_this_crate(a)).collect();
            match ours.as_slice() {
                [one] => Self::cut((*one).clone()),
                [] => Err(format!(
                    "cargo gave rustdoc arguments for {} crate(s) and not for this one ({}): \
                     the guard cannot learn this crate's doctest environment",
                    recorded.len(),
                    CRATE
                )),
                _ => Err(format!(
                    "cargo gave rustdoc this crate's arguments {} times: the guard cannot choose \
                     among them",
                    ours.len()
                )),
            }
        })();
        let _ = std::fs::remove_dir_all(&scratch);
        let mut arguments = learned?;
        let filtered = hide_crate_from_search_dirs(&mut arguments)?;
        let environment = Self {
            rustc,
            arguments,
            _filtered_dirs: filtered,
        };
        environment.calibrate()?;
        Ok(environment)
    }

    /// Cut the two environments out of what cargo gave rustdoc for this
    /// crate: keep the edition, the `--cfg`, the `-L` and the `--extern`
    /// pairs; refuse what gives no edition or no `--extern` for this crate,
    /// since then the two environments could not be told apart.
    pub fn cut(given: Vec<OsString>) -> Result<Arguments, String> {
        const PAIRED: [&str; 4] = ["--extern", "-L", "--cfg", "--edition"];
        let mut kept: Vec<OsString> = Vec::with_capacity(given.len());
        let mut edition: Option<OsString> = None;
        let mut i = 0;
        while i < given.len() {
            let flag = given[i].to_string_lossy();
            if let Some(value) = flag.strip_prefix("--edition=") {
                edition = Some(format!("--edition={value}").into());
                i += 1;
            } else if PAIRED.contains(&flag.as_ref()) {
                let value = given.get(i + 1).ok_or_else(|| {
                    format!(
                        "cargo's arguments end with `{flag}` and give it no value: not a \
                         rustdoc invocation"
                    )
                })?;
                if flag == "--edition" {
                    edition = Some(format!("--edition={}", value.to_string_lossy()).into());
                } else {
                    kept.push(given[i].clone());
                    kept.push(value.clone());
                }
                i += 2;
            } else {
                i += 1;
            }
        }
        // This crate's name is given a library that is not there; every search
        // directory stays. (Until round 8's evidence run the directory holding
        // this crate's library was removed as well: right where each crate has
        // one of its own, and wrong where every library of the build lies in
        // one directory, as cargo 1.98 lays them out -- seven karpal_profunctor
        // fences were then judged to need this crate, on a stable compiler.)
        let (paired, _) = kept.as_chunks::<2>();
        let mut without_crate: Vec<OsString> = Vec::with_capacity(kept.len());
        let mut replaced = false;
        for [flag, value] in paired {
            let is_this_crate = flag.to_string_lossy() == "--extern"
                && value.to_string_lossy().starts_with(&format!("{CRATE}="));
            if is_this_crate && !replaced {
                without_crate.push("--extern".into());
                without_crate.push(dangling_extern().into());
                replaced = true;
            } else if !is_this_crate {
                without_crate.push(flag.clone());
                without_crate.push(value.clone());
            }
        }
        if !replaced {
            return Err(format!(
                "cargo's arguments for this crate's doctests do not give rustdoc this crate \
                 (`--extern {CRATE}=…`): the two environments could not be told apart"
            ));
        }
        let edition = edition.ok_or_else(|| {
            "cargo's arguments for this crate's doctests give no edition".to_string()
        })?;
        Ok(Arguments {
            with_crate: kept,
            without_crate,
            edition,
        })
    }

    /// The two environments, for the record.
    pub fn arguments(&self) -> Arguments {
        self.arguments.clone()
    }

    /// Prove the instrument: a fence naming this crate compiles with its
    /// name and fails without; a fence loading a dependency compiles without.
    fn calibrate(&self) -> Result<(), String> {
        let scratch = new_scratch("calibrate");
        let out = scratch.join("out");
        std::fs::create_dir_all(&out)
            .map_err(|e| format!("could not create {}: {e}", out.display()))?;
        let edition = &self.arguments.edition;
        let names_with = self.compile(&Attempt {
            arguments: &self.arguments.with_crate,
            edition,
            source: NAMES_THE_CRATE,
            out_dir: &out,
            limit: TIMEOUT,
        });
        let names_without = self.compile(&Attempt {
            arguments: &self.arguments.without_crate,
            edition,
            source: NAMES_THE_CRATE,
            out_dir: &out,
            limit: TIMEOUT,
        });
        let dependency_without = self.compile(&Attempt {
            arguments: &self.arguments.without_crate,
            edition,
            source: LOADS_A_DEPENDENCY,
            out_dir: &out,
            limit: TIMEOUT,
        });
        match (names_with, names_without, dependency_without) {
            (Ok((true, _)), Ok((false, _)), Ok((true, _))) => {}
            (with, without, dependency) => {
                let _ = std::fs::remove_dir_all(&scratch);
                return Err(format!(
                    "the two environments do not differ by exactly this crate: a fence naming \
                     it compiles with its name: {with:?}; without: {without:?}; a fence \
                     loading karpal_core compiles without it: {dependency:?}"
                ));
            }
        }
        // And every other crate the environment names still loads without this
        // one -- each by an `extern crate` of its own, which makes the compiler
        // read its library and all it depends on. (The probe above loads
        // karpal_core alone, which depends on nothing: it could not see a
        // search directory gone missing, and on cargo 1.98's layout did not.)
        let (paired, _) = self.arguments.with_crate.as_chunks::<2>();
        let others: std::collections::BTreeSet<String> = paired
            .iter()
            .filter(|[flag, value]| {
                flag.to_string_lossy() == "--extern"
                    && !value.to_string_lossy().starts_with(&format!("{CRATE}="))
            })
            .filter_map(|[_, value]| {
                value
                    .to_string_lossy()
                    .split('=')
                    .next()
                    .map(str::to_string)
            })
            .collect();
        for name in others {
            let loads = self.compile(&Attempt {
                arguments: &self.arguments.without_crate,
                edition,
                source: &format!("extern crate {name};\nfn main() {{}}\n"),
                out_dir: &out,
                limit: TIMEOUT,
            });
            if !matches!(&loads, Ok((true, _))) {
                let _ = std::fs::remove_dir_all(&scratch);
                return Err(format!(
                    "the environment without this crate does not load `{name}`, which cargo \
                     gives this crate's doctests: {loads:?} -- the two differ by more than \
                     this crate"
                ));
            }
        }
        let _ = std::fs::remove_dir_all(&scratch);
        Ok(())
    }

    /// What `body` (a runnable fence with info string `info`) does in the two
    /// environments, each compilation limited to [`TIMEOUT`].
    pub fn reach_of(&self, body: &str, info: &str) -> Result<Verdict, String> {
        self.reach_within(body, info, TIMEOUT)
    }

    /// [`Self::reach_of`] with a time limit of one's own.
    pub fn reach_within(&self, body: &str, info: &str, limit: Duration) -> Result<Verdict, String> {
        let edition = fence_edition(info).unwrap_or_else(|| self.arguments.edition.clone());
        let scratch = new_scratch("reach");
        let verdict = (|| {
            let out = scratch.join("out");
            std::fs::create_dir_all(&out)
                .map_err(|e| format!("could not create {}: {e}", out.display()))?;
            let attempt = |arguments: &[OsString], source: &str| {
                self.compile(&Attempt {
                    arguments,
                    edition: &edition,
                    source,
                    out_dir: &out,
                    limit,
                })
            };
            let rustdoc_attempt = |arguments: &[OsString], source: &str| {
                self.compile_with_rustdoc(&Attempt {
                    arguments,
                    edition: &edition,
                    source,
                    out_dir: &out,
                    limit,
                })
            };
            if compiles_in(
                &self.arguments.without_crate,
                body,
                &attempt,
                &rustdoc_attempt,
            )?
            .0
            {
                return Ok(Verdict::CompilesWithout);
            }
            if compiles_in(&self.arguments.with_crate, body, &attempt, &rustdoc_attempt)?.0 {
                return Ok(Verdict::NeedsTheCrate);
            }
            Ok(Verdict::CompilesNowhere)
        })();
        let _ = std::fs::remove_dir_all(&scratch);
        verdict
    }

    /// An environment from arguments already cut ([`Arguments`]), calibrated
    /// like one learned from cargo. For tests: cargo is the only other source.
    ///
    /// Each test target compiles its own copy of this module: an item used by
    /// the reach tests alone is dead code to the sync tests, and says so here
    /// rather than by silence.
    #[allow(
        dead_code,
        reason = "used by the other test target's copy of this module"
    )]
    pub fn from_arguments(mut arguments: Arguments, rustc: OsString) -> Result<Self, String> {
        let filtered = hide_crate_from_search_dirs(&mut arguments)?;
        let environment = Self {
            rustc,
            arguments,
            _filtered_dirs: filtered,
        };
        environment.calibrate()?;
        Ok(environment)
    }

    /// Does this compiler accept `#![feature(name)]`? `Ok(())` when it does;
    /// `Err` with the compiler's first line when it does not. Asked by the
    /// tests that need a nightly construct: a package carries no toolchain
    /// file, and is tested by whatever compiler the machine has.
    #[allow(
        dead_code,
        reason = "used by the other test target's copy of this module"
    )]
    pub fn accepts_feature(&self, name: &str) -> Result<(), String> {
        let body = format!("#![feature({name})]\nfn main() {{}}\n");
        match self.stands_alone_within(&body, "rust", TIMEOUT)? {
            None => Ok(()),
            Some(why) => Err(why),
        }
    }

    /// Does the fence compile from its own text, in the environment cargo
    /// gives this crate's doctests, from an empty directory?
    pub fn stands_alone_within(
        &self,
        body: &str,
        info: &str,
        limit: Duration,
    ) -> Result<Option<String>, String> {
        let edition = fence_edition(info).unwrap_or_else(|| self.arguments.edition.clone());
        let scratch = new_scratch("alone");
        let answer = (|| {
            let out = scratch.join("out");
            std::fs::create_dir_all(&out)
                .map_err(|e| format!("could not create {}: {e}", out.display()))?;
            let attempt = |arguments: &[OsString], source: &str| {
                self.compile(&Attempt {
                    arguments,
                    edition: &edition,
                    source,
                    out_dir: &out,
                    limit,
                })
            };
            let rustdoc_attempt = |arguments: &[OsString], source: &str| {
                self.compile_with_rustdoc(&Attempt {
                    arguments,
                    edition: &edition,
                    source,
                    out_dir: &out,
                    limit,
                })
            };
            let (compiles, why) =
                compiles_in(&self.arguments.with_crate, body, &attempt, &rustdoc_attempt)?;
            Ok(if compiles { None } else { Some(why) })
        })();
        let _ = std::fs::remove_dir_all(&scratch);
        answer
    }

    /// One compilation: whether it succeeded, and the first line of the
    /// compiler's complaint when it did not.
    fn compile(&self, attempt: &Attempt<'_>) -> Result<(bool, String), String> {
        let errors = attempt.out_dir.join("compiler-errors");
        let mut child = Command::new(&self.rustc)
            .arg("-")
            .args([
                "--crate-name",
                "karpal_optics_fence",
                "--crate-type",
                "lib",
                "--emit=metadata",
                "--cap-lints",
                "allow",
                "--error-format=short",
            ])
            .arg(attempt.edition)
            .arg("--out-dir")
            .arg(attempt.out_dir)
            .args(attempt.arguments)
            .current_dir(attempt.out_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(
                std::fs::File::create(&errors)
                    .map_err(|e| format!("could not create {}: {e}", errors.display()))?,
            )
            .spawn()
            .map_err(|e| {
                format!(
                    "could not run the compiler cargo named ({}): {e}",
                    self.rustc.to_string_lossy()
                )
            })?;
        {
            let mut stdin = child
                .stdin
                .take()
                .ok_or_else(|| "the compiler's standard input was not captured".to_string())?;
            stdin
                .write_all(attempt.source.as_bytes())
                .map_err(|e| format!("could not hand the fence to the compiler: {e}"))?;
        }
        let status = finish_within(child, attempt.limit)?;
        // An exit status is an answer; a compiler ended by a signal has none,
        // and read as a failure it would pass for "does not compile".
        let code = status.code().ok_or_else(|| {
            format!(
                "the compiler ended by a signal ({status}), with no exit status: its verdict \
                 cannot be read"
            )
        })?;
        if code == 0 {
            return Ok((true, String::new()));
        }
        // `--error-format=short`: one line per diagnostic, the error first.
        let said = std::fs::read_to_string(&errors).unwrap_or_default();
        let first = said
            .lines()
            .find(|line| line.contains(": error"))
            .or_else(|| said.lines().find(|line| !line.trim().is_empty()))
            .unwrap_or("")
            .trim();
        Ok((false, first.chars().take(240).collect()))
    }

    /// Locate the `rustdoc` binary beside `self.rustc`, if this environment
    /// uses a real toolchain compiler (rather than a scripted test compiler).
    fn sibling_rustdoc(&self) -> Option<OsString> {
        let candidate = Path::new(&self.rustc).with_file_name("rustdoc");
        if candidate.is_file() {
            Some(candidate.into_os_string())
        } else if self.rustc == "rustc" {
            Some(OsString::from("rustdoc"))
        } else {
            None
        }
    }

    /// Ask `rustdoc --test -` (stdin, source-less) to compile `attempt.source`
    /// as a `rust,no_run` fence in an empty directory, without executing it.
    /// Returns `Ok((false, ""))` when `self.rustc` is a scripted compiler with
    /// no sibling `rustdoc`.
    fn compile_with_rustdoc(&self, attempt: &Attempt<'_>) -> Result<(bool, String), String> {
        let Some(rustdoc) = self.sibling_rustdoc() else {
            return Ok((false, String::new()));
        };
        let fence = longer_backtick_fence(attempt.source);
        let markdown = format!("{fence}rust,no_run\n{}\n{fence}\n", attempt.source);
        let rs_stdin = format!("#![doc = {markdown:?}]\n");
        let err_scratch = new_scratch("rustdoc-err");
        let empty_cwd = new_scratch("rustdoc-cwd");
        let result = (|| -> Result<(bool, String), String> {
            std::fs::create_dir_all(&err_scratch)
                .map_err(|e| format!("could not create {}: {e}", err_scratch.display()))?;
            std::fs::create_dir_all(&empty_cwd)
                .map_err(|e| format!("could not create {}: {e}", empty_cwd.display()))?;
            let errors = err_scratch.join("rustdoc-errors");
            let err_file = std::fs::File::create(&errors)
                .map_err(|e| format!("could not create {}: {e}", errors.display()))?;
            let out_file = err_file
                .try_clone()
                .map_err(|e| format!("could not clone {}: {e}", errors.display()))?;
            let mut child = Command::new(&rustdoc)
                .arg("--test")
                .arg("-")
                .arg(attempt.edition)
                .args(attempt.arguments)
                .current_dir(&empty_cwd)
                .stdin(Stdio::piped())
                .stdout(out_file)
                .stderr(err_file)
                .spawn()
                .map_err(|e| {
                    format!("could not run rustdoc ({}): {e}", rustdoc.to_string_lossy())
                })?;
            {
                let mut stdin = child
                    .stdin
                    .take()
                    .ok_or_else(|| "rustdoc's standard input was not captured".to_string())?;
                stdin
                    .write_all(rs_stdin.as_bytes())
                    .map_err(|e| format!("could not hand the fence to rustdoc: {e}"))?;
            }
            let status = finish_within(child, attempt.limit)?;
            let code = status.code().ok_or_else(|| {
                format!(
                    "rustdoc ended by a signal ({status}), with no exit status: its verdict \
                     cannot be read"
                )
            })?;
            if code == 0 {
                return Ok((true, String::new()));
            }
            let errors_text = std::fs::read_to_string(&errors).unwrap_or_default();
            let first = errors_text
                .lines()
                .find(|line| line.contains("error[") || line.starts_with("error:"))
                .or_else(|| errors_text.lines().find(|line| !line.trim().is_empty()))
                .unwrap_or("")
                .trim();
            Ok((false, first.chars().take(240).collect()))
        })();
        let _ = std::fs::remove_dir_all(&err_scratch);
        let _ = std::fs::remove_dir_all(&empty_cwd);
        result
    }
}

/// A backtick fence strictly longer than any run of backticks in `body`.
fn longer_backtick_fence(body: &str) -> String {
    let mut max_run = 2usize;
    let mut cur = 0usize;
    for b in body.bytes() {
        if b == b'`' {
            cur += 1;
            max_run = max_run.max(cur);
        } else {
            cur = 0;
        }
    }
    "`".repeat(max_run + 1)
}

impl Reach for DoctestEnvironment {
    fn verdict(&self, info: &str, body: &str) -> Result<Option<bool>, String> {
        self.reach_of(body, info).map(Verdict::reported)
    }

    fn stands_alone(&self, info: &str, body: &str) -> Result<Option<String>, String> {
        self.stands_alone_within(body, info, TIMEOUT)
    }

    /// Several compilers at once, a verdict per fence in the order given.
    fn verdicts(&self, fences: &[(String, String)]) -> Result<Vec<Option<bool>>, String> {
        // Per fence: not yet judged; judged; or judged unable to be judged.
        type Slot = Option<Result<Option<bool>, String>>;
        let verdicts: Mutex<Vec<Slot>> = Mutex::new((0..fences.len()).map(|_| None).collect());
        let next = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..COMPILERS.min(fences.len()).max(1) {
                scope.spawn(|| {
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some((info, body)) = fences.get(i) else {
                            break;
                        };
                        let judged = self.reach_of(body, info).map(Verdict::reported);
                        verdicts.lock().unwrap()[i] = Some(judged);
                    }
                });
            }
        });
        verdicts
            .into_inner()
            .unwrap()
            .into_iter()
            .enumerate()
            .map(|(i, slot)| {
                let starts = fences[i]
                    .1
                    .lines()
                    .find(|l| !l.trim().is_empty())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                match slot {
                    Some(Ok(needs)) => Ok(needs),
                    Some(Err(e)) => Err(format!("fence #{} (starting `{starts}`): {e}", i + 1)),
                    None => Err(format!(
                        "fence #{} (starting `{starts}`) was never judged",
                        i + 1
                    )),
                }
            })
            .collect()
    }
}

/// One compilation, as [`DoctestEnvironment::compile`] takes it.
struct Attempt<'a> {
    /// The environment's `--cfg`, `-L` and `--extern` pairs.
    arguments: &'a [OsString],
    /// `--edition=…`.
    edition: &'a OsStr,
    /// The text offered on standard input.
    source: &'a str,
    /// An empty directory of the guard's own: the compiler's working
    /// directory and the place its one output goes.
    out_dir: &'a Path,
    /// How long the compiler may take.
    limit: Duration,
}

/// One compilation of one text under one environment.
type Compilation<'a> = dyn Fn(&[OsString], &str) -> Result<(bool, String), String> + 'a;

/// Does the fence `body` compile under `attempt` in either direct `rustc`
/// shape, or under real `rustdoc --test` (`rust,no_run`) for rustdoc's own
/// inferred-`Result` and other doctest transformations?
///
/// The second element is the compiler's reason when none does: the last
/// shape's, a line.
fn compiles_in(
    arguments: &[OsString],
    body: &str,
    attempt: &Compilation<'_>,
    rustdoc_attempt: &Compilation<'_>,
) -> Result<(bool, String), String> {
    let shown = unhidden(body);
    let (first, why) = attempt(arguments, &shown)?;
    if first {
        return Ok((true, String::new()));
    }
    let (second, why2) = attempt(arguments, &wrapped_in_main(body))?;
    if second {
        return Ok((true, String::new()));
    }
    let why = if why2.is_empty() { why } else { why2 };
    rustdoc_attempt(arguments, body)
        .map(|(third, why3)| (third, if why.is_empty() { why3 } else { why }))
}

/// The text rustdoc compiles for a fence: a line whose first non-whitespace
/// character is `#` followed by end-of-line or space is hidden from the reader
/// and loses its marker; `##` loses one `#` while keeping leading whitespace.
pub fn unhidden(body: &str) -> String {
    let mut out = String::with_capacity(body.len() + 1);
    for raw_line in body.split('\n') {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let trimmed = line.trim_start();
        let indent = &line[..line.len() - trimmed.len()];
        match trimmed.strip_prefix('#') {
            Some(rest) if rest.is_empty() || rest.starts_with(' ') => {
                out.push_str(rest);
            }
            Some(rest) if rest.starts_with('#') => {
                out.push_str(indent);
                out.push_str(rest);
            }
            _ => out.push_str(line),
        }
        out.push('\n');
    }
    out
}

/// The text rustdoc compiles for a fence with no `main` of its own: the
/// inner attributes that open it, then the rest inside a generated `main`.
pub fn wrapped_in_main(body: &str) -> String {
    let (attributes, rest) = leading_inner_attributes(&unhidden(body));
    let rest = rest.trim_end_matches(['\n', '\r']);
    format!("{attributes}fn main() {{\n{rest}\n}}\n")
}

/// `(the inner attributes that open the text, each ending in a line break;
/// the rest of the text)` -- up to the first text that does not open one.
fn leading_inner_attributes(text: &str) -> (String, String) {
    let mut attributes = String::new();
    let mut rest = text;
    loop {
        let blank = rest.len() - rest.trim_start().len();
        let probe = &rest[blank..];
        if !probe.starts_with("#![") {
            return (attributes, rest.to_string());
        }
        let Some(end) = closing_bracket(probe) else {
            return (attributes, rest.to_string());
        };
        attributes.push_str(probe[..end].trim_end());
        attributes.push('\n');
        rest = probe[end..].strip_prefix('\n').unwrap_or(&probe[end..]);
    }
}

/// The offset just past the `]` that closes the `#![` at the start of
/// `text`, skipping over string literals; `None` when none closes it.
fn closing_bracket(text: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for (i, c) in text.char_indices() {
        if in_string {
            if escaped {
                escaped = false;
            } else {
                match c {
                    '\\' => escaped = true,
                    '"' => in_string = false,
                    _ => {}
                }
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            _ => {}
        }
    }
    None
}

/// `--edition=…` from an `edition2015`-style token of a fence's info string.
fn fence_edition(info: &str) -> Option<OsString> {
    info.split(|c: char| c == ',' || c.is_whitespace())
        .filter_map(|token| token.strip_prefix("edition"))
        .find(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
        .map(|digits| format!("--edition={digits}").into())
}

/// Wait for the compiler, and refuse it if it exceeds `limit`.
fn finish_within(mut child: Child, limit: Duration) -> Result<ExitStatus, String> {
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Ok(None) => {}
            Err(e) => {
                return Err(format!(
                    "could not ask the compiler whether it finished: {e}"
                ));
            }
        }
        if start.elapsed() >= limit {
            child.kill().map_err(|e| {
                format!("the compiler exceeded its time limit and could not be stopped: {e}")
            })?;
            child.wait().map_err(|e| {
                format!("the compiler exceeded its time limit and could not be reaped: {e}")
            })?;
            return Err(format!(
                "the compiler did not finish within {} ms",
                limit.as_millis()
            ));
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Whether one recorded invocation is rustdoc's for this crate.
pub fn names_this_crate(arguments: &[OsString]) -> bool {
    arguments
        .windows(2)
        .any(|pair| pair[0] == "--crate-name" && pair[1] == CRATE)
}

/// Every file the recorder wrote under `dir`, each as the arguments of one
/// invocation, in file order. A file that is not NUL-terminated is refused:
/// the recorder did not finish writing it.
pub fn recorded_in(dir: &Path) -> Result<Vec<Vec<OsString>>, String> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("could not list {}: {e}", dir.display()))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("could not list {}: {e}", dir.display()))?
        .into_iter()
        .map(|entry| entry.path())
        .collect();
    files.sort();
    files
        .into_iter()
        .map(|file| {
            let bytes = std::fs::read(&file)
                .map_err(|e| format!("could not read {}: {e}", file.display()))?;
            let Some(complete) = bytes.strip_suffix(&[0]) else {
                return Err(format!(
                    "{} does not end in NUL: the recorder did not finish writing it",
                    file.display()
                ));
            };
            complete
                .split(|b| *b == 0)
                .map(argument_bytes)
                .collect::<Result<Vec<OsString>, String>>()
        })
        .collect()
}

/// An argument as the recorder wrote it: on Unix any bytes are an argument;
/// elsewhere they must be UTF-8.
#[cfg(unix)]
fn argument_bytes(bytes: &[u8]) -> Result<OsString, String> {
    use std::os::unix::ffi::OsStringExt;
    Ok(OsString::from_vec(bytes.to_vec()))
}

#[cfg(not(unix))]
fn argument_bytes(bytes: &[u8]) -> Result<OsString, String> {
    String::from_utf8(bytes.to_vec())
        .map(OsString::from)
        .map_err(|_| {
            "an argument is not UTF-8: this platform reads arguments only as text".to_string()
        })
}

/// A directory of the guard's own, under the system's temporary directory,
/// named for `tag`, this process, and a number no other call has taken: two
/// compilations at once must not share one.
fn new_scratch(tag: &str) -> PathBuf {
    static TAKEN: AtomicUsize = AtomicUsize::new(0);
    let n = TAKEN.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "karpal-optics-guard-{tag}-{}-{n}",
        std::process::id()
    ))
}

/// Is this what a program said when it could not run a file -- the file was busy?
fn said_busy(stderr: &[u8]) -> bool {
    String::from_utf8_lossy(stderr).contains("Text file busy")
}

/// Run `command.output()`, retrying on `ExecutableFileBusy` using [`BUSY_WAITS`].
fn output_written(command: &mut Command) -> std::io::Result<std::process::Output> {
    let mut waited = 0;
    loop {
        match command.output() {
            Err(e)
                if e.kind() == std::io::ErrorKind::ExecutableFileBusy
                    && waited < BUSY_WAITS.len() =>
            {
                std::thread::sleep(BUSY_WAITS[waited]);
                waited += 1;
            }
            other => {
                if waited > 0 {
                    eprintln!(
                        "{} was reported busy {} time(s) before it ran; the waits are this \
                         call's",
                        command.get_program().to_string_lossy(),
                        waited
                    );
                }
                return other;
            }
        }
    }
}

/// Replace any `-L` search directory in `arguments.without_crate` that holds
/// this crate's own library files with a temporary directory symlinking every
/// other entry. A dev-dependency that depends on this crate then fails to load
/// in `without_crate` and is refused by calibration.
fn hide_crate_from_search_dirs(
    arguments: &mut Arguments,
) -> Result<Option<std::sync::Arc<FilteredSearchDirs>>, String> {
    let mut created: Vec<PathBuf> = Vec::new();
    let (paired, _) = arguments.without_crate.as_chunks_mut::<2>();
    for [flag, value] in paired {
        if flag.to_string_lossy() != "-L" {
            continue;
        }
        let (prefix, dir) = split_search_dir(value);
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut all_entries: Vec<(OsString, PathBuf)> = Vec::new();
        let mut has_this_crate = false;
        for entry in entries {
            let entry = entry.map_err(|e| format!("could not read {}: {e}", dir.display()))?;
            let name = entry.file_name();
            if is_this_crate_artifact(&name) {
                has_this_crate = true;
            } else {
                all_entries.push((name, entry.path()));
            }
        }
        if !has_this_crate {
            continue;
        }
        let filtered_dir = new_scratch("search-dir");
        std::fs::create_dir_all(&filtered_dir)
            .map_err(|e| format!("could not create {}: {e}", filtered_dir.display()))?;
        for (name, target) in all_entries {
            symlink_entry(&target, &filtered_dir.join(&name))?;
        }
        let mut new_value = OsString::new();
        if let Some(kind) = prefix {
            new_value.push(kind);
        }
        new_value.push(filtered_dir.as_os_str());
        *value = new_value;
        created.push(filtered_dir);
    }
    if created.is_empty() {
        Ok(None)
    } else {
        Ok(Some(std::sync::Arc::new(FilteredSearchDirs(created))))
    }
}

/// Split a `-L` value `[kind=]path` without corrupting non-UTF-8 paths.
fn split_search_dir(value: &OsStr) -> (Option<&'static str>, PathBuf) {
    const KINDS: [&str; 5] = ["dependency=", "crate=", "native=", "framework=", "all="];
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let bytes = value.as_bytes();
        for kind in KINDS {
            if let Some(rest) = bytes.strip_prefix(kind.as_bytes()) {
                return (Some(kind), PathBuf::from(OsStr::from_bytes(rest)));
            }
        }
        (None, PathBuf::from(value))
    }
    #[cfg(not(unix))]
    {
        if let Some(s) = value.to_str() {
            for kind in KINDS {
                if let Some(rest) = s.strip_prefix(kind) {
                    return (Some(kind), PathBuf::from(rest));
                }
            }
        }
        (None, PathBuf::from(value))
    }
}

/// Is `name` a compiled artifact of `CRATE` in a cargo `-L` directory?
fn is_this_crate_artifact(name: &OsStr) -> bool {
    let s = name.to_string_lossy();
    let stem = s.strip_prefix("lib").unwrap_or(&s);
    stem.strip_prefix(CRATE)
        .is_some_and(|rest| rest.starts_with('-') || rest.starts_with('.'))
}

#[cfg(unix)]
fn symlink_entry(target: &Path, link: &Path) -> Result<(), String> {
    std::os::unix::fs::symlink(target, link).map_err(|e| {
        format!(
            "could not symlink {} -> {}: {e}",
            link.display(),
            target.display()
        )
    })
}

#[cfg(not(unix))]
fn symlink_entry(target: &Path, link: &Path) -> Result<(), String> {
    std::fs::hard_link(target, link).map_err(|e| {
        format!(
            "could not link {} -> {}: {e}",
            link.display(),
            target.display()
        )
    })
}

/// Run a program this process has just written ([`Command::status`], with
/// the one refusal that is a race waited for). A file open for writing cannot
/// be executed, and a filesystem may report one busy after its writer has
/// closed it: seen once, in a real package, and not again in ten runs
/// since (round 8). This waits, tries again at most [`BUSY_WAITS.len()`]
/// times, says on stderr when it did, and returns what the last attempt did.
#[allow(
    dead_code,
    reason = "used by the other test target's copy of this module"
)]
pub fn run_written(command: &mut Command) -> std::io::Result<ExitStatus> {
    run_written_waiting(command, &BUSY_WAITS)
}

/// [`run_written`], with the waits named by the caller -- a test names longer
/// ones than production's, so that it does not depend on the scheduler.
#[allow(
    dead_code,
    reason = "used by the other test target's copy of this module"
)]
pub fn run_written_waiting(
    command: &mut Command,
    waits: &[Duration],
) -> std::io::Result<ExitStatus> {
    let mut waited = 0;
    loop {
        match command.status() {
            Err(e)
                if e.kind() == std::io::ErrorKind::ExecutableFileBusy && waited < waits.len() =>
            {
                std::thread::sleep(waits[waited]);
                waited += 1;
            }
            other => {
                if waited > 0 {
                    eprintln!(
                        "{} was reported busy {} time(s) before it ran; the waits are this \
                         call's",
                        command.get_program().to_string_lossy(),
                        waited
                    );
                }
                return other;
            }
        }
    }
}

/// Make `path` runnable by its shebang, where file modes exist.
fn make_executable(path: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("could not make {} runnable: {e}", path.display()))?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

/// The last of some bytes a program wrote, for a message.
fn tail(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let start = text.char_indices().rev().nth(400).map_or(0, |(i, _)| i);
    text[start..].trim().to_string()
}
