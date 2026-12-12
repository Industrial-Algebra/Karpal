# Review Contract — Audit: `karpal-optics`, round 9

**Round:** 9 of ≤12 · **Dispatch class:** Review (floor gpt-6.1-sol) · **Record:** PR #189 (`chore/audit-karpal-optics` → `develop`). **The orchestrator posts this round's report to the PR as one comment, verbatim.** Rounds 1–8: converged on the mathematics in rounds 1–3; rounds 4–8 on the guard that keeps the books' optics examples compiled, and on the record. Round 8 replaced the guard's text rules with a question put to the compiler. **This round reviews that rule as a proof, and the record's instruments.**

**Target:** `/home/lucien/working/industrial-algebra/Karpal`, branch `chore/audit-karpal-optics` at the **docs-only commit that adds this file** (mutants record §17, migration row 4, this file), whose code is **`3723842`** (parents `48bdfea`, `324e3c0`); before it, docs `1f938604` / code `32218de`. The library's compiled source is unchanged since `c97ee6a`: `git diff c97ee6a 3723842 -- karpal-optics/src` is empty, and the docs commit changes under `karpal-optics/src` one doc comment in `book_examples.rs` — a module compiled only under `--doc` (§17.7) — and nothing else (`git diff c97ee6a <docs sha> -- karpal-optics/src ':!karpal-optics/src/book_examples.rs'` is empty). **Do not modify the original checkout** (work on a copy; a detached worktree is fine).

**Numbers (orchestrator-measured, each with the command that produced it — re-measure them):**

| What | Command | Number |
|---|---|---|
| `karpal-optics`, each of four toolchains | `cargo test -p karpal-optics` | **310 / 0 / 7 ignored** = 196 lib + **25 reach** + 51 sync (+1 ignored regenerator) + 38 doctests (37 + 1) |
| workspace, features on | `cargo test --workspace --all-features` | **1,722 / 0 / 12** |
| workspace, CI's line | `cargo test --workspace` | 1,682 / 0 / 12 |
| discovery + lonis | `cargo test -p karpal-discovery --features lonis` | 150 / 0 |
| Clippy, CI's two lines | `cargo clippy --workspace -- -D warnings`; the five-crate all-targets line | exit 0 on each toolchain |
| rustdoc, CI's line | `RUSTDOCFLAGS='-D warnings -D missing-docs' cargo doc -p karpal-core -p karpal-algebra -p karpal-profunctor -p karpal-free -p karpal-optics --no-deps` | exit 0 and 0 unresolved on the three nightlies; **exit 101, 2 unresolved on stable 1.98.0** — in `karpal-core` and `karpal-profunctor` (A.6; forwarded) |
| four real packages | `cargo package -p karpal-optics`, unpacked fresh: plain / beside a foreign `netlify.toml` / `.workspace` in the description / a metadata `workspace` key / a string whose content ends in a quote | **310 / 0 / 7 each**, exit 0; the four-quote ending in the packaged manifest |
| the copy | the ignored regenerator, then `cmp` against a non-empty before-file | byte-identical, **41,985 bytes** |
| the books | the orchestrator's `inventory.py` | 98 pages, 823 fences, **667 runnable rust**, 0 `mod`, 0 `include`, 0 `path =`, 1 `$` |
| the tree, by the guard | `cargo test -p karpal-optics --test book_examples_sync every_runnable_book_example_is_compiled -- --nocapture` | *"inventory: 35 distinct runnable examples on 12 page(s) that carry one, of 97 walked; copy: 35 fences"*; *"554 … with and without its name: 93 compile without it, 0 need it, 461 compile neither way"* — **the same on stable 1.98.0** |
| mutants | `mutants_r8.py` under `/tmp/r8-fix/`; a verdict only when applied **and compiled** | **25 applied, 25 killed**; M1, M21, M22 again on stable: killed |
| the round-8 constructs, replayed | the drivers under `/tmp/r8-final4/repro/` (`probes.py`, `extra-probes.py`) | guard **50 / 1**, naming `book/src/r8-probe.md line 1`; copied, **39 / 0**; without the supplied macro, **38 / 1** — each of the five |
| the scanner | eight forms × two files, injected one at a time | **16 of 16** refused naming the line; clean tree exit 0 |

