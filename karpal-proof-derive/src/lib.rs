// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Derive macros for automatic algebraic law verification.
//!
//! These macros generate `#[cfg(test)]` modules containing proptest-based
//! property tests that verify algebraic laws for concrete user-defined types.
//!
//! # Usage
//!
//! ```ignore
//! use karpal_proof::VerifySemigroup;
//!
//! #[derive(Clone, Debug, PartialEq, VerifySemigroup)]
//! #[verify(strategy = "(0u32..100).prop_map(MyWrapper)")]
//! struct MyWrapper(u32);
//! ```
//!
//! # Attributes
//!
//! - `#[verify(strategy = "...")]` — **Required**. A proptest strategy expression
//!   that generates values of the **annotated concrete type** (mismatched strategy
//!   types fail to compile). Examples:
//!   - `"(0i32..50).prop_map(MyWrapper)"` for newtype wrappers
//!   - `"any::<MyType>()"` for types implementing `Arbitrary`
//!
//! - `#[verify(epsilon = "1e-10")]` — Optional. Use approximate floating-point
//!   comparison instead of exact `PartialEq`. The generated tests will use
//!   `(left - right).abs() < epsilon` instead of `prop_assert_eq!`.
//!
//! # Restrictions
//!
//! Generic type parameters are not supported; derive on a concrete type or
//! newtype wrapper.
//!
//! Every tested operation is emitted as a fully-qualified trait call
//! (`<T as Trait>::method`) so that an inherent method of the same name
//! cannot shadow the operation under test.

use proc_macro::TokenStream;
use quote::{format_ident, quote};
use syn::{DeriveInput, Expr, parse_macro_input};

/// Reject generic types with a clear compile error.
fn check_no_generics(input: &DeriveInput) -> Option<proc_macro2::TokenStream> {
    if !input.generics.params.is_empty() {
        return Some(
            syn::Error::new_spanned(
                &input.generics,
                "karpal-proof-derive macros do not support generic types; derive on a concrete type or newtype wrapper",
            )
            .to_compile_error(),
        );
    }
    None
}

/// Extract a string-valued attribute from `#[verify(key = "...")]`.
fn extract_verify_attr(input: &DeriveInput, key: &str) -> Option<proc_macro2::TokenStream> {
    for attr in &input.attrs {
        if !attr.path().is_ident("verify") {
            continue;
        }
        let Ok(nested) = attr.parse_args_with(
            syn::punctuated::Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated,
        ) else {
            continue;
        };
        for meta in &nested {
            if let syn::Meta::NameValue(nv) = meta
                && nv.path.is_ident(key)
                && let Expr::Lit(syn::ExprLit {
                    lit: syn::Lit::Str(s),
                    ..
                }) = &nv.value
            {
                let tokens: proc_macro2::TokenStream = s
                    .value()
                    .parse()
                    .unwrap_or_else(|_| panic!("{key} must be a valid Rust expression"));
                return Some(tokens);
            }
        }
    }
    None
}

/// Extract the `strategy` string from `#[verify(strategy = "...")]`.
fn extract_strategy(input: &DeriveInput) -> proc_macro2::TokenStream {
    extract_verify_attr(input, "strategy")
        .expect("#[verify(strategy = \"...\")] attribute is required")
}

/// Extract the optional `epsilon` string from `#[verify(epsilon = "...")]`.
fn extract_epsilon(input: &DeriveInput) -> Option<proc_macro2::TokenStream> {
    extract_verify_attr(input, "epsilon")
}

