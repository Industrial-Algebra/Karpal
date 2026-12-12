// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Lenses: read/write access to a single field of a product.

use std::fmt;
use std::sync::Arc;

use crate::fold::Fold;
use crate::getter::Getter;
use crate::optic::Optic;
use crate::setter::Setter;
use crate::traversal::Traversal;
use karpal_profunctor::strong::Strong;

/// A concrete get/set lens: a getter paired with a setter.
///
/// `transform` is this representation's *profunctor* image — `P<A, B> → P<S, T>`
/// for any [`Strong`] profunctor `P`. It is not a van Laarhoven encoding
/// (`∀F. Functor F ⇒ (A → F B) → S → F T`): the lens stores a getter and a
/// setter, and `transform` derives the profunctor action from them.
///
/// `S` — source type, `T` — modified source type,
/// `A` — focus type, `B` — replacement type.
///
/// For simple (non-polymorphic) lenses, use [`SimpleLens`].
///
/// A lens may capture run-time data. *Which field it focuses on* can be decided
/// at run time: with `struct Pair { a: i32, b: i32 }`,
/// `Lens::new(move |p: &Pair| if first { p.a } else { p.b }, move |mut p: Pair, x| {
/// if first { p.a = x } else { p.b = x }; p })` is a lawful lens for every
/// `first` — a `fn`-pointer representation cannot express it. The laws still
/// demand total callbacks: a getter that indexes a `Vec` out of range is not a
/// lens on `Vec<T>`.
///
/// # Laws
///
/// For a simple lens (`SimpleLens<S, A>`), with `s: S`, `a, b: A`:
///
/// 1. GetPut:  `lens.set(s.clone(), lens.get(&s)) == s`
/// 2. PutGet:  `lens.get(&lens.set(s, a)) == a`
/// 3. PutPut:  `lens.set(lens.set(s, a), b) == lens.set(s, b)`
///
/// `over(s, f)` is `set(s, f(get(&s)))` by definition. A polymorphic lens must restrict to a
/// simple lens satisfying the three laws. None of the three is enforced.
///
/// **Scope.** The equations are stated per simple instantiation, and they do not by
/// themselves fix the *mixed* instantiations of a polymorphic family. A parametric family —
/// callbacks that never inspect their type parameters — has nothing its mixed instantiations
/// could disagree about, so for one of those the diagonal laws are the whole obligation. The
/// representation does not enforce parametricity: with `'static` type parameters a callback
/// can read `TypeId` and change behaviour per instantiation. The crate's tests include such
/// a lens — lawful at every diagonal, `set` through `u8 → u16 → u8` reaching `(7, 2)` where
/// the direct `u8 → u8` reaches `(7, 0)`. Coherence of mixed instantiations is therefore an
/// obligation on the constructor's caller; the crate neither states equations for them nor
/// tests them.
///
/// Which `'static` bounds a conversion needs follows from what its closures **capture**, not
/// from the result type. A callback moved across as-is needs nothing; a fresh closure must
/// itself be `'static`, so every type parameter in a captured callback's type must be
/// `'static`. A lens over a borrowed source type is therefore perfectly constructible:
///
/// ```
/// use karpal_optics::{Lens, SimpleLens};
/// struct Borrowed<'a>(&'a str);
/// fn text<'a>() -> SimpleLens<Borrowed<'a>, &'a str> {
///     SimpleLens::new(|s: &Borrowed<'a>| s.0, |_, b| Borrowed(b))
/// }
/// let owned = String::from("local");
/// assert_eq!(text().get(&Borrowed(&owned)), "local");
/// ```
///
/// and so is the conversion of an iso whose *source* borrows (the getter `Arc` is moved, the
/// setter captures only `B -> T`):
///
/// ```
/// use karpal_optics::{Iso, Lens};
/// struct Borrowed<'a>(&'a str);
/// fn len<'a>(x: Iso<Borrowed<'a>, usize, usize, usize>) -> Lens<Borrowed<'a>, usize, usize, usize> {
///     x.into()
/// }
/// let owned = String::from("local");
/// let lens = len(Iso::new(|s: &Borrowed<'_>| s.0.len(), |n| n));
/// assert_eq!(lens.get(&Borrowed(&owned)), 5);
/// ```
///
/// What does not compile is the conversion of an iso whose *target* or replacement type
/// borrows: `From<Iso<S, T, A, B>> for Lens<S, T, A, B>` keeps `T, B: 'static` because its
/// setter closes over the backward callback, `Arc<dyn Fn(B) -> T + Send + Sync>`:
///
/// ```compile_fail
/// use karpal_optics::{Iso, Lens};
/// struct Borrowed<'a>(&'a str);
/// fn widen<'a>(x: Iso<u8, Borrowed<'a>, u8, u8>) -> Lens<u8, Borrowed<'a>, u8, u8> {
///     x.into()
/// }
/// ```
///
/// # Composition
///
/// [`Lens::then`] composes with another lens (or anything that converts into
/// one) and returns a `Lens`, so composition is closed in the family and a
/// composite still supports [`Lens::transform`].
///
/// Cross-family composition weakens the *outer* optic to the result family and
/// then composes same-family: `Lens ∘ Getter = Getter`
/// (`lens.to_getter().then(getter)`), `Lens ∘ Fold = Fold`,
/// `Lens ∘ Setter = Setter`, and `Lens ∘ Iso` is a `Lens` (an [`Iso`](crate::Iso)
/// converts into every family, so `lens.then(iso)` works). `Lens ∘ Prism` is
/// *not* a `Lens`: the exact join is an affine traversal (at most one focus,
/// `Strong + Choice`), a family this crate does not name, so compose through
/// [`Traversal`] — a deliberate weakening: `lens.to_traversal().then(prism)`.
/// `Traversal` is not "the join" of `Lens` and `Prism`; it is the family that can
/// express the composite. The crate docs carry the full table.
pub struct Lens<S, T, A, B> {
    getter: Arc<dyn Fn(&S) -> A + Send + Sync>,
    setter: Arc<dyn Fn(S, B) -> T + Send + Sync>,
}

