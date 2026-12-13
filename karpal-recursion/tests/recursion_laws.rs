// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Law and regression tests for `karpal-recursion` on non-unary functors
//! (labelled branching trees and labelled lists), plus type-level witnesses
//! for `FixF` and `CVAlgebra`/`CVCoalgebra`.

#![cfg(any(feature = "std", feature = "alloc"))]

extern crate alloc;

use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

use karpal_core::functor::Functor;
use karpal_core::hkt::HKT;
use karpal_free::cofree::Cofree;
use karpal_free::free::Free;
use karpal_recursion::algebra::{CVAlgebra, CVCoalgebra};
use karpal_recursion::{Either, Fix, FixF, ana, apo, cata, chrono, futu, histo, hylo, para, zygo};
use proptest::prelude::*;

// ---------------------------------------------------------------------------
// F5 witness: FixF<F> is a constant Functor even when F is NOT a Functor
// ---------------------------------------------------------------------------

struct NotFunctor;

impl HKT for NotFunctor {
    type Of<T> = i32;
}

#[test]
fn fixf_is_constant_functor_without_base_functor_bound() {
    let x: Fix<NotFunctor> = Fix::new(42);
    let mapped = FixF::<NotFunctor>::fmap::<u8, u16>(x.clone(), |b| u16::from(b) + 1);
    assert_eq!(*mapped.unfix_ref(), 42);
    // Functor identity and composition laws on FixF<NotFunctor>
    let id_mapped = FixF::<NotFunctor>::fmap::<u8, u8>(x.clone(), |b| b);
    assert_eq!(*id_mapped.unfix_ref(), *x.unfix_ref());
    let f = |n: u8| u16::from(n) * 2;
    let g = |n: u16| u32::from(n) + 7;
    let lhs = FixF::<NotFunctor>::fmap::<u8, u32>(x.clone(), |n| g(f(n)));
    let rhs = FixF::<NotFunctor>::fmap::<u16, u32>(FixF::<NotFunctor>::fmap::<u8, u16>(x, f), g);
    assert_eq!(*lhs.unfix_ref(), *rhs.unfix_ref());
}

// ---------------------------------------------------------------------------
// Labelled branching tree functor: TreeF<T> = (i32, Vec<T>)
// ---------------------------------------------------------------------------

struct TreeF;

impl HKT for TreeF {
    type Of<T> = (i32, Vec<T>);
}

impl Functor for TreeF {
    fn fmap<A, B>(fa: (i32, Vec<A>), f: impl Fn(A) -> B) -> (i32, Vec<B>) {
        (fa.0, fa.1.into_iter().map(f).collect())
    }
}

/// Plain owned tree mirror for structural + payload equality assertions.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Tree {
    label: i32,
    children: Vec<Tree>,
}

fn tree_to_fix(t: &Tree) -> Fix<TreeF> {
    Fix::new((t.label, t.children.iter().map(tree_to_fix).collect()))
}

fn fix_to_tree(f: Fix<TreeF>) -> Tree {
    cata::<TreeF, Tree>(|(label, children)| Tree { label, children }, f)
}

fn arb_tree(max_depth: u32) -> BoxedStrategy<Tree> {
    let leaf = (-50i32..50).prop_map(|label| Tree {
        label,
        children: vec![],
    });
    if max_depth == 0 {
        leaf.boxed()
    } else {
        leaf.prop_recursive(max_depth, 12, 3, |inner| {
            (-50i32..50, prop::collection::vec(inner, 0..=3))
                .prop_map(|(label, children)| Tree { label, children })
        })
        .boxed()
    }
}

// ---------------------------------------------------------------------------
// F6 witness: CVAlgebra and CVCoalgebra aliases match histo / futu / chrono
// ---------------------------------------------------------------------------

