// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Law and stack suite for the four transformers.
//!
//! Every property runs the *published* equations (each module's `# Laws`
//! section) over effectful, branching and failing computations — never only
//! over `pure` — and over every inner monad the crate claims as an instance
//! (`IdentityF`, `OptionF`, `ResultF<i32>`, `VecF`), every transformer, and
//! stacks two and three deep.
//!
//! The design: a [`Spec`] says how to build, in some monad `M`, an *effectful
//! computation* from a seed and an *effectful continuation* from a seed.
//! [`check_monad_laws`] then runs the functor and monad laws through the `St`
//! traits on both sides independently and compares. Every transformer is
//! described the same way, so one body covers base monads, `ExceptT`/`WriterT`
//! and stacks over them.
//!
//! `ReaderTF` and `StateTF` have no `ApplicativeSt` (so no trait `pure`); a
//! [`Spec`] therefore carries its own `pure`. For them the five laws are built
//! with the transformer's own operations — free functions and `St` trait methods
//! alike — and only then run at an environment / initial state generated
//! *independently* of the law's value (see [`check_transformer_laws`]).

use std::fmt::Debug;
use std::rc::Rc;

use karpal_core::hkt::{HKT, IdentityF, OptionF, ResultF, VecF};
use karpal_effect::{
    ApplicativeSt, ChainSt, ExceptTF, MonadTrans, ReaderT, ReaderTF, StateT, StateTF, WriterTF,
    except_t_catch, except_t_chain, except_t_pure, except_t_throw, reader_t_ask, reader_t_chain,
    reader_t_fmap, reader_t_local, reader_t_pure, reader_t_reader, state_t_chain, state_t_fmap,
    state_t_get, state_t_modify, state_t_pure, state_t_put, state_t_run, writer_t_chain,
    writer_t_fmap, writer_t_listen, writer_t_pass, writer_t_pure, writer_t_tell,
};
use proptest::prelude::*;

// ---------------------------------------------------------------------------
// Seed-indexed pure functions (data-dependent, so two sides of a law take
// genuinely different paths through the data)
// ---------------------------------------------------------------------------

fn seed(k: i16) -> i32 {
    i32::from(k)
}

/// Three-way branching map keyed by a seed.
fn fmap_f(k: i16) -> impl Fn(i32) -> i32 + Clone + 'static {
    move |x| match x.rem_euclid(3) {
        0 => x.wrapping_add(seed(k)),
        1 => x.wrapping_mul(2).wrapping_sub(seed(k)),
        _ => x.wrapping_sub(seed(k)),
    }
}

fn fmap_g(k: i16) -> impl Fn(i32) -> i32 + Clone + 'static {
    move |x| x.wrapping_add(seed(k)).wrapping_mul(3)
}

// ---------------------------------------------------------------------------
// The generic law runner
// ---------------------------------------------------------------------------

/// How to build effectful computations in the monad `M` from a seed.
///
/// Both fields are seed-indexed so that the two sides of every law are built
/// from independent values; `cont` returns an `Rc` so each closure can own
/// its own copy.
struct Spec<A: 'static, M: ChainSt + 'static> {
    name: &'static str,
    /// `pure` for this monad. `ReaderTF`/`StateTF` have no `ApplicativeSt`
    /// (a reusable `pure` needs `A: Clone`), so `pure` is supplied as a
    /// function rather than taken from a trait.
    pure: PureFn<A, M>,
    /// A computation that depends on the seed and may fail / branch.
    mk: MkFn<A, M>,
    /// A continuation family; `cont(seed)(v)` may fail / branch on `v`.
    cont: ContFamily<A, M>,
    /// Two endomaps of `A`, keyed by seed, for the functor-composition law.
    /// Both must act non-trivially on every component of `A`.
    endo_a: EndoFamily<A>,
    endo_b: EndoFamily<A>,
}

type PureFn<A, M> = Rc<dyn Fn(A) -> <M as HKT>::Of<A>>;
type MkFn<A, M> = Rc<dyn Fn(i16) -> <M as HKT>::Of<A>>;
type ContFamily<A, M> = Rc<dyn Fn(i16) -> Rc<dyn Fn(A) -> <M as HKT>::Of<A>>>;
/// A seed-indexed family of endomaps of `A`.
type EndoFamily<A> = Rc<dyn Fn(i16) -> Rc<dyn Fn(A) -> A>>;

/// `Spec` over the plain integer element type.
type IntSpec<M> = Spec<i32, M>;

/// `endo_a`/`endo_b` for integer specs: the data-dependent maps above.
fn int_endos() -> (EndoFamily<i32>, EndoFamily<i32>) {
    (
        Rc::new(|s| Rc::new(fmap_f(s))),
        Rc::new(|s| Rc::new(fmap_g(s))),
    )
}

/// Functor identity & composition; monad left identity, right identity,
/// associativity — all over `mk`/`cont`.
fn check_monad_laws<A, M>(sp: &Spec<A, M>, x: A, s1: i16, s2: i16, s3: i16)
where
    A: Clone + 'static,
    M: ChainSt + 'static,
    M::Of<A>: PartialEq + Debug,
{
    let pure = sp.pure.clone();
    // `m` is rebuilt from its seed on each use: M::Of<i32> is not Clone in
    // general, and rebuilding keeps the two sides of each equation independent.
    let m = || (sp.mk)(s1);
    let f: Rc<dyn Fn(A) -> M::Of<A>> = (sp.cont)(s2);
    let g: Rc<dyn Fn(A) -> M::Of<A>> = (sp.cont)(s3);

    // Functor identity: fmap(id, m) == m
    assert_eq!(M::fmap_st(m(), |a| a), m(), "{}: functor identity", sp.name);

    // Functor composition: fmap(g . f, m) == fmap(g, fmap(f, m))
    let (ff, gg) = ((sp.endo_a)(s1), (sp.endo_b)(s2));
    let (ff1, gg1) = (ff.clone(), gg.clone());
    assert_eq!(
        M::fmap_st(m(), move |a| gg1(ff1(a))),
        M::fmap_st(M::fmap_st(m(), move |a| ff(a)), move |a| gg(a)),
        "{}: functor composition",
        sp.name
    );

    // Left identity: chain(pure(x), f) == f(x)
    let f1 = f.clone();
    assert_eq!(
        M::chain_st(pure(x.clone()), move |a| f1(a)),
        f(x),
        "{}: left identity",
        sp.name
    );

    // Right identity: chain(m, pure) == m  (eta-expanded: the law names `pure` as a function)
    #[allow(clippy::redundant_closure)]
    let right = M::chain_st(m(), move |a| pure(a));
    assert_eq!(right, m(), "{}: right identity", sp.name);

    // Associativity: chain(chain(m, f), g) == chain(m, |a| chain(f(a), g))
    let (f2, f3, g2) = (f.clone(), f.clone(), g.clone());
    let lhs = M::chain_st(M::chain_st(m(), move |a| f2(a)), move |b| g2(b));
    let rhs = M::chain_st(m(), move |a| {
        let g3 = g.clone();
        M::chain_st(f3(a), move |b| g3(b))
    });
    assert_eq!(lhs, rhs, "{}: associativity", sp.name);
}

// ---------------------------------------------------------------------------
// Specs for the base monads (through the St blanket bridge)
// ---------------------------------------------------------------------------