/// Generate an assertion: either exact or approximate.
fn make_assert(
    epsilon: &Option<proc_macro2::TokenStream>,
    left: proc_macro2::TokenStream,
    right: proc_macro2::TokenStream,
) -> proc_macro2::TokenStream {
    if let Some(eps) = epsilon {
        // `Sub` consumes the operands on non-`Copy` types: subtract clones and
        // keep the originals for the diagnostic message.
        quote! {
            #[allow(unused_variables)]
            let __left = #left;
            #[allow(unused_variables)]
            let __right = #right;
            let __diff = ::core::ops::Sub::sub(
                ::core::clone::Clone::clone(&__left),
                ::core::clone::Clone::clone(&__right),
            );
            prop_assert!(
                __diff.abs() < #eps,
                "expected {:?} ≈ {:?} (epsilon {})", __left, __right, #eps
            );
        }
    } else {
        quote! {
            prop_assert_eq!(#left, #right);
        }
    }
}

/// The common prologue of every generated test module: support crates
/// resolve through `karpal_proof::__private`, so consumers only depend on
/// `karpal-proof` (plus `proptest`).
fn support_prelude(algebra: bool) -> proc_macro2::TokenStream {
    if algebra {
        quote! {
            use ::karpal_proof::__private::karpal_algebra as __karpal_algebra;
            use ::karpal_proof::__private::karpal_core as __karpal_core;
        }
    } else {
        quote! {
            use ::karpal_proof::__private::karpal_core as __karpal_core;
        }
    }
}

/// Derive `VerifySemigroup`: generates proptest for associativity of `Semigroup::combine`.
///
/// Requires: `T: Semigroup + Clone + Debug + PartialEq`
#[proc_macro_derive(VerifySemigroup, attributes(verify))]
pub fn derive_verify_semigroup(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    if let Some(err) = check_no_generics(&input) {
        return err.into();
    }
    let name = &input.ident;
    let strategy = extract_strategy(&input);
    let epsilon = extract_epsilon(&input);
    let mod_name = format_ident!("verify_semigroup_{}", name.to_string().to_lowercase());
    let prelude = support_prelude(false);

    let assert_assoc = make_assert(
        &epsilon,
        quote! {
            <#name as __karpal_core::Semigroup>::combine(
                <#name as __karpal_core::Semigroup>::combine(<#name as ::core::clone::Clone>::clone(&a), <#name as ::core::clone::Clone>::clone(&b)),
                <#name as ::core::clone::Clone>::clone(&c),
            )
        },
        quote! {
            <#name as __karpal_core::Semigroup>::combine(
                a,
                <#name as __karpal_core::Semigroup>::combine(b, c),
            )
        },
    );

    let output = quote! {
        #[cfg(test)]
        mod #mod_name {
            use super::*;
            #prelude
            use proptest::prelude::*;

            proptest! {
                #[test]
                fn associativity(a in #strategy, b in #strategy, c in #strategy) {
                    let a: #name = a;
                    let b: #name = b;
                    let c: #name = c;
                    #assert_assoc
                }
            }
        }
    };
    output.into()
}

/// Derive `VerifyMonoid`: generates proptest for left/right identity of `Monoid::empty`.
///
/// Requires: `T: Monoid + Clone + Debug + PartialEq`
#[proc_macro_derive(VerifyMonoid, attributes(verify))]
pub fn derive_verify_monoid(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    if let Some(err) = check_no_generics(&input) {
        return err.into();
    }
    let name = &input.ident;
    let strategy = extract_strategy(&input);
    let epsilon = extract_epsilon(&input);
    let mod_name = format_ident!("verify_monoid_{}", name.to_string().to_lowercase());
    let prelude = support_prelude(false);

    let assert_left = make_assert(
        &epsilon,
        quote! {
            <#name as __karpal_core::Semigroup>::combine(
                <#name as __karpal_core::Monoid>::empty(),
                <#name as ::core::clone::Clone>::clone(&a),
            )
        },
        quote! { a },
    );

    let assert_right = make_assert(
        &epsilon,
        quote! {
            <#name as __karpal_core::Semigroup>::combine(
                <#name as ::core::clone::Clone>::clone(&a),
                <#name as __karpal_core::Monoid>::empty(),
            )
        },
        quote! { a },
    );

    let output = quote! {
        #[cfg(test)]
        mod #mod_name {
            use super::*;
            #prelude
            use proptest::prelude::*;

            proptest! {
                #[test]
                fn left_identity(a in #strategy) {
                    let a: #name = a;
                    #assert_left
                }

                #[test]
                fn right_identity(a in #strategy) {
                    let a: #name = a;
                    #assert_right
                }
            }
        }
    };
    output.into()
}

