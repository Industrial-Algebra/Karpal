# Review Contract — Audit: `karpal-optics`, round 8

**Round:** 8 of ≤12 · **Dispatch class:** Review (floor gpt-6.1-sol) · **Record:** PR #189 (`chore/audit-karpal-optics` → `develop`). **The orchestrator posts this round's report to the PR as one comment, verbatim.** Round 7's report and its triage are the two most recent orchestrator comments there before this dispatch.

**Target:** `/home/lucien/working/industrial-algebra/Karpal`, branch `chore/audit-karpal-optics` at the **docs-only commit that adds this file** (mutants record §16, migration row 4, this file), whose code is **`32218de`** — three commits on the reviewed code: `a7e2ac14` (the seven findings), `1ae63a1` and `32218de` (two of the orchestrator's own, §16.11–§16.12). `git diff c97ee6a 32218de -- karpal-optics/src` is **empty**: rounds 6–8 touch the library not at all, only its guard (`karpal-optics/tests/book_examples_sync.rs`), the copy `book-examples.md`, the crate's manifest (one dev-dependency added), the workspace manifest and the lockfile.

**Numbers (orchestrator-measured, each with the command that produced it — re-measure them):**

| What | Command | Number |
|---|---|---|
| `karpal-optics`, each toolchain | `cargo test -p karpal-optics` | **286 / 0 / 7 ignored** = 196 lib + **52 guard** (+1 ignored regenerator) + 38 doctests (283 + 3) |
| workspace, features on | `cargo test --workspace --all-features` | **1,698 / 0 / 12 / 75 suites** (1,695 + 3) |
| workspace, CI's line | `cargo test --workspace` | 1,658 / 0 / 12 / 74 |
| discovery + lonis | `cargo test -p karpal-discovery --features lonis` | 150 / 0 |
| four real packages | `cargo package -p karpal-optics`, unpacked fresh: plain / `.workspace` in the description / a metadata `workspace` key / the four-quote ending | **286 / 0 / 7 each** |
| the copy | `cmp` after the ignored regenerator, against a non-empty before-file | byte-identical, **42,408 bytes** |
| the books | the orchestrator's `inventory.py` | 98 pages, 823 fences, **667 runnable rust**, 0 `mod`, 0 `include`, 0 `path =`, 1 `$` |
| dependency sources | `grep -rwE 'include' karpal-core/src` | two, both prose; 0 `include_str!`, 0 `#[path`, 0 `${`, 0 `$$` in either dependency |
| mutants | three drivers, each refusing unless exactly one anchor matched | **67 applied, 67 killed** (A 6, B 15, C 26, E 7, S 13) |
| scanner sensitivity | seven stray forms injected one at a time | seven failures naming the line; restored, a pass |

**Two toolchains.** CI's is `nightly-2026-12-10` (1.102.0-nightly); the local default is `1.101.0-nightly` (the one `rust-toolchain.toml` resolves). Both were run for every row above that is a cargo command. Read the `rustc` line of any CI log you cite.

---

## What seven rounds have shown about this crate's record

**Fifty-one orchestrator errors** (mutants record §13.5, §13.8, §14.8, §15.6, §15.9–15.12, §16.8). The compiled facts have held in every round. What fails is prose; then instruments; then counts; then *looking*.

Round 7 added the sharpest form of the last. The reviewer filed seven findings against rounds 5–6's fixes, and I fixed them. Then, asking **my own fixes** the questions this contract family asks, I found three more before this dispatch: a path scanner whose rule was narrower than its comment (§16.4); a proc-macro crate by `crate-type`, which my R7-4 fix did not read (§16.11); a dependency's macro carried in by `include!` from a file the walk never opened, which rounds 6 and 7 had six times written down as impossible (§16.12). Each was reproduced before it was fixed. None was found by a test that already existed.

So for round 8, five questions about every "fixed":

1. **What is its mirror?** For every rule that now says yes to one thing and no to another, find the input that is wrongly *refused*.
2. **Would it have been red?** For every green gate, say what it prints with the checked thing removed.
3. **What other form does it have?** For every "refuted", "cannot" or "none's" on record, the claim is of the form that was compiled or read. Name the construct's other forms; compile or run one.
4. **Which instrument produced the number?** Local nightly or CI's; `--all-features` or plain; a fixture that could fail or one that could not.
5. **What does the rule not see?** Every rule in this guard is a token rule or a manifest rule. For each, say what reaches the crate without its tokens. (§16.12 exists because rounds 6–7 answered "a dependency's source" with a directory listing.)

---

## Part A — verify every round-7 disposition against the tree

Round 7: the reviewer's **R7-1 … R7-9**, fixed in `a7e2ac14`; the orchestrator's own, `1ae63a1` and `32218de`. **A "fixed" that is not fixed is P1.**

**A.1 (R7-1) Names are read in ASCII; a non-ASCII character beside a name is a refusal.** `is_name_char`, `unreadable_name`, `ident_run`, `dollar_ident_bang`, `out_of_line_module`.
 - Compile the forms: a metavariable or module name continued by a letter in another script, a combining mark, a digit, `_`; a raw name (`$r#m!`); a name of only `$`; CRLF between `$` and the name. Each either fails to compile as a doctest of a crate depending on this one, or is refused — say which.
 - **The mirror.** What runnable Rust is refused that should not be? (`$m:ident => { }` and `$m (x)` are not; `$名:ident => { }` is.) Is refusing the last right, or over-refusal that should be narrowed?
 - Cost on the real books: re-measure **667 / 0 / 0 / 0 / 1** with your own counter and say exactly what it counts.

**A.2 (R7-2) A package's root is the crate; it locates itself in one place; the guard's own source is scanned for any other way up.** `GuardPaths::in_dirs`, `repository`, `deployment_file`, `every_path_above_the_crate_comes_from_guard_paths`.
 - **Attack the scanner's rule, not its comment.** It sees: the crate's location from the environment; a string holding `..`; `.parent()`, `.ancestors()`, `.pop()`, `ParentDir`. Inject, one at a time, a way up that uses none of them — bytes or `OsString` assembled into a path, `PathBuf::from_iter(..)`, `current_dir()`, `env::var_os("CARGO_MANIFEST_DIR")` spelled so the token is split, `concat!`/`concat_bytes!` at compile time, `option_env!` — into a function outside the named allowances, and say whether the test fails. Any that passes is a finding.
 - Real packages, alone and beside a known optics page, a workspace README, a crate README, an unreadable book directory **and a foreign `netlify.toml`**: the same skip in all. Unpack into a fresh directory each time.
 - **Read the code for the literal claim.** After the two facts, is any path outside the crate directory so much as `stat`ed?
 - The two accepted limits (a hand-normalised checkout with a stray marker; a package's copied bodies cannot be compared) — say if you disagree that they are limits and not findings.

**A.3 (R7-3, R7-4, R7-5) Manifests are read with `toml`'s parser; inheritance per table; proc-macro by `[lib]` key or by `crate-type`; dependencies by table.** `parse_manifest`, `inherits_from_a_workspace`, `declares_proc_macro`, `dependencies`, `dependency_tables`, `source_root`.
 - **The parser settles TOML, not cargo.** Find a manifest that is valid TOML, that cargo accepts, and that this reader reads differently from cargo: `[patch]`/`[replace]` changing what a name resolves to; `[workspace.dependencies]` in a crate that is also its own workspace root; `target.'cfg(…)'.build-dependencies` naming a proc-macro crate (do a doctest's link line ever see it? compile it); `optional = true` with the feature enabled for this crate but not for a dependent; `[lib] path` with backslashes, an absolute path, or `..` that resolves inside.
 - **Feature unification.** `cargo test --workspace` builds a dependency with the union of the features every normal edge asks for; `cargo test -p karpal-optics` with fewer. Can a doctest of this crate, under the former, `use` something it cannot under the latter? If a crate becomes nameable that the walk does not list, that is P1.
 - **Compile the proc-macro forms** on this toolchain: the six key spellings, `crate-type = ["proc-macro"]`, `crate_type`, `proc-macro = true` beside `crate-type = ["lib"]`. For each, is it a proc-macro crate to cargo, and does `declares_proc_macro` say so?
 - Build real packages: a `metadata` key called `workspace`; a description that ends in a quote character; anything else cargo writes that a hand reader would call inheritance.
 - The reviewed inputs replayed on this code: `["dependencies"]` reads "2 workspace crates (karpal-core, karpal-profunctor), 45 source files"; the four-quote package is 286 / 0.

**A.4 (R7-6, R7-7; §16.12) One entry point; four things a dependency's source may not carry; a source is where the manifest says.** `check_dependency_sources`, `source_offences`, `can_assemble_a_name`, `includes_another_file`, `has_a_path_attribute`, `source_root`, `read_closure_sources`.
 - **What a dependency's source is — attack it as a proof.** The claim: nothing in a dependency reaches a doctest of this crate without (i) naming it in the files under the library's directory, (ii) `${`/`$$` there, (iii) `include!` there, (iv) a `#[path` there. Find text that reaches a doctest by none of the four: a `macro_rules!` in a dependency that invokes a macro of *another* crate which `include!`s (is that other crate in the closure? under what visibility?); `#[doc = include_str!(…)]`; `cfg_attr`; a symlinked source file; `mod` resolution from a file outside the library's directory that the manifest does not name; a `build.rs` (can a build script of a dependency change what a doctest of *this* crate can name?); a proc-macro crate reached through one of the **assumed** registry packages.
 - **The mirrors.** The rule refuses `include` + trivia + `!`, and `#[` + trivia + `path` as a word. What ordinary dependency code is refused? (Prose saying "include" is not; `include_str!` is not; `#[pathological]` is not; `let path = …` is not.) Is `mod tests;` in a dependency read where it lives — and is that right?
 - **The assumption, now three packages.** `proptest`, `pulldown-cmark`, `toml` are assumed not to mention this crate and to export no macro that could emit a name. Read what they export: does any export a `macro_rules!` or a proc-macro? If one does, the assumption is doing real work — say so. Could a fence use `toml::…` or `proptest::…` to reach an optic without naming this crate?
 - **The entry point.** Disable each arm of `source_offences` in production, one at a time, on the real checkout: which test fails? (The orchestrator's run: the fixture, every time — `/tmp/r7-fix/verify_h.log`; the packages and the other replays are `/tmp/r7-fix/verify_32218de.log`.)
 - Replay §16.12's reproduction on this code: `include!("../secret.rs")` carrying a macro that names the crate — refused, by file and by name.

**A.5 (R7-8, R7-9) Prose.** §15.5's void-run count is now "not on record". Is that the honest statement, or a dodge? Is anything else in §15–§16 a number without a command?

**A.6 (§16.11, §16.12) The orchestrator's own findings.** Each says it was reproduced before it was fixed. Are the reproductions on record enough to redo them? Is either fix narrower than its finding?

**A.7 CI, with two toolchains.** Query the **full** SHAs of `a7e2ac14`, `1ae63a1`, `32218de` and the docs commit: expect 3 runs each, `success` everywhere. Read the `rustc` lines. The orchestrator ran CI's nightly locally before each push.

**A.8 Mutants of record.** M17–M51 (§14–§15), M52–M57, and the sets B, C, E, S of §16.7 — **67 this round**. Each killed by a named test on this code, or **equivalent** with an argument (M47 is the one on record). The drivers are `mutants_r6.py`, `mutants_r7c.py`, `mutants_r7fix.py` under `/tmp/optics-r4-fix/`; a mutant that did not apply or did not compile is not a kill.

---

## Part B — every sentence written in round 7, as a mathematician and as a reader

Mutants record §16 (16.1–16.12), migration row 4, the guard's module and item doc comments, and the copy's header. A sentence that states a fact about cargo, rustdoc, TOML, the filesystem or this repository is a claim: check it. A sentence that argues is a proof: find its gap or say it holds. "None's source mentions this crate" is gone — what replaced it, and is the replacement true?

## Part C — laws, examples, lattice: confirm nothing regressed

Unchanged from round 7, and now checkable in one line: `git diff c97ee6a 32218de -- karpal-optics/src` is empty; the law matrix, the witnesses, the `From` edges and the lattice are as round 7 reviewed them. Confirm the 38 doctests and the 196 library tests still say what §8–§10 of the record say they say.

## Part D — mutants

Re-run any subset you doubt. Then: which sentence in §16 has **no** mutant behind it? Name three, and write the mutant that would test each.

## Part E — documents, whole

`docs/MIGRATION-0.10-karpal-optics.md` row 4; the mutants record §16; this file. Stale claims, numbers without commands, history that does not match the commits.

## Part F — downstream and CI

`karpal-std` (row 1 of the migration table), Orlando, `karpal-discovery`'s concept data, `karpal-profunctor/README.md` — unchanged since round 7. CI on the four SHAs of A.7.

---

## What the orchestrator believes but has not verified

 - (a) The seven refused sequences — five in the books, `include!` and the path attribute in dependency sources — are **necessary** for every route by which a runnable fence reaches this crate without naming it, for this dependency set, given (f) and the assumption.
 - (b) The matcher over-refuses only on raw text and says so; it under-refuses nowhere among identifier spellings or module forms.
 - (c) A package reads nothing beside itself — after the two facts, no path outside the crate directory is read or `stat`ed.
 - (d) Inheritance is read exactly where cargo reads it, and a manifest that is not TOML is never a package's.
 - (e) The dependency walk reads every form the workspace manifests use, refuses the rest; a proc-macro crate is recognised by key and by `crate-type`.
 - (f) **A dependency's source is the `.rs` files under its library's directory, and nothing reaches a doctest of this crate from a dependency without one of the four sequences in those files.**
 - (g) CI is green on `a7e2ac14`, `1ae63a1`, `32218de` and the docs commit; both toolchains were run before each push.
 - (h) Every number in §16 and in the round-7 triage comment is right, and each has its command.
 - (i) Refusing the umbrella form remains better than a `karpal-std` dev-dependency (unchanged since round 5).
 - (j) The **74** `karpal_std` book fences are still compiled by no test in the repository (forwarded).
 - (k) `proptest`, `pulldown-cmark` and `toml` export no macro that could emit this crate's name.
 - (l) Mutant M47 is **equivalent**, by the argument in §15.11 — now moot in form: the functions it compared are deleted, and the parser decides.

Attack (a)–(l) first; (f) and (k) before the rest.

---

## Convergence and conduct

 - **Convergence is zero P1 and zero P2.** P3s do not block; fix them anyway. Severities: **P1** a false mathematical, categorical, or public claim, or a guard/claim mismatch; **P2** invalid evidence for a true claim, or a test that does not test what it says; **P3** stale or unclear prose.
 - Reproduce every finding before filing it; give the reproduction (command, input, observed vs expected). For anything about what compiles: **compile it**.
 - **A green result is evidence only if it would have been red.** For every gate you re-measure, say what it would print with the checked thing removed.
 - Evidence under `/tmp/optics-r8-evidence/`: report as `report.md` — verdict first line in the form `**HEAD <sha> — X P1 / Y P2 / Z P3 — CONVERGED | NOT CONVERGED.**`, findings table (id, severity, title, location, reproduction, requested fix), exact reproductions, Parts A–F, mutant table, re-measured numbers against this contract, and an **ambiguity footer**: every place this contract was unclear, with what you did.
 - Post findings inline on PR #189 as well as in the report.
 - Do not modify the original checkout; remove temporary source and package trees after capturing evidence. If a provider error interrupts you, leave your scratch under `/tmp/optics-r8-evidence/` so you can be resumed. Rounds 6 and 7 were each interrupted once by a provider-side classifier on security-flavoured wording: describe probes plainly, as tests of a test suite's own claims.