#[test]
fn cv_algebra_and_cv_coalgebra_aliases_work_with_schemes() {
    let alg: CVAlgebra<TreeF, i32> =
        Box::new(|(label, children): &(i32, Vec<Cofree<TreeF, i32>>)| {
            let child_sum: i32 = children.iter().map(|c| c.head).sum();
            let grandchild_sum: i32 = children
                .iter()
                .flat_map(|c| c.tail.1.iter())
                .map(|gc| gc.head)
                .sum();
            label + child_sum + grandchild_sum
        });
    let coalg: CVCoalgebra<TreeF, u8> = Box::new(|n: u8| {
        if n == 0 {
            (0, vec![])
        } else if n == 1 {
            (1, vec![Free::Pure(0)])
        } else {
            // Multi-step Roll injecting two layers at once
            let rolled = Free::Roll(Box::new((i32::from(n) * 10, vec![Free::Pure(n - 2)])));
            (i32::from(n), vec![rolled, Free::Pure(n - 1)])
        }
    });

    let via_chrono = chrono::<TreeF, u8, i32>(&alg, &coalg, 4);
    let unfolded = futu::<TreeF, u8>(&coalg, 4);
    let via_histo_futu = histo::<TreeF, i32>(&alg, unfolded);
    assert_eq!(via_chrono, via_histo_futu);
}

// ---------------------------------------------------------------------------
// F7: Branching-tree proptest law suite
// ---------------------------------------------------------------------------

