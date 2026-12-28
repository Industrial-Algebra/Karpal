# U41 A6.2b2 — The keyed damage seam: implementation plan

## Revision note (r2)

All eight findings in `~/.local/state/karpal-audit/trees/u41-a62b2-contract/evidence/REVIEW.md` are accepted. I compared r1 byte-for-byte with the frozen `contract.md`, checked the accepted B1 sources and rechecked the evidence below. B2 stays **one unit**: one key, one authority check sequence, four actions, controls 7–8 and witnesses 14–18. The review's reduced model is **not** an implementation run.

1. **Blocking — inherited gates.** Require B1's ordinary notice and isolated, calibrated descriptor-exhaustion replay on the built binary. Count each singleton separately; never lower the limit for Cargo or the full harness.
2. **Blocking — instrument.** Observe results, bytes, release and precedence in the controls. Separate same-thread write accounting on selected `WriteError` from the absence audit. No new text pins of those behaviours.
3. **Blocking — source authority.** Run all four actions on trusted registrations without provisioning and on created grants across a searchable parent-mode change, including in the callback.
4. **Blocking — stable errors.** Independently calibrate exhaustion and permission denial. Distinguish denied search from a searchable but unwritable parent so the namespace syscalls themselves are reached.
5. **Advisory — inventories.** Keep B1's lexical scanner, count every open-like identifier except the two `opened` uses, mask constructor literals before compaction and require a harmless decoy to pass.
6. **Advisory — retention.** Compare the read descriptor number across the live windows as well as both flags; reuse still needs provenance review.
7. **Advisory — length.** Initially `abcd` fails before the callback, `xyz` succeeds. Neither replaces the late edit in 18. Use an identical `abc`/`0600` sibling in 17.
8. **Advisory — provenance.** Base the deltas on accepted A6.2b, distinguish the recorded overlay from the reviewed checkout and index each focal diagnostic from its own output.

**Goal:** Controls can damage a sacrificial Ordinary file through its live grant and observe the real effect. A foreign, protected or stale grant cannot authorize damage to a peer. This is not a writer for the harness.

**Architecture:** Keep B1's key in the controls. Add one keyed operation, four fixed actions and one nontruncating writable open. Recheck the original claim, binding and action-specific preconditions after the intervention. Preserve the immutable registration and the real stream result, including output delivered despite failure.

**Tech stack:** Rust 2024, `nightly-2026-12-11`, Linux with procfs, standard library only. Use the executing-plans skill after contract review and authorization.

## Unit / Depends on / Followed by

Base `verify-u41`, accepted A6.2b unit `85429e3` on reviewed snapshot `fecdcdf`. Read `audit-0.10-karpal-verify-u41-a6.md` r3, architecture 1–2 and 5–7 and the Status log **including B1's acceptance and carried advisories**; `audit-0.10-karpal-verify-u41-a6.2.md` r3, steps 1–7; `audit-0.10-karpal-verify-u41-a6.2b.md` r2 (B1), especially step 3, both observed forms, audits, controls and evidence; and the review above. The accepted B1 controls include review amendments beyond that plan. **Only A6.2b2 is specified here.** Numbers 7–8 and 14–17 continue the split ledger; 18 is the additional length witness.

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

1. `karpal-verify/tests/common/u41_files.rs`: add the enum, keyed method and private helper below. Use the existing key import, `Writer`, claim, binding, `Vault::parent` and `Vault::vacant`. No changes to 2a or B1 operations, public surface, diagnostics, grant, entry, adapters, `Pin::acquire`, `Binding::transfer`, ordinary wrappers or observer semantics.
2. `karpal-verify/tests/common/u41_files_controls.rs`: extend the existing labelled inventories and bounded pins; keep `ControlKey(())`'s field private to the control module and descendants. No other holder or constructor, `Default`, factory, constant or re-export.
3. `karpal-verify/tests/common/u41_create_controls.rs`: append controls 7–8 and private helpers; retain controls 1–6 and their assertions. No independent test for a source check.

No other source or plan changes. Preserve the headers. Keep `tests/common/fixture.rs` untouched (line-sensitive `fixture_discipline`), `tests/common/u41_effects.rs` byte-identical (`ab04eef048260f0090e51eaa0d00be98d2c6ef9a8841613ba09a3e8b98f32f0c`) and `tests/u41_effects.rs` unchanged. No new binary, feature or compilation gate. Preserve `deny(unused_must_use)`, the std gate, three separate one-line Linux feature attributes (`dirfd`, `open_options_nofollow`, `file_nonblocking`) and all three Linux inclusions.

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

