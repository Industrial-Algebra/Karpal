# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed (0.10 audit)

- **`karpal-free` — breaking: `Yoneda<F, A>` is now `Yoneda<F, A, B>`.** The type carries the original ("base") type from `lift` as its own parameter, so `fmap` composes functions without touching `F` — three chained maps are one traversal, not three. Every `Yoneda<F, A>` annotation becomes `Yoneda<F, A, A>` at a `lift` site. `Yoneda::lift`'s bounds are relaxed to what the lemma actually needs.
- **`karpal-free` — `FreeAlt::ap` added**, pairing one alternative's function branches with the other's argument branches. The product is kept as a single lazy node (`FreeAp` branches cannot be cloned `n` times) and interpreted at `retract` as `F::ap` over the two *folded* sides. That equals the branch-distributive product when each branch yields at most one element (sufficient), and more generally when every function branch holds one function or only one argument branch is nonempty.
- **`karpal-free` — `Density::{extend, duplicate}` added.** `Lan W W` is a comonad for *any* functor `W`, so neither operation needs a `W: Comonad` bound.
- **`karpal-free` — `Density` now uses `Rc` internally** so a rebuilt cell shares its extract function and source instead of cloning the existential state.
- **`karpal-free` — claims corrected where they outran the code.** `Codensity` is the **pure-and-bind fragment** of the Codensity monad, not `Ran F F`: no public constructor introduces an `F` effect, so every lowering is `F::pure(a)` and `Codensity<OptionF, _>` cannot stand for `None`. Its eliminator would be `∀R. (A → F R) → F R`, whose continuation *consumes* an `A` — the missing piece is a constructor that introduces an `F` effect, not the ability to answer the continuation. `Cofree` keeps an **eager tail** (`Box<F::Of<Cofree<F, A>>>`), and what `F` does with that argument decides the shape: `Option`/`Vec` contain it (finite, given a terminating seed), `PhantomData` discards it (no children), a thunk (`type Of<T> = fn() -> T`) defers it (an infinite branch can be built), and `Cofree<IdentityF, _>` is uninhabited. **Six** HKT markers (`YonedaF`, `CodensityF`, `FreeApF`, `FreerF`, `FreeAltF`, `DensityF`) cannot be written at all — not a GAT limitation, but each struct's own declared `A: 'static` (a design choice, not a trait-object requirement: delete it and the unbounded marker compiles) meeting an unbounded `HKT::Of<T>`.
- **`karpal-free` — `Yoneda`'s documentation now says what the lemma is and what the type is.** The bijection is `Nat(Hom(A, -), F) ≅ F(A)`; `Yoneda<F, A, B>` is the `(F<B>, B → A)` fusion representation, the same shape as `Coyoneda`. `lift` never calls `F::fmap` — it stores the identity, and the `F: Functor` bound on the impl block exists for `lower`. The bound is a capability restriction (it buys a bound-free `lower`), not a stronger guarantee, and the previous "stronger guarantee than Coyoneda" wording is gone.
- **`karpal-free` — `FreeAlt::ap`'s documentation now states the equation that holds.** `retract(ap(ff, fa)) == F::ap(ff.retract(), fa.retract())` holds always; the per-branch form `alt_{i,j} ap(f_i, a_j)` agrees when each branch yields at most one element (sufficient) — and also, more generally, when every function branch holds one function or at most one argument branch is nonempty (with distinguishable outputs, that disjunction is the exact boundary). With `VecF` branches `[[10, 100]]` and `[[1], [2]]` the two orders give `[11, 12, 101, 102]` and `[11, 101, 12, 102]`; a single function branch `[[10]]` over a two-element argument branch `[[1, 2]]` gives `[11, 12]` both ways.
- **`karpal-free` — `Density`'s mutation claim narrowed to what is observable.** `extract` is the only public observation, so a mutant that preserves it is invisible; the previous "every type-correct `extend` is observationally equivalent" was too strong (calling the function twice is type-correct). A property now pins that `extend` calls its function exactly once per observation, which kills that mutant.
- **`karpal-free` — the README examples are now doctests** in the crate-level docs, so `cargo test --doc -p karpal-free` executes them instead of letting them rot (both were uncompilable: `Coyoneda::lift` needs three type parameters, and `Free::roll` does not exist).
- **`karpal-free` — the `alloc`-only configuration builds under test** (`--no-default-features --features alloc`), with the test modules' `format`/`vec`/`String`/`ToString` imports taken from `alloc`; the three `thread_local!`-based map-fusion tests are `std`-only and gated accordingly.
- **`karpal-free` — the book-example guard is opt-out, and the published crate's tests compile again.** The guard used to treat a book fence as runnable only when its *first body line* was a column-0 `use karpal_`, so a fence opening with a comment, a blank line, a hidden `#` line, an indented import, a `struct`/`fn`/attribute, a fully-qualified path, or a grouped import was skipped silently — a non-compiling example could sit in the book with everything green — and `rust,no_run` and `~~~` fences were skipped too. Every fence in `book/src/reference/free-constructions.md` and its Japanese translation is now runnable by default and opts out explicitly with `rust,ignore` (marking the schematics: 47 English, 4 Japanese); the inventory is derived from the books on every run, so an uncopied example fails naming itself. The sync check moved out of `src/lib.rs` into `tests/book_examples_sync.rs` and reads the books at runtime, skipping when they are absent: the crate's `include_str!` of a repository file made `cargo test` fail in the published tarball (`couldn't read src/../../book/...`).
- **`karpal-free` — `Codensity`'s note on adding an effect constructor no longer prescribes a representation it does not need.** The claim that an effect-introducing constructor "would need an `F::Of<A>` stored existentially alongside a continuation that consumes it" was false: the inner trait's only obligation is `to_monad`, and a leaf holding just an `F::Of<A>` gives `lift_effect(None).to_monad() == None`. The doc now says what is true — adding one is a small representation change that redefines every existing law, hence an API decision, not a doc fix.
- **`karpal-free` — the book-example guard parses Markdown with mdBook's own parser, and fails closed.** The hand-written line scanner required a fence to *start* its line, so a blockquoted or list-nested example was invisible to it while mdBook rendered it as a runnable Rust block — an invalid example could sit on the published page with the guard green. The guard now depends on `pulldown-cmark`, the crate mdBook 0.5.3 embeds, and collects every fenced block regardless of container (blockquotes, list items, nested fences, info-string whitespace, CRLF), so the extractor cannot drift from the renderer. A four-space-indented fence-shaped line is now correctly an indented code block, not a fence (the scanner false-positived on it). And the book read is no longer `.ok()`: a book that exists but cannot be read is a failure naming the path and the error, not a silent skip — only `NotFound` means absent. Selection is unchanged: the info string's first token must be `rust` (case-sensitive, as mdBook's runnable wrapper is), `no_run` is selected, `ignore` opts out.
- **`karpal-free` — both books stop recommending a Codensity optimization the type cannot perform.** "Wrapping a free monad in Codensity can improve asymptotic performance of left-associated binds" is false here: the classical trick needs a constructor that lifts an `F` computation, and this fragment has none. The prose now says so, and that what `chain` buys is a bound on `F` only at `to_monad`, not asymptotics.
- **`karpal-free` — the book's Design Notes classify `Yoneda` by representation correctly.** `Yoneda<F, A, B>` keeps `B` visible, so it belongs with `Coyoneda`/`Lan`/`Day`; its boxed closure erases the *function's* type, not `B`. The declared-bound classification is a separate list and still names `Yoneda`: it does declare `A: 'static`, so `YonedaF` still implements neither `HKT` nor `Functor`.
- **Audit record hygiene** — the round-2, -3 and -4 review contracts carry a supersession banner naming the round that refuted their premises, and round 5's file inventory is corrected (34 files, 12 of them plan files, as of `e38d1d5`).

- **`karpal-verify` — breaking: artifact writers return `Result<ArtifactBatch, ArtifactError>` (U5b/U10/U14).** `write_bundle_artifacts` now returns `Result<ArtifactBatch, ArtifactError>` (was `std::io::Result<ArtifactBatch>`) and `dry_run_bundle_artifacts` returns `Result<ArtifactBatch, ArtifactError>` (was `ArtifactBatch`); the new public `ArtifactError` enum (`NonUtf8Root` U5b, `Invalid`/`InvalidModuleName` U10, `NonUtf8Dir`/`Invocation` U14, `Io`) replaces `io::Error` and validation errors.
- **`karpal-verify` — breaking: `ArtifactRecord` gains `id: Option<usize>` and `kind: ArtifactKind` (struct-literal break; U5).** SMT and Kani records carry their obligation index (`Some(id)`), Lean records carry `None`; SMT/Kani artifact paths are now `{id:04}-{sanitized}.smt2` / `{id:04}-{sanitized}.rs` (was `{name}.smt2` / `{harness}.rs`).
- **`karpal-verify` — breaking: the six bundle constructors take explicit carrier and role names instead of `&AlgebraicSignature` (U1).** `semigroup(name, origin, carrier, combine)`, `monoid(name, origin, carrier, combine, identity)`, `group(name, origin, carrier, combine, identity, inverse)`, `semiring(name, origin, carrier, add, mul, zero, one)`, `ring(name, origin, carrier, add, mul, zero, one, neg)` and `lattice(name, origin, carrier, meet, join)` replace the signature-taking `semigroup`/`monoid`/`group`/`semiring`/`ring`/`lattice`; signature-driven equivalents are `semigroup_in`/`monoid_in`/`group_in`/`semiring_in`/`ring_in`/`lattice_in`, which return `Result<Self, ObligationError>` instead of panicking via `require_*`.
- **`karpal-verify` — breaking: `InvocationPlan` gains `obligation_id: Option<usize>` (U5), `statement_digest: Option<String>` and `artifact_digest: Option<String>` (U5b) (struct-literal breaks).** `theorem_digests` is the U10 field recorded separately.
- **`karpal-verify` — breaking: `Declaration` is now an enum and `with_decl` changed shape (U1/U13).** `Declaration` is `enum Declaration { Variable { name, sort }, Symbol(SymbolDeclaration) }` instead of struct `{ name, sort }`; `Declaration::new` is replaced by `Declaration::variable`; `Obligation::with_decl(name, sort)` is replaced by `with_variable(name, sort)`, while `with_decl(Declaration)` and `with_symbol(SymbolDeclaration)` take declarations.
- **`karpal-verify` — breaking: `Term::Arith { op: ArithOp, args }` is a new variant, so exhaustive `Term` matches must handle it (U1).** Every `match` over `Term` now needs the arithmetic arm in addition to the previous variants.
- **`karpal-verify` — breaking: GPU obligation carriers are `Int` variables with declared predicate symbols (U1b/U13).** Buffer alignment declares `buffer : Int` plus `aligned_to : (Int, Int) → Bool` (was `buffer : MTLBuffer` with an undeclared `aligned_to` application), kernel determinism declares `kernel : Int` plus `deterministic_kernel : Int → Bool` (was `kernel : MSLKernel`), workgroup divisibility and dispatch limits declare `divisible_by`/`within_dispatch_limit`, and numerical correctness drops the `threshold`/`trials` variables and folds both bounds into `Bool` conjuncts.
- **`karpal-verify` — breaking: the signature-driven law `_in` methods return `Result<Self, ObligationError>` (U1).** `associativity_in`, `commutativity_in`, `additive_commutativity_in`, `monoid_identity_in`, `left_identity_in`, `right_identity_in`, `left_inverse_in`, `right_inverse_in`, `left_distributivity_in`, `right_distributivity_in`, `idempotency_in` and `absorption_in` (plus the new `left_annihilator_in`/`right_annihilator_in`) return `Result<Self, ObligationError>` instead of `Self` and report missing roles via `try_*` instead of panicking.
- **`karpal-verify` — breaking: bundle law row names changed (U1b).** `semiring`/`semiring_in` rename rows `add_left_identity` → `zero_left_identity`, `add_right_identity` → `zero_right_identity`, `mul_left_identity` → `one_left_identity`, `mul_right_identity` → `one_right_identity`; `ring`/`ring_in` rename `add_left_inverse` → `additive_left_inverse`, `add_right_inverse` → `additive_right_inverse`; `left_annihilation` and `right_annihilation` rows are added.
- **`karpal-verify` — breaking: law property labels and bundle counts changed (U1b).** `monoid_identity` records property `HasIdentity` (was `IsMonoid`); `left_distributivity`/`right_distributivity` record `LeftDistributes`/`RightDistributes` (was `IsDistributive`); left/right identity and annihilation use the crate-local `HasLeftIdentity`/`HasRightIdentity`/`LeftAnnihilates`/`RightAnnihilates` markers; `semiring`/`semiring_in` grow from 9 to 11 obligations and `ring`/`ring_in` from 11 to 13.
- **`karpal-verify` — breaking: the obligation digest migrates to SHA-256 over canonical encoding version 2 (U1b/U10).** Certificate `obligation_digest` is now `sha256_hex` of `Obligation::canonical()` tagged `karpal-obligation 2` with length-prefixed names/sorts/terms and all declarations/symbols/assumptions/conclusion (was `fnv1a64:<hex>` over `Obligation::summary()`); the new `Obligation::digest()` validates before hashing.
- **`karpal-verify` — breaking: `ObligationReport` gains `obligation_id: usize` and `obligation: Obligation` (struct-literal break; U5).** Rows carry their bundle index and full obligation so results and certificates can be bound to subject and position.
- **`karpal-verify` — breaking: `ObligationReport::succeeded()` requires a trusted SMT success bound to this row (U5b/U10).** It now checks the result's kind is `Smt`, its `obligation_id` matches the row, `is_trusted_success()` is true, and any plan digests certify the row's obligation (was `result.is_success()`); `ObligationReport::unrun()` is added.
- **`karpal-verify` — breaking: `SmtOutput` gains `statuses: Vec<ExecutionStatus>` and `error_lines: Vec<String>` (struct-literal breaks; U5).** `status` is the legacy single-status view; `non_response_lines` is the U11 field recorded separately.
- **`karpal-verify` — breaking: `LeanOutput` gains `sorry_count: usize` (struct-literal break; U5).** `malformed_lines` is the U11 field recorded separately.
- **`karpal-verify` — breaking: `ExecutionResult` gains `artifact_digest_at_execution: Option<String>` (struct-literal break; U5b).** The runner records the SHA-256 of bytes actually re-hashed immediately before spawning; `output_truncated` is the U14 field recorded separately.
- **`karpal-verify` — breaking: `LocalProcessRunner` is no longer a unit struct (U5b/U14).** `pub struct LocalProcessRunner;` becomes `pub struct LocalProcessRunner { per_process: Duration }` constructed by `LocalProcessRunner::new()`/`Default` (default 600 s per-process deadline), with `with_deadline(Duration)`.
- **`karpal-verify` — breaking: `parse_smt_output` takes a second `stderr` parameter (U5).** `parse_smt_output(stdout: &str) -> SmtOutput` becomes `parse_smt_output(stdout: &str, stderr: &str) -> SmtOutput`, scanning both streams for status tokens, error lines and non-response text.
- **`karpal-verify` — breaking: `VerificationSession::dry_run_report` returns `io::Result<VerificationReport>` (U10/U14).** It was `VerificationReport`; artifact validation/writer `ArtifactError`s are mapped to `io::Error::other`.
- **`karpal-verify` — breaking: `AlgebraicSignature::require_*` is replaced by fallible `try_*` (U1).** `require_binary`/`require_unary`/`require_constant` (panic on missing role) are removed for `try_binary`/`try_unary`/`try_constant` returning `Result<&str, SignatureError>`; `SignatureError` has `MissingBinary`/`MissingUnary`/`MissingConstant`.

- **`karpal-verify` — breaking: `Obligation::digest()` is new and validating (U10).**
- **`karpal-verify` — breaking: `Obligation::canonical()` no longer emits the `budget-exceeded` sentinel and encodes every obligation in full (U10).**
- **`karpal-verify` — breaking: `Certificate::from_obligation` and `ProofBridge::certificate` return `Result` (U10).**
- **`karpal-verify` — breaking: `TrustError` is an enum (`Invalid | Mismatch | ArtifactMismatch`) (U10).**
- **`karpal-verify` — breaking: `ArtifactError` gains `Invalid` and `InvalidModuleName`, and `dry_run_bundle_artifacts`/`write_bundle_artifacts` validate the bundle and module name first (U10).**
- **`karpal-verify` — breaking: `InvocationPlan::theorem_digests` is a new field (struct-literal break) binding a Lean module plan's ordered theorem digests and module artifact digest (U10).**
- **`karpal-verify` — breaking: the runner executes a snapshot of the hashed bytes and refuses a plan that does not pass its input file (U10).**
- **`karpal-verify` — breaking: wrong-subject rows are failures (`wrong subject: kind|position|statement|artifact`) (U10).**
- **`karpal-verify` — breaking: the Lean module certificate fallback is gone (U10).**
- **`karpal-verify` — breaking: `SmtOutput` gains `non_response_lines` and `LeanOutput` gains `malformed_lines` (struct-literal breaks) (U11).**
- **`karpal-verify` — breaking: SMT stdout must be exactly one supported response; any other text is untrusted (U11).**
- **`karpal-verify` — breaking: Lean JSON diagnostics are decoded (space-tolerant keys, escapes and surrogate pairs); undecodable JSON is malformed and untrusted (U11).**
- **`karpal-verify` — breaking: trust recomputes the parse from the transcript; stored `smt_output`/`lean_output` are caches, never evidence (U11).**
- **`karpal-verify` — `json::decode_json_string_value` added (U11).**
- **`karpal-verify` — breaking: the SMT, Lean and Kani exporters return `Result<_, ObligationError>` and validate at the public boundary (U12).**
- **`karpal-verify` — breaking: definitions are emitted before statements in dependency order — SMT topologically, Lean as `private def <theorem>__<symbol>` under per-theorem injective mangling, and Kani parameterised definitions as `fn <harness>__<symbol>` items before the harness (U12).**
- **`karpal-verify` — breaking: Kani integer operands render typed and parenthesised, e.g. `(9223372036854775807i64)` (U12).**
- **`karpal-verify` — new `Obligation::definitions_in_order` returns a symbol's defined bodies in dependency order (U12).**
- **`karpal-verify` — GPU builders fold literal bounds (U13).** Precondition bounds over literal integers (`le(0, threshold)`, `le(1, trials)`, alignment `> 0`, divisor `> 0`, dispatch limit `>= 0`) are emitted as `Term::Bool(...)` conjuncts, so an out-of-range literal bound yields a false conjunct instead of an uninterpreted comparison. In-range bounds no longer declare or mention `le`; the `le_symbol` declaration is removed from the GPU builders.
- **`karpal-verify` — `Obligation::with_symbol`/`with_decl` intern identical declarations (U13).** Identical symbol declarations are inserted once; a name declared twice with two different signatures remains a validation error (`DuplicateDeclaration`), and `semiring_in` accepts a signature whose binary roles share the name `op`.
- **`karpal-verify` — the test reference evaluator is strict (test-only).** Every boolean connective evaluates all children with no short-circuiting, `le`/`lt`/`ge`/`gt` are interpreted integer comparisons, an empty quantified domain and an assumption set with no satisfying assignment are errors, and model interpretations use checked arithmetic.

- **`karpal-verify` — breaking: one deadline bounds the whole execution (U14).** The clock starts when `LocalProcessRunner::run` is entered and covers the version probe (including the busy-executable retry), the spawn, the wait and output collection; deadline results may now carry partial output collected so far.
- **`karpal-verify` — breaking: `ExecutionResult::output_truncated` is new (U14).** Local process streams are drained concurrently into a bounded buffer (`OUTPUT_CAP`); bytes past the cap are discarded and reported through the flag rather than silently cut.
- **`karpal-verify` — deadline text is subsecond-accurate (U14).** `deadline exceeded after 300ms` / `1.5s` / `1s` instead of flooring to whole seconds.
- **`karpal-verify` — breaking: `InvocationPlan::{smt, lean, kani}` return `Result<Self, InvocationError>` (U14).** Non-UTF-8 script, module, harness and working-directory paths are typed `InvocationError::NonUtf8Path` errors instead of panics.
- **`karpal-verify` — breaking: `ArtifactLayout::validate` and `ArtifactError::{NonUtf8Dir, Invocation}` are new (U14).** Artifact entry points validate the root and every subdirectory; non-UTF-8 subdirectories are typed errors and plan-construction errors propagate.
- **`karpal-verify` — summaries distinguish executed, unrun and failed (U14).** `VerificationReport::{executed_count, unrun_count}` and `BackendFailure` / `failed_backend_details` are added; `failed_backends` includes failed SMT results in report order, `unrun_count` is serialized in JSON and Markdown, and `is_success` is false when nothing ran.
- **`karpal-verify` — breaking: Lean generated definition names are allocated module-wide (U18).** Definitions are `<theorem>__d<N>`, injective across the module and allocated fresh past every binder, parameter, declaration and alias, so no binder can shadow a definition (breaking for anyone matching the old `<theorem>__<symbol>` names).
- **`karpal-verify` — Lean aliases are emitted only for declarations the module emits under that name (U18).** `Lean4::export_bundle` and `Lean4::export_bundle_structured` validate the bundle before export, returning `DuplicateDeclaration` like `export_lean_bundle`.
- **`karpal-verify` — Kani dependencies are visible to every use (U18).** Defined symbols are file-scope functions in dependency order; every quantified variable and predicate carries its declared Rust type (`i64`, `bool`).
- **`karpal-verify` — breaking: `ObligationError::UnsupportedExport` is new (U18).** Kani export refuses shapes it cannot compile — a sort with no Rust rendering, or an application whose signature is not first-order over supported sorts — with `UnsupportedExport { backend: "kani", reason }` instead of emitting a broken harness.
- **`karpal-verify` — breaking: the term-node budget counts every term node (U19).** `TERM_NODE_BUDGET` now includes leaves, applications, arithmetic, and every connective node, empty `And`/`Or` and the root connective included; callers that relied on empty connectives being free must count them.
- **`karpal-verify` — `Hash` for `Term` is new and iterative; `Clone`, `Drop`, `Debug`, `PartialEq` and `Eq` are now iterative (U19).** Deep terms within the node budget clone, drop, compare, hash, print and report without recursing on term structure, on any thread stack the caller provides.
- **`karpal-verify` — `with_decl`/`with_symbol` intern symbol declarations only; duplicate quantified variables remain `DuplicateDeclaration` (U20).**
- **`karpal-verify` — GPU builders' binders are allocated independently of the parameter label, never colliding with their own predicates (U20).**
- **`karpal-verify` — `assume_checked`'s documented contract states that `matches_obligation` checks only the certificate-to-obligation digest and `P`-for-`T` correspondence remains the caller's condition; no API change (U20).**
- **`karpal-verify` — breaking: export-derived `PlanBinding` replaces caller-settable plan digests (U15).** `InvocationPlan` carries `binding: Option<PlanBinding>` built by `write_bundle_artifacts`/`dry_run_bundle_artifacts` from the bytes they wrote and the bundle they wrote them for; only its accessors (`backend`, `position`, `statement_digests`, `input_digests`) are public. `statement_digest`, `artifact_digest`, `theorem_digests` and the `with_statement_digest`/`with_artifact_digest`/`with_theorem_digests` builders are removed (struct-literal and builder breaks); an unbound plan certifies nothing.
- **`karpal-verify` — breaking: `ExecutionResult::certificate_for(position, obligation)` checks literal position and adds `TrustError::Unbound` (U15).** A bound plan must match the binding's backend; a single-statement plan certifies only the obligation at its own `position`, a module plan certifies obligation `i` only through theorem digest `i` (never membership), the binding's first input digest must equal the executed artifact digest, and an unbound plan returns `Err(TrustError::Unbound)`; `ObligationReport::succeeded` no longer waives unbound plans.
- **`karpal-verify` — breaking: a bound plan's checked input must be its last argument and sole file (U15).** `LocalProcessRunner` refuses a bound plan before spawning when the input set differs from the binding, when the last argument does not name the checked input (`the input is not the last argument`), when another argument names the checked input by path (`ambiguous input: argument N also names the checked input`), when any other argument names an existing regular file (`unexpected file argument N: path`) — a bound plan passes exactly one file, its checked input, and no other argument may name a file — or when a project input changed after export; it rewrites only the last argument.
- **`karpal-verify` — breaking: `LeanDriver::LakeBuild` is refused at plan construction (U15).** `InvocationPlan::lean` returns `Err(InvocationError::UnsupportedDriver { driver: "LakeBuild", .. })` because a project build cannot be bound to one module; `LakeEnv` and `Direct` remain supported.
- **`karpal-verify` — breaking: `TrustError::Unbound` and `InvocationError::UnsupportedDriver` are new enum variants (U15).** Exhaustive matches and `InvocationPlan` struct literals must be updated (`binding: None` for an unbound plan).
- **`karpal-verify` — `SlotCheck` and `check_slot`/`module_check` are new (U16).** `report::SlotCheck` (`Absent | DryRun | WrongSlot(String) | Unbound | Failed | Untrusted | Certified(Certificate)`) is the single decision for a result's kind, binding, position, statement, artifact, status and transcript trust; `check_slot` checks a row slot and `module_check` checks the Lean module slot.
- **`karpal-verify` — `ObligationReport::{smt_check, kani_check, lean_check}` and `VerificationReport::module_check` are new (U16).** Public report consumption uses the slot checks, and each stored certificate is present exactly when its slot is `Certified`.
- **`karpal-verify` — breaking: `BackendFailure::reason` is new (struct-literal break; U16).** Every failed backend detail carries the reason (`kind`, `position`, `statement`, `artifact`, `unbound`, `failed`, `untrusted` or `invalid: ...`), and renderers print only certified slots as trusted, with failure reasons and unrun rows called out.
- **`karpal-verify` — breaking: one slot check routes every row result (U16).** A plan found in a row it does not belong to fails that row (kind, position, statement or artifact) and is never executed for it; the row it names is left unrun for that kind; a plan absent for a row is unrun, not a failure.
- **`karpal-verify` — the Lean module is certified independently of the rows (U16).** The module slot requires a trusted transcript, a module binding, the entire ordered theorem digest list equal to the bundle's, and the observed artifact digest equal to the binding's — with zero rows as with many.
- **`karpal-verify` — `VerificationReport::is_success` requires at least one execution (U16).** An empty or wholly unrun report is not a success even when no backend failed.
- **`karpal-verify` — breaking: a truncated transcript is never trusted (U17).** `ExecutionResult::output_truncated` now makes `is_trusted_success()` false whatever the retained prefix says; the cap counts bytes and lossy text conversion is kept distinct from the truncation flag.
- **`karpal-verify` — breaking: the SMT `(:reason-unknown …)` block holds exactly one allowed value (U17).** The inner text must be one bare or JSON-quoted symbol from the new `SMT_REASON_UNKNOWN_VALUES` (`incomplete`, `memout`, `timeout`, `unknown`), with no other token, parenthesis or newline; anything else sends the whole block to `non_response_lines` and clears `reason_unknown`.
- **`karpal-verify` — breaking: Lean JSON diagnostic lines must be complete top-level records (U17).** A line starting with `{` must decode as exactly one complete JSON object whose top-level `severity` is `info`, `warning` or `error` and top-level `message` is a string (duplicates, nested-only fields, unclosed objects and trailing text are rejected via the new `json::decode_top_level_string_field` and `json::decode_quoted_string`); malformed JSON lines count as errors (`LeanOutput::malformed_count`), so a transcript that used to be trusted with an undecodable `{`-line no longer is.
- **`karpal-verify` — breaking: a stored parse cache that contradicts the transcript makes the run untrusted, and `ExecutionResult::{parsed_smt_output, parsed_lean_output}` are new (U17).** Trust still recomputes from the transcript, and a present `smt_output`/`lean_output` cache must equal the recomputation (`None` is allowed); the accessors recompute the parse for report diagnostics.
- **`karpal-verify` — report diagnostics are regenerated from the transcript, never read from a stored cache (U17).** `lean_diagnostics`, module diagnostics and theorem failures come from the recomputed parse of the executed transcript.
- **`karpal-verify` — every invocation owns a unique snapshot, guarded on every exit path (U21).** `LocalProcessRunner` writes each checked input to a fresh `create_new` file keyed by pid, nanosecond timestamp and per-process counter; it never reuses an existing snapshot, and the cleanup guard is installed as soon as the file exists so every refusal and error path removes it.
- **`karpal-verify` — breaking: the deadline is checked after every wait and before every success (U21).** `StreamCapture::wait` checks expiry before reporting completion, the `try_wait` loop refuses a child whose completion it observed after the deadline, and the version probe uses a checked deadline; output collection and late process completion are deadline failures with `exit_code: None`.
- **`karpal-verify` — a non-regular input is refused without opening it (U21).** The runner calls `fs::metadata` before reading the checked input: a directory, FIFO, socket or device fails immediately with `input is not a regular file: <path>` and no digest or snapshot; symlinks to regular files are accepted.
- **`karpal-verify` — breaking: an unrepresentable deadline is a typed failure (U21).** `LocalProcessRunner::with_deadline(Duration::MAX)` reports `Failure` with stderr `deadline out of range` and `exit_code: None` instead of panicking on instant overflow.
- **`karpal-verify` — breaking: non-UTF-8 snapshot paths are refused before spawn (U21).** A snapshot whose path cannot be represented as UTF-8 fails with stderr `snapshot path is not valid UTF-8`; the guard removes the file and nothing is spawned.
- **`karpal-verify` — breaking: `ArtifactError::NonUtf8Path` is new (U21).** `path_to_string` returns `Result<String, ArtifactError>` instead of expecting UTF-8, and the artifact writers surface the typed error for any non-UTF-8 record path (exhaustive-match break).
- **`karpal-verify` — CI manifest path and links follow the Lean artifact record's directory (U21).** `write_report_files` derives `{module_name}.manifest.json` from `report.lean_module.artifact_path`'s parent directory (falling back to `<root>/lean` when absent), so a custom `ArtifactLayout::lean_dir` writes the manifest and markdown link there.

### Fixed (0.10 audit)

- **`karpal-verify` — trust boundary and proof bridge hardened (U9).** `Certified<B, P, T>` is invariant in both `B` and `P` (`PhantomData<fn(B) -> B>`, `PhantomData<fn(P) -> P>`), so a certificate's property index cannot be widened by safe coercion; the unsafe import contract on `assume`/`into_proven` states the `Proven::axiom` conditions (canonical statement of `P` for `T`, every assumption holding, and `P` holding type-wide); `Certificate::matches_obligation` and `Certified::assume_checked` check statement correspondence at the digest level (returning `TrustError`, re-exported from the crate root); and `ProofBridge::certificate` takes no backend type parameter and mints only `ProofTestCertificate` provenance — test evidence can no longer mint SMT, Lean or Kani certificates through the bridge.
- **`karpal-verify` — trust and identity hardening (U5b).** `ExecutionResult::is_trusted_success` now requires the transcript to reproduce the stored status: SMT scans both streams for status tokens, spaced error forms, unsupported status and stderr noise; Lean counts locationless/JSON `sorry` admissions and unparsed error markers across both streams; Kani requires the `VERIFICATION:- SUCCESSFUL` completion record and rejects `FAILED` (and any missing record adds `kani: no completion record`). `InvocationPlan` carries the obligation statement digest and exported artifact digest; `LocalProcessRunner` re-hashes `input_files[0]` immediately before spawning and refuses changed artifacts without spawning. `certificate_for` replaces the free-label lookup and returns `Err(TrustError)` when a plan is bound to a different statement; returned results are matched to their requested plan by `PartialEq` (`runner returned a result for a different plan`). Reports serialize `smt`/`kani`/`lean` backend state so failed and unrun never collide, file names sanitize every character outside `[A-Za-z0-9_.-]`, non-UTF-8 artifact roots are refused (`ArtifactError::NonUtf8Root`), local processes have a default 600 s deadline with `with_deadline`, the version probe runs in the plan's working directory, and the three-tier sidecar uses the shared JSON escaper. - **`karpal-verify` — left_inverse/right_inverse: argument order `(op, inverse, identity)` restored; the interim `(op, identity, inverse)` at 0.10.0-alpha never shipped.**
- **`karpal-verify` — the version probe waits out a busy executable (gate fix).** A freshly written executable is `ETXTBSY` while any process holds a write descriptor on it, and a concurrent `spawn` in another thread of the same process copies that descriptor into its child until the child execs. `LocalProcessRunner` now retries the `--version`/`-version` probe for up to 1 s on `ExecutableFileBusy` instead of reporting no version (and, since the probe precedes every execution, instead of failing the execution of a just-written script). Found as a ~1 % flake of `tests/deadlines.rs` under parallel test threads; pinned by `the_version_probe_waits_out_a_busy_executable`.

### Added (0.10 audit)

- **`karpal-verify` — `ArtifactKind` (`Smt`, `Lean`, `Kani`) and `ArtifactBatch::{record, plan}` added (U5).** Lookup helpers select a written record or plan by kind and obligation id.
- **`karpal-verify` — `ObligationBundle::validate` added (U1b).** It validates every obligation, rejects duplicate obligation names and same-named uninterpreted symbols with different arity/sorts (`InconsistentSymbol`).
- **`karpal-verify` — `InvocationPlan::{with_obligation_id, with_statement_digest, with_artifact_digest, with_theorem_digests}` added (U5/U5b/U10).** Builder methods set the plan binding fields used by artifact writers and trust checks.
- **`karpal-verify` — `hash` module and `hash::sha256_hex` added (U1).** In-crate FIPS 180-4 SHA-256 supplies obligation and artifact digests.
- **`karpal-verify` — `json` module (`escape_string`, `string`) and crate-root `escape_json_string` alias added (U5/U5b).** Shared JSON escaping replaces per-module `esc` helpers; `decode_json_string_value` is recorded under U11.
- **`karpal-verify` — law marker structs `HasLeftIdentity`, `HasRightIdentity`, `HasIdentity`, `LeftDistributes`, `RightDistributes`, `LeftAnnihilates`, `RightAnnihilates` added (U1b).** They are re-exported from the crate root and used as the property labels for the corresponding laws.
- **`karpal-verify` — `ArithOp` (`Add`, `Sub`, `Mul`, `Neg`) and `Term::{arith, add, sub, mul, neg}` added (U1).** SMT renders them as `+`/`-`/`*`, Lean as infix/negation, and Kani as checked i64 arithmetic.
- **`karpal-verify` — declaration/symbol API added (U1/U1b).** `Parameter`, `SymbolDeclaration` (`constant`, `constant_defined`, `function`, `function_defined`, `arity`), `Declaration::name`, `Obligation::{with_symbol, variables, symbols, validate}` are added; `Obligation::validate` validates names, uniqueness, scoping, cycles, arities, sorts and term-node budget.
- **`karpal-verify` — `ObligationError` enum added (U1/U1b).** Variants cover empty names, duplicate/undeclared declarations, arity/sort/arithmetic errors, missing roles, term budget, parameter shadowing, reserved names, definition cycles and inconsistent symbols; `MissingRole` converts from `SignatureError`.
- **`karpal-verify` — `Obligation::{left_annihilator, left_annihilator_in, right_annihilator, right_annihilator_in}` added (U1b).** They state `0 * a = 0` and `a * 0 = 0` using declared `mul`/`zero` symbols.
- **`karpal-verify` — `ProofEvidence::{witness_ref, certificate_notes}` made public (U9).** Callers can inspect the witness reference and provenance notes minted into bridge certificates.
- **`karpal-verify` — `ObligationReport::{to_json, to_markdown}` added (U5b).** Per-obligation rendering serializes its id, status, artifact path and `smt`/`kani` backend detail.
- **`karpal-verify` — `SmtVerdict` (`Sat`, `Unsat`, `Unknown`, `Untrusted(String)`) and `SmtOutput::verdict` added (U5).** The verdict requires exactly one stored status token matching `status`, no errors and no non-response lines.

## [0.9.1] — 2026-09-13

### Fixed

- **`karpal.recommend` recall beyond canonical phrases** — the 0.9.0 matcher only matched the *whole* goal as a substring of five curated fields and never consulted the `summary` field; the four documented near-miss queries from the Knopper practitioner run (PR #160) all returned zero. A **token tier** now indexes summaries and aliases: tokenization with a light symmetric stemmer (plurals, `-ing`/`-ed`, prefix matching), graded by distinct matched-query-token count (capped at substring-tier relevance 3). All four documented queries now rank their target concept **first** ("bidirectional focus on a part of a structure, get and put" → `optic`; "state and a focus position" → `comonad-transformers`; "least upper bound join" → `lattice`; "commuting two layers" → `traversable`).

### Added

- **Zero-result diagnostics for `karpal.recommend`** (Lonis #21 R7): when nothing recalls with confidence, the payload carries a `diagnostics` object — an explanatory note distinguishing "wrong phrasing" from "nothing exists", plus the nearest concepts by vocabulary overlap — instead of a silent empty list.
- **`catalog_version` drift gate** — the overlay's `catalog_version` must equal the workspace version (was decoratively stamped `0.9.0-dev`); the version-bump PR that forgets to restamp fails CI.

### Changed

- Provider/blocks goldens for `karpal.recommend` and `karpal.plan` regenerated: token-tier evidence and the always-present `diagnostics` field (`null` on confident matches) are deliberate contract changes.

### Documentation

- Root README's workspace table now lists all nineteen crates (was missing `karpal-topos`, `karpal-index`, `karpal-discovery` — both release flagships were absent).
- `karpal-topos` rustdoc no longer describes 16C/16D as future sub-phases (complete since 0.8.0).
- mdBook (EN + JA): guide and reference pages document the token tier and diagnostics.

## [0.9.0] — 2026-08-20

### Added

- **Phase 19: `karpal-discovery` — the agent-first discovery runtime** (the second Lonis vertical). A new std-only crate expanding the discovery substrate, with the `karpal` binary (gated on the `lonis` feature) as a conforming Lonis `SubprocessProvider`:
  - **19-A — Structural catalog** (`extract_workspace` → `Catalog`): crates, modules, public items (traits with supertraits/methods, functions with signatures, structs, enums, type aliases, macros — declarative and the three proc-macro flavors under their importable names — consts), `pub use` re-exports (renames included), and the trait implementation graph (`implementors_of`). Deterministic, content-hashable.
  - **19-B — Semantic overlay** (`load_concept_overlay` → `ConceptOverlay`): 83 curated mathematical concepts across every workspace crate (names, aliases, problem shapes, `generalizes`/`composes_with`/`alternative_to`/`dual_of` relations, stability and cost tiers), embedded via `include_str!` and validated against the catalog — CI rejects overlays referencing missing symbols (drift gate).
  - **19-C — Project inspector** (`inspect_workspace` → `ProjectSnapshot`): workspace/package metadata, dependencies with registry/path/git/workspace source discrimination, features, targets (explicit + conventional auto-discovery), inferred platform constraints (no_std mode), and resolved dependencies from `Cargo.lock`. Read-only; no `cargo` spawn.
  - **Imported-symbol analysis** (`analyze_imports` → `ImportsReport`): resolves a project's `use` statements against the catalog (leaf-tolerant, re-export-aware), reporting resolved symbols with per-file counts, unresolved catalog-crate imports as a drift signal, and globs — joined to the overlay via `concepts_used`.
  - **19-D/E — Provider surface & discovery commands**: `karpal --mode json manifest | tools list | tools describe | call` (ADR-0006 v0), hosting `karpal.search`, `karpal.detail`, `karpal.concepts`, `karpal.imports`.
  - **19-F — Category-theoretic planner** (`recommend` + `plan`): dogfoods the library at runtime — `karpal-core` `Semigroup`/`Monoid` score aggregation, `karpal-algebra` `BoundedLattice` Pareto ranking, `karpal-free` `Free`-monad plan construction with catamorphic normalization. Exposed as `karpal.recommend` / `karpal.plan`.
  - **19-G — Probe registry** (`probe_catalog` / `run_probe`): five bounded, read-only, deterministic probes dogfooding `karpal-core` (functor/monad laws), `karpal-proof` (law checkers), `karpal-schubert-types` (structured emptiness: Positive vs StructuralZero), `karpal-recursion` (ana/cata/hylo agreement), and `karpal-diagram` (coherence witnesses). Exposed as `karpal.probe_list` / `karpal.probe_describe` / `karpal.probe_run`.
  - **19-H — Hardening**: output-contract golden tests (provider JSON byte-pinned; block payloads golden with normalized provenance), `karpal-index` compatibility mode (`karpal --index-compat search|detail|crates|hierarchy [--json]`, the legacy JSON shapes over the new catalog), and a publish-order drift gate (every workspace member must appear in `publish.yml`).
- **Phase 19 documentation** — mdBook coverage in both languages: a "Discovery with `karpal`" guide (provider protocol, all nine tools with real outputs, index-compat) and a comprehensive Discovery Runtime reference (architecture, library API, dogfooding, drift gates), each with a Japanese counterpart; the legacy `karpal-index` guide carries a successor banner. `karpal-discovery`'s README is restructured (tool table, quickstart, architecture); the ROADMAP Phase 19 status is current; a consolidated phase design record lands in `docs/plans/`.
- **Lonis 0.1.0 registry deps** — the `lonis` feature (and the `karpal` binary) are publishable: `lonis-schema` 0.1 + `lonis-core` 0.1 as crates.io dependencies, replacing pre-publication git pins. The wire block validates against the curated `block-v1.json` envelope schema in CI.

### Migration

- `karpal-index` (published at 0.8.0) remains in place; the `karpal` binary's `--index-compat` mode preserves its JSON contract over the new catalog (documented divergences: `path` carries the module path without `:line`, `summary` is the first doc sentence, `subtraits` is empty — parity with the legacy indexer). Deprecation follows after consumers migrate.

## [0.8.0] — 2026-07-22

### Added

- **Phase 16B: Presheaves & Sieves** — new `karpal-topos` crate with `SmallCategory` trait (objects as phantom types, morphisms as data), `ChainCat<N>` (finite poset category), `DiscreteCat`, `Presheaf<C>` (contravariant functors `C^op → Set`), `Representable<c>` (the hom-presheaf), `FiniteSieve` (precomposition-closed families), and the Yoneda lemma as a computable bijection (`yoneda_apply`/`yoneda_extract`). 25 tests.
- **Phase 16C: Subobject Classifier & Finite Limits** — `Omega` presheaf (Ω(i) = sieves on i = chain Heyting lattice of `TruthValue` ranks), `Terminal` presheaf, `truth_at` map, `pullback_fiber`/`equalizer_fiber` (pointwise limits), `characteristic_at` (the χ morphism). 14 new tests.
- **Phase 16D: Grothendieck Topologies & Sheaves** — `GrothendieckTopology` trait with `TrivialTopology`/`DenseTopology` (axiom-verified), `LawvereTierneyTopology` closure operators (`j: Ω → Ω`), `is_separated_at`/`is_sheaf_at` sheaf condition, sheafification adjunction interface. 17 new tests. **Phase 16 complete** — the full topos stack.
- **Japanese mdBook localization** — all 47 pages translated to Japanese (`book-ja/`), deployed at `/book-ja/` subpath. Full coverage including the new Topos Theory reference page.
- **Topos Theory reference page** — comprehensive documentation of the `karpal-topos` crate added to both English and Japanese mdBooks (the headline feature of 0.8.0).

### Changed

- **Dependency updates** — `syn` 2.x → 3.0 (major), `serde` 1.0.219, `serde_json` 1.0.140, `proc-macro2` 1.0.101, `quote` 1.0.40 (dependabot).
- **karpal-higher clippy cleanup** — resolved 7 `--all-targets` clippy warnings in test code (unused imports, unit-value let bindings).

### Design Documents

- [Phase 16B: Presheaves & Sieves](docs/plans/2026-07-19-phase-16b-presheaves.md)
- [Phase 16C: Subobject Classifier & Finite Limits](docs/plans/2026-07-20-phase-16c-classifier.md)
- [Phase 16D: Grothendieck Topologies & Sheaves](docs/plans/2026-07-20-phase-16d-sheaves.md)

## [0.7.0] — 2026-07-05

### Added

- **Phase 16A: `HeytingAlgebra`** trait in `karpal-algebra` — bounded lattice with implication (`implies`, `neg`), the algebraic foundation for structured emptiness. Instances for `bool` and all integer types.
- **Phase 14D: LR-enriched category** — `SchubertEnrichedCategory` with `IntersectionKind` hom-objects and `meet_intersection_kinds()` lattice-meet composition for worst-case zero propagation through structured truth values.
- **RichCat** — `TwoCategory` with contentful 2-morphisms. `TwoCell` type carries provenance labels that compose vertically (`id;naturality;associator`), addressing the RABBIT HOLE question: "when do 2-morphisms stop being `()`?"
- **`ContravariantLt`** — lifetime-aware contravariant functor hierarchy using `HKTLt { type Of<'a, T> }`, removing the `'static` requirement that blocked `Box<dyn Fn>`-based contravariants from working with borrowed data (#93).
- **`loop_fixpoint()`** — iterative convergence combinator for `FnA` arrows, the strict-evaluation analog to Haskell's lazy `loop`. Returns `Some(b)` on convergence, `None` if fixpoint not reached within `max_iterations` (#94).
- **karpal-index `--json`** — all four CLI commands (search, detail, crates, hierarchy) now support JSON output for AI-agent programmatic consumption.
- **mdBook documentation** — full English documentation with IA Navy theme, 45 pages including all 24 reference pages ported from HTML, 7 examples, and design notes. Deployable via Netlify.
- **Blanket impls** for `FunctorSt`/`ApplicativeSt`/`ChainSt` — any type implementing `Functor`/`Applicative`/`Chain` now automatically implements the `'static`-bounded transformer hierarchy, eliminating 12 duplicate manual impls (#97).

### Changed

- **Removed `Comonad` instance for `OptionF`** — `extract` panicked on `None`, violating totality. `OptionF` still implements `Extend`; `CofreeF<OptionF>` retains its Comonad instance (extracts from `Cofree.head`, not `Option`) (#92).
- **Removed `CokleisliF<OptionF>`** — Cokleisli `id = extract`, which must be total.
- **Documented `ArrowLoop::loop_arrow`** as single-pass (strict evaluation limitation). The feedback value is computed but discarded because there's no second iteration without laziness.
- **Documented State monad correctness** — the adjunction-derived State monad (`state_chain`) was correct all along; clarified documentation explaining why it's hand-written rather than using generic `adjunction_chain` (ReaderF can't implement Functor due to `'static`) (#96).
- **Documented `ReaderTF`/`StateTF` `ApplicativeSt` limitation** — these transformers cannot implement `ApplicativeSt` because `Box<dyn Fn>` closures must be `Fn` (callable multiple times), but `pure_st` consumes the value without `Clone` — the same `Fn`/`FnOnce` friction as FreeAp `fold_map` (#98).

### Fixed

- **Proserpina documentation critique** — 62 findings across 45 mdBook pages resolved: 9 blockers, 28 major, 14 minor. 7 code-level issues tracked as GitHub issues #92-#98, all resolved. Version/license staleness (28 AGPL refs → Apache-2.0), duplicate Getting Started pages merged, trust boundary warning added to verified-domain-api example.

### Design Documents

- [Rust Closure Traits as a Category-Theoretic Barrier](docs/dev/rust-closure-categorical-barrier.md) — cohesive analysis of why `FnOnce`/`Fn`/`FnMut` blocks natural category-theoretic encodings
- [FreeAp fold_map: Why It's Impossible in Rust](docs/dev/freeap-fold-map-exploration.md) — four alternative encodings explored, all fail
- [Contravariant Lifetime Bounds](docs/dev/contravariant-lifetime-bounds.md) — why `'static` is inherent to `Box<dyn Fn>` and how lifetime GATs help

## [0.6.1] — 2026-07-01

### Added

- `IsNumericallyCorrect` property type in `karpal-verify` for GPU kernel numerical correctness verification
- `GpuObligationBundle::with_numerical_correctness()` builder method (DeepReinforce exact-match protocol)

## [0.6.0] — 2026-06-28

### License Change

**Karpal is now licensed under Apache-2.0 + CLA.** Previous releases (0.5.x)
were licensed under AGPL-3.0-or-later; those versions remain available on
crates.io permanently. Starting with 0.6.0, all code ships under Apache-2.0
to maximize enterprise adoption. See [CONTRIBUTING.md](CONTRIBUTING.md) for
the CLA.

### Added — Phase 15: `karpal-higher`

New crate implementing 2-categories, enriched categories, bicategories, and
higher functors/monads:

- **`TwoCategory`** trait — strict 2-categories with objects, 1-morphisms,
  and 2-morphisms. `Cat` instance (the 2-category of categories).
- **`Bicategory`** trait — weakened 2-categories with associator, left/right
  unitors as isomorphisms.
- **`EnrichedCategory<V>`** trait — categories enriched over a monoidal base.
  `SetEnrichment`/`SetCategory` (ordinary categories), `MonoidEnrichment`.
- **`FFunctor<C1, C2>`** — functor between 2-categories preserving
  1-morphisms and 2-morphisms. `IdentityFFunctor` instance.
- **`FMonad<C>`** — monad in the endofunctor 2-category with `unit` and
  `multiply` 2-morphisms.
- **Coherence witnesses** — `InterchangeIdentity`, `BicategoryPentagonIdentity`,
  `BicategoryTriangleIdentity` as type-level `karpal-proof::Justifies` witnesses.
- **Verification integration** — `HigherCoherenceCertificate` backend and
  `higher_coherence_certificates()` generating `Certificate`s via `ProofBridge`.

### Added — `karpal-index` CLI

New binary for AI-agent library discovery:

- `karpal-index search <query>` — fuzzy search types/traits/functions
- `karpal-index detail <name>` — full signature, docs, methods, implementors
- `karpal-index crates` — workspace crate listing
- `karpal-index hierarchy <trait>` — supertraits, subtraits, implementors

### Changed

- Relicensed entire workspace from AGPL-3.0-or-later to Apache-2.0
- All source files now carry `SPDX-License-Identifier: Apache-2.0` headers
- CONTRIBUTING.md updated with CLA reference
- Publish workflow updated with correct dependency ordering and all crates
- Version bumped 0.5.0 → 0.6.0 across all 17 workspace crates

## [0.5.0] — 2026-05-24

### Added — Phase 12 extensions

- Kani verification backend with harness generation
- GPU compute obligation builders for Metal/MSL kernel contracts
- `karpal-verify-derive` companion proc-macro crate (`#[export_obligations]`)
- `karpal-proof` bridge (`ProofBridge`, `ProofEvidence`)
- Continuous verification CI workflow

### Added — Phase 13: `karpal-diagram`

- Monoidal category traits: `Tensor`, `Braiding`, `Symmetry`, `Trace`
- String-diagram DSL with `Identity`, `Box`, `Sequence`, `Parallel`, `Swap`,
  `Cup`, `Cap` nodes
- Runtime diagram normalization with `NormalizationTrace` and 6 rewrite rules
- Compact-closed cup/cap yanking normalization
- Text and SVG renderers
- Type-level coherence witnesses: `PentagonIdentity`, `TriangleIdentity`,
  `HexagonIdentity`
- Diagrammatic rewriting bridge: `ByNormalization`, `ByYanking`
- Verification integration: `CoherenceCertificate`, `coherence_certificates()`

### Added — Phase 14: `karpal-schubert-types`

- `SchubertType` — Schubert classes in Grassmannians via `amari-enumerative`
- `Intersection` / `IntersectionKind` — LR coefficient intersection
- `SchubertTyped` trait + `SchubertProven<M, T>` proof-carrying values
- `compose_checks()` — chained type-check composition via LR rule
- External verification: `schubert_bundle()` + `verify_schubert()`

### Changed

- Relicensed workspace from `MIT OR Apache-2.0` to `AGPL-3.0-or-later`
- Version bumped 0.4.0 → 0.5.0
