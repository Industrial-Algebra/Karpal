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
    use crate::iso::Iso;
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

    // Lens laws
    // GetPut: set(s, get(s)) == s
    #[test]
    fn law_get_put() {
        let lens = person_name_lens();
        let p = sample_person();
        let result = lens.set(p.clone(), lens.get(&p));
        assert_eq!(result, p);
    }

    // PutGet: get(set(s, b)) == b
    #[test]
    fn law_put_get() {
        let lens = person_name_lens();
        let result = lens.set(sample_person(), "Bob".to_string());
        assert_eq!(lens.get(&result), "Bob");
    }

    // PutPut: set(set(s, b1), b2) == set(s, b2)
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

    // --- Capturing lens ---

    fn index_lens(index: usize) -> SimpleLens<Vec<i32>, i32> {
        Lens::new(
            move |v: &Vec<i32>| v[index],
            move |mut v: Vec<i32>, b: i32| {
                v[index] = b;
                v
            },
        )
    }

    #[test]
    fn lens_captures_runtime_data() {
        let second = index_lens(1);
        assert_eq!(second.get(&vec![1, 2, 3]), 2);
        assert_eq!(second.set(vec![1, 2, 3], 9), vec![1, 9, 3]);
        assert_eq!(second.over(vec![1, 2, 3], |x| x * 10), vec![1, 20, 3]);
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

    // Two-deep composition: Company → ceo → name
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

    // Three-deep: use a PersonWithAddr for a longer chain.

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

    #[test]
    fn lens_then_accepts_iso_inner() {
        fn string_bytes_iso() -> crate::iso::SimpleIso<String, Vec<u8>> {
            Iso::new(
                |s: &String| s.clone().into_bytes(),
                |b: Vec<u8>| String::from_utf8(b).unwrap(),
            )
        }

        let lens = person_name_lens().then(string_bytes_iso());
        assert_eq!(lens.get(&sample_person()), b"Alice".to_vec());
        assert_eq!(
            lens.set(sample_person(), b"Bob".to_vec()),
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

    // Composed lens law tests (proptest)
    // Testing company_ceo().then(person_age()) since age is easy to generate.

    proptest! {
        // GetPut: set(s, get(s)) == s
        #[test]
        fn composed_law_get_put(name in "[a-z]{1,8}", co_name in "[a-z]{1,8}", age in 0u32..1000) {
            let lens = company_ceo_lens().then(person_age_lens());
            let c = Company {
                name: co_name,
                ceo: Person { name, age },
            };
            let result = lens.set(c.clone(), lens.get(&c));
            prop_assert_eq!(result, c);
        }

        // PutGet: get(set(s, b)) == b
        #[test]
        fn composed_law_put_get(name in "[a-z]{1,8}", co_name in "[a-z]{1,8}", age in 0u32..1000, new_age in 0u32..1000) {
            let lens = company_ceo_lens().then(person_age_lens());
            let c = Company {
                name: co_name,
                ceo: Person { name, age },
            };
            let result = lens.set(c, new_age);
            prop_assert_eq!(lens.get(&result), new_age);
        }

        // PutPut: set(set(s, b1), b2) == set(s, b2)
        #[test]
        fn composed_law_put_put(name in "[a-z]{1,8}", co_name in "[a-z]{1,8}", age in 0u32..1000, b1 in 0u32..1000, b2 in 0u32..1000) {
            let lens = company_ceo_lens().then(person_age_lens());
            let c = Company {
                name: co_name,
                ceo: Person { name, age },
            };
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
}
