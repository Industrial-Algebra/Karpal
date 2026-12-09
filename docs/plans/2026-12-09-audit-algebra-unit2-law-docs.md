# Plan — karpal-algebra audit, unit 2: law docs written against the fixed instances (F1, F5, F6, F9)

**Unit:** 2 · **Depends on:** unit 1 (`8ae15cf`) · **Dispatch class:** Generation (deepseek) · **Followed by:** unit 3 (proptest edges + clippy), round 2
**Origin:** round 1's F1 (P1, false Heyting law), F5 (P1, float instances presented as exact), F6 (P1, float lattice), F9 (P2, 26 missing docs).

## Doctrine this unit exists to enforce

**A law statement that is false about the code beneath it is a P1, and a missing one is only a P2** (R5-1). Three times in the core audit a law doc looked right and was not. So:
- Every law statement below is one the instance **satisfies or explicitly excepts** — the text was written against unit 1's fixed instances, not before them.
- **Do not "improve" a law.** Do not add a law that isn't listed here. Do not restate a law in your own words — the phrasing below has been checked (the Heyting block by derivation from residuation; the float exceptions by the round-1 reviewer's probes).
- Where a doc says "holds for every `x`", a probe must have shown it.

## Files

`karpal-algebra/src/lib.rs`, `heyting.rs`, `lattice.rs`, `bounded_lattice.rs`, `semiring.rs`, `ring.rs`, `field.rs`, `group.rs`, `abelian.rs`, `module.rs`, `vector_space.rs` — **doc comments (`///`, `//!`) and `#[doc = …]` only.** Zero non-doc lines may change. (A doc comment attached to an item counts as a doc line.)

## F1 — Heyting law block (P1) — replace verbatim

In `heyting.rs`, replace the block from `/// Laws (in addition to `BoundedLattice` laws):` through `/// - `¬¬a ≤ a` (double negation is weaker than identity)` with:

```rust
/// Laws (in addition to the `BoundedLattice` laws):
///
/// - **Residuation** (the defining law — `implies` is right adjoint to
///   `meet`): for all `a`, `b`, `c`, `c ≤ a.implies(b)` **iff**
///   `a.meet(c) ≤ b`. Every other law here follows from it.
/// - `a.implies(a) == top()` (identity)
/// - `a.meet(a.implies(b)) == a.meet(b)` (modus ponens, as an equation)
/// - `a.implies(bottom()) == a.neg()` — `neg` is *defined* as this
/// - **`a ≤ a.neg().neg()`** — double negation is *weaker* than identity
///   (`¬¬a` is above `a`, not below). The converse `¬¬a ≤ a` is the law
///   of **double-negation elimination**, equivalent to excluded middle;
///   a Heyting algebra does **not** require it, and the integer
///   instances below do not satisfy it (`0i32.neg().neg() == i32::MAX`).
/// - Distributivity: `a.meet(b.join(c)) == a.meet(b).join(a.meet(c))`
```

**The direction `a ≤ ¬¬a` is the one the instances satisfy** (round 1 probed: `a ≤ ¬¬a` 0 failures; `¬¬a ≤ a` fails at `a ∈ {-3, 0, 3}`). If you find yourself writing `¬¬a ≤ a`, stop — that is the bug being fixed.

Also in `heyting.rs`, the paragraph `Heyting algebras generalize Boolean algebras. The key difference is that the law of excluded middle does not hold: `¬¬a ≠ a` in general.` — keep as is (it is correct and consistent with the corrected law).

In the `impl_heyting_for_ord!` macro's comment (`// For totally ordered sets: a → b = top if a ≤ b, else b`), extend to: `// For a total order with top/bottom = MAX/MIN: a → b = top if a ≤ b, else b. This is the right adjoint to meet (min): c ≤ (a→b) iff min(a,c) ≤ b — verify both cases.` (A `//` comment; the only non-doc-comment edit permitted, and it is a comment.)

## F5 — float caveat (P1) — one consistent block, on every float-bearing trait

