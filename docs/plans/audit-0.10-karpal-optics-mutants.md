# Mutation record — `karpal-optics`, unit 2 (tests that would notice)

**Crate 5 of the 0.10 audit · PR #189 · unit 2** — measured against the unit-2
test suite (`karpal-optics/src/*.rs`, test modules only), branch
`chore/audit-karpal-optics`, base HEAD `78bfa80`.

This file records, for the reviewers: the three unlawful fixtures unit 1
introduced (§1b) and the four F13 fixtures they replace, the assertion rate of
**every** proptest law in the crate (F12), the exhaustive corner enumerations,
the law→instance→violator matrix (F5/R1-19), and the full mutation table
(F11 + the r1/r2 survivors). **No survivor and no surviving control: all 17
compilable mutants and both controls are killed 3/3.**

---

## 1. Harness

```sh
git worktree add --detach /tmp/karpal-optics-mut2/scratch HEAD   # no branch touched
# base = HEAD + the unit-2 test modules; reset by copying base/*.rs back
CARGO_TARGET_DIR=/tmp/karpal-optics-mut2/target \
  cargo test -p karpal-optics --lib                              # the kill run
```

* Every mutant is an **exact replacement** with `count(anchor) == 1` asserted
  before the write; an anchor that does not match exactly once is reported as
  "not applied" and is **not** a result. All 18 applied (the harness asserts the
  match count, so this is measured, not assumed).
* Each mutant is **compiled** (`--no-run`, separately) and then run **3×**;
  `karpal-optics/proptest-regressions/` is deleted before every run and no
  `proptest-regressions/` directory is left behind (verified with `find`).
* The crate's own tests are the whole suite here — no external mutation tool.
* Mitants M10–M14 are *relatives*: the literal forms are ill-typed (§7). The
  substitute edits add the minimal bounds that make the described behaviour
  expressible, and the mutant-specific test-support derives they need are listed
  with them.

---

## 2. Fixtures: lawful instances replace unlawful ones

### 2.1 §1b — the three capturing fixtures **unit 1** introduced (found while verifying unit 4)