fn option_spec() -> IntSpec<OptionF> {
    let (endo_a, endo_b) = int_endos();
    IntSpec {
        name: "OptionF",
        endo_a,
        endo_b,
        pure: Rc::new(OptionF::pure_st),
        mk: Rc::new(|s| {
            if s.rem_euclid(3) == 0 {
                None
            } else {
                Some(seed(s))
            }
        }),
        cont: Rc::new(|s| {
            Rc::new(move |v| {
                if v.rem_euclid(5) == 0 {
                    None
                } else {
                    Some(fmap_f(s)(v))
                }
            })
        }),
    }
}

fn result_spec() -> IntSpec<ResultF<i32>> {
    let (endo_a, endo_b) = int_endos();
    IntSpec {
        name: "ResultF<i32>",
        endo_a,
        endo_b,
        pure: Rc::new(ResultF::pure_st),
        mk: Rc::new(|s| {
            if s.rem_euclid(3) == 0 {
                Err(seed(s))
            } else {
                Ok(seed(s))
            }
        }),
        cont: Rc::new(|s| {
            Rc::new(move |v| {
                if v.rem_euclid(5) == 0 {
                    Err(v)
                } else {
                    Ok(fmap_f(s)(v))
                }
            })
        }),
    }
}

fn vec_spec() -> IntSpec<VecF> {
    let (endo_a, endo_b) = int_endos();
    IntSpec {
        name: "VecF",
        endo_a,
        endo_b,
        pure: Rc::new(VecF::pure_st),
        mk: Rc::new(|s| match s.rem_euclid(3) {
            0 => vec![],
            1 => vec![seed(s)],
            _ => vec![seed(s), -seed(s)],
        }),
        cont: Rc::new(|s| {
            Rc::new(move |v| match v.rem_euclid(4) {
                0 => vec![],
                1 => vec![fmap_f(s)(v)],
                _ => vec![fmap_f(s)(v), -v],
            })
        }),
    }
}

fn identity_spec() -> IntSpec<IdentityF> {
    let (endo_a, endo_b) = int_endos();
    IntSpec {
        name: "IdentityF",
        pure: Rc::new(|a| a),
        mk: Rc::new(seed),
        endo_a,
        endo_b,
        cont: Rc::new(|s| Rc::new(fmap_f(s))),
    }
}

// ---------------------------------------------------------------------------
// Specs for the transformers: ExceptT and WriterT (closure-free) over any M
// ---------------------------------------------------------------------------

/// ExceptT over `M`: the inner monad supplies its own effects (via `inner`),
/// lifted through [`MonadTrans`]; ExceptT adds a `throw` of its own.
///
/// The outer throw predicates are deliberately **disjoint** from the inner
/// specs' failure predicates (`s % 3 == 0`, `v % 5 == 0`): ExceptT throws on
/// `s % 3 == 1` / `v % 5 == 2`. Otherwise an inner failure could never be
/// observed — the outer layer would always throw first — and the stack laws
/// would be checked only on the success path. `except_reaches_every_class`
/// pins this.
fn except_spec<E: 'static + Clone, M>(inner: IntSpec<M>, err: E) -> IntSpec<ExceptTF<E, M>>
where
    M: ChainSt + ApplicativeSt + 'static,
    M::Of<i32>: Clone + PartialEq + Debug,
    M::Of<Result<i32, E>>: PartialEq + Debug,
{
    let inner = Rc::new(inner);
    let inner_c = inner.clone();
    let err = Rc::new(err);
    let err_c = err.clone();
    let (endo_a, endo_b) = int_endos();
    IntSpec {
        name: "ExceptTF",
        pure: Rc::new(|a| except_t_pure::<E, M, i32>(a)),
        endo_a,
        endo_b,
        mk: Rc::new(move |s| {
            if s.rem_euclid(3) == 1 {
                except_t_throw::<E, M, i32>((*err).clone())
            } else {
                // lift the inner computation: ExceptT's own effects sit on top of M's
                <ExceptTF<E, M> as MonadTrans<M>>::lift((inner.mk)(s))
            }
        }),
        cont: Rc::new(move |s| {
            let inner = inner_c.clone();
            let err = err_c.clone();
            Rc::new(move |v| {
                if v.rem_euclid(5) == 2 {
                    except_t_throw::<E, M, i32>((*err).clone())
                } else {
                    let c = (inner.cont)(s)(v);
                    let ff = fmap_f(s);
                    <ExceptTF<E, M> as MonadTrans<M>>::lift(M::fmap_st(c, ff))
                }
            })
        }),
    }
}