1. **Authority and preparation.** `entry`/`Foreign` first, then non-Ordinary → `Role` (including Evidence and Program), then `claim.check()` and the whole `binding.check` in 2a order. Stop at the first rejection. Use `parent(&binding.dirs)` on the vault and the last component of `binding.names`. Both trusted and created grants use **binding** policy: no new `walk`, provisioned-mode check, creation `recheck`, stage or `cleanup`. For Bytes require the retained regular leaf's descriptor length exactly three or `Content` **before** opening for write. For Move clone `binding.names`, change only the last component to `.u41-moved`, call `vacant` with that parent and vector. At that exact destination a provisioned directory, retained directory prefix or bound leaf (even after grant drop) means missing → `Missing`, different type/identity → `Replaced`, same → `Duplicate` without a mode check, including a source itself so named. Otherwise only `NotFound` is vacant, any entry including a dangling symlink → `Occupied`; other OS errors → `Io(kind)`. No other live names consulted.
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

Keep **both** inventories. On comment-stripped code with literals intact retain `Dir::open("/")` ×1, `parent.open_dir_with(` ×1, `parent.open_file_with(` **2 → 3**, `T::open_at(` ×1, `Pin::<Dir>::open(` ×2, `Pin::<File>::open(` ×1, `Claim::open(` ×1, `fnopen_at(` ×3 and `fnopen(` ×2. Preserve literal-sensitive argument and forwarding checks. For the separate `OpenOptions::new()` count **2 → 3**, use `strip(include_str!("u41_files.rs"), true)` **before** whitespace compaction; do not count literals. Keep the existing quoted-string and nested-comment sample.

Independently inventory the whole masked, uncompacted module with B1's identifier scanner. Count **every** identifier beginning `open`, irrespective of following punctuation (including references and turbofish); exempt only `opened`, independently fixed at **two** tokens in `Pin::acquire`. Use `result` for the new open result. `open` 7, `open_at` 4, `open_dir_with` 1, `open_file_with` **2 → 3**: **14 → 15** sites = five declarations + **9 → 10** calls. Require agreement with the form inventory. `new_stage` 2 unchanged, `damage_file` **0 → 2** (definition and call). No changes to existing adapters, constructors, helper bodies or call routes. No alias or fallback. Changed inventory is a review event, never a relaxed upper bound.

## Guarantees without a behavioural probe

Retain B1's existing labelled, bounded audits in `u41_files_controls.rs`, including its independent whole-module scanner. The ladder's narrower rule governs **new** pins: key isolation, exact forwarding, receiver/descriptor provenance, unsampled operations, check/syscall adjacency and absence inventories only. Do **not** pin outcome propagation, observed release, the literal payload result, callback counts, precedence or non-adjacent behavioural checks as text. Do not match the whole `disturb` body or arms. Require those observations through 7–8, independently of any source failure. Every audit diagnostic starts `structural:`. Review alternate spellings, aliases, helpers, macros, `File::create*`, `write*` including positional/vectored, `copy`, `set_len`, paths and option construction, not only dotted calls. Text checks are not a proof about arbitrary Rust.