These three were introduced by the audit itself (unit-1 plan, "a callback may
capture run-time data"). They were only ever used for behaviour assertions,
which is exactly how they slipped past the law tests. Each is replaced by a
lawful fixture **and** a law test over both run-time choices.

| Fixture (unit 1) | Why it was not an instance | Replacement | Law test |
|---|---|---|---|
| `lens.rs` `index_lens(index)` on `Vec<i32>` (`v[index]`) | panics for `index >= len`; the getter is not total, so it is not a lens on `Vec<i32>` | `chosen_field_lens(first: bool) -> SimpleLens<Pair, i32>` on `struct Pair { a: i32, b: i32 }` (getter reads `a`/`b`, setter replaces the chosen field) | `capturing_lens_satisfies_the_laws` (GetPut, PutGet, PutPut; `first in any::<bool>()`) |
| `prism.rs` `big_circle_prism(min_radius)` (`Circle(r) if r >= min`) | its builder `Circle` never matches for `r < min`, so `preview(review(r)) = None != Some(r)` — law 1 (ReviewPreview) fails | `chosen_variant_prism(first: bool) -> SimplePrism<Either, i32>` on `enum Either { L(i32), R(i32) }` (the variant prism for the run-time-chosen variant; `Err(s)` residual is `s` itself) | `capturing_prism_satisfies_the_laws` (ReviewPreview, PreviewReview, **failure preservation**) |
| `iso.rs` capturing offset iso (`*n + offset` / `n - offset`) | overflows at the `i32` bounds: `get`/`review` are not total | `offset_iso(offset)` with `wrapping_add` / `wrapping_sub` (a genuine bijection for every captured offset, `i32::MIN` included) | `capturing_iso_satisfies_the_laws` over `any::<i32>()` **and** every captured `offset in any::<i32>()` |

Behaviour assertions were kept: `lens_captures_runtime_data`,
`prism_captures_runtime_data`, `iso_captures_runtime_data`.

The `Lens` doc example that carried the same false claim ("a lens may capture
run-time data") was corrected in `9342933` — the same commit that fixed
`README.md`; no `Lens` law or doc comment is touched by this unit.

### 2.2 F13 — four fixtures named "iso" that were not isomorphisms

| Deleted | Why not an isomorphism | Used where | Replaced by |
|---|---|---|---|
| `string_bytes_iso` (`String ↔ Vec<u8>`) | backward `unwrap`s `from_utf8` — partial, so neither roundtrip law is total | the *only* instance the Iso laws ran on (`iso.rs`), and `lens_then_accepts_iso_inner` | `chars_iso()` (`String ↔ Vec<char>`, exact), `swap_iso<A, B>()` |
| `celsius_fahrenheit_iso` | `review(get(0.1)) = 0.09999999999999984` — law 1 false | all `iso_to_*` behaviour tests, `iso_to_fold`, `iso_to_setter` | `offset_iso(7)` / `chars_iso()` (exact integer/char arithmetic) |
| `i32 ↔ f64` in `getter.rs` (`as`, both ways) | `review(3.14) = 3`, so `get(review(a)) != a` | `getter_from_iso` | `succ_iso()` on `u8`, exact assertions |
| `i32 ↔ f64` in `review.rs` (`as`, both ways) | same violation | `review_from_iso` | `chars_iso()`, exact assertions |

`Shape::Circle(f64)` in `prism.rs` became `Shape { Circle(i64), Rectangle(i64, i64) }`:
every law it instantiates is an **equation**, and no `f64` fixture can be exact.
Behaviour tests kept exact integer values instead. `Point { x: f64, y: f64 }` in
`getter.rs` still reads `y` (`getter_get` asserts it), so no dead field remains —
`clippy -D warnings` is clean.

New lawful iso fixtures: `swap_iso` (polymorphic `(A,B) ↔ (B,A)`), `chars_iso`
(`String ↔ Vec<char>`), `succ_iso` (`u8` wrapping successor), `offset_iso`
(capturing, wrapping), `neg_iso` (`i32` wrapping negation), `wrapping_succ_iso`
(`i64`, for the prism composition).

---

## 3. Assertion rate (F12) — every proptest law, before → after

Probe: one `#[test] #[ignore] fn law_assertion_rate_report` per test module
(six modules: `iso`, `lens`, `prism`, `setter`, `fold`, `traversal`; 29 laws total), each driving the real
strategy through a `TestRunner` at **4096 cases** with counters and printing
`asserted/cases`.

```sh
cargo test -p karpal-optics --lib -- --ignored law_assertion_rate_report --nocapture
```

| Law | Before | After |
|---|---|---|
| `law_roundtrip_forward_backward` (iso) | **11.2 %** (459/4096 — the `if let Ok(s) = String::from_utf8` skip; F12 measured 9.8–13.3 %) | **100.0 %** (4096/4096, no skip; `"[a-zA-Z0-9]{0,24}"`) |
| `law_roundtrip_backward_forward` (iso) | 100 % (but on an *unlawful* iso — §2.2) | **100.0 %**, now over `vec(any::<char>(), 0..24)` (non-ASCII included) |
| `law_roundtrip_succ`, `law_roundtrip_swap`, `capturing_iso_satisfies_the_laws` | — (new) | 100.0 % each |
| `law_get_put_name`, `law_put_get_name`, `law_put_put_name` | — (new; `[a-z]{0,12}`) | 100.0 % each |
| `law_get_put_age`, `law_put_get_age`, `law_put_put_age` | 100 % but generator `0u32..1000` — no boundary ever probed (r1 survivors `age-fixture-clamp-1001`, `age-fixture-mod-1000` lived here) | 100.0 %, generator `any::<u32>()` (full range) |
| `capturing_lens_satisfies_the_laws` | — (new) | 100.0 % |
| `composed_law_get_put`, `composed_law_put_get`, `composed_law_put_put` | 100 %, generator `0u32..1000` | 100.0 %, `any::<u32>()` |
| `law_review_preview`, `law_preview_review`, `law_over_identity_circle`, `law_over_identity_rect`, `law_failure_preservation` | 100 %, but over `f64` (an equality assertion on floats) | 100.0 %, over `any::<i64>()` |
| `capturing_prism_satisfies_the_laws` | — (new) | 100.0 % |
| `law_setter_composition` | 100 % | 100.0 % |
| `law_setter_identity_composed`, `law_setter_composition_composed` | — (new) | 100.0 % |
| `law_fold_map_morphism_i32`, `law_fold_map_morphism_composed_fold` | — (new) | 100.0 % |
| `law_identity`, `law_composition`, `coherence_flat` (traversal) | — (new) | 100.0 % |

Every law now asserts in **every** generated case; the only conditional left in
a law body is `if let Some(a) = preview(&s)` in `law_preview_review` and
`capturing_prism_satisfies_the_laws`, which is the law's own premise (the
assertion is *inside* the premise, and the probe counts the case as asserted —
the premise holds for the generated shapes in both branches, exercised
exhaustively in §4).

---

## 4. Exhaustive corner enumeration (small domains)

| Fixture | Enumeration | Time (debug, incl. cargo) |
|---|---|---|
| `iso.rs` `succ_iso` (u8) | all 256 sources, both roundtrip laws; plus `offset_iso` at `{i32::MIN, MIN+1, -1, 0, 1, MAX-1, MAX}` for offsets `{0, ±1, MAX, MIN}` | 56 ms |
| `prism.rs` `chosen_variant_prism` over `Either<u8>` | for **both** run-time choices: ReviewPreview over all 256 replacements; PreviewReview and `set` over the 256 *matched* sources × 256 replacements; failure preservation and `set` over the 256 *unmatched* sources × **six** replacements (`{0, 1, 127, 128, 254, 255}` — a corner set, not the full 256) | 59 ms |
| `lens.rs` `first_byte_lens` over `BytePair { u8, u8 }` | GetPut over all 65 536 sources; PutGet over all 65 536 sources × 256 replacements (16.7 M); PutPut over the 256 sources with `second = 0` × all 256 first writes × all 256 second writes (16.7 M) — the full `256²` second-write set was affordable, so **no corner-set reduction was used** | 457 ms |
| `traversal.rs` `byte_slice_traversal` (over `Vec<u8>`) | 256 one-element sources: identity once per source; × 256 replacements `b`: enumeration, `over` to a constant, `set`, and composition of `+b` with the second map **`×3`** (both wrapping) — one second map, not a set | 89 ms |

---

## 5. Laws → instances → teeth

Every law documented on a type is property-tested on **≥ 2 lawful instances**
(different source types), and each has a `mod law_teeth` violator whose failure
is asserted (the law expression is evaluated and shown false; the coherence law
uses `#[should_panic]` on the harness).

| Law | Instances (all property-tested) | One-law-only violator |
|---|---|---|
| `Lens` GetPut | `Person.name`, `Person.age`, `Pair` (`chosen_field_lens`), composed `Company→ceo→age`, exhaustive `BytePair` | ✅ `Hidden` whose setter zeroes a field the getter does not read (`get_put_violator_is_caught`) — PutGet and PutPut hold |
| `Lens` PutGet | same | ✅ clamping setter `a.clamp(-100, 100)` (`put_get_violator_is_caught`) — GetPut and PutPut hold, PutGet fails at 101 |
| `Lens` PutPut | same | ✅ `Counted`: the setter bumps a counter field only when the focus changes (`put_put_violator_is_caught`) — GetPut and PutGet hold, two writes ≠ one |
| `Prism` ReviewPreview | `Shape` (i64), `Either` (capturing), exhaustive `ByteEither` | ✅ a prism that never matches (`review_preview_violator_is_caught`) — law 2 vacuous, law 3 holds |
| `Prism` PreviewReview | same | ✅ a matcher that accepts both variants with a builder that constructs one (`preview_review_violator_is_caught`) — law 1 holds, law 3 vacuous |
| `Prism` failure preservation | same | ✅ `|s| s.ok_or(Some(99))` (`failure_preservation_violator_is_caught`) — laws 1–2 hold, `over(None, id) = Some(99)` |
| `Iso` roundtrip (both directions) | `chars_iso`, `succ_iso`, `swap_iso`, `offset_iso` (capturing), exhaustive u8 | ⚠️ **no one-law-only violator exists for a total iso**: the two equations are converses, so breaking one at `n` breaks the other at its pre-image (stated and asserted in `the_two_roundtrip_laws_are_converses`). `roundtrip_violator_is_caught` shows both failing |
| `Setter` identity + composition | `point_x_setter` (existing), three-deep composed setter | ✅ the doc's own `|s, f| s + 2 * (f(s) - s)` (`composition_violator_is_caught`) — identity holds, composition fails (95 vs 77) |
| `Traversal` identity | `vec_each_traversal`, nested/2-/3-deep composites, `Lens`/`Prism`/`Iso` traversals | ✅ sort+dedup normalization (`identity_violator_is_caught`) — composition holds (depends only on the support), `over([2,1], id) = [1,2]` |
| `Traversal` composition | same | ✅ callback applied twice (`composition_violator_is_caught`) — identity holds, composition fails |
| `Traversal` coherence | all of the above plus the affine `Lens ∘ Prism` (2-deep) and `Traversal ∘ Lens ∘ Prism` (3-deep) composites, via `assert_get_all_matches_modify_all` + `assert_result_depends_only_on_foci`; order through `ForgetF<String>` | ✅ `incoherent_traversal()` (empty `get_all`, mapping `modify_all`): laws 1–2 hold, the harness panics (`incoherent_traversal_is_rejected_by_the_harness`, `#[should_panic(expected = "right: []")]`) |
| `Fold` `fold_map` morphism | `vec_fold` (i32) and the composed fold (i32) | ⚠️ **the law is a theorem for lawful monoids**, so the only violator is on the monoid side: `BadMonoid` (`a * b + 1`) makes LHS 191 ≠ RHS 791 (`fold_map_morphism_violator_is_caught`). See §8.1 — the *documented* equation is false for non-commutative monoids |
| `then` associativity / identity (all 8 families) | existing per-family associativity tests; `Getter` identity added (`getter_then_identity_is_neutral`) | — (associativity is not in the plan's teeth list) |

`Getter`/`Review` document no laws beyond purity/totality and composition, so
they have instances but no law-tooth of their own; the `Getter::then` *order*
violation (dropping the outer getter) is caught
(`law_teeth::then_dropping_the_outer_getter_is_caught`).

---

## 6. Mutation table

`--lib` suite: 175 passing tests + 6 ignored measurement probes. `compiles` = measured with
`cargo test --lib --no-run`; `runs` = 3 full `--lib` runs. **Killed 3/3 = the
named tests failed in all three runs.**

| id | mutant (type-correct) | applied (anchor) | compiles | runs | killed by |
|---|---|---|---|---|---|
| **M1** | `Fold::then` drops the inner enumeration (`.take(0)`) | y — `fold_fn: Arc::new(move \|s: &S\| {` body | y | 3/3 | `fold_then_preserves_outer_then_inner_order`, `fold_then_fold_two_deep`, `fold_then_fold_three_deep`, `fold_then_accepts_getter_to_fold`, `fold_map_on_composed_fold`, `fold_any_all_find_on_composed_folds` |
| **M2** | `Fold::fold_map` returns `R::empty()` | y — `(self.fold_fn)(s) … .fold(R::empty(), …)` | y | 3/3 | `fold_map_sum`, `fold_map_string`, `fold_map_on_composed_fold`, `fold_map_morphism_needs_a_commutative_monoid` |
| **M3** | `Iso::to_fold` reader → empty | y — `Fold::from_parts(Arc::new(move \|s: &S\| vec![(fwd)(s)]))` | y | 3/3 | `iso_to_fold` |
| **M4** | `Iso::to_traversal` reader → empty | y — `Arc::new(move \|s: &S\| vec![(fwd)(s)]),` (Traversal impl) | y | 3/3 | `iso_to_traversal_single_focus`, `traversal_from_iso`, `coherence_iso_traversal` |
| **M5** | `Prism::to_fold` drops the matched focus | y — `Ok(a) => vec![a],` in `From<Prism> for Fold` | y | 3/3 | `prism_to_fold_match_and_non_match` |
| **M6** | `Traversal::set`: constant callback panics | y — `(self.modify_all)(s, &\|_\| b.clone())` | y | 3/3 | `traversal_set`, `traversal_set_on_composed_traversal`, `exhaustive_u8_traversal_laws` |
| **M7** | `Iso::to_setter` modify always panics | y — `Setter::from_parts(Arc::new(move \|s: S, f: …\| { (bwd)(f((fwd)(&s))) }))` | y | 3/3 | `iso_to_setter` |
| **M8** | `Lens` fixture setter clamps `1001 → 1000` (calls `.min(1000)`) | y — `person_age_lens` setter | y | 3/3 | `law_get_put_age`, `law_put_get_age`, `composed_law_get_put`, `composed_law_put_get` |
| **M9** | `Lens` fixture setter stores `age % 1000` | y — `person_age_lens` setter | y | 3/3 | `law_get_put_age`, `law_put_get_age`, `composed_law_get_put`, `composed_law_put_get` |
| **M10′** | `Getter::then` replaces the outer getter with `A::default()` (**`A: Default` added**; substitutes for the ill-typed literal of §7) | y — `get: Arc::new(move \|s: &S\| (inner_get)(&(outer_get)(s)))` | y | 3/3 | `getter_composition`, `getter_three_deep_composition`, `getter_then_accepts_lens_to_getter_inner`, `getter_then_composes_in_order`, `getter_then_identity_is_neutral`, `law_teeth::then_dropping_the_outer_getter_is_caught` |
| **M11′** | `Setter::then` drops the callback and feeds `Y::default()` to the inner modify (**`Y: Default` added**; "applies only the outer modify") | y — `modify: Arc::new(move \|s: S, f: …\|` body | y | 3/3 | `setter_then_setter_two_deep`, `setter_then_setter_three_deep`, `setter_then_accepts_lens_to_setter`, `law_setter_identity_composed` |
| **M12′** | `Prism::then` builder **drops the inner build**, applying only the outer build to `B::default()` (**`B: Default` added**) | y — `build: Arc::new(move \|b: Y\| (outer_build)((inner_build)(b)))` | y | 3/3 | `prism_then_prism_two_deep`, `prism_then_prism_three_deep`, `prism_then_accepts_iso_inner` |
| **M13′** | `Iso::then` forward **drops the inner forward**, returning `X::default()` (**`X: Default` added**) | y — `forward: Arc::new(move \|s: &S\| (inner_forward)(&(outer_forward)(s)))` | y | 3/3 | `iso_then_iso_two_deep`, `iso_then_iso_three_deep` |
| **M14-literal** | `Iso::to_prism` matcher always `Err(s)` | y | **n** | — | **not a result** — `E0308 expected type parameter 'T', found type parameter 'S'` (§7) |
| **M14′** | `Iso::to_prism` **builder drops the focus**, returning `backward(B::default())` (**`B: 'static + Default, T: 'static` added**) | y — `Prism::from_parts(Arc::new(move \|s: S\| Ok((fwd)(&s))), iso.backward)` | y | 3/3 | `iso_to_prism_review_preview`, `iso_to_prism_matches_everything`, `iso_to_prism_over_matches_lens`, `prism_then_accepts_iso_inner` |
| **M15** | `Traversal::then` `get_all` enumerates the outer foci **reversed** (swapped order) | y — `get_all: Arc::new(move \|s: &S\| {` body | y | 3/3 | `traversal_composition`, `traversal_three_deep_composition`, `traversal_then_accepts_lens_inner`, `traversal_then_accepts_prism_inner`, `coherence_nested_traversals` |
| **C1** (control) | age fixture getter is `age.wrapping_add(1)` | y | y | 3/3 | `law_get_put_age`, `law_put_get_age`, `lens_over`, `lens_transform_fnp`, `composed_over`, `composed_law_get_put`, `composed_law_put_get` |
| **C2** (control) | `Traversal::then` drops the inner enumeration (`.take(0)` in `get_all`) | y | y | 3/3 | `traversal_composition`, `traversal_three_deep_composition`, `traversal_then_accepts_lens_inner`, `traversal_then_accepts_prism_inner`, `coherence_nested_traversals`, `coherence_affine_composites`, `cross_family_lens_to_traversal_then_prism` |

**Survivors: none.** M8/M9 — the r1 `age-fixture-clamp-1001` /
`age-fixture-mod-1000` class — are killed by the full-range `u32` lens laws (the
pre-unit fixture generated `0..1000`, so neither boundary was reachable).

Mutant-specific test-support edits (all inside `#[cfg(test)]`, none in shipped
code): M10′ adds `Default` to the test-only `Point`/`Line`/`Page`; M11′ adds it
to `Inner`/`Middle`; M12′ adds it to the test-only `Leaf`/`Middle` enums (with
`#[default] Nil`).

---

## 7. Mutants that are ill-typed as written (with rustc's words)

**M14 (`Iso::to_prism` matcher always `Err`)** — `From<Iso<S,T,A,B>> for Prism<S,T,A,B>`
has no `T`-valued term, so "never matches" cannot be written for `T ≠ S`:

```
error[E0308]: mismatched types
   --> karpal-optics/src/iso.rs:273:52
273 |         Prism::from_parts(Arc::new(move |s: S| Err(s)), iso.backward)
    |                                                --- ^ expected type parameter `T`, found type parameter `S`
```

Substitute **M14′** (§6) — the same *observable*: the prism's construction path
stops using the focus it was given. Killed by the `to_prism` law tests.

**M10, M12, M13 as literally stated are also ill-typed**, for one reason: the
term being removed is the *only* term of the needed output type.

* M10 `Getter::then` → `|s| inner_get(s)`: `inner_get: &A -> B`, so this is
  `&S -> B` only if `S = A`.
* M12 `Prism::then`'s builder applying only the outer build: `outer_build: B -> T`
  and the closure receives `Y` — there is no `Y -> B` coercion except the inner
  builder that the mutation removes.
* M13 `Iso::then`'s forward applying only the outer forward: `outer_forward`
  yields `A`, the closure must yield `X`.

The substitutes in §6 add the one bound (`A: Default`, `Y: Default`,
`B: Default`, `X: Default`) that supplies the missing term, and each is killed.

---

## 8. Defects this unit found (for the next unit / the reviewer)

### 8.1 P1 — `Fold::fold_map`'s documented law is false for non-commutative monoids

`fold.rs` states: "`fold_map` … is a monoid morphism in the mapped function:
`fold_map(&s, |a| f(a).combine(g(a))) == fold_map(&s, f).combine(fold_map(&s, g))`
for a lawful `Monoid`." With `String` (a lawful `Monoid`) over `[1, 2]`,
`f = |x| format!("<{x}>")`, `g = |x| format!("[{x}]")`:

* LHS `= "<1>[1]<2>[2]"` (per-focus interleaving),
* RHS `= "<1><2>[1][2]"` (all `f`s, then all `g`s).

They are equal only for a **commutative** monoid. The law needs the caveat, or
the structure-level statement
`fold_map(s ++ t, f) == fold_map(s, f) ++ fold_map(t, f)`.
Enforced by `fold_map_morphism_needs_a_commutative_monoid`; the property tests
instantiate the equation on `i32` (additive, commutative) only. **No doc comment
was changed** (out of scope for this unit) — reported for a docs unit.

### 8.2 The three capturing fixtures were unlawful, and only behaviour-tested

Fixed here (§2.1). The generalisable lesson: a "captures run-time data" fixture
must be instantiated as a *family* parameterised by the captured value, and the
family must be law-tested at both ends — which is what the three replacements
now do.

### 8.3 `f64` fixtures cannot instantiate an equality law

F13's `i32 ↔ f64` "isos" and the `Shape::Circle(f64)` law tests illustrate it:
`review(3.14) == 3` and `review(get(0.1)) != 0.1` are arithmetic facts, not
bugs. All law-asserting fixtures now use exact types (`i64`, `u8`, `i32`,
`char`); `f64` survives only in behaviour tests.

---

## 9. Gates (unit 2)

| Gate | Result |
|---|---|
| `cargo fmt --all --check` | clean |
| `cargo clippy -p karpal-optics --all-targets --all-features -- -D warnings` | 0 errors |
| `cargo test -p karpal-optics` | **213** passed (175 lib + 16 book guard + 22 doctests), 0 failed, 6 ignored (the probes) |
| `cargo test -p karpal-optics --doc` | 22 passed |
| `PROPTEST_CASES=4096 cargo test -p karpal-optics` | 213 passed (0.43 s lib) |
| `cargo test -p karpal-std` | 9 passed |
| `cargo test --workspace` | 1585 passed, 0 failed |
| `cargo test -p karpal-discovery --features lonis` | 150 passed |
| `proptest-regressions/` | none present (cleared between runs) |

---

## 10. Orchestrator verification of unit 2 (2026-12-10) — independent mutants, and the Fold law corrected

Not adopted from the report: re-measured. Non-test code byte-identical to `HEAD` in all eight files; the guard, `src/lib.rs` and `book-examples.md` untouched; the unlawful fixtures gone; every gate in §9 re-run and green.

### 10.1 Eight mutants chosen by the orchestrator, none from §6

The §6 table covers `Fold::then`, `fold_map`, and the `to_fold`/`to_traversal` of `Iso` and `Prism`. It does not cover the `to_fold` of `Lens` and `Getter`, the three derived `Fold` queries, `length`, or a silent truncation of a traversal. Detached worktree at `HEAD` + unit 2's test modules; exact replace with `count == 1`; `cargo test -p karpal-optics --lib`.

| id | Mutation | compiles | failed | killed by (first) |
|---|---|---|---|---|
| N1 | `From<Lens> for Fold` enumerates nothing | y | 1 | `fold_from_lens` |
| N2 | `From<Getter> for Fold` enumerates nothing | y | 3 | `fold_from_getter`, `getter_to_fold`, … |
| N3 | `Fold::any` = "non-empty" | y | 2 | `fold_any`, `fold_any_all_find_on_composed_folds` |
| N4 | `Fold::all` = `true` | y | 2 | `fold_all`, … |
| N5 | `Fold::find` = first element | y | 3 | `fold_find`, … |
| N6 | `Traversal::get_all` drops the last focus (empty stays empty) | y | 18 | — |
| N7 | `Fold::length` = `len − 1` | y | 5 | `fold_length`, … |
| N8 | `Fold::fold_map` skips the first focus | y | 11 | `law_fold_map_is_the_left_fold_of_get_all` ×7, … |
| N9 | `Fold::fold_map` combines right-to-left | y | 8 | `law_fold_map_is_the_left_fold_of_get_all` ×5, … |

**No survivor.** N1 is killed by a single test — thin, but alive. N9's two passing enumeration-law instances are the single-focus edges (`Lens`, `Prism`), which cannot see order; the five multi-focus instances do.

Not results, recorded so nobody re-runs them: `fold_map … .combine(R::empty())` is an **equivalent mutant** (`x ⊕ e == x` for a lawful monoid) — unkillable, rightly. Two mutants of mine were no-ops by construction (`.chain(None)`, `.take(usize::MAX)`); they say nothing about the tests.

### 10.2 The Fold law — §8.1 was right, and the first correction was wrong too

§8.1 is confirmed: the `Laws` block of `fold.rs` (and both books, verbatim) stated `fold_map(&s, |a| f(a).combine(g(a))) == fold_map(&s, f).combine(fold_map(&s, g))` **unconditionally**, which is false for every non-commutative monoid (with foci `[1, 2]`, `f = [e, x]`, `g = [y, e]`: left `y·x`, right `x·y`). Provenance: the equation was prescribed verbatim in the unit-1 **plan** (`2026-12-10-audit-optics-unit1-uniform-optics.md:259–260`), copied by unit 1 into `fold.rs` (`b9d3de7`), copied by unit 4 into both books (`500c063`). A third instance of one failure mode in this crate — the orchestrator's plan prose becoming a false law statement.

The orchestrator's first repair replaced it with the unconditional **homomorphism** law, `h(fold_map(&s, f)) == fold_map(&s, |a| h(f(a)))`, and added three tests for it. Mutation then showed those tests have **no teeth**: N8 and N9 leave all three passing (0/3). That is not a test bug — *any* implementation that folds `f` over *some* list in *some* positional pattern respects every monoid homomorphism. No type-correct generic mutant can violate the homomorphism law; it is a true statement with the role of a *necessary condition*, not a testable law.

The law with content is the one the old sentence's word "its" was silently carrying: **`fold_map` folds exactly `get_all`'s enumeration, from the left.** In the `Vec<A>` monoid — the free monoid on the foci, whose concatenation is not commutative — that is one equation, `fold_map(&s, |a| vec![a]) == get_all(&s)`, and it pins the foci *and* the order at once. Nothing asserted it as a law before (one example, `"123"`, pinned one instance). It is now:

- stated as law 1 in `fold.rs`, EN and JA (the homomorphism fact is law 2, labelled as what transfers law 1 from `Vec<A>` to every `R`; the pointwise split is a corollary with its commutativity hypothesis, and the counterexample follows it);
- asserted on **seven instances** — direct, nested, two-deep, three-deep, through the `Lens`, `Prism` and `Traversal` edges — and it kills N8 (7/7) and N9 (5/7);
- still asserted in its homomorphism form by three tests on non-commutative monoids (`String`, `Vec<char>`), kept because the written equation must be instantiated, and recorded here as having no positional teeth.

A `Fold` holds one callback, so law 1 cannot be violated by a *user-constructed* fold — only by the implementation of `fold_map`. Its tooth is mutation, which is what N8/N9 are.

### 10.3 Gates after unit 2 + §10.2 (orchestrator's tree)

| Gate | Result |
|---|---|
| `cargo fmt --all --check` | clean |
| clippy `-D warnings` (karpal-optics, karpal-std) | 0 |
| rustdoc `-D warnings -D missing-docs` | 0 |
| `cargo test -p karpal-optics` | **223** (185 lib + 16 guard + 22 doctests; unit 2 delivered 213) |
| `PROPTEST_CASES=4096` lib | 185 |
| `cargo test --workspace` | **1,595** |
| `cargo test -p karpal-discovery --features lonis` | 150 |
| mdBook EN + JA | exit 0 |
| book law block = code law block | 32/32 equations present in each language |

### 10.4 The third traversal law was still not a law — found by attacking the `c2f9d5b` rewrite

After §10.2 every `Laws` block was re-derived. `Traversal` law 3's sentence ("the result of `over(s, k)` depends on `s` only through the values `k` returns for the foci") was false — it depends on `s` through the residual too — and was rewritten in `c2f9d5b` to: *applies `k` to exactly the foci `get_all(&s)` enumerates … and, for a fixed `s`, depends on `k` only through `k`'s values at those foci.* That text matches what the harness checks. **Both were insufficient**, and a five-line probe shows it:

```rust
// calls k on every focus, in order, once each — then returns the source UNCHANGED
Traversal::new(|v: &Vec<i32>| v.clone(), |v: Vec<i32>, k: &dyn Fn(i32) -> i32| { v.iter().for_each(|a| { k(*a); }); v })
```

It passes law 1, law 2, locality (it does not depend on `k` at all) and the "which values is `k` called on" probe — **and its `set` is a no-op**: `get_all(over(s, +1))` is `[1, 2, 3]`, not `[2, 3, 4]`. So the law this audit said was missing in round 1 (F4) and then "added" admitted a traversal that never updates. The equation that rules it out was asserted **nowhere** in the crate:

- **(a) update coherence:** `get_all(&trav.over(s, k)) == get_all(&s).into_iter().map(k).collect::<Vec<_>>()`.
- **(b) locality:** for fixed `s`, `k =₍foci₎ k' ⟹ over(s, k) == over(s, k')`.

They are independent. (a)-without-(b): a traversal on `(a, [x, y])` that enumerates `a` only and whose `over` also maps `k` over the table (`table.map(f).map(g)` is `table.map(g ∘ f)`, so law 2 survives) — compiled as `residual_mapping_traversal_passes_laws_1_2_and_update_coherence`. *(Round 2, R2-5: the witness first recorded here was `over(s, k) = (k(a), if k(0) > 5 {'z'} else {c})` for `s = (i32, char)`. It does not isolate (b) — it fails law 2 as well: `+10` sets the residual to `'z'`, `−10` keeps it, and the identity composite restores `'a'`. A residual merely **set** from `k` at a non-focus value never works for this role, because the second pass of law 2 sees the residual the first pass changed.)* (b)-without-(a): the probe above. And **"calls `k` on exactly the foci" is not a law**: under pure callbacks a lawful traversal may call `k` anywhere; it stays in the harness as a stronger probe of the crate's own fixtures, re-labelled as such.

Changes: law 3 is now the two equations (code, EN, JA) with the independence paragraph; the harness gains `assert_over_updates_the_foci` (k = `const a0`), paired with the locality check at all nine call sites; two new tests — `do_nothing_traversal_passes_everything_but_update_coherence` and `…_is_rejected_by_update_coherence` (`should_panic`). The `Traversing::wander` doc in `karpal-profunctor` already says "the foci that `modify_all(s, k)` **updates**" — correct, untouched.

Gates: `karpal-optics` **225** (187 lib + 16 guard + 22 doctests), workspace **1,597**, discovery+lonis 150, clippy 0 (one `doc_overindented_list_items` in the new law text, fixed), rustdoc 0, fmt clean, mdBook EN+JA 0.

---

## 11. Round 2 (2026-12-11) — the orchestrator's own evidence, re-derived after the reviewer broke it

The round-2 reviewer report is on PR #189 (verbatim). Four of its thirteen findings were defects in
things this record or the crate docs called fixed. Each was reproduced before it was adopted.

### 11.1 Witnesses that isolated nothing (R2-5) — replaced, and each new one law-tested

| Claimed | What it actually did | Replaced by (compiled) |
|---|---|---|
| "Totality makes the two inverse laws inseparable" (`iso.rs`) | false | `SimpleIso<(), bool>` (law 1 only) and `SimpleIso<bool, ()>` (law 2 only) — `the_two_roundtrip_laws_are_independent` |
| "PutGet-only" clamp lens | also failed GetPut above the clamp | ~~doubles-getter / halves-setter~~ — **not total either** (round 3, R3-2): `s * 2` overflows in GetPut at `i32::MAX`, and the PutPut argument written for it was false. Replaced by a setter that ignores the replacement: total on all of `i32`, GetPut and PutPut hold, PutGet fails for any other replacement — `put_get_violator_is_caught` (see §12.1) |
| "GetPut-only" lens on a struct | correct, under-asserted | now asserts the positive case too (GetPut holds when the hidden field is zero) and laws 2–3 over a range — `get_put_violator_is_caught` |
| §10.4's "(a)-without-(b)" traversal: residual *set* from `k(0)` | **fails law 2 as well** — `+10` sets the residual to `'z'`, `−10` keeps it, the identity composite restores `'a'` (the reviewer's reproduction) | a traversal on `(a, [x, y])` enumerating `a` only whose `over` maps `k` over the table: `table.map(f).map(g)` is `table.map(g ∘ f)`, so 1, 2 and (a) hold and (b) fails — `residual_mapping_traversal_passes_laws_1_2_and_update_coherence` + `…_is_rejected_by_locality` |

Rule drawn: a residual merely *set* from `k` at a non-focus value can never play this role — the
second pass of law 2 sees the residual the first pass changed.

### 11.2 Shape is not a consequence of laws 1–3 (R2-3)

The diagonal (`get_all = |s| vec![s, s]`, `over = |s, k| k(s)`) satisfies identity, composition, update
coherence and locality, and cannot put two different values in its two foci. Compiled both ways:
`diagonal_traversal_passes_laws_1_to_3` and `diagonal_traversal_is_rejected_by_independence`. The
harness gained `assert_foci_are_independently_settable` (a stateful `k` returns a distinct value per
call; the result must carry them at the enumerated foci, in order), paired at every coherence call
site. *(Corrected in round 3: ten sites syntactically, of which **nine execute** — eight `i32`,
one `u8`; the tenth sits in the do-nothing negative test after its intentional panic, so that line
is never reached.)* It is a fixture probe like the call probe: it assumes the fixtures hand
`k` each focus exactly once, in order.

### 11.3 The laws are per simple instantiation (R2-4)

`scope_diagonal_laws_do_not_pin_mixed_instantiations`: a lens family lawful at every diagonal, whose
setter reads `TypeId`. A write through `u8 → u16 → u8` reaches `(7, 2)`; the direct `u8 → u8` write
reaches `(7, 0)`. `then` does **not** express this (it composes on the focus — `E0277`); the witness
is the sequential mixed-instantiation `set`. ~~A `compile_fail` doctest on `Lens` records that a
*value* of `Lens<S, …>` cannot exist for a non-`'static` `S`.~~ **False — round 3, R3-1.** Such a
value is constructible with `Lens::new` (non-capturing closures are `'static` whatever their
signatures mention). What the `compile_fail` now shows, and what is true, is narrower: the
*conversion* `From<Iso<S, T, A, B>> for Lens<S, T, A, B>` requires `T, B: 'static` because its
setter closes over the backward callback; nothing is required of `S, A`, which is why those two
clauses could go. Three doctests on `Lens` pin it: two that run (a borrowed-source lens; an
iso with a borrowed source converted to a lens) and one `compile_fail` (a borrowed *target*).

### 11.4 Corrections to this record (R2-5, R2-11)

- §3 table, `prism.rs` row: the *unmatched* branch uses **six** replacements (`{0, 1, 127, 128, 254,
  255}`), not 256. The matched branch uses all 256.
- §3 table, `traversal.rs` row: the second composition map is **`×3`** (wrapping) — "a second
  constant map" misdescribed it.
- §10.4: the witness, as above.

### 11.5 Found by a gate this record did not have: the whole packaged suite

`cargo package` drops path dependencies, so the packaged crate resolves the **published**
`karpal-core` 0.9.1. Running the crate's full suite there (never done before this round — only the
book guard had been run inside a package) failed two tests:

```
fold::tests::law_fold_map_morphism_i32            panicked in karpal-core-0.9.1/src/semigroup.rs:24
fold::tests::law_fold_map_morphism_composed_fold  "attempt to add with overflow"
```

The published core's `Semigroup for i32` is `self + other` (checked — panics in debug); the audited
branch's is `self.wrapping_add(other)`. Both tests fold arbitrary `i32` under `Sum`, so they were
asserting the dependency's overflow policy, not `fold_map`. Their generators are now bounded to
`-1_000..=1_000` (at most twelve terms of magnitude ≤ 1_000 · 1_000 + 1_000 — no `combine` can
overflow), and the packaged suite is green against the published core. The 0.10.0 release pairs the
crate with the wrapping core anyway (core publishes first), but a test's truth must not depend on
which core is on disk.

**New gate, kept:** package the crate, unpack it, `cargo test` the whole thing — 192 + 21 + 29 + 1.

### 11.6 Gates after round 2

`karpal-optics` **243** (192 lib + 21 guard + **30 doctests**: 29 book/README fences + the
`compile_fail` on `Lens`) · workspace **1,615** · discovery + lonis 150 · clippy `-D warnings` 0 ·
rustdoc `-D warnings -D missing-docs` 0 · fmt clean · mdBook EN + JA 0 · `PROPTEST_CASES=4096` green ·
no `proptest-regressions/` · packaged suite green against published dependencies · book guard: three
fail-open skips closed (a skip now needs `Cargo.toml.orig`, which only a packaged crate has) —
red-teamed by renaming `book/`, `book-ja/` and `netlify.toml` away in the real checkout: all three
tests fail, naming what is missing.

---

## 12. Round 3 (2026-12-11) — five false statements, four of them written in round 2

Round-3 report: **5 P1 / 0 P2 / 2 P3, NOT CONVERGED** (verbatim on PR #189). Every finding was
reproduced before adoption; none was refuted. **Fifteen orchestrator errors in this crate.**

### 12.1 A reason I wrote was false (R3-1) — and I had just written "compile probes before writing reasons"

| Claim (round 2) | Truth, compiled |
|---|---|
| "A *value* of `Lens<S, …>` cannot exist for a non-`'static` `S`" — the stated reason for the four removed clauses | **False.** `SimpleLens::new(\|s: &Borrowed<'a>\| s.0, \|_, b\| Borrowed(b))` constructs one. Non-capturing closures are `'static` whatever their signatures mention |
| "The removed clauses were redundant with the result type" | **False.** A clause is needed exactly when a *fresh closure captures a callback whose type mentions that parameter*. Removal probes: drop `T` from `From<Iso> for Lens` → `E0310` at the setter it builds (`(bwd)(b)`); drop `S` from `From<Iso> for Prism` → `E0310` at its matcher (`(fwd)(&s)`). The getter `Arc` is moved as-is, so `S, A` need nothing — that is the whole reason the two clauses could go |
| — (not claimed before) | The removal is caller-visible in one direction: an `Iso` whose *source* borrows now converts to a `Lens`; one whose *target* borrows still does not (`T, B: 'static` kept). Three doctests on `Lens`: two that run, one `compile_fail` |

The migration paragraph, the `Lens` doctest and §11.3 above were rewritten to this. The count
(37 → 33, four removed on two edges) stood.

### 12.2 A witness that was not total (R3-2)

The doubles-getter / halves-setter lens overflows in GetPut at `i32::MAX` (`s * 2`), so it failed
*another* law on its declared domain — the same defect as the clamp it replaced. Its PutPut
argument was also wrong: PutPut held because the setter ignored its source, not because
`(b/2)/2 == b/2`.

Why the replacement is plain: for a simple lens on a **finite** type whose setter ignores its
source (`set(s, b) = f(b)`), GetPut says `f ∘ get = id`, so `get` is injective and `f` surjective —
on a finite set `f` is then a bijection with inverse `get`, and **PutGet follows**. No total
PutGet-only witness of that shape can exist. PutPut forces a source-consulting setter to forget
what it learned after one write. What remains is `set(s, _) = s`: total, GetPut and PutPut on the
corners and a range, PutGet failing for any other replacement.

**Corrected in round 4 (R4-3) — both clauses of that "why" are false.** (i) "Simple" is `S = T`
and `A = B`, **not** `S = A`. Without equal cardinalities an injection `S → A` and a surjection
`A → S` do not make `f` the inverse of `get`. Counterexample, compiled and checked on the whole
domain in `put_get_only_shapes`: `SimpleLens<bool, u8>`, `get(s) = s as u8`,
`set(_, b) = (b & 1) == 1` — the setter ignores its source, GetPut and PutPut hold on all of
`bool × u8 × u8`, PutGet fails for every replacement above 1. (A `SimpleLens<(), bool>` also
refutes the old claim, but only vacuously — every equation on `()` holds — so it is not the
compiled one.) (ii) Even at `S = A = i32` a source-consulting setter is not forced to "discard the
replacement": `set(s, b) = (s & 1) | (b & !1)` keeps the source's low bit through every write,
satisfies GetPut and PutPut, and fails PutGet when the parities differ (`set(1, 2) = 3`,
`set(set(1, 2), 4) = 5`). What survives, with both hypotheses named: *`S = A` finite, setter
ignoring the source, GetPut ⟹ PutGet.* The witness itself was and is valid; only its justification
was wrong. This is the third false *reason* attached to a correct compiled fact in this crate
(R3-1, R3-3/4, R4-3).

### 12.3 Two sentences about prisms were backwards or false (R3-3, R3-4)

- `Prism::then` does **not** repair an unlawful inner: `outer.then(inner).over(Some(None), id)` is
  `Some(Some(99))` for a lawful `outer` — the inner's arbitrary residual is rebuilt through the
  outer builder as-is. Compiled: `a_lawful_outer_does_not_repair_an_unlawful_inner`. The crate
  doc, the inline comment and migration §3f said the opposite.
- "A parametric family satisfies failure preservation at all instantiations or none" — **false**.
  The singleton-list prism `|mut s: Vec<A>| if s.len() == 1 { Ok(s.pop().unwrap()) } else
  { Err(Vec::new()) }` is total and parametric, preserves failure for `A = Infallible` (only
  source `[]`, residual `[]`) and violates it for `A = bool`. Compiled:
  `failure_preservation_is_not_decided_by_parametricity`. Crate doc and both books corrected.

### 12.4 The guard's page list was hand-maintained, and three pages were never on it (R3-5)

`introduction.md`, `examples/basic.md` and `examples/data-transformation.md` carried optics
examples no guard compiled. Cause: the copy was generated by a script outside the repo over a
list of four pages. Fix, in the guard: **discovery**. It walks `book/src` and `book-ja/src` and
takes every runnable fence that *imports the crate* (`karpal_optics`, or `karpal_std` with an
optic name) — exactly what can compile standalone. The ten pages known today must be present
(a floor), anything else found is demanded too. The unit is the **fence**, not the page: the
mixed pages also carry `karpal_core` and `karpal_diagram` examples this crate cannot compile.
The copy's generator now lives beside its checker (`write_the_copy_from_the_pages`, ignored).

- Inventory 29 → **32** distinct bodies from 11 pages; the three new ones compiled and passed on
  first run — correct by luck, not by check.
- Red-team, real checkout: the reviewer's reproduction (break `introduction.md`'s lens) now
  **fails**, naming `book/src/introduction.md line 39`; an unregistered new optics page is found
  and demanded (`book/src/examples/zz-redteam.md line 3`).
- A page-level rule was my first attempt and was wrong: it demanded every runnable fence of the
  mixed pages (26 misses, `karpal_core` and `karpal_diagram` included).

**Corrected in round 4 (R4-1, R4-2).** "Exactly what can compile standalone" was false, and so was
"anywhere in either book" — in the one place that mattered, the walk's own failure modes.

- *Naming is a convention, not a characterisation.* A fence compiles against this crate without
  the literal `karpal_optics`: the reviewer's `use ${concat($a, $b)}::SimpleLens;` (a
  `macro_rules!` metavariable expression — a nightly feature, and this toolchain is a nightly)
  passed as a doctest and left the guard at **23/23** on a book page. Probing found two more
  routes: `#[path = "…"] mod hidden;` and `include!("…")` in a fence with its own `fn main`, each
  carrying `pub use karpal_optics::Lens;` in from another file. A fourth candidate — a unicode
  escape in an identifier, `karpal_\u{6f}ptics` — was **refuted by rustc** before it reached a
  doc comment; it is not a route. The guard now refuses the three compiled routes wherever the
  walk finds them (`UNSUPPORTED_IN_EXAMPLES`, checked on every runnable fence of every guarded
  page, README included) and keeps a page that carries one so that it can be refused. The public
  claim was narrowed to the convention (guard header, `book-examples.md` header, migration §6).
  `macro_rules!` alone is not refused: three non-optics book pages teach macros. **The list is not
  a proof that no other route exists**, and the guard's header says so in those words.