/// WriterT over `M` with `String` logs (non-commutative monoid).
fn writer_spec<M: ChainSt + ApplicativeSt + 'static>(
    inner: IntSpec<M>,
) -> IntSpec<WriterTF<String, M>>
where
    M::Of<(i32, String)>: PartialEq + Debug,
    M::Of<i32>: PartialEq + Debug,
{
    let inner = Rc::new(inner);
    let inner_c = inner.clone();
    let (endo_a, endo_b) = int_endos();
    IntSpec {
        name: "WriterTF<String>",
        pure: Rc::new(|a| writer_t_pure::<String, M, i32>(a)),
        endo_a,
        endo_b,
        mk: Rc::new(move |s| {
            // an effectful inner computation, re-tagged with a log
            let tag = if s.rem_euclid(2) == 0 { "L" } else { "R" }.to_string();
            let m = (inner.mk)(s);
            M::fmap_st(m, move |v| (v, tag.clone()))
        }),
        cont: Rc::new(move |s| {
            let inner = inner_c.clone();
            Rc::new(move |v| {
                let tag = if v.rem_euclid(2) == 0 { "a" } else { "b" }.to_string();
                let c = (inner.cont)(s)(v);
                M::fmap_st(c, move |w| (w, tag.clone()))
            })
        }),
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    // ---- base monads via the St bridge ----
    #[test]
    fn base_identity(x in -100i32..100, s1 in -20i16..20, s2 in -20i16..20, s3 in -20i16..20) {
        check_monad_laws(&identity_spec(), x, s1, s2, s3);
    }
    #[test]
    fn base_option(x in -100i32..100, s1 in -20i16..20, s2 in -20i16..20, s3 in -20i16..20) {
        check_monad_laws(&option_spec(), x, s1, s2, s3);
    }
    #[test]
    fn base_result(x in -100i32..100, s1 in -20i16..20, s2 in -20i16..20, s3 in -20i16..20) {
        check_monad_laws(&result_spec(), x, s1, s2, s3);
    }
    #[test]
    fn base_vec(x in -50i32..50, s1 in -8i16..8, s2 in -8i16..8, s3 in -8i16..8) {
        check_monad_laws(&vec_spec(), x, s1, s2, s3);
    }

    // ---- ExceptT over each base monad ----
    #[test]
    fn except_over_option(x in -100i32..100, s1 in -20i16..20, s2 in -20i16..20, s3 in -20i16..20) {
        check_monad_laws(&except_spec::<i32, OptionF>(option_spec(), 7), x, s1, s2, s3);
    }
    #[test]
    fn except_over_result(x in -100i32..100, s1 in -20i16..20, s2 in -20i16..20, s3 in -20i16..20) {
        check_monad_laws(&except_spec::<i32, ResultF<i32>>(result_spec(), 7), x, s1, s2, s3);
    }
    #[test]
    fn except_over_vec(x in -50i32..50, s1 in -8i16..8, s2 in -8i16..8, s3 in -8i16..8) {
        check_monad_laws(&except_spec::<i32, VecF>(vec_spec(), 7), x, s1, s2, s3);
    }
    #[test]
    fn except_over_identity(x in -100i32..100, s1 in -20i16..20, s2 in -20i16..20, s3 in -20i16..20) {
        check_monad_laws(&except_spec::<i32, IdentityF>(identity_spec(), 7), x, s1, s2, s3);
    }

    // ---- WriterT over each base monad ----
    #[test]
    fn writer_over_option(x in -100i32..100, s1 in -20i16..20, s2 in -20i16..20, s3 in -20i16..20) {
        check_monad_laws(&writer_spec(option_spec()), x, s1, s2, s3);
    }
    #[test]
    fn writer_over_result(x in -100i32..100, s1 in -20i16..20, s2 in -20i16..20, s3 in -20i16..20) {
        check_monad_laws(&writer_spec(result_spec()), x, s1, s2, s3);
    }
    #[test]
    fn writer_over_vec(x in -50i32..50, s1 in -8i16..8, s2 in -8i16..8, s3 in -8i16..8) {
        check_monad_laws(&writer_spec(vec_spec()), x, s1, s2, s3);
    }
    #[test]
    fn writer_over_identity(x in -100i32..100, s1 in -20i16..20, s2 in -20i16..20, s3 in -20i16..20) {
        check_monad_laws(&writer_spec(identity_spec()), x, s1, s2, s3);
    }

    // ---- stacks two deep: ExceptT over WriterT and WriterT over ExceptT ----
    #[test]
    fn stack_except_writer(x in -50i32..50, s1 in -8i16..8, s2 in -8i16..8, s3 in -8i16..8) {
        let inner = writer_spec(option_spec());
        check_monad_laws(&except_spec::<i32, WriterTF<String, OptionF>>(inner, 7), x, s1, s2, s3);
    }
    #[test]
    fn stack_writer_except(x in -50i32..50, s1 in -8i16..8, s2 in -8i16..8, s3 in -8i16..8) {
        let inner = except_spec::<i32, OptionF>(option_spec(), 7);
        check_monad_laws(&writer_spec(inner), x, s1, s2, s3);
    }
}

// ---------------------------------------------------------------------------
// lift laws: lift is a monad morphism, for all four transformers
// ---------------------------------------------------------------------------

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// `lift(pure(a)) == pure(a)` and `lift(chain(m, f)) == chain(lift(m), lift . f)`.
    /// ExceptT and WriterT have `ApplicativeSt`, so both laws are statable.
    #[test]
    fn lift_laws_except_over_option(x in -100i32..100, s in -20i16..20, t in -20i16..20) {
        type M = OptionF;
        type T = ExceptTF<i32, M>;
        let m: <M as HKT>::Of<i32> = if s.rem_euclid(3) == 0 { None } else { Some(seed(s)) };
        let f = move |v: i32| -> <M as HKT>::Of<i32> { if v.rem_euclid(5) == 0 { None } else { Some(fmap_f(t)(v)) } };
        // lift(pure(x)) == pure(x)
        assert_eq!(T::lift(M::pure_st(x)), T::pure_st(x));
        // lift preserves bind
        let lhs = T::lift(M::chain_st(m, f));
        let rhs = T::chain_st(T::lift(m), move |a| T::lift(f(a)));
        assert_eq!(lhs, rhs);
    }

    #[test]
    fn lift_laws_writer_over_option(x in -100i32..100, s in -20i16..20, t in -20i16..20) {
        type M = OptionF;
        type T = WriterTF<String, M>;
        let m: <M as HKT>::Of<i32> = if s.rem_euclid(3) == 0 { None } else { Some(seed(s)) };
        let f = move |v: i32| -> <M as HKT>::Of<i32> { if v.rem_euclid(5) == 0 { None } else { Some(fmap_f(t)(v)) } };
        assert_eq!(T::lift(M::pure_st(x)), T::pure_st(x));
        let lhs = T::lift(M::chain_st(m, f));
        let rhs = T::chain_st(T::lift(m), move |a| T::lift(f(a)));
        assert_eq!(lhs, rhs);
    }

    /// ReaderT/StateT have no `ApplicativeSt` (reusable `pure` needs `A: Clone`);
    /// `lift(pure)` is stated against the standalone `*_pure`, and `lift`-preserves-bind
    /// through the `ChainSt` impl. Both now work over an inner monad whose values are
    /// `Clone` — which is what the `Rc` carrier buys.
    #[test]
    fn lift_laws_reader_over_option(x in -100i32..100, s in -20i16..20, t in -20i16..20, e in -50i32..50) {
        type M = OptionF;
        type T = ReaderTF<i32, M>;
        let m: <M as HKT>::Of<i32> = if s.rem_euclid(3) == 0 { None } else { Some(seed(s)) };
        let f = move |v: i32| -> <M as HKT>::Of<i32> { if v.rem_euclid(5) == 0 { None } else { Some(fmap_f(t)(v)) } };
        assert_eq!(T::lift(M::pure_st(x))(e), reader_t_pure::<i32, M, _>(x)(e));
        let lhs = T::lift(M::chain_st(m, f));
        let rhs = T::chain_st(T::lift(m), move |a| T::lift(f(a)));
        assert_eq!(lhs(e), rhs(e));
    }

    #[test]
    fn lift_laws_state_over_option(x in -100i32..100, s in -20i16..20, t in -20i16..20, s0 in -50i32..50) {
        type M = OptionF;
        type T = StateTF<i32, M>;
        let m: <M as HKT>::Of<i32> = if s.rem_euclid(3) == 0 { None } else { Some(seed(s)) };
        let f = move |v: i32| -> <M as HKT>::Of<i32> { if v.rem_euclid(5) == 0 { None } else { Some(fmap_f(t)(v)) } };
        assert_eq!(T::lift(M::pure_st(x))(s0), state_t_pure::<i32, M, _>(x)(s0));
        let lhs = T::lift(M::chain_st(m, f));
        let rhs = T::chain_st(T::lift(m), move |a| T::lift(f(a)));
        assert_eq!(lhs(s0), rhs(s0));
    }

    /// The F8 witnesses: with the `Rc` carrier, a Reader/State computation is `Clone`, so
    /// it can be lifted into an outer transformer. (Was a compile error with `Box`.)
    #[test]
    fn lift_over_reader_and_state(e in -50i32..50, s0 in -50i32..50) {
        fn assert_clone<T: Clone>() {}
        assert_clone::<<ReaderTF<i32, OptionF> as HKT>::Of<i32>>();
        assert_clone::<<StateTF<i32, OptionF> as HKT>::Of<i32>>();

        let r = reader_t_ask::<i32, OptionF>();
        let lifted = <ExceptTF<i32, ReaderTF<i32, OptionF>> as MonadTrans<ReaderTF<i32, OptionF>>>::lift(r);
        assert_eq!(lifted(e), Some(Ok(e)));
        let w = <WriterTF<String, ReaderTF<i32, OptionF>> as MonadTrans<ReaderTF<i32, OptionF>>>::lift(reader_t_ask::<i32, OptionF>());
        assert_eq!(w(e), Some((e, String::new())));

        let g = state_t_get::<i32, OptionF>();
        let lifted = <ExceptTF<i32, StateTF<i32, OptionF>> as MonadTrans<StateTF<i32, OptionF>>>::lift(g);
        assert_eq!(lifted(s0), Some((s0, Ok(s0))));
        let w = <WriterTF<String, StateTF<i32, OptionF>> as MonadTrans<StateTF<i32, OptionF>>>::lift(state_t_get::<i32, OptionF>());
        // WriterT wraps the *value*: get : StateT<S, M, S>  ~>  S -> M::Of<(S, (S, W))>
        let w: Option<(i32, (i32, String))> = w(s0);
        assert_eq!(w, Some((s0, (s0, String::new()))));
    }
}