/// A simple (monomorphic) lens where `S == T` and `A == B`.
pub type SimpleLens<S, A> = Lens<S, S, A, A>;

// Cloning shares the `Arc`s and must not demand `S: Clone` (or any other bound
// on the type parameters), which is why this is hand-written rather than derived.
impl<S, T, A, B> Clone for Lens<S, T, A, B> {
    fn clone(&self) -> Self {
        Self {
            getter: Arc::clone(&self.getter),
            setter: Arc::clone(&self.setter),
        }
    }
}

impl<S, T, A, B> fmt::Debug for Lens<S, T, A, B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Lens").finish()
    }
}

impl<S, T, A, B> Optic for Lens<S, T, A, B> {}

impl<S, T, A, B> Lens<S, T, A, B> {
    /// Create a lens from a getter and a setter.
    ///
    /// Both callbacks may capture run-time data. No bound is placed on `S`, `T`,
    /// `A` or `B`.
    pub fn new(
        getter: impl Fn(&S) -> A + Send + Sync + 'static,
        setter: impl Fn(S, B) -> T + Send + Sync + 'static,
    ) -> Self {
        Self {
            getter: Arc::new(getter),
            setter: Arc::new(setter),
        }
    }

    /// Assemble a lens from already-shared callbacks (crate-internal).
    pub(crate) fn from_parts(
        getter: Arc<dyn Fn(&S) -> A + Send + Sync>,
        setter: Arc<dyn Fn(S, B) -> T + Send + Sync>,
    ) -> Self {
        Self { getter, setter }
    }

    /// Extract the focus from a source.
    pub fn get(&self, s: &S) -> A {
        (self.getter)(s)
    }

    /// Replace the focus, returning the modified source.
    pub fn set(&self, s: S, b: B) -> T {
        (self.setter)(s, b)
    }

    /// Modify the focus: `over(s, f)` is `set(s, f(get(&s)))`.
    pub fn over(&self, s: S, f: impl FnOnce(A) -> B) -> T {
        let a = (self.getter)(&s);
        (self.setter)(s, f(a))
    }

    /// Compose with an inner optic for a deeper focus, yielding a `Lens`.
    ///
    /// The argument is anything that converts into a `Lens<A, B, X, Y>`: a
    /// `Lens` itself, or an [`Iso`](crate::Iso) (which is a lens with a
    /// source-ignoring setter).
    ///
    /// Cross-family composition follows the doctrine of the crate docs: weaken
    /// the *outer* optic to the result family, then compose same-family.
    /// `Lens ∘ Getter = Getter` (`lens.to_getter().then(getter)`),
    /// `Lens ∘ Fold = Fold`, `Lens ∘ Setter = Setter`, `Lens ∘ Iso = Lens`.
    /// `Lens ∘ Prism` is an affine traversal — a family this crate does not
    /// name — so it weakens deliberately to `Traversal`:
    /// `lens.to_traversal().then(prism)`.
    ///
    /// # Law
    ///
    /// Associativity: `(a.then(b)).then(c)` and `a.then(b.then(c))` agree
    /// observationally (same `get`/`set`/`preview`/`get_all`/`over` on every
    /// input) whenever the components satisfy their laws.
    pub fn then<X, Y, I>(self, inner: I) -> Lens<S, T, X, Y>
    where
        I: Into<Lens<A, B, X, Y>>,
        // A closure stored behind `Arc<dyn Fn … + 'static>` that captures a
        // callback whose signature mentions one of these types needs that type
        // to be `'static`.
        S: 'static,
        T: 'static,
        A: 'static,
        B: 'static,
        X: 'static,
        Y: 'static,
    {
        let inner = inner.into();
        let outer_getter = Arc::clone(&self.getter);
        let setter_outer_getter = self.getter;
        let outer_setter = self.setter;
        let inner_getter = inner.getter;
        let inner_setter = inner.setter;
        Lens {
            getter: Arc::new(move |s: &S| (inner_getter)(&(outer_getter)(s))),
            setter: Arc::new(move |s: S, y: Y| {
                let a = (setter_outer_getter)(&s);
                let b = (inner_setter)(a, y);
                (outer_setter)(s, b)
            }),
        }
    }

    /// Profunctor encoding: transform a `P<A, B>` into a `P<S, T>` via this lens.
    ///
    /// This is the key operation that connects concrete lenses to the profunctor
    /// hierarchy. Given any `Strong` profunctor `P` and a value `pab: P<A, B>`,
    /// `transform` produces `P<S, T>` by:
    ///
    /// 1. `first(pab)` lifts to `P<(A, S), (B, S)>`
    /// 2. `dimap` pre-composes with `s -> (get(s), s)` and post-composes with `(b, s) -> set(s, b)`
    ///
    /// A composed lens supports `transform` like any other lens.
    pub fn transform<P: Strong>(&self, pab: P::P<A, B>) -> P::P<S, T>
    where
        // Required by `Strong::first`'s own bounds.
        A: 'static,
        B: 'static,
        S: 'static,
        // Required by `Profunctor::dimap`'s own bounds on the modified source.
        T: 'static,
    {
        let getter = Arc::clone(&self.getter);
        let setter = Arc::clone(&self.setter);
        let first_pab = P::first::<A, B, S>(pab);
        P::dimap(
            move |s: S| {
                let a = (getter)(&s);
                (a, s)
            },
            move |(b, s): (B, S)| (setter)(s, b),
            first_pab,
        )
    }

    /// Convert to a [`Getter`] (read-only, discards the setter).
    pub fn to_getter(&self) -> Getter<S, A> {
        Getter::from_parts(Arc::clone(&self.getter))
    }

    /// Convert to a [`Setter`] (modify-only).
    pub fn to_setter(&self) -> Setter<S, T, A, B>
    where
        // Required by the `From` edge this delegates to.
        S: 'static,
        T: 'static,
        A: 'static,
        B: 'static,
    {
        Setter::from(self.clone())
    }

