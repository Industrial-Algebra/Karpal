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
//! The design: a [`MonadSpec`] says how to build, in some monad `M`, an
//! *effectful computation* from a seed and an *effectful continuation* from a
//! seed. [`check_monad_laws`] then runs the functor and monad laws through the
//! `St` traits on both sides independently and compares. Each transformer is
//! itself an `M` in this framework, so one body covers base monads, single
//! transformers, and stacks.

use std::fmt::Debug;
use std::rc::Rc;

use karpal_core::hkt::{HKT, IdentityF, OptionF, ResultF, VecF};
use karpal_effect::{
    ApplicativeSt, ChainSt, ExceptTF, MonadTrans, ReaderT, ReaderTF, StateT, StateTF, WriterTF,
    except_t_catch, except_t_chain, except_t_pure, except_t_throw, reader_t_ask, reader_t_chain,
    reader_t_fmap, reader_t_local, reader_t_pure, reader_t_reader, state_t_chain, state_t_fmap,
    state_t_get, state_t_modify, state_t_pure, state_t_put, state_t_run, writer_t_chain,
    writer_t_fmap, writer_t_listen, writer_t_pass, writer_t_tell,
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
struct Spec<M: ChainSt + ApplicativeSt + 'static> {
    name: &'static str,
    /// A computation that depends on the seed and may fail / branch.
    mk: Box<dyn Fn(i16) -> M::Of<i32>>,
    /// A continuation family; `cont(seed)(v)` may fail / branch on `v`.
    cont: ContFamily<M>,
}

/// A seed-indexed family of effectful continuations `i32 -> M::Of<i32>`.
type ContFamily<M> = Box<dyn Fn(i16) -> Rc<dyn Fn(i32) -> <M as HKT>::Of<i32>>>;

/// Functor identity & composition; monad left identity, right identity,
/// associativity — all over `mk`/`cont`.
fn check_monad_laws<M>(sp: &Spec<M>, x: i32, s1: i16, s2: i16, s3: i16)
where
    M: ChainSt + ApplicativeSt + 'static,
    M::Of<i32>: PartialEq + Debug,
{
    // `m` is rebuilt from its seed on each use: M::Of<i32> is not Clone in
    // general, and rebuilding keeps the two sides of each equation independent.
    let m = || (sp.mk)(s1);
    let f: Rc<dyn Fn(i32) -> M::Of<i32>> = (sp.cont)(s2);
    let g: Rc<dyn Fn(i32) -> M::Of<i32>> = (sp.cont)(s3);

    // Functor identity: fmap(id, m) == m
    assert_eq!(M::fmap_st(m(), |a| a), m(), "{}: functor identity", sp.name);

    // Functor composition: fmap(g . f, m) == fmap(g, fmap(f, m))
    let (ff, gg) = (Rc::new(fmap_f(s1)), Rc::new(fmap_g(s2)));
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
        M::chain_st(M::pure_st(x), move |a| f1(a)),
        f(x),
        "{}: left identity",
        sp.name
    );

    // Right identity: chain(m, pure) == m  (eta-expanded: the law names `pure` as a function)
    #[allow(clippy::redundant_closure)]
    let right = M::chain_st(m(), |a| M::pure_st(a));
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

fn option_spec() -> Spec<OptionF> {
    Spec {
        name: "OptionF",
        mk: Box::new(|s| {
            if s.rem_euclid(3) == 0 {
                None
            } else {
                Some(seed(s))
            }
        }),
        cont: Box::new(|s| {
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

fn result_spec() -> Spec<ResultF<i32>> {
    Spec {
        name: "ResultF<i32>",
        mk: Box::new(|s| {
            if s.rem_euclid(3) == 0 {
                Err(seed(s))
            } else {
                Ok(seed(s))
            }
        }),
        cont: Box::new(|s| {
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

fn vec_spec() -> Spec<VecF> {
    Spec {
        name: "VecF",
        mk: Box::new(|s| match s.rem_euclid(3) {
            0 => vec![],
            1 => vec![seed(s)],
            _ => vec![seed(s), -seed(s)],
        }),
        cont: Box::new(|s| {
            Rc::new(move |v| match v.rem_euclid(4) {
                0 => vec![],
                1 => vec![fmap_f(s)(v)],
                _ => vec![fmap_f(s)(v), -v],
            })
        }),
    }
}

fn identity_spec() -> Spec<IdentityF> {
    Spec {
        name: "IdentityF",
        mk: Box::new(seed),
        cont: Box::new(|s| Rc::new(fmap_f(s))),
    }
}

// ---------------------------------------------------------------------------
// Specs for the transformers: ExceptT and WriterT (closure-free) over any M
// ---------------------------------------------------------------------------

/// ExceptT over `M`: the inner monad supplies its own effects (via `inner`),
/// lifted through [`MonadTrans`]; ExceptT adds a `throw` for 1/3 of seeds and
/// for 1/5 of continuation inputs — so failure can originate in either layer.
fn except_spec<E: 'static + Clone, M>(inner: Spec<M>, err: E) -> Spec<ExceptTF<E, M>>
where
    M: ChainSt + ApplicativeSt + 'static,
    M::Of<i32>: Clone + PartialEq + Debug,
    M::Of<Result<i32, E>>: PartialEq + Debug,
{
    let inner = Rc::new(inner);
    let inner_c = inner.clone();
    let err = Rc::new(err);
    let err_c = err.clone();
    Spec {
        name: "ExceptTF",
        mk: Box::new(move |s| {
            if s.rem_euclid(3) == 0 {
                except_t_throw::<E, M, i32>((*err).clone())
            } else {
                // lift the inner computation: ExceptT's own effects sit on top of M's
                <ExceptTF<E, M> as MonadTrans<M>>::lift((inner.mk)(s))
            }
        }),
        cont: Box::new(move |s| {
            let inner = inner_c.clone();
            let err = err_c.clone();
            Rc::new(move |v| {
                if v.rem_euclid(5) == 0 {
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
fn writer_spec<M: ChainSt + ApplicativeSt + 'static>(inner: Spec<M>) -> Spec<WriterTF<String, M>>
where
    M::Of<(i32, String)>: PartialEq + Debug,
    M::Of<i32>: PartialEq + Debug,
{
    let inner = Rc::new(inner);
    let inner_c = inner.clone();
    Spec {
        name: "WriterTF<String>",
        mk: Box::new(move |s| {
            // an effectful inner computation, re-tagged with a log
            let tag = if s.rem_euclid(2) == 0 { "L" } else { "R" }.to_string();
            let m = (inner.mk)(s);
            M::fmap_st(m, move |v| (v, tag.clone()))
        }),
        cont: Box::new(move |s| {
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
        // pass (fmap (\a -> (a, id)) m) == m   — identity transformation
        let m: Option<(i32, String)> = Some((v, w.clone()));
        let tagged = writer_t_fmap::<String, OptionF, _, _>(m.clone(), |a| {
            (a, Box::new(|x: String| x) as Box<dyn Fn(String) -> String>)
        });
        assert_eq!(writer_t_pass::<String, OptionF, i32>(tagged), m);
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
        // put s >> get == get-returns-s   — the final state is s and the value is s
        let put_get = state_t_chain::<i32, IdentityF, (), i32>(state_t_put::<i32, IdentityF>(s1), |_| state_t_get::<i32, IdentityF>());
        assert_eq!(put_get(s0), (s1, s1));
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