// ---------------------------------------------------------------------------
// WriterT effect laws — with a NON-commutative monoid (String), so that
// `w1 <> w2` vs `w2 <> w1` is observable
// ---------------------------------------------------------------------------

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn writer_tell_is_morphic(w in "[a-c]{1,3}", w2 in "[d-f]{1,3}", w3 in "[g-i]{1,3}") {
        // tell w >> tell w' == tell (w <> w')  — pins the LEFT-to-right order
        let w = Rc::new(w);
        let w2 = Rc::new(w2);
        let w3 = Rc::new(w3);
        let seq = writer_t_chain::<String, IdentityF, _, _>(
            writer_t_tell::<String, IdentityF>((*w).clone()),
            {
                let w2 = w2.clone();
                move |_| writer_t_tell::<String, IdentityF>((*w2).clone())
            },
        );
        assert_eq!(seq, ((), (*w).clone() + &w2));
        // associativity: ((tell w >> tell w') >> tell w'') == tell w >> (tell w' >> tell w'')
        let (w1a, w1b, w1c) = (w.clone(), w.clone(), w.clone());
        let (w2a, w2b) = (w2.clone(), w2.clone());
        let (w3a, w3b) = (w3.clone(), w3.clone());
        let l = writer_t_chain::<String, IdentityF, _, _>(
            writer_t_chain::<String, IdentityF, _, _>(
                writer_t_tell::<String, IdentityF>((*w1a).clone()),
                {
                    let w2 = w2a.clone();
                    move |_| writer_t_tell::<String, IdentityF>((*w2).clone())
                },
            ),
            move |_| writer_t_tell::<String, IdentityF>((*w3a).clone()),
        );
        let r = writer_t_chain::<String, IdentityF, _, _>(
            writer_t_tell::<String, IdentityF>((*w1b).clone()),
            move |_| {
                let (w2, w3) = (w2b.clone(), w3b.clone());
                writer_t_chain::<String, IdentityF, _, _>(
                    writer_t_tell::<String, IdentityF>((*w2).clone()),
                    move |_| writer_t_tell::<String, IdentityF>((*w3).clone()),
                )
            },
        );
        assert_eq!(l, r);
        // tell empty is a right/left identity for sequencing
        let id_l = writer_t_chain::<String, IdentityF, _, _>(
            writer_t_tell::<String, IdentityF>(String::new()),
            {
                let w = w1c.clone();
                move |_| writer_t_tell::<String, IdentityF>((*w).clone())
            },
        );
        assert_eq!(id_l, ((), (*w).clone()));
    }

    #[test]
    fn writer_listen_tell(w in "[a-c]{1,5}") {
        // listen (tell w) == fmap (\() -> ((), w)) (tell w)
        let w = Rc::new(w);
        let told = writer_t_tell::<String, OptionF>((*w).clone());
        let lhs = writer_t_listen::<String, OptionF, ()>(told.clone());
        let rhs = writer_t_fmap::<String, OptionF, _, _>(told, {
            let w = w.clone();
            move |()| ((), (*w).clone())
        });
        assert_eq!(lhs, rhs);
        assert_eq!(lhs, Some((((), (*w).clone()), (*w).clone())));
    }

    #[test]
    fn writer_pass_identity(v in -50i32..50, w in "[a-c]{1,5}") {
        // PUBLISHED: pass (fmap (\a -> (a, id)) m) == m   — identity transformation
        let m: Option<(i32, String)> = Some((v, w.clone()));
        let tagged = writer_t_fmap::<String, OptionF, _, _>(m.clone(), |a| {
            (a, Box::new(|x: String| x) as Box<dyn Fn(String) -> String>)
        });
        assert_eq!(writer_t_pass::<String, OptionF, i32>(tagged), m);
        // …which for m = tell(w) is tell(w) — NOT pure(()) (whose log is empty).
        // (The module law was briefly mis-stated that way; this pins the fix.)
        prop_assert!(!w.is_empty());
        let told: ((), String) = writer_t_tell::<String, IdentityF>(w);
        let tagged_told = writer_t_fmap::<String, IdentityF, _, _>(told.clone(), |a| {
            (a, Box::new(|x: String| x) as Box<dyn Fn(String) -> String>)
        });
        assert_eq!(writer_t_pass::<String, IdentityF, ()>(tagged_told), told);
        assert_ne!(told, ((), String::new()));
    }

    #[test]
    fn writer_pass_applies_function(v in -50i32..50, w in "[a-c]{1,5}") {
        // pass (fmap (\a -> (a, f)) m) == fmap (\(a, w) -> (a, f w)) m
        let m: Option<(i32, String)> = Some((v, w.clone()));
        let upper = |x: String| x.to_uppercase();
        // tag the log with an uppercasing function, then `pass` it
        /// `pass` input: `((A, log transformer), W)` inside the inner monad.
        type Tagged<A> = Option<((A, Box<dyn Fn(String) -> String>), String)>;
        let tagged: Tagged<i32> = m.clone().map(|(a, w)| {
            (a, Box::new(move |x: String| upper(x)) as Box<dyn Fn(String) -> String>, w)
        }).map(|(a, f, w)| ((a, f), w));
        let lhs = writer_t_pass::<String, OptionF, i32>(tagged);
        // pass applies the function to the log and keeps the value
        assert_eq!(lhs, Some((v, w.to_uppercase())));
    }
}

// ---------------------------------------------------------------------------
// ExceptT effect laws
// ---------------------------------------------------------------------------

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn except_catch_laws(e in -50i32..50, a in -50i32..50, h in -50i32..50) {
        type E = i32;
        type M = OptionF;
        // catch (throw e) h == h e
        let thrown = except_t_throw::<E, M, i32>(e);
        let caught = except_t_catch::<E, M, i32>(thrown, move |x| Some(Ok(x.wrapping_add(h))));
        assert_eq!(caught, Some(Ok(e.wrapping_add(h))));
        // catch (pure a) h == pure a
        let pure_a = except_t_pure::<E, M, i32>(a);
        let caught_pure = except_t_catch::<E, M, i32>(pure_a, move |_| Some(Ok(h)));
        assert_eq!(caught_pure, Some(Ok(a)));
        // catch m throw == m  — for both branches
        for m in [Some(Ok(a)), Some(Err(e)), None] {
            let rethrown = except_t_catch::<E, M, i32>(m, |x| Some(Err(x)));
            assert_eq!(rethrown, m);
        }
        // chain (throw e) f == throw e  — short-circuit
        let chained = except_t_chain::<E, M, i32, i32>(Some(Err(e)), |x| Some(Ok(x + 1)));
        assert_eq!(chained, Some(Err(e)));
        // inner failure (None) propagates through chain and catch unchanged
        let none: <M as HKT>::Of<Result<i32, E>> = None;
        assert_eq!(except_t_chain::<E, M, i32, i32>(none, |x| Some(Ok(x))), None);
        assert_eq!(except_t_catch::<E, M, i32>(None, |x| Some(Ok(x))), None);
    }
}

