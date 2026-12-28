# U41 A6.2b2 — The keyed damage seam: implementation plan

**Draft r1 — not commissioned until A6.2b is accepted.** This is B2 of the split recommended in `~/.local/state/karpal-audit/trees/u41-a62b-contract/evidence/REVIEW.md`. It inherits B1's **accepted** surface. Review this draft separately against those bytes before dispatch; do not implement it with B1.

**Goal:** Controls can damage a sacrificial Ordinary file through its live grant and observe the real effect. A foreign, protected or stale grant cannot authorize damage to a peer. This is not a writer for the harness.

**Architecture:** Keep B1's key in the controls. Add one keyed operation, four fixed actions and one nontruncating writable open. Recheck the original claim, binding and action-specific preconditions after the intervention. Preserve the immutable registration and the real stream result, including output delivered despite failure.

**Tech stack:** Rust 2024, `nightly-2026-12-11`, Linux with procfs, standard library only. Use the executing-plans skill after contract review and authorization.

## Unit / Depends on / Followed by

Drafting base `verify-u41` at `6ad799c` (accepted 2a, corrected projection labels), **not** the implementation base. Read `audit-0.10-karpal-verify-u41-a6.md` r3, architecture 1–2 and 5–7 and accepted status entries; `audit-0.10-karpal-verify-u41-a6.2.md` r3, steps 1–7; `audit-0.10-karpal-verify-u41-a6.2b.md` r2 (B1), especially step 3, both observed forms, audits, controls and evidence; and the split review above. Numbers 7–8 and 14–17 continue the original control and witness ledger, not new counts of old tests.

|Unit|Depends on|Independent proof|
|---|---|---|
|A6.2b (B1)|accepted 1 and 2a|directory and file creation, checked publication and binding, keyed observers|
|A6.2b2 (B2)|accepted B1 and separate commission|real but bounded damage, stale-use refusal and no damage route outside controls|
|A6.2c|2a, 2b, 2b2 and executable policy|system and configuration grants, authenticated build and handoff|
|A6.3|2a–c including 2b2|bounded launch and reaping, not damage authority|
|Separate later commission|operation-specific authority review|ordinary replacement or Evidence append, neither authorized by B2|

## Authority and platform decision

### Trust boundary

Retain the operator's 2026-12-27 decision and B1's limits: one trusted setup and serialized owner per private `claim_unique` root under an absolute canonical `TMPDIR`; trusted kernel, procfs, local filesystem identity and mount namespace. No children, competing writer, hostile same-UID process, uncontrolled rename, mount change or pre-pin unlink/recycling. Independent claims may run concurrently. A pin binds an object, not a permanent name. Recheck the original claim including marker and token, and every relevant live name; no refreshed identity, reacquisition or retry. Intervene only at the named windows, never in the uninterrupted final check/syscall gap. No promise against a move away and back, unobservable reuse or a concurrent edit. B1's byte promise concerns successful readback only: same-inode content interventions from the first readback byte through return, **including non-concurrent callbacks**, remain excluded. B2 starts after installation or trusted registration; no new content guarantee.

### Which operations

1. Use **only** the original Ordinary grant's retained parent, raw single leaf and pinned file. No path, caller data, options, role selector, replacement grant, writable alias or primitive passed through a callback. No new control constructor. Never change a Program or Evidence file via the seam. Independent adversarial setup and restoration are not fixture capabilities.
2. `Bytes` opens without creation, truncation or append. The sole payload is `b"abd"` at offset zero, through A6.1, on an existing three-byte file. This is a length condition, **not** an `abc` content precondition. No extra payload read, `set_len`, writable clone, `fsync`, checked-close, durability or rollback promise.
3. `Mode` changes permissions by descriptor only. `Move` uses one same-parent `Dir::rename` to `.u41-moved`. Linux rename can replace a destination; vacancy last and uninterrupted serialized ownership are essential. No atomic no-replace guarantee. No search or fallback. `Unlink` is `Dir::remove_file`, **1 → 0** links observed through an independent held descriptor. There is no link constructor in the authority. Exercise **1 → 2 → 1** separately with `Restore::alias` in controls; `Linked` is not `Missing`.

