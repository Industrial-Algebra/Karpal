// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Profunctor optics: composable, type-safe accessors for nested data.
//!
//! # The family
//!
//! Every optic answers the same question — "where does a structure keep the part
//! I care about?" — and differs in how much it can do with the answer.
//! [`Iso`] is invertible, [`Lens`] reads and writes exactly one field of a
//! product, [`Prism`] reads and writes at most one variant of a coproduct,
//! [`Traversal`] reads and writes zero or more foci, [`Setter`] modifies without
//! reading, [`Fold`] reads many foci without writing, [`Getter`] reads exactly
//! one, and [`Review`] constructs. Every law the family obeys is documented on
//! the type that owes it.
//!
//! The lattice is the API: every optic converts into each family it can lawfully
//! become, and composition returns the same family. An `Iso` is the weakest
//! optic and converts into all seven others; a `Lens` is a `Traversal`, a
//! `Setter`, a `Getter` and a `Fold`; a `Prism` is a `Traversal`, a `Setter`, a
//! `Review` and a `Fold`; a `Traversal` is a `Setter` and a `Fold`; a `Getter`
//! is a `Fold`. Each edge is available both as `impl From<Outer> for Inner` and
//! as a named `to_*` method.
//!
//! # Representation
//!
//! Every optic stores its callbacks as `Arc<dyn Fn … + Send + Sync>` (hence every
//! optic is `Clone + Send + Sync`), and every constructor takes `impl Fn … + Send
//! + Sync + 'static`. A callback may therefore capture run-time data — a
//! configured index, a threshold, a calibration constant — instead of being
//! restricted to a `fn` pointer, and no constructor constrains its type
//! parameters. Composition shares the stored callbacks (`Arc::clone`) and returns
//! the same family, so composition never loses `transform`.
//!
//! # Cross-family composition
//!
//! **Weaken the outer optic to the result family, then compose same-family.**
//! This is exact wherever the join has a name: `Lens ∘ Getter = Getter`
//! (`lens.to_getter().then(g)`), `Lens ∘ Fold = Fold`, `Lens ∘ Setter = Setter`,
//! `Prism ∘ Review = Review` (`prism.to_review().then(r)`), `Iso ∘ X = X` and
//! `X ∘ Iso = X` (an `Iso` converts into every family), and `Traversal ∘ Getter =
//! Fold`.
//!
//! For `Lens ∘ Prism` and `Prism ∘ Lens` the exact join is an **affine
//! traversal** (at most one focus; `Strong + Choice`); for `Prism ∘ Getter` and
//! `Getter ∘ Prism` it is an **affine fold** (at most one focus, read-only).
//! Both are families this crate does not name, so those compose through
//! [`Traversal`] and [`Fold`] — a *deliberate weakening*:
//! `lens.to_traversal().then(prism)`, `prism.to_fold().then(getter.to_fold())`.
//! `Traversal` is not "the join" of `Lens` and `Prism`, nor `Fold` the join of
//! `Prism` and `Getter`; they are the families we have that can express the
//! composites, at the cost of the "at most one focus" information.
//!
//! Rows are the outer optic and columns the inner one. `A` marks an affine
//! traversal and `Q` an affine fold (both unnamed here); `—` marks no meaningful
//! composite.
//!
//! ```text
//!           | Iso       | Lens      | Prism     | Traversal | Getter | Review | Setter | Fold
//! ----------+-----------+-----------+-----------+-----------+--------+--------+--------+-----
//! Iso       | Iso       | Lens      | Prism     | Traversal | Getter | Review | Setter | Fold
//! Lens      | Lens      | Lens      | A→Trav    | Traversal | Getter | —      | Setter | Fold
//! Prism     | Prism     | A→Trav    | Prism     | Traversal | Q→Fold | Review | Setter | Fold
//! Traversal | Traversal | Traversal | Traversal | Traversal | Fold   | —      | Setter | Fold
//! Getter    | Getter    | Getter    | Q→Fold    | Fold      | Getter | —      | —      | Fold
//! Review    | Review    | —         | Review    | —         | —      | Review | —      | —
//! Setter    | Setter    | Setter    | Setter    | Setter    | —      | —      | Setter | —
//! Fold      | Fold      | Fold      | Fold      | Fold      | Fold   | —      | —      | Fold
//! ```

pub mod fold;
pub mod getter;
pub mod iso;
pub mod lens;
pub mod optic;
pub mod prism;
pub mod review;
pub mod setter;
pub mod traversal;

pub use fold::Fold;
pub use getter::Getter;
pub use iso::{Iso, SimpleIso};
pub use lens::{Lens, SimpleLens};
pub use optic::Optic;
pub use prism::{Prism, SimplePrism};
pub use review::Review;
pub use setter::{Setter, SimpleSetter};
pub use traversal::{SimpleTraversal, Traversal};

#[cfg(doctest)]
mod book_examples;
#[cfg(test)]
mod tests {
    use super::*;

    fn assert_send_sync_clone<T: Send + Sync + Clone + 'static>() {}

    #[test]
    fn every_optic_is_send_sync_clone() {
        assert_send_sync_clone::<SimpleIso<i32, i32>>();
        assert_send_sync_clone::<SimpleLens<i32, i32>>();
        assert_send_sync_clone::<SimplePrism<i32, i32>>();
        assert_send_sync_clone::<SimpleTraversal<i32, i32>>();
        assert_send_sync_clone::<SimpleSetter<i32, i32>>();
        assert_send_sync_clone::<Fold<i32, i32>>();
        assert_send_sync_clone::<Getter<i32, i32>>();
        assert_send_sync_clone::<Review<i32, i32>>();
    }

    #[test]
    fn cloned_optic_still_works() {
        let lens = Lens::new(|v: &u32| *v, |_v: u32, b: u32| b);
        let other = lens.clone();
        assert_eq!(lens.get(&1), 1);
        assert_eq!(other.set(1, 9), 9);
    }

    #[test]
    fn optics_are_shareable_across_threads() {
        let lens = Lens::new(|v: &u32| *v, |_v: u32, b: u32| b);
        let handle = std::thread::spawn(move || lens.set(1, 7));
        assert_eq!(handle.join().unwrap(), 7);
    }
}
