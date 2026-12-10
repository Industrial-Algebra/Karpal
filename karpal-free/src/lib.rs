// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg_attr(not(feature = "std"), no_std)]

//! # karpal-free
//!
//! The free constructions of [Karpal]: `Coyoneda`/`Yoneda` map fusion, the
//! Kan extensions `Lan`/`Ran`/`Density`/`Codensity`, the free monads `Free`
//! and `Freer`, the free applicative and alternative (`FreeAp`, `FreeAlt`),
//! `Cofree`, and Day convolution. A computation is built as data and
//! interpreted later.
//!
//! # Features
//!
//! - `std` (default): enables `alloc` and standard library support.
//! - `alloc`: enables the allocating constructions (the crate stores
//!   `Box<dyn Fn>`, `Box<dyn Trait>`, and `Rc`).
//!
//! Every module requires `std` or `alloc`; **with neither feature the crate
//! exports nothing** — all twelve modules and every re-export are gated on
//! `any(feature = "std", feature = "alloc")`.
//!
//! # What's here and what isn't
//!
//! - **[`Codensity`] is the pure-and-bind fragment, not `Ran F F`.** No
//!   constructor introduces an `F` effect, so every lowering is
//!   `F::pure(a)`; `Codensity<OptionF, A>` cannot represent `None`.
//! - **[`Cofree`] keeps an eager tail, and finiteness is a property of how
//!   `F` uses it.** `tail` is a `Box<F::Of<Cofree<F, A>>>`, so `unfold` needs a
//!   terminating seed, and every child position `F::Of` *contains* is built at
//!   once. `Option`/`Vec` contain them, so those values are finite;
//!   `PhantomData<T>` discards its argument (no children) and a thunk
//!   (`type Of<T> = fn() -> T`) defers it (an infinite branch can be built,
//!   observed one productive step at a time); `Cofree<IdentityF, _>` is
//!   uninhabited outright.
//!
//! Both are design boundaries, not documentation gaps: each type's own doc
//! says what the stronger thing would require and why it is not there.
//!
//! # Examples
//!
//! ```
//! # #[cfg(any(feature = "std", feature = "alloc"))]
//! # fn main() {
//! use karpal_free::{Coyoneda, Yoneda};
//! use karpal_core::hkt::OptionF;
//!
//! // Coyoneda: `fmap` with no `Functor` bound on `F`.
//! let co = Coyoneda::<OptionF, _, _>::lift(Some(1))
//!     .fmap(|x| x + 1)
//!     .fmap(|x| x * 10);
//! assert_eq!(co.lower(), Some(20));
//!
//! // Yoneda: the same fusion, with `F: Functor` required by `lift`.
//! let yo = Yoneda::<OptionF, i32, i32>::lift(Some(1))
//!     .fmap(|x| x + 1)
//!     .fmap(|x| x * 10);
//! assert_eq!(yo.lower(), Some(20));
//! # }
//! # #[cfg(not(any(feature = "std", feature = "alloc")))]
//! # fn main() {}
//! ```
//!
//! ```
//! # #[cfg(any(feature = "std", feature = "alloc"))]
//! # fn main() {
//! use karpal_free::Free;
//! use karpal_core::hkt::OptionF;
//!
//! // A pure computation.
//! let pure: Free<OptionF, i32> = Free::pure(42);
//! assert!(matches!(pure, Free::Pure(42)));
//!
//! // One layer of effect: `lift_f` is the ergonomic route to `Free::Roll`,
//! // wrapping an `F` of continuations.
//! let rolled: Free<OptionF, Free<OptionF, i32>> = Free::lift_f(Some(Free::pure(42)));
//! assert!(matches!(rolled, Free::Roll(_)));
//! # }
//! # #[cfg(not(any(feature = "std", feature = "alloc")))]
//! # fn main() {}
//! ```
//!
//! [Karpal]: https://github.com/Industrial-Algebra/Karpal

#[cfg(all(not(feature = "std"), feature = "alloc"))]
extern crate alloc;