// ---------------------------------------------------------------------------
// ReaderT laws: shared environment; `local` composes contravariantly
// ---------------------------------------------------------------------------

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn reader_monad_laws_with_environment_dependence(e in -100i32..100, s1 in -20i16..20, s2 in -20i16..20, s3 in -20i16..20) {
        // Computations that DEPEND on the environment (ask-based), not pure.
        let mk = |s: i16| -> ReaderT<i32, OptionF, i32> {
            Rc::new(move |env: i32| if s.rem_euclid(3) == 0 { None } else { Some(env.wrapping_add(seed(s))) })
        };
        let cont = |s: i16| -> Rc<dyn Fn(i32) -> ReaderT<i32, OptionF, i32>> {
            Rc::new(move |v: i32| {
                Rc::new(move |env: i32| {
                    if v.rem_euclid(5) == 0 { None } else { Some(fmap_f(s)(v).wrapping_sub(env)) }
                }) as ReaderT<i32, OptionF, i32>
            })
        };
        let m = || mk(s1);
        let f = cont(s2);
        let g = cont(s3);
        // functor identity & composition
        assert_eq!(reader_t_fmap::<i32, OptionF, _, _>(m(), |a| a)(e), m()(e));
        let (ff, gg) = (Rc::new(fmap_f(s1)), Rc::new(fmap_g(s2)));
        let (ff1, gg1) = (ff.clone(), gg.clone());
        assert_eq!(
            reader_t_fmap::<i32, OptionF, _, _>(m(), move |a| gg1(ff1(a)))(e),
            reader_t_fmap::<i32, OptionF, _, _>(reader_t_fmap::<i32, OptionF, _, _>(m(), move |a| ff(a)), move |a| gg(a))(e)
        );
        // left identity
        let f1 = f.clone();
        assert_eq!(reader_t_chain::<i32, OptionF, _, _>(reader_t_pure::<i32, OptionF, _>(e), move |a| f1(a))(e), f(e)(e));
        // right identity
        #[allow(clippy::redundant_closure)]
        let right = reader_t_chain::<i32, OptionF, _, _>(m(), |a| reader_t_pure::<i32, OptionF, _>(a));
        assert_eq!(right(e), m()(e));
        // associativity — the environment is the SAME on both sides
        let (f2, f3, g2) = (f.clone(), f.clone(), g.clone());
        let lhs = reader_t_chain::<i32, OptionF, _, _>(reader_t_chain::<i32, OptionF, _, _>(m(), move |a| f2(a)), move |b| g2(b));
        let rhs = reader_t_chain::<i32, OptionF, _, _>(m(), move |a| {
            let g3 = g.clone();
            reader_t_chain::<i32, OptionF, _, _>(f3(a), move |b| g3(b))
        });
        assert_eq!(lhs(e), rhs(e));
    }

    #[test]
    fn reader_local_laws(e in -100i32..100, c in -100i32..100) {
        let f = move |x: i32| x.wrapping_mul(2);
        let g = move |x: i32| x.wrapping_add(c);
        let ask = reader_t_ask::<i32, IdentityF>();
        // local f (ask) == fmap f (ask)
        let lf = reader_t_local::<i32, IdentityF, i32>(f, ask.clone());
        assert_eq!(lf(e), reader_t_fmap::<i32, IdentityF, _, _>(ask.clone(), f)(e));
        // local f (reader g) == reader (g . f)
        let rg = reader_t_reader::<i32, IdentityF, i32>(g);
        assert_eq!(reader_t_local::<i32, IdentityF, i32>(f, rg)(e), reader_t_reader::<i32, IdentityF, i32>(move |x| g(f(x)))(e));
        // local f (local g m) == local (g . f) m
        let m = reader_t_ask::<i32, IdentityF>();
        let lhs = reader_t_local::<i32, IdentityF, i32>(f, reader_t_local::<i32, IdentityF, i32>(g, m.clone()));
        let rhs = reader_t_local::<i32, IdentityF, i32>(move |x| g(f(x)), m);
        assert_eq!(lhs(e), rhs(e));
        // local f (pure a) == pure a
        assert_eq!(
            reader_t_local::<i32, IdentityF, i32>(f, reader_t_pure::<i32, IdentityF, _>(c))(e),
            reader_t_pure::<i32, IdentityF, _>(c)(e)
        );
    }
}