**The caveat text (use verbatim; adapt the first sentence's trait name):**

```rust
/// # Floating-point instances (`f32`, `f64`) are approximate
///
/// IEEE 754 floats do not satisfy these laws exactly, and this crate
/// does not pretend they do. The instances are provided because they are
/// useful, with the following **documented exceptions**:
///
/// - **Overflow to infinity** breaks associativity and distributivity:
///   `(f64::MAX * 2.0) * 0.5` is `inf` while `f64::MAX * (2.0 * 0.5)` is
///   `f64::MAX`; `f64::MAX * (2.0 + -2.0)` is `0.0` while
///   `f64::MAX * 2.0 + f64::MAX * -2.0` is `NaN`.
/// - **`inf` and `NaN` have no inverse**: `f64::INFINITY.combine(f64::INFINITY.invert())`
///   is `NaN`, not `0.0`.
/// - **Subnormals** break the inverse law: the reciprocal of
///   `f64::from_bits(1)` is `inf`, so `x * x.reciprocal()` is not `1.0`.
/// - **Signed zero**: the identity law holds under `==` (`0.0 + -0.0 == 0.0`),
///   but the sign bit of `-0.0` is not preserved by addition.
///
/// For finite operands away from overflow, the laws hold to within
/// rounding. Code that needs exact associativity (e.g. parallel
/// reduction with bit-identical results) must not rely on these
/// instances. This mirrors `karpal-core`'s floating-point `Semigroup`
/// caveat; the additional failures here are multiplicative.
```

Insert this block (as a `# ` section under the existing law text) on: `Semiring`, `Ring`, `Field`, `Group`, `Module`, `VectorSpace` (the last inherits everything from `Module`/`Field`; a one-line `/// See the floating-point caveat on `Module` and `Field`.` suffices there). On `AbelianGroup` a one-line pointer to `Group`'s caveat suffices.

**Trait-specific additions (verbatim):**

- `Field`, appended to the caveat block:
  ```rust
  /// - **`div` is not `mul ∘ reciprocal`** on floats: it is native `/`.
  ///   For a subnormal `t = f64::from_bits(1)`, `t.div(t)` is `1.0`
  ///   (native) where `t.mul(t.reciprocal())` is `inf` — the reciprocal
  ///   overflows the intermediate. `reciprocal(0.0)` is `inf`; `0.0.div(0.0)`
  ///   is `NaN`.
  ```
- `Module`, appended: `/// - The scalar-action laws fail at overflow: `(f64::MAX.scale(2.0)).scale(0.5)` is `inf` while `f64::MAX.scale(1.0)` is `f64::MAX`. Tuple instances inherit these failures coordinatewise.`

## F6 — float Lattice caveat (P1) — on `Lattice`

Insert as a `# ` section on the `Lattice` trait doc:

```rust
/// # Floating-point instances (`f32`, `f64`) are approximate
///
/// `join` is `max` and `meet` is `min`. For operands that are **not
/// `NaN`**, all lattice laws hold. With `NaN` they do not, because IEEE
/// `max`/`min` return the non-`NaN` operand when exactly one side is
/// `NaN`:
///
/// - **Absorption fails**: `f64::NAN.join(f64::NAN.meet(1.0))` is `1.0`,
///   not `NaN` — the `NaN` operand is lost.
/// - `NaN.join(NaN)` is `NaN`, which is not `==` to itself, so even
///   idempotence is false under `==`.
///
/// The instances are kept because total-order lattices over non-`NaN`
/// floats are useful; do not rely on lattice laws when `NaN` may be
/// present. (`karpal-algebra` deliberately does not define a `NaN`-
/// ordering here; if you need one, wrap the float in a newtype with a
/// total order first.)
```

`BoundedLattice` gets a one-line pointer: `/// The floating-point caveat on `Lattice` applies to `f32`/`f64` here as well (`top()` is `MAX`, not `INFINITY`).` — **verify this claim**: check `impl BoundedLattice for f32/f64` (if it exists) for what `top()` returns; if floats don't implement `BoundedLattice`, drop the sentence and report.

## F9 — the 26 missing docs

Exact locations (from `RUSTDOCFLAGS='-W missing-docs' cargo doc -p karpal-algebra --no-deps`): `lib.rs:4` (crate-level), `lib.rs:9–18` (the ten `pub mod` lines), `lattice.rs:12–13`, `bounded_lattice.rs:12–13`, `semiring.rs:7–10`, `ring.rs:8,10`, `field.rs:8,10`, `group.rs:11,13`, `module.rs:15`.

- **Crate-level doc (`lib.rs`)** — must include: one paragraph on what the crate is (the algebraic hierarchy `Lattice → BoundedLattice → HeytingAlgebra`; `Semigroup → Monoid → Group → AbelianGroup`; `Semiring → Ring → Field`; `Module` over a `Ring`, `VectorSpace` over a `Field` — note `Semigroup`/`Monoid` come from `karpal-core`); a `# Numeric instances` section stating the **two policies in one place**: *integers wrap* (`wrapping_add`/`wrapping_mul`/`wrapping_neg` — the laws hold on the full domain, `i16::MIN.invert() == i16::MIN`) and *floats are approximate* (pointer to the per-trait caveats); a `# Features` section (`std` default; `alloc`; `no_std` with neither — all instances available in every configuration because none allocate); and the standard IA license line if the sibling crates' `lib.rs` carry one (check `karpal-core/src/lib.rs` and mirror).
- **Each `pub mod`** — a one-line `///` synopsis. These must be **true** (R6-2's lesson: `core`'s `invariant` synopsis said "inverse" after the method doc stopped requiring it). Suggested: `lattice` — "Join and meet."; `bounded_lattice` — "Lattices with `top` and `bottom`."; `heyting` — "Heyting algebras: bounded lattices with a right-adjoint implication."; `semiring` — "Two monoids with distributivity."; `ring` — "Semirings with additive inverses."; `field` — "Rings with multiplicative inverses."; `group` — "Monoids with inverses."; `abelian` — "Commutative groups."; `module` — "Abelian groups with a ring action."; `vector_space` — "Modules over a field."
- **Each trait method** — a one-line `///` stating what it returns and, for `invert`/`negate`/`reciprocal`/`div`, the integer/float behavior in one clause (`invert`: "Additive inverse. Integer instances wrap (`i16::MIN.invert() == i16::MIN`); float instances are approximate — see the trait caveat."). For `lattice.rs:12–13` (`join`/`meet`): "Least upper bound (`max` on ordered instances)." / "Greatest lower bound (`min` on ordered instances)."

## Verify-before-ship (mandatory, in a scratch copy under `/tmp`)

For each of the three numeric claims that appear in the new docs, **run the exact expression and confirm the output matches the doc's stated value** — a doc that asserts `X == Y` where the code gives `Z` is the P1 this unit exists to prevent:

1. `(f64::MAX * 2.0) * 0.5` → doc says `inf`; `f64::MAX * (2.0 * 0.5)` → `f64::MAX`.
2. `f64::MAX * (2.0 + -2.0)` → `0.0`; `f64::MAX * 2.0 + f64::MAX * -2.0` → `NaN`.
3. `f64::INFINITY.combine(f64::INFINITY.invert())` → `NaN`. `f64::from_bits(1).div(f64::from_bits(1))` → `1.0`. `f64::from_bits(1).mul(f64::from_bits(1).reciprocal())` → `inf`.
4. `f64::NAN.join(f64::NAN.meet(1.0))` → `1.0`. `0i32.neg().neg()` → `i32::MAX`. `i16::MIN.invert()` → `i16::MIN`.
5. `(f64::MAX.scale(2.0)).scale(0.5)` → `inf`; `f64::MAX.scale(1.0)` → `f64::MAX`.

Use a scratch crate depending on `karpal-algebra` by path (the traits: `Semiring`, `Group`, `Field`, `Lattice`, `Module`, `HeytingAlgebra`, `BoundedLattice` from `karpal_algebra`). **Report each expression's actual output next to the doc's claim.** If any disagree, STOP — do not ship the doc; report the disagreement.

## Constraints

- Doc comments only (plus the one `//` comment extension in `heyting.rs`'s macro). `git diff karpal-algebra/src | grep '^[+-]' | grep -vE '^(\+\+\+|---)' | grep -vE '^[+-]\s*(///|//!|$)'` must show only that one `//` line pair.
- No test changes. No `git` commands.
- `cargo fmt -p karpal-algebra -- --check` must pass (doc comments are not reformatted, but check anyway).

## Completion (filtered)

```bash
RUSTDOCFLAGS='-W missing-docs' cargo doc -p karpal-algebra --no-deps 2>&1 | grep -cE 'warning: missing documentation'   # expect 0
RUSTDOCFLAGS='-D warnings -D missing-docs' cargo doc -p karpal-algebra --no-deps >/dev/null 2>&1; echo "exit=$?"    # expect 0
cargo test -p karpal-algebra 2>&1 | grep -E '^test result' | head -1 | grep -oE '[0-9]+ passed; [0-9]+ failed'    # expect 72; 0
cargo fmt -p karpal-algebra -- --check && echo FMT-OK
grep -c '¬¬a ≤ a' karpal-algebra/src/heyting.rs   # expect 0 occurrences of the bare false law (it may appear ONLY inside the sentence explaining it is NOT required)
```

## Out of scope

F8 (proptest edges — unit 3), F10 (bool_assert clippy — unit 3). Any code. Any test.

## Report

Files touched; the **verify-before-ship table** (expression → actual → doc claim → ✓/✗); missing-doc count before/after; whether floats implement `BoundedLattice` (and what the doc says about it); any ambiguity and how you resolved it.
