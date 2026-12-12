# Unit plan — audit `karpal-optics`, unit 2: tests that would notice

**Crate 5 of the 0.10 audit · PR #189 · after unit 1 (the uniform representation) has landed and been verified.**
**Branch:** `chore/audit-karpal-optics` (main working tree; edit directly; **no git state changes**).
**Touch only:** `karpal-optics/src/**` (test modules and test-support items), `docs/plans/audit-0.10-karpal-optics-mutants.md` (new). **Do not** change any public signature, doc law, or non-test logic — if a test cannot be written without changing logic, STOP and report. Runs after unit 1; coordinate with nobody.

## 0. What this unit closes

| Finding | Measured today |
|---|---|
| **F4 (P1)** | No test ties `get_all` to `modify_all`. An incoherent traversal (empty reader, map updater) passes both update laws. |
| **F11 (P2)** | Mutants surviving 72/72: `Fold::then` ignores inner; `ComposedFold::fold_map` → empty (now `Fold::then`'s result / `Fold::fold_map` on a composed fold); `Iso::to_fold` → empty; `Iso::to_traversal` reader → empty; `Prism::to_fold` → empty. r1 adds: `Traversal::set` on a composed traversal panics when visited; `Iso::to_setter` always panics. |
| **F12 (P2)** | Iso GetPut law asserts in 9.8–13.3% of generated cases (longest string round-tripped: 4–8 bytes). |
| **F13 (P2)** | Four fixtures named "iso" are not isomorphisms: `string_bytes_iso` (backward `unwrap`s; the only instance the Iso laws run on); `i32 ↔ f64` via `as` ×2 (`review(3.14) == 3` asserted — the violated law, exhibited); `celsius_fahrenheit_iso` (`review(get(0.1)) = 0.09999999999999984`). |
| r1 survivors | `age-fixture-clamp-1001`, `age-fixture-mod-1000`: the lens-law fixtures never probe a boundary. |
| F5 / R1-19 | Setter Composition and Prism failure preservation were untested (unit 1 adds first tests; this unit makes them properties). |

Doctrine carried from the four closed crates: **a law test must instantiate the written equation**; **adversarial verification** — ≥ 2 instances per law, and for anything quantified over interpreters, ≥ 2 interpreters (`FnP`, `ForgetF<_>`); **exhaustive corner enumeration** where the domain is small; **false law statement = P1**; clear `proptest-regressions/` between mutation runs; **prove a mutation applied** before trusting its result.

## 1. Fixtures (F13)

Replace, in `iso.rs` tests:

```rust
/// Exact, polymorphic: (A, B) ↔ (B, A).
fn swap_iso<A: Clone + 'static, B: Clone + 'static>() -> Iso<(A, B), (A, B), (B, A), (B, A)>
// forward: |p: &(A, B)| (p.1.clone(), p.0.clone()); backward: |p: (B, A)| (p.1, p.0)

/// Exact: String ↔ Vec<char>.
fn chars_iso() -> SimpleIso<String, Vec<char>>
// forward: |s: &String| s.chars().collect(); backward: |v: Vec<char>| v.into_iter().collect()

/// Exact on u8: wrapping successor ↔ wrapping predecessor.
fn succ_iso() -> SimpleIso<u8, u8>
// forward: |b: &u8| b.wrapping_add(1); backward: |b: u8| b.wrapping_sub(1)
```
Delete `string_bytes_iso`, `celsius_fahrenheit_iso`, and both `i32 ↔ f64` "iso"s (`getter.rs`, `review.rs` tests — use `succ_iso` or `chars_iso` there). If a deleted fixture's test was really about `Getter`/`Review` behaviour, keep the test with a genuine iso.

Also replace the `Shape::Circle(f64)`/`f64` fixtures' law use with exact arithmetic where a law is asserted: use `r: i64` radii in law tests (keep an `f64` fixture only for behaviour tests that do not assert a law). Same for `Point { x: f64 }` in `getter.rs` — the dead field `y` is read or removed (clippy).

### 1b. The capturing fixtures unit 1 introduced are not lawful instances — replace them (found while verifying unit 4)

Unit 1 added "captures runtime data" fixtures from the orchestrator's plan; three of them violate the laws now written on their types. They are used only for behaviour assertions today — which is exactly how they slipped — so each replacement must come with a **law test**, not just a behaviour test.

| Fixture (today) | Why it is not an instance | Replace with |
|---|---|---|
| `lens.rs` `index_lens(index)` on `Vec<i32>` — `v[index]` | panics for `index >= len` — not total | `fn chosen_field_lens(first: bool) -> SimpleLens<Pair, i32>` on `#[derive(Clone, Debug, PartialEq)] struct Pair { a: i32, b: i32 }`: getter returns `a` or `b`, setter replaces the chosen field. Total for every `first`; a field lens. |
| `prism.rs` `big_circle_prism(min_radius)` — `Circle(r) if r >= min` | its builder `Circle` never matches for `r < min` — violates law 1 (ReviewPreview) | `fn chosen_variant_prism(first: bool) -> SimplePrism<Either, i32>` on `#[derive(Clone, Debug, PartialEq)] enum Either { L(i32), R(i32) }`: the variant prism for the run-time-chosen variant (`match_` → `Ok(x)` for the chosen variant, `Err(s)` otherwise; `build` constructs the chosen variant). |
| `iso.rs` offset iso — `*n + offset` / `n - offset` | overflows at the `i32` bounds — not total | the same iso with `wrapping_add` / `wrapping_sub` (a genuine bijection on `i32`). |

For each replacement: keep the behaviour assertions, **and** add the type's laws as a proptest over generated inputs for **both** run-time choices (`capturing_lens_satisfies_the_laws`, `capturing_prism_satisfies_the_laws` — all three laws including failure preservation, `capturing_iso_satisfies_the_laws` over `any::<i32>()`). Record in the mutants file that the originals were unlawful fixtures introduced by the audit itself (unit-1 plan), and that the README and `Lens` doc examples were corrected in `9342933`.

## 2. Law generators that assert (F12)

- `law_roundtrip_forward_backward` / `law_roundtrip_backward_forward`: generate `String` with `"[a-zA-Z0-9]{0,24}"` (or `prop::collection::vec(any::<char>(), 0..24)` → `String`) and remove the `if let Ok` skip. Add an assertion-rate check once (a `TestRunner` + counters probe, as a `#[test] #[ignore]` named `law_assertion_rate_report`, printing the rate; run it manually, record ≥ 99% in the mutants file).
- Lens laws on `Person { name, age: u32 }`: generate `age in any::<u32>()` (full range) and `name in "[a-z]{0,12}"`. PutGet/GetPut/PutPut over the full `u32` range kill the `clamp-1001`/`mod-1000` fixture class.
- **Exhaustive corner enumeration** (core-audit doctrine) for one lens, one prism, one iso: define `u8` fixtures and enumerate all 256 inputs (× all 256 replacement values where the law has one; × 256² for PutPut = 16.7M cheap iterations — acceptable; if it exceeds ~2 s, enumerate `0..=255` for `s` and `b1` and a corner set for `b2` `{0, 1, 127, 128, 254, 255}` — say which).
- **Measure**: after your changes, run the assertion-rate probe for every proptest law in the crate and list the rates in the mutants file. A law below 99% is not done.

## 3. The coherence harness (F4) — `traversal.rs` tests (or a `#[cfg(test)] mod coherence`)

```rust
/// Law 3, first half: get_all(&s) enumerates exactly the foci over(s, k) visits, in order,
/// with multiplicity. A: Clone + PartialEq + Debug.
fn assert_get_all_matches_modify_all<S, A, B, T>(trav: &Traversal<S, T, A, B>, s: &S)
where S: Clone, A: Clone + PartialEq + std::fmt::Debug, B: Clone, T: std::fmt::Debug
{
    let visited: std::cell::RefCell<Vec<A>> = std::cell::RefCell::new(Vec::new());
    let k = |a: A| { visited.borrow_mut().push(a.clone()); /* a replacement: */ a_to_b(a) };
    let _ = trav.over(s.clone(), k);
    assert_eq!(visited.into_inner(), trav.get_all(s));
}
```
(`a_to_b` — for the test's `SimpleTraversal<A>` it is the identity; write the harness for `SimpleTraversal<S, A>` first and note the polymorphic generalisation in a comment.)

```rust
/// Law 3, second half: the result depends on s only through the values k returns for the foci.
/// k1 and k2 that agree on get_all(&s) must yield the same over(s, ·).
fn assert_result_depends_only_on_foci<S: Clone, A: PartialEq + Clone, T: PartialEq>(trav: &SimpleTraversal<S, A>, s: &S, a0: A)
// k1 = |a| a0 ; k2 = |a| if trav.get_all(s).contains(&a) { a0 } else { a }   (differs off-focus)
// assert_eq!(trav.over(s.clone(), k1), trav.over(s.clone(), k2));
```
Apply both to **every** traversal fixture in the crate (`vec_each_traversal`, the nested-vec composition, `Lens::to_traversal`, `Prism::to_traversal` match + non-match, `Iso::to_traversal`, every 2- and 3-deep composite) on generated inputs (`Vec<i32>` 0..12 elements, `any::<i32>()`).

**Test of the harness (law-teeth):** `incoherent_traversal_is_rejected_by_the_harness` builds `Traversal::new(|_| Vec::new(), |v: Vec<i32>, f: &dyn Fn(i32)->i32| v.into_iter().map(f).collect())` and asserts (a) it passes `over(s, |x| x) == s` and the composition law, (b) `assert_get_all_matches_modify_all` **panics** on it (use `#[should_panic]`), (c) `transform::<FnP>` and `transform::<ForgetF<String>>` disagree (`[2,4,6]` vs `""`). Name it so the mutant record can cite it.

**Interpreters:** every traversal law that can be stated through `transform` is checked through both `FnP` and `ForgetF<String>` (r1: "a law checked through one profunctor does not establish a universal claim"): e.g. `transform::<ForgetF<String>>(|x| x.to_string())` on a coherent traversal equals `get_all(s).iter().map(ToString::to_string).collect()`.

## 4. Cover the untested surface (F11) — every one gets a test that observes the behaviour

`Fold::then` (2- and 3-deep; ordering: outer then inner, with distinguishable elements), `Fold::fold_map` on a composed fold, `Iso::to_fold`, `Iso::to_traversal` (reader *and* updater), `Iso::to_setter`, `Iso::to_prism`, `Prism::to_fold` (match and non-match), `Traversal::set` on a composed traversal (constant visited at every focus), `Traversal::to_setter`, `Getter::to_fold`, `Setter::then`, `Review::then`, `Fold::{any,all,find}` on composed folds. For each: assert on an input where a wrong result is distinguishable (not all-equal elements; not a constant function).

## 5. Laws as properties — ≥ 2 instances, teeth included (F5, R1-19, and every documented law)

For each law in the crate docs (unit 1 wrote them on the types):
- ≥ 2 distinct lawful instances (different source types), property-tested on generated inputs.
- **Teeth:** an unlawful instance violating exactly that law, and a test asserting the property fails for it (`#[should_panic]` on a helper, or an `assert!` that the law expression is false). One per law: Lens GetPut-only, PutGet-only, PutPut-only (construct one: e.g. a setter that depends on the old value in a way that preserves GetPut and PutGet but not PutPut — if you cannot construct a PutPut-only violator that keeps the other two, say so and use one violating PutPut plus one other, labelled); Prism ReviewPreview-only, PreviewReview-only, **failure-preservation-only** (`|s| s.ok_or(Some(99))`-style — satisfies 1–2); Setter Composition-only (`|s, f| s + 2 * (f(s) - s)`); Traversal Identity-only, Composition-only, coherence-only (§3); Iso roundtrip (either direction); Fold fold_map-morphism.
- Put these in a `mod law_teeth` per file, each test named `<law>_<violator>_is_caught`.

## 6. Mutation record — `docs/plans/audit-0.10-karpal-optics-mutants.md`

Use a scratch harness (a detached worktree is the established pattern: `git worktree add --detach /tmp/karpal-optics-mut2/scratch HEAD`; never mutate the main tree for mutants; a mutant that did not apply is **not** a result — an exact-replace that exits non-zero on a non-unique anchor).

Kill list — every r1/r2 survivor, re-expressed against the unit-1 API (the names changed; the behaviours did not):

| id | mutant (type-correct) | must be killed by (name the tests) |
|---|---|---|
| M1 | `Fold::then` drops the inner enumeration (`take(0)`) | |
| M2 | `Fold::fold_map` returns `R::empty()` | |
| M3 | `Iso::to_fold` reader → empty | |
| M4 | `Iso::to_traversal` reader → empty | |
| M5 | `Prism::to_fold` drops the matched focus | |
| M6 | `Traversal::set` on a composed traversal: constant callback panics | |
| M7 | `Iso::to_setter` modify always panics | |
| M8 | `Lens` fixture setter clamps `1001 → 1000` (violates PutGet at the boundary only) | |
| M9 | `Lens` fixture setter stores `age % 1000` | |
| M10 | `Getter::then` drops the outer getter (`|s| inner_get(s)` on the wrong type is ill-typed — use the closest type-correct relative: outer getter replaced by a constant) | |
| M11 | `Setter::then` applies only the outer modify | |
| M12 | `Prism::then` build applies only the outer build | |
| M13 | `Iso::then` forward applies only the outer forward | |
| M14 | `Iso::to_prism` matcher always `Err` (never matches) — if ill-typed for `T ≠ S`, report the closest relative | |
| M15 | `Traversal::then` `get_all` flat-maps inner then outer (order swapped) | |

Plus two controls that must be killed (age fixture `age + 1`; `Traversal::then` drops inner). For each: applied? (y/n + anchor) · compiles? · 3 runs · failing tests. **Any survivor is a finding against this unit** — add the test that kills it and re-run.

## 7. Gates

```sh
cargo fmt --all --check
cargo clippy -p karpal-optics --all-targets --all-features -- -D warnings      # 0
cargo test -p karpal-optics                                                     # all pass; report count
cargo test -p karpal-optics --doc
PROPTEST_CASES=4096 cargo test -p karpal-optics                                 # all pass at 16× cases
cargo test -p karpal-std                                                        # unaffected
cargo test --workspace
cargo test -p karpal-discovery --features lonis                                 # 150
```
Clear `karpal-optics/proptest-regressions/` between mutation runs (and do not leave one behind).

## 8. Report (final message)

1. Per file: tests added (names), fixtures replaced.
2. Assertion-rate table for every proptest law (before → after).
3. The mutation table, filled: applied/compiles/runs/killed-by — including any survivor and the test you added for it.
4. Any law for which a one-law-only violator could not be constructed (and what you used instead).
5. Any place this plan was wrong, with the compiler's words.
6. No git state changes.