|Unobservable remainder and why|Required structural pin (construction, use, absence)|
|---|---|
|A directory count on an unexercised route cannot be excluded by a passing link transition.|Use B1's existing tokenizer. Keep `structural_leaf_links_only` at exactly one `nlink` identifier each in comment-stripped whole `u41_files.rs` and the comment-stripped `matches_open_claim` predicate of `fixture.rs`, never a substring or raised limit for `Unlink`. Retain exactly one `metadata.is_file() && metadata.nlink() != 1` and `marker.is_file() && marker.nlink() == 1` respectively. Reuse file inspection. Retain the quoted double slash in `b"/data//sub/x"`; never treat it as a comment.|
|Live flags, absence of truncation and a stable open error do not exclude hidden attempts or establish exact forwarding.|`structural_open_protocol`: pin the complete `damage_file` body and sole call in keyed Bytes, retained parent and original leaf, options unchanged. Keep all negative-setting checks. No override, fallback or retry.|
|Matching numbers cannot exclude close/reuse. Controls cannot substitute only the returned descriptor with both name observations agreeing, reliably arrange equal inode numbers on different devices or show the origin of agreeing identities.|Keep exact `(dev, ino)` and B1 acquisition/transfer provenance. Trace original grant ID → live reinspection and returned descriptor operands → same checked writable pin → repeated check and write; retain the original read pin. Inspect bounded uses for shadowing, reassignment, substitution or re-derivation. No text oracle for observable errors, numbers or length outcomes.|
|Sampled writes and live handles cannot exclude other routes elsewhere or establish an uninterrupted final gap.|In `structural_effect_routes` pin forwarding to the caller's writer on the checked writable receiver, Mode on the original read handle, Move/Unlink on the original parent and name, Move to the fixed sibling in that same parent. Pin only the final check/action junctions: length guard → write, binding check → descriptor chmod or remove, repeated vacancy → rename. No text check of `abd`, result handling or drop. No new payload read, other sink, raw write, truncate, copy, append, link, path operation, writable duplication, injector or retry.|
|Constructor visibility alone cannot exclude an alternative unkeyed operation.|`structural_effect_routes`: retain the private field, module placement, key use inventory and complete ordinary wrappers. Pin `cfg(test)` and by-value key on all **three** control methods, the gated enum, all `Damage` uses and sole dispatch inside `disturb`, and the private writable helper's placement. No extra surface, constructor outside controls, re-export, raw handle escape or other caller.|

**Exact effect and access inventories.** Count calls separately from identifier tokens. Use B1's independent masked identifier and prefix scans for effects, not dotted-call matching alone. Deltas are from accepted B1 in `u41_files.rs` unless specified:

- Writer calls **1 → 2** (stage and damage). `write` **2 → 4** including option setters, `writer` **4 → 6**, whole `write*` family **6 → 10**. `transfer` 5 unchanged (declaration, stage, register, read, verify); `read*` family 24 = `read` 4, `read_at` 1, `read_to_end` 1, `read_between_checks` 2, `reader` 16.
- `rename` **1 → 2** (publish/move), `remove_file` **1 → 2** (verified stage/unlink), `set_permissions` **3 → 4** (directory, stage setup, seal, damage). `create_dir`, `create_new`, `create`, directory `try_clone` and `OwnedFd` → `File` conversion one each. Keep all forbidden zeroes: `copy`, `append`, `set_len`, `truncate`, `hard_link`, `symlink`, `write_all`, `write_at`, `write_vectored`.
- `ControlKey` **3 → 4**, `pub` **17 → 19**, `FnMut` 4, `FnOnce` **8 → 9**, `commit` 3, `mkdir_inner` and `create_inner` 3 each, `mkdir_observed` and `create_observed` 1 each, `disturb` **0 → 1**, `Damage` **0 → 6** (definition, parameter, one direct four-arm match with `Damage::` qualifiers).
- `u41_files_controls.rs`: one key definition, zero callers of all three keyed methods. In `u41_create_controls.rs` use one private `act` wrapper for every disturbance: `mkdir_observed` 1, `create_observed` 6, `disturb` **0 → 1**, fresh `ControlKey(())` constructions **7 → 8**. Extend both the placement checks and caller sum; count fixed call sites, not executions.

Replay the audits separately in isolated copies: discard an extra failed open; override a damage option immediately before forwarding; replace the damage descriptor identity operand with the retained identity on both sides; add a second sample by an unused directory `nlink()` comparison in `u41_files.rs` (`structural: nlink sites`, **2 versus 1**, regular condition intact); insert a redundant checked direct zero-byte write in Bytes (`structural: effect write`, **5 versus 4**); expose the key field as `pub(crate)`. One compilable change per replay, corresponding labelled failure then green restored twin. Separately add only `const _: &str = "OpenOptions::new()";` at module scope: require the open audit **green** with three real constructors, green full unit and green restored twin. This is a decoy, **not a kill**. Keep option and direct-write audits separate from live flags and accounting. Isolate the audit if earlier behaviour masks it. A compile/lint failure is not structural evidence. The last-gap race, pre-pin reuse, durability and hostile concurrency are non-guarantees, not properties proved here.

## Tests — A6.2b2

Controls first. Preserve eleven kernel, eleven old Linux and six B1 Linux tests. Add **two** `#[test]` functions in `file_controls::creation` only. No private-field observations, source-based behavioural oracles, sleeps, schedule-dependent kills, observed data as expectations or production hashing for expected values.

### Existing controls