// ---------------------------------------------------------------------------
// StateT laws: state is THREADED. Every computation below changes the state,
// so a `chain` that fed a stale state through would be caught.
// ---------------------------------------------------------------------------

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// Monadic laws over state-changing, *failing* computations (inner `OptionF`).
    #[test]
    fn state_monad_laws_over_option(s0 in -100i32..100, s1 in -20i16..20, s2 in -20i16..20, s3 in -20i16..20) {
        // mk(s): add s to the state; fail (None) for 1/3 of seeds
        let mk = |s: i16| -> StateT<i32, OptionF, i32> {
            Rc::new(move |st: i32| if s.rem_euclid(3) == 0 { None } else { Some((st.wrapping_add(seed(s)), seed(s))) })
        };
        // cont(s)(v): multiply state by v's parity-chosen factor; fail for 1/5 of v
        let cont = |s: i16| -> Rc<dyn Fn(i32) -> StateT<i32, OptionF, i32>> {
            Rc::new(move |v: i32| {
                Rc::new(move |st: i32| {
                    if v.rem_euclid(5) == 0 {
                        None
                    } else {
                        let st2 = st.wrapping_mul(if v.rem_euclid(2) == 0 { 2 } else { 3 }).wrapping_add(seed(s));
                        Some((st2, fmap_f(s)(v)))
                    }
                }) as StateT<i32, OptionF, i32>
            })
        };
        let m = || mk(s1);
        let f = cont(s2);
        let g = cont(s3);

        // functor identity & composition
        assert_eq!(state_t_fmap::<i32, OptionF, _, _>(m(), |a| a)(s0), m()(s0));
        let (ff, gg) = (Rc::new(fmap_f(s1)), Rc::new(fmap_g(s2)));
        let (ff1, gg1) = (ff.clone(), gg.clone());
        assert_eq!(
            state_t_fmap::<i32, OptionF, _, _>(m(), move |a| gg1(ff1(a)))(s0),
            state_t_fmap::<i32, OptionF, _, _>(state_t_fmap::<i32, OptionF, _, _>(m(), move |a| ff(a)), move |a| gg(a))(s0)
        );
        // left identity: pure(e) is state-preserving, so the continuation sees s0
        let f1 = f.clone();
        assert_eq!(state_t_chain::<i32, OptionF, _, _>(state_t_pure::<i32, OptionF, _>(s0), move |a| f1(a))(s0), f(s0)(s0));
        // right identity
        #[allow(clippy::redundant_closure)]
        let right = state_t_chain::<i32, OptionF, _, _>(m(), |a| state_t_pure::<i32, OptionF, _>(a));
        assert_eq!(right(s0), m()(s0));
        // associativity — threading must agree on both parenthesizations
        let (f2, f3, g2) = (f.clone(), f.clone(), g.clone());
        let lhs = state_t_chain::<i32, OptionF, _, _>(state_t_chain::<i32, OptionF, _, _>(m(), move |a| f2(a)), move |b| g2(b));
        let rhs = state_t_chain::<i32, OptionF, _, _>(m(), move |a| {
            let g3 = g.clone();
            state_t_chain::<i32, OptionF, _, _>(f3(a), move |b| g3(b))
        });
        assert_eq!(lhs(s0), rhs(s0));
    }

    /// Monad laws over a *branching* inner monad (`VecF`): every branch must carry
    /// its own threaded state.
    #[test]
    fn state_monad_laws_over_vec(s0 in -50i32..50, s1 in -8i16..8, s2 in -8i16..8, s3 in -8i16..8) {
        let mk = |s: i16| -> StateT<i32, VecF, i32> {
            Rc::new(move |st: i32| match s.rem_euclid(3) {
                0 => vec![],
                1 => vec![(st + seed(s), seed(s))],
                _ => vec![(st + seed(s), seed(s)), (st - seed(s), -seed(s))],
            })
        };
        let cont = |s: i16| -> Rc<dyn Fn(i32) -> StateT<i32, VecF, i32>> {
            Rc::new(move |v: i32| {
                Rc::new(move |st: i32| match v.rem_euclid(4) {
                    0 => vec![],
                    1 => vec![(st * v, fmap_f(s)(v))],
                    _ => vec![(st * v, fmap_f(s)(v)), (st + v, -v)],
                }) as StateT<i32, VecF, i32>
            })
        };
        let m = || mk(s1);
        let f = cont(s2);
        let g = cont(s3);
        let (f2, f3, g2) = (f.clone(), f.clone(), g.clone());
        let lhs = state_t_chain::<i32, VecF, _, _>(state_t_chain::<i32, VecF, _, _>(m(), move |a| f2(a)), move |b| g2(b));
        let rhs = state_t_chain::<i32, VecF, _, _>(m(), move |a| {
            let g3 = g.clone();
            state_t_chain::<i32, VecF, _, _>(f3(a), move |b| g3(b))
        });
        assert_eq!(lhs(s0), rhs(s0));
    }

    /// `get`/`put`/`modify` equations (mtl's MonadState laws, per-transformer).
    #[test]
    fn state_get_put_modify_laws(s0 in -100i32..100, s1 in -100i32..100, s2 in -100i32..100) {
        // get >>= (\s -> put s) == pure ()   — and the state is unchanged
        let re_put = state_t_chain::<i32, IdentityF, _, _>(state_t_get::<i32, IdentityF>(), |s| state_t_put::<i32, IdentityF>(s));
        assert_eq!(re_put(s0), (s0, ()));
        // PUBLISHED: put s >> get == put s >> pure s  (both sides end in state s).
        // `pure s` alone keeps the *incoming* state — the earlier, wrong form of
        // this law — so the test pins the correct RHS and refutes the wrong one.
        // the incoming state is derived to differ from the replacement
        let incoming = if s0 == s1 { s1.wrapping_add(1) } else { s0 };
        let lhs = state_t_chain::<i32, IdentityF, (), i32>(state_t_put::<i32, IdentityF>(s1), |_| state_t_get::<i32, IdentityF>());
        let rhs = state_t_chain::<i32, IdentityF, (), i32>(state_t_put::<i32, IdentityF>(s1), move |_| state_t_pure::<i32, IdentityF, _>(s1));
        assert_eq!(lhs(incoming), (s1, s1));
        assert_eq!(rhs(incoming), (s1, s1));
        // the wrong RHS is observably different
        let wrong = state_t_pure::<i32, IdentityF, _>(s1);
        assert_eq!(wrong(incoming), (incoming, s1));
        assert_ne!(lhs(incoming), wrong(incoming));
        // put s >> put s' == put s'
        let put_put = state_t_chain::<i32, IdentityF, (), ()>(state_t_put::<i32, IdentityF>(s1), move |_| state_t_put::<i32, IdentityF>(s2));
        assert_eq!(put_put(s0), (s2, ()));
        // modify f == get >>= (\s -> put (f s))
        let f = move |x: i32| x.wrapping_mul(2).wrapping_add(s1);
        let via_modify = state_t_modify::<i32, IdentityF>(f);
        let via_get_put = state_t_chain::<i32, IdentityF, i32, ()>(state_t_get::<i32, IdentityF>(), move |s| state_t_put::<i32, IdentityF>(f(s)));
        assert_eq!(via_modify(s0), via_get_put(s0));
        // pure a leaves state alone; run agrees with direct application
        let p = state_t_pure::<i32, IdentityF, _>(s1);
        assert_eq!(state_t_run::<i32, IdentityF, i32>(&*p, s0), (s0, s1));
    }

    /// Inner short-circuit mid-chain: when the FIRST action returns `None`, the
    /// continuation is never called (call count stays 0) and `None` propagates.
    #[test]
    fn state_inner_failure_short_circuits(s0 in -100i32..100) {
        use std::cell::Cell;
        let calls = Rc::new(Cell::new(0u32));
        let c2 = calls.clone();
        let first: StateT<i32, OptionF, i32> = Rc::new(move |_| None);
        let prog = state_t_chain::<i32, OptionF, _, _>(first, move |_a| {
            c2.set(c2.get() + 1);
            state_t_pure::<i32, OptionF, _>(0)
        });
        assert_eq!(prog(s0), None);
        assert_eq!(calls.get(), 0);
    }
}

// ---------------------------------------------------------------------------
// Reachability: the effect classes a Spec claims to exercise are really produced
// ---------------------------------------------------------------------------

/// Over the full seed range, count what each `Spec::mk` produces. Returns
/// (inner_failure, outer_error, success). A stack whose outer layer always
/// fails before the inner one can would show `inner_failure == 0` — that is
/// exactly the masking F16 describes, and this test refuses it.
#[test]
fn except_reaches_every_class() {
    // ExceptT over OptionF: the outer error is `Some(Err(_))`; an inner `None`
    // stays `None` (ExceptT's `lift` only maps `Ok` over inner values).
    let sp = except_spec::<i32, OptionF>(option_spec(), 7);
    let (mut inner_fail, mut outer_err, mut ok) = (0usize, 0usize, 0usize);
    for s in -60i16..60 {
        match (sp.mk)(s) {
            None => inner_fail += 1,
            Some(Err(_)) => outer_err += 1,
            Some(Ok(_)) => ok += 1,
        }
    }
    assert!(
        inner_fail > 0,
        "inner None never reached under ExceptT (F16 regression)"
    );
    assert!(outer_err > 0, "outer throw never reached");
    assert!(ok > 0, "success never reached");

    // ExceptT over ResultF<i32>: Of<A> = Result<Result<A, i32>, i32>. The INNER
    // Result's error sits outside (Err(_)); ExceptT's throw is Ok(Err(7)).
    let sp = except_spec::<i32, ResultF<i32>>(result_spec(), 7);
    let (mut inner_fail, mut outer_err, mut ok) = (0usize, 0usize, 0usize);
    for s in -60i16..60 {
        match (sp.mk)(s) {
            Err(_) => inner_fail += 1,
            Ok(Err(_)) => outer_err += 1,
            Ok(Ok(_)) => ok += 1,
        }
    }
    assert!(
        inner_fail > 0,
        "inner Err never reached under ExceptT over Result (F16 regression)"
    );
    assert!(outer_err > 0, "outer throw never reached (Result)");
    assert!(ok > 0, "success never reached (Result)");

    // The two stacks must also see inner None and outer Err.
    let sp = except_spec::<i32, WriterTF<String, OptionF>>(writer_spec(option_spec()), 7);
    let (mut inner_fail, mut outer_err, mut ok) = (0usize, 0usize, 0usize);
    for s in -60i16..60 {
        // WriterT::lift tags each Except value with its log: Option<(Result, String)>
        match (sp.mk)(s) {
            None => inner_fail += 1,
            Some((Err(_), _)) => outer_err += 1,
            Some((Ok(_), _)) => ok += 1,
        }
    }
    assert!(
        inner_fail > 0 && outer_err > 0 && ok > 0,
        "ExceptT-over-WriterT: {inner_fail}/{outer_err}/{ok}"
    );
    let sp = writer_spec(except_spec::<i32, OptionF>(option_spec(), 7));
    let (mut inner_fail, mut outer_err, mut ok) = (0usize, 0usize, 0usize);
    for s in -60i16..60 {
        // here Except is the INNER monad, so its Result wraps Writer's (A, W)
        match (sp.mk)(s) {
            None => inner_fail += 1,
            Some(Err(_)) => outer_err += 1,
            Some(Ok(_)) => ok += 1,
        }
    }
    assert!(
        inner_fail > 0 && outer_err > 0 && ok > 0,
        "WriterT-over-ExceptT: {inner_fail}/{outer_err}/{ok}"
    );
}