/// Derive `VerifyGroup`: generates proptest for left/right inverse of `Group::invert`.
///
/// Requires: `T: Group + Clone + Debug + PartialEq`
#[proc_macro_derive(VerifyGroup, attributes(verify))]
pub fn derive_verify_group(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    if let Some(err) = check_no_generics(&input) {
        return err.into();
    }
    let name = &input.ident;
    let strategy = extract_strategy(&input);
    let epsilon = extract_epsilon(&input);
    let mod_name = format_ident!("verify_group_{}", name.to_string().to_lowercase());
    let prelude = support_prelude(true);

    let assert_left = make_assert(
        &epsilon,
        quote! {
            <#name as __karpal_core::Semigroup>::combine(
                <#name as __karpal_algebra::Group>::invert(<#name as ::core::clone::Clone>::clone(&a)),
                a,
            )
        },
        quote! { <#name as __karpal_core::Monoid>::empty() },
    );

    let assert_right = make_assert(
        &epsilon,
        quote! {
            <#name as __karpal_core::Semigroup>::combine(
                <#name as ::core::clone::Clone>::clone(&a),
                <#name as __karpal_algebra::Group>::invert(a),
            )
        },
        quote! { <#name as __karpal_core::Monoid>::empty() },
    );

    let output = quote! {
        #[cfg(test)]
        mod #mod_name {
            use super::*;
            #prelude
            use proptest::prelude::*;

            proptest! {
                #[test]
                fn left_inverse(a in #strategy) {
                    let a: #name = a;
                    #assert_left
                }

                #[test]
                fn right_inverse(a in #strategy) {
                    let a: #name = a;
                    #assert_right
                }
            }
        }
    };
    output.into()
}

/// Derive `VerifyCommutative`: generates proptest for commutativity of `Semigroup::combine`.
///
/// Requires: `T: Semigroup + Clone + Debug + PartialEq`
#[proc_macro_derive(VerifyCommutative, attributes(verify))]
pub fn derive_verify_commutative(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    if let Some(err) = check_no_generics(&input) {
        return err.into();
    }
    let name = &input.ident;
    let strategy = extract_strategy(&input);
    let epsilon = extract_epsilon(&input);
    let mod_name = format_ident!("verify_commutative_{}", name.to_string().to_lowercase());
    let prelude = support_prelude(false);

    let assert_comm = make_assert(
        &epsilon,
        quote! {
            <#name as __karpal_core::Semigroup>::combine(<#name as ::core::clone::Clone>::clone(&a), <#name as ::core::clone::Clone>::clone(&b))
        },
        quote! { <#name as __karpal_core::Semigroup>::combine(b, a) },
    );

    let output = quote! {
        #[cfg(test)]
        mod #mod_name {
            use super::*;
            #prelude
            use proptest::prelude::*;

            proptest! {
                #[test]
                fn commutativity(a in #strategy, b in #strategy) {
                    let a: #name = a;
                    let b: #name = b;
                    #assert_comm
                }
            }
        }
    };
    output.into()
}