### Claim, cleanup and staging

Keep B1's `OwnedFixtureDir`, original marker, guard, unsupported-platform policy and both independent cleanup checks. No ambient root, cwd, path-based production operation, staging, cleanup by guessed name or restoration API. This is damage in place or by one name operation, **not** a second installation. The control owner restores reversible changes independently before dropping the guard, including on assertion unwind. Hold the unlinked original until all comparisons finish; do not recreate a lookalike. A failed check is never permission to clean a peer.

## Files — A6.2b2 only

Relative to the worktree root, **modify only**:

1. `karpal-verify/tests/common/u41_files.rs`: add the enum, keyed method and private helper below. Use B1's existing key import, `Writer`, claim, binding and vacancy operations. If B1's vacancy predicate is inline, factor only that predicate privately for identical reuse and preserve its audit coverage. No other changes to 2a or B1 operations, public surface, diagnostics, grant, entry, adapters, `Pin::acquire`, `Binding::transfer`, ordinary wrappers or observer semantics.
2. `karpal-verify/tests/common/u41_files_controls.rs`: extend the existing labelled inventories and bounded pins; keep `ControlKey(())`'s field private to the control module and descendants. No other holder or constructor, `Default`, factory, constant or re-export.
3. `karpal-verify/tests/common/u41_create_controls.rs`: append controls 7–8 and private helpers; retain controls 1–6 and their assertions. No independent test for a source check.

No other source or plan changes. Preserve the headers. Keep `tests/common/fixture.rs` untouched (line-sensitive `fixture_discipline`), `tests/common/u41_effects.rs` byte-identical (`ab04eef048260f0090e51eaa0d00be98d2c6ef9a8841613ba09a3e8b98f32f0c`) and `tests/u41_effects.rs` unchanged. No new binary, feature or gate. Preserve `deny(unused_must_use)`, the std gate, three separate one-line Linux feature attributes (`dirfd`, `open_options_nofollow`, `file_nonblocking`) and all three Linux inclusions.

## Contracts — A6.2b2

Verbatim additions in `u41_files.rs`; supply the method body. No other exposed item. Do not duplicate B1's import, key, `Phase` or wrappers.

```rust
#[cfg(test)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Damage { Bytes, Mode, Unlink, Move }

impl Vault {
    #[cfg(test)]
    pub(super) fn disturb(&mut self, key: ControlKey, grant: &Grant, damage: Damage,
        writer: &mut Writer<'_>, before_change: impl FnOnce()) -> Result<(), Reject>;
}
```

Consume the by-value proof (`let _ = key;`, not a `Result`). Only the control tree supplies `ControlKey(())` afresh. `cfg(test)` alone is not the boundary. Run through `Vault::attempt` exactly once, with the only `Damage` dispatch inside `disturb`. The callback takes nothing, returns unit and has no fixture access supplied by the method. No global hook. Use the caller's writer for Bytes only; no dummy events. Marker, namespace and metadata operations are not injected streams.

### Control-only mutation algorithm