- *The walk went quiet three ways, under a header that claimed it could not.* `read_dir` failure
  → `return` (an optics page inside a mode-000 directory); `entries.flatten()` (an entry that
  could not be read); `to_string_lossy()` before reading (a page named `bad-\xff.md` was "found"
  at a path that did not exist, and the `NotFound` was discarded). Each left the guard at 23/23.
  Now paths are `Path`s end to end; every walk error is returned and fails the guard; a page with
  a non-UTF-8 name is read at its real name and demanded (only its *label* is lossy); a page whose
  bytes are not UTF-8 is reported; symlinked directories are still followed, with a
  canonical-identity cycle check and a depth cap.
- *One more rustdoc input no fence parser sees.* rustdoc compiles an indented code block in the
  copy (the reviewer's four-space-indented probe); mdBook does not, so a book page cannot produce
  one, but a hand edit of the copy could. The copy must now carry none (read with the parsers, not
  a line scanner).
- Red-team, real checkout, each previously silent: the macro fence → `zz-r4.md line 1 … contains
  `${``; the mode-000 subtree → failure naming the directory; `bad-\xff.md` → demanded at its
  real path; an indented block appended to the copy → two failures; `include!` appended to the
  README → `README.md line 255 … contains `include!``.

### 12.5 Bookkeeping (R3-6, R3-7, and what the reviewer corrected in passing)

- **R3-6:** my round-2 Japanese edit anchored on a sentence that ends the *Setter* paragraph, and
  so replaced that paragraph with the prism scope text. Restored byte-exactly from `8dbbeef`,
  given its own scope sentence; the Prism paragraph now carries its own. **Lesson: an anchor that
  is a common closing sentence matches the wrong paragraph — anchor on content unique to the
  target, and re-read the edited region in both languages.**
- **R3-7:** "No cross-family `then`" → no `then` that *picks the join*; `lens.then(iso)` compiles
  through `Into`.
- §11.2's "ten sites": nine execute (eight `i32`, one `u8`); the tenth follows an intentional
  panic. §3's traversal comment ("second constant map") → `×3`. CI's stale "4 of 17" comments → 5.
- The reviewer's nine mutants in previously unmutated code: **all killed** (`fold_map` ×4,
  `Traversal::then`, `Traversal::set`, `Iso → Lens`, `Iso → Prism`, the guard's marker). Its
  thirteen guard attacks all failed closed. Nothing to add.

### 12.6 Gates after round 3

`karpal-optics` **252** = 194 lib + 23 guard + **35 doctests** (32 book/README + 2 on `Lens` + 1
`compile_fail`) · workspace **1,624** · discovery + lonis 150 · clippy `-D warnings` 0 · rustdoc
`-D warnings -D missing-docs` 0 · fmt clean · mdBook EN + JA 0 · `PROPTEST_CASES=4096` green ·
packaged suite **252** against the published `karpal-core` 0.9.1 · no `proptest-regressions/`.

---

## 13. Round 4 (2026-12-11) — the guard that went quiet, a third false reason, and a number nobody measured

Reviewer: **2 P1 / 2 P2 / 1 P3 — not converged**, at `bd7285f` (code `8ebb804`). All five
reproduced before adoption; none refuted. Four of the five were in text or code written in
round 3. The round-4 account of §12.2 and §12.4 is given in place, above.

### 13.1 The PutPut-only witness was not total (R4-4) — and neither were two more

`Counted { changes }` used checked `+ 1`: at `changes: u32::MAX` the witness **panicked inside
PutGet**, the law it was supposed to satisfy. Now `wrapping_add`, and the test asserts GetPut and
PutGet at `0`, `1`, `MAX − 1` and `MAX`, with PutPut still failing there.

That made three fixtures in three rounds found non-total by a reviewer and none by a gate, so
every teeth fixture that does arithmetic was read again, mine, before the next dispatch:

| fixture | claim in its doc | was | now |
|---|---|---|---|
| `put_put_only_violator` | "GetPut holds and PutGet holds" | `changes + 1` | `wrapping_add`, corners asserted |
| `fold::BadMonoid` | "neither associative nor has `0` as an identity" | `a * b + 1`, checked | `wrapping_mul` · `wrapping_add(1)`; still non-associative (`abc + c + 1` vs `abc + a + 1`) |
| `setter` composition violator | "satisfies identity and fails composition" | `s + 2 * (f(s) − s)`, checked | all three operations wrapping; identity still exact (the callback leaves `s` alone) |
| `traversal` `twice` | applies the callback twice | total for total `f` | unchanged |

A universal law claim on a fixture now comes with its corners asserted in the same test. That is
the only rule that would have caught any of the three.

### 13.2 The reviewer's two survivors are killed, and the gap it noted without filing is closed

| survivor (round 4, Part D) | blind spot | killing test |
|---|---|---|
| "guard stops discovery after the English root" | only new-*English*-page discovery was tested | `a_new_japanese_optics_page_is_discovered_too` |
| "`render_copy` drops the preserved header" | the tool is ignored; nothing compared its output | `the_regenerator_preserves_the_header` (byte-identical regen, header kept) |

Noted without a finding: a copy whose header had been deleted regenerated with an empty header.
`render_copy` now refuses a headerless copy — it preserves a header, it does not invent one.

### 13.3 Stale header (R4-5)

The guard's module header still described the abandoned body-independent rule. It now states the
two stages separately: runnable-fence classification (info string only) and optics-example
classification (the crate's name).

### 13.4 What the reviewer verified independently

- **All 37 retained `'static` clauses removed one at a time, on all 12 bounded conversion edges** —
  ten beyond the two probed in round 3 — every removal `E0310` at the freshly built closure. The
  capture rule stands *for these implementations*, not as a theorem about every rewrite.
- Old and new borrowed-source behaviour confirmed at `7bbd428` and at HEAD.
- Ten mutants in previously unmutated code: eight killed, two survivors (above, now killed).
- The reviewer's 16 guard attacks (its Part A.4 table): direct, grouped and qualified imports; workspace re-exports; hidden
  directories; directory symlinks and a symlinked root; repeat walks (deterministic); indented
  Rust; fences inside and beside raw HTML; the regenerator (byte-identical; marker required).
  Two reproduced failures — the two P1s — and the indented-Rust probe.
- Japanese compared paragraph by paragraph against English for every round-2/3 change: no
  remaining difference of meaning.
- CI: three successful runs at `8ebb804` (the full SHA; a short-SHA query returns nothing).

### 13.5 My errors this round

Running count for this crate: **fifteen → twenty-four**. The first five (§13.8 has the rest):

16. The round-3 discovery walk was **fail-open in three ways** while its header claimed
    "anywhere in either book" and the round-2 hardening claimed "a skip needs a positive marker"
    (R4-2). The doctrine was applied to the skip and not to the walk.
17. A third false **reason** on a correct compiled fact (R4-3) — after writing "compile probes
    before writing reasons" in round 2 and violating it in round 3.
18. A fixture inherited from unit 2 was not total (R4-4), and the audit it triggered found two more
    of mine with the same defect under a universal claim.
19. A header left stating a rule that had been replaced (R4-5).
20. **The workspace total was wrong for three rounds and nobody measured it.** Rounds 2–4 recorded
    `1,615` / `1,624` passed, `11` ignored, `74` suites. At `bd7285f` the identical command gives
    **1,664 / 12 / 75**. The round-4 report lists `1,624` as "independently measured"; it was not
    an independent measurement of this number. I cannot reconstruct the lossy pipeline that
    produced it, and will not guess. From here a gate number is reported only with the command
    that produced it (§13.7).

Caught inside the round, before any reviewer saw them, by the same discipline the rounds impose:

- Of four candidate "routes that hide the crate's name", one (`\u{…}` in an identifier) was
  refuted by a compile probe before it could become a doc comment with an invented reason.
- Three of my own new tests failed on first run for defects in the *tests* (a line-number
  off-by-one, twice; a README not restored before the next case). The guard was right each time.
  Reading the failure before touching the code is what kept them test fixes and not "fixes" to a
  correct guard.
- Clippy flagged `assert_eq!` on `()` in the new counterexample as vacuous — it was: every
  equation on `()` holds. Replaced by a non-degenerate, exhaustively checked counterexample.
- The mdBook gate in my script passed `-q`, which mdBook 0.5.3 rejects. It printed an argument
  error; the script counted `1` "warning" line. It would have been reported as a number instead
  of a failure had `1` not differed from the expected `0`. Gate scripts check exit codes now.

### 13.6 What is *not* claimed

The import rule's `karpal_std` arm is an explicit refusal, not a capability: this crate has no
`karpal-std` dependency, so an umbrella-form optics example cannot be compiled here.

The import rule is a convention with an enforced boundary of three compiled routes, not a
characterisation of what compiles. The walk is cycle-safe by canonical identity plus a depth cap;
adversarial directory races and native Windows path labels were not tested. The skip in the
unreadable-directory test is taken when mode bits do not deny a listing (root, or a filesystem
that ignores them) and prints that it did.

### 13.7 Gates after round 4

Every number below was produced by the commands named, in a checkout at `8ebb804` plus this
round's edits.

| gate | command | result |
|---|---|---|
| `karpal-optics` | `cargo test -p karpal-optics` | **267** = 195 lib + 34 guard + 38 doctests (37 + 1 `compile_fail`) |
| workspace | `cargo test --workspace --all-features` | **1,679** passed / 0 failed / 12 ignored / 75 suites (**1,664** at `bd7285f`; +6 over `320181f` = this pass's 3 guard tests and 3 doctests) |
| discovery + lonis | `cargo test -p karpal-discovery --features lonis` | **150** |
| clippy, five cleared crates | `cargo clippy -p karpal-core -p karpal-algebra -p karpal-profunctor -p karpal-free -p karpal-optics --all-targets --all-features -- -D warnings` | exit 0 |
| rustdoc | `RUSTDOCFLAGS="-D warnings -D missing-docs" cargo doc -p karpal-optics --no-deps` | exit 0 |
| fmt | `cargo fmt --all --check` | exit 0 |
| mdBook | `mdbook-0.5.3 build book`, `… book-ja` | exit 0 / 0 warning lines, both |
| proptest | `PROPTEST_CASES=4096 cargo test -p karpal-optics` | 267 passed, 0 failed, no `proptest-regressions/` |
| packaged suite | `cargo package -p karpal-optics --no-verify --allow-dirty`, unpack outside the workspace, `cargo test` | **267** = 195 + 34 + 37 + 1, against the **published** `karpal-core` 0.9.1 |

### 13.8 Three more of mine, found while writing the round-5 contract

The contract's job is to list what I believe and have not verified. Testing each belief before
writing it down found three defects no reviewer had filed.

21. **The READMEs outside the walk.** The round-3 fix replaced a list of four pages with a walk
    of the two book roots and stopped there. A scan of every other Markdown file in the
    repository found three runnable optics fences on the workspace `README.md` — the front page —
    and no test anywhere that reads that file. The guard now walks, in a repository checkout, the
    workspace README and every crate README one directory below the root (discovered, not listed;
    in a package nothing beside the crate is walked, because there the parent directory belongs
    to whoever unpacked it). Labels distinguish the two READMEs (`README.md` is the crate's;
    `README.md (workspace root)` is the front page's).
22. **The `karpal_std` arm was vacuous, and uncompilable.** Added in round 3 because `karpal-std`
    re-exports fourteen optic names, it matched **no fence on any page** — and this crate has no
    `karpal-std` dependency, not even a dev one, so its doctests could not have compiled a fence
    it matched. The one `karpal_std` string in the copy was a sentence in my own header. Now: the
    arm recognises the form and `check` **refuses it with that reason**, instead of demanding a
    copy that fails to build; and `karpal_std::karpal_optics` no longer counts as *naming the
    crate* (that path is the umbrella's). A rule that matches nothing and would break the build
    if it matched something is worse than no rule.
23. **A probe that tested nothing.** To check whether the front page's three examples compiled on
    this branch, I generated a doctest per fence — and my generator started each body on the
    opening fence line, so all three bodies were **empty**. Three green doctests. On that
    evidence I wrote that my suspicion about the first example was wrong and that the three
    fences "compile and pass on the branch." Then the real guard compiled them: the third
    **does not build** — `c.ceo.clone()` on a `Person` without `Clone` — and had not since it was
    written (`10fbfbb`, 2026-03-04). Fixed in the README (`#[derive(Clone)]`), and the copy now
    compiles it. The first example *does* compile (`transform` takes a profunctor value, and for
    `FnP` that value is a boxed function) — but that is a tested statement only since the guard
    ran it, not since the probe did. **Lesson: an empty doctest passes. A probe must show its
    own body — name each doctest after its first line and check that the test count is the
    fence count — or it is a green light with nothing behind it.** Second vacuous check of the
    day, after `assert_eq!((), ())`.

24. **"Downstream" never read the other READMEs.** The round-5 contract was about to ask the
    reviewer to grep other crates' READMEs for optics claims. Running that grep myself took a
    minute and found `karpal-profunctor/README.md` asserting that `ForgetF` is "used by `Getter`,
    `Fold`, and read-only optics" and `TaggedF` "used by `Review`" — false at 0.9.1 as well as
    on this branch (no optic is built on a profunctor; optics uses `ForgetF` in its own tests to
    read through an `Iso`, `Prism` or `Traversal`). Fixed in `karpal-profunctor/README.md`;
    migration §6 row 3b. The books' `profunctor-family.md` hedge ("conceptually") and stand.
    **Lesson: a check I can run in a minute is not the reviewer's to run.** Four rounds of
    "Part F — downstream" missed the front page and this file because Part F was a reading of
    the diff, not a search of the repository for the claims this PR can falsify.

Forwarded, not fixed here: **74 runnable fences in the two books (37 per language) use
`karpal_std`** (`getting-started`, `functor-family`, `macros`, …). This crate cannot compile them
and does not claim to, and no other test does: the two `book_examples_sync` guards (`karpal-free`,
`karpal-optics`) are the only things in the repository that compile book fences, and neither copy
holds a `karpal_std` body (checked by reading every copy and by grepping every `.rs` for a reader
of a book page). Who should is for crate 16 (`karpal-std`) or the Phase 17 end-to-end gate to
answer; until then they are in the state the front page was. *(The count was first written as 62
— eyeballed from a printed list, an hour after correcting an invented "forty" two sections up.
It is now 74, by a script. Count with a script or do not count.)*

### 13.9 Gates after this pass

The §13.7 table is this pass's: `karpal-optics` **267**, workspace **1,679 / 12 / 75**, discovery + lonis 150,
clippy on the five cleared crates exit 0, rustdoc exit 0, fmt exit 0, mdBook 0.5.3 built both books with exit 0 and
zero warning lines (the first run of the round-4 gate script passed `-q`, which mdBook 0.5.3 rejects; it printed an
argument error and the script counted `1`. It would have been written down as a number had `1` not differed from
`0`. Gate scripts check exit codes.), `PROPTEST_CASES=4096` 267 / 0, packaged suite **267** against the published
`karpal-core` 0.9.1. The copy carries **35** bodies from **12** pages.


## 14. Round 5 (2026-12-11) — a substring rule, a predicate that cannot say "cannot tell", and a layout guessed instead of read

The reviewer returned **3 P1 / 2 P2 / 1 P3 — NOT CONVERGED** at `a93f507` (code `6e2a927`). All six were
reproduced on the real checkout before any was adopted; none was refuted. All six sat in code the round-4
own-findings commit added, or in the token rule round 4 wrote. Fixes: `9863c58`, `baade95`.

### 14.1 A substring is not a token (R5-1)

`fn main() { include /* token separator */ ! ("…"); }` on a newly discovered page. The guard passed, 34 / 34.
Round 4 had refused three *substrings* — `${`, `#[path`, `include!` — and called the boundary "enforced".

Patching spellings one at a time loses, and the reason is structural: `include!` is two tokens, and Rust puts
whitespace and comments freely between tokens. So the question became not "which spellings" but "which tokens
does every such route need". Probes — the routes were each compiled as doctests of a scratch crate depending on this one (four
before the fix, the reviewer's before its report, all seven together afterwards:
`/tmp/optics-r4-fix/spellings_lib.rs`); the test's bodies are those routes with unresolvable paths, since the
guard reads text:

| Probe (compiles) | What it got past |
|---|---|
| `include /* … */ ! (…)` and `include` ⏎ `! (…)` | the `include!` substring |
| `use $ { concat($a, $b) } ::SimpleLens;` | the `${` substring |
| `macro_rules! call { ($m:ident) => { $m!("/x.rs"); } } call!(include);` | both — the fence contains no refused text at all, only a macro whose *name* is a metavariable |
| `#[cfg_attr(all(), path = "/elsewhere/hidden.rs")] mod hidden;` | the `#[path` substring |

Every route needs one of: a macro metavariable (to assemble a name, or to invoke a macro through one), the
`include` token, or the path attribute. Those are now what is refused, on raw text, wherever the walk finds
them: `$ {`, `$m!(`, `include`, `path =`. A metavariable **on its own is allowed** — without `${…}`, the body of
a `macro_rules!` is fixed text, so anything it brings in is written in the fence — and three book pages teach
macros. That last point is why a blanket refusal of `$` was rejected: by script, the two books carry **667
runnable `rust` fences on 81 pages**; **0** contain one of the four tokens, and exactly **1** contains a `$` at
all (a plain metavariable, in a macro lesson). The rule costs nothing on real content and does not make the
optics guard the books' macro police.

The argument, in one sentence, is now written beside the table in the guard: a fence using none of those
tokens can obtain items only through `use` and `extern crate` paths, which name the crate they reach — and
nothing this crate depends on can mention it, because a dependency of a dependency of `karpal-optics` that
named it would be a cycle. The first half is a convention on the books. The second half is read, not argued:
`dependencies_do_not_reexport_this_crate` parses the crate's `[dependencies]`, walks each one's `src` in the
repository, and fails on any file containing `karpal_optics`. **It is still not a parser of Rust and not
claimed as one.** The failure message says the test is on raw text and what to do about a false positive
(`$ {` in a string, a binding named `include`): reword, or mark a schematic `ignore` — the reviewer's note that
"write the import out" is no remedy for a string literal.

### 14.2 "No" is not "cannot tell" (R5-2)

The README walk asked `is_file()` and `is_dir()`. Both answer `false` to a path they cannot classify. A crate
directory in mode `000` holding an optics README was therefore *not a candidate* — inventory 35 / 12, green.
One commit after writing "the walk is fail-closed" for the books, I had written a sibling walk that was not.

Every filesystem question in that walk is now asked fallibly (`classify`, `readme_at`), and there are four
answers, not two: absent, a page, a directory where the page should be, and cannot-classify. The last two fail
the guard and name the path. On the real checkout: `karpal-r5locked/README.md: cannot be classified (Permission
denied (os error 13))`, and `…/karpal-zzr5/README.md is a directory, not a page`.

One arm needed a fixture I did not expect to need: `metadata` on a directory one may not *list* still
succeeds, so the locked directory never reaches the "entry cannot be classified" arm at all. A symbolic link
that points at itself does (`ELOOP`). That is `an_entry_that_cannot_be_classified_is_a_failure`.

### 14.3 Read the marker first (R5-3) — and the bug the fix brought with it

Discovery chose the packaged layout by "a book root exists beside me". A package unpacked inside a checkout
— beside an empty `book/src/` — failed claiming ten missing pages. That was belief (c) of my own round-5
contract, and I had never attacked it; the reviewer did, with a real `cargo package`.

`Cargo.toml.orig` is now read before either discovery, and decides everything: with it, nothing beside the
crate is looked at. A marker beside a real book page is refused as the contradiction it is, rather than
resolved in favour of either.

**The first version of this fix was wrong, and only a real package showed it.** I rebuilt
`GuardPaths::repository()` on the new helper `at()`, which computes the crate directory as
`root.join("karpal-optics")`. Every unpacked package is named `karpal-optics-<version>`. So in a genuine
package the guard looked for the README and the marker in a directory that did not exist, missed the marker,
and walked the parent — the reported bug, re-entered through a helper. The guard suite in the repository
passed, 40 / 40, because no test there can change `CARGO_MANIFEST_DIR`. Running the guard in a real package
failed with a message naming the wrong directory. The crate directory is now taken from the manifest, and
`a_package_in_a_versioned_directory_is_recognised_by_its_marker` holds the shape. The real package passes in
both layouts — `karpal-optics-0.9.1/` and `karpal-optics/` — with a book root, a workspace README and a crate
README beside it: **40 / 0** each.

**And the fix left the symmetric hole open.** Writing the round-6 contract, I attacked my own belief "the
marker decides everything" on the real checkout: a stray `Cargo.toml.orig` in the crate directory, with the ten
known pages hidden, printed the packaged-layout skip line and **passed**. The marker alone turned the books off.

A package is two facts: the marker, *and* a manifest `cargo package` wrote — no `.workspace` key left (the
packaged manifest carries **0**; the checkout's **11**). `is_package` now requires both, and a marker without
the second is refused before anything is read — books present, books removed, or manifest missing ("cannot
tell" is not "package"). On the real checkout both stray-marker shapes fail naming the workspace keys; the real
package, whose manifest satisfies the second fact, passes beside a book root and README. `baade95`.

### 14.4 Corners (R5-4)

`BadMonoid` and the Setter composition witness were made wrapping in round 4, and no corner was asserted.
Restoring checked arithmetic survived both — 195 / 0, twice. The corners are now asserted through the fixtures
themselves: `BadMonoid` at `MAX·MAX`, `MIN·−1`, `MIN·MAX` and three associativity pairs that wrap; the Setter
at six `(s, f)` pairs. Both mutants die with `attempt to multiply with overflow`, in
`bad_monoid_corners_wrap_as_claimed` and `setter::…::composition_violator_is_caught`.

### 14.5 CI was red, and I had not looked (R5-5)

Three `labels.contains(&"…".to_string())` calls, in code `6e2a927` added. CI's Clippy line —
`cargo clippy -p karpal-core -p karpal-algebra -p karpal-profunctor -p karpal-free -p karpal-optics
--all-targets --all-features -- -D warnings` — was red on both runs for that SHA. I pushed without running it.

The calls are gone. But the reviewer's sharper point stands and is forwarded, not fixed:
`rust-toolchain.toml` says `channel = "nightly"` — a **floating** nightly. The installed one is
`rustc 1.101.0-nightly (0abfedbc7 2026-10-02)`; the CI run on the fixing SHA used
`rustc 1.102.0-nightly (e25a27c33 2026-12-10)`, which lints three things the installed one does not.
**A local Clippy green is therefore not evidence about CI.** The evidence for R5-5 is CI's: runs
`48702503840` and `48702494549` on `9863c58`, both `success`, read after they finished — not before.

### 14.6 One sentence, once (R5-6)

The copy's header said the unreadable-page guarantee twice. Once now, and wider: a page, a directory or a
README the guard cannot read — *or cannot even classify as present or absent* — is a failure. The copy was
regenerated from its generator; the diff is the header, no fence line.

### 14.7 Mutants this round

All applied alone, compiled, and restored. A kill is a named failing test.

| # | Mutant | Killed by |
|---|---|---|
| M1 | no `$ {` matcher | `code_that_reaches_the_crate_without_naming_it_is_refused` |
| M2 | no `$m!(` matcher | same |
| M3 | no `include` matcher | same |
| M4 | no `path =` matcher | same |
| M5 | `skip_trivia` does not skip `//` comments | same — **after** a line-comment assertion was added; survived first |
| M6 | package: discover anyway | `in_a_package_nothing_beside_the_crate_is_walked` (now with a neighbouring book root) |
| M7 | marker / book-page contradiction not checked | `a_package_with_a_checkout_s_book_beside_it_is_refused_as_ambiguous` |
| M8 | unreadable README = absent | `an_unreadable_crate_directory_with_a_readme_is_a_failure` |
| M9 | directory in place of a README = page | `a_readme_that_is_a_directory_is_a_failure` |
| M10 | unclassifiable entry = skipped | `an_entry_that_cannot_be_classified_is_a_failure` — **after** that test was written; survived first |
| M11 | marker looked up at `root/karpal-optics` | `a_package_in_a_versioned_directory_is_recognised_by_its_marker` |
| M12 | the marker alone makes a package | `a_stray_marker_in_a_checkout_does_not_turn_the_books_off` |
| M13 | no stray-marker refusal | same |
| M14 | the "normalised manifest" test inverted | `in_a_package_nothing_beside_the_crate_is_walked` |
| M15 | marker / book-page contradiction not checked (two-fact form) | `a_package_with_a_checkout_s_book_beside_it_is_refused_as_ambiguous` |
| M16 | an unreadable manifest counted as a package | same as M12 — **after** its "manifest missing" shape was added; survived first |
| F1 | `BadMonoid` with checked `*`, `+` | `bad_monoid_corners_wrap_as_claimed` (overflow) |
| F2 | Setter witness with checked `+ − *` | `setter::tests::law_teeth::composition_violator_is_caught` (overflow) |

Two runs of M8 and one of M11 were **invalid, not kills**: the mutation pattern did not apply (and the script
printed a passing test beside its own traceback), and M11 was first run with `--lib`, which cannot see an
integration test — "0 passed; 0 failed" beside a mutant that was applied. They were re-run properly before
being written here. The driver now refuses to print anything unless it has confirmed the mutant applied —
and said so twice more while writing §14.3's second half (two anchors rustfmt had reflowed).

### 14.8 My errors this round (25–31)

25. **I refused two tokens as if they were one.** Round 4 refused `include!` — two tokens — in the same
    commit that refused `${` *because* "whitespace cannot split it". Lesson: refuse what cannot be split; a
    phrase can always be.
26. **A doctrine I had just written did not reach the next function.** Fail-closed went into the book walk
    (R4-2) and, one commit later, not into the README walk. When adding a second of a thing, re-read the
    first one's error handling.
27. **"Independent of parent contents", tested with nothing beside it.** A claim of independence needs the
    dependent thing present. The discriminator was a belief in my own contract that I listed for the reviewer
    to attack and never attacked myself.
28. **"Corners asserted" written of three fixtures, done for one.** Doctrine 33 was coined in round 4 for
    `put_put_only_violator`; the two fixtures repaired in the same commit got none, and the triage said
    they did.
29. **Pushed red.** `6e2a927` went out without the all-targets Clippy line CI runs; its three new lints were
    in that commit's own code. Run *and read* before push was applied to tests and not to Clippy. And local
    green on a floating toolchain is not CI green.
30. **Two in this pass.** (a) A fix rebuilt on a helper with a hidden assumption — the crate directory is
    always named `karpal-optics` — that nothing in the repository could falsify; a real package did, in one
    run.    (b) Three mutation runs produced output that read as results and were not (two unapplied patterns,
    one wrong test target). They were caught only because I read the tracebacks beside the "ok" lines.
31. **The fix closed the reported hole and left its mirror image open.** R5-3 said "the wrong fact chose
    the layout"; the fix made the marker that fact. A marker *alone* could then silence a checkout's books.
    Found only because the next contract's belief list is written to be attacked by its author first.

Orchestrator errors on this crate: **24 → 31**. The pattern from §13.5 holds: the compiled facts are right;
the prose around them, the instruments that measure them, and — this round — the act of *looking* are what
fail.

### 14.9 Gates after the round-5 fixes (`baade95`; `9863c58` for everything but the two-fact rule)

| Gate | Command | Result |
|---|---|---|
| karpal-optics | `cargo test -p karpal-optics` | **275** passed / 0 failed / 7 ignored, 4 suites = 196 lib + 41 guard + 38 doctests (267 + 1 + 7) |
| workspace | `cargo test --workspace --all-features` | **1,687 / 0 / 12 ignored / 75 suites** (1,679 + 8) |
| discovery + lonis | `cargo test -p karpal-discovery --features lonis` | 150 / 0, 24 suites |
| clippy, both CI lines | `cargo clippy --workspace -- -D warnings`; the five-crate all-targets line above | exit 0, exit 0 on the installed nightly — which proves nothing about CI (§14.5). **CI on `9863c58`: both runs `success`** on `1.102.0-nightly (2026-12-10)`; on `baade95`: runs `48703918089` and `48703908814`, both `success` |
| fmt | `cargo fmt --all --check` | exit 0 |
| rustdoc | `cargo doc --all-features --no-deps` | exit 0, 0 unresolved |
| no_std | `cargo build --no-default-features -p karpal-core -p karpal-profunctor -p karpal-topos` | exit 0 |
| mdBook 0.5.3 | `mdbook build book`, `mdbook build book-ja` | exit 0, 0 warning/error lines each; books untouched (`git diff --stat bd7285f -- book book-ja`: 0 lines) |
| property | `PROPTEST_CASES=4096 cargo test -p karpal-optics` | 274 / 0 at `9863c58`; no `proptest-regressions/` |
| packaged suite | `cargo test -p karpal-optics` in an unpacked `cargo package` | **274 / 0** at `9863c58`; **275 / 0** at `baade95` (that run beside a book root and a workspace README) — against the published `karpal-core` 0.9.1 from the registry |
| committed snapshots | the crate tests and the Clippy line in a detached worktree | `9863c58`: 274 / 0, exit 0. `baade95`: 275 / 0, exit 0 |
| guard in a real package | the guard alone, package beside a book root and two READMEs | 40 / 0 at `9863c58`, in both directory layouts (`karpal-optics-0.9.1/`, `karpal-optics/`) |

Counts are sums of `test result:` rows by script. The reviewer could not run mdBook in their environment; the
line above is one measurement, mine.

### 14.10 What is not claimed

The token rule is a convention with an argument, not a proof that no route exists; what is claimed is that no
route exists *without one of four unsplittable tokens*, given that `use` paths name their crate and nothing
this crate depends on can name it back. Raw-text matching over-refuses and says so. The filesystem work was
exercised on Linux as uid 1000 — not on Windows, not as root, and not under arbitrary concurrent mutation
(the vanished-file branch is tested deterministically). The floating nightly is forwarded: it is a
repository-wide toolchain decision, and this crate's audit is not where to make it. Still forwarded from
§13.8: **74** runnable `karpal_std` fences in the books (37 per language) that no test in this repository
compiles.


## 15. Round 6 (2026-12-11) — the route I had "refuted", the check that contradicted its own finding, and a key mistaken for a substring

The reviewer returned **3 P1 / 0 P2 / 0 P3 — NOT CONVERGED** at `d443bb3` (code `baade95`). All three were
counterexamples to round-5 fixes. Each was reproduced before it was adopted — on the real checkout, and with a
real `cargo package` where the finding needed one; none was refuted. Fixes: `3c81545`.

*(Process: the review was cut off after 4m36s by a provider-side content filter — the subject's own vocabulary,
`include!` of hidden files and mode-000 directories, accumulating in the reviewer's context. The checkout was
untouched and the scratch intact; the session was resumed once and finished in 14m10s. Its scratch already held
the failing log that became R6-2; the reviewed HEAD was not moved while the review was in flight.)*

### 15.1 A refutation is of the form compiled (R6-1)

`mod r6hidden; fn main() { r6hidden::check(); }` on a new book page, with `r6hidden.rs` beside the doctest
source. The guard passed, 41 / 41. The same fence as a doctest compiled and built this crate's lens — **39**
doctests, one more than baseline, and — the reviewer's run — **38 / 1** with the module file deleted, so the green was not an empty probe. The fence uses none of the four round-5 sequences and does not name the crate.

Round 4 had written `mod x;` down as refuted: *"a bare `mod x;` inside a doctest block (impossible)"*. That was
true of the one form compiled — no explicit `main`, so rustdoc wraps the fence in a block, where an out-of-line
module cannot be declared — and it was recorded as if it were true of the construct. A fifth token sequence is
refused: `mod` <name> `;`, with an inline `mod x { … }` still allowed. By script, no runnable fence in either
book contains the word `mod` at all (667 fences), so the rule costs nothing on real content.

The metavariable matcher also missed two spellings, both of which **carry `include`** when compiled:
`$r#m!($f)` and `$名!($f)`. An identifier is now read as any alphanumeric, `_`, `#`, or a leading `$`.

`concat_idents!(karpal_, optics)` was probed as a sixth route and does not compile: the feature has been
removed from the compiler.

**The argument is rewritten as what is checked and what is assumed.** Round 5's said a dependency cannot name
this crate "because a dependency of a dependency would be a cycle". The reviewer's answer: a macro can *emit* a
name at its expansion site with no dependency edge. What is checked now:

1. *Here:* the tokens. A fence using none of the five brings in no file and expands no metavariable.
2. *`dependencies_do_not_reexport_this_crate`:* every crate a doctest can name without naming this one — its
   dependencies, theirs, its own dev-dependencies — is a workspace crate, is not a proc-macro crate, and does not
   mention this crate in its sources. Measured: **2 workspace crates** (`karpal-core`, `karpal-profunctor`),
   **45 source files**. So a `macro_rules!` in them is fixed text without this crate's name, and no proc-macro
   of theirs can emit it.
3. *Assumed, not checked:* the same of the registry dev-dependencies, `proptest` and `pulldown-cmark`. They
   are named, and a registry dev-dependency outside that name fails the test until the assumption is extended on
   purpose.

The walk is a function of two directories, so that its refusal arms can be driven on fabricated trees; all
seven shapes are (proc-macro crate; non-workspace normal dependency; unread table; unread line; a source that
names this crate; a dependency's own dev-dependency, invisible; an unnamed registry dev-dependency). In its first form four of those arms were `panic!`s no test could reach.

### 15.2 A check that contradicted its own finding (R6-2)

A genuine package beside `../book/src/reference/optics.md` was refused: "a package marker and a book page
cannot both be right". Round 5's *requested* fix for R5-3 was that packaged tests be independent of parent
contents, "including packages unpacked inside checkouts". I had added that check in the same pass as the
marker-first rule, for a stray marker — and then, one commit later, closed the stray-marker hole properly with
the two-fact rule. The leftover check then did only one thing: make a package depend on its unpacker's files.

A package now reads **nothing** beside itself: no discovery, not the known pages, not an unreadable book
directory. On a real package beside a known optics page, a workspace README and a crate README: skip; with the
book directory in mode `000`: skip; full suite **281 / 0**. The test that enshrined the refusal is replaced by
three that require the skip.

### 15.3 A key is not a substring (R6-3)

The two-fact rule asked whether the manifest "still carries workspace keys" by searching for `.workspace` — a
substring. A package whose *description* said `A .workspace value: …` was refused as "not a packaged crate",
with a diagnostic that was false. That is the R5-1 mistake — a phrase where a token was meant — made in the
same pass that wrote the lesson.

Strings and comments are now blanked first (basic and literal, single-line and multi-line, backslash escapes,
`#` to end of line), and then `workspace =` must stand as a *key*. A real `cargo package` built from a
manifest with that description: recognised, **281 / 0**.

### 15.4 The three survivors

D2 (no identifier between `$` and `!`), D3 (the word boundary in `path =`), D7 (a normalised manifest without
the marker): one assertion, one assertion, one fixture. Each is now killed.

### 15.5 Mutants this round

The reviewer's: 13 applied, 10 killed, 3 survived (above). Mine on the new code, **M17–M30**, each alone and
each killed by a named test: `out_of_line_module` never fires · `mod` not required to stand alone ·
identifiers ASCII-only · `$` not accepted as a name's first character · a package lists the known pages again ·
inheritance by substring again · multi-line strings not recognised · backslash escapes not recognised ·
dev-dependencies not followed · proc-macro crates not refused · a non-workspace normal dependency skipped · an
unread dependency table skipped · every registry dev-dependency counted as named · a source naming this crate
not seen.

**Runs of M17–M30 void before they were valid — a count that is not on record.** The first pass ran
on a driver whose whitespace-tolerant pattern began with the line's indentation and swallowed the newline
before it, gluing each mutant onto the end of the previous comment line; some mutants failed to compile,
and the driver printed the compile error rather than a verdict. Two further runs were void from my own
mutant bodies: one disabled the whole matcher instead of one clause, one knocked out a neighbouring arm
as well — a kill would not have meant what its name said. How many runs that first pass voided, **this
record does not say**: its first draft gave six ("five to the driver, one to a mutant body"), then seven
(five compile failures and "two more" bodies); §15.6(36)(a) said fourteen. Those were attempts to describe one unlogged run, they disagreed, and the instrument that would
settle it — the pre-correction driver's output — was overwritten in place when the driver was corrected.
(Round 7, R7-8: asked to reconcile them; they cannot be reconciled from evidence, and a corrected total
would be a guess.) What *is* evidenced: the corrected driver (`mutants_r6.py`) and its rerun
(`mutants_r6b.log`) — 14 entries, 13 killed, 1 refused (M22, whose anchor no longer matched; re-expressed
as M22′ and killed in the round-7 run). The driver now matches from the first non-blank character, refuses
to print unless exactly one anchor was replaced, and labels a mutant that did not compile **INVALID — not
a kill, not a survivor**. From round 7 on, a faulty instrument's output is kept beside the corrected one's.

### 15.6 My errors this round (32–36)

32. **A refutation recorded without its form.** `mod x;` was refuted inside a block and written down as
    refuted. Lesson: a compiled refutation is of *the form compiled*; record the form, and ask what other forms
    the construct has.
33. **A theorem asserted by analogy.** "A cycle, therefore no dependency can name this crate" was written
    beside the tokens as "the whole argument". It was false for macro emission, and I had not tried to write
    the proof down. Lesson: an argument in a doc comment is a claim; it gets a proof or the word "assumed".
34. **A fix kept after its reason was gone.** The marker/book-page contradiction existed to catch a stray
    marker; the two-fact rule caught it better; I kept both, and the spare one undid the finding's own requested
    fix. Lesson: when a later fix covers an earlier guard's case, delete the earlier guard in the same commit.
35. **Tokens, never substrings — written, then not transferred.** R6-3 is R5-1's mistake in the next function
    (cf. error 26: fail-closed written for one walk and not its sibling).
36. **Instruments, again.** (a) The mutation driver voided runs of the first M17–M30 pass — a count I
    gave as six, then seven, then fourteen (§15.5) with no log behind any of the three, the pre-correction
    driver's output having been overwritten — and I nearly wrote the survivors of that pass down as kills.
    (b) The dependency test as first written asserted on the *wrong half* of a `Result` — it would have passed
    with culprits present — and reported "3 workspace crates" for two, counting one crate under two path
    spellings. (c) `REFUTED_ROUTES` was a `const` nothing read; Clippy's all-targets line would have failed in
    CI. I had been filtering cargo's manifest warnings out of my view and would have missed a real one in the
    same stream. All three were caught by reading output I had no reason to trust.

Orchestrator errors on this crate: **31 → 36**.

### 15.7 Gates after the round-6 fixes (`3c81545`)

| Gate | Command | Result |
|---|---|---|
| karpal-optics | `cargo test -p karpal-optics` | **281** passed / 0 failed / 7 ignored, 4 suites = 196 lib + 47 guard + 38 doctests (275 + 7 new − 1 removed) |
| workspace | `cargo test --workspace --all-features` | **1,693 / 0 / 12 ignored / 75 suites** (1,687 + 6) |
| discovery + lonis | `cargo test -p karpal-discovery --features lonis` | 150 / 0, 24 suites |
| clippy, both CI lines | `cargo clippy --workspace -- -D warnings`; the five-crate all-targets line | exit 0, exit 0 — **after** seven errors in the new code were read and fixed; CI is the evidence and is in the PR thread |
| fmt | `cargo fmt --all --check` | exit 0 |
| rustdoc | `cargo doc --all-features --no-deps` | exit 0, 0 unresolved |
| no_std | `cargo build --no-default-features -p karpal-core -p karpal-profunctor -p karpal-topos` | exit 0 |
| mdBook 0.5.3 | `mdbook build book`, `mdbook build book-ja` | exit 0, 0 lines each; books untouched (0 diff lines since `bd7285f`) |
| property | `PROPTEST_CASES=4096 cargo test -p karpal-optics` | 281 / 0; no `proptest-regressions/` |
| packaged suite | `cargo test -p karpal-optics` in an unpacked `cargo package`, beside a known optics page and the workspace README | **281 / 0**, published `karpal-core` 0.9.1; 0 warnings from the test crate |
| real package, `.workspace` in its description | built from a copy of the tree with that description edited in | recognised; **281 / 0** — a manual red-team, not an automated test |
| committed snapshot | crate tests and the all-targets Clippy line in a detached worktree at `3c81545` | 281 / 0; exit 0 |
| the reviewer's three inputs | on the real checkout (R6-1) and in real packages (R6-2, R6-3) | each refused or skipped as it should be, by name |

### 15.8 What is not claimed

The token rule is a convention with a stated boundary: five sequences refused; `use`/`extern crate` name what
they reach; the workspace dependency closure is checked; the two registry dev-dependencies are **assumed** and
named. It is not a parser of Rust, and it over-refuses on raw text by design. The filesystem work was exercised
on Linux as uid 1000 — not Windows, not root, not under arbitrary concurrent mutation (the reviewer's note
stands: a README vanishing between `read_dir` and `metadata` is classified absent, which the copy's header
already says). The floating nightly remains forwarded. Still forwarded from §13.8: **74** runnable `karpal_std`
fences in the books that no test in this repository compiles.

### 15.9 Own finding, before round 7 was dispatched (`01a526d`)

Writing round 7's belief list means attacking round 6's fixes first. The first belief I attacked — *a package is a
manifest without inheritance keys* — did not survive a minute: the blanker swallowed an unclosed string to the end
of the file, so a manifest with a broken quote followed by a real `karpal-core.workspace = true` read as
"normalised". Cargo refuses to build such a manifest, so no real package reaches the guard that way. The answer was
wrong regardless, and "unreachable, I think" is not a reason this record can hold after §15.1.

The blanker is `Err` on a string it cannot close — named at the byte where it opened — and a newline inside a
single-line string *is* that error, because it is not TOML. The refusal reaches the stray-marker path whether a
checkout's manifest or a package's follows the unclosed string. Line breaks inside strings are kept, so a string
that spans lines cannot hand its interior to a line reader.

**And the fix carried a regression, caught by the next run of the real-tree test.** The dependency reader needed exactly that
line-keeping property (it had been blanking one line at a time, so a multi-line string's interior was read as
top-level lines). Blank once, whole — and in the same edit I left `path =` and `package =` being read from the
now-blank line. Quotes gone, `pulldown_cmark_0_10 = { package = "…", … }` produced an **empty package name**;
`root.join("")` was the workspace root; the root's `Cargo.toml` exists; the walk visited the workspace manifest and
read `[workspace.dependencies]` as a crate's dependencies. `dependencies_do_not_reexport_this_crate` — the test on
the real tree — failed on its first run with "Karpal depends on `proptest`". That is the instrument working: a
fixture-only suite would have passed. Both halves are fixed and each has a fixture: values from the raw line beside
the blanked one; an empty name refused; a `path =` or `package =` that is not a double-quoted string refused;
`[workspace…]` read as the inheritance table it is; `[dependencies.NAME]` tables read with their bodies.

**Three mutants survived the first run of the new code, and each survivor was a test that could not fail.**

- Every unclosed-string case had an odd number of quotes after the opener (each well-formed TOML value contributes
  two), so the file ended unclosed under the mutant as well. The assertion is now on the byte where the *first*
  string opened: under the mutant the string left open is a later one.
- The comment fixture put its misread `path =` on a *dev*-dependency, where a directory that does not exist falls
  into the registry bucket without a word. The fixture now has a commented-out dependency line, a `path =` that
  exists only in a comment on a normal dependency, a `package =` in a comment, and a value-less `path =` after a
  real one.
- No `[dependencies.NAME]` table ended a manifest, so the push at end-of-file was never exercised.

Mutants: **M31–M44 (fifteen, M42 in two halves), all killed by named tests** -- after five survivor-runs across
two rounds of strengthening the tests, and two anchors the driver refused. Round 6's **M17–M30** re-run on this code: all killed (M22 re-expressed for the new shape of
`manifest_is_normalised`; its old anchor no longer exists, and the driver said so rather than scoring it).

| Gate at `01a526d` | Command | Result |
|---|---|---|
| karpal-optics | `cargo test -p karpal-optics` | **283** / 0 / 7 ignored, 4 suites = 196 lib + 49 guard + 38 doctests |
| workspace | `cargo test --workspace --all-features` | **1,695 / 0 / 12 ignored / 75 suites** |
| discovery + lonis | `cargo test -p karpal-discovery --features lonis` | 150 / 0 |
| clippy, both CI lines | the five-crate all-targets line; `cargo clippy --workspace -- -D warnings` | exit 0, exit 0 — clean on the first run this time |
| fmt, rustdoc, no_std | `cargo fmt --all --check`; `cargo doc --all-features --no-deps`; the three-crate no-default-features build | exit 0; exit 0, 0 unresolved; exit 0 |
| mdBook 0.5.3 | both books | exit 0, 0 lines each; books untouched |
| property | `PROPTEST_CASES=4096 cargo test -p karpal-optics` | 283 / 0; no regressions file |
| packaged suite | unpacked `cargo package` beside a known optics page and the workspace README | **283 / 0**, published `karpal-core` 0.9.1, 0 warnings from the test crate |
| the reviewer's inputs, again | R6-1 on the real checkout; R6-3 as a real package whose description says `.workspace` | refused by name at the new page's line 255; **283 / 0** |
| copy | the ignored regenerator, then `cmp` on two files each checked non-empty | byte-identical, 42,104 bytes |
| committed snapshot | crate tests and the all-targets Clippy line in a detached worktree | 283 / 0; exit 0 |

One more of mine for the list: **(36d)** the byte-identity check of the copy was first run against an *empty*
"before" file — I issued the edit and the copy in one parallel block, so the copy was taken while the file was
being rewritten, and `cmp` of an empty file against nothing printed no difference that I could see. A comparison
whose inputs are not checked non-empty is not a comparison. Orchestrator errors on this crate: **31 → 36** (36
grows a clause; the count does not).

### 15.10 CI was red on `01a526d`, and why that will not repeat the same way

Both CI runs on `01a526d` failed; both on `3c81545` and on `209ac75`'s predecessors were green. The cause was one
lint, twice: `assigning a new empty collection`, on two `section = String::new();` lines the commit had added.
**Local Clippy on both CI lines had been exit 0 on that exact content** — because the local nightly is 2026-10-02
and CI's is 2026-12-10, and the lint did not exist yet. Doctrine 46 said local green is not CI green; I had been
obeying it by *reading CI after every push*, which turns a preventable failure into a red run and a fix-up commit.

`209ac75`: `section.clear()` at both sites. And the remedy is not the two lines: **CI's nightly is now installed
here** (`rustup toolchain install nightly-2026-12-10`, with its clippy and rustfmt). Before that push, with it:
the five-crate all-targets Clippy line exit 0, the workspace line exit 0, `cargo fmt --all --check` exit 0, and
`cargo test -p karpal-optics` **283 / 0**. From here on both toolchains are run before every push on this crate;
the local one stays because it is what `rust-toolchain.toml` resolves to.

**Error 37.** *A gate run with the wrong instrument and read as if it were the right one.* Clippy under the local
nightly was run, was green, and was written down as "both CI Clippy lines exit 0 locally — not CI evidence". The
caveat was true and useless: the instrument that could have found the lint was one `rustup install` away, and I
did not install it. Lesson: when two toolchains exist and one of them is the one that decides, run the deciding
one. Orchestrator errors on this crate: **36 → 37**.

### 15.11 Two more mirrors, found before round 7 was dispatched (`fbe3bc5`)

Still writing the contract's belief list, still attacking each belief before writing it down.

**A genuine package refused by R6-3's own fix.** "A package is a manifest with no inheritance key left" was read as
"no line whose key is `workspace =`". A `metadata` table is free-form, and `cargo package` writes it out untouched:
a real package built from this tree with `[package.metadata.karpal] workspace = "…"` was refused as "not a
package", with a diagnostic that was false — **3 failed** in the real package. Inheritance is read per table now:
under any `metadata` table, at any depth, a key called `workspace` is a value; a `workspace` table belongs to a
workspace root. The package in question: **283 / 0**.

**A proc-macro crate read by a fixed spelling.** `manifest.contains("proc-macro = true")`. `proc_macro=true`, or the
key quoted, walked past — in the one place the rule says "it can emit any token". It is read as a key of `[lib]`
now, whatever its spacing or quoting, the value taken from the blanked line so that the string `"true"` is not the
boolean; the same words outside `[lib]` make nothing.

Both are the mirror question of §15's preamble — *what does this wrongly refuse?* — asked of the reviewer's
findings and not of my own fixes. **Error 38.** *A fix is not reviewed until its mirror has been looked for by the
one who wrote it.* Round 5's R5-3 and round 6's R6-3 each closed the reported hole and opened its image; the image
was found, both times, only when the next contract was being written. The right moment is the same sitting as the
fix. Orchestrator errors on this crate: **37 → 38**.

Mutants on this pass: **M45, M46, M48–M51 and a re-expressed M26, all killed by named tests.** Two survivors on the
first run: M46 (my "outside `[lib]`" fixture used the string `"true"`, which neither reading refuses — it needed the
boolean) and M47, **which is equivalent and is recorded as such**: the value read from the raw line instead of the
blanked one gives the same answer on every valid `key = value` line, because a boolean never starts with a quote and
a string does under both readings; run against the whole guard suite, **49 / 0** — no test can tell it from the
original. Not a kill, not a gap.

| Gate at `fbe3bc5` | Result |
|---|---|
| CI's nightly (`nightly-2026-12-10`, installed here in §15.10), run first | fmt exit 0; five-crate all-targets Clippy exit 0; workspace Clippy exit 0; `cargo test -p karpal-optics` **283 / 0 / 7** |
| local nightly | crate **283** / 0 / 7; workspace **1,695 / 0 / 12 / 75**; discovery + lonis 150; both Clippy lines exit 0; rustdoc exit 0, 0 unresolved; no_std exit 0; mdBook both exit 0, 0 lines, books untouched; `PROPTEST_CASES=4096` 283 / 0, no regressions file |
| three real packages from this tree | with the metadata table; with `.workspace` in its description; plain — each unpacked beside a known optics page and the workspace README, each **283 / 0** |
| copy | regenerator, then `cmp` on two non-empty files: byte-identical |
| mutants, all three sets on this code | round 6's M17–M30: killed (M22, M26 re-expressed for the rewritten functions); round 7's M31–M44 + M22′: killed; this pass's six: killed; M47 equivalent |
| committed snapshot, both toolchains | crate tests **283 / 0** each; CI-nightly all-targets Clippy exit 0 |

### 15.12 A number quoted from the set, not from the line (`c97ee6a`)

Before posting the round-6 triage, three of its statements were checked against the tree rather than remembered. Two
held. The third: "`dependencies_do_not_reexport_this_crate` checks 2 workspace crates, 45 source files" — written in
§14, in the migration row and in the round-7 contract since `3c81545`, and true of the **set**. The **line the test
prints** said "1 workspace crates (karpal-core, karpal-profunctor)": `len() - 1`, a leftover from the reading that
had counted the crate under test as its own dependency (§15.9's double count), removed by subtraction when the set
was corrected. The command had been run each time; the names had been read; the number beside them had not.

`c97ee6a`: the count and the names come from one list, so they cannot disagree, and the count is asserted against
the set. No mutant is offered for the print: a number derived from the list it describes is fixed by construction.

**Error 39.** *A number quoted from what was believed, beside the command that printed it.* This is doctrine 17
("report numbers only with commands") obeyed in letter: the command ran, and its output was not read to the end.
Lesson: when citing an instrument's line, copy the line. Orchestrator errors on this crate: **38 → 39**.

## 16. Round 7 (2026-12-11) — six P1, one P2, two P3: a reader that knew what its author remembered, a package that read its unpacker's file, a check tested nowhere

The reviewer's moment `audit-karpal-optics-r7` (gpt-6.1-sol) ran against docs `095eddf` / code `c97ee6a`. It died once
on the provider's content filter after 7m18s, was resumed once (checkout verified untouched, scratch intact), and
finished: **6 P1 / 1 P2 / 2 P3 — not converged.** Every finding was reproduced before it was adopted — on the real
checkout and in real `cargo package` artifacts, in a detached worktree at `095eddf` — and every one was adopted;
none was refuted. The fixes are `a7e2ac14`; then, for two things I found in my own fixes while writing the next
contract, `1ae63a1` (§16.11) and `32218de` (§16.12).

### 16.1 Findings and dispositions

| Id | Sev | The finding | Reproduced as | The fix |
|---|---|---|---|---|
| R7-1 | P1 | `$m` followed by a combining mark (U+0301) read as `$m`; the `!` after it was not seen; a macro declared a file module through that metavariable | guard 49 / 0 on the fence; doctests 39 / 0 with the module file present, 38 / 1 without | names are read in **ASCII** ([`is_name_char`]); a non-ASCII character beside a name is a refusal ([`unreadable_name`]) |
| R7-2 | P1 | a packaged crate read `../netlify.toml` — its unpacker's | the deployment test in a real package beside a foreign `netlify.toml` | a package's **root is the crate** ([`GuardPaths`]); the deployment file is a function of the paths ([`deployment_file`]); the guard's source is scanned for any other way up |
| R7-3 | P1 | `["dependencies"]` read as an empty header: "0 workspace crates, 0 source files" — and a source naming the crate still passed | exactly that line printed; control failed | the **TOML parser** (§16.2) |
| R7-4 | P1 | `'proc-macro' = true`, `['lib'] proc-macro = true` compiled as proc-macro crates and were walked past | `dependency_closure` returned `Ok` for three of four spellings | `proc-macro` / `proc_macro`, a key of `[lib]`, however spelled, quoted or dotted — and `proc-macro` in `crate-type` (§16.11) — read from the parsed manifest; every spelling compiled |
| R7-5 | P1 | the four-quote string ending `cargo package` writes read as a string left open; a genuine package refused | **46 passed / 3 failed**, "string opened at byte 1082 is never closed" | the parser; the same package is 286 / 0 |
| R7-6 | P1 | a dependency's macro ` ${concat(karpal_, optics)} ` reached the crate from a source that did not contain the name | guard 49 / 0, "2 workspace crates … 45 source files"; doctests 37 / 0 | [`can_assemble_a_name`]: `${` or `$$` in a dependency's source is a refusal; a source is read where the crate's manifest says, and may not `include!` or declare a module path (§16.12) |
| R7-7 | P2 | the production filter over dependency sources lived in the real-tree test alone; disabled, 49 / 0 | the first (production) occurrence mutated → 49 / 0 | one entry point, [`check_dependency_sources`], for the real tree and every fixture |
| R7-8 | P3 | §15.5's void-run counts disagree (six, seven; fourteen in §15.6) | read | §15.5 rewritten: the count is **not on record** and no total is asserted (§16.6) |
| R7-9 | P3 | the package regression still said the known pages were "listed present-or-not" and asserted a vacuous `all` | read | it asserts the empty list it has |

[`is_name_char`], [`unreadable_name`], [`GuardPaths`], [`deployment_file`], [`can_assemble_a_name`] and
[`check_dependency_sources`] are in `karpal-optics/tests/book_examples_sync.rs` at `a7e2ac14`.

### 16.2 A parser, not a reader (R7-3, R7-4, R7-5)

Rounds 6 and 7 fixed the manifest reader four times, and each time the reviewer found the next spelling it did not
know: `.workspace` inside a value; a string left open; an empty package name; then a quoted table header, a quoted
key, and the four-quote ending. Every one of those is ordinary TOML. A reader written in the test knows what its
author remembered; the `toml` crate knows TOML.

So the blanker (`without_strings_and_comments`), the free-form-table rule (`is_free_form_table`), the pairing of
keys from the blanked line with values from the raw one, and the two-spelling proc-macro test are **deleted**
(doctrine 34: when a later fix covers an earlier guard's case, the earlier guard goes in the same commit). What they
were -- 125 lines of manifest reading and 48 of dependency reading -- became [`parse_manifest`] (50
lines: `Err` when the file cannot be read or is not TOML, a `toml::Table` otherwise) and the rules on top
of it:

- **Inheritance** ([`inherits_from_a_workspace`]): a key called `workspace` with the value `true`, read per table —
  free-form in any `metadata` table and under a `workspace` table. Quoting and dotted keys are the parser's
  business now: `version."workspace" = true` inherits; `['dependencies'] karpal-core = { 'workspace' = true }`
  inherits.
- **Dependencies**: the three tables cargo reads, at the root and under each target; a dependency named inline or
  by its own table (`[dev-dependencies.renamed]`) is one entry; `path` and `package` are strings or a named
  refusal; an empty package name is a refusal (it would stand for the root itself); any other table whose name says
  "dependencies" is refused, never skipped. The directory a `path =` points at is the one walked
  (`vendor/core`, and that crate's own `../../inner`), not `<root>/<name>`.
- **Proc-macro** ([`declares_proc_macro`]): a key of `[lib]`, or the target's `crate-type`. Its doc says cargo
  honours six spellings of the key and the list; that is compiled, not assumed: six proc-macro crates —
  `proc-macro`, `proc_macro`, `'proc-macro'`, `"proc-macro"`, `['lib']`, and `lib.proc-macro = true` before any
  table header — built to six host `.so` artifacts whose macros a dependent crate invoked; `proc-macro = false`
  built to an `.rlib`, and the same invocation failed with E0433. The `crate-type` form is §16.11.
  (A dotted key *after* a table header belongs to that table — `[package.lib]` is not `[lib]` — which is a
  fixture's false premise I wrote and the reader corrected: error 44.)

`toml` was already in the lockfile (`1.2.2+spec-1.1.0`, through `karpal-discovery`'s `toml = "1.1"`). It is now a
dev-dependency of this crate — a pure library, no macros — and is named in the guard's one assumption beside
`proptest` and `pulldown-cmark`: **three registry packages, four dev-dependencies** (two `pulldown-cmark`
versions). The printed line says both counts.

### 16.3 Names in ASCII (R7-1)

A Rust identifier may continue with any non-ASCII character. The guard does not enumerate them. It reads a name as
ASCII letters, digits, `_`, `#` (and a leading `$`), and **refuses a non-ASCII character beside one**: where such a
name ends is not the guard's to know. That covers every continuation Rust allows, valid or not, and can only
over-refuse. It applies in both places a name is read — after `$` and after `mod`. An ASCII name is still read as
far as it goes, and what follows it decides: `$m:ident => { }` and `$m (x)` are not refused. The rule's own
non-ASCII counterpart — `$名:ident => { }`, `$m` + a mark, with no `!` — is refused too, and is pinned: with
non-ASCII letters read as name characters those were the only inputs that told the two rules apart (M57).

### 16.4 A package locates itself in one place (R7-2) — and the fix's own mirror

A package's root is the crate; `GuardPaths::repository` is the one place the crate directory is located; the
deployment file is read through the paths. To keep it so, the guard's **own source is scanned on every run**
([`every_path_above_the_crate_comes_from_guard_paths`]).

The first scanner looked for `CARGO_MANIFEST_DIR`, the four characters `".."`, and `/..`. Its comment claimed every
path above the crate. It would not have seen `join("../netlify.toml")` — the dots are followed by `/`, not a quote —
nor a `.parent()`, an `ancestors()`, a `PathBuf::pop`, a `format!("{a}..{b}")`, or `Component::ParentDir`. I found
this reading the scanner against its own comment before running its mutants; it is the same shape as the findings
it exists for. The rule now sees: the crate's location read from the environment; a string holding `..`, in any
spelling; `.parent()`, `.ancestors()`, `.pop()`, `ParentDir`. Each allowance is named with its reason —
`repository`; `write_under`, the fixture writer, whose parents are of paths under a root it is given; the
dependency-walk fixture, whose manifests name fabricated sibling crates; this file's own
`include_str!("../book-examples.md")`, which resolves beside `tests/`, inside the crate; and `.pop()` on three
named non-paths (a `String`, two `Vec`s).

Two things back the rule, because on a clean file a hollow rule sees nothing and passes:

- **Seven stray forms, one at a time**, injected into a function outside the allowances — `join("../…")`, `parent()`,
  `format!("{a}..{b}")`, `ancestors()`, `PathBuf::pop`, `env::var("CARGO_MANIFEST_DIR")`, `Component::ParentDir` —
  each failed the test **naming its line**, and the restored file passed (`scanner_sensitivity.log`).
- **A corpus inside the test**: one line per way of going up must be seen; `1..2`, `a..=b`, `join("src")`,
  `canonicalize()` must not be.

What the rule still is not: a type checker. A way up written without those tokens — bytes assembled into a path —
is not seen.

### 16.5 One entry point; the two things a dependency's source can carry (R7-6, R7-7)

"Does not mention this crate" did not imply "cannot assemble its name": a `macro_rules!` body holding
`${concat(karpal_, optics)}` expands to the name where it is invoked. So the check refuses a dependency source that
**contains `${` or `$$`** — tokens, not phrases, so a doc comment holding `${` is refused as well. On the real tree
this costs nothing: 0 of the 45 dependency source files contain either.

**What a dependency's source is** was the next question, and §16.12 is its answer: the files under the directory of
the crate's library target, wherever its manifest says that is; and nothing in them may `include!` another file or
declare a module path, because text reached that way is text the walk does not read.

And the whole check — walk, read the closure's sources, refuse, report — is one function of two directories,
[`check_dependency_sources`]. The real tree and every fabricated tree go through it. The fixtures that turn on it:
a source naming the crate; three that can assemble the name (a `concat`, a `$$`, one in prose); a clean tree (the
report's crates, file count and registry list asserted); a renamed package that *is* assumed (judged by the
package, not the alias); an unnamed one; the crate named as its own dependency; a build-only dependency (not a
doctest's); the crate inside a closure (never read as a dependency's source). With the production filter disabled
on the real checkout, the fixture is what fails.

### 16.6 Prose (R7-8, R7-9)

§15.5's void-run paragraph gave three counts for one unlogged run. They cannot be reconciled from evidence: the
pre-correction driver's output was overwritten in place when the driver was corrected. The paragraph now says the
count is not on record, names what *is* evidenced (the corrected driver and its rerun: 14 entries, 13 killed, 1
refused), and asserts no total. A faulty instrument's output is kept from now on.

The package regression asserted `.all(known)` over a list a package makes empty. It asserts the empty list.

### 16.7 Mutants this round — 67 applied, 67 killed by a named test

Labels are the drivers' own (by pass), not renumbered into the M-series; M52–M57 continue it. A mutant is applied
only if exactly one anchor matched, and one that did not compile is **INVALID — not a kill, not a survivor**.

**Pass A, names (M52–M57):** a mark beside a metavariable's name not seen · `$` not a name's first character · a
mark continuing a module's name not seen · a word boundary taken inside a non-ASCII word · `#` not a name
character · non-ASCII letters read as name characters.

**Pass B, the package (15):** the root left as the parent · the deployment file read beside a package · a missing
deployment file read as a skip · an unreadable one read as a skip · the scanner's rule seeing nothing · each of its
six tokens dropped in turn · only the bare `".."` seen in a string · the fixture writer's allowance removed · the
named non-path pops not allowed · the in-crate `include_str!` not allowed.

**Pass C, the parser (26):** inheritance read outside free-form tables · free form by `metadata` only · by
`workspace` only · not read below the top table · proc-macro by the hyphenated key only · its value not compared ·
another table read for `[lib]` · an empty package name accepted · the package not defaulted to the name · `path`
never read · a path dependency resolved by name · an unknown dependency-like table skipped · dependencies under a
target not read · build dependencies and dependencies' dev dependencies visible · a non-workspace normal dependency
listed as registry · the crate's own sources read as a dependency's · `toml` not assumed (the real tree kills it) ·
`pulldown-cmark` not assumed (the real tree) · a manifest that is not TOML read as empty · every manifest read as
normalised · an unwalkable one read as a package's · a proc-macro crate by `crate-type` not seen · one by its key
not seen · `crate_type`, the older spelling, not read · any crate type read as `proc-macro`.

**Pass E, the entry point (7):** `${` only · `$$` only · an unnamed registry dev-dependency not refused · the crate
among its own dependencies not refused · the file count not reported · the assumption matched by alias · the
crate's own name not removed from the report. (Its two filter mutants, on the name only and on assembling only,
moved with the filter into pass S: S9 and S10.)

**Pass S, what a dependency's source is (13):** `include!` not seen · the word `include` refused, prose included · a
path attribute not seen · any attribute beginning with `path` refused · a library at the crate's root read under
`src/` · one in its own directory read under `src/` · a library outside the crate's directory not refused · the
location compared without being resolved · a library path that is not a string read as `src` · the entry point's
offences back to the name only · the name not looked for in a source · sources read under `src/` whatever the
manifest says · a dependency with no sources walked as clean.

Two survived the first run and were not argued away. **B1** — a package's root left as the parent — survived because
no fixture asserted the root at all; one assertion was added. **E8** — the assumption matched by alias — survived
because nothing drove a renamed assumed package through the whole check; one fixture was added. Five first-pass
entries were INVALID and one REFUSED: mutant texts and anchors of mine, re-expressed, then killed.

### 16.8 My errors this round (40–51)

40. **Numbers recorded without their commands.** "Workspace 1,695 / 75 suites" had no command beside it. It was
    `cargo test --workspace --all-features`. CI's line is plain `cargo test --workspace`; rerun that way the total
    was 1,657 / 74, and for a moment a difference of 38 tests looked like a regression in other crates. The record
    now carries the command with every number.
41. **A cleanliness claim without its command.** Before round 7 was dispatched I wrote that the checkout had "0
    untracked changes". Four untracked plan files and a `.pi/` directory were there, dated 8 June – 8 December. The
    check that produced the claim is not on record, so what it looked at is unknown.
42. **A filter hid the lint result.** The first Clippy run of the new code was piped through `grep -A12 | head -150`;
    the visible lines were cargo's manifest warnings, and the exit code — 101, three errors in the new code — was in
    the tail. It was read at the end, and fixed before any push. `01a526d` (§15.10) was this failure completed.
43. **An invalid verification run, nearly read as evidence.** The first replay script had four faults of mine — a
    closing quote misplaced in two `tar` lines, a regex aimed at the wrong manifest, a `restore` that reverted the
    fix itself, a macro written without its feature attribute — and three of its lines described the *unfixed* tree
    ("0 workspace crates", 49 guard tests). Recognised because those numbers were the reviewed HEAD's. The second
    run is the one of record (`verify_final.log`); the first is kept (`verify.log`).
44. **Fixtures encoding false premises.** A dotted key appended after `[package]` (it belongs to that table); a
    closure's crates asserted by package name where the report says directory name; one expectation written for six
    different manifests; two entries that redefined a key the parser refuses to duplicate. Each failed its own test;
    the instrument worked.
45. **A fix whose mirror I had not looked for** (doctrine 38): the scanner of §16.4, narrower than its comment.
46. **Doc claims without probes.** A `$!` bullet added to the "probed and found not to compile" list from the
    reviewer's observation, not from a compile — removed. "Cargo honours six spellings" stood on my reading of
    cargo's source — compiled (§16.2).
47. **My own fix's other form, looked for only by the next contract.** Round 7's contract asks of every "fixed":
    *what other form does the construct have?* I asked it of the reviewer's findings and not of my R7-4 fix until
    §16.11's probe; the fix had gone in with a doc comment naming six spellings as if they were the construct.
48. **A run voided by the environment the previous command left.** The replay script was started from a shell in
    which `CARGO_TARGET_DIR` had been exported for a snapshot: `cargo package` reported exit 0 and wrote its
    artifact elsewhere, and four package sections reported "exit 0" beside files that did not exist. Nothing from
    that run is cited; the script now runs with the variable unset.
49. **A fix drafted with a step up a directory.** `source_root`'s first draft took the library's directory with
    `.parent()`. The scanner of §16.4 refused it before any test ran — the fix's own instrument, on its author.
    The rewrite takes the declared path without its last component and resolves both paths before asking whether
    one lies inside the other; the draft's lexical `strip_prefix` would have let `src/../..` through.
50. **A fixture asking the wrong function.** "A dependency with no sources" was put to the walk, which is closed
    there; the refusal lives in the read. The closure came back `Ok` and said so.
51. **Replay patterns older than the code.** The replay script's `grep` patterns and its R7-7 mutation anchor
    predated the new message and the moved filter. One line printed the *unmutated* check's failure under the
    R7-7 heading, with the mutation step's own `AssertionError` beside it. Read, not cited; the section was
    rewritten to disable each production arm in turn.

### 16.9 Gates after the round-7 fixes (`a7e2ac14`, `1ae63a1`, `32218de`)

Each row is the command that produced the number. Both toolchains were run: **CI's** (`nightly-2026-12-10`,
1.102.0-nightly) and **local** (`1.101.0-nightly`, the one `rust-toolchain.toml` resolves).

| Gate | Command | Result |
|---|---|---|
| karpal-optics, both | `cargo test -p karpal-optics` | **286 / 0 / 7 ignored** at each of the three commits, 4 suites = 196 lib + **52 guard** (+1 ignored regenerator) + 38 doctests (283 + 3) |
| workspace, features on, both | `cargo test --workspace --all-features` | **1,698 / 0 / 12 / 75 suites** (1,695 + 3), on each toolchain |
| workspace, CI's line, both | `cargo test --workspace` | 1,658 / 0 / 12 / 74, on each toolchain |
| discovery + lonis, both | `cargo test -p karpal-discovery --features lonis` | 150 / 0, 24 suites, on each toolchain |
| Clippy, both CI lines, both toolchains | `cargo clippy --workspace -- -D warnings`; the five-crate all-targets line | exit 0, exit 0, four times — after three errors in the new code were read and fixed (error 42) |
| fmt, both | `cargo fmt --all --check` | exit 0 |
| rustdoc | CI's line with `-D warnings -D missing-docs` on both toolchains; `cargo doc --workspace --no-deps` | exit 0, **0 unresolved**, all three |
| no_std, both | `cargo build --no-default-features -p karpal-core -p karpal-profunctor -p karpal-topos` | exit 0 on each toolchain |
| mdBook 0.5.3 | `mdbook build book`, `mdbook build book-ja` | exit 0, 0 warning or error lines each; books untouched |
| property, both | `PROPTEST_CASES=4096 cargo test -p karpal-optics` | 286 / 0 on each toolchain; no `proptest-regressions/` |
| four real packages | `cargo package -p karpal-optics`, each unpacked into a **fresh** directory: plain; description saying `.workspace`; a metadata `workspace` key; the four-quote ending (retained in the packaged manifest) | **286 / 0 / 7 each**, published `karpal-core` 0.9.1; run at each code commit's tree (`verify_final.log`, `verify_1ae63a1.log`, `verify_32218de.log`) |
| a package beside a foreign `netlify.toml` | the plain package, an unknown mdBook version pinned beside it | whole guard **52 / 0 / 1** (was a failure) |
| the reviewed inputs, on the real checkout | R7-1's fence; R7-6's macro; R7-3's header, with and without a source naming the crate; R7-7's filter disabled | each refused by name; the header reads "2 workspace crates (karpal-core, karpal-profunctor), 45 source files"; with the filter off, the fixture fails |
| the copy | the ignored regenerator, then `cmp` against a non-empty before-file | byte-identical, **42,266 bytes** (header edited by hand: the non-ASCII rule, the two refusals, three packages) |
| the books | `inventory.py` | 98 pages, 823 fences, **667 runnable rust**, 0 `mod`, 0 `include`, 0 `path =`, 1 `$` (`reference/arrow-family.md`) |
| committed snapshot | each of `a7e2ac14`, `1ae63a1`, `32218de` checked out in a detached worktree: crate tests, both Clippy lines, fmt, rustdoc | 286 / 0; all exit 0, both toolchains; worktree clean, each time |
| mutants | three drivers; each refuses unless exactly one anchor matched | **67 applied, 67 killed** (pass A 6, B 15, C 26, E 7, S 13), 0 survived, 0 invalid, 0 refused (after re-expression) |
| CI on the fixing SHA | read after completion | see the triage comment on PR #189 |

### 16.10 What is not claimed

The token rule is still a convention with a stated boundary, not a parser of Rust: five sequences refused in the
books, two more in dependency sources; it over-refuses on raw text by design (a `$ {` in a string, a doc comment
holding `${`). The scanner of §16.4 sees tokens, not types. **Three registry packages are assumed, not certified** —
`proptest`, `pulldown-cmark`, `toml` — and nothing here audits what they export. A hand-normalised checkout with a
stray marker is still indistinguishable from a package by the two facts. The filesystem work ran on Linux as uid
1000. For a `crate-type = ["proc-macro"]` target `cargo metadata` reports `crate_types: []`; it is the compile —
a host artifact whose macro a dependent invoked — that §16.11 rests on, not metadata. A package still cannot compare copied book bodies against books it does not contain.

The parser settles TOML, not cargo: a manifest that is valid TOML and says something cargo rejects (`package = ""`,
say) is refused here by a rule written for it, and one nobody has written a rule for would be read as it parses. And
"a dependency's source" is a rule about tokens: the files under the library's directory, read whole, refused for four
sequences. A proc-macro crate among the *assumed* registry packages, or text reached by a construct nobody has
written a rule for, is outside it.
Forwarded unchanged: the floating nightly; **74** runnable `karpal_std` fences in the books that no test in this
repository compiles (crate 16 / Phase 17); the karpal-verify feature guide versus CI's `--no-default-features`.

### 16.11 Own finding, before round 8 was dispatched (`1ae63a1`)

Round 7's contract asks of every "fixed": *what other form does the construct have?* Asked of my own R7-4 fix, the
answer was immediate. The construct is "a proc-macro crate"; `a7e2ac14` decided it by the `[lib]` key alone. Cargo
makes a crate a proc-macro crate a second way — `proc-macro` in the target's `crate-type` (`crate_type` before the
2024 edition) — and only linted it ("should only specify `proc-macro = true`") while building it as one. Compiled
to be sure, not read: two such crates, hyphen and underscore, each built to a host `.so`, and a dependent that
invoked both macros failed with E0428 — *the name `installed` is defined twice* — which is the two expansions
meeting. Neither says `proc-macro = true`.

Why it matters more than a missed spelling: a proc-macro crate is ordinary Rust. It can hold no literal name and no
`${`, and still emit this crate's name at run time — `format!(…).parse::<TokenStream>()`. The refusal of a
proc-macro crate in the closure is by **what it is**, not by its text; text is what the source check is for. A
closure that walked one as an ordinary workspace crate was checking text where only the crate's kind decides.

[`declares_proc_macro`] reads both ways. Three positive spellings of `crate-type` and two negatives are fixtures
(ordinary crate types; the key as a string, which cargo rejects). Mutants C23–C26 on the new arms are killed by
name. The rest of the gates are unchanged: 286 / 0 / 7 on both toolchains, lint and rustdoc 0, four real packages
286 / 0 at `1ae63a1`'s tree.

### 16.12 Own finding, before round 8 was dispatched (`32218de`)

The contract's third question, asked of my own R7-6 fix: *what other form does the construct have?* The construct
was "a dependency's source", and the guard read it as the `.rs` files under `src/`. Rust has a construct whose
purpose is to make a source say what another file says. Reproduced on the real checkout at `1ae63a1`, before
anything was changed: with `include!("../secret.rs");` in `karpal-core/src/lib.rs` and a macro naming
`karpal_optics::SimpleLens` in `karpal-core/secret.rs`, the guard printed **"none naming this crate … 45 source
files" (52 / 0)**, and with `karpal_core::r7_optic!();` in the copy the doctests ran **38 / 0**. A fence on a book
page could reach this crate, compile, and be inventoried by nobody. Rounds 6 and 7 had written "none's source
mentions this crate" six times.

The same gap had two more shapes: a library its manifest puts somewhere other than `src/` (read in the wrong
place, or "no sources" where there were some), and a module read through a `#[path = "…"]` attribute.

- **Where**: under the directory of the crate's library target — `[lib] path`, else `src/` — located without a
  step up from anywhere, required to exist, and to lie inside the crate's own directory once both are resolved.
- **What**: four things refuse a file, each named in the message with its file: it names this crate; it can
  assemble the name; it invokes `include!` — the word, then trivia, then `!`, so `include_str!` does not, nor
  does prose that happens to say "include" (twice in `karpal-core` today; neither dependency uses `include_str!`);
  it carries a `#[path = …]` attribute — so an attribute that merely begins with `path`, an ordinary `path = …`
  assignment and a plain `mod tests;` do not.

On the real checkout each production arm was disabled in turn, with a source carrying both a name and an
`include!`: the fixture fails either way (`verify_h.log`). Pass S is thirteen mutants on these arms, all killed.
The rest is unchanged: 286 / 0 / 7 on both toolchains, lint and rustdoc 0, four real packages 286 / 0 at
`32218de`'s tree.

What is still not claimed is in §16.10: the rule sees tokens. A proc-macro crate among the assumed registry
packages — the ones the guard *assumes* about — can emit any name at all, and that is the assumption's cost, stated.