/// [`Codensity`]: the CPS shape of a computation over `F` — `pure`, `fmap`,
/// `chain`, and a lowering into `F`'s own monad. It cannot introduce an `F`
/// effect.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod codensity;
/// [`Cofree`]: the dual of the free monad — a value at every node of an
/// `F`-branching structure. Strict in the tail; whether values are finite is a
/// property of `F`.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod cofree;
/// [`Coyoneda`]: the free functor — `fmap` with no `Functor` bound on `F`,
/// applied once by `lower`.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod coyoneda;
/// [`Day`]: Day convolution of two functors — `(F B, G C, B → C → A)`,
/// interpreted through two natural transformations.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod day;
/// [`Density`]: the CPS dual of `Codensity` — `∃S. (W S → A, W S)`, with
/// `extract`/`fmap`/`duplicate`/`extend` needing no bounds on `W`.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod density;
/// [`Free`]: the free monad — `Pure(A) | Roll(F<Free<F, A>>)`, interpreted by
/// `fold_map` through a natural transformation.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod free;
/// [`FreeAlt`]: the free `Alternative` — a choice among zero or more `FreeAp`
/// computations.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod free_alt;
/// [`FreeAp`]: the free applicative — effects that do not depend on earlier
/// results, so they can be analysed (and counted) before interpretation.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod free_ap;
/// [`Freer`]: the free monad without the `Functor` requirement — effect steps
/// with an erased intermediate type.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod freer;
/// [`Lan`]: the left Kan extension — `∃B. (G B → A, H B)`, with the
/// intermediate type visible in the signature.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod lan;
/// [`Ran`]: the right Kan extension as a *trait* — `∀R. (A → G R) → H R`, since
/// the quantifier needs a generic method that cannot be object-safe.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod ran;
/// [`Yoneda`]: the Yoneda lemma as a data type — chained `fmap`s fuse into a
/// single `F` traversal.
#[cfg(any(feature = "std", feature = "alloc"))]
pub mod yoneda;

#[cfg(any(feature = "std", feature = "alloc"))]
pub use codensity::{Codensity, CodensityF};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use cofree::{Cofree, CofreeF};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use coyoneda::{Coyoneda, CoyonedaF};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use day::{Day, DayF};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use density::{Density, DensityF};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use free::{Free, FreeF};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use free_alt::{FreeAlt, FreeAltF};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use free_ap::{FreeAp, FreeApF};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use freer::{Freer, FreerF};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use lan::{Lan, LanF};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use ran::{Ran, RanMapped};
#[cfg(any(feature = "std", feature = "alloc"))]
pub use yoneda::{Yoneda, YonedaF};

/// Shared interpreters and program builders for the `law_tests` modules.
///
/// Every defining-law property in this crate quantifies over the *interpreter*,
/// so the natural transformations live here once instead of being re-declared —
/// and quietly made identical — in each module. Test support only: no library
/// logic, nothing exported outside `cfg(test)`.
#[cfg(all(test, any(feature = "std", feature = "alloc")))]
pub(crate) mod test_support {
    use karpal_core::foldable::Foldable;
    use karpal_core::functor::Functor;
    use karpal_core::hkt::{HKT, OptionF, ResultF, VecF};
    use karpal_core::natural::NaturalTransformation;

    #[cfg(all(not(feature = "std"), feature = "alloc"))]
    use alloc::vec::Vec;
    #[cfg(feature = "std")]
    use std::vec::Vec;

    use crate::free::Free;
    use crate::freer::Freer;

    // ---- Natural transformations (`F ~> G`) ----

    /// `Some(a) => [a]`, `None => []`.
    pub struct OptionToVec;

    impl NaturalTransformation<OptionF, VecF> for OptionToVec {
        fn transform<A>(fa: Option<A>) -> Vec<A> {
            fa.into_iter().collect()
        }
    }

    /// `v => v.first().cloned()`.
    pub struct VecToFirst;

    impl NaturalTransformation<VecF, OptionF> for VecToFirst {
        fn transform<A>(fa: Vec<A>) -> Option<A> {
            fa.into_iter().next()
        }
    }

    /// Identity on `VecF`, reversed.
    pub struct VecReverse;

    impl NaturalTransformation<VecF, VecF> for VecReverse {
        fn transform<A>(fa: Vec<A>) -> Vec<A> {
            let mut v = fa;
            v.reverse();
            v
        }
    }