1. **Authority and preparation.** `entry`/`Foreign` first, then non-Ordinary → `Role` (including Evidence and Program), then `claim.check()` and the whole `binding.check` in 2a order. Retain the ordinary 2a binding policy, not a new B1 provisioned-directory mode test. Stop at the first rejection. For Bytes require the retained regular leaf's descriptor length exactly three or `Content` **before** opening for write. For Move require destination vacancy under the original pinned parent using B1 step 3's vacancy predicate only (no creation phases, stage or ancestor provisioning). The exact prior binding at `.u41-moved`, including after grant drop, means missing → `Missing`, different type/identity → `Replaced`, same → `Duplicate`, including a source itself so named. Otherwise only `NotFound` is vacant, any entry including a dangling symlink → `Occupied`; other OS errors → `Io(kind)`. No other live names consulted.
2. **Bytes acquisition only.** Call `damage_file` below once relative to the retained parent. Use 2a acquisition order with the **original read pin's identity**: save the open result, reinspect the live name even on open error, observed disagreement → `Replaced` before an open error, stable open error → `Io(kind)`, inspect the returned descriptor for regular type, one link and equality with that identity (`Replaced` on disagreement), propagate deferred reinspection I/O as in `Pin::acquire`, require low 12 mode bits `0600` or `Mode`. Hold this writable file as a checked pin without changing bytes. No other variant opens a damage file.
3. **Last checks.** Call `before_change` exactly once after successful preparation, zero times otherwise. Immediately repeat claim and the entire original binding check (including live names and the original read pin). For Bytes recheck the writable pin against the name and original identity with type and one link, require `0600` then **repeat length == 3 on that descriptor, else `Content`**. For Move repeat the same destination vacancy check **last**. No intervening callback or unrelated work before the action. No mutation or writer event on refusal. Release the writable file on every exit; no alias after return.
4. **One action.** Bytes invokes `writer.write(&mut <the checked writable File>, b"abd")` exactly once at offset zero. Drop that file, return `Stream(failure)` unchanged on failure; otherwise recheck claim and original binding. `WriteError` leaves the existing three bytes, `AfterOutput` leaves `abd` **despite failure**. No rollback, hidden content comparison or grant refresh. Mode sets `0400` through the **retained read descriptor**. Unlink removes exactly the original name via `parent.remove_file(name)`. Move renames exactly that name to `.u41-moved` within that parent. These three propagate syscall errors, return `Ok(())` on syscall success with **no** stream event and deliberately invalidate the next use (`Mode`, `Missing`, `Missing` respectively); no post-action binding check for them.
5. **Precedence and latches.** Other OS errors → `Io(error.kind())`. Never retry, re-register, alter the immutable entry or rewrite a successful event. Preserve `Vault::outcome()`'s first rejection across all operations, even a subsequent successful use; the lane retains its own first stream failure only. Handle every `Result`; panic is not a refusal.

### Open inventory — mandatory update in `structural_open_protocol`

One new call and no new open-like declaration. Exact private helper (allow rustfmt whitespace); validation belongs to mutation step 2, not this helper.

```rust
#[cfg(test)]
fn damage_file(parent: &Dir, name: &OsStr) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).nofollow(true).nonblocking(true);
    parent.open_file_with(name, &options)
}
```

From accepted B1, `parent.open_file_with(` **2 → 3**, `OpenOptions::new()` **2 → 3**, open-like occurrences **14 → 15** (five declarations, ten calls). Preserve `Dir::open("/")` ×1, `parent.open_dir_with(` ×1, `T::open_at(` ×1, `Pin::<Dir>::open(` ×2, `Pin::<File>::open(` ×1, `Claim::open(` ×1, `fnopen_at(` ×3 and `fnopen(` ×2. Count every identifier beginning `open` before `(` independently across the whole module. No changes to existing adapters, constructors, helper bodies or call routes. No alias or fallback. Changed inventory is a review event, never a relaxed upper bound.

## Guarantees without a behavioural probe

Retain B1's labelled, comment-stripped, bounded audits in `u41_files_controls.rs`, including the independent whole-module inventory. Observe successful descriptor flags and actual mutation **behaviourally** before relying on these residual checks. Do not count a source failure as a behavioural kill. Every audit diagnostic starts `structural:`. Review alternate spellings, aliases, helpers, macros, `File::create*`, `write*` including positional/vectored, `copy`, `set_len`, paths and option construction, not only dotted calls. Text checks are not a proof about arbitrary Rust.