/// Derive `VerifySemiring`: generates proptests for all semiring laws.
///
/// Requires: `T: Semiring + Clone + Debug + PartialEq`
#[proc_macro_derive(VerifySemiring, attributes(verify))]
pub fn derive_verify_semiring(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    if let Some(err) = check_no_generics(&input) {
        return err.into();
    }
    let name = &input.ident;
    let strategy = extract_strategy(&input);
    let epsilon = extract_epsilon(&input);
    let mod_name = format_ident!("verify_semiring_{}", name.to_string().to_lowercase());
    let prelude = support_prelude(true);

    let assert_add_assoc = make_assert(
        &epsilon,
        quote! {
            <#name as __karpal_algebra::Semiring>::add(
                <#name as __karpal_algebra::Semiring>::add(<#name as ::core::clone::Clone>::clone(&a), <#name as ::core::clone::Clone>::clone(&b)),
                <#name as ::core::clone::Clone>::clone(&c),
            )
        },
        quote! {
            <#name as __karpal_algebra::Semiring>::add(
                a,
                <#name as __karpal_algebra::Semiring>::add(b, c),
            )
        },
    );
    let assert_add_comm = make_assert(
        &epsilon,
        quote! {
            <#name as __karpal_algebra::Semiring>::add(<#name as ::core::clone::Clone>::clone(&a), <#name as ::core::clone::Clone>::clone(&b))
        },
        quote! { <#name as __karpal_algebra::Semiring>::add(b, a) },
    );
    let assert_add_id = make_assert(
        &epsilon,
        quote! {
            <#name as __karpal_algebra::Semiring>::add(
                <#name as ::core::clone::Clone>::clone(&a),
                <#name as __karpal_algebra::Semiring>::zero(),
            )
        },
        quote! { a },
    );
    let assert_mul_assoc = make_assert(
        &epsilon,
        quote! {
            <#name as __karpal_algebra::Semiring>::mul(
                <#name as __karpal_algebra::Semiring>::mul(<#name as ::core::clone::Clone>::clone(&a), <#name as ::core::clone::Clone>::clone(&b)),
                <#name as ::core::clone::Clone>::clone(&c),
            )
        },
        quote! {
            <#name as __karpal_algebra::Semiring>::mul(
                a,
                <#name as __karpal_algebra::Semiring>::mul(b, c),
            )
        },
    );
    let assert_mul_id_l = make_assert(
        &epsilon,
        quote! {
            <#name as __karpal_algebra::Semiring>::mul(
                <#name as __karpal_algebra::Semiring>::one(),
                <#name as ::core::clone::Clone>::clone(&a),
            )
        },
        quote! { a },
    );
    let assert_mul_id_r = make_assert(
        &epsilon,
        quote! {
            <#name as __karpal_algebra::Semiring>::mul(
                <#name as ::core::clone::Clone>::clone(&a),
                <#name as __karpal_algebra::Semiring>::one(),
            )
        },
        quote! { a },
    );
    let assert_dist_l = make_assert(
        &epsilon,
        quote! {
            <#name as __karpal_algebra::Semiring>::mul(
                <#name as ::core::clone::Clone>::clone(&a),
                <#name as __karpal_algebra::Semiring>::add(<#name as ::core::clone::Clone>::clone(&b), <#name as ::core::clone::Clone>::clone(&c)),
            )
        },
        quote! {
            <#name as __karpal_algebra::Semiring>::add(
                <#name as __karpal_algebra::Semiring>::mul(<#name as ::core::clone::Clone>::clone(&a), b),
                <#name as __karpal_algebra::Semiring>::mul(a, c),
            )
        },
    );
    let assert_dist_r = make_assert(
        &epsilon,
        quote! {
            <#name as __karpal_algebra::Semiring>::mul(
                <#name as __karpal_algebra::Semiring>::add(<#name as ::core::clone::Clone>::clone(&a), <#name as ::core::clone::Clone>::clone(&b)),
                <#name as ::core::clone::Clone>::clone(&c),
            )
        },
        quote! {
            <#name as __karpal_algebra::Semiring>::add(
                <#name as __karpal_algebra::Semiring>::mul(a, <#name as ::core::clone::Clone>::clone(&c)),
                <#name as __karpal_algebra::Semiring>::mul(b, c),
            )
        },
    );
    let assert_annih_l = make_assert(
        &epsilon,
        quote! {
            <#name as __karpal_algebra::Semiring>::mul(
                <#name as __karpal_algebra::Semiring>::zero(),
                a,
            )
        },
        quote! { <#name as __karpal_algebra::Semiring>::zero() },
    );
    let assert_annih_r = make_assert(
        &epsilon,
        quote! {
            <#name as __karpal_algebra::Semiring>::mul(
                a,
                <#name as __karpal_algebra::Semiring>::zero(),
            )
        },
        quote! { <#name as __karpal_algebra::Semiring>::zero() },
    );

    let output = quote! {
        #[cfg(test)]
        mod #mod_name {
            use super::*;
            #prelude
            use proptest::prelude::*;

            proptest! {
                #[test]
                fn add_associativity(a in #strategy, b in #strategy, c in #strategy) {
                    let a: #name = a;
                    let b: #name = b;
                    let c: #name = c;
                    #assert_add_assoc
                }

                #[test]
                fn add_commutativity(a in #strategy, b in #strategy) {
                    let a: #name = a;
                    let b: #name = b;
                    #assert_add_comm
                }

                #[test]
                fn add_identity(a in #strategy) {
                    let a: #name = a;
                    #assert_add_id
                }

                #[test]
                fn mul_associativity(a in #strategy, b in #strategy, c in #strategy) {
                    let a: #name = a;
                    let b: #name = b;
                    let c: #name = c;
                    #assert_mul_assoc
                }

                #[test]
                fn mul_left_identity(a in #strategy) {
                    let a: #name = a;
                    #assert_mul_id_l
                }

                #[test]
                fn mul_right_identity(a in #strategy) {
                    let a: #name = a;
                    #assert_mul_id_r
                }

                #[test]
                fn left_distributivity(a in #strategy, b in #strategy, c in #strategy) {
                    let a: #name = a;
                    let b: #name = b;
                    let c: #name = c;
                    #assert_dist_l
                }

                #[test]
                fn right_distributivity(a in #strategy, b in #strategy, c in #strategy) {
                    let a: #name = a;
                    let b: #name = b;
                    let c: #name = c;
                    #assert_dist_r
                }

                #[test]
                fn left_annihilation(a in #strategy) {
                    let a: #name = a;
                    #assert_annih_l
                }

                #[test]
                fn right_annihilation(a in #strategy) {
                    let a: #name = a;
                    #assert_annih_r
                }
            }
        }
    };
    output.into()
}