    /// Convert to a [`Traversal`] (single-element focus).
    pub fn to_traversal(&self) -> Traversal<S, T, A, B>
    where
        // Required by the `From` edge this delegates to.
        S: 'static,
        T: 'static,
        A: 'static,
        B: 'static,
    {
        Traversal::from(self.clone())
    }

    /// Convert to a [`Fold`] (single-element, read-only).
    pub fn to_fold(&self) -> Fold<S, A>
    where
        // Required by the `From` edge this delegates to.
        S: 'static,
        A: 'static,
    {
        Fold::from(self.clone())
    }
}

impl<S, T, A, B> From<Lens<S, T, A, B>> for Getter<S, A> {
    fn from(lens: Lens<S, T, A, B>) -> Self {
        Getter::from_parts(lens.getter)
    }
}

impl<S, T, A, B> From<Lens<S, T, A, B>> for Setter<S, T, A, B>
where
    // The modifier this builds captures the getter (`&S -> A`) and the setter
    // (`S, B -> T`), so all four types must be `'static`.
    S: 'static,
    T: 'static,
    A: 'static,
    B: 'static,
{
    fn from(lens: Lens<S, T, A, B>) -> Self {
        let getter = lens.getter;
        let setter = lens.setter;
        Setter::from_parts(Arc::new(move |s: S, f: &dyn Fn(A) -> B| {
            let a = (getter)(&s);
            (setter)(s, f(a))
        }))
    }
}

impl<S, T, A, B> From<Lens<S, T, A, B>> for Traversal<S, T, A, B>
where
    // Both closures this builds capture the getter (`&S -> A`) or the setter
    // (`S, B -> T`), so all four types must be `'static`.
    S: 'static,
    T: 'static,
    A: 'static,
    B: 'static,
{
    fn from(lens: Lens<S, T, A, B>) -> Self {
        let vec_getter = Arc::clone(&lens.getter);
        let modify_getter = lens.getter;
        let setter = lens.setter;
        Traversal::from_parts(
            Arc::new(move |s: &S| vec![(vec_getter)(s)]),
            Arc::new(move |s: S, f: &dyn Fn(A) -> B| {
                let a = (modify_getter)(&s);
                (setter)(s, f(a))
            }),
        )
    }
}