|Unobservable remainder and why|Required structural pin (construction, use, absence)|
|---|---|
|A directory count on an unexercised route cannot be excluded by a passing link transition.|B2 **depends on B1's tokenizer**. Keep `structural_leaf_links_only` at exactly one `nlink` identifier each in comment-stripped whole `u41_files.rs` and the comment-stripped `matches_open_claim` predicate of `fixture.rs`, never a substring or raised limit for `Unlink`. Retain exactly one `metadata.is_file() && metadata.nlink() != 1` and `marker.is_file() && marker.nlink() == 1` respectively. Reuse file inspection. If scanning controls, protect literal `b"/data//sub/x"` before stripping; do not lose that spelling case.|
|Control 7 observes live flags and absence of truncation at the callback, not failed hidden opens, exact construction, forwarding or absence of a fallback.|`structural_open_protocol`: pin the complete `damage_file` body and sole call in the keyed Bytes path, retained parent and original leaf, unchanged options and no forgotten open result, overrides, retries or alternate route. Keep all negative-setting checks.|
|Controls cannot substitute only a returned descriptor while both name observations agree, reliably arrange equal inode numbers on different devices or show where agreeing identities came from.|Keep exact `(dev, ino)` and B1 acquisition/transfer provenance. Pin old grant ID → live reinspection and returned descriptor comparison → same checked writable pin → repeated check and write. Inspect all uses in bounded blocks for shadowing, reassignment, substitution or re-derivation. The second length check also has a **behavioural** witness.|
|A successful effect cannot exclude extra writes or other routes elsewhere. B1's optional `syscw:` probe samples only an empty installation interval; it proves neither universal absence nor durability.|Extend `structural_effect_routes` in control 2: exact Bytes forwarding block, checked receiver, `b"abd"`, propagation, descriptor release and last checks; pin all action operands, including repeated vacancy immediately adjacent to Move. Totals in `u41_files.rs`: **two** writer calls, one `create_dir`, **two** same-parent `rename` (publish/move), **two** `remove_file` (verified stage/unlink), **four** descriptor `set_permissions` (directory, stage setup, seal, damage). Keep B1's sole directory `try_clone`, `OwnedFd` → `File` conversion and one added stage `Binding::transfer` relative to 2a. No new payload read, other sink, raw write, truncate, copy, append, link, path operation, writable duplication, injector or retry.|
|Constructor visibility alone cannot exclude an alternative unkeyed operation.|`structural_effect_routes`: retain the private field, module placement, key use inventory and complete ordinary wrappers. Pin `cfg(test)` and by-value key on all **three** control methods, the gated enum, all `Damage` uses and sole dispatch inside `disturb`, and the writable helper's placement. No extra surface, constructor outside controls, re-export, raw handle escape or other caller.|

Replay the audits separately in isolated copies: discard an extra failed open; override a damage option immediately before forwarding; replace the damage descriptor identity operand with the retained identity on both sides; add a second sample by an unused directory `nlink()` comparison in `u41_files.rs` (`structural: nlink sites`, **2 versus 1**, regular condition intact); insert a redundant direct zero-byte write in Bytes; expose the key field as `pub(crate)`. One compilable change per replay, corresponding labelled failure then green restored twin. Do not combine an option audit with the live-flags witness. Isolate the audit if earlier behaviour masks it. A compile/lint failure is not structural evidence. The last-gap race, pre-pin reuse, durability and hostile concurrency are non-guarantees, not properties proved here.

## Tests — A6.2b2

Controls first. Preserve eleven kernel, eleven old Linux and six B1 Linux tests. Add **two** `#[test]` functions in `file_controls::creation` only. No private-field observations, source-based behavioural oracles, sleeps, schedule-dependent kills, observed data as expectations or production hashing for expected values.

### Existing controls

Keep every B1 extension, the 32-iteration workers and barrier, link transition prerequisites, role, spelling, stream and cleanup assertions and all six creation controls. Extend the structural audits in place, after their behavioural cases. Retain the twenty focused parallel runs as corroboration, not deterministic race evidence. Do not add a std-host, projected or separate audit test.

### New Linux controls

Use B1's child module and independent `Paths`, `claim`, `Restore`, `Cleanup`, empty-claim, `id`, `mode`, `ABC`, `DIGEST`, `FAULT`, `site`, `event`, `check`, `single` and descriptor helpers. Save original root, marker and token before attach. Use fresh empty A and B as needed. Unless specified use a B1-created `data/sub/x` with literal `b"abc"`, Ordinary `0600`, one link; peers `b"xyz"` unless identical substitution requested, other namespaces and modes as in B1. Check B1 provisioning, creation reports, grant and healthy use separately. No setup writer left open. Use only contract methods and keyed calls, passing a new key each time.