// ---------------------------------------------------------------------------
// ReaderT / StateT through the generic runner: every inner monad, all five laws.
// They have no `ApplicativeSt`, so their `Spec` supplies the standalone `pure`.
// The observation environment / initial state is a *separate* generated value
// from the law's `x`, so left identity is checked off the diagonal too.
// ---------------------------------------------------------------------------

/// ReaderT over `M`: computations read the environment (they depend on it), and
/// the inner monad supplies its own effects through `inner`, lifted.
fn reader_spec<M>(inner: IntSpec<M>) -> IntSpec<ReaderTF<i32, M>>
where
    M: ChainSt + ApplicativeSt + 'static,
    M::Of<i32>: Clone + PartialEq + Debug,
{
    let inner = Rc::new(inner);
    let inner_c = inner.clone();
    let (endo_a, endo_b) = int_endos();
    IntSpec {
        name: "ReaderTF<i32>",
        pure: Rc::new(|a| reader_t_pure::<i32, M, _>(a)),
        endo_a,
        endo_b,
        mk: Rc::new(move |s| {
            let inner = inner.clone();
            // the value depends on BOTH the seed and the environment
            Rc::new(move |e: i32| {
                let base = (inner.mk)(s);
                let f = fmap_f(s);
                M::fmap_st(base, move |v| f(v).wrapping_add(e))
            })
        }),
        cont: Rc::new(move |s| {
            let inner = inner_c.clone();
            Rc::new(move |v: i32| {
                let inner = inner.clone();
                Rc::new(move |e: i32| {
                    let c = (inner.cont)(s)(v);
                    M::fmap_st(c, move |w| w.wrapping_sub(e))
                }) as ReaderT<i32, M, i32>
            })
        }),
    }
}

/// StateT over `M`: computations read AND write the state, and the inner monad
/// supplies its own effects through `inner`, lifted. The element is the *value*
/// `A`; observing at an initial state yields `M::Of<(state, A)>`, so every law
/// compares final states as well as values.
fn state_spec<M>(inner: IntSpec<M>) -> IntSpec<StateTF<i32, M>>
where
    M: ChainSt + ApplicativeSt + 'static,
    M::Of<(i32, i32)>: PartialEq + Debug,
    M::Of<i32>: Clone + PartialEq + Debug,
{
    let inner = Rc::new(inner);
    let inner_c = inner.clone();
    let (endo_a, endo_b) = int_endos();
    IntSpec {
        name: "StateTF<i32>",
        pure: Rc::new(|a| state_t_pure::<i32, M, _>(a)),
        endo_a,
        endo_b,
        mk: Rc::new(move |s| {
            let inner = inner.clone();
            Rc::new(move |st: i32| {
                let base = (inner.mk)(s);
                M::fmap_st(base, move |v| {
                    (st.wrapping_add(seed(s)), v.wrapping_sub(st))
                })
            })
        }),
        cont: Rc::new(move |s| {
            let inner = inner_c.clone();
            Rc::new(move |v: i32| {
                let inner = inner.clone();
                Rc::new(move |st: i32| {
                    let c = (inner.cont)(s)(v);
                    M::fmap_st(c, move |w| (st.wrapping_mul(seed(s).wrapping_add(2)), w))
                }) as StateT<i32, M, i32>
            })
        }),
    }
}

/// The two operations a transformer-level law check is built from.
///
/// The continuations are `Rc<dyn Fn …>` (the carrier of ReaderT/StateT); `Rc`
/// does not implement `Fn`, so each adapter below wraps one in a closure
/// before handing it to an `impl Fn` parameter — the wrapping is required,
/// not a stylistic choice.
///
/// A transformer exposes each operation twice — as a free function
/// (`reader_t_chain`) and as its `St` trait method (`ReaderTF::chain_st`), the
/// latter delegating to the former. Both are public, and the trait methods are
/// what generic code (stacks, the blanket bridge) calls, so the laws are run
/// through each path separately rather than through one on the assumption that
/// the other agrees.
struct Ops<T: HKT> {
    fmap: FmapOp<T>,
    chain: ChainOp<T>,
}

/// `fmap` at the element type `i32`, taking its map as a shared closure.
type FmapOp<T> = fn(<T as HKT>::Of<i32>, Rc<dyn Fn(i32) -> i32>) -> <T as HKT>::Of<i32>;
/// `chain` at the element type `i32`, taking its continuation as a shared
/// closure (the transformers' carrier).
type ChainOp<T> =
    fn(<T as HKT>::Of<i32>, Rc<dyn Fn(i32) -> <T as HKT>::Of<i32>>) -> <T as HKT>::Of<i32>;

/// The `St` trait methods of `T` itself.
fn trait_ops<T: ChainSt + 'static>() -> Ops<T> {
    Ops {
        fmap: |fa, f| T::fmap_st::<i32, i32>(fa, move |a| f(a)),
        chain: |fa, k| T::chain_st::<i32, i32>(fa, move |a| k(a)),
    }
}

/// The ReaderT free functions.
fn reader_free_ops<M: ChainSt + 'static>() -> Ops<ReaderTF<i32, M>> {
    Ops {
        fmap: |fa, f| reader_t_fmap::<i32, M, i32, i32>(fa, move |a| f(a)),
        chain: |fa, k| reader_t_chain::<i32, M, i32, i32>(fa, move |a| k(a)),
    }
}

/// The StateT free functions.
fn state_free_ops<M: ChainSt + 'static>() -> Ops<StateTF<i32, M>> {
    Ops {
        fmap: |fa, f| state_t_fmap::<i32, M, i32, i32>(fa, move |a| f(a)),
        chain: |fa, k| state_t_chain::<i32, M, i32, i32>(fa, move |a| k(a)),
    }
}