/// Derive `VerifyRing`: generates proptest for additive inverse (`a + (-a) == 0`).
///
/// Requires: `T: Ring + Clone + Debug + PartialEq`
#[proc_macro_derive(VerifyRing, attributes(verify))]
pub fn derive_verify_ring(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    if let Some(err) = check_no_generics(&input) {
        return err.into();
    }
    let name = &input.ident;
    let strategy = extract_strategy(&input);
    let epsilon = extract_epsilon(&input);
    let mod_name = format_ident!("verify_ring_{}", name.to_string().to_lowercase());
    let prelude = support_prelude(true);

    let assert_neg_l = make_assert(
        &epsilon,
        quote! {
            <#name as __karpal_algebra::Semiring>::add(
                <#name as __karpal_algebra::Ring>::negate(<#name as ::core::clone::Clone>::clone(&a)),
                a,
            )
        },
        quote! { <#name as __karpal_algebra::Semiring>::zero() },
    );

    let assert_neg_r = make_assert(
        &epsilon,
        quote! {
            <#name as __karpal_algebra::Semiring>::add(
                <#name as ::core::clone::Clone>::clone(&a),
                <#name as __karpal_algebra::Ring>::negate(a),
            )
        },
        quote! { <#name as __karpal_algebra::Semiring>::zero() },
    );

    let output = quote! {
        #[cfg(test)]
        mod #mod_name {
            use super::*;
            #prelude
            use proptest::prelude::*;

            proptest! {
                #[test]
                fn left_negate(a in #strategy) {
                    let a: #name = a;
                    #assert_neg_l
                }

                #[test]
                fn right_negate(a in #strategy) {
                    let a: #name = a;
                    #assert_neg_r
                }
            }
        }
    };
    output.into()
}