proptest! {
    #[test]
    fn lambek_cata_constructor_is_identity(t in arb_tree(3)) {
        let fx = tree_to_fix(&t);
        let roundtrip = cata::<TreeF, Fix<TreeF>>(Fix::new, fx);
        prop_assert_eq!(fix_to_tree(roundtrip), t);
    }

    #[test]
    fn lambek_ana_destructor_is_identity(t in arb_tree(3)) {
        let fx = tree_to_fix(&t);
        let roundtrip = ana::<TreeF, Fix<TreeF>>(Fix::unfix, fx);
        prop_assert_eq!(fix_to_tree(roundtrip), t);
    }

    #[test]
    fn cata_fusion_on_trees(t in arb_tree(3)) {
        // h(x) = x.wrapping_mul(2) is a homomorphism from
        // alg1(label, cs) = label + sum(cs) to
        // alg2(label, cs) = (label * 2) + sum(cs).
        let h = |x: i64| x.wrapping_mul(2);
        let alg1 = |(label, cs): (i32, Vec<i64>)| {
            cs.into_iter().fold(i64::from(label), i64::wrapping_add)
        };
        let alg2 = |(label, cs): (i32, Vec<i64>)| {
            cs.into_iter()
                .fold(i64::from(label).wrapping_mul(2), i64::wrapping_add)
        };
        let fx = tree_to_fix(&t);
        prop_assert_eq!(h(cata::<TreeF, i64>(alg1, fx.clone())), cata::<TreeF, i64>(alg2, fx));
    }

    #[test]
    fn ana_fusion_on_trees(seed in 0u8..5) {
        // coalg1 unfolds n -> (n, [n-1, n-2]) for n >= 2;
        // h(n) = n + 10; coalg2(m) = (m - 10, [m-1, m-2]) for m >= 12.
        let coalg1 = |n: u8| -> (i32, Vec<u8>) {
            match n {
                0 => (0, vec![]),
                1 => (1, vec![0]),
                k => (i32::from(k), vec![k - 1, k - 2]),
            }
        };
        let h = |n: u8| n + 10;
        let coalg2 = |m: u8| -> (i32, Vec<u8>) {
            let n = m - 10;
            match n {
                0 => (0, vec![]),
                1 => (1, vec![h(0)]),
                k => (i32::from(k), vec![h(k - 1), h(k - 2)]),
            }
        };
        let lhs = fix_to_tree(ana::<TreeF, u8>(coalg2, h(seed)));
        let rhs = fix_to_tree(ana::<TreeF, u8>(coalg1, seed));
        prop_assert_eq!(lhs, rhs);
    }

    #[test]
    fn hylo_deforestation_on_trees(seed in 0u8..6) {
        let coalg = |n: u8| -> (i32, Vec<u8>) {
            match n {
                0 => (0, vec![]),
                1 => (1, vec![0]),
                k => (i32::from(k), vec![k - 1, k - 2]),
            }
        };
        let alg = |(label, cs): (i32, Vec<i64>)| {
            cs.into_iter().fold(i64::from(label), i64::wrapping_add)
        };
        let via_hylo = hylo::<TreeF, u8, i64>(alg, coalg, seed);
        let via_cata_ana = cata::<TreeF, i64>(alg, ana::<TreeF, u8>(coalg, seed));
        prop_assert_eq!(via_hylo, via_cata_ana);
    }

    #[test]
    fn para_degenerates_to_cata_on_trees(t in arb_tree(3)) {
        let fx = tree_to_fix(&t);
        let via_para = para::<TreeF, i64>(
            |(label, pairs)| {
                pairs
                    .into_iter()
                    .fold(i64::from(label), |acc, (_orig, v)| acc.wrapping_add(v))
            },
            fx.clone(),
        );
        let via_cata = cata::<TreeF, i64>(
            |(label, vals)| vals.into_iter().fold(i64::from(label), i64::wrapping_add),
            fx,
        );
        prop_assert_eq!(via_para, via_cata);
    }

    #[test]
    fn apo_right_is_ana_and_left_short_circuits_on_trees(seed in 0u8..5, stop_label in -20i32..20) {
        let coalg = |n: u8| -> (i32, Vec<u8>) {
            match n {
                0 => (0, vec![]),
                1 => (1, vec![0]),
                k => (i32::from(k), vec![k - 1, k - 2]),
            }
        };
        let via_apo = fix_to_tree(apo::<TreeF, u8>(
            |s| TreeF::fmap(coalg(s), Either::Right),
            seed,
        ));
        let via_ana = fix_to_tree(ana::<TreeF, u8>(coalg, seed));
        prop_assert_eq!(via_apo, via_ana);

        // Early stop via Either::Left embeds a pre-built leaf directly
        let stopped = Fix::new((stop_label, vec![]));
        let with_stop = fix_to_tree(apo::<TreeF, u8>(
            |s| {
                if s <= 1 {
                    (i32::from(s), vec![Either::Left(stopped.clone())])
                } else {
                    (i32::from(s), vec![Either::Right(s - 1), Either::Left(stopped.clone())])
                }
            },
            seed,
        ));
        prop_assert_eq!(with_stop.label, i32::from(seed));
        prop_assert!(!with_stop.children.is_empty());
        prop_assert_eq!(with_stop.children.last().unwrap().label, stop_label);
    }

    #[test]
    fn zygo_degenerates_to_cata_on_trees(t in arb_tree(3)) {
        let fx = tree_to_fix(&t);
        let via_zygo = zygo::<TreeF, i64, usize>(
            |(_label, counts)| 1 + counts.into_iter().sum::<usize>(),
            |(label, pairs)| {
                pairs
                    .into_iter()
                    .fold(i64::from(label), |acc, (_count, sum)| acc.wrapping_add(sum))
            },
            fx.clone(),
        );
        let via_cata = cata::<TreeF, i64>(
            |(label, vals)| vals.into_iter().fold(i64::from(label), i64::wrapping_add),
            fx,
        );
        prop_assert_eq!(via_zygo, via_cata);
    }

    #[test]
    fn chrono_equals_histo_after_futu_with_nested_roll(seed in 0u8..5) {
        let coalg = |n: u8| -> (i32, Vec<Free<TreeF, u8>>) {
            match n {
                0 => (0, vec![]),
                1 => (1, vec![Free::Pure(0)]),
                k => {
                    let nested = Free::Roll(Box::new((
                        i32::from(k) * 3,
                        vec![Free::Roll(Box::new((
                            i32::from(k) * 5,
                            vec![Free::Pure(k - 2)],
                        )))],
                    )));
                    (i32::from(k), vec![nested, Free::Pure(k - 1)])
                }
            }
        };
        // Grandchild-sensitive Cofree algebra
        let alg = |(label, children): &(i32, Vec<Cofree<TreeF, i64>>)| -> i64 {
            let c_sum: i64 = children.iter().map(|c| c.head).sum();
            let gc_sum: i64 = children
                .iter()
                .flat_map(|c| c.tail.1.iter())
                .map(|gc| gc.head)
                .sum();
            i64::from(*label).wrapping_add(c_sum).wrapping_add(gc_sum)
        };
        let via_chrono = chrono::<TreeF, u8, i64>(alg, coalg, seed);
        let via_histo_futu = histo::<TreeF, i64>(alg, futu::<TreeF, u8>(coalg, seed));
        prop_assert_eq!(via_chrono, via_histo_futu);
    }
}