/// Run the five laws on a transformer spec **at the transformer level**, then
/// observe.
///
/// Every equation is built with `ops` — the transformer's own `fmap` and
/// `chain`, and the spec's standalone `pure` — and only the two *complete*
/// computations are passed to `observe`. Nothing is observed first and
/// chained afterwards on the inner monad. An earlier draft of the Reader
/// matrix did the latter, on the argument that Reader's `chain` is pointwise
/// in the environment (true) — but it then never called `reader_t_chain` or
/// `reader_t_fmap`, and all five properties stayed green with both replaced
/// by `panic!`. A law check has to invoke the implementation under test.
///
/// For StateT the point is not merely methodological: its `chain` threads the
/// first action's *output state* into the continuation, so observing at a
/// fixed initial state and then chaining on the inner monad is a different
/// operation (it fails right identity on the state component, by exactly
/// that argument).
///
/// `pure(x)`, `m` and the continuations are rebuilt from their seeds on each
/// side, so the two sides never share a value.
fn check_transformer_laws<T, O>(
    sp: &IntSpec<T>,
    ops: &Ops<T>,
    x: i32,
    s1: i16,
    s2: i16,
    s3: i16,
    observe: impl Fn(&T::Of<i32>) -> O,
) where
    T: ChainSt + 'static,
    O: PartialEq + Debug,
{
    let (fmap, chain) = (ops.fmap, ops.chain);
    let pure = sp.pure.clone();
    let m = || (sp.mk)(s1);
    let f: Rc<dyn Fn(i32) -> T::Of<i32>> = (sp.cont)(s2);
    let g: Rc<dyn Fn(i32) -> T::Of<i32>> = (sp.cont)(s3);

    // Functor identity: fmap(id, m) == m
    assert_eq!(
        observe(&fmap(m(), Rc::new(|a| a))),
        observe(&m()),
        "{}: functor identity",
        sp.name
    );

    // Functor composition: fmap(g . f, m) == fmap(g, fmap(f, m))
    let (ff, gg) = ((sp.endo_a)(s1), (sp.endo_b)(s2));
    let (ff1, gg1) = (ff.clone(), gg.clone());
    let composed: Rc<dyn Fn(i32) -> i32> = Rc::new(move |a| gg1(ff1(a)));
    assert_eq!(
        observe(&fmap(m(), composed)),
        observe(&fmap(fmap(m(), ff), gg)),
        "{}: functor composition",
        sp.name
    );

    // Left identity: chain(pure(x), f) == f(x)
    assert_eq!(
        observe(&chain(pure(x), f.clone())),
        observe(&f(x)),
        "{}: left identity",
        sp.name
    );

    // Right identity: chain(m, pure) == m
    assert_eq!(
        observe(&chain(m(), pure.clone())),
        observe(&m()),
        "{}: right identity",
        sp.name
    );

    // Associativity: chain(chain(m, f), g) == chain(m, |a| chain(f(a), g))
    let lhs = chain(chain(m(), f.clone()), g.clone());
    let (f3, g2) = (f.clone(), g.clone());
    let rhs = chain(m(), Rc::new(move |a| chain(f3.clone()(a), g2.clone())));
    assert_eq!(observe(&lhs), observe(&rhs), "{}: associativity", sp.name);
}

/// The five laws on a ReaderT spec, built with ReaderT's own operations (free
/// functions, then `St` trait methods) and run at environment `at`.
///
/// `at` is generated independently of the law's value `x`: the laws must hold
/// at every environment, and sharing the two would let a `pure`-like
/// computation that ignores its environment pass unnoticed.
fn check_reader_laws_at<M>(
    sp: &IntSpec<ReaderTF<i32, M>>,
    x: i32,
    at: i32,
    s1: i16,
    s2: i16,
    s3: i16,
) where
    M: ChainSt + 'static,
    M::Of<i32>: PartialEq + Debug,
{
    let observe = |c: &ReaderT<i32, M, i32>| c(at);
    check_transformer_laws(sp, &reader_free_ops::<M>(), x, s1, s2, s3, observe);
    check_transformer_laws(sp, &trait_ops::<ReaderTF<i32, M>>(), x, s1, s2, s3, observe);
}

/// The five laws on a StateT spec, built with StateT's own operations (free
/// functions, then `St` trait methods) and run at initial state `at`. The
/// observation is the complete inner result `M::Of<(state, value)>`, so every
/// assertion compares final states as well as values. `at` is generated
/// independently of the law's value `x`.
fn check_state_laws_at<M>(sp: &IntSpec<StateTF<i32, M>>, x: i32, at: i32, s1: i16, s2: i16, s3: i16)
where
    M: ChainSt + 'static,
    M::Of<(i32, i32)>: PartialEq + Debug,
{
    let observe = |c: &StateT<i32, M, i32>| c(at);
    check_transformer_laws(sp, &state_free_ops::<M>(), x, s1, s2, s3, observe);
    check_transformer_laws(sp, &trait_ops::<StateTF<i32, M>>(), x, s1, s2, s3, observe);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn reader_over_option(x in -100i32..100, at in -100i32..100, s1 in -20i16..20, s2 in -20i16..20, s3 in -20i16..20) {
        let sp = reader_spec(option_spec());
        check_reader_laws_at(&sp, x, at, s1, s2, s3);
    }
    #[test]
    fn reader_over_result(x in -100i32..100, at in -100i32..100, s1 in -20i16..20, s2 in -20i16..20, s3 in -20i16..20) {
        let sp = reader_spec(result_spec());
        check_reader_laws_at(&sp, x, at, s1, s2, s3);
    }
    #[test]
    fn reader_over_vec(x in -50i32..50, at in -50i32..50, s1 in -8i16..8, s2 in -8i16..8, s3 in -8i16..8) {
        let sp = reader_spec(vec_spec());
        check_reader_laws_at(&sp, x, at, s1, s2, s3);
    }
    #[test]
    fn reader_over_identity(x in -100i32..100, at in -100i32..100, s1 in -20i16..20, s2 in -20i16..20, s3 in -20i16..20) {
        let sp = reader_spec(identity_spec());
        check_reader_laws_at(&sp, x, at, s1, s2, s3);
    }
    /// three layers: Reader over Except over Option
    #[test]
    fn reader_over_except(x in -50i32..50, at in -50i32..50, s1 in -8i16..8, s2 in -8i16..8, s3 in -8i16..8) {
        let sp = reader_spec(except_spec::<i32, OptionF>(option_spec(), 7));
        check_reader_laws_at(&sp, x, at, s1, s2, s3);
    }

    #[test]
    fn state_over_option(x in -50i32..50, at in -50i32..50, s1 in -8i16..8, s2 in -8i16..8, s3 in -8i16..8) {
        let sp = state_spec(option_spec());
        check_state_laws_at(&sp, x, at, s1, s2, s3);
    }
    #[test]
    fn state_over_result(x in -50i32..50, at in -50i32..50, s1 in -8i16..8, s2 in -8i16..8, s3 in -8i16..8) {
        let sp = state_spec(result_spec());
        check_state_laws_at(&sp, x, at, s1, s2, s3);
    }
    /// all five laws over branching Vec (the earlier property checked only associativity)
    #[test]
    fn state_over_vec(x in -30i32..30, at in -30i32..30, s1 in -8i16..8, s2 in -8i16..8, s3 in -8i16..8) {
        let sp = state_spec(vec_spec());
        check_state_laws_at(&sp, x, at, s1, s2, s3);
    }
    /// three layers: State over Writer over Option
    #[test]
    fn state_over_writer(x in -30i32..30, at in -30i32..30, s1 in -8i16..8, s2 in -8i16..8, s3 in -8i16..8) {
        let sp = state_spec(writer_spec(option_spec()));
        check_state_laws_at(&sp, x, at, s1, s2, s3);
    }
}
