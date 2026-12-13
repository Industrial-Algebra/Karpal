# Karpal Roadmap

Karpal aims to be the definitive algebraic structures and category theory
library for Rust — a comprehensive "Rust Static Land" covering everything
from basic typeclasses through profunctor optics, recursion schemes, and
formal verification.

## Design Principles

- **GAT-based HKT encoding**: `trait HKT { type Of<T>; }` — clean, zero-dependency,
  leverages nightly Rust features that stable-only libraries cannot use
- **Static Land over Fantasy Land**: traits with associated functions (not methods
  on values) map naturally to Rust's static dispatch
- **Law verification built in**: every trait ships with proptest-based law tests;
  user-defined instances get the same verification for free
- **`no_std` first**: core and profunctor crates work without an allocator;
  `std`/`alloc` features gate heap-dependent instances
- **Newtype markers for multiple instances**: `Sum<T>`, `Product<T>`, `Min<T>`,
  `Max<T>` following Haskell convention — no orphan rule conflicts
- **Composition over completeness**: each phase delivers a usable, self-contained
  layer before the next begins
- **Structured emptiness**: zeros carry provenance — *why* something is empty
  matters as much as *that* it is empty. See [Structured Emptiness](#structured-emptiness-zero-intersection-semantics)
  below.

## Current State

### Phase 1 — Algebraic Structures Scaffold (complete)

| Crate | Contents |
|-------|----------|
| `karpal-core` | HKT, HKT2, Functor, Semigroup, Monoid |
| `karpal-profunctor` | Profunctor, Strong, Choice, FnP |
| `karpal-optics` | Optic marker, Lens (getter/setter + profunctor transform) |
| `karpal-std` | Stub for prelude re-exports |

### Phase 11 — `karpal-proof`: Algebraic Law Witnesses (complete)

| Crate | Contents |
|-------|----------|
| `karpal-proof` | `Proven<P, T>`, `Implies` chains, `Rewrite<Lhs, Rhs, Via>`, `law_check` |
| `karpal-proof-derive` | `#[derive(VerifySemigroup)]`, `VerifyMonoid`, `VerifyGroup`, `VerifySemiring`, `VerifyRing`, `VerifyLattice`, `VerifyCommutative` |

### Phase 12 — `karpal-verify`: External Prover Bridge (complete)

| Crate | Contents |
|-------|----------|
| `karpal-verify` | Obligation IR, SMT-LIB2 export, Lean 4 export with project scaffolding, amari-flynn statistical integration, artifact management, session orchestration, trust boundary (`Certificate`, `Certified`, `unsafe into_proven`) |

### Phase 13 — `karpal-diagram`: Monoidal Categories & String Diagrams (100% complete ✅)

### Phase 14 — `karpal-schubert-types`: Schubert Intersection Type System (A–D complete ✅)

**Crate**: `karpal-schubert-types` (new, experimental)

Schubert intersection type system for the 0.5.0 release (sub-phases A–C).
Types are Schubert classes in Grassmannians; type checking computes intersection
numbers via Littlewood-Richardson coefficients. See the detailed section below.

---

## Near-term Phases

### Phase 2 — Complete the Functor Hierarchy

**Crate**: `karpal-core`

The Functor → Applicative → Monad chain is the backbone everything
else depends on.

| Trait | Depends On | Key Operations |
|-------|-----------|----------------|
| Apply | Functor | `ap(tf, ta) -> T<B>` |
| Applicative | Apply | `pure(a) -> T<A>` |
| Chain (FlatMap) | Apply | `chain(f, t) -> T<B>` |
| Monad | Applicative + Chain | *(combined)* |
| Alt | Functor | `alt(a, b) -> T<A>` |
| Plus | Alt | `zero() -> T<A>` |
| Alternative | Applicative + Plus | *(combined)* |
| Contravariant | — | `contramap(f, t) -> T<A>` |
| Bifunctor | Functor | `bimap(f, g, t) -> T<B, D>` |
| Selective | Applicative | `select(f_either, f_fn) -> T<B>` |
| Foldable | — | `fold_map(f, t) -> M` |
| Traversable | Functor + Foldable | `traverse(f, t) -> G<T<B>>` |
| FunctorFilter | Functor | `filter_map(f, t) -> T<B>` |
| Natural Transformation | — | `type FunctionK<F, G>` — `forall A. F<A> -> G<A>` |

Laws: identity, composition, homomorphism, interchange (Applicative);
left/right identity, associativity (Monad); naturality, identity,
composition (Traversable).

### Phase 3 — Comonads & Dual Structures

**Crate**: `karpal-core`

| Trait | Depends On | Key Operations |
|-------|-----------|----------------|
| Extend (CoflatMap) | Functor | `extend(f, w) -> T<B>`, `duplicate(w)` |
| Comonad | Extend | `extract(w) -> A` |
| ComonadEnv | Comonad | `ask`, `local` |
| ComonadStore | Comonad | `pos`, `peek` |
| ComonadTraced | Comonad | `trace` |
| Invariant | — | `invmap(f, g, t)` |
| Divide | Contravariant | `divide(f, a, b)` |
| Divisible | Divide | `conquer` |
| Decide | Contravariant | `choose(f, a, b)` |
| Conclude | Decide | `conclude(f)` |

### Phase 4 — Category / Arrow Hierarchy

**Crate**: `karpal-arrow` (new)

```
Category
  └→ Arrow
       ├→ ArrowZero → ArrowPlus
       ├→ ArrowChoice → ArrowApply (≅ Monad)
       └→ ArrowLoop
```

| Trait | Key Operations |
|-------|----------------|
| Semigroupoid | `compose(f, g)` |
| Category | Semigroupoid + `id()` |
| Arrow | `arr(f)`, `first`, `second`, `***`, `&&&` |
| ArrowChoice | `left`, `right`, `+++`, `\|\|\|` |
| ArrowApply | `app` |
| ArrowLoop | `loop_` |
| ArrowZero | `zero_arrow` |
| ArrowPlus | `plus(a, b)` |
| Kleisli | Arrow from Monad |
| Cokleisli | Arrow from Comonad |

### Phase 5 — Free Constructions & Kan Extensions

**Crate**: `karpal-free` (new)

| Construction | Description |
|-------------|-------------|
| Coyoneda | Free functor — makes any type constructor a Functor |
| Yoneda | `Yoneda<F, A, B>` — fusion representation `(F<B>, B -> A)`; one `F::fmap` at `lower` |
| Free Monad | `Pure(A) \| Roll(F<Free<F, A>>)` — interpreter pattern |
| Freer Monad | No Functor constraint; uses Kan extension internally |
| Free Applicative | Static analysis of effects |
| Free Alternative | Free alternative functor |
| Cofree Comonad | `(A, F<Cofree<F, A>>)` — annotated trees, streams |
| Right Kan Extension | `Ran g h a = forall b. (a -> g b) -> h b` |
| Left Kan Extension | `Lan g h a = exists b. (g b -> a, h b)` |
| Codensity | CPS monad over `F` — `pure`/`fmap`/`chain` with no `F` bounds; the pure-and-bind fragment, not `Ran F F` |
| Density | `Lan f f` — comonad from any functor |
| Day Convolution | Combines two functors; gives Applicative |

### Phase 6 — Recursion Schemes

**Crate**: `karpal-recursion` (new)

| Scheme | Type Pattern | Description |
|--------|-------------|-------------|
| F-Algebra | `F<A> -> A` | Evaluator for functor F |
| F-Coalgebra | `A -> F<A>` | Generator / unfolder |
| Fix / Mu | `F<Fix<F>> ≅ Fix<F>` | Least fixed point (recursive types) |
| Nu | Greatest fixed point | Corecursive / infinite structures |
| Catamorphism | `(F<A> -> A) -> Fix<F> -> A` | Fold (tear down bottom-up) |
| Anamorphism | `(A -> F<A>) -> A -> Fix<F>` | Unfold (build up top-down) |
| Hylomorphism | `ana ; cata` | Unfold then fold |
| Paramorphism | Fold with access to original subterms | |
| Apomorphism | Unfold with early termination | |
| Histomorphism | Fold with access to all previous results | |
| Futumorphism | Unfold with multiple steps | |
| Zygomorphism | Fold with auxiliary fold | |
| Chronomorphism | `futu ; histo` — most general scheme | |

### Phase 7 — Complete Profunctor Optics

**Crate**: `karpal-optics` (extend existing)

| Optic | Constraint | Focuses On |
|-------|-----------|------------|
| Lens | Strong | Single field (product) |
| Prism | Choice | Single variant (sum) |
| Iso | Profunctor | Isomorphism |
| Traversal | Traversing | Zero or more targets |
| Getter | Forget | Read-only access |
| Setter | Mapping | Write-only modification |
| Fold | Forget + Monoid | Read-only, multiple targets |
| Review | Tagged | Construct from focus |

Additional profunctor classes:

| Trait | Description |
|-------|-------------|
| Closed | Functions pass through |
| Mapping | Functors pass through |
| Traversing | Traversables pass through |
| Profunctor Functor | Functor in the profunctor category |
| Profunctor Monad | Monad in the profunctor category |
| Profunctor Comonad | Comonad in the profunctor category |

Optic composition: `Lens . Lens = Lens`, `Lens . Prism = Traversal`, etc.

### Phase 8 — Abstract Algebra

**Crate**: `karpal-algebra` (new)

| Structure | Description |
|-----------|-------------|
| Group | Monoid + `invert` |
| Abelian Group | Commutative group |
| Semiring | Add (commutative monoid) + Mul (monoid) + distribution |
| Ring | Semiring where addition forms a group |
| Field | Ring where multiplication forms a group |
| Lattice | `join` (supremum) + `meet` (infimum) |
| Bounded Lattice | Lattice + top + bottom |
| Module | Vector-scalar multiplication over a ring |
| Vector Space | Module over a field |

Newtype markers: `Sum<T>`, `Product<T>`, `Min<T>`, `Max<T>`, `First<T>`,
`Last<T>` for selecting between multiple valid instances.

---

## Mid-term Phases

### Phase 9 — Adjunctions & Advanced Category Theory

**Crate**: `karpal-core` (extend)

| Concept | Description |
|---------|-------------|
| Adjunction (F ⊣ U) | `unit: A -> U<F<A>>`, `counit: F<U<B>> -> B` |
| Triangle identities | `counit . F(unit) = id`, `U(counit) . unit = id` |
| Monad from adjunction | Every `F ⊣ U` gives monad `U . F` |
| Comonad from adjunction | Every `F ⊣ U` gives comonad `F . U` |
| Contravariant adjunction | Adjunction between contravariant functors |
| Profunctor adjunction | Adjunction in the profunctor category |
| Ends | `forall A. P<A, A>` for profunctor P |
| Coends | `exists A. P<A, A>` for profunctor P |
| Dinatural transformation | Transformation between profunctors |

### Phase 10 — Effect System & Monad Transformers

**Crate**: `karpal-effect` (new)

| Abstraction | Description |
|-------------|-------------|
| MonadTrans | `lift: M<A> -> T<M, A>` |
| ReaderT | Environment-passing transformer |
| WriterT | Log-accumulating transformer |
| StateT | Stateful computation transformer |
| ExceptT | Error-handling transformer |
| MonadReader *(planned)* | overloaded `ask`, `local`, `reader` — today these are `reader_t_ask` / `reader_t_local` / `reader_t_reader` on `ReaderTF` only |
| MonadWriter *(planned)* | overloaded `tell`, `listen`, `pass` — today `writer_t_*` on `WriterTF` only |
| MonadState *(planned)* | overloaded `get`, `put`, `modify` — today `state_t_*` on `StateTF` only |
| MonadError *(planned)* | overloaded `throw`, `catch` — today `except_t_throw` / `except_t_catch` on `ExceptTF` only |

---

## Far-future Phases

### Phase 11 — `karpal-proof`: Algebraic Law Witnesses & Refinement Types (complete)

Type-level proof encoding — making illegal states unrepresentable and
providing a vocabulary for algebraic reasoning within Rust's type system.

| Concept | Description |
|---------|-------------|
| Property witnesses | `Proven<P: Property, T>(T)` — phantom-typed proofs that a value satisfies algebraic laws; constructing the type *is* the proof |
| Equational reasoning | `Rewrite<Lhs, Rhs, Via>` types for encoding algebraic identities verified by the compiler |
| Refinement newtypes | `NonEmpty<Vec<T>>`, `Associative<Op>`, `Commutative<Op>` composable with all Karpal traits |
| Auto-derive law checks | Proc macros generating proptest + Monte Carlo law verification for user-defined instances |

### Phase 12 — `karpal-verify`: External Prover Bridge (complete)

Formal verification via external tools, following the architecture
pioneered in [amari-flynn](https://github.com/Industrial-Algebra/amari-flynn).

Status: implemented through `karpal-verify` obligation/export/report/session APIs,
structured Lean integration, Kani harness generation, obligation-export macros,
proof-derived certificates, optional amari-flynn statistical verification,
GPU compute obligations, and CI-oriented verification summary artifacts.

| Capability | Description |
|-----------|-------------|
| Obligation IR | Backend-agnostic `Obligation` type with `Term` language, `AlgebraicSignature`, `ObligationBundle` for Semigroup/Monoid/Group/Semiring/Ring/Lattice |
| SMT-LIB2 export | Generate proof obligations for algebraic laws as SMT-LIB2 (Z3, CVC5) |
| Lean 4 bridge | Export Karpal typeclass hierarchies as Lean 4 structures; verify laws in Lean; import trust markers back as Rust phantom types via `Certified<B, P, T>` |
| Kani backend | Generate `#[kani::proof]` harnesses and invocation plans from obligation bundles |
| Obligation macros | `#[karpal_verify::export_obligations]` via the `karpal-verify-derive` companion crate |
| amari-flynn integration | Statistical contracts (`#[prob_requires]`, `#[prob_ensures]`), Monte Carlo law-bound checks, Hoeffding-bound confidence intervals |
| Three-tier verification | **Impossible** (type-level), **Rare** (statistical), **Emergent** (runtime proptest) |
| Artifact management | `ArtifactLayout`, dry-run invocation plans, Kani harnesses, Lean project scaffolding (`lakefile.lean`, `lean-toolchain`) |
| Session orchestration | `VerificationSession`, `verify_bundle()`, CI-oriented JSON/Markdown/Lean-diagnostics outputs |
| Proof bridge | `ProofEvidence` and `ProofBridge` convert passing law-check/proptest evidence into auditable `Certificate` metadata |
| GPU obligations | `GpuObligationBundle` models Metal/MSL-style alignment, workgroup, dispatch, and determinism contracts |
| Trust boundary | `Certificate` → `Certified<B, P, T>` → `unsafe into_proven()` — external evidence crosses an explicit, auditable boundary |

#### Phase 12 Extensions (implemented for 0.5.0)

| Extension | Description | Status |
|-----------|-------------|--------|
| **12a — Kani backend** | Generate `#[kani::proof]` harnesses from `Obligation` and plan `cargo kani --harness <name>` invocations. | Implemented |
| **12b — Trait-to-obligation derive** | `#[karpal_verify::export_obligations]` re-exported from the Rust-idiomatic `karpal-verify-derive` proc-macro crate. | Implemented |
| **12c — karpal-proof bridge** | `ProofEvidence`, `ProofBridge`, and `ProofTestCertificate` convert proof-derived test evidence into certificates while preserving the explicit unsafe trust boundary. | Implemented |
| **12d — Continuous verification CI** | Added a verification workflow with unit/golden tests plus capability-gated Lean and Kani smoke checks. | Implemented |
| **12e — GPU compute obligations** | `GpuObligationBundle` exposes `IsMSLKernelDeterministic`, `IsBufferAlignedTo16`, `IsWorkgroupSizeDivisible`, and `IsDispatchWithinLimits` obligations over the existing IR. | Implemented |

### Phase 13 — `karpal-diagram`: Monoidal Categories & String Diagrams (100% complete ✅)

Status: **complete** — fully implemented across 7 PR-sized branches.
Runtime diagram normalization includes trace visibility and compact-closed yanking rewrites. The categorical API includes Tensor, Braiding, Symmetry, and Trace traits. Type-level coherence witnesses exist for pentagon, triangle, hexagon, and yanking identities. Coherence laws export as verification certificates via `karpal-verify`.

**What's built:**

| Concept | Description |
|---------|-------------|
| `Tensor` trait | Associator, left/right unitors, `tensor()` for parallel composition. `FnA` impl with tests |
| `Braiding` trait | `braid()` for swap, `hexagon_forward()` for coherence. `FnA` impl with hexagon composition test |
| `Symmetry` trait | `braid ∘ braid = id`. `FnA` impl with involutive test |
| `Trace` trait | Close a feedback wire `(A, D) -> (B, D)` into `A -> B`; `FnA` delegates to `ArrowLoop` with `D: Default` seed |
| Coherence witnesses | Type-level `PentagonIdentity`, `TriangleIdentity`, and `HexagonIdentity` proofs via `karpal-proof::Justifies`; `verify_*()` construct `Rewrite` terms |
| Diagrammatic rewriting | `ByNormalization` + `ByYanking` justifications with blanket `Justifies` impls; `equivalent_proved()` and `prove_yanking()` bridge runtime normalization to type-level `Rewrite` |
| Verification integration | `CoherenceCertificate` backend; `coherence_certificates()` exports pentagon/triangle/hexagon as `Certificate` witnesses via `karpal-verify::ProofBridge` |
| `Diagram` DSL | `Identity`, `Box`, `Sequence`, `Parallel`, `Swap`, `Cup`, and `Cap` nodes. Normalization with `NormalizationRule` enum and `NormalizationTrace` for rewrite visibility |
| Compact yanking normalization | Cup/cap yanking pairs normalize back to identity with an explicit `YankCupCap` trace rule |
| Text + SVG rendering | `TextRenderer` and `SvgRenderer` for visual debugging of diagram compositions |

### Phase 15 — `karpal-higher`: 2-Categories & Enriched Categories (100% complete ✅)

**Crate**: `karpal-higher` (new)

**Note**: Previously Phase 14, deferred to 0.6.0 to prioritize Schubert types for 0.5.0.

Formalizes the 2-categorical structure already present across the ecosystem
(`NaturalTransformation`, profunctor composition, adjunctions, coends/ends,
Day convolution, Kan extensions) and extends it with enriched categories,
bicategories, and higher functors/monads.

| Concept | Description |
|---------|-------------|
| 2-category encoding | `TwoCategory` trait: `Obj`, `Hom1<A,B>` (1-morphisms), `Hom2<f,g>` (2-morphisms). Vertical/horizontal composition, whiskering, interchange law |
| Enriched categories | `EnrichedCategory<V>` where hom-objects carry structure from a monoidal base `V`. Concrete enrichments: Set, Monoid, Lattice, Metric, LRRing (Schubert) |
| Bicategories | Weakened 2-categories with associator/unitors as isomorphisms. Pentagon/triangle coherence proofs. Profunctor composition as canonical bicategory |
| FFunctor / FMonad | Functor/monad at the functor-category level. Connects to karpal-effect monad transformers as FMonad instances |
| Coherence + verification | Type-level witnesses for interchange, pentagon, triangle. `ObligationBundle` export via `karpal-verify`. `Certificate` via `ProofBridge` |

**Sub-phases**:

| Sub-phase | Description | Dependencies |
|-----------|-------------|--------------|
| **A — TwoCategory core** | `TwoCategory` trait, vertical/horizontal composition, whiskering, interchange law. Connects `NaturalTransformation` and `DinaturalTransformation` as canonical 2-morphisms in `Cat` | karpal-core |
| **B — Bicategories** | `Bicategory` trait with associator/unitors as isomorphisms. Pentagon and triangle coherence as type-level witnesses. Profunctor composition as canonical bicategory. Coends/ends re-expressed | A, karpal-profunctor, karpal-diagram |
| **C — Enriched categories** | `EnrichedCategory<V>` trait. Concrete enrichments (Set, Monoid, Lattice, Metric, LRRing). Enriched functors. Day convolution as enriched Kan extension. Connection to Schubert LR ring | A, karpal-algebra, karpal-free, karpal-schubert-types |
| **D — FFunctor / FMonad** | `FFunctor` between 2-categories. `FMonad` in `Endo(C)`. Concrete instances for karpal-effect transformers. FMonad law witnesses | A, karpal-effect |
| **E — Coherence + verification** | Type-level witnesses for interchange, pentagon, triangle. `ObligationBundle` export for enriched category axioms. `Certificate` via karpal-verify/ProofBridge | B, C, D, karpal-verify |

### Phase 14 — `karpal-schubert-types`: Schubert Intersection Type System

**Crate**: `karpal-schubert-types` (new, experimental)

**Origin**: Discovered via ShaperOS sasm dual-domain execution model — cross-domain
type checking between rewrite rules and register VM requires verifying that
declarative patterns satisfy imperative signatures. This maps directly to
Schubert intersection in a Grassmannian.

**Core idea**: types are Schubert classes σ_λ in Gr(k, n), and type checking
is computing intersection numbers via Littlewood-Richardson coefficients.
Subtyping becomes `σ_A · σ_B ≠ 0`, with the LR coefficient giving the
*multiplicity* — the number of distinct coercion paths.

| Concept | Description |
|---------|-------------|
| `SchubertType` | A class (or union of classes) in Gr(k, n) |
| `Intersection` | Result with multiplicity, per-class decomposition, computation path, structured classification |
| `IntersectionKind` | Structural zero / geometric zero / positive / underdetermined — the concrete realization of [structured emptiness](#structured-emptiness-zero-intersection-semantics) |
| `SchubertTyped` trait | Associate a Schubert class with a Rust type |
| `SchubertProven<λ, T>` | Proof-carrying type assertion verified by intersection computation |
| Operadic composition | `compose_checks()` — chained type checks compose via the LR rule |

**Sub-phases**:

| Sub-phase | Description | Dependencies |
|-----------|-------------|--------------|
| **A — Core engine** | `SchubertType`, `Intersection`, `check_intersection()` backed by amari-enumerative | karpal-core, karpal-algebra, amari-enumerative |
| **B — Proof integration** | `SchubertProven<λ, T>` witness type, composition of proofs via LR | Phase 11 (karpal-proof) |
| **C — External verification** | SMT-LIB2 export of intersection queries, Lean 4 export of LR rule, domain-specific obligation bundles for Schubert calculus | Phase 12 (karpal-verify) |
| **D — Enriched formalization** | Schubert intersection as category enriched over LR coefficient ring (depends on Phase 15 sub-phase C) | Phase 15 (karpal-higher) |

#### Sub-phase 14C — Schubert Calculus Verification (detailed)

Generate `Obligation` and `ObligationBundle` values for the mathematical
operations in amari-enumerative. This closes the gap between "the library
computes Schubert classes" and "we have external proof that it computes
them correctly."

| Obligation bundle | What it verifies | Backend | Tier |
|---|---|---|---|
| `schubert_lr_consistency` | Littlewood-Richardson coefficients match known tables for Gr(2,4), Gr(3,6), Gr(4,8) | SMT (finite, exhaustive) | External |
| `schubert_partition_validity` | All partitions up to box bound are valid for Gr(k,n) | SMT (exhaustive) | External |
| `schubert_intersection_emptiness` | σ_λ · σ_μ = 0 when codim > dim | SMT + Lean (dimension argument) | External |
| `schubert_lr_associativity` | (σ_α · σ_β) · σ_γ = σ_α · (σ_β · σ_γ) | Lean 4 (requires induction) | External |
| `schubert_intersection_commutativity` | σ_λ · σ_μ = σ_μ · σ_λ | Lean 4 (structural) | External |
| `schubert_dimension_formula` | dim(σ_λ) = k(n−k) − |λ| | Lean 4 | External |
| `schubert_tropical_stability` | Wall-crossing thresholds match analytical predictions | amari-flynn (statistical) | Rare |
| `schubert_giambelli_formula` | σ_λ expressed as determinant of special classes | Lean 4 | External |

**Integration with Schubert crate**: The `schubert` access-control crate
consumes amari-enumerative's Schubert calculus. Phase 14C verification
obligations feed directly into Schubert's `proof.rs` module — a
`Certificate` from SMT/Lean that the LR computation is correct auto-generates
a `Proven<IsValidCapability, Capability>` witness via the Phase 12 trust
boundary. See [Schubert verification integration](../../Schubert/docs/verification-integration.md).

**Benefits beyond ShaperOS**:
- **Multiplicity-aware compatibility**: formalizes what newtypes (`Sum<T>`, `Product<T>`) do informally — multiplicity > 1 means multiple valid instances
- **Capability-based access control**: capabilities as Schubert classes, nonzero intersection = access granted
- **Interface compatibility scoring**: quantitative API evolution analysis (0 = breaking, 1 = seamless, >1 = ambiguous)
- **Enriched error messages**: "Schubert intersection = 0 in Gr(3,6)" vs "3 coercion paths available, please disambiguate"

See [docs/dev/schubert-intersection-types.md](docs/dev/schubert-intersection-types.md)
for the full synopsis.

**Extensions** (building on existing and planned phases):

| Extension | Description | Dependencies |
|-----------|-------------|--------------|
| **E — Topos-theoretic grounding** | Schubert intersection as pullback in a presheaf topos; IntersectionKind as Heyting-valued subobject classifier; enables internal logic over Schubert classes | Phase 16 (karpal-topos) |
| **F — K-theoretic refinement** | Replace cohomology classes with K-theory classes; Grothendieck ring structure on type lattice; quantum deformation parameter for refined multiplicity | karpal-algebra (Ring), Phase 15 |
| **G — Equivariant Schubert calculus** | Torus-equivariant intersection theory; localization formulas (Atiyah-Bott) for efficient computation; polynomial representatives (Schubert polynomials) via karpal-algebra | karpal-algebra (Ring, Module), amari-enumerative |
| **H — Motivic measures** | Motivic integration over Schubert varieties; connects structured emptiness to measure-theoretic "weight of emptiness"; virtual motives as universal additive invariant | Phase 16 (karpal-topos), karpal-algebra |

Extensions E and F are the most immediately meaningful:
- **E** gives Phase 14 a rigorous categorical home — Schubert intersection *is*
  pullback in the right topos, and `IntersectionKind` *is* the subobject
  classifier of that topos. This collapses the gap between "structured emptiness
  as a design pattern" and "structured emptiness as categorical truth".
- **F** refines the coarse intersection number into a polynomial invariant. Where
  Phase 14A gives `σ_λ · σ_μ = 2`, K-theoretic refinement gives
  `[O_λ] · [O_μ] = q + q²` — the *two* solutions are distinguished by a
  deformation parameter, which maps to distinct coercion paths at the type level.

### Phase 16 — `karpal-topos`: Topos-Theoretic Constructions (complete ✅)

**Crate**: `karpal-topos` (new)

Topos theory unifies logic, geometry, and category theory. A topos is a
category that "behaves like Set" — it has all finite limits, exponentials,
and a subobject classifier Ω. This phase provides the categorical
infrastructure that Phase 14 and structured emptiness ultimately rest on.

| Concept | Description |
|---------|-------------|
| `SubobjectClassifier` trait | Ω with `true: 1 → Ω` and characteristic morphism `χ: Sub(A) ↔ Hom(A, Ω)` |
| `HeytingAlgebra` | Lattice + implication; internal logic of any topos. Extends `BoundedLattice` from Phase 8 |
| `Presheaf<C>` | Functor `C^op → Set`; the free cocompletion. Built on karpal-core's `Functor` + `NaturalTransformation` |
| `Sieve<C>` | Subfunctor of a representable presheaf; the "covering" concept underlying Grothendieck topologies |
| `GrothendieckTopology` | Coverage on a category; axiomatizes which sieves count as "covers" |
| `Sheaf<C, J>` | Presheaf satisfying the gluing condition for topology J; sheafification functor |
| `Topos` trait | Category with finite limits, exponentials, and subobject classifier |
| `InternalHom` | Exponential objects A^B in a topos; generalizes function types |
| `PowerObject` | P(A) = Ω^A; internal powerset; the "type of subtypes of A" |
| `Pullback` / `Equalizer` | Finite limit constructions; Schubert intersection *is* pullback in the flag variety topos |

**Sub-phases**:

| Sub-phase | Description | Dependencies |
|-----------|-------------|--------------|
| **A — Heyting algebras & internal logic** | `HeytingAlgebra` extending `BoundedLattice`, internal implication `→`, negation `¬`, propositional connectives | karpal-algebra (BoundedLattice) |
| **B — Presheaves & sieves** ✅ | `Presheaf<C>`, `Sieve<C>`, Yoneda embedding (connecting to karpal-free's Yoneda), representable presheaves. Implemented in `karpal-topos` (Phase 16B) | karpal-core (Functor, NaturalTransformation), karpal-free (Yoneda) |
| **C — Subobject classifier & finite limits** ✅ | `SubobjectClassifier`, `Pullback`, `Equalizer`, characteristic morphism construction. Implemented in `karpal-topos` (Phase 16C) | Sub-phase A, Sub-phase B |
| **D — Grothendieck topologies & sheaves** ✅ | `GrothendieckTopology`, `Sheaf`, sheafification adjunction (connecting to karpal-core adjunctions), Lawvere-Tierney topologies. Implemented in `karpal-topos` (Phase 16D) | Sub-phase C, karpal-core (Adjunction) |

**Connections to existing phases**:
- **Phase 8 (Abstract Algebra)**: `BoundedLattice` → `HeytingAlgebra` is a direct extension; the structured emptiness lattice `Ω = { Denied, Granted(0), Granted(n), Granted(∞) }` becomes a concrete subobject classifier
- **Phase 9 (Adjunctions)**: Sheafification is a left adjoint to the inclusion of sheaves into presheaves; this is a new `Adjunction` instance with deep computational content
- **Phase 5 (Free Constructions)**: Presheaves *are* the free cocompletion; the Yoneda lemma (karpal-free's `Yoneda<F, A, B>` fusion type) is the embedding theorem for presheaf topoi
- **Phase 15 (Enriched Categories)**: Enriched topoi generalize to categories enriched over the subobject classifier — connecting directly to Phase 14's LR-enriched categories
- **Phase 14 (Schubert Types)**: `IntersectionKind` is literally a subobject classifier; Schubert intersection is pullback; structured emptiness is the internal logic of a non-Boolean topos

### Phase 17 — `karpal-e2e`: End-to-End Validation & Release Readiness

**Crate**: `karpal-e2e` (new, std-only integration harness)

Before Karpal can credibly ship a `1.0.0`, the library needs more than unit
laws and crate-local tests. It needs whole-workspace, cross-crate,
real-execution validation that proves the abstractions hold up when composed
in realistic pipelines, external verification flows, and CI environments.

This phase focuses on battle-testing the ecosystem end to end.

| Capability | Description |
|-----------|-------------|
| Cross-crate integration scenarios | Exercise `karpal-core`, `karpal-arrow`, `karpal-profunctor`, `karpal-optics`, `karpal-effect`, `karpal-proof`, `karpal-verify`, and `karpal-diagram` together in realistic workflows rather than isolated unit tests |
| Optics with real data | Run concrete records/enums/collections through `Lens`, `Prism`, `Traversal`, `Fold`, and composed optics, asserting actual value flow and round-trip behavior |
| Arrow / effect pipeline execution | Validate end-to-end arrow and transformer pipelines with real state, environment, logging, and failure paths |
| Verification CI contracts | Run `karpal-verify` in meaningful CI-style scenarios, producing artifacts, reports, Lean sidecars, and checking report/schema compatibility across runs |
| Lean 4 bridge smoke + contract tests | Exercise generated Lean projects/modules against an actual Lean toolchain in CI, with expected-pass examples and theorem/report/diagnostic mapping assertions |
| SMT / external prover integration | Run representative obligations through configured SMT solvers when available, with deterministic fallbacks and clear capability gating when tools are absent |
| Golden workflow fixtures | Maintain stable end-to-end fixtures for reports, manifests, diagrams, and rendered outputs so regressions surface at the workflow boundary |
| Compatibility matrix | Validate `std`, `alloc`, and `no_std` boundaries where applicable, plus optional feature combinations such as `amari` |
| Release readiness gates | Define the final pre-`1.0.0` confidence bar: workspace integration suite, external-tool smoke coverage, documentation example verification, and artifact contract stability |

**Sub-phases**:

| Sub-phase | Description | Dependencies |
|-----------|-------------|--------------|
| **A — Integration harness** | Add `karpal-e2e` with reusable scenario fixtures, test data builders, and workspace-level smoke tests | Phases 1-13 |
| **B — Real data optics + arrows** | Add realistic business-domain and transformation-pipeline scenarios that move actual data through optics and arrow compositions | Phases 4, 7, 13 |
| **C — External verification in CI** | Run Lean/SMT-backed verification scenarios in CI with capability detection, expected-pass contracts, and artifact assertions | Phase 12 |
| **D — Release hardening** | Promote the end-to-end suite into `1.0.0` release gates with compatibility matrix coverage and docs/example validation | All prior phases |

**Key outcomes for `1.0.0`**:
- optics are validated on real nested data rather than only law-shaped examples
- the Lean 4 bridge is exercised by CI as an actual verification path, not just an export format
- report, manifest, and sidecar artifacts are treated as stable integration contracts
- examples in the docs become executable confidence checks rather than aspirational snippets
- the workspace has a clear, automated definition of “release ready”

### Phase 18 — Ecosystem Verification Integrations: Schubert, Borsalino & Beyond

Verification infrastructure deployed across the Industrial Algebra ecosystem.
Each consuming crate publishes its `ObligationBundle` exports, CI-verified
certificates, and trust-boundary crossing points.

| Integration | Crate | Obligation bundles | Verification tier |
|-------------|-------|--------------------|-------------------|
| **Schubert access control** | `schubert` | Capability validity, LR consistency, workspace law idempotency | SMT + Lean 4 + karpal-proof |
| **Borsalino GPU compute** | `borsalino` | MSL kernel determinism, buffer alignment, workgroup divisibility, dispatch limits | Kani + amari-flynn + type-level |
| **amari-enumerative** | `amari-enumerative` | Schubert calculus (see Phase 14C) | SMT + Lean 4 + amari-flynn |
| **ShaperOS** | `ShaperOS` (gp-gpu) | Blade encoding roundtrips, GF(2) arithmetic, signature format validation | Kani + SMT |

See integration documents:
- [Schubert verification integration](../../Schubert/docs/verification-integration.md)
- [Borsalino verification integration](../../Borsalino/docs/verification-integration.md)

### Phase 19 — `karpal-discovery`: Agent-First Discovery Runtime (0.9.0 target)

**Package**: `karpal-discovery` (expands the existing `karpal-index`)
**Installed binary**: `karpal`
**Architecture**: the **second Lonis vertical**. [Lonis](https://github.com/Industrial-Algebra/Lonis) is the horizontal AI-tool harness carrying the general `Block` contract (ANIMA_ECOSYSTEM_DOCTRINE §2.7); [amari-discovery](https://github.com/Industrial-Algebra/Amari/tree/develop/amari-discovery) 0.24.x is vertical #1 (the reference implementation); karpal-discovery is vertical #2. It is **not a fork** — it emits lonis `Block`s, not a bespoke protocol.

`karpal-index` today is a string-scanning indexer with four commands (`search`,
`detail`, `crates`, `hierarchy`) and `--json` output. Phase 19 expands it into a
full agent-first discovery runtime with three layers — **Discover**, **Plan**,
and **Experiment** — built on the Lonis harness and dogfooding Karpal's own
category theory. **Phase 19 is complete** (PRs #132–#155): the `syn`-based
structural catalog (all item kinds, re-exports, impl graph), the curated
semantic overlay (83 concepts, drift-gated), the project inspector,
imported-symbol analysis, the category-theoretic planner (dogfooding
`Semigroup`/`Monoid`, `BoundedLattice`, and `Free`), the algebraic probe
registry, and hardening (output-contract goldens, `karpal-index` compat,
publish-order gate) — with the analysis substrate **lonis-independent** and
only the output layer gated on the (now crates.io) lonis deps. See
[`docs/plans/2026-08-10-karpal-discovery-catalog-slice1.md`](docs/plans/2026-08-10-karpal-discovery-catalog-slice1.md).

The work splits cleanly along the Lonis boundary:

- **Lonis-independent (proceed now):** the catalog generator, semantic
  overlays, and project inspection — intermediate domain data with minimal
  rework risk.
- **Lonis-gated:** the output layer (discover/recommend/plan/probe emitting
  `Block`s), the `karpal` command via lonis `Tool`/`Capabilities`, the
  category-theoretic planner, and the algebraic probes. These land once Lonis
  delivers its `Block` contract + `Tool`/`Capabilities` reconciliation (Lonis
  handoff 2026-08-10, work items #1–#2).

karpal-discovery remains the **0.9.0** target: Phase 17 (karpal-e2e) needs a
realized discovery runtime to be fully exercised. The existing `karpal-index`
binary (an IA-MCP dependency, published at 0.8.0) stays in place until the
`karpal-discovery` package owns the `karpal` command and a compatibility
re-export preserves existing invocations.

#### The dogfooding angle

Where `amari-discovery` dogfoods Amari's holographic recall, tropical ranking,
and network graphs, `karpal-discovery` dogfoods Karpal's own category-theoretic
structures — which is a stronger story, because the library's subject *is* the
planner's substrate:

| Planner stage | Amari substrate | Karpal substrate |
|---------------|-----------------|------------------|
| Candidate recall | Holographic vector similarity | `NaturalTransformation` + Yoneda embedding (`karpal-free`) |
| Capability graph | `GeometricNetwork` shortest paths | `Category` / `Arrow` composition graph (`karpal-core`, `karpal-arrow`) |
| Multi-objective ranking | Tropical min-plus / `ParetoFront` | `Semigroup`/`Monoid` score aggregation; `BoundedLattice` for Pareto order (`karpal-algebra`) |
| Plan normalization | `amari-rewrite` TRS | Plan steps as `Free` monad; normalization as catamorphism (`karpal-free`, `karpal-recursion`) |
| Plan witnesses | Statistical contracts | `Proven<P, T>` proof-carrying steps (`karpal-proof`) |
| Probe validation | Monte Carlo law bounds | Algebraic law checks + coherence proofs (`karpal-proof`, `karpal-verify`) |

This is not decorative. If Karpal's own typeclasses cannot power its discovery
planner, they cannot credibly power anyone else's.

#### Probe domains

Karpal probes are bounded, typed, read-only executions that dogfood the
library's own abstractions. Each declares a versioned schema, resource
ceilings, determinism behavior, and provenance — exactly as in amari-discovery.

| Probe | Dogfoods | What it demonstrates |
|-------|----------|----------------------|
| Functor law check | `karpal-proof` | Identity + composition hold for a user-supplied instance |
| Monad law check | `karpal-proof` | Left/right identity + associativity |
| Coherence proof | `karpal-diagram` + `karpal-verify` | Pentagon / triangle / hexagon witnesses |
| Schubert intersection | `karpal-schubert-types` | `IntersectionKind` for two classes in Gr(k,n) |
| Recursion scheme eval | `karpal-recursion` | cata / ana / hylo on a sample functor |
| Optic round-trip | `karpal-optics` | Lens / Prism laws on sample data |
| Arrow pipeline | `karpal-arrow` | Sample arrow composition with `loop_fixpoint` |
| Verification dry-run | `karpal-verify` | SMT obligation export + local schema check |

GPU / Borsalino probes are deferred (they belong to Phase 18's ecosystem work).

#### Protocol — lonis `Block`s, not a bespoke protocol

karpal-discovery emits structured output through the **lonis `Block` contract**
(§2.7: envelope, attribution, bounded, versioned, replayable, render-parity)
and registers its tools via lonis-schema's `Tool` / `Capabilities`. There is
**no separate `karpal.discovery/v1`** — federation is uniform because every
vertical (Amari, Karpal, later Schubert/Orlando) emits the same lonis `Block`
shapes through the same harness. Human, `--json`, and `--ndjson` outputs derive
from a single typed `Block`, exactly as amari-discovery's render-parity
discipline.

karpal-specific value types (`ProjectSnapshot`, `CapabilityRecord`,
`GoalSpec`, `Recommendation`, `CandidatePlan`, `PlanStep`, `ProbeDescriptor`,
…) ride as the `payload` of `Block`s tagged with karpal capability kinds. Stable
capability IDs keep the shape `karpal:<crate>:<module>:<capability>`.

#### Dynamic capabilities

`karpal capabilities` reports what the *installed* binary can do in the current
environment — not merely what exists in the source. Each capability has three
states that must never be conflated: **known** (in the catalog), **available**
(compatible with the inspected project), **executable** (has a compiled probe
adapter). Includes tool/protocol/catalog versions, output modes, resource
ceilings, host/target info, feature gates, optional AI-adapter state, and a
stable exit-code map.

#### Hybrid catalog

**Status:** complete. The structural generator covers every item kind
(traits, functions, structs, enums, type aliases, macros under their
importable names, consts), `pub use` re-exports with renames, and the
implementation graph (PRs #132, #137, #143, #150). The curated overlay ships
83 concepts with problem shapes and relations, embedded and drift-gated
against the catalog (PRs #146, #147).

A **generated structural index** (CI-generated from every workspace package
except `karpal-discovery` itself: crates, features, dependency graph, public
items, signatures, trait relationships, examples, cfg gates, macros) plus
**curated semantic overlays** (mathematical concept names, problem shapes,
assumptions, composition relationships, alternatives, maturity tiers, cost
hints, recommended probes). Generated data is checked in so a crates.io
install needs no source checkout. CI rejects overlays referencing missing
symbols and enforces deterministic catalog hashing.

#### Project inspection

Read-only, bounded inspection. Karpal consumers are Rust/Cargo-only in scope
(unlike Amari's Rust + JS/TS story), simplifying the inspector surface:

Collect: Cargo metadata and resolved dependencies; enabled and available
Karpal features; imported/used Karpal symbols; source module and domain
vocabulary; examples, tests, benchmarks; README/design intent; current Karpal
versions; platform constraints (`no_std`, WASM, GPU). The `ProjectSnapshot`
records extracted signals, source locations, hashes, and confidence — not
opaque prose.

#### Optional AI adapter

A provider-neutral adapter trait may translate natural-language goals into
typed `GoalSpec` input and summarize evidence-backed recommendations. It may
*not* introduce uncatalogued capabilities, alter deterministic scores, execute
probes, bypass limits, or hide uncertainty. v0.8 ships the contract only — no
concrete external-process transport. The tool is fully useful offline.

#### Sub-phases

| Sub-phase | Description | Dependencies | Lonis? |
|-----------|-------------|--------------|--------|
| **A — Hybrid catalog (structural)** | syn-based catalog generator: crates, modules, traits ✅ (PR #132); then functions, types, macros, cfg gates, impl-graph | — | independent |
| **B — Semantic overlays** | Curated concept names, problem shapes, composition relationships, alternatives, maturity/cost hints; validation against the structural catalog | A | independent |
| **C — Project inspection** | Bounded read-only Cargo/Rust inspector, `ProjectSnapshot` value type, no-mutation guarantees | — | independent |
| **D — Protocol & capabilities** | Adopt lonis `Block`/`Envelope`/`Capabilities`; dynamic `capabilities`; human/JSON/NDJSON renderers; stable exit codes | Lonis `Block` contract | **gated** |
| **E — Discovery commands** | Progressive `discover search/detail/graph/example` over the catalog as lonis tools emitting `Block`s (supersedes search/detail/crates/hierarchy) | A, B, D | **gated** |
| **F — Category-theoretic planner** | Yoneda-based candidate recall, capability-graph expansion, lattice/Pareto ranking, `Free`-monad plan normalization, `recommend` + `plan` | A, B, C, E | **gated** |
| **G — Probe registry & algebraic probes** | lonis `Tool` probe adapters, isolation, representative law/coherence/intersection/recursion/optic/arrow/verify probes, `probe list/describe/run` | A, F, Lonis `Tool` model | **gated** |
| **H — Hardening & packaging** | Traversal/parser/provenance hardening, output-contract golden tests, token/latency budgets, `karpal-index` → `karpal-discovery` migration, publish-order verification | All prior | mixed |

#### Connections to existing phases

- **Phase 11 (karpal-proof)**: Plan steps carry `Proven<P, T>` witnesses; law-check probes dogfood the proof system.
- **Phase 12 (karpal-verify)**: Verification dry-run probe exports obligations without crossing the trust boundary.
- **Phase 13 (karpal-diagram)**: Coherence-probe checks pentagon/triangle/hexagon witnesses; capability graph composes via `Tensor`/`Category`.
- **Phase 14 (karpal-schubert-types)**: Intersection probe computes `IntersectionKind`; structured emptiness surfaces in recommendations (e.g., "this type pair has a geometric zero intersection").
- **Phase 15 (karpal-higher)**: Capability graph is a category enriched over the recommendation lattice — a concrete `EnrichedCategory` instance.
- **Phase 16 (karpal-topos)**: The recommendation lattice Ω *is* the subobject classifier; goal satisfaction is characteristic-morphism evaluation in a topos.
- **Phase 17 (karpal-e2e)**: The discovery probes and catalog-integrity tests feed directly into the end-to-end release-readiness gates.
- **Phase 18 (ecosystem)**: karpal-discovery is the second Lonis vertical; Amari, Karpal, and future tools (Schubert, Orlando) federate uniformly through the lonis `Block` contract and harness.

#### Scope notes

**In scope**: full discover/plan/experiment layers; hybrid catalog; Rust/Cargo
inspection; category-theoretic planner; algebraic probes; lonis `Block`
integration; human/JSON/NDJSON parity; optional AI contract; interactive shell;
hardening.

**Out of scope (deferred)**: JS/TypeScript inspection (no karpal-wasm exists
yet); GPU/Borsalino probes (Phase 18); cross-tool federation (post-1.0);
project mutation or patch application; arbitrary code/shell execution.

**Migration**: `karpal-index` is currently published at 0.8.0 and is an
IA-MCP dependency. The `karpal-discovery` package must preserve the existing
JSON contract as a compatibility mode during the transition, then deprecate.

---

## Structured Emptiness: Zero-Intersection Semantics

A cross-cutting design insight discovered during
[ShaperOS](https://github.com/Industrial-Algebra/ShaperOS) development.

### The Problem

Standard algebraic libraries treat zero as a single concept — `Monoid::empty()`
returns one value and that's that. But in geometric computation (and many other
domains), there are fundamentally different *kinds* of emptiness:

| Kind | Example (Schubert calculus) | Meaning |
|------|---------------------------|---------|
| **Structural zero** | codim 10 > dim 4 | The question cannot even be posed |
| **Geometric zero** | codim 4 = dim 4, but LR coeff = 0 | The question is well-posed; the answer is zero |
| **Positive** | codim 4 = dim 4, LR coeff = 2 | Two solutions exist |
| **Underdetermined** | codim 2 < dim 4 | Infinitely many solutions |

ShaperOS encodes this as a type-level distinction:

```rust
enum EnumerationResult {
    Empty,                  // structural impossibility
    Finite(0),              // geometric zero — well-posed but unsatisfiable
    Finite(n),              // n solutions
    PositiveDimensional,    // infinite solutions
}
```

This distinction propagates through the entire system: capability grants,
memory recall, fallback strategies, and audit logging all behave differently
for structural vs geometric zeros.

### Why This Matters for Karpal

This pattern is not specific to Schubert calculus. It appears anywhere
"why is this empty?" carries information:

- **Type inference**: unification failure (structural) vs inhabitation
  failure (the type exists but has no values)
- **Constraint solving**: inconsistent constraints vs consistent but
  unsatisfiable
- **Database queries**: malformed query vs valid query with zero results
- **Effect systems**: impossible effect combination vs permitted but
  vacuous effect

No widely-used programming language or algebraic library formalizes this
distinction. Karpal can be the first.

**Phase 14 (`karpal-schubert-types`)** is the concrete realization of this
vision: types as Schubert classes, type checking as intersection computation,
and `IntersectionKind` as the structured emptiness lattice made computable.
The `BoundedLattice` from Phase 8 isn't just a library curiosity — it's the
truth value of the type system.

### Categorical Foundations

**Heyting-valued truth (Phase 8).** The enumeration result forms a
bounded lattice that serves as a multi-valued subobject classifier — a
generalization of `bool` from topos theory. Where standard logic has
`{true, false}`, structured emptiness has:

```
Ω = { Denied, Granted(0), Granted(n), Granted(∞) }
```

This is a Heyting algebra with `join`, `meet`, and an implication
operator, encodable as a `BoundedLattice` in Phase 8.

**Graded monoids and graded monads (Phases 8, 10).** When zeros carry
provenance, monoidal operations must preserve that provenance. A
`GradedMonoid<G>` where `G` is a grade lattice tracks *how* a value
became empty through `combine` operations. The fidelity-tracking
contraction fallback in ShaperOS is a graded writer monad:

```rust
// Conceptually:
type Recall<A> = Graded<FidelityGrade, Option<A>>
// where FidelityGrade: Monoid (worst degradation wins)
```

**Enriched categories (Phase 15).** The deepest connection. Standard
categories have hom-*sets* — morphisms either exist or don't. But when
hom-objects carry richer structure (the enumeration lattice), you get
a category *enriched* over that lattice. Composition must respect the
lattice structure: composing a geometric zero with a positive result
follows the Littlewood-Richardson rule, not simple boolean AND.

This means Karpal's enriched category encoding isn't just an abstract
exercise — it's the formalism that makes structured emptiness compose
correctly through chains of operations.

### Impact on Roadmap Phases

| Phase | Impact |
|-------|--------|
| **8 — Abstract Algebra** | `BoundedLattice` for enumeration results; `GradedMonoid` trait; Heyting algebra |
| **9 — Adjunctions** | Galois connections between lattices of structured truth values |
| **10 — Effects** | Graded monads tracking fidelity/degradation through monad transformer stacks |
| **11 — Proof** | Witnesses distinguishing structural impossibility from geometric vanishing |
| **13 — Diagrams** | String diagrams where wires carry lattice-valued annotations |
| **14 — Enriched categories** | Categories enriched over enumeration lattices; composition via LR-style rules |
| **15 — Schubert types** | Concrete realization: types as Schubert classes, type checking as intersection computation, `IntersectionKind` as the structured emptiness lattice |
| **16 — Topos** | Subobject classifier *is* the structured emptiness lattice; Schubert intersection *is* pullback; sheafification gives "local-to-global" composition of structured truth values |
| **19 — Discovery** | Recommendations carry `IntersectionKind`-valued confidence; capability graph is enriched over the emptiness lattice; goal satisfaction is characteristic-morphism evaluation |

---

## Workspace Evolution

```
karpal/
├── karpal-core/           # Phases 1-3, 9: HKT, functors, comonads, adjunctions
├── karpal-profunctor/     # Phase 1: Profunctor hierarchy
├── karpal-optics/         # Phases 1, 7: Profunctor optics
├── karpal-std/            # Prelude re-exports (grows with each phase)
├── karpal-arrow/          # Phase 4: Category/Arrow hierarchy
├── karpal-free/           # Phase 5: Free/Cofree, Kan extensions
├── karpal-recursion/      # Phase 6: Recursion schemes
├── karpal-algebra/        # Phase 8: Groups, rings, fields, lattices
├── karpal-effect/         # Phase 10: Monad transformers, effect system
├── karpal-proof/          # Phase 11: Type-level witnesses, refinements
├── karpal-proof-derive/   # Phase 11: Proptest derive macros
├── karpal-verify/         # Phase 12: SMT/Lean bridge, amari-flynn integration
├── karpal-diagram/        # Phase 13: Monoidal categories, string diagrams
├── karpal-higher/         # Phase 15: 2-categories, enriched categories
├── karpal-schubert-types/ # Phase 14: Schubert intersection type system (experimental)
├── karpal-topos/          # Phase 16: Topos theory, subobject classifiers, sheaves
├── karpal-e2e/            # Phase 17: End-to-end validation, CI/release readiness
├── karpal-discovery/      # Phase 19: Agent-first discovery runtime (expands karpal-index)
└── karpal-verify-gpu/     # Phase 18 extension: GPU compute obligations (optional)
```

## Syntax & Ergonomics

Karpal uses Haskell/PureScript typeclass semantics (Static Land: associated
functions on marker types), which is more natural for categorical reasoning
than Rust's method-on-value convention. Three macro families provide
ergonomic sugar on top of this foundation:

### Monadic sugar — `do!`, `ado!`, `free!` (Phases 2, 5, 10)

```rust
// do! — monadic bind (PureScript-style do notation)
let result = do_! {
    u <- get_user(id);
    a <- get_address(u);
    get_city(a)
};

// ado! — applicative do (PureScript's ado)
let area = ado! {
    w <- get_width();
    h <- get_height();
    yield w * h
};

// free! — free monad DSL
let program = free! {
    x <- GetLine;
    PutLine(format!("You said: {x}"));
    Pure(x)
};
```

### Compositional sugar — `.then()`, `>>>`, `diagram!` (Phases 4, 7, 13)

```rust
// Optic composition (already converging with Cliffy/Orlando)
let city_name = person_lens.then(address_lens).then(city_lens);

// Arrow pipelines
let pipeline = arr(parse) >>> arr(validate) >>> arr(save);

// String diagram DSL
let circuit = diagram! {
    f: A -> B,
    g: B -> C,
    h: A -> D,
    ---
    (f >>> g) *** h  // parallel + sequential composition
};
```

### Declarative sugar — `cata!`, `#[enriched]`, `prove!` (Phases 6, 8, 11, 14)

```rust
// Recursion scheme sugar
let eval = cata!(ExprF, |node| match node {
    Lit(n) => n,
    Add(a, b) => a + b,
});

// Enriched category declaration
#[enriched(over = "EnumerationLattice")]
trait MyCategory { /* hom(A, B) carries lattice structure */ }

// Proof witnesses
let v: Proven<Associative, MyOp> = prove!(MyOp is Associative);
```

### Syntax review checkpoints

These macro designs are provisional. Each phase should pause to
reconsider syntax when the actual type constraints become concrete —
decisions are best made when staring at real trait bounds, not in the
abstract.

## Rust-Specific Design Challenges

| Challenge | Strategy |
|-----------|----------|
| No native HKT | GAT encoding — accept some ergonomic cost, leverage nightly features |
| Orphan rules | Newtype wrappers + blanket impls where possible |
| Ownership in bind | Per-type semantics; `fmap` takes `impl Fn`, `bind` consumes `Self::Of<A>` |
| Multiple instances per type | Newtype markers (`Sum<T>`, `Product<T>`) following Haskell convention |
| No do-notation | Macro-based `do!` block, lean on `?` for Result/Option |
| Compile-time cost | Feature-gate advanced modules, keep core lean |
| Proofs beyond Rust's type system | Export to external provers (SMT, Lean 4, Kani), import trust via phantom types |

## Research References

### Specifications & Textbooks

- [Fantasy Land Specification](https://github.com/fantasyland/fantasy-land)
- [Static Land Specification](https://github.com/fantasyland/static-land)
- [Haskell Typeclassopedia](https://wiki.haskell.org/Typeclassopedia)
- [Scala Typeclassopedia](https://github.com/lemastero/scala_typeclassopedia)
- [Edward Kmett's Haskell ecosystem](https://github.com/ekmett) (profunctors, kan-extensions, recursion-schemes, free, adjunctions)
- [Fantastic Morphisms and Where to Find Them](https://yangzhixuan.github.io/pdf/fantastic-morphisms.pdf)
- [Category Theory for Programmers](https://bartoszmilewski.com/2014/10/28/category-theory-for-programmers-the-preface/) — Bartosz Milewski
- Conal Elliott, "Compiling to Categories" (2018) — categorical semantics as compilation targets

### Papers — Rust Formal Verification (Phases 11-12)

- **REM2.0: Refactoring and Equivalence in Rust** — Britton, Pak, Potanin
  [arXiv:2601.19207](https://arxiv.org/abs/2601.19207v1).
  Rust → CHARON/AENEAS → Coq equivalence proofs. Directly applicable to
  verifying that Karpal's algebraic law implementations preserve semantics
  across refactorings.

- **RustyDL: A Program Logic for Rust**
  [arXiv:2602.22075](https://arxiv.org/abs/2602.22075v1).
  Source-level deductive verification for Rust without translation to
  intermediate languages. Could prove algebraic laws directly on Karpal
  trait implementations.

### Papers — Type Theory & HKT Foundations (Phases 1-3, 9, 14)

- **The ∞-category of ∞-categories in simplicial type theory** —
  Gratzer, Weinberger, Buchholtz
  [arXiv:2602.02218](https://arxiv.org/abs/2602.02218v1).
  Higher category theory done purely type-theoretically. Informs
  2-category and enriched category encoding in Phase 15.

- **The Leibniz adjunction in HoTT** — de Jong, Kraus, Ljungstrom
  [arXiv:2601.21843](https://arxiv.org/abs/2601.21843v1).
  Adjunctions formalized in Cubical Agda. Directly relevant to Phase 9
  adjunction design.

- **For Generalised Algebraic Theories, Two Sorts Are Enough** —
  Avrillon, Kaposi, Lafont, Najmaei, Rosain
  [arXiv:2601.19426](https://arxiv.org/abs/2601.19426v1).
  Any GAT reduces to two sorts via section-retraction. Theoretical
  validation of our GAT-based HKT encoding approach.

- **Impredicativity in Linear Dependent Type Theory** — Speight, van der Weide
  [arXiv:2602.08846](https://arxiv.org/abs/2602.08846v1).
  Linear + dependent types with cartesian and linear decodings. Informs
  ownership-aware algebraic abstractions in Rust.

- **Generalized Decidability via Brouwer Trees** — de Jong, Kraus et al.
  [arXiv:2602.10844](https://arxiv.org/abs/2602.10844v1).
  Decidability framework in HoTT using Brouwer ordinals. Relevant to
  constructive foundations underlying algebraic structure design.

### Papers — String Diagrams & Monoidal Categories (Phase 13)

- **Towards Term-based Verification of Diagrammatic Equivalence** —
  Cailler, Delorme, Perdrix, Tourret
  [arXiv:2602.11035](https://arxiv.org/abs/2602.11035v1).
  Automated reasoning about string diagram equivalence. Core to
  `karpal-diagram` design.

- **Simpler Presentations for Fragments of Quantum Circuits** — Blake
  [arXiv:2602.09874](https://arxiv.org/abs/2602.09874v1).
  Quantum circuits as symmetric monoidal categories (PROPs). Demonstrates
  the monoidal category abstractions Karpal should encode.

### Papers — Optics, Arrows & Functional Patterns (Phases 4, 7)

- **Lenses for Agent Introspection** — Hutton, Gibbons, Mehl
  [arXiv:2601.31746](https://arxiv.org/abs/2601.31746).
  Formalizes self-modification safety via lens laws. Validates the exact
  optic patterns Karpal encodes.

- **Programming Backpropagation with Reverse Handlers for Arrows** —
  Sanada, Hirai, Hoshino
  [arXiv:2602.18090](https://arxiv.org/abs/2602.18090v1).
  Arrows + reverse handlers for backpropagation. Validates arrow
  abstractions in Phase 4.

### Papers — Proof Theory & Recursion (Phase 6)

- **Making progress: Cut Elimination in the Ill-founded Realm** —
  Curzi, Leigh
  [arXiv:2602.01299](https://arxiv.org/abs/2602.01299v1).
  Cut elimination for mu-MALL with recursive/corecursive types. Directly
  relevant to recursion schemes (Fix/Nu) in Phase 6.

- **Proof Complexity of Linear Logics** — Tabatabai, Jalali
  [arXiv:2601.22393](https://arxiv.org/abs/2601.22393v1).
  Linear logic proof-size bounds. Informs resource-aware type reasoning.

### Papers — Schubert Calculus & Intersection Types (Phase 14)

- Fulton, *Young Tableaux* — Schubert calculus foundations (Littlewood-Richardson
  rule, cohomology of Grassmannians)
- Vakil, "Schubert Induction" — algorithmic intersection theory
- ShaperOS sasm spec (`docs/spec/shaper_asm.md`) — dual-domain execution model
  motivating Schubert intersection as cross-domain type checking

### Papers — Formal Verification at Scale (Phase 12)

- **AMBER: Construction-Verification Benchmark for Lean 4** — Yang et al.
  [arXiv:2602.01291](https://arxiv.org/abs/2602.01291v1).
  Lean 4 benchmark spanning convex analysis, optimization, numerical
  algebra. Relevant to Lean bridge design.

- **M2F: Automated Formalization at Scale** — Wang et al.
  [arXiv:2602.17016](https://arxiv.org/abs/2602.17016v1).
  Agentic framework converting textbooks → Lean with 96% proof success.
  Could automate formalization of algebraic properties.

### Papers — Effect Systems & Program Logic (Phase 10)

- **Handling Scope Checks (Extended)** — Lee, Xie, Kiselyov, Yallop
  [arXiv:2601.18793](https://arxiv.org/abs/2601.18793v1).
  Lambda-op calculus with effect handlers. Relevant to how HKT
  abstractions compose with effectful computations.

- **A Program Logic for Abstract (Hyper)Properties** — Baldan et al.
  [arXiv:2601.20370](https://arxiv.org/abs/2601.20370v1).
  Unifying Hoare-style logic for program correctness verification.

### Papers — GPU Compute Correctness (Phase 18)

- **GPUVerify: A Verifier for GPU Kernels** — Betts, Chong, Donaldson et al.
  (OOPSLA 2012). Formal verification of GPU kernels written in CUDA/OpenCL.
  Barrier divergence, data race detection. Directly applicable to Borsalino
  kernel verification.
- **GKLEE: Concolic Verification of GPU Programs** — Li, Li, Ghosh et al.
  (ATC 2013). Dynamic symbolic execution for GPU kernels. Statistical
  guarantee model relevant to the Borsalino amari-flynn integration.
- Apple Metal Shading Language Specification (v3.2) — Formal semantics of
  the MSL execution model. Source of truth for Borsalino buffer alignment,
  threadgroup, and dispatch constraints.

## License

Apache-2.0 (with CLA; see `CONTRIBUTING.md`). Relicensed from AGPL-3.0-or-later
at v0.6.0 — earlier AGPL releases remain permanently on crates.io.
