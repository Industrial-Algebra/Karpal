// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! The guard's compiler-backed rule, on its own: what cargo gives this crate's
//! doctests, the two environments cut from it, and what each kind of fence does
//! in them. The rule itself is documented in [`guard::reach`].
//!
//! These tests need a nightly toolchain (one fence enables a nightly feature)
//! and run cargo and the compiler cargo names; they run under cargo, which is
//! where both are.

mod guard;

use std::ffi::OsString;

use guard::reach::{CRATE, DoctestEnvironment, Reach, Verdict, wrapped_in_main};
use std::time::Duration;

/// The one environment, learned once per process.
fn environment() -> &'static DoctestEnvironment {
    let crate_dir =
        std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("under cargo"));
    DoctestEnvironment::of_this_crate(crate_dir).unwrap_or_else(|e| panic!("{e}"))
}

/// A body that names this crate, as a fence would.
const NAMES_THE_CRATE: &str = "fn main() {\n    let l = karpal_optics::SimpleLens::new(|s: &i32| *s, |_, b: i32| b);\n    let _ = l.get(&7);\n}\n";

/// A body that uses a dependency and nothing of this crate.
const USES_A_DEPENDENCY: &str =
    "use karpal_core::Monoid;\nfn main() {\n    assert_eq!(<i32 as Monoid>::empty(), 0);\n}\n";