For every operation check exact result, callback count, initial and per-call `outcome()` against the independent first error, and whole reports after releasing borrows. For every name check no-follow type, identity, exact bytes, length, low 12 bits and links as applicable, exact `NotFound` for absence. Keep originals alive; compare displaced originals and peers **before undo**. Check both cleanup paths after release. Healthy twins omit only the intervention; use a **fresh, never-enrolled destination** in a new setup where a prior binding would persist. Never use unlink to manufacture vacancy of a binding.

Use a fresh C-scope operation writer, invocation 1. `–` means exact empty sites/events and `Ok(())`; `W` one write site, successful event without delivery, successful lane; `W!` one site, selected fault delivered and `Err(FAULT)` event and lane. Use `single` or independently constructed `site(C,1,kind)`/`event` and `check`. Fault plans come only from matched healthy emitted sites; repeat the same operation and inputs without a plan. Later uses have separate 2a C readers: positive use means two exact rewound reads or verifications of the literal digest, one successful event per fresh lane. `Content` after a successful read has a successful stream; pre-read refusals have empty reports. No plan or delivery alone is a verdict.

7. `damage_is_real_and_control_only`. Fresh Ordinary `abc` grant per variant. For Bytes inspect original `abc` before change and the descriptor pair below. On success one callback, same inode `abd`, only read pin, `W`. Read expecting `abc` → `Content`, expecting `abd` → actual `abd`, first rejection retained. Include a two-byte original `ab` → `Content` before callback, `–`, unchanged. First WriteError → `Stream(FAULT)`, `W!`, unchanged `abc`; First AfterOutput → same error, `W!`, same inode **`abd`**. Both invoke the callback once, close the writable file and latch failure. Mode → same `0400` inode then `Mode`; Move → same inode at `.u41-moved`, original absent then `Missing`; Unlink → name absent, independent live read descriptor reports original identity, **zero** links and exact original `abc`, then `Missing`. Those three have one callback, `–`, successful mutation then rejected use with no read event. Restore mode and move, use successfully with earlier latch. Separately add a second link with `Restore::alias` to **each created role**: counts 1,2,1, `Linked` before read or verification, restoration and healthy use. No public path to damage.

   **Descriptor witness.** For Bytes use a unique target without setup handles, end observer reads before counting, enumerate `/proc/self/fd` by identity and parse matching `/proc/self/fdinfo/<n>` `flags:` as octal as in B1 control 2. Tolerate only disappearing unrelated entries, check every result, never read payload through procfs. Compare the **sorted pair of full flag values** in `before_change` to independent live opens of a different scratch file (`read+nofollow+nonblocking` and `write+nofollow+nonblocking` without truncation). Require distinct reference flags, exactly those two matching descriptors, not just access classes. After return including both faults, require exactly the original read flags alone. No hard-coded flag numbers. As an independent behavioural replay remove only damage `nofollow(true)`; require a differing writable flag value with unchanged read flags and original `abc` in the callback, then a passing restored twin. Keep separate from the source kill and the numbered rows below.