    /// `v => drop the head` — a second shape-changing `VecF` interpreter,
    /// behaviourally independent of [`VecEmpty`] and [`VecReverse`].
    pub struct VecTail;

    impl NaturalTransformation<VecF, VecF> for VecTail {
        fn transform<A>(fa: Vec<A>) -> Vec<A> {
            fa.into_iter().skip(1).collect()
        }
    }

    /// `v => []` — the shape-destroying `VecF` interpreter.
    pub struct VecEmpty;

    impl NaturalTransformation<VecF, VecF> for VecEmpty {
        fn transform<A>(_fa: Vec<A>) -> Vec<A> {
            Vec::new()
        }
    }

    /// `Ok(a) => Some(a)`, `Err(_) => None`.
    pub struct ResultToOption;

    impl NaturalTransformation<ResultF<i32>, OptionF> for ResultToOption {
        fn transform<A>(fa: Result<A, i32>) -> Option<A> {
            fa.ok()
        }
    }

    /// `Result<A, i32> => None` — every effect is dropped.
    pub struct ResultToNothing;

    impl NaturalTransformation<ResultF<i32>, OptionF> for ResultToNothing {
        fn transform<A>(_fa: Result<A, i32>) -> Option<A> {
            None
        }
    }

    /// `Some(_) => None` — the F8 mutant's interpreter: it drops every effect,
    /// so it is the one that catches an `NT`-ignoring `fold_map`.
    pub struct OptionDropAll;

    impl NaturalTransformation<OptionF, OptionF> for OptionDropAll {
        fn transform<A>(_fa: Option<A>) -> Option<A> {
            None
        }
    }

    /// Identity on `OptionF` — an interpreter that adds and removes nothing.
    pub struct OptionIdentity;

    impl NaturalTransformation<OptionF, OptionF> for OptionIdentity {
        fn transform<A>(fa: Option<A>) -> Option<A> {
            fa
        }
    }

    /// `Option<A> => []` — the shape-destroying `OptionF -> VecF` interpreter.
    pub struct OptionDropAllToVec;

    impl NaturalTransformation<OptionF, VecF> for OptionDropAllToVec {
        fn transform<A>(_fa: Option<A>) -> Vec<A> {
            Vec::new()
        }
    }

    /// `Result<A, i32> => Err(7)` — every effect becomes the same failure.
    pub struct ResultFixErr;

    impl NaturalTransformation<ResultF<i32>, ResultF<i32>> for ResultFixErr {
        fn transform<A>(_fa: Result<A, i32>) -> Result<A, i32> {
            Err(7)
        }
    }

    // ---- Observations through two interpreters ----

    /// Observe an `Option<i32>` stack through `OptionToVec` **and**
    /// `VecToFirst`; equal tuples mean the law holds under both.
    pub fn option_views(x: Option<i32>) -> (Vec<i32>, Option<i32>) {
        let as_vec = OptionToVec::transform(x);
        let head = VecToFirst::transform(as_vec.clone());
        (as_vec, head)
    }

    /// Observe a `Vec<i32>` through `VecToFirst` **and** `VecReverse`.
    pub fn vec_views(x: Vec<i32>) -> (Option<i32>, Vec<i32>) {
        (VecToFirst::transform(x.clone()), VecReverse::transform(x))
    }

    /// Observe a `Result<i32, i32>` through `ResultToOption` **and**
    /// `ResultToNothing`.
    pub fn result_views(x: Result<i32, i32>) -> (Option<i32>, Option<i32>) {
        (ResultToOption::transform(x), ResultToNothing::transform(x))
    }

    // ---- Structural helpers ----

    /// Collect every element of a `Foldable` in order.
    pub fn elements<F, A>(fa: F::Of<A>) -> Vec<A>
    where
        F: HKT + Foldable,
    {
        F::fold_right(fa, Vec::new(), |a, mut acc| {
            acc.insert(0, a);
            acc
        })
    }

    // ---- Free-program builders (depth >= 3, effectful leaves) ----