**Four toolchains.** CI's is the floating nightly — today `nightly-2026-12-11` (1.102.0-nightly, e25a27c33); `nightly-2026-12-10` (1.102.0-nightly, 4d56d8a17) was CI's on 10 December; the repository's `rust-toolchain.toml` resolves `1.101.0-nightly`; and **stable 1.98.0 is what a published package is tested by**, because a package carries no toolchain file. All four were run for every row above that is a cargo command. Read the `rustc` line of each CI job; if the floating nightly has moved, say so.

---

## What eight rounds have shown about this crate's record

**Seventy-nine orchestrator errors** (mutants record §13.5–§16.8, §17.8). The compiled facts have held in every round. What fails is prose; then instruments; then counts; then *looking*. Round 8 added the sharpest instrument failures so far, all of them in evidence I was about to cite:

- a probe whose three exit codes were one environment failure three times, read as a refusal and two controls (error 75);
- a package variant that had lost the form it existed to carry, its count of 0 read inside a passing line (76);
- a status line that **could not print a non-zero exit code**, so that ninety `exit=` numbers in a full run were unmeasured — including `exit=0` beside `error: could not document` (79).

So for round 9, six questions about every "fixed" and every number:

1. **What is its mirror?** For every rule that now says yes to one thing and no to another, find the input that is wrongly *refused* or wrongly *judged*.
2. **Would it have been red?** For every green gate, say what it prints with the checked thing removed.
3. **What other form does it have?** Every "not claimed", "cannot" and "refused" in the record is a claim about the forms that were compiled or read. Name the construct's other forms; compile or run one.
4. **Which instrument produced the number?** Which toolchain; `--all-features` or plain; a fixture that could fail or one that could not — **and was its exit code measured?** (`echo "$(date …)" … exit=$?` prints 0 whatever ran.)
5. **What does the rule not see?** The rule is now put to the compiler in one environment. Say what that environment has that another lacks, and the reverse.
6. **Is the verdict a verdict?** An exit code is not. For every "refused", give the refusal line; for every "ran nothing", the count of tests that were filtered out; for every count, the control beside it.

---

## Part A — verify every round-8 disposition against the tree

Round 8: the reviewer's **R8-1 … R8-10**, fixed in `324e3c0`; the orchestrator's own, in `48bdfea` and `3723842` (§17.9). **A "fixed" that is not fixed is P1.**