8. `stale_damage_never_changes_a_peer`. For **each of four variants**, on A use B's Ordinary grant → `Foreign`, A's Evidence and Program grants → `Role`, each with A's marker intact and again damaged, zero callbacks. Then on fresh Ordinary `abc` run each intervention both before the call (zero callbacks) and in `before_change` (one): marker damage → `Claim`; same-role sibling and each other role from A and B substituted by rename → `Replaced`, by symlink → `Symlink`; replaced parent retaining original leaf → `Replaced`; added hard link → `Linked`; moved-away name → `Missing`; mode-only `0400` → `Mode`. `–` in every case; check originals **and** peers unchanged by the method including identity, lengths, links, mode and both names. Verify closure of the Bytes writer even on refusal. Restore, confirm original usable with refusal still latched. Healthy twin per variant as in 7. This tests the last check, not indivisibility with the syscall.

   **Move destinations.** Separately occupy never-bound `.u41-moved` with a peer or dangling symlink before and in the callback → `Occupied`, zero and one callbacks respectively, no overwrite. Source already named `.u41-moved` → `Duplicate`. Separately bind `.u41-moved` in the source parent, drop that grant, move the bound destination aside → `Missing`, put a different regular file there → `Replaced`, restore original → `Duplicate`. All prior-binding cases reject **before** callback. All have `–`; check both names and held identities before undo, healthy source and unchanged first rejection. After a prior binding use a fresh, never-enrolled destination twin for successful Move, not that same vault.

   **Second length check.** Fresh Ordinary `abc`, healthy setup and no operation fault. At `before_change` after the nontruncating writable open, change only content/length to `abcd` on the **same inode** through a separate checked no-plan control writer. Verify identity before the independent nontruncating write at zero, exact separate successful report (use C with field four changed to `b"x\0\n"` and independent `check`), close that setup file before returning from the callback. Confirm length four, `0600`, same identity, regular type, one link and unchanged names. Require one callback, `Err(Content)`, vault `Err(Content)`, **zero operation sites and events**, successful unused operation lane, actual `abcd`, only the original read pin after return. Check all of this before undo. No setup event is an operation event. Restore independently on the same verified inode with a deliberate test-only length reset to three and checked original bytes, close the restoration writer, prove exact `abc`, original identity/mode/links, healthy use with `Content` still latched. Fresh no-edit twin → `Ok(())`, `W`, `abd`, clean latch. Neither an initially short file nor a structural pin covers this case.

Use `Restore` or a small checked unwind-safe counterpart for independent interventions and undo, not a second fixture API. For new adversarial payload writes and restoration use a separate checked no-plan `Writer` at zero with full successful report, verify the original before the write, keep the pin and close setup files. Length reset is **only** for independent undo, never in `u41_files.rs`. Preserve existing 2a marker, peer and alias helpers. A panic is not a controlled refusal.

## Constraints and evidence

No new dependency, unsafe, FFI, numeric OS flags, lint allowance, environment mutation in Rust, process launch, shell generation, external provider, global hook, production/library change, manifest/lock edit, migration, renderer, scanner outside the specified source audits, workflow or other file change. Standard library and existing digest only. No git writes. All scratch, copies, diffs, scripts, evidence and logs under this worktree's `target/gates/`, build artifacts under `target/`; **nothing under `/tmp`**. Pinned Cargo and compiler only; do not invoke `rustup`. Cargo formatting only.

**Controls first, RED before GREEN.** Save the accepted B1 baseline and test-first checkpoint. Missing symbols are compilation evidence only. Record behavioural RED with compilable provisional bodies lacking one guarantee at a time, retain passing twins. Replay each row and the separate live-flags probe on finished bytes, **one compilable mutant at a time** in isolated copies excluding `.git` and every `target`, never on the working implementation. No change to expectations, kernel, guards or selectors. Run the full unit binary and record its complete failing set; separately classify collateral behavioural, structural and setup failures. These are allowed in the full run and **are not the witness**. Then run the named control alone with `-- <full_name> --exact --test-threads=1`. Require exactly one executed failed test **only in the focused run**, and the specified actual versus expected observation, not a different panic, compile failure, timeout, filtered run, source check or Cargo trailer. Arrange the causal case first or isolate it in a recorded focused copy if another assertion masks it; keep the full run intact. Restore, close files, reread and compare hashes, require green full and focused twins on the same setup. Save commands, patches, hashes, producer statuses, parsed harness summaries, focused diagnostics and restored results per replay. Report every survivor or infeasible witness as a contract defect, never weaken a check.

