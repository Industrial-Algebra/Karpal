// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Comprehensive property-based law tests for `karpal-arrow` from a downstream
//! consumer's perspective (verifying orphan-rule-free `CokleisliF<EnvF<Local>>`
//! and compositional `ArrowApply` for `FnA` and `KleisliF`).

use std::rc::Rc;

use karpal_arrow::{
    Arrow, ArrowApply, ArrowChoice, ArrowLoop, ArrowPlus, ArrowZero, Category, CokleisliF, FnA,
    KleisliF, Semigroupoid,
};
use karpal_core::hkt::{EnvF, NonEmptyVec, NonEmptyVecF, OptionF, ResultF, VecF};
use proptest::prelude::*;

type KOpt = KleisliF<OptionF>;
type KVec = KleisliF<VecF>;
type KRes = KleisliF<ResultF<i32>>;
type CoNev = CokleisliF<NonEmptyVecF>;

#[derive(Clone, Debug, PartialEq, Eq)]
struct LocalEnv(u16);

fn assoc<A, B, C>(((a, b), c): ((A, B), C)) -> (A, (B, C)) {
    (a, (b, c))
}

fn assocsum<A, B, C>(r: Result<Result<A, B>, C>) -> Result<A, Result<B, C>> {
    match r {
        Ok(Ok(a)) => Ok(a),
        Ok(Err(b)) => Err(Ok(b)),
        Err(c) => Err(Err(c)),
    }
}

fn opt_fn(k: i16) -> Rc<dyn Fn(i32) -> Option<i32>> {
    let k = i32::from(k);
    Rc::new(move |x| {
        if (x.wrapping_add(k)) % 3 == 0 {
            None
        } else {
            Some(x.wrapping_add(k))
        }
    })
}

fn vec_fn(k: i16) -> Rc<dyn Fn(i32) -> Vec<i32>> {
    let k = i32::from(k);
    Rc::new(move |x| match (x.wrapping_add(k)).rem_euclid(3) {
        0 => vec![],
        1 => vec![x.wrapping_add(k)],
        _ => vec![x.wrapping_add(k), x.wrapping_sub(k)],
    })
}

fn res_fn(k: i16) -> Rc<dyn Fn(i32) -> Result<i32, i32>> {
    let k = i32::from(k);
    Rc::new(move |x| {
        if (x.wrapping_add(k)) % 3 == 0 {
            Err(x)
        } else {
            Ok(x.wrapping_add(k))
        }
    })
}