Keep every B1 extension, the 32-iteration workers and barrier, link transition prerequisites, role, spelling, stream and cleanup assertions and all six creation controls. Extend the structural audits in place, after their behavioural cases. Retain the twenty focused parallel runs as corroboration, not deterministic race evidence. Do not add a std-host, projected or separate audit test.

### New Linux controls

Use B1's child module and independent `Paths`, `claim`, `Restore`, `Cleanup`, empty-claim, `id`, `mode`, `ABC`, `DIGEST`, `FAULT`, `site`, `event`, `check`, `single` and descriptor helpers. Save original root, marker and token before attach. Use fresh empty A and B as needed. Unless specified use a B1-created `data/sub/x` with literal `b"abc"`, Ordinary `0600`, one link; peers `b"xyz"` unless identical substitution requested, other namespaces and modes as in B1. Check B1 provisioning, creation reports, grant and healthy use separately. No setup writer left open. Use only contract methods and keyed calls, passing a new key each time.

For every operation check exact result, callback count, initial and per-call `outcome()` against the independent first error, and whole reports after releasing borrows. For every name check no-follow type, identity, exact bytes, length, low 12 bits and links as applicable, exact `NotFound` for absence. Keep originals alive; compare displaced originals and peers **before undo**. Check both cleanup paths after release. Healthy twins omit only the intervention; use a **fresh, never-enrolled destination** in a new setup where a prior binding would persist. Never use unlink to manufacture vacancy of a binding.

Use a fresh C-scope operation writer, invocation 1. `–` means exact empty sites/events and `Ok(())`; `W` one write site, successful event without delivery, successful lane; `W!` one site, selected fault delivered and `Err(FAULT)` event and lane. Use `single` or independently constructed `site(C,1,kind)`/`event` and `check`. Fault plans come only from matched healthy emitted sites; repeat the same operation and inputs without a plan. Later uses have separate 2a C readers: positive use means two exact rewound reads or verifications of the literal digest, one successful event per fresh lane. `Content` after a successful read has a successful stream; pre-read refusals have empty reports. No plan or delivery alone is a verdict.