|Witness / control|Single change per replay|Ordered behavioural witness (mutant → required)|
|---|---|---|
|14 / 7|Truncate in the damage open|callback sees empty → `abc` before change|
|15 / 7|Omit the real unlink but return success|held leaf links 1 → 0|
|16 / 8|Skip just the second Move destination check|replacement → `Occupied` with late competitor intact|
|17 / 8|Omit the callback-to-action binding check for Mode|`Ok(())` → `Replaced` after identical sibling substitution, displaced original `0400` → unchanged `0600`|
|18 / 8|Bypass **only** the repeated Bytes length comparison; keep the initial check, writable pin, identity, link and mode checks|`Ok(())`, one operation write, `abdd`, clean latch → `Err(Content)`, zero operation events, `abcd`, `Err(Content)` latch|

For 16 guard an expendable independently pinned peer in both setups, record held links and live identity before undo. For any destructive overwrite or cleanup replay restore surviving entries by checked identity, account explicitly for an already lost peer and restore displaced originals independently. Never rely on a reverse rename that assumes the mutant preserved a name or let a second panic on unwind mask `NotFound`. For 18 save the separate successful setup report, operation report, bytes and latch **before** asserting the result; use independent length-reset undo on both versions. A changed setup, hidden structural failure or stochastic result is not a kill.

## Completion gates

From workspace root, one producer per gate, fresh log and own exit status even on RED. Apply the 600-second cap to every producer including replays. Use Bash and GNU `timeout`: completed producers retain their own status; a timeout or signal fails the gate, never a witness. Require exit **0** on every final gate and the stated complete counts. Verify the installed audit prover guards first, allow availability probes only, report zero real provider attempts. Persist the setup or repeat per call:

```sh
export RUSTUP_TOOLCHAIN=nightly-2026-12-11 CARGO_NET_OFFLINE=true
export G="$PWD/target/gates/a62b2" GUARDS="$HOME/.local/state/karpal-audit/guards"
mkdir -p "$G/tmp" || exit 1
for x in lean lake z3 cvc5 kani cargo-kani; do test -x "$GUARDS/$x" || exit 2; done
export PATH="$GUARDS:$HOME/.rustup/toolchains/$RUSTUP_TOOLCHAIN-x86_64-unknown-linux-gnu/bin:$PATH"
export TMPDIR="$G/tmp" BLOCKED="$G/blocked" CARGO_TARGET_DIR="$PWD/target"
touch "$BLOCKED" || exit 1
run() {
    local label=$1 rc=0; shift
    timeout --signal=KILL 600s "$@" >"$G/$label.log" 2>&1 || rc=$?
    printf '%s\n' "$rc" >"$G/$label.exit" || return 1
    tail -5 "$G/$label.log"; echo "exit=$rc"; return "$rc"
}
```

In isolated copies reset `CARGO_TARGET_DIR` to a separate build directory under `target/gates/` and use distinct labels. Use a fresh directory for each series, never overwrite evidence. Check every `BLOCKED` line against the guard script's probe rule (` (--version|-version)$`); any other invocation fails the series. Run and report individually:

```sh
run unit cargo test --offline --locked -p karpal-verify --test u41_effects
run unit-all cargo test --offline --locked -p karpal-verify --all-features --test u41_effects
run discipline cargo test --offline --locked -p karpal-verify --test fixture_discipline
run default cargo test --offline --locked -p karpal-verify
run amari cargo test --offline --locked -p karpal-verify --features amari
run all cargo test --offline --locked -p karpal-verify --all-features
run alloc cargo test --offline --locked -p karpal-verify --no-default-features --features alloc --lib
run doctests cargo test --offline --locked -p karpal-verify --doc
run workspace cargo test --offline --locked --workspace
run clippy-all cargo clippy --offline --locked -p karpal-verify --all-targets --all-features -- -D warnings
run clippy-bare-lib cargo clippy --offline --locked -p karpal-verify --lib --no-default-features -- -D warnings
run clippy-bare cargo clippy --offline --locked -p karpal-verify --no-default-features --all-targets -- -D warnings
run clippy-alloc cargo clippy --offline --locked -p karpal-verify --no-default-features --features alloc --all-targets -- -D warnings
run fmt cargo fmt --all --check
```