    /// `lift_f(fx).chain(|a| lift_f(g(a))).chain(|b| lift_f(h(b)))` with
    /// `g(a) = y + a` and `h(b) = z + b`.
    ///
    /// The result is a genuine three-deep `Roll` nest, and every leaf is a
    /// caller-supplied `F<i32>` — pass `None` / `vec![]` / `Err(..)` to make the
    /// leaves *effectful* rather than `pure`.
    pub fn free_program3<F>(fx: F::Of<i32>, fy: F::Of<i32>, fz: F::Of<i32>) -> Free<F, i32>
    where
        F: HKT + Functor,
        F::Of<i32>: Clone,
    {
        Free::lift_f(fx).chain(move |a: i32| {
            let fz = fz.clone();
            Free::lift_f(F::fmap(fy.clone(), move |y| y.wrapping_add(a)))
                .chain(move |b: i32| Free::lift_f(F::fmap(fz.clone(), move |z| z.wrapping_add(b))))
        })
    }

    /// The `Freer` twin of [`free_program3`] — same shape, no `Functor` bound
    /// on the steps themselves (only on the lowering the interpreter performs).
    pub fn freer_program3<F>(fx: F::Of<i32>, fy: F::Of<i32>, fz: F::Of<i32>) -> Freer<F, i32>
    where
        F: HKT + Functor + 'static,
        F::Of<i32>: Clone + 'static,
    {
        Freer::lift_f(fx).chain(move |a: i32| {
            let fz = fz.clone();
            Freer::lift_f(F::fmap(fy.clone(), move |y| y.wrapping_add(a)))
                .chain(move |b: i32| Freer::lift_f(F::fmap(fz.clone(), move |z| z.wrapping_add(b))))
        })
    }
}

/// The published book's runnable examples, compiled by `cargo test --doc`.
///
/// `book/src/reference/free-constructions.md` ships examples its readers are
/// expected to run; a broken one should fail CI, not the reader. Every fence in
/// the book whose first line starts with `use karpal_` is copied verbatim into
/// `book-examples.md`, and this item makes rustdoc collect those copies as
/// doctests. `book_examples_sync` fails if the two drift apart, so the copies
/// cannot go stale.
#[cfg(doctest)]
#[cfg(any(feature = "std", feature = "alloc"))]
#[doc = include_str!("../book-examples.md")]
pub struct BookExamples;

#[cfg(all(test, any(feature = "std", feature = "alloc")))]
mod book_examples_sync {
    #[cfg(all(not(feature = "std"), feature = "alloc"))]
    use alloc::{string::String, vec::Vec};

    const BOOK: &str = include_str!("../../book/src/reference/free-constructions.md");
    const EXAMPLES: &str = include_str!("../book-examples.md");

    /// The bodies of every Rust fence in `md` whose first line starts with
    /// `use karpal_` — the examples the book presents as runnable.
    fn runnable_bodies(md: &str) -> Vec<String> {
        let lines: Vec<&str> = md.lines().collect();
        let mut out = Vec::new();
        let mut i = 0;
        while i < lines.len() {
            let info = lines[i].trim();
            if info.starts_with("```") && info.trim_start_matches('`').trim() == "rust" {
                let start = i + 1;
                let mut end = start;
                while end < lines.len() && !lines[end].trim().starts_with("```") {
                    end += 1;
                }
                if start < end && lines[start].starts_with("use karpal_") {
                    out.push(lines[start..end].join("\n"));
                }
                i = end + 1;
            } else {
                i += 1;
            }
        }
        out
    }

    /// The guard: every runnable example in the book must appear, verbatim, in
    /// the file rustdoc compiles. A new or edited book example that is not
    /// copied over fails here rather than silently going uncompiled.
    #[test]
    fn every_runnable_book_example_is_compiled() {
        let book = runnable_bodies(BOOK);
        let compiled = runnable_bodies(EXAMPLES);
        assert_eq!(
            book.len(),
            12,
            "the book should carry 12 runnable examples; found {}",
            book.len()
        );
        assert_eq!(
            compiled.len(),
            book.len(),
            "book-examples.md carries {} examples, the book carries {}",
            compiled.len(),
            book.len()
        );
        for (n, body) in book.iter().enumerate() {
            assert!(
                compiled.contains(body),
                "book example {} (starting `{}`) is not copied verbatim into \
                 karpal-free/book-examples.md — copy it over so `cargo test --doc` compiles it",
                n + 1,
                body.lines().next().unwrap_or("")
            );
        }
    }
}