impl<S, T, A, B> From<Lens<S, T, A, B>> for Fold<S, A>
where
    // The enumerator this builds captures the getter (`&S -> A`), so `S` and `A`
    // must be `'static`.
    S: 'static,
    A: 'static,
{
    fn from(lens: Lens<S, T, A, B>) -> Self {
        let getter = lens.getter;
        Fold::from_parts(Arc::new(move |s: &S| vec![(getter)(s)]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::iso::{Iso, SimpleIso};
    use crate::prism::Prism;
    use karpal_profunctor::FnP;
    use proptest::prelude::*;

    #[derive(Debug, Clone, PartialEq)]
    struct Person {
        name: String,
        age: u32,
    }

    fn person_name_lens() -> SimpleLens<Person, String> {
        Lens::new(|p: &Person| p.name.clone(), |p, name| Person { name, ..p })
    }

    fn person_age_lens() -> SimpleLens<Person, u32> {
        Lens::new(|p: &Person| p.age, |p, age| Person { age, ..p })
    }

    fn sample_person() -> Person {
        Person {
            name: "Alice".to_string(),
            age: 30,
        }
    }

    #[test]
    fn lens_get() {
        let lens = person_name_lens();
        assert_eq!(lens.get(&sample_person()), "Alice");
    }

    #[test]
    fn lens_set() {
        let lens = person_name_lens();
        let updated = lens.set(sample_person(), "Bob".to_string());
        assert_eq!(updated.name, "Bob");
        assert_eq!(updated.age, 30);
    }

    #[test]
    fn lens_over() {
        let lens = person_age_lens();
        let updated = lens.over(sample_person(), |age| age + 1);
        assert_eq!(updated.age, 31);
        assert_eq!(updated.name, "Alice");
    }

    // Lens laws (unit instances; the properties are below)
    #[test]
    fn law_get_put() {
        let lens = person_name_lens();
        let p = sample_person();
        let result = lens.set(p.clone(), lens.get(&p));
        assert_eq!(result, p);
    }

    #[test]
    fn law_put_get() {
        let lens = person_name_lens();
        let result = lens.set(sample_person(), "Bob".to_string());
        assert_eq!(lens.get(&result), "Bob");
    }

    #[test]
    fn law_put_put() {
        let lens = person_name_lens();
        let p = sample_person();
        let left = lens.set(
            lens.set(p.clone(), "Bob".to_string()),
            "Charlie".to_string(),
        );
        let right = lens.set(p, "Charlie".to_string());
        assert_eq!(left, right);
    }

    // Integration test: run lens through FnP profunctor
    #[test]
    fn lens_transform_fnp() {
        let lens = person_age_lens();
        let increment: Box<dyn Fn(u32) -> u32> = Box::new(|age| age + 1);
        let transform_fn = lens.transform::<FnP>(increment);
        let result = transform_fn(sample_person());
        assert_eq!(result.age, 31);
        assert_eq!(result.name, "Alice");
    }

    #[test]
    fn lens_transform_fnp_name() {
        let lens = person_name_lens();
        let upper: Box<dyn Fn(String) -> String> = Box::new(|s| s.to_uppercase());
        let transform_fn = lens.transform::<FnP>(upper);
        let result = transform_fn(sample_person());
        assert_eq!(result.name, "ALICE");
        assert_eq!(result.age, 30);
    }

    // --- Capturing lens (unit 1's `index_lens` was not a lens: `v[index]`
    // panics out of range, so the getter was not total. A field lens chosen at
    // run time is total for both choices and still captures run-time data.) ---

    #[derive(Debug, Clone, PartialEq)]
    struct Pair {
        a: i32,
        b: i32,
    }

    fn chosen_field_lens(first: bool) -> SimpleLens<Pair, i32> {
        Lens::new(
            move |p: &Pair| if first { p.a } else { p.b },
            move |mut p: Pair, x: i32| {
                if first {
                    p.a = x;
                } else {
                    p.b = x;
                }
                p
            },
        )
    }

    #[test]
    fn lens_captures_runtime_data() {
        let first = chosen_field_lens(true);
        assert_eq!(first.get(&Pair { a: 1, b: 2 }), 1);
        assert_eq!(first.set(Pair { a: 1, b: 2 }, 9), Pair { a: 9, b: 2 });
        assert_eq!(
            first.over(Pair { a: 1, b: 2 }, |x| x * 10),
            Pair { a: 10, b: 2 }
        );

        let second = chosen_field_lens(false);
        assert_eq!(second.get(&Pair { a: 1, b: 2 }), 2);
        assert_eq!(second.set(Pair { a: 1, b: 2 }, 9), Pair { a: 1, b: 9 });
        assert_eq!(
            second.over(Pair { a: 1, b: 2 }, |x| x * 10),
            Pair { a: 1, b: 20 }
        );
    }

    // --- Composition tests ---

    #[derive(Debug, Clone, PartialEq)]
    struct Address {
        street: String,
        city: String,
    }

    #[derive(Debug, Clone, PartialEq)]
    struct Company {
        name: String,
        ceo: Person,
    }

    fn company_ceo_lens() -> SimpleLens<Company, Person> {
        Lens::new(|c: &Company| c.ceo.clone(), |c, ceo| Company { ceo, ..c })
    }

    fn address_city_lens() -> SimpleLens<Address, String> {
        Lens::new(
            |a: &Address| a.city.clone(),
            |a, city| Address { city, ..a },
        )
    }

    fn address_street_lens() -> SimpleLens<Address, String> {
        Lens::new(
            |a: &Address| a.street.clone(),
            |a, street| Address { street, ..a },
        )
    }

    fn sample_company() -> Company {
        Company {
            name: "Acme".to_string(),
            ceo: sample_person(),
        }
    }

    #[test]
    fn composed_get() {
        let lens = company_ceo_lens().then(person_name_lens());
        assert_eq!(lens.get(&sample_company()), "Alice");
    }

    #[test]
    fn composed_set() {
        let lens = company_ceo_lens().then(person_name_lens());
        let updated = lens.set(sample_company(), "Bob".to_string());
        assert_eq!(updated.ceo.name, "Bob");
        assert_eq!(updated.ceo.age, 30);
        assert_eq!(updated.name, "Acme");
    }

    #[test]
    fn composed_over() {
        let lens = company_ceo_lens().then(person_age_lens());
        let updated = lens.over(sample_company(), |age| age + 1);
        assert_eq!(updated.ceo.age, 31);
        assert_eq!(updated.ceo.name, "Alice");
    }

    #[derive(Debug, Clone, PartialEq)]
    struct PersonWithAddr {
        name: String,
        addr: Address,
    }

    #[derive(Debug, Clone, PartialEq)]
    struct Org {
        title: String,
        lead: PersonWithAddr,
    }

    fn org_lead_lens() -> SimpleLens<Org, PersonWithAddr> {
        Lens::new(|o: &Org| o.lead.clone(), |o, lead| Org { lead, ..o })
    }

    fn pwa_addr_lens() -> SimpleLens<PersonWithAddr, Address> {
        Lens::new(
            |p: &PersonWithAddr| p.addr.clone(),
            |p, addr| PersonWithAddr { addr, ..p },
        )
    }

    fn sample_org() -> Org {
        Org {
            title: "R&D".to_string(),
            lead: PersonWithAddr {
                name: "Alice".to_string(),
                addr: Address {
                    street: "123 Main St".to_string(),
                    city: "Springfield".to_string(),
                },
            },
        }
    }

    #[test]
    fn three_deep_get() {
        let lens = org_lead_lens()
            .then(pwa_addr_lens())
            .then(address_city_lens());
        assert_eq!(lens.get(&sample_org()), "Springfield");
    }

    #[test]
    fn three_deep_set() {
        let lens = org_lead_lens()
            .then(pwa_addr_lens())
            .then(address_city_lens());
        let updated = lens.set(sample_org(), "Shelbyville".to_string());
        assert_eq!(updated.lead.addr.city, "Shelbyville");
        assert_eq!(updated.lead.addr.street, "123 Main St");
        assert_eq!(updated.lead.name, "Alice");
    }

    #[test]
    fn three_deep_over() {
        let lens = org_lead_lens()
            .then(pwa_addr_lens())
            .then(address_street_lens());
        let updated = lens.over(sample_org(), |s| s.to_uppercase());
        assert_eq!(updated.lead.addr.street, "123 MAIN ST");
    }

    #[test]
    fn lens_then_is_associative() {
        let a = org_lead_lens();
        let b = pwa_addr_lens();
        let c = address_city_lens();
        let left = a.clone().then(b.clone()).then(c.clone());
        let right = a.then(b.then(c));

        let org = sample_org();
        assert_eq!(left.get(&org), right.get(&org));

        let updated_left = left.set(org.clone(), "Shelbyville".to_string());
        let updated_right = right.set(org, "Shelbyville".to_string());
        assert_eq!(updated_left, updated_right);
    }

    /// Exact: `String ↔ Vec<char>` (the previous inner "iso" here was
    /// `string_bytes_iso`, which unwraps in the backward direction).
    fn chars_iso() -> SimpleIso<String, Vec<char>> {
        Iso::new(
            |s: &String| s.chars().collect(),
            |v: Vec<char>| v.into_iter().collect(),
        )
    }

    #[test]
    fn lens_then_accepts_iso_inner() {
        let lens = person_name_lens().then(chars_iso());
        assert_eq!(lens.get(&sample_person()), vec!['A', 'l', 'i', 'c', 'e']);
        assert_eq!(
            lens.set(sample_person(), vec!['B', 'o', 'b']),
            Person {
                name: "Bob".to_string(),
                age: 30,
            }
        );
    }

    #[test]
    fn cross_family_lens_to_traversal_then_prism() {
        #[derive(Debug, Clone, PartialEq)]
        enum Contact {
            Email(String),
            Phone(u32),
        }

        #[derive(Debug, Clone, PartialEq)]
        struct User {
            name: String,
            contact: Contact,
        }

        let contact_lens = Lens::new(
            |u: &User| u.contact.clone(),
            |u: User, contact| User { contact, ..u },
        );
        let email_prism = Prism::new(
            |c: Contact| match c {
                Contact::Email(e) => Ok(e),
                other => Err(other),
            },
            Contact::Email,
        );

        // `Lens ∘ Prism` is an affine traversal: weaken, then compose.
        let trav = contact_lens.to_traversal().then(email_prism);

        let matched = User {
            name: "a".to_string(),
            contact: Contact::Email("a@b".to_string()),
        };
        assert_eq!(trav.get_all(&matched), vec!["a@b".to_string()]);
        assert_eq!(
            trav.over(matched, |s| s.to_uppercase()).contact,
            Contact::Email("A@B".to_string())
        );

        let unmatched = User {
            name: "a".to_string(),
            contact: Contact::Phone(4),
        };
        assert_eq!(trav.get_all(&unmatched), Vec::<String>::new());
        assert_eq!(
            trav.over(unmatched.clone(), |s| s.to_uppercase()),
            unmatched
        );
    }

    // --- Laws as properties, over the full `u32` range (F12/r1: the previous
    // `0u32..1000` generators never probed a boundary, which is how a setter
    // clamping 1001 → 1000 and one storing `age % 1000` survived) ---

    proptest! {
        #[test]
        fn law_get_put_name(name in "[a-z]{0,12}", age in any::<u32>()) {
            let lens = person_name_lens();
            let p = Person { name, age };
            prop_assert_eq!(lens.set(p.clone(), lens.get(&p)), p);
        }

        #[test]
        fn law_put_get_name(name in "[a-z]{0,12}", age in any::<u32>(), b in "[a-z]{0,12}") {
            let lens = person_name_lens();
            let p = Person { name, age };
            prop_assert_eq!(lens.get(&lens.set(p, b.clone())), b);
        }

        #[test]
        fn law_put_put_name(
            name in "[a-z]{0,12}",
            age in any::<u32>(),
            b1 in "[a-z]{0,12}",
            b2 in "[a-z]{0,12}",
        ) {
            let lens = person_name_lens();
            let p = Person { name, age };
            prop_assert_eq!(lens.set(lens.set(p.clone(), b1), b2.clone()), lens.set(p, b2));
        }

        #[test]
        fn law_get_put_age(name in "[a-z]{0,12}", age in any::<u32>()) {
            let lens = person_age_lens();
            let p = Person { name, age };
            prop_assert_eq!(lens.set(p.clone(), lens.get(&p)), p);
        }

        #[test]
        fn law_put_get_age(name in "[a-z]{0,12}", age in any::<u32>(), b in any::<u32>()) {
            let lens = person_age_lens();
            let p = Person { name, age };
            prop_assert_eq!(lens.get(&lens.set(p, b)), b);
        }

        #[test]
        fn law_put_put_age(
            name in "[a-z]{0,12}",
            age in any::<u32>(),
            b1 in any::<u32>(),
            b2 in any::<u32>(),
        ) {
            let lens = person_age_lens();
            let p = Person { name, age };
            prop_assert_eq!(lens.set(lens.set(p.clone(), b1), b2), lens.set(p, b2));
        }

        // A second, distinct lawful instance: the run-time-chosen field lens.
        #[test]
        fn capturing_lens_satisfies_the_laws(
            first in any::<bool>(),
            a in any::<i32>(),
            b in any::<i32>(),
            x in any::<i32>(),
            y in any::<i32>(),
        ) {
            let lens = chosen_field_lens(first);
            let s = Pair { a, b };
            prop_assert_eq!(lens.set(s.clone(), lens.get(&s)), s.clone()); // GetPut
            prop_assert_eq!(lens.get(&lens.set(s.clone(), x)), x); // PutGet
            prop_assert_eq!(lens.set(lens.set(s.clone(), x), y), lens.set(s, y)); // PutPut
        }

        // Composed lens laws, full `u32` range.
        #[test]
        fn composed_law_get_put(name in "[a-z]{0,12}", co_name in "[a-z]{0,12}", age in any::<u32>()) {
            let lens = company_ceo_lens().then(person_age_lens());
            let c = Company { name: co_name, ceo: Person { name, age } };
            let result = lens.set(c.clone(), lens.get(&c));
            prop_assert_eq!(result, c);
        }

        #[test]
        fn composed_law_put_get(
            name in "[a-z]{0,12}",
            co_name in "[a-z]{0,12}",
            age in any::<u32>(),
            new_age in any::<u32>(),
        ) {
            let lens = company_ceo_lens().then(person_age_lens());
            let c = Company { name: co_name, ceo: Person { name, age } };
            let result = lens.set(c, new_age);
            prop_assert_eq!(lens.get(&result), new_age);
        }

        #[test]
        fn composed_law_put_put(
            name in "[a-z]{0,12}",
            co_name in "[a-z]{0,12}",
            age in any::<u32>(),
            b1 in any::<u32>(),
            b2 in any::<u32>(),
        ) {
            let lens = company_ceo_lens().then(person_age_lens());
            let c = Company { name: co_name, ceo: Person { name, age } };
            let left = lens.set(lens.set(c.clone(), b1), b2);
            let right = lens.set(c, b2);
            prop_assert_eq!(left, right);
        }
    }

    // Profunctor equivalence: outer.transform(inner.transform(f)) matches composed.over
    #[test]
    fn profunctor_composition_equivalence() {
        let outer = company_ceo_lens();
        let inner = person_age_lens();
        let composed = company_ceo_lens().then(person_age_lens());

        let increment: Box<dyn Fn(u32) -> u32> = Box::new(|age| age + 1);
        let transform_fn = outer.transform::<FnP>(inner.transform::<FnP>(increment));

        let c = sample_company();
        let via_profunctor = transform_fn(c.clone());
        let via_composed = composed.over(c, |age| age + 1);
        assert_eq!(via_profunctor, via_composed);
    }

    // --- Exhaustive corner enumeration for a lens over the full `u8` domain ---

    #[derive(Debug, Clone, PartialEq)]
    struct BytePair {
        first: u8,
        second: u8,
    }

    fn first_byte_lens() -> SimpleLens<BytePair, u8> {
        Lens::new(|p: &BytePair| p.first, |p, first| BytePair { first, ..p })
    }

    /// GetPut over all 65 536 sources; PutGet over all 65 536 sources × all 256
    /// replacements (16.7M); PutPut over 256 sources × all 256 first writes ×
    /// all 256 second writes (16.7M).
    #[test]
    fn exhaustive_u8_lens_laws() {
        let lens = first_byte_lens();

        for first in 0..=255u8 {
            for second in 0..=255u8 {
                let s = BytePair { first, second };
                assert_eq!(lens.set(s.clone(), lens.get(&s)), s, "getput at {s:?}");
            }
        }

        for first in 0..=255u8 {
            for second in 0..=255u8 {
                let s = BytePair { first, second };
                for b in 0..=255u8 {
                    assert_eq!(
                        lens.get(&lens.set(s.clone(), b)),
                        b,
                        "putget at {s:?} with {b}"
                    );
                }
            }
        }

        for first in 0..=255u8 {
            let s = BytePair { first, second: 0 };
            for b1 in 0..=255u8 {
                for b2 in 0..=255u8 {
                    assert_eq!(
                        lens.set(lens.set(s.clone(), b1), b2),
                        lens.set(s.clone(), b2),
                        "putput at {s:?} with {b1} then {b2}"
                    );
                }
            }
        }
    }

    // --- Teeth: one violator per lens law ---

    mod law_teeth {
        use super::*;

        #[derive(Debug, Clone, PartialEq)]
        struct Hidden {
            a: i32,
            hidden: i32,
        }

        /// GetPut-only: the setter zeroes a field the getter does not read.
        fn get_put_only_violator() -> SimpleLens<Hidden, i32> {
            Lens::new(|h: &Hidden| h.a, |_h, a| Hidden { a, hidden: 0 })
        }

        #[test]
        fn get_put_violator_is_caught() {
            let lens = get_put_only_violator();
            let s = Hidden { a: 1, hidden: 7 };
            // Law 1 fails whenever the hidden field is non-zero ...
            assert_ne!(lens.set(s.clone(), lens.get(&s)), s);
            for hidden in [1, -1, 7] {
                let h = Hidden { a: 2, hidden };
                assert_ne!(lens.set(h.clone(), lens.get(&h)), h);
            }
            // ... and holds when it is zero (the witness isolates GetPut) ...
            let z = Hidden { a: 2, hidden: 0 };
            assert_eq!(lens.set(z.clone(), lens.get(&z)), z);
            // ... while laws 2 and 3 hold everywhere.
            for a in -3..=3 {
                assert_eq!(lens.get(&lens.set(s.clone(), a)), a);
                for b in -3..=3 {
                    assert_eq!(lens.set(lens.set(s.clone(), a), b), lens.set(s.clone(), b));
                }
            }
        }

        /// PutGet-only: a setter that ignores the replacement. GetPut holds
        /// (`set(s, s) == s`), PutPut holds (`set` always returns the source it
        /// was given), and PutGet fails whenever the replacement differs from
        /// the source. Total on all of `i32`.
        ///
        /// It is chosen because it is the plainest such lens — not because it
        /// is the only shape. What *can* be said needs its hypotheses stated;
        /// `put_get_only_shapes` compiles and law-tests both clauses.
        ///
        /// - Take `S = A`, finite, and a setter that ignores its source,
        ///   `set(s, b) = f(b)`. GetPut says `f ∘ get = id`, so `get` is
        ///   injective and `f` surjective; between two finite sets of the
        ///   *same* size each is then the other's inverse, and PutGet follows.
        ///   So no source-ignoring witness exists on `i32`. Neither hypothesis
        ///   is optional: "simple" means `S = T` and `A = B`, **not** `S = A`,
        ///   and `SimpleLens<bool, u8>` below is a finite simple lens with a
        ///   source-ignoring setter that satisfies GetPut and PutPut and fails
        ///   PutGet.
        /// - A setter that consults its source is not thereby forced to
        ///   discard the replacement. On `i32`, `set(s, b) = (s & 1) | (b &
        ///   !1)` keeps the source's low bit through every write and takes the
        ///   other 31 bits from the latest replacement: total, GetPut and
        ///   PutPut hold, and PutGet fails whenever the parities differ.
        ///
        /// (An earlier comment here asserted a stronger necessity argument for
        /// this witness; both of its clauses were refuted by the two lenses
        /// below — round 4, R4-3. Two earlier witnesses in this slot — a
        /// clamping setter, then a doubles-getter/halves-setter — were not
        /// total on `i32`; rounds 2 and 3.)
        fn put_get_only_violator() -> SimpleLens<i32, i32> {
            Lens::new(|s: &i32| *s, |s: i32, _: i32| s)
        }

        #[test]
        fn put_get_violator_is_caught() {
            let lens = put_get_only_violator();
            // Law 2 fails on any other replacement ...
            assert_ne!(lens.get(&lens.set(5, 101)), 101);
            // ... and holds when the replacement is the source itself:
            assert_eq!(lens.get(&lens.set(5, 5)), 5);
            // Laws 1 and 3 hold on the corners and a range, exactly:
            let mut sources = vec![i32::MIN, i32::MIN + 1, -1, 0, 1, i32::MAX - 1, i32::MAX];
            sources.extend(-100..=100);
            for s in &sources {
                assert_eq!(lens.set(*s, lens.get(s)), *s, "GetPut at {s}");
                for a in &sources {
                    for b in &sources {
                        assert_eq!(
                            lens.set(lens.set(*s, *a), *b),
                            lens.set(*s, *b),
                            "PutPut {s} {a} {b}"
                        );
                    }
                }
            }
        }

        /// The two delimiters of the PutGet-only shape, each compiled and
        /// law-tested: a finite simple lens with a source-ignoring setter that
        /// fails PutGet (`S ≠ A`), and a same-type lens whose setter consults
        /// both arguments yet satisfies PutPut.
        #[test]
        fn put_get_only_shapes() {
            // S = T = bool, A = B = u8: finite, simple, and S != A. The source
            // is not a singleton, so GetPut and PutPut below hold for a reason,
            // not vacuously (a `SimpleLens<(), bool>` would also refute the old
            // claim, but every equation on `()` is true by default). The
            // domain is small enough to check exhaustively.
            let trunc: SimpleLens<bool, u8> =
                Lens::new(|s: &bool| *s as u8, |_: bool, b: u8| (b & 1) == 1);
            for s in [false, true] {
                assert_eq!(trunc.set(s, trunc.get(&s)), s, "GetPut at {s}");
                for a in 0u8..=255 {
                    for b in 0u8..=255 {
                        assert_eq!(
                            trunc.set(trunc.set(s, a), b),
                            trunc.set(s, b),
                            "PutPut {s} {a} {b}"
                        );
                    }
                }
            }
            // ... and PutGet fails for every replacement above 1.
            assert_eq!(trunc.get(&trunc.set(false, 2)), 0);
            for b in 2u8..=255 {
                assert_ne!(trunc.get(&trunc.set(false, b)), b, "PutGet at {b}");
            }

            // S = A = i32: the setter keeps the source's low bit.
            let parity: SimpleLens<i32, i32> =
                Lens::new(|s: &i32| *s, |s: i32, b: i32| (s & 1) | (b & !1));
            let values = [
                i32::MIN,
                i32::MIN + 1,
                -2,
                -1,
                0,
                1,
                2,
                i32::MAX - 1,
                i32::MAX,
            ];
            for s in values {
                assert_eq!(parity.set(s, parity.get(&s)), s, "GetPut at {s}");
                for a in values {
                    for b in values {
                        assert_eq!(
                            parity.set(parity.set(s, a), b),
                            parity.set(s, b),
                            "PutPut {s} {a} {b}"
                        );
                    }
                }
            }
            // PutGet holds exactly when the low bits agree, and fails otherwise.
            assert_eq!(parity.set(1, 2), 3);
            assert_eq!(parity.set(parity.set(1, 2), 4), 5);
            for s in values {
                for a in values {
                    assert_eq!(parity.get(&parity.set(s, a)), (a & !1) | (s & 1));
                    assert_eq!(parity.get(&parity.set(s, a)) == a, s & 1 == a & 1);
                }
            }
        }

        #[derive(Debug, Clone, PartialEq)]
        struct Counted {
            a: i32,
            changes: u32,
        }

        /// PutPut-only: the setter counts *changes* to the focus, wrapping at
        /// the counter's edge so it is total on all of `Counted`. GetPut holds
        /// (an unchanged focus leaves the counter alone) and PutGet holds, but
        /// two writes do not collapse into one.
        ///
        /// (Round 4, R4-4: the counter used checked `+ 1`, so the witness
        /// panicked inside PutGet at `changes: u32::MAX` — not total, for the
        /// third fixture running. The corners are asserted below.)
        fn put_put_only_violator() -> SimpleLens<Counted, i32> {
            Lens::new(
                |c: &Counted| c.a,
                |c, a| Counted {
                    a,
                    changes: if a == c.a {
                        c.changes
                    } else {
                        c.changes.wrapping_add(1)
                    },
                },
            )
        }

        #[test]
        fn put_put_violator_is_caught() {
            let lens = put_put_only_violator();
            let s = Counted { a: 0, changes: 0 };
            // Law 3 fails: two writes leave the counter at 2, one write at 1.
            assert_ne!(lens.set(lens.set(s.clone(), 1), 2), lens.set(s.clone(), 2));
            assert_eq!(
                lens.set(lens.set(s.clone(), 1), 2),
                Counted { a: 2, changes: 2 }
            );
            assert_eq!(lens.set(s.clone(), 2), Counted { a: 2, changes: 1 });
            // Laws 1 and 2 hold -- including at both ends of the counter.
            for changes in [0u32, 1, u32::MAX - 1, u32::MAX] {
                let s = Counted { a: 0, changes };
                assert_eq!(lens.set(s.clone(), lens.get(&s)), s, "GetPut at {changes}");
                for x in [-1, 0, 1] {
                    assert_eq!(lens.get(&lens.set(s.clone(), x)), x, "PutGet {changes} {x}");
                }
                // ... and law 3 still fails there: two changes are not one.
                assert_ne!(lens.set(lens.set(s.clone(), 1), 2), lens.set(s.clone(), 2));
            }
        }
    }

    // --- Scope of the laws (polymorphic instances) ---

    /// The laws are stated per simple instantiation ("Scope" on `Lens`). This
    /// family is a lawful field lens at every *diagonal* instantiation, yet a
    /// write through `u8 -> u16 -> u8` disagrees with the direct `u8 -> u8` write,
    /// because its setter reads the types it is instantiated at. Parametricity is
    /// an obligation on the constructor's caller; the representation does not
    /// enforce it. (Round 2, R2-4.)
    #[test]
    fn scope_diagonal_laws_do_not_pin_mixed_instantiations() {
        use std::any::TypeId;

        fn tagged<A: 'static + Clone, B: 'static>() -> Lens<(A, u8), (B, u8), A, B> {
            Lens::new(
                |s: &(A, u8)| s.0.clone(),
                |s: (A, u8), b: B| {
                    (
                        b,
                        s.1.wrapping_add((TypeId::of::<A>() != TypeId::of::<B>()) as u8),
                    )
                },
            )
        }

        // Every diagonal instance is an ordinary lawful field lens:
        let same: Lens<(u8, u8), (u8, u8), u8, u8> = tagged();
        let s = (7u8, 0u8);
        assert_eq!(same.set(s, same.get(&s)), s); // GetPut
        for b in 0..=255u8 {
            assert_eq!(same.get(&same.set(s, b)), b); // PutGet, exhaustively
        }
        assert_eq!(same.set(same.set(s, 1), 2), same.set(s, 2)); // PutPut

        // The mixed-instantiation writes and the direct write disagree:
        let wide: Lens<(u8, u8), (u16, u8), u8, u16> = tagged::<u8, u16>();
        let narrow: Lens<(u16, u8), (u8, u8), u16, u8> = tagged::<u16, u8>();
        assert_eq!(narrow.set(wide.set(s, 7u16), 7u8), (7, 2));
        assert_eq!(same.set(s, 7), (7, 0));
    }

    // --- Evaluation-count probe (F12) ---

    /// Evaluation-count probe, not a gate: counts the inputs each inline law body below
    /// *evaluates* — not the real law tests (which contain no conditional skips, so
    /// evaluation = assertion today). 100% is expected; a regeneration check, not coverage.
    #[test]
    #[ignore = "measurement probe; run with --ignored --nocapture"]
    fn law_evaluation_count_report() {
        use proptest::test_runner::{Config, TestRunner};
        use std::cell::Cell;

        fn probe<S: Strategy, F>(name: &'static str, strategy: S, law: F)
        where
            F: Fn(S::Value) -> bool,
        {
            let cases = Cell::new(0u32);
            let asserted = Cell::new(0u32);
            let mut runner = TestRunner::new(Config {
                cases: 4096,
                ..Config::default()
            });
            let _ = runner.run(&strategy, |v| {
                cases.set(cases.get() + 1);
                let _held = law(v);
                asserted.set(asserted.get() + 1);
                Ok(())
            });
            let rate = 100.0 * f64::from(asserted.get()) / f64::from(cases.get());
            println!(
                "{name}: {}/{} evaluated = {rate:.1}%",
                asserted.get(),
                cases.get()
            );
        }

        probe(
            "law_get_put_name",
            ("[a-z]{0,12}", any::<u32>()),
            |(name, age): (String, u32)| {
                let lens = person_name_lens();
                let p = Person { name, age };
                lens.set(p.clone(), lens.get(&p)) == p
            },
        );
        probe(
            "law_put_get_age",
            ("[a-z]{0,12}", any::<u32>(), any::<u32>()),
            |(name, age, b): (String, u32, u32)| {
                let lens = person_age_lens();
                lens.get(&lens.set(Person { name, age }, b)) == b
            },
        );
        probe(
            "law_put_put_age",
            ("[a-z]{0,12}", any::<u32>(), any::<u32>(), any::<u32>()),
            |(name, age, b1, b2): (String, u32, u32, u32)| {
                let lens = person_age_lens();
                let p = Person { name, age };
                lens.set(lens.set(p.clone(), b1), b2) == lens.set(p, b2)
            },
        );
        probe(
            "capturing_lens_satisfies_the_laws",
            (any::<bool>(), any::<i32>(), any::<i32>(), any::<i32>()),
            |(first, a, b, x): (bool, i32, i32, i32)| {
                let lens = chosen_field_lens(first);
                let s = Pair { a, b };
                lens.set(s.clone(), lens.get(&s)) == s && lens.get(&lens.set(s, x)) == x
            },
        );
        probe(
            "law_put_get_name",
            ("[a-z]{0,12}", any::<u32>(), "[a-z]{0,12}"),
            |(name, age, b): (String, u32, String)| {
                let lens = person_name_lens();
                lens.get(&lens.set(Person { name, age }, b.clone())) == b
            },
        );
        probe(
            "law_put_put_name",
            ("[a-z]{0,12}", any::<u32>(), "[a-z]{0,12}", "[a-z]{0,12}"),
            |(name, age, b1, b2): (String, u32, String, String)| {
                let lens = person_name_lens();
                let p = Person { name, age };
                lens.set(lens.set(p.clone(), b1), b2.clone()) == lens.set(p, b2)
            },
        );
        probe(
            "law_get_put_age",
            ("[a-z]{0,12}", any::<u32>()),
            |(name, age): (String, u32)| {
                let lens = person_age_lens();
                let p = Person { name, age };
                lens.set(p.clone(), lens.get(&p)) == p
            },
        );
        probe(
            "composed_law_get_put",
            ("[a-z]{0,12}", any::<u32>()),
            |(name, age): (String, u32)| {
                let lens = company_ceo_lens().then(person_age_lens());
                let c = Company {
                    name: "co".to_string(),
                    ceo: Person { name, age },
                };
                lens.set(c.clone(), lens.get(&c)) == c
            },
        );
        probe(
            "composed_law_put_get",
            ("[a-z]{0,12}", any::<u32>(), any::<u32>()),
            |(name, age, b): (String, u32, u32)| {
                let lens = company_ceo_lens().then(person_age_lens());
                let c = Company {
                    name: "co".to_string(),
                    ceo: Person { name, age },
                };
                lens.get(&lens.set(c, b)) == b
            },
        );
        probe(
            "composed_law_put_put",
            ("[a-z]{0,12}", any::<u32>(), any::<u32>(), any::<u32>()),
            |(name, age, b1, b2): (String, u32, u32, u32)| {
                let lens = company_ceo_lens().then(person_age_lens());
                let c = Company {
                    name: "co".to_string(),
                    ceo: Person { name, age },
                };
                lens.set(lens.set(c.clone(), b1), b2) == lens.set(c, b2)
            },
        );
    }
}