Also run `run parallel-N cargo test --offline --locked -p karpal-verify --test u41_effects -- file_controls::owns_three_roles_and_rewinds --exact --test-threads=1` with N = 1 through 20 (one executed pass each). A failed gate blocks completion; do not edit outside scope. The orchestrator repeats full native and guarded projection sets. Verify the feature attributes and three Linux inclusions still project out. For each projection require default, all-feature and bare all-target Clippy with `-D warnings`, default and all-feature tests, no provider runs. These are projections, not native cross-platform execution.

|Lane|Accepted B1 required baseline passed/failed/ignored|B2 required passed/failed/ignored|
|---|---|---|
|Linux std unit, default and all|28/0/0|30/0/0 = 11 kernel + 11 old Linux + 6 B1 + 2 B2|
|Other projected std unit, both profiles|11/0/0|11/0/0|
|`fixture_discipline`|64/0/0|64/0/0|
|Linux default|664/0/1|666/0/1|
|Linux `amari`, all features each|673/0/1|675/0/1|
|alloc lib; default doctests|53/0/0; 12/0/0|53/0/0; 12/0/0|
|workspace|2447/0/13|2449/0/13|
|non-Linux Unix (`nonlinux`), default; all|645/0/1; 654/0/1|645/0/1; 654/0/1|
|non-Unix (`nonunix`), default; all|377/0/1; 384/0/1|377/0/1; 384/0/1|

## Out of scope

No general writer, arbitrary bytes or path for an existing grant, replacement or append, mutable registration, damage to protected roles, journal, runner authority, system grant, launch, process, signal, FIFO, busy writer, compiler discovery, child role, new wire effect, metadata fault, migration, acceptance sweep or U41 closure. No change to 2a's binding policy or B1's installation, staging, link limits or observer access. No fixing A6.1's foreign-key copy, A5 line numbers, old cleanup or review tools.

## Premise checks

The historical r1 author probes at `60ecf75` are described under B1's Premise checks (`target/gates/a62b-author/`); the primitive probe, not a fixture implementation, observed nontruncating rewrite, occupied-destination replacement, pinned move and zero links after unlink. `6ad799c` changes only the A6 status document from that base. At draft time `karpal-verify/tests/common/u41_files.rs:111,137–192,322–359,398–415,504–563` supplies the file predicate, acquisition precedence, ordinary binding policy, first rejection, entry and use. `common/u41_effects.rs:283–367` supplies delivery, `write_all` and flush; `tests/u41_effects.rs:3–99` supplies the paired gates and independent report helpers. `common/u41_files_controls.rs:118–218,332–354,451,979–1056` shows the unconditional reverse-rename hazard, existing alias helper, old substring count, literal double slash and open inventory. The **B1 tokenizer and creation surface are prerequisites**, not claims about those 2a bytes.

I checked the split review and retained model logs under `~/.local/state/karpal-audit/trees/u41-a62b-contract/evidence/`: `observed.dJ8Ms1/nlink.log` reports 2 versus 1 on `Unlink` alone, `flags{,_bad}.log` distinguishes a missing no-follow setting, `precise.QKWo8I/{control,bypass}.log` shows exactly the results in witness 18, and `m.NGDSxj/` has 17 focused failures with passing restored twins on the **reduced** model. `target/gates/a62b-author-r2/{premises,sums}.log` records the evidence checks and ten saved zero-exit totals from `target/gates/u41-a62a4/` and `u41-a62a4-proj/`. The columns above are **targets**: accepted 2a plus six B1 tests, then plus two B2 tests only in native std runs including this binary. No B1 or B2 implementation run is claimed.

## Open questions for the orchestrator

1. **Before commissioning B2:** require accepted B1 revision, source hashes, key placement, vacancy semantics, 14-site inventory and baseline counts. Recheck this draft against that tree in its own review. Stop on drift; do not adapt the limits to pass a different surface.
2. **Before 2c:** confirm system-program/compiler list, authentication, helper build and immutable launch policy. Before any replacement or append caller commission its separate authority, failure and retry semantics. No inherited permission from `disturb`.
3. **Later:** retain A6's runner-report, role delivery, journal, raw-case, late-observation, CI shell and snapshot decisions. None changes this sacrificial boundary.
