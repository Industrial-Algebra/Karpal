# Plan — karpal-algebra audit, unit 1: integer totality + float division + float/instance split

**Unit:** 1 · **Depends on:** develop `a1eb570` · **Dispatch class:** Generation (deepseek) · **Followed by:** unit 2 (law docs), round 2
**Origin:** round 1 (`docs/plans/audit-0.10-karpal-algebra-r1.md`): **7 P1 / 3 P2.** This unit fixes the **code** defects F2, F3, F4, F6, F7 and prepares the float-instance split for F5. F1 (the false Heyting doc) and the F5/F6 **documentation** half are unit 2 — law docs are written against the *fixed* instances, never before.

**Operator decisions (2026-12-09):** integers **wrap** (core's F2 precedent — full-domain laws, proptests widen to full width). Floats **stay as approximate instances, every exception documented** (core's F1 precedent).

## Root cause, one sentence

Every numeric macro lumps `f32, f64` in with the signed integers (`impl_signed_group!(i8, …, i128, f32, f64)`), so integers got float semantics (`-self`, `+`, `*` — partial in debug) and floats got integer semantics (no caveat, no native `/`). The fix is the split core already made.

## Files

- `karpal-algebra/src/semiring.rs` — F3 (+ split for F5)
- `karpal-algebra/src/ring.rs` — F4 (+ split for F5)
- `karpal-algebra/src/group.rs` — F2 (+ split for F5)
- `karpal-algebra/src/field.rs` — F7 (+ F5 doc hook)
- `karpal-algebra/src/lattice.rs` — F6 instance-side
- `karpal-algebra/src/abelian.rs`, `karpal-algebra/src/module.rs`, `karpal-algebra/src/vector_space.rs` — only if their macros also lump floats with ints (check; the reviewer found `abelian`'s commutativity test uses `+` directly)

Test modules in these files are in scope for the new tests below. **No doc-comment law statements in this unit** except where a fix *requires* a one-line note on the instance (F7). Unit 2 owns the law docs.

## F2 — `Group::invert` wraps for integers

**Defect:** `group.rs:25–27` `fn invert(self) -> Self { -self }` → `i16::MIN.invert()` panics in debug (`attempt to negate with overflow`), silent `MIN` in release.

**Fix:** split the macro.
```rust
macro_rules! impl_signed_group {
    ($($t:ty),*) => { $( impl Group for $t { fn invert(self) -> Self { self.wrapping_neg() } } )* };
}
impl_signed_group!(i8, i16, i32, i64, i128);

macro_rules! impl_signed_group_approx {
    ($($t:ty),*) => { $( impl Group for $t { fn invert(self) -> Self { -self } } )* };
}
impl_signed_group_approx!(f32, f64);
```
The `f32`/`f64` impls get a `// Approximate instance — see the trait's floating-point caveat (F5).` line above them; the caveat itself is written in unit 2.

**Tests (replace the `-100i16..100i16` ranges):** `left_inverse`/`right_inverse` → `a in any::<i16>()` (full width — the law must hold at `MIN` under wrapping). Add `#[test] fn min_invert_is_min_and_lawful()` asserting `i16::MIN.invert() == i16::MIN`, `i16::MIN.invert().combine(i16::MIN) == i16::empty()`, and the same for `i8/i32/i64/i128` via a small macro or five explicit lines. Keep `f64_invert` as is.

## F3 — `Semiring::add`/`mul` wrap for integers

**Defect:** `semiring.rs:19–20` — `self + other`, `self * other` → `i16::MAX.add(1)` panics in debug.

**Fix:** split `impl_numeric_semiring` into integer (`wrapping_add`, `wrapping_mul`) and `_approx` (`+`, `*`) variants. Integers: `i8, i16, i32, i64, i128, u8, u16, u32, u64, u128`. Floats: `f32, f64` → `_approx`. `bool` stays as it is (it's lawful).

**Tests:** the 8 existing proptests widen from bounded ranges to `any::<$t>()` for the integer types (full width — associativity/distributivity/annihilation must hold at the corners under wrapping). Add `#[test] fn max_add_one_wraps()` and `fn max_mul_two_wraps()` for `i16` and `u8` (one signed, one unsigned) asserting the wrapping values. Float proptests stay bounded+tolerance and get a `// approximate` comment.

## F4 — `Ring::negate` wraps for integers

**Defect:** `ring.rs:22` `-self` → `i16::MIN.negate()` panics; `0i16.sub(i16::MIN)` panics via the same path.

**Fix:** split `impl_signed_ring` the same way — `wrapping_neg()` for `i8..i128`, `-self` for the `_approx` float variant. `sub` stays `self.combine(other.negate())` — once `negate` wraps and `combine` wraps (F3), `sub` is total.

**Tests:** `ring`'s 2 proptests widen to `any::<i16>()`. Add `min_negate_is_min()`: `i16::MIN.negate() == i16::MIN` and `i16::MIN.negate().combine(i16::MIN) == 0`; and `sub_min_is_total()`: `0i16.sub(i16::MIN) == i16::MIN` (wrapping: `0 + MIN`).

## F7 — `Field::div` for floats uses native `/`

**Defect:** `field.rs:14` default `div` = `self.mul(other.reciprocal())`. For `t = f64::from_bits(1)`: `t.div(t) == inf` (reciprocal overflows) but `t / t == 1.0`; `0.0.div(t) == NaN` but `0.0 / t == 0.0`. The quotient is representable; the intermediate isn't.

**Fix:** in `impl Field for f32` and `impl Field for f64`, **override**:
```rust
    fn div(self, other: Self) -> Self {
        // Native division: `self * reciprocal` overflows the intermediate for
        // subnormal divisors and returns inf/NaN where the true quotient is
        // representable (`t.div(t)` must be `1.0`, not `inf`). Float division is
        // therefore NOT `mul ∘ reciprocal` bit-for-bit — see the trait caveat (F5).
        self / other
    }
```
`reciprocal` stays `1.0 / self` (it's the field's inverse op; the trait doc — unit 2 — documents `reciprocal(0.0) == inf`, subnormal reciprocity, and that `div ≠ mul∘reciprocal` on floats).

**Tests:** add `subnormal_div_itself_is_one` (`f64::from_bits(1).div(f64::from_bits(1)) == 1.0`) and `zero_div_subnormal_is_zero` (`0.0f64.div(f64::from_bits(1)) == 0.0`), same for `f32`.

## F6 — Float `Lattice` instance: document, don't change

**Defect:** `lattice.rs:42–58` — `f64::NAN.join(f64::NAN.meet(1.0)) == 1.0`: absorption **loses the NaN operand**. IEEE `max`/`min` are not lattice operations on NaN. Operator decision: **keep, document as approximate**.

**Fix (instance-side only):** no code change to `join`/`meet`. Add above `impl Lattice for f32`/`f64`:
```rust
// Approximate instance — `f32`/`f64` `max`/`min` satisfy the lattice laws for
// all non-NaN operands, and IEEE propagates the non-NaN operand when exactly
// one side is NaN. Both-NaN and NaN-absorption are NOT lawful (see the trait
// caveat, F5/F6).
```
**Tests:** add `float_lattice_laws_hold_when_finite` — a proptest over finite (non-NaN) `f64` pairs/triples checking associativity, commutativity, idempotence, absorption, both bounds. And `float_lattice_nan_absorption_fails_is_documented` — an `assert!(..)` that `f64::NAN.join(f64::NAN.meet(1.0)) == 1.0` (≠ NaN) with a comment: this pins the documented exception; if someone "fixes" the instance, this test must be updated *deliberately* along with the caveat.

## F5 prep — float instance split (code half)

After F2/F3/F4 every float impl lives in an `_approx` macro/impl with the `// Approximate instance — see the trait's floating-point caveat` marker. **Verify** with `grep -n 'f32\|f64' karpal-algebra/src/*.rs | grep -v test` that no float type appears in a non-`_approx` macro invocation list. The caveat text itself is unit 2.

Also: `abelian.rs`'s float commutativity test uses `+` directly rather than `combine` — switch it to `combine` (it's testing the trait, not Rust).

## Proptest widening — the verify gate for this unit

After widening to `any::<$t>()`, **prove the widened tests bite**: in a scratch copy under `/tmp`, revert ONE wrapping call (e.g. `invert` back to `-self`) and run `cargo test -p karpal-algebra` — the full-width `left_inverse` proptest must **panic at MIN** (debug overflow) → test fails. Report the exact failure. Restore. A widened range that doesn't catch the un-wrapped impl proves nothing.

## Constraints

- No doc-comment *law* rewrites (unit 2). Instance-marker comments (`//` not `///`) are fine and required on every `_approx` impl.
- Do not touch `heyting.rs`, `bounded_lattice.rs`, `module.rs`'s or `vector_space.rs`'s law docs. No `git` commands.
- `cargo fmt -p karpal-algebra -- --check` must pass.

## Completion (filtered)

```bash
for c in "" "--no-default-features" "--no-default-features --features alloc"; do cargo test -p karpal-algebra $c 2>&1 | grep -E '^test result' | head -1 | grep -oE '[0-9]+ passed; [0-9]+ failed'; done
cargo clippy -p karpal-algebra --all-features --all-targets -- -D warnings 2>&1 | grep -cE '^error(\[|:)'
cargo fmt -p karpal-algebra -- --check && echo FMT-OK
grep -c 'approx' karpal-algebra/src/{semiring,ring,group}.rs
```

Expected: all three configs pass with **≥ 63 + ~12 new tests**; clippy **≤ 18** (the pre-existing bool_assert lints are F10, a later unit — do not fix them here); FMT-OK; `_approx` macros present in all three files.

## Out of scope

F1 (Heyting doc), F5/F6 law docs, F8 (Heyting/edge proptests beyond what's listed), F9 (26 missing docs), F10 (bool_assert clippy), F7's trait-level doc. All unit 2 or later.

## Report

Files touched; the **mutation-probe result** (exact failure output at MIN); test counts for all three configs; any place a macro lumped floats with ints that the plan didn't list; any ambiguity and how you resolved it.