**A.1 (R8-1 … R8-5) The rule: a fence needs this crate when it compiles in this crate's doctest environment and does not compile in the same environment less this crate's name.** `karpal-optics/tests/guard/reach.rs`: `DoctestEnvironment` (`learn`, `of_this_crate`, `cut`, `calibrate`, `reach_of`, `stands_alone`), `Reach`, `RECORDER`, `library_that_is_not_there`; `book_examples_sync.rs`: `check`, `check_with`, `real_reach`, `inventory`, `Verdicts`; 25 tests in `tests/book_examples_reach.rs`.

 - **Attack the proof** (the module header's "Why that is sound"): *a doctest can use an item of this crate only by a path that resolves to it — its own tokens or a macro's expansion at that call site — or through an impl the crate defines for a type that exists without it; a path that resolved to this crate fails without it; an impl changes an outcome only where method resolution had failed.* Find a runnable fence that **uses this crate and compiles without its name**: an impl in this crate of a trait from `karpal_core` or `std` for a type from another crate, invoked by method syntax (does the fence then compile without — and is it then "not this crate's example"? is that the right call?); a use inside `#[doc]`, `#[cfg_attr]`, a const, a `const fn`, an attribute argument; a macro that expands to a path only under a `cfg`; two crates providing the same name; `extern crate karpal_optics;` in a nested module or behind `#[macro_use]`; a fence whose info string names another edition (`rust,edition2018`, `rust,edition2015`) — the guard follows `edition…` tokens alone.
 - **The mirror.** What is judged *needs the crate* that is not an optics example, or *compiles neither way* that is one? (An indirect example with a typo is classed nowhere and is demanded only if it names the crate — stated as not claimed (1); say if you disagree.) What is refused that should compile: a fence reading a file by a path that is relative to the **book**, not the crate?
 - **The two shapes.** `unhidden`, `wrapped_in_main`. Compile fences that rustdoc accepts and the shapes break, or break and rustdoc accepts: `fn main` present with leading attributes; `#![no_std]` with a `#[panic_handler]`; `#[macro_use] extern crate` at the top of the fence; a bare `#` hidden line; a hidden block (```` ``` ```` hidden lines around a `main`); a fence that is only items.
 - **The environment.** Learned under `cargo test --workspace --all-features --doc`, with `RUSTDOC` set to the recorder. **Is it the right one?** Compare it, argument by argument, with what `cargo test --doc -p karpal-optics` gives rustdoc for the copy (resolver 2: a dependency's features under `--workspace` are the union). Name a fence whose verdict differs between the two, or say why there is none. Is `RUSTDOC` honoured by the toolchain you are on? Is `RUSTDOC_WRAPPER` (the header says not, measured on this toolchain)?
 - **Without the crate.** The `--extern karpal_optics=…` entry names a library that exists nowhere; every search directory stays. On this toolchain and on stable 1.98.0: by what argument, if any, can `karpal_optics` still be reached in that environment — a search directory holding `libkarpal_optics-<hash>.rlib`; a `--extern` alias; a second entry for the crate? (On a nightly cargo there are two entries for this crate: the first is made dangling, the second dropped.) `the_environments_differ_by_exactly_this_crate` asserts the form; `a_fence_linking_the_crate_by_extern_crate_needs_it` the effect.
 - **Calibration.** Three probes: this crate loads with its name and not without; `karpal_core` loads without; every other crate the environment names loads without this one. **What environment passes all three and is not "cargo's, less exactly this crate"?** (A wrapper compiler is out of scope — the rule uses the real `rustc`.) What would the probes not see?
 - **Stands alone.** Compiled from an empty directory, text on standard input. Compile the forms: `include_str!("src/lib.rs")`; `include!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/lib.rs"))` (absolute at compile time — the header does not claim it, (1b)); `env!`, `option_env!` without a read; `#[path = "x.rs"] mod x;`. For each: what does the guard say, what does rustdoc say in the copy, and should (1b) be a finding?
 - **An unreadable outcome is a failure.** Signal, timeout (240 s), a busy file, a non-UTF-8 argument. Which of these has a test that would be red with the handling removed? (`a_compiler_that_ends_by_a_signal_gives_no_verdict`, `one_unjudgeable_fence_among_judged_ones_refuses_the_whole_question`, `a_file_reported_busy_is_waited_for_and_the_wait_is_named`.)
 - **The entry point.** `check()` uses `real_reach()`; `check_with` takes a scripted rule. Is any fixture still answering for the compiler where the real rule should speak? `grep -n 'check_with' karpal-optics/tests/book_examples_sync.rs`.
 - **Replay the five constructs** (the drivers are under `/tmp/r8-final4/repro/`, `probes.py` and the reviewer's `extra-probes.py`): each must be refused naming `book/src/r8-probe.md line 1`, compile once copied, fail without the supplied macro. **Print each step's refusal line and its test line; an exit code is not a verdict** (error 75 — the orchestrator's own probe was one environment failure three times).
 - **Cost.** 554 fences, compiled twice, on every run of the sync target: about ten seconds here. Say what it is on your machine, and whether a timeout of 240 s per compile can make a slow machine fail closed in practice.

**A.2 (R8-6) The scanner is a named lint, not a proof.** `the_named_ways_up_appear_only_where_they_are_allowed`, which calls [`the_lint`] on the two files' text: `WAYS_UP` (thirteen), `dots_in_a_string`, `ALLOWED_IN_REACH` (four lines), `NOT_A_PATH_POP`, the items of this file it may appear in, and — from `3723842` — the refusal of an allowance that answers no line (`an_allowance_that_answers_no_line_is_refused`).
 - **Attack the list, not the comment.** A way up in no listed form: a path built by `format!` from parts none of which is `..` (`"{"}{"}`… or `String::from_utf8` — listed; `char::from(46)`; a `PathBuf` extended by push of a `Component` obtained otherwise). Each such is a **known limit of a lint that says so** — file it only if the record claims more.
 - **The mirror.** What ordinary line of the guard would the list refuse? `.pop()` on a `String` is allowed by receiver's name (`NOT_A_PATH_POP`): name a receiver not on that list.
 - **Both files.** The lint reads `book_examples_sync.rs` and `guard/reach.rs` by `include_str!`. A third guard file would not be read: is there one?
 - **Leftover allowances.** The lint refuses an allowance that answers no line. Is every allowance it now carries live (the lint says so on each run — would it be red with one made dead)? Is the rule's own test red with the rule removed (M25)?

**A.3 (R8-7, R8-8) Removed with the machinery.** The proc-macro predicate and the dependency-source read refusal are gone because nothing is read of a dependency any more. Verify: `grep -nE 'dependency_closure|can_assemble_a_name|check_dependency_sources|has_a_path_attribute|includes_another_file|declares_proc_macro|proc-macro' karpal-optics/tests/` finds prose only. **Is removal a fix?** The claim is gone with the code; say if any sentence in the record or the headers still makes the claim. R8-8's mirror in the new rule — a compile whose outcome cannot be read — has `a_compiler_that_ends_by_a_signal_gives_no_verdict`: would that test be red with the handling removed?

**A.4 (R8-9, R8-10) Prose.** §16.2's strikethrough; the assumption in `karpal-optics/Cargo.toml`; migration row 4; §16.9's copy row scoped by commit. Is each true, and is each number the one its command prints?

**A.5 (§17.9) The orchestrator's own findings.** Each says it was reproduced before it was fixed. Are the reproductions on record enough to redo them? Is any fix narrower than its finding? In particular: **the stable-compiler findings** — (66) a package is tested by the machine's compiler; (67) the cut assumed cargo's layout. Re-do both on a stable toolchain: unpack a real package, run `cargo test -p karpal-optics` with stable, read the skip line of `a_fence_assembling_the_crate_s_name_inside_its_own_macro_needs_it` and the guard's `cargo gave rustdoc …` line.

**A.6 A stable compiler in the gates; a rustdoc difference forwarded.** With CI's rustdoc flags the five-crate line is green on the three nightlies and reports **2 unresolved links on stable 1.98.0**: `karpal-core/src/contravariant_lt.rs:22` (`[`ContravariantLt`]`), `karpal-profunctor/src/forget.rs:5` (`[`Monoid`]`). The orchestrator's account (§17.12): when the `mod` declaration in the crate root carries a doc comment of its own, stable 1.98's rustdoc resolves the file's inner-doc links **at the declaration**. **Compile the five-line reproducer yourself** — `lib.rs`: `/// a doc` above `pub mod m;`; `m.rs`: `//! links to [`T`]` above `pub trait T {}` — on stable and on a nightly, with and without the declaration's comment. Then say: is the account right; is it this branch's (neither crate's source differs from `develop` here); and what severity a forwarded finding of this shape deserves.

**A.7 CI, with the toolchains.** Query the **full** SHAs of `324e3c0`, `48bdfea`, `3723842` and the docs commit: expect 3 runs each, `success` everywhere. Read the `rustc` lines. The orchestrator ran CI's nightly for both dates, the repository's nightly and stable before each push.

**A.8 Mutants of record.** M1–M25 (M5 as M5a and M5b), §17.10 — a new series for the new code — each killed by a named test on this code, or **equivalent** with an argument. The driver is `/tmp/r8-fix/mutants_r8.py`; a mutant that did not apply or did not compile is not a kill, **and a kill is evidence only if the failure is the one the mutant's name says** — read the kept log's sentence (errors 69, 70). M1's final form is killed by calibration's own sentence; re-run it on a nightly and on stable (`KARPAL_GUARD_MUTANT_TOOLCHAIN=stable`).

---

## Part B — every sentence written in round 8, as a mathematician and as a reader

Mutants record §17 (17.1–17.12), migration row 4, the module header of `tests/guard/reach.rs` — in particular its **"What is not claimed"** list, (1)–(7), each a sentence to test — the sync tests' header, and the copy's header. A sentence that states a fact about cargo, rustdoc, rustc, the filesystem or this repository is a claim: check it. A sentence that argues is a proof: find its gap or say it holds.

## Part C — laws, examples, lattice: confirm nothing regressed

Unchanged since round 7, and checkable in one line: `git diff c97ee6a 3723842 -- karpal-optics/src` is empty, and `git diff c97ee6a <docs sha> -- karpal-optics/src ':!karpal-optics/src/book_examples.rs'` is empty (that one file's doc comment is the correction of §17.7); the law matrix, the witnesses, the `From` edges and the lattice are as rounds 3–7 reviewed them. Confirm the 38 doctests and the 196 library tests still say what §8–§10 of the record say they say, on all four toolchains.

## Part D — mutants

Re-run any subset you doubt. Then: which sentence in §17 or in the module header has **no** mutant behind it? Name three, and write the mutant that would test each.

## Part E — documents, whole

`docs/MIGRATION-0.10-karpal-optics.md` row 4; the mutants record §17; this file. Stale claims, numbers without commands, history that does not match the commits. **And one question for the whole record:** §16.9's and earlier gates tables report exit codes. The scripts that produced §17's first run could not print a non-zero one (error 79); round 7's could. Say which tables you can vouch for by their counts alone.

## Part F — downstream and CI

`karpal-std` (row 1 of the migration table), Orlando, `karpal-discovery`'s concept data, `karpal-profunctor/README.md` — unchanged since round 7. CI on the three SHAs of A.7.

---

## What the orchestrator believes but has not verified

 - (a) **The rule is sound:** a runnable fence that compiles in this crate's doctest environment without `karpal_optics` being nameable cannot use this crate with it.
 - (b) The environment learned under `--workspace --all-features --doc` is the widest this workspace gives a doctest of this crate; what `cargo test --doc -p karpal-optics` gives the copy is that or narrower, and no fence's verdict changes between them in a direction that hides an example.
 - (c) Calibration refuses every environment that is not "cargo's, less exactly this crate".
 - (d) With this crate's `--extern` entry made dangling and no search directory removed, the crate is unreachable by name and by search on every cargo layout (one `deps/` or one per crate).
 - (e) **The verdicts do not depend on the compiler:** 93 / 0 / 461 on stable 1.98.0 and on nightly 1.102.
 - (f) An unreadable outcome — a compiler ended by a signal, a timeout, a busy file past its waits, a non-UTF-8 argument — is always a failure, never a verdict.
 - (g) Every relative read is refused by the compiler in the stand-alone compile; an absolute read is not claimed (1b), and that is a limit and not a finding.
 - (h) The scanner is a lint over thirteen named forms and one rule about `..` in strings — no more — and says so.
 - (i) Nothing remains of the dependency machinery, and no claim is made about a dependency of this crate except (j).
 - (j) Should a dependency ever depend on this crate, the third calibration probe refuses the environment. **Not tested on a real such workspace.**
 - (k) A package is tested by whatever compiler the machine has; a test needing a nightly construct asks the compiler and skips, saying so, where it does not.
 - (l) Every number in §17 and in the round-8 triage comment has its command, and — from `48bdfea`'s run on — a measured exit code.
 - (m) The two stable-only unresolved links are a rustdoc behaviour on two closed crates, not this branch's (forwarded).
 - (n) Refusing the umbrella form remains better than a `karpal-std` dev-dependency; the **74** `karpal_std` book fences are still compiled by no test in the repository (forwarded).

Attack (a)–(f) first.

---

## Convergence and conduct

 - **Convergence is zero P1 and zero P2.** P3s do not block; fix them anyway. Severities: **P1** a false mathematical, categorical, or public claim, or a guard/claim mismatch; **P2** invalid evidence for a true claim, or a test that does not test what it says; **P3** stale or unclear prose.
 - Reproduce every finding before filing it; give the reproduction (command, input, observed vs expected). For anything about what compiles: **compile it.**
 - **A green result is evidence only if it would have been red.** For every gate you re-measure, say what it would print with the checked thing removed — and whether your instrument could have printed it red.
 - Evidence under `/tmp/optics-r9-evidence/`: report as `report.md` — verdict first line in the form `**HEAD <sha> — X P1 / Y P2 / Z P3 — CONVERGED | NOT CONVERGED.**`, findings table (id, severity, title, location, reproduction, requested fix), exact reproductions, Parts A–F, mutant table, re-measured numbers against this contract, and an **ambiguity footer**: every place this contract was unclear, with what you did.
 - Post findings inline on PR #189 as well as in the report.
 - Do not modify the original checkout; remove temporary source and package trees after capturing evidence. If a provider error interrupts you, leave your scratch under `/tmp/optics-r9-evidence/` so you can be resumed. Rounds 6, 7 and 8 were each interrupted once by a provider-side classifier on security-flavoured wording: describe probes plainly, as tests of a test suite's own claims.