7. `damage_is_real_and_control_only`. Fresh Ordinary `abc` grant per variant. Inspect original `abc` before change. Bytes → `Ok(())`, one callback, same inode `abd`, only read pin, `W`, clean latch. Read expecting `abc` → `Content` with a successful read event, expecting `abd` → actual `abd`, first rejection retained. First WriteError → `Stream(FAULT)`, `W!`, unchanged `abc`; First AfterOutput → same error, `W!`, same inode **`abd`**. Both invoke the callback once, close the writable file and latch failure. Prove healthy use of the resulting bytes with that latch. Mode → same `0400` inode then `Mode`; Move → same inode at `.u41-moved`, original absent then `Missing`; Unlink → name absent, independent live read descriptor reports original identity, **zero** links and exact original `abc`, then `Missing`. Those three have one callback, `–`, `Ok(())` and clean latch before rejected use with no read event. Restore reversible actions, prove original bytes, identity, mode, links, names and successful use with earlier latch. Separately add a second link with `Restore::alias` to **each created role**: counts 1,2,1, `Linked` before read or verification, restoration and healthy use. No public path to damage.

   **Initial length.** Independently create and positively use each source. For both `ab` and `abcd` require `Err(Content)` **before** the callback (zero calls, zero operation writes, `–`), unchanged source, `Content` latch and healthy original use. This is not 18. `xyz` is a valid three-byte source: observe `xyz` in the callback, then one successful `W`, `Ok(())`, same inode `abd`, clean latch, healthy `abd` reads; restore `xyz` and verify.

   **Binding, not creation.** Repeat the four successful actions and their postconditions above on each of three independent setups (12 cases, fresh grant per action): (i) trusted pre-existing `data/sub/x` via `Case::new`, `bind(Ordinary)` → `register`, **no** vault `mkdir` or `create`, successful registration report and healthy reads; (ii) B1-created source, change only `sub` from `0700` to `0755` before the call; (iii) same change **in** `before_change`. Save parent identity and mode, verify searchable `0755` on the same parent through the action in (ii–iii). Expect one callback and `W,–,–,–` for Bytes, Mode, Unlink, Move respectively, never `Unbound` or a parent `Mode`. Verify the effect and next use before undo, restore and check the parent as well as reversible actions and prove healthy use with the first rejection retained. For Unlink verify the held original and restored parent, never recreate the lost binding.

   **Descriptor witness (also 8).** For Bytes use a unique target without setup handles. End observer reads before counting, enumerate `/proc/self/fd` by original identity, retain **numbers** and parse matching `/proc/self/fdinfo/<n>` `flags:` as octal as in B1 control 2. Tolerate only disappearing unrelated entries, check every result, never read payload through procfs. Use independent live opens of a different existing scratch file (`read+nofollow+nonblocking` and `write+nofollow+nonblocking`, neither creating nor truncating); require distinct full flag values. Before the call require the sole matching read pin, save its number. In `before_change` before intervention require exactly two, the **sorted pair of full flags** matching the references and the read number unchanged. After return require exactly the original number and read flags alone. Cover success, both faults and refusals wherever observable, including after intervention by original identity, before undo. For pre-callback refusals compare before/after only; for exhaustion sample outside the exhausted interval. Account separately for any independently held or other already registered handles; use uncluttered cases for the exact pair. A changed number disproves retention; equality alone cannot prove it. No hard-coded flag or descriptor numbers. Separately remove only damage `nofollow(true)`; require a differing writable flag value with unchanged read flags and original `abc` in the callback, then a passing restored twin. Keep separate from the source kill and numbered rows.

   **Behavioural write accounting, separate from the audit.** On the same thread parse the single decimal `syscw:` in `/proc/thread-self/io`. Calibrate independently on a scratch `File`: successful three-byte `write_all` plus `flush` (record the positive delta), then direct `Write::write(&mut scratch, &[])` returning 0 (require delta 1). Select First WriteError from the matched healthy site **before** measurement. In `act` sample last in the callback and first on return from `disturb`, before reporting or undo; no logging, other writes, setup or thread switch inside either interval. Record both samples and the checked difference. On a calibrated host require **zero** for WriteError with one delivered `W!`, one callback, `Err(Stream(FAULT))`, same vault rejection, unchanged `abc` and released writer. Record the healthy twin's delta too, without imposing a universal nonempty syscall count. As a separate behavioural replay insert only a checked direct empty write to that file immediately before the real writer call: require **1 → 0** on WriteError, all other observations identical, then green restoration. Do not infer this kill from the inventory failure. If accounting or independent calibration is unavailable, announce the missing prerequisite and how to run it, not a pass; run on a supporting host. Never treat an unexpected measured operation delta as failed calibration.

   **Stable open error.** Use B1's isolated opt-in below. Prepare independent healthy `abc` and `ab` grants and all lanes first. Exhaust independent opens of an unrelated existing file, bounded as in `exclusive_open_error`; calibrate the actual `ErrorKind` and require its debug name `TooManyOpenFiles` (do not name an unstable variant). Hold the descriptors across both Bytes calls, then release **before** observations needing opens. Require `Err(Io(kind))` on `abc`, **not** `Replaced`; `ab` still gives `Err(Content)` before opening. Zero callbacks, `–` for each, respective latch, unchanged names, identity, bytes, mode, links and read pins. Prove healthy reads on both and successful Bytes retry on `abc` after release, with earlier latches retained. Restore and verify.

