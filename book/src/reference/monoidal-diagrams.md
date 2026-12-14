# Monoidal Diagrams

String diagrams, monoidal categories, coherence witnesses, and verification — `karpal-diagram` (Phase 13).


## Monoidal Category Traits

`karpal-diagram` provides four monoidal category traits built on `karpal-arrow`:

| Trait      | Super-trait | Key method                                            |
|------------|-------------|-------------------------------------------------------|
| `Tensor`   | `Arrow`     | `tensor(left, right)`, associator, left/right unitors |
| `Braiding` | `Tensor`    | `braid<A,B>()` — swap tensor factors                  |
| `Symmetry` | `Braiding`  | `braid ∘ braid = id`                                  |
| `Trace`    | `Tensor`    | `trace(morphism)` — one pass over a feedback wire, seeded by `D::default()` |

``` rust
use karpal_arrow::{Arrow, FnA};
use karpal_diagram::{Braiding, Tensor, Trace};

// Tensor product
let parallel = FnA::tensor(
    FnA::arr(|x: i32| x * 2),
    FnA::arr(|x: i32| x + 1),
);
assert_eq!(parallel((3, 4)), (6, 5));

// Braiding
let swap = FnA::braid::<i32, bool>();
assert_eq!(swap((7, true)), (true, 7));

// Trace: one pass, with `i32::default()` as the feedback seed
let traced = FnA::trace(FnA::arr(|(a, d): (i32, i32)| (a + d, d)));
assert_eq!(traced(7), 7);
```

`FnA`'s `Trace` is a **seeded single pass**, not a general categorical trace:
the morphism runs once with `D::default()` as the feedback value, so nothing
is iterated to a fixed point. The example holds because `7 + 0` is `7`; it
does not witness the yanking axiom, which `FnA` does not satisfy —
`FnA::trace(FnA::arr(|(a, d): (i32, i32)| (d, a)))` sends `7` to `0`. The
abstract diagrammatic reasoning further down is a separate, checked matter:
the compact-closed cup/cap yanking that `prove_yanking` verifies is about
string diagrams, not about this operation.


## String Diagram DSL

`Diagram` is a runtime string-diagram representation with these node kinds:

- `Identity` — arity-n identity wire
- `Box { label }` — labelled morphism
- `Sequence(a, b)` — vertical composition (`a.then(b)`)
- `Parallel(a, b)` — horizontal composition (`a.parallel(b)`)
- `Swap { left, right }` — braiding node
- `Cup { arity }` — compact-closed unit (I → A\* ⊗ A)
- `Cap { arity }` — compact-closed counit (A ⊗ A\* → I)

``` rust
use karpal_diagram::Diagram;

let circuit = Diagram::box_("f", 1, 1)
    .parallel(Diagram::box_("g", 1, 1))
    .then(Diagram::swap(1, 1))
    .then(Diagram::box_("h", 2, 2));

// Text rendering
println!("{}", circuit.render_text());

// SVG rendering
println!("{}", circuit.render_svg());
```


## Diagram Normalization

Diagrams normalize to a canonical form using these rewrite rules:

| Rule                         | Effect                                  |
|------------------------------|-----------------------------------------|
| `FlattenSequence`            | Flatten nested `Sequence` nodes         |
| `FlattenParallel`            | Flatten nested `Parallel` nodes         |
| `ElideIdentitySequenceStage` | Remove identity in sequence             |
| `CollapseIdentityParallel`   | Collapse all-identity parallel branches |
| `CancelAdjacentSwaps`        | swap(A,B) ; swap(B,A) → id              |
| `YankCupCap`                 | (cup ⊗ id) ; (id ⊗ cap) → id            |

``` rust
use karpal_diagram::{Diagram, NormalizationRule};

let yanked = Diagram::cup(1)
    .parallel(Diagram::identity(1))
    .then(Diagram::identity(1).parallel(Diagram::cap(1)));

let trace = yanked.normalize_with_trace();
assert_eq!(trace.normalized, Diagram::identity(1));
assert!(trace.applied(NormalizationRule::YankCupCap));

// Equivalence checking via normalization
let a = Diagram::swap(1, 2).then(Diagram::swap(2, 1));
assert!(a.equivalent_to(&Diagram::identity(3)));
```


## Type-Level Coherence Witnesses

Monoidal coherence laws are encoded as `karpal-proof::Justifies` witnesses:

| Witness            | Law                                   |
|--------------------|---------------------------------------|
| `PentagonIdentity` | (α⊗id) ; α ; (id⊗α) = α ; α           |
| `TriangleIdentity` | ρ⊗id = α ; (id⊗λ)                     |
| `HexagonIdentity`  | braid ; α⁻¹ ; braid ; α⁻¹ = α ; braid |

``` rust
use karpal_diagram::coherence::{HexagonIdentity, verify_hexagon};
use karpal_proof::rewrite::Rewrite;

let _proof: Rewrite<((i32, u8), bool), ((u8, bool), i32), HexagonIdentity> =
    verify_hexagon();
```


## Diagrammatic Rewriting Bridge

Runtime diagram normalization yields proofs of its own, `ByNormalization` and
`ByYanking`. They are not `Rewrite`s: a `Rewrite` is justified by a *law* and
is zero-sized, whereas a check that ran is evidence, so these carry it in a
private field and only the checking function can construct one.

``` rust
use karpal_diagram::coherence::{ByNormalization, ByYanking, equivalent_proved, prove_yanking};
use karpal_diagram::Diagram;

let a = Diagram::swap(1, 2).then(Diagram::swap(2, 1));
let witness: ByNormalization<(), ()> =
    equivalent_proved::<(), ()>(&a, &Diagram::identity(3)).unwrap();
// the evidence is the normal form both diagrams reduced to
let _: &Diagram = witness.evidence();

// Prove yanking
let yank_proof: ByYanking<(), ()> = prove_yanking::<(), ()>(2);
// the evidence is the arity whose two yanking equations were checked
let _: usize = yank_proof.evidence();
```


## Verification Integration

Coherence certificates connect to `karpal-verify`:

``` rust
use karpal_diagram::coherence::coherence_certificates;

let certs = coherence_certificates();
assert_eq!(certs.len(), 3); // pentagon, triangle, hexagon
for cert in &certs {
    assert_eq!(cert.backend, "karpal-diagram-coherence");
}
```