proptest! {
    // ── FnA: Arrow coherence laws (projection, naturality, associativity) ──

    #[test]
    fn fna_arrow_projection(a in -1000i32..1000, c in -1000i32..1000, k in -100i32..100) {
        let f = FnA::arr(move |x: i32| x.wrapping_add(k));
        let lhs = FnA::compose(FnA::arr(|(b, _): (i32, i32)| b), FnA::first(f.clone()));
        let rhs = FnA::compose(f, FnA::arr(|(a, _): (i32, i32)| a));
        prop_assert_eq!(lhs((a, c)), rhs((a, c)));
    }

    #[test]
    fn fna_arrow_naturality(a in -1000i32..1000, c in -1000i32..1000, k1 in -100i32..100, k2 in -100i32..100) {
        let f = FnA::arr(move |x: i32| x.wrapping_add(k1));
        let g = move |y: i32| y.wrapping_mul(k2);
        let lhs = FnA::compose(FnA::arr(move |(b, c): (i32, i32)| (b, g(c))), FnA::first(f.clone()));
        let rhs = FnA::compose(FnA::first(f), FnA::arr(move |(a, c): (i32, i32)| (a, g(c))));
        prop_assert_eq!(lhs((a, c)), rhs((a, c)));
    }

    #[test]
    fn fna_arrow_associativity(a in -1000i32..1000, b in -1000i32..1000, c in -1000i32..1000, k in -100i32..100) {
        let f = FnA::arr(move |x: i32| x.wrapping_add(k));
        let lhs = FnA::compose(FnA::arr(assoc), FnA::first(FnA::first(f.clone())));
        let rhs = FnA::compose(FnA::first(f), FnA::arr(assoc));
        prop_assert_eq!(lhs(((a, b), c)), rhs(((a, b), c)));
    }

    #[test]
    fn fna_second_matches_default_derivation(c in -1000i32..1000, a in -1000i32..1000, k in -100i32..100) {
        let f = FnA::arr(move |x: i32| x.wrapping_add(k));
        let swap_in = FnA::arr(|(c, a): (i32, i32)| (a, c));
        let swap_out = FnA::arr(|(b, c): (i32, i32)| (c, b));
        let derived = FnA::compose(swap_out, FnA::compose(FnA::first(f.clone()), swap_in));
        prop_assert_eq!(FnA::second(f)((c, a)), derived((c, a)));
    }

    // ── FnA: ArrowChoice coherence laws ───────────────────────────────────

    #[test]
    fn fna_choice_functoriality(r in prop_oneof![any::<i16>().prop_map(|x| Ok(i32::from(x))), any::<i16>().prop_map(|x| Err(i32::from(x)))], k1 in -50i32..50, k2 in -50i32..50) {
        let f = FnA::arr(move |x: i32| x.wrapping_add(k1));
        let g = FnA::arr(move |x: i32| x.wrapping_mul(k2));
        let lhs = FnA::left::<i32, i32, i32>(FnA::compose(f.clone(), g.clone()));
        let rhs = FnA::compose(FnA::left(f), FnA::left(g));
        prop_assert_eq!(lhs(r), rhs(r));
    }

    #[test]
    fn fna_choice_injection_naturality_assoc(a in -100i32..100, b in -100i32..100, c in -100i32..100, k1 in -50i32..50, k2 in -50i32..50) {
        let f = FnA::arr(move |x: i32| x.wrapping_add(k1));
        // Injection
        let inj_l = FnA::compose(FnA::arr(Ok::<i32, i32>), f.clone());
        let inj_r = FnA::compose(FnA::left(f.clone()), FnA::arr(Ok::<i32, i32>));
        prop_assert_eq!(inj_l(a), inj_r(a));
        // Naturality
        let nat_l = FnA::compose(FnA::arr(move |r: Result<i32, i32>| r.map_err(|e| e.wrapping_add(k2))), FnA::left(f.clone()));
        let nat_r = FnA::compose(FnA::left(f.clone()), FnA::arr(move |r: Result<i32, i32>| r.map_err(|e| e.wrapping_add(k2))));
        prop_assert_eq!(nat_l(Ok(a)), nat_r(Ok(a)));
        prop_assert_eq!(nat_l(Err(c)), nat_r(Err(c)));
        // Associativity
        let asc_l = FnA::compose(FnA::arr(assocsum::<i32, i32, i32>), FnA::left(FnA::left(f.clone())));
        let asc_r = FnA::compose(FnA::left(f), FnA::arr(assocsum::<i32, i32, i32>));
        for input in [Ok(Ok(a)), Ok(Err(b)), Err(c)] {
            prop_assert_eq!(asc_l(input), asc_r(input));
        }
    }

    // ── FnA: ArrowApply laws (compositional) ──────────────────────────────

    #[test]
    fn fna_apply_laws(a in -100i32..100, b in -100i32..100, k1 in -50i32..50, k2 in -50i32..50) {
        // Identity: compose(app, first(arr(|a| arr(move |b| (a, b))))) == id
        let lhs = FnA::compose(
            FnA::app::<i32, (i32, i32)>(),
            FnA::first(FnA::arr(|a: i32| FnA::arr(move |b: i32| (a, b)))),
        );
        prop_assert_eq!(lhs((a, b)), FnA::id::<(i32, i32)>()((a, b)));

        // Precomposition
        let f = FnA::arr(move |x: i32| x.wrapping_add(k1));
        let g = FnA::arr(move |x: i32| x.wrapping_mul(k2));
        let g_clone = g.clone();
        let pre_l = FnA::compose(
            FnA::app::<i32, i32>(),
            FnA::first(FnA::arr(move |f: Rc<dyn Fn(i32) -> i32>| FnA::compose(f, g_clone.clone()))),
        );
        let pre_r = FnA::compose(FnA::app::<i32, i32>(), FnA::second(g));
        prop_assert_eq!(pre_l((f.clone(), a)), pre_r((f.clone(), a)));

        // Postcomposition
        let h = FnA::arr(move |x: i32| x.wrapping_sub(k2));
        let h_clone = h.clone();
        let post_l = FnA::compose(
            FnA::app::<i32, i32>(),
            FnA::first(FnA::arr(move |f: Rc<dyn Fn(i32) -> i32>| FnA::compose(h_clone.clone(), f))),
        );
        let post_r = FnA::compose(h, FnA::app::<i32, i32>());
        prop_assert_eq!(post_l((f.clone(), a)), post_r((f, a)));
    }

    #[test]
    fn fna_loop_seeded_projection(a in -1000i32..1000, k in -100i32..100) {
        type FeedbackFn = Rc<dyn Fn((i32, i32)) -> (i32, i32)>;
        let f: FeedbackFn = Rc::new(move |(x, d)| (x.wrapping_add(d).wrapping_add(k), x));
        prop_assert_eq!(FnA::loop_seeded(f.clone())(a), f((a, 0)).0);
    }

    // ── KleisliF<OptionF>: effectful Category, Arrow, Choice, Apply, Plus ─

    #[test]
    fn kleisli_option_effectful_laws(x in -100i32..100, b in -100i32..100, c in -100i32..100, k1 in -20i16..20, k2 in -20i16..20, k3 in -20i16..20) {
        let f = opt_fn(k1);
        let g = opt_fn(k2);
        let h = opt_fn(k3);
        // Category identities & associativity with real None failures
        prop_assert_eq!(KOpt::compose(KOpt::id(), f.clone())(x), f(x));
        prop_assert_eq!(KOpt::compose(f.clone(), KOpt::id())(x), f(x));
        let lhs = KOpt::compose(KOpt::compose(f.clone(), g.clone()), h.clone());
        let rhs = KOpt::compose(f.clone(), KOpt::compose(g.clone(), h.clone()));
        prop_assert_eq!(lhs(x), rhs(x));

        // ArrowPlus associativity & Zero absorption
        let p_lhs = KOpt::plus(KOpt::plus(f.clone(), g.clone()), h.clone());
        let p_rhs = KOpt::plus(f.clone(), KOpt::plus(g.clone(), h.clone()));
        prop_assert_eq!(p_lhs(x), p_rhs(x));
        prop_assert_eq!(KOpt::compose(KOpt::zero_arrow::<i32, i32>(), f.clone())(x), None);
        prop_assert_eq!(KOpt::compose(f.clone(), KOpt::zero_arrow::<i32, i32>())(x), None);

        // Arrow: first functoriality, projection, naturality, associativity
        prop_assert_eq!(
            KOpt::first::<i32, i32, i32>(KOpt::compose(f.clone(), g.clone()))((x, c)),
            KOpt::compose(KOpt::first(f.clone()), KOpt::first(g.clone()))((x, c))
        );
        prop_assert_eq!(
            KOpt::compose(KOpt::arr(|(y, _): (i32, i32)| y), KOpt::first(f.clone()))((x, c)),
            KOpt::compose(f.clone(), KOpt::arr(|(a, _): (i32, i32)| a))((x, c))
        );
        let k2i = i32::from(k2);
        prop_assert_eq!(
            KOpt::compose(KOpt::arr(move |(y, z): (i32, i32)| (y, z.wrapping_add(k2i))), KOpt::first(f.clone()))((x, c)),
            KOpt::compose(KOpt::first(f.clone()), KOpt::arr(move |(a, z): (i32, i32)| (a, z.wrapping_add(k2i))))((x, c))
        );
        prop_assert_eq!(
            KOpt::compose(KOpt::arr(assoc), KOpt::first(KOpt::first(f.clone())))(((x, b), c)),
            KOpt::compose(KOpt::first(f.clone()), KOpt::arr(assoc))(((x, b), c))
        );
        // Overridden second matches default derivation
        let swap_in = KOpt::arr(|(c, a): (i32, i32)| (a, c));
        let swap_out = KOpt::arr(|(y, c): (i32, i32)| (c, y));
        prop_assert_eq!(
            KOpt::second(f.clone())((c, x)),
            KOpt::compose(swap_out, KOpt::compose(KOpt::first(f.clone()), swap_in))((c, x))
        );

        // ArrowChoice: functoriality, injection, naturality, associativity, overridden right
        prop_assert_eq!(
            KOpt::left::<i32, i32, i32>(KOpt::compose(f.clone(), g.clone()))(Ok(x)),
            KOpt::compose(KOpt::left(f.clone()), KOpt::left(g.clone()))(Ok(x))
        );
        prop_assert_eq!(
            KOpt::compose(KOpt::arr(Ok::<i32, i32>), f.clone())(x),
            KOpt::compose(KOpt::left(f.clone()), KOpt::arr(Ok::<i32, i32>))(x)
        );
        prop_assert_eq!(
            KOpt::compose(KOpt::arr(move |r: Result<i32, i32>| r.map_err(|e| e.wrapping_add(k2i))), KOpt::left(f.clone()))(Ok(x)),
            KOpt::compose(KOpt::left(f.clone()), KOpt::arr(move |r: Result<i32, i32>| r.map_err(|e| e.wrapping_add(k2i))))(Ok(x))
        );
        for input in [Ok(Ok(x)), Ok(Err(b)), Err(c)] {
            prop_assert_eq!(
                KOpt::compose(KOpt::arr(assocsum::<i32, i32, i32>), KOpt::left(KOpt::left(f.clone())))(input),
                KOpt::compose(KOpt::left(f.clone()), KOpt::arr(assocsum::<i32, i32, i32>))(input)
            );
        }
        let mirror = |r: Result<i32, i32>| match r { Ok(v) => Err(v), Err(v) => Ok(v) };
        prop_assert_eq!(
            KOpt::right(f.clone())(Err(x)),
            KOpt::compose(KOpt::arr(mirror), KOpt::compose(KOpt::left(f.clone()), KOpt::arr(mirror)))(Err(x))
        );

        // ArrowApply: identity, precomposition, postcomposition
        let app_id = KOpt::compose(
            KOpt::app::<i32, (i32, i32)>(),
            KOpt::first(KOpt::arr(|a: i32| KOpt::arr(move |y: i32| (a, y)))),
        );
        prop_assert_eq!(app_id((x, b)), KOpt::id::<(i32, i32)>()((x, b)));
        let g_cl = g.clone();
        prop_assert_eq!(
            KOpt::compose(KOpt::app::<i32, i32>(), KOpt::first(KOpt::arr(move |ff| KOpt::compose(ff, g_cl.clone()))))((f.clone(), x)),
            KOpt::compose(KOpt::app::<i32, i32>(), KOpt::second(g))((f.clone(), x))
        );
        let h_cl = h.clone();
        prop_assert_eq!(
            KOpt::compose(KOpt::app::<i32, i32>(), KOpt::first(KOpt::arr(move |ff| KOpt::compose(h_cl.clone(), ff))))((f.clone(), x)),
            KOpt::compose(h, KOpt::app::<i32, i32>())((f, x))
        );
    }

    // ── KleisliF<VecF>: branching & empty Category, Arrow, Choice, Apply, Plus ─

    #[test]
    fn kleisli_vec_branching_laws(x in -30i32..30, c in -30i32..30, k1 in -10i16..10, k2 in -10i16..10, k3 in -10i16..10) {
        let f = vec_fn(k1);
        let g = vec_fn(k2);
        let h = vec_fn(k3);
        prop_assert_eq!(KVec::compose(KVec::id(), f.clone())(x), f(x));
        prop_assert_eq!(KVec::compose(f.clone(), KVec::id())(x), f(x));
        let lhs = KVec::compose(KVec::compose(f.clone(), g.clone()), h.clone());
        let rhs = KVec::compose(f.clone(), KVec::compose(g.clone(), h.clone()));
        prop_assert_eq!(lhs(x), rhs(x));

        // Arrow projection & overridden second
        prop_assert_eq!(
            KVec::compose(KVec::arr(|(y, _): (i32, i32)| y), KVec::first(f.clone()))((x, c)),
            KVec::compose(f.clone(), KVec::arr(|(a, _): (i32, i32)| a))((x, c))
        );
        let swap_in = KVec::arr(|(c, a): (i32, i32)| (a, c));
        let swap_out = KVec::arr(|(y, c): (i32, i32)| (c, y));
        prop_assert_eq!(
            KVec::second(f.clone())((c, x)),
            KVec::compose(swap_out, KVec::compose(KVec::first(f.clone()), swap_in))((c, x))
        );

        // ArrowChoice & ArrowApply
        prop_assert_eq!(
            KVec::compose(KVec::arr(Ok::<i32, i32>), f.clone())(x),
            KVec::compose(KVec::left(f.clone()), KVec::arr(Ok::<i32, i32>))(x)
        );
        prop_assert_eq!(
            KVec::compose(KVec::app::<i32, i32>(), KVec::id())((f.clone(), x)),
            f(x)
        );

        // ArrowPlus associativity & identities (concatenation)
        let p_lhs = KVec::plus(KVec::plus(f.clone(), g.clone()), h.clone());
        let p_rhs = KVec::plus(f.clone(), KVec::plus(g, h));
        prop_assert_eq!(p_lhs(x), p_rhs(x));
        prop_assert_eq!(KVec::plus(KVec::zero_arrow(), f.clone())(x), f(x));
        prop_assert_eq!(KVec::plus(f.clone(), KVec::zero_arrow())(x), f(x));
    }

    // ── KleisliF<ResultF<i32>>: error-carrying Category, Arrow, Choice, Apply ─

    #[test]
    fn kleisli_result_laws(x in -50i32..50, c in -50i32..50, k1 in -15i16..15, k2 in -15i16..15, k3 in -15i16..15) {
        let f = res_fn(k1);
        let g = res_fn(k2);
        let h = res_fn(k3);
        prop_assert_eq!(KRes::compose(KRes::id(), f.clone())(x), f(x));
        prop_assert_eq!(KRes::compose(f.clone(), KRes::id())(x), f(x));
        prop_assert_eq!(
            KRes::compose(KRes::compose(f.clone(), g.clone()), h.clone())(x),
            KRes::compose(f.clone(), KRes::compose(g.clone(), h.clone()))(x)
        );
        prop_assert_eq!(
            KRes::compose(KRes::arr(|(y, _): (i32, i32)| y), KRes::first(f.clone()))((x, c)),
            KRes::compose(f.clone(), KRes::arr(|(a, _): (i32, i32)| a))((x, c))
        );
        prop_assert_eq!(
            KRes::compose(KRes::arr(Ok::<i32, i32>), f.clone())(x),
            KRes::compose(KRes::left(f.clone()), KRes::arr(Ok::<i32, i32>))(x)
        );
        prop_assert_eq!(
            KRes::compose(KRes::app::<i32, i32>(), KRes::id())((f.clone(), x)),
            f(x)
        );
    }

    // ── CokleisliF<NonEmptyVecF>: context-sensitive associativity & id ────

    #[test]
    fn cokleisli_nev_context_sensitive_laws(head in -50i32..50, tail in prop::collection::vec(-50i32..50, 0..4)) {
        let nev = NonEmptyVec::new(head, tail);
        let f: Rc<dyn Fn(NonEmptyVec<i32>) -> i32> =
            Rc::new(|w| w.head.wrapping_add(w.tail.iter().copied().fold(0i32, i32::wrapping_add)));
        let g: Rc<dyn Fn(NonEmptyVec<i32>) -> i32> =
            Rc::new(|w| w.head.wrapping_mul(2).wrapping_add(w.tail.len() as i32));
        let h: Rc<dyn Fn(NonEmptyVec<i32>) -> i32> =
            Rc::new(|w| w.head.wrapping_sub(w.tail.first().copied().unwrap_or(0)));

        let lhs = CoNev::compose(CoNev::compose(f.clone(), g.clone()), h.clone());
        let rhs = CoNev::compose(f.clone(), CoNev::compose(g, h));
        prop_assert_eq!(lhs(nev.clone()), rhs(nev.clone()));
        prop_assert_eq!(CoNev::compose(CoNev::id(), f.clone())(nev.clone()), f(nev.clone()));
        prop_assert_eq!(CoNev::compose(f.clone(), CoNev::id())(nev.clone()), f(nev));
    }

    // ── CokleisliF<EnvF<E>>: generic + downstream local environment ───────

    #[test]
    fn cokleisli_env_downstream_local_laws(env in any::<u16>(), a in -100i32..100) {
        type CoLocal = CokleisliF<EnvF<LocalEnv>>;
        let f: Rc<dyn Fn((LocalEnv, i32)) -> i32> = Rc::new(|(e, x)| x.wrapping_add(i32::from(e.0)));
        let g: Rc<dyn Fn((LocalEnv, i32)) -> i32> = Rc::new(|(e, x)| x.wrapping_mul(2).wrapping_sub(i32::from(e.0)));
        let h: Rc<dyn Fn((LocalEnv, i32)) -> i32> = Rc::new(|(e, x)| x.wrapping_add(i32::from(e.0) * 3));
        let input = (LocalEnv(env), a);
        let lhs = CoLocal::compose(CoLocal::compose(f.clone(), g.clone()), h.clone());
        let rhs = CoLocal::compose(f.clone(), CoLocal::compose(g, h));
        prop_assert_eq!(lhs(input.clone()), rhs(input.clone()));
        prop_assert_eq!(CoLocal::compose(CoLocal::id(), f.clone())(input.clone()), f(input.clone()));
        prop_assert_eq!(CoLocal::compose(f.clone(), CoLocal::id())(input.clone()), f(input));
    }
}