8. `stale_damage_never_changes_a_peer`. For **each of four variants**, on A use B's Ordinary grant → `Foreign`, A's Evidence and Program grants → `Role`, each with A's marker intact and again damaged, zero callbacks. Then on fresh Ordinary `abc` run each intervention both before the call (zero callbacks) and in `before_change` (one): marker damage → `Claim`; same-role sibling and each other role from A and B substituted by rename → `Replaced`, by symlink → `Symlink`; replaced parent retaining original leaf → `Replaced`; added hard link → `Linked`; moved-away name → `Missing`; mode-only `0400` → `Mode`. `–` in every case; check originals **and** peers unchanged by the method including identity, lengths, links, mode and both names. Verify closure of the Bytes writer even on refusal. Restore, confirm original usable with refusal still latched. Healthy twin per variant as in 7. This tests the last check, not indivisibility with the syscall.

   **Identical substitution (17).** For the in-callback Mode sibling case use a different pinned inode with **identical `abc`, `0600`, one link**, not the usual `xyz`. Record result, calls, displaced original mode and both identities, bytes and names before undo.

   **Stable namespace errors.** In the isolated opt-in below use fresh grants separately for Move and Unlink. Independently calibrate each case on expendable entries in a different parent on the same filesystem under the same account, checking parent modes, no-follow lookup and the corresponding same-parent rename or remove. Require `PermissionDenied`, not an inference from mode bits. If privileges bypass a restriction, announce the precise missing prerequisite for that case and run it on a supporting account; never classify a disagreement with a working reference as unsupported.

   - Make `sub` **non-searchable** (`0400`) before the call: lookup denied → `Err(Io(PermissionDenied))`, **zero** callbacks, not `Missing`. This is a binding refusal, not a syscall witness.
   - Separately use `0500` (**searchable, not writable**): require successful source lookup and vacant Move destination, one callback, then rename/remove denied → `Err(Io(PermissionDenied))`, not `Missing`. No intervention in the final gap.
   - For each require `–`, the exact vault latch, original parent and held leaf unchanged, one link, no move or removal. Check accessible names before undo; where search is denied check the held object first, restore and verify `0700` and identity before checking both names. Prove healthy reads and successful action retry with the earlier rejection retained. Verify and reverse a successful Move; hold a successfully unlinked original through all comparisons.

   **Move destinations.** Separately occupy never-bound `.u41-moved` with a peer or dangling symlink before and in the callback → `Occupied`, zero and one callbacks respectively, no overwrite. Source already named `.u41-moved` → `Duplicate`. Separately bind `.u41-moved` in the source parent, drop that grant, move the bound destination aside → `Missing`, put a different regular file there → `Replaced`, restore original → `Duplicate`. All prior-binding cases reject **before** callback. All have `–`; check both names and held identities before undo, healthy source and unchanged first rejection. After a prior binding use a fresh, never-enrolled destination twin for successful Move, not that same vault.

   **Second length check.** Fresh Ordinary `abc`, healthy setup and no operation fault. At `before_change` after the nontruncating writable open, change only content/length to `abcd` on the **same inode** through a separate checked no-plan control writer. Verify identity before the independent nontruncating write at zero, exact separate successful report (use B1's `R`, C with field four changed to `b"x\0\n"`, and independent `check`, not the C-only `edit`/`alter` or `single`), close that setup file before returning from the callback. Confirm length four, `0600`, same identity, regular type, one link and unchanged names. Require one callback, `Err(Content)`, vault `Err(Content)`, **zero operation sites and events**, successful unused operation lane, actual `abcd`, only the original read pin after return. Check all of this before undo. No setup event is an operation event. Restore independently on the same verified inode with a deliberate test-only length reset to three and checked original bytes, close the restoration writer, prove exact `abc`, original identity/mode/links, healthy use with `Content` still latched. Fresh no-edit twin → `Ok(())`, `W`, `abd`, clean latch. Neither an initially short file nor a structural pin covers this case.

Use `Restore` or a small checked unwind-safe counterpart for independent interventions and undo, not a second fixture API. For new adversarial payload writes and restoration use a separate checked no-plan `Writer` at zero with full successful report, verify the original before the write, keep the pin and close setup files. Length reset is **only** for independent undo, never in `u41_files.rs`. Preserve existing 2a marker, peer and alias helpers. A panic is not a controlled refusal.

## Constraints and evidence

No new dependency, unsafe, FFI, numeric OS flags, lint allowance, environment mutation in Rust, process launch, shell generation, external provider, global hook, production/library change, manifest/lock edit, migration, renderer, scanner outside the specified source audits, workflow or other file change. Standard library and existing digest only. No git writes. All scratch, copies, diffs, scripts, evidence and logs under this worktree's `target/gates/`, build artifacts under `target/`; **nothing under `/tmp`**. Pinned Cargo and compiler only; do not invoke `rustup`. Cargo formatting only.

**Controls first, RED before GREEN.** Save the accepted B1 baseline and test-first checkpoint. Missing symbols are compilation evidence only. Record behavioural RED with compilable provisional bodies lacking one guarantee at a time, retain passing twins. Replay each row and the separate live-flags and calibrated WriteError probes on finished bytes, **one compilable mutant at a time** in isolated copies excluding `.git` and every `target`, never on the working implementation. No change to expectations, kernel, guards or selectors. Run the full unit binary and record its complete failing set; separately classify collateral behavioural, structural and setup failures. These are allowed in the full run and **are not the witness**. Then run the named control alone with `<full_name> --exact --test-threads=1 --nocapture` (precede by `--` only through Cargo). Require exactly one executed failed test **only in the focused run**, and the specified actual versus expected observation, not a different panic, compile failure, timeout, filtered run, source check or Cargo trailer. Arrange the causal case first or isolate it in a recorded focused copy if another assertion masks it; keep the full run intact. Restore, close files, reread and compare hashes, require green full and focused twins on the same setup. Save commands, patches, hashes, producer statuses, parsed harness summaries, focused diagnostics and restored results per replay. Index **each** case from its own separately named full and focused outputs and twins (`14`, `15`, `16`, `17`, `18`, `flags`, `account`, and distinct audit labels). Cite the actual assertion and operands from that focus, not a shared last diagnostic or another case's error shape. Report every survivor or infeasible witness as a contract defect, never weaken a check.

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
set +e
unset U41_NOFILE_PROBE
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

Also run `run parallel-N cargo test --offline --locked -p karpal-verify --test u41_effects -- file_controls::owns_three_roles_and_rewinds --exact --test-threads=1` with N = 1 through 20 (one executed pass each).

**Ordinary notice and isolated replay.** Immediately after `unit`, take `unit` from the single `Running tests/u41_effects.rs (<path>)` line in `$G/unit.log`; require an executable, record its path and hash and use those same built bytes throughout. No glob, rebuild, Cargo under the limit or opt-in for a full harness. In 7 and 8 gate only the stable-error subcases like B1's `exclusive_open_error`: opt-in exactly `1`, require `--test-threads=1`, otherwise (opt-in absent) announce the omitted probe and exact invocation conditions, continue all other cases. Print distinct calibrated results after the isolated 7/8 cases. Keep B1's function and notice intact.

```sh
unit=$(awk '/Running tests\/u41_effects\.rs \(/{sub(/^.*\.rs \(/,""); sub(/\)$/,""); print}' "$G/unit.log") || exit 1
test -x "$unit" && sha256sum "$unit" >"$G/unit.sha" || exit 1
ordinary() {
    run "$1-ordinary" env -u U41_NOFILE_PROBE "$unit" "file_controls::creation::$2" --exact --test-threads=1 --nocapture
}
isolated() {
    local before after rc
    before=$(ulimit -Sn) || return 1
    printf 'parent before=%s\n' "$before" >"$G/$1-limits" || return 1
    run "$1-nofile" bash -c 'ulimit -Sn 256 && test "$(ulimit -Sn)" = 256 &&
        echo "child soft=256" && U41_NOFILE_PROBE=1 exec "$@"' _ \
        "$unit" "file_controls::creation::$2" --exact --test-threads=1 --nocapture
    rc=$?
    after=$(ulimit -Sn) || return 1
    printf 'parent after=%s\n' "$after" >>"$G/$1-limits" || return 1
    test "$before" = "$after" || return 1
    return "$rc"
}
ordinary b1 vacancy_is_not_authority_to_replace
isolated b1 vacancy_is_not_authority_to_replace
ordinary b2-open damage_is_real_and_control_only
isolated b2-open damage_is_real_and_control_only
ordinary b2-namespace stale_damage_never_changes_a_peer
isolated b2-namespace stale_damage_never_changes_a_peer
```

Run the six producers **individually** with the same cap, separate `.log`/`.exit`, guard checks and parsed summaries; recheck `sha256sum -c "$G/unit.sha"`. Require each named singleton and exactly one `1 passed; 0 failed; 0 ignored; 0 measured; 29 filtered out` summary on B2 (27 filtered on B1 baseline). Require B1's ordinary `descriptor-exhaustion probe not run: use U41_NOFILE_PROBE=1 and --test-threads=1 with a lowered soft descriptor limit (ulimit -Sn 256)` and the corresponding B2 notices. For each isolated run require lowered child limit, unchanged parent limit, no skipped probe or ordinary opt-out notice. Verify B1's unchanged opted-in path actually calibrates `TooManyOpenFiles`, exhausts again at `Vacant`, checks refusal, releases and retries; a captured ordinary green is not this evidence. Check 7/8 calibrations and outcomes separately. Inspect whole logs for prerequisites: retain B1's directory-link transition and separate calibrated empty-write review probe, report any missing link, accounting, descriptor-limit or account prerequisite and the conditions for running it. No unsupported case earns coverage; obtain supported runs before acceptance.

A failed gate blocks completion; do not edit outside scope. The orchestrator repeats full native and guarded projection sets. Verify the feature attributes and three Linux inclusions still project out. For each projection require default, all-feature and bare all-target Clippy with `-D warnings`, default and all-feature tests, no provider runs. These are projections, not native cross-platform execution.

|Lane|Recorded B1 baseline passed/failed/ignored|B2 required passed/failed/ignored|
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

Historical primitive probes at `60ecf75` and the earlier split models are indexed in B1's Premise checks. They are not the B2 base. At `fecdcdf`, `git diff 85429e3..HEAD` changes only the ladder. I compared the three accepted files under `karpal-verify/tests/common/` with the frozen tree and the review's B1 copy (`target/gates/a62b2-author-r2/inputs.log`):

|File|SHA-256|Accepted definitions (lines)|
|---|---|---|
|`u41_files.rs`|`a27e50d6500358547a7f07daba14e114be5aec036070cec2966e53d3805c1734`|4–6 imports; 126–210 file inspection and acquisition; 278–309 claim; 329–376 binding and transfer; 415–466 state, attempt and entry; 468–556 prior, directories, walk, parent, recheck and vacancy; 558–601 bind/commit; 603–793 creation including 676–695 cleanup; 794–883 register/read/verify.|
|`u41_files_controls.rs`|`988d0c9ee8074ae1beb59a5f9c78c9622a67daa541e9ac8326aefe169df2cae0`|24–27 key and child; 78–118 trusted setup and cleanup; 135–218 restoration; 232–332 registration and reports; 337–352 link predicates; 981–1092 scanner and open budgets; 1254–1419 effect and access audits.|
|`u41_create_controls.rs`|`8714dca458b0c0f9dd49c04378944001664b74dbea8852b05293d0f5e954cb99`|13 R scope; 107–271 empty claims and creation; 602–647 flags and single descriptor; 649–692 C-only edits; 981–1019 isolated exhaustion; 1062–1075 expendable peer.|

`common/u41_effects.rs:283–367` supplies delivery, `write_all` and flush; `tests/u41_effects.rs:3–99` supplies the paired gates and independent report helpers. `walk(false)` permits trusted paths and shares pins, `walk(true)` enforces provisioned `0700`; `Binding::check` does neither provisioning nor directory-mode enforcement. `Pin::observe` uses no-follow lookup, mapping only `NotFound` to `Missing` among OS errors. My independent directory-fd probe (`permissions.log` under the r2 author directory) saw `0400` deny lookup, `0500` allow lookup but deny rename and unlink, `0755` allow all three. The accepted built B1 singleton passed ordinary and isolated here (`ordinary.log`, `nofile.log`, `unit.sha`): notice only in ordinary, soft limit 524288 → 256 → 524288, zero guard attempts.

I reran `verify.py`, `inventory.py` and `sums.py` from the r1 review evidence directory above (all exit 0; logs in `target/gates/a62b2-author-r2/`). `verify.py` checks **retained** runs: `run.xtnr0ere` B1 28/28 and reduced model 30/30; `run.gr_lio9d/<case>/focus.log` for 14–18 and flags, six focused failures with six green focused and full restored twins, plus the green literal decoy and the second-link-sample kill; `run.i8dp_4h8` trusted/mode, length, stable errors and accounting (reference 1/1, WriteError 0 versus 1); `run.7uwzu8_o` flags alone passed despite a read-number change, caught with numbers. These are model observations, not B2 Cargo gates.

`target/gates/u41-a62b3-{orchestrator,projection}.out` record **`51791e1186f18474b614d60b6ab56ddf27da558e` plus three dirty files**, not a checkout run at `85429e3` or `fecdcdf`. Both saved projection copies match all three accepted source hashes; the native headers do not independently attest source hashes. I summed the saved harness results in `u41-a62b3/` and `u41-a62b3-proj/` and checked 28 native producer exits (27 groups, two golden-fresh producers) and 10 projected, all 0. The table uses those recorded overlay totals and adds **two** only where the Linux std unit runs. B2 counts are targets, not rerun totals.

## Open questions for the orchestrator

1. **Before commissioning B2:** no outstanding authority decision. Review r2 independently on the accepted bytes; stop on drift in source hashes, key placement, vacancy semantics, inventories or baseline. Do not adapt the limits to pass a different surface.
2. **Before 2c:** confirm system-program/compiler list, authentication, helper build and immutable launch policy. Before any replacement or append caller commission its separate authority, failure and retry semantics. No inherited permission from `disturb`.
3. **Later:** retain A6's runner-report, role delivery, journal, raw-case, late-observation, CI shell and snapshot decisions. None changes this sacrificial boundary.