/// Derive `VerifyLattice`: generates proptests for lattice laws
/// (commutativity, associativity, idempotence, absorption for meet/join).
///
/// Requires: `T: Lattice + Clone + Debug + PartialEq`
#[proc_macro_derive(VerifyLattice, attributes(verify))]
pub fn derive_verify_lattice(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    if let Some(err) = check_no_generics(&input) {
        return err.into();
    }
    let name = &input.ident;
    let strategy = extract_strategy(&input);
    let mod_name = format_ident!("verify_lattice_{}", name.to_string().to_lowercase());
    let prelude = support_prelude(true);

    let output = quote! {
        #[cfg(test)]
        mod #mod_name {
            use super::*;
            #prelude
            use proptest::prelude::*;

            proptest! {
                #[test]
                fn meet_commutativity(a in #strategy, b in #strategy) {
                    let a: #name = a;
                    let b: #name = b;
                    prop_assert_eq!(
                        <#name as __karpal_algebra::Lattice>::meet(<#name as ::core::clone::Clone>::clone(&a), <#name as ::core::clone::Clone>::clone(&b)),
                        <#name as __karpal_algebra::Lattice>::meet(b, a),
                    );
                }

                #[test]
                fn join_commutativity(a in #strategy, b in #strategy) {
                    let a: #name = a;
                    let b: #name = b;
                    prop_assert_eq!(
                        <#name as __karpal_algebra::Lattice>::join(<#name as ::core::clone::Clone>::clone(&a), <#name as ::core::clone::Clone>::clone(&b)),
                        <#name as __karpal_algebra::Lattice>::join(b, a),
                    );
                }

                #[test]
                fn meet_associativity(a in #strategy, b in #strategy, c in #strategy) {
                    let a: #name = a;
                    let b: #name = b;
                    let c: #name = c;
                    prop_assert_eq!(
                        <#name as __karpal_algebra::Lattice>::meet(
                            <#name as __karpal_algebra::Lattice>::meet(<#name as ::core::clone::Clone>::clone(&a), <#name as ::core::clone::Clone>::clone(&b)),
                            <#name as ::core::clone::Clone>::clone(&c),
                        ),
                        <#name as __karpal_algebra::Lattice>::meet(
                            a,
                            <#name as __karpal_algebra::Lattice>::meet(b, c),
                        ),
                    );
                }

                #[test]
                fn join_associativity(a in #strategy, b in #strategy, c in #strategy) {
                    let a: #name = a;
                    let b: #name = b;
                    let c: #name = c;
                    prop_assert_eq!(
                        <#name as __karpal_algebra::Lattice>::join(
                            <#name as __karpal_algebra::Lattice>::join(<#name as ::core::clone::Clone>::clone(&a), <#name as ::core::clone::Clone>::clone(&b)),
                            <#name as ::core::clone::Clone>::clone(&c),
                        ),
                        <#name as __karpal_algebra::Lattice>::join(
                            a,
                            <#name as __karpal_algebra::Lattice>::join(b, c),
                        ),
                    );
                }

                #[test]
                fn meet_idempotence(a in #strategy) {
                    let a: #name = a;
                    prop_assert_eq!(
                        <#name as __karpal_algebra::Lattice>::meet(<#name as ::core::clone::Clone>::clone(&a), <#name as ::core::clone::Clone>::clone(&a)),
                        a,
                    );
                }

                #[test]
                fn join_idempotence(a in #strategy) {
                    let a: #name = a;
                    prop_assert_eq!(
                        <#name as __karpal_algebra::Lattice>::join(<#name as ::core::clone::Clone>::clone(&a), <#name as ::core::clone::Clone>::clone(&a)),
                        a,
                    );
                }

                #[test]
                fn absorption_meet_join(a in #strategy, b in #strategy) {
                    let a: #name = a;
                    let b: #name = b;
                    prop_assert_eq!(
                        <#name as __karpal_algebra::Lattice>::meet(
                            <#name as ::core::clone::Clone>::clone(&a),
                            <#name as __karpal_algebra::Lattice>::join(<#name as ::core::clone::Clone>::clone(&a), b),
                        ),
                        a,
                    );
                }

                #[test]
                fn absorption_join_meet(a in #strategy, b in #strategy) {
                    let a: #name = a;
                    let b: #name = b;
                    prop_assert_eq!(
                        <#name as __karpal_algebra::Lattice>::join(
                            <#name as ::core::clone::Clone>::clone(&a),
                            <#name as __karpal_algebra::Lattice>::meet(<#name as ::core::clone::Clone>::clone(&a), b),
                        ),
                        a,
                    );
                }
            }
        }
    };
    output.into()
}