/// What [`DoctestEnvironment::reach_of`] says of `body` with the info string `rust`.
fn reach_of(body: &str) -> Verdict {
    environment()
        .reach_of(body, "rust")
        .unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn the_environments_differ_by_exactly_this_crate() {
    // Calibration is part of learning the environment: a probe naming this
    // crate compiles with its name and fails without; a probe using a
    // dependency compiles without it.
    let env = environment();
    assert_eq!(reach_of(NAMES_THE_CRATE), Verdict::NeedsTheCrate);
    assert_eq!(reach_of(USES_A_DEPENDENCY), Verdict::CompilesWithout);
    let arguments = env.arguments();
    let with = format!("{:?}", arguments.with_crate);
    let without = format!("{:?}", arguments.without_crate);
    assert!(with.contains("--extern"), "cargo gave no --extern: {with}");
    assert!(
        with.contains("karpal_core=") && with.contains("karpal_profunctor="),
        "the direct dependencies are not both given: {with}"
    );
    assert!(
        with.contains(&format!("{CRATE}=")),
        "cargo did not give rustdoc this crate: {with}"
    );
    assert!(
        !without.contains("karpal_optics"),
        "the environment said to lack this crate still names it: {without}"
    );
    assert!(
        without.contains("karpal_core="),
        "the environment said to lack only this crate lost a dependency: {without}"
    );
    assert_ne!(arguments.edition, "");
}

#[test]
fn a_plain_fence_compiles_without_the_crate() {
    assert_eq!(reach_of("assert_eq!(1 + 1, 2);"), Verdict::CompilesWithout);
    assert_eq!(
        reach_of("fn main() { println!(\"hi\"); }"),
        Verdict::CompilesWithout
    );
    assert_eq!(reach_of(""), Verdict::CompilesWithout);
    assert_eq!(reach_of("// a comment only\n"), Verdict::CompilesWithout);
}

#[test]
fn hidden_lines_lose_their_marker_as_rustdoc_removes_it() {
    let hidden = "# fn main() {\nassert_eq!(1, 1);\n# }\n";
    assert_eq!(reach_of(hidden), Verdict::CompilesWithout);
    let hidden_import = "# use std::collections::HashMap;\nlet m: HashMap<i32, i32> = HashMap::new();\n# assert_eq!(m.len(), 0);\n";
    assert_eq!(reach_of(hidden_import), Verdict::CompilesWithout);
    // A fence that hides the line naming this crate needs it all the same.
    let hidden_name = "# use karpal_optics::SimpleLens;\n# fn main() {\nlet _ = SimpleLens::new(|s: &i32| *s, |_, b: i32| b);\n# }\n";
    assert_eq!(reach_of(hidden_name), Verdict::NeedsTheCrate);
}

#[test]
fn a_leading_inner_attribute_is_hoisted_out_of_the_generated_main() {
    let body = "#![allow(unused_mut)]\nlet mut x = 1;\nx += 1;\nassert_eq!(x, 2);\n";
    assert_eq!(reach_of(body), Verdict::CompilesWithout);
    let two = "#![allow(unused_variables)]\n#![allow(unused_assignments)]\nlet y = 3;\n";
    assert_eq!(reach_of(two), Verdict::CompilesWithout);
    assert_eq!(
        wrapped_in_main("#![allow(unused)]\nlet x = 1;\n"),
        "#![allow(unused)]\nfn main() {\nlet x = 1;\n}\n"
    );
}

#[test]
fn a_fence_naming_the_crate_through_an_included_file_needs_it() {
    // The fence's own text never says the crate's name; the file it includes
    // does. Round 8, R8-3, in a fence instead of a dependency.
    let dir = std::env::temp_dir().join(format!(
        "karpal-optics-reach-include-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("carried.rs");
    std::fs::write(
        &file,
        "pub fn carried() -> i32 {\n    let l = karpal_optics::SimpleLens::new(|s: &i32| *s, |_, b: i32| b);\n    l.get(&7)\n}\n",
    )
    .unwrap();
    let body = format!(
        "include!(\"{}\");\nfn main() {{\n    assert_eq!(carried(), 7);\n}}\n",
        file.display()
    );
    let reach = environment().reach_of(&body, "rust");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(reach.unwrap(), Verdict::NeedsTheCrate);
}

#[test]
fn a_fence_assembling_the_crate_s_name_inside_its_own_macro_needs_it() {
    // Round 8, R8-1, in a fence: the name is assembled where the macro is
    // used, so the fence's text does not contain it. Needs a nightly
    // toolchain, which is this repository's.
    let body = "#![feature(macro_metavar_expr_concat)]\nmacro_rules! optic { () => { $ {concat(karpal_, optics)}::SimpleLens::new(|s: &i32| *s, |_, b: i32| b) }; }\nfn main() {\n    let _ = optic!();\n}\n";
    assert_eq!(reach_of(body), Verdict::NeedsTheCrate);
}

#[test]
fn a_fence_linking_the_crate_by_extern_crate_needs_it() {
    // The mirror of cutting `--extern` out of the environment without this
    // crate: `extern crate` makes the compiler *search* the `-L` directories
    // for the name. Today that changes nothing -- cargo puts this crate's
    // directory in no search path (measured: 39 `-L` values, none the
    // crate's; it hands the crate over as two exact files) -- so this test
    // shows the forms link nothing without the crate, and no more. That the
    // search directory *would* be cut out, were one ever listed, is shown by
    // `arguments_that_do_not_give_rustdoc_this_crate_are_refused`, which
    // fabricates such a listing: keeping it there fails that test.
    let body = "extern crate karpal_optics;\nfn main() {\n    let l = karpal_optics::SimpleLens::new(|s: &i32| *s, |_, b: i32| b);\n    let _ = l.get(&7);\n}\n";
    assert_eq!(reach_of(body), Verdict::NeedsTheCrate);
    // …as an item, which is how a fence stating only the link reads.
    let item = "extern crate karpal_optics;\nuse karpal_optics::SimpleLens;\n";
    assert_eq!(reach_of(item), Verdict::NeedsTheCrate);
    // Renamed at the link, and reached under the new name.
    let renamed = "extern crate karpal_optics as optics;\nfn main() {\n    let l = optics::SimpleLens::new(|s: &i32| *s, |_, b: i32| b);\n    let _ = l.get(&7);\n}\n";
    assert_eq!(reach_of(renamed), Verdict::NeedsTheCrate);
    // A `use` rename, with no `extern crate`.
    let use_renamed = "use karpal_optics as o;\nfn main() {\n    let l = o::SimpleLens::new(|s: &i32| *s, |_, b: i32| b);\n    let _ = l.get(&7);\n}\n";
    assert_eq!(reach_of(use_renamed), Verdict::NeedsTheCrate);
}

#[test]
fn a_fence_of_a_crate_this_environment_lacks_compiles_in_neither() {
    assert_eq!(
        reach_of("fn main() { let _ = karpal_topos::Sieve::new(); }"),
        Verdict::CompilesNowhere
    );
    assert_eq!(
        reach_of("fn main() { let _ = no_such_crate::x(); }"),
        Verdict::CompilesNowhere
    );
    assert_eq!(reach_of("fn { this is not Rust"), Verdict::CompilesNowhere);
}

#[test]
fn the_fence_s_edition_token_is_honoured() {
    let env = environment();
    // `async` is a keyword from edition 2018 on, an ordinary name in 2015.
    let body = "fn async() -> i32 { 1 }\nfn main() { let _ = async(); }\n";
    assert_eq!(
        env.reach_of(body, "rust,edition2015").unwrap(),
        Verdict::CompilesWithout
    );
    assert_eq!(
        env.reach_of(body, "rust").unwrap(),
        Verdict::CompilesNowhere
    );
}

#[test]
fn an_example_stands_on_its_own_text_or_is_refused_with_the_compiler_s_reason() {
    let env = environment();
    // Two that do: one naming this crate, one using a dependency.
    assert_eq!(env.stands_alone("rust", NAMES_THE_CRATE).unwrap(), None);
    assert_eq!(env.stands_alone("rust", USES_A_DEPENDENCY).unwrap(), None);
    // A relative read: no file is beside text handed to the compiler.
    let reading =
        "const SOURCE: &str = include_str!(\"src/lib.rs\");\nfn main() {\n    let _ = SOURCE;\n}\n";
    let why = env
        .stands_alone("rust", reading)
        .unwrap()
        .expect("a relative read does not stand alone");
    assert!(why.contains("cannot resolve relative path"), "{why}");
    // Code that does not compile: refused with the compiler's own line.
    let broken = "fn main() {\n    let _ = karpal_optics::NoSuchType;\n}\n";
    let why = env
        .stands_alone("rust", broken)
        .unwrap()
        .expect("code that does not compile does not stand alone");
    assert!(
        why.contains("error[") && why.contains("NoSuchType"),
        "{why}"
    );
    // A shape rustdoc would wrap: the items are hoisted, the rest is the main.
    let wrapped = "use karpal_optics::SimpleLens;\nlet l = SimpleLens::new(|s: &i32| *s, |_, b: i32| b);\nassert_eq!(l.get(&7), 7);\n";
    assert_eq!(env.stands_alone("rust", wrapped).unwrap(), None);
}

#[test]
fn fences_are_classified_in_parallel_and_in_order() {
    let fences: Vec<(String, String)> = [
        NAMES_THE_CRATE,
        "assert_eq!(2 + 2, 4);",
        USES_A_DEPENDENCY,
        "fn main() { karpal_topos::x(); }",
    ]
    .into_iter()
    .map(|b| ("rust".to_string(), b.to_string()))
    .collect();
    let verdicts = environment().verdicts(&fences).unwrap();
    assert_eq!(verdicts, [Some(true), Some(false), Some(false), None]);
    // One compiler at a time gives the same answers.
    let serial: Vec<Option<bool>> = fences
        .iter()
        .map(|(info, body)| environment().verdict(info, body).unwrap())
        .collect();
    assert_eq!(verdicts, serial);
}

#[test]
fn a_compilation_that_does_not_finish_is_refused_not_waited_for() {
    let env = environment();
    let err = env
        .reach_within(USES_A_DEPENDENCY, "rust", Duration::from_millis(1))
        .unwrap_err();
    assert!(err.contains("did not finish"), "{err}");
}

/// A compiler of our own: a script that reads the fence from standard input,
/// kills itself when the fence carries `marker` -- in every run, or with
/// `only_without_crate`, only in a run whose arguments do not give this crate
/// -- and otherwise is `rustc`.
fn compiler_that_dies_on(marker: &str, only_without_crate: bool) -> std::ffi::OsString {
    let dir = std::env::temp_dir().join(format!(
        "karpal-optics-reach-wrapper-{}-{}-{}",
        std::process::id(),
        marker.len(),
        only_without_crate
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let real = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let wrapper = dir.join("rustc-wrapper");
    std::fs::write(
        &wrapper,
        format!(
            r#"#!/bin/sh
src=$(cat)
case "$src" in
  *{marker}*)
    case " $* " in
      *" karpal_optics="*) ;;
      *) kill -9 $$ ;;
    esac ;;
esac
printf '%s' "$src" | exec '{real}' "$@"
"#,
            real = real.to_string_lossy()
        ),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    wrapper.into_os_string()
}

#[test]
fn one_unjudgeable_fence_among_judged_ones_refuses_the_whole_question() {
    // Judged in parallel, each in its own compilation: one whose answer
    // cannot be read must not leave its neighbours' verdicts standing as if
    // the whole question had been answered.
    let crate_dir =
        std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("under cargo"));
    let env = DoctestEnvironment::learn(
        crate_dir,
        "cargo".into(),
        compiler_that_dies_on("GUARD_DIE_HERE", false),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let many = vec![
        ("rust".to_string(), "assert_eq!(1 + 1, 2);".to_string()),
        ("rust".to_string(), NAMES_THE_CRATE.to_string()),
        (
            "rust".to_string(),
            "fn main() { /* GUARD_DIE_HERE */ }".to_string(),
        ),
        ("rust".to_string(), USES_A_DEPENDENCY.to_string()),
    ];
    match env.verdicts(&many) {
        Err(e) if e.contains("fence #3") && e.contains("signal") => {}
        other => panic!("the question was answered: {other:?}"),
    }
    // One at a time, the neighbours are judged and the fence is refused.
    assert_eq!(env.verdict("rust", NAMES_THE_CRATE).unwrap(), Some(true));
    assert_eq!(env.verdict("rust", USES_A_DEPENDENCY).unwrap(), Some(false));
    assert!(
        env.verdict("rust", "fn main() { /* GUARD_DIE_HERE */ }")
            .is_err()
    );
}

#[test]
fn a_compiler_that_ends_by_a_signal_gives_no_verdict() {
    // The mirror of round 8's R8-8: an outcome that cannot be read must not
    // be counted as an answer. A compiler killed by a signal has no exit
    // status; read as `success() == false` it would say "does not compile",
    // and killed in the run without this crate alone it would make a fence
    // that compiles nowhere look like one that needs the crate (shown: that
    // mutant gave `Ok(NeedsTheCrate)`).
    let crate_dir =
        std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("under cargo"));
    for (only_without_crate, marker, why) in [
        (
            true,
            "GUARD_SIGNAL_WITHOUT_THE_CRATE",
            "killed in the run without this crate alone",
        ),
        (false, "GUARD_SIGNAL_EVERY_RUN", "killed in both runs"),
    ] {
        let env = DoctestEnvironment::learn(
            crate_dir.clone(),
            "cargo".into(),
            compiler_that_dies_on(marker, only_without_crate),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        // The controls carry no marker, so the wrapper passes them on.
        assert_eq!(
            env.reach_of(NAMES_THE_CRATE, "rust").unwrap(),
            Verdict::NeedsTheCrate
        );
        let body = format!("fn main() {{ /* {marker} */ }}");
        match env.reach_of(&body, "rust") {
            Err(e) if e.contains("signal") => {}
            other => panic!("{why}: a verdict was given: {other:?}"),
        }
    }
}

#[test]
fn what_the_trait_reports_is_the_verdict() {
    let env = environment();
    assert_eq!(env.verdict("rust", NAMES_THE_CRATE).unwrap(), Some(true));
    assert_eq!(env.verdict("rust", USES_A_DEPENDENCY).unwrap(), Some(false));
    let elsewhere = "fn main() { karpal_topos::Presheaf::<u8, u8>::empty(); }";
    assert_eq!(env.verdict("rust", elsewhere).unwrap(), None);
}

#[test]
fn a_fence_that_compiles_only_as_written_is_judged_as_written() {
    // A module declared in the fence is at the crate root as written; wrapped
    // in the main the rule generates for a fence without one, it is not, and
    // `crate::` does not reach it. So the rule compiles a fence as written
    // first. (Two guesses at what else wrapping breaks -- `#[macro_use]
    // extern crate`, `#[macro_export] macro_rules!` -- compile inside a
    // function and judged nothing; asked of the compiler, this one does.)
    let body = "mod model {\n    pub struct User {\n        pub name: String,\n    }\n}\nuse crate::model::User;\nfn main() {\n    let u = User { name: String::from(\"a\") };\n    let _ = u.name;\n}\n";
    assert_eq!(reach_of(body), Verdict::CompilesWithout);
    assert_eq!(environment().stands_alone("rust", body).unwrap(), None);
}

#[test]
fn a_compiler_that_answers_everything_the_same_way_is_refused_by_calibration() {
    // Were such an environment accepted, every fence would compile nowhere (or
    // with the crate), and the real tree would pass having judged nothing.
    let dir = std::env::temp_dir().join(format!("karpal-optics-reach-liar-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let crate_dir =
        std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("under cargo"));
    for (n, (script, what)) in [
        ("#!/bin/sh\nexit 0\n", "a compiler that accepts everything"),
        ("#!/bin/sh\nexit 1\n", "a compiler that refuses everything"),
    ]
    .into_iter()
    .enumerate()
    {
        let wrapper = dir.join(format!("rustc-liar-{n}"));
        std::fs::write(&wrapper, script).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let err =
            DoctestEnvironment::learn(crate_dir.clone(), "cargo".into(), wrapper.into_os_string())
                .expect_err(what);
        assert!(
            err.contains("do not differ by exactly this crate"),
            "{what}: {err}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cargo_that_cannot_be_run_is_refused_by_name() {
    let err = DoctestEnvironment::learn(
        std::path::PathBuf::from("."),
        std::ffi::OsString::from("/no/such/cargo-karpal-optics-guard"),
        std::ffi::OsString::from("rustc"),
    )
    .unwrap_err();
    assert!(err.contains("could not run cargo"), "{err}");
    assert!(err.contains("/no/such/cargo-karpal-optics-guard"), "{err}");
}

#[test]
fn arguments_that_do_not_give_rustdoc_this_crate_are_refused() {
    use std::ffi::OsString;
    let make = |pairs: &[(&str, &str)]| -> Vec<OsString> {
        pairs
            .iter()
            .flat_map(|(flag, value)| [OsString::from(*flag), OsString::from(*value)])
            .collect()
    };
    let no_crate = make(&[
        ("--extern", "karpal_core=/x/libkarpal_core-1.rlib"),
        ("-L", "dependency=/x"),
    ]);
    let err = DoctestEnvironment::cut(no_crate).unwrap_err();
    assert!(err.contains("do not give rustdoc this crate"), "{err}");
    let with_crate = make(&[
        ("--extern", "karpal_core=/deps/libkarpal_core-1.rlib"),
        (
            "--extern",
            "karpal_optics=/optics/out/libkarpal_optics-2.rlib",
        ),
        ("-L", "dependency=/deps"),
        ("-L", "dependency=/optics/out"),
        ("--cfg", "feature=\"x\""),
        ("--edition", "2021"),
    ]);
    let cut = DoctestEnvironment::cut(with_crate).unwrap();
    let optics = OsString::from("dependency=/optics/out");
    assert!(cut.with_crate.contains(&optics));
    assert!(!cut.without_crate.contains(&optics));
    assert!(
        !cut.without_crate
            .iter()
            .any(|a| a.to_string_lossy().contains("karpal_optics")),
        "{:?}",
        cut.without_crate
    );
    assert!(
        cut.without_crate
            .contains(&OsString::from("dependency=/deps"))
    );
    assert_eq!(cut.edition, OsString::from("--edition=2021"));
    assert_eq!(
        cut.without_crate.iter().filter(|a| *a == "--cfg").count(),
        1
    );
    // Two pairs left out: `--extern karpal_optics=…` and `-L dependency=/optics/out`.
    assert_eq!(cut.with_crate.len(), cut.without_crate.len() + 4);
}

#[test]
fn the_recorder_writes_its_arguments_exactly_and_runs_nothing() {
    let dir = std::env::temp_dir().join(format!(
        "karpal-optics-reach-recorder-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("record.sh");
    std::fs::write(&script, guard::reach::RECORDER).unwrap();
    let mut permissions = std::fs::metadata(&script).unwrap().permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    {
        use std::os::unix::fs::PermissionsExt;
        permissions.set_mode(0o755);
    }
    std::fs::set_permissions(&script, permissions).unwrap();
    let out = dir.join("arguments");
    std::fs::create_dir_all(&out).unwrap();
    let status = std::process::Command::new(&script)
        .args(["--edition=2024", "a b", "c\"d", "--crate-name", CRATE])
        .env(guard::reach::ARGUMENTS, &out)
        .status()
        .unwrap();
    assert!(status.success(), "the recorder failed: {status}");
    let recorded = guard::reach::recorded_in(&out).unwrap();
    assert_eq!(recorded.len(), 1, "one invocation, one file");
    assert_eq!(
        recorded[0],
        [
            OsString::from("--edition=2024"),
            OsString::from("a b"),
            OsString::from("c\"d"),
            OsString::from("--crate-name"),
            OsString::from(CRATE),
        ]
    );
    assert!(guard::reach::names_this_crate(&recorded[0]));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_cargo_gives_this_crate_s_doctests_is_recorded_once_per_crate() {
    let env = environment();
    let shown = format!("{:?}", env.arguments());
    assert!(shown.contains("--edition="), "{shown}");
    assert!(
        shown.contains("dependency="),
        "no search directories: {shown}"
    );
}
