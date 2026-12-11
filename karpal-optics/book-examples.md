# Runnable examples from the published `karpal-optics` books and READMEs

Verbatim copies of every runnable optics example in the books, the crate
README and the workspace README. An example is a `rust` fence that has not opted out with `ignore` and
that names the crate literally -- `karpal_optics`, or `karpal_std` together
with an optic name -- which is what lets it compile standalone here. Naming
the crate is a convention the books follow, not something the guard can take
for granted: code can reach the crate without writing its name -- by assembling
the identifier inside a macro, or by importing it from another file. No text
rule sees through generated code, so the guard refuses the **tokens** through
which it can be done, wherever it finds them: a metavariable expression
(`$ { … }`), a macro invoked through a metavariable (`$m!(…)`, raw or not; a
name with a non-ASCII character beside it is refused as unreadable),
`include`, a module's `path =` attribute, and an
out-of-line module (`mod x;`), which rustdoc resolves beside this file. Tokens
cannot be split by whitespace or comments, so no spelling escapes. What a
fence uses none of those to obtain, it obtains through a `use` or
`extern crate` path, which names what it reaches, or through a dependency.
Of the dependencies, what is **checked** is that every crate a doctest here
can name without naming this one is a workspace crate that is not a
proc-macro crate and whose sources -- read where each crate's manifest says
its library is -- neither mention this one, nor hold a macro expansion or
metavariable expression (`${`, `$$`) that could assemble its name, nor pull
text from a file the guard does not read (`include!`, a path attribute);
what is **assumed** is the same of the three registry dev-dependency
packages, `proptest`, `pulldown-cmark` and `toml`. This is a convention on the
books, enforced where it can be,
not a parser of Rust.

The guard
(`karpal-optics/tests/book_examples_sync.rs`) finds such fences by walking
`book/src` and `book-ja/src`, and, in a repository checkout, the workspace
`README.md` and every crate README one directory below the repository root
(in a package -- the package marker beside a manifest `cargo package` wrote
-- nothing beside the crate is read); today they are on the optics
reference, the domain-model example, the basic example, the data-transformation
example and the introduction, in both languages, the crate README
(`karpal-optics/README.md`) and the workspace `README.md`. An example that
reaches the optics only through `karpal_std` is refused rather than copied:
this crate's doctests cannot compile that form.
An example whose comments are translated appears once per distinct body, so the
same code can be here twice.

The schematics -- fences that cannot compile standalone, such as struct and
method listings and the cross-family table -- are marked `ignore` in the books
and are deliberately absent here.

`karpal-optics/src/book_examples.rs` includes this file as a doctest source
under `cfg(doctest)`, so `cargo test --doc -p karpal-optics` compiles every one
of them. `karpal-optics/tests/book_examples_sync.rs` derives the inventory from
the pages on every run, in both directions: an optics example added on any
page the guard walks without being copied here fails that test naming it, and
so does a fence left here after its page dropped it or marked it `ignore`. A
README that stops existing is simply no longer walked. A page, a directory or
a README the guard cannot read -- or cannot even classify as present or
absent -- is a failure, never an absence.

Do not edit the blocks by hand. Change the page, then regenerate this file with
`cargo test -p karpal-optics --test book_examples_sync -- --ignored write_the_copy_from_the_pages --nocapture`.

<!-- example 1: README.md line 22 -->

```rust
use karpal_optics::Lens;

struct Sensor { id: u32, reading: f64, unit: String }

let reading = Lens::new(
    |s: &Sensor| s.reading,
    |s, r| Sensor { reading: r, ..s },
);

let raw = Sensor { id: 1, reading: 98.6, unit: "F".into() };

// get — extract the focused field
assert_eq!(reading.get(&raw), 98.6);

// over — apply a transformation (e.g. unit conversion)
let celsius = reading.over(raw, |f| (f - 32.0) * 5.0 / 9.0);
assert!((celsius.reading - 37.0).abs() < 0.01);
```

<!-- example 2: README.md line 47 -->

```rust
use karpal_optics::{Lens, SimpleLens};

#[derive(Clone, Debug, PartialEq)]
struct Reading { probe_a: i32, probe_b: i32 }

/// A lens on whichever probe the caller selects at run time.
fn probe(first: bool) -> SimpleLens<Reading, i32> {
    Lens::new(
        move |r: &Reading| if first { r.probe_a } else { r.probe_b },
        move |mut r: Reading, value| {
            if first { r.probe_a = value } else { r.probe_b = value }
            r
        },
    )
}

let r = Reading { probe_a: 1, probe_b: 22 };
assert_eq!(probe(true).set(r.clone(), 9), Reading { probe_a: 9, probe_b: 22 });
assert_eq!(probe(false).over(r, |c| c * 2), Reading { probe_a: 1, probe_b: 44 });
```

<!-- example 3: README.md line 84 -->

```rust
use karpal_optics::Lens;
use karpal_profunctor::FnP;

struct Sensor { id: u32, reading: f64, unit: String }

let reading = Lens::new(
    |s: &Sensor| s.reading,
    |s, r| Sensor { reading: r, ..s },
);

// Build a reusable calibration pipeline — it's just a Box<dyn Fn>
let calibrate: Box<dyn Fn(f64) -> f64> = Box::new(|r| r * 1.02 + 0.5);
let calibrate_sensor = reading.transform::<FnP>(calibrate);

// Apply it anywhere — the function carries "which field" knowledge
let s1 = Sensor { id: 1, reading: 100.0, unit: "C".into() };
let s2 = Sensor { id: 2, reading: 200.0, unit: "C".into() };
assert!((calibrate_sensor(s1).reading - 102.5).abs() < 0.001);
assert!((calibrate_sensor(s2).reading - 204.5).abs() < 0.001);

// You can build multiple transforms from the same lens
let clamp: Box<dyn Fn(f64) -> f64> = Box::new(|r| r.clamp(0.0, 100.0));
let clamp_sensor = reading.transform::<FnP>(clamp);

let out_of_range = Sensor { id: 3, reading: 999.0, unit: "C".into() };
assert_eq!(clamp_sensor(out_of_range).reading, 100.0);
```

<!-- example 4: README.md line 131 -->

```rust
use karpal_optics::Lens;

#[derive(Clone)]
struct Company { name: String, ceo: Person }
#[derive(Clone)]
struct Person  { name: String, age: u32 }

let ceo = Lens::new(
    |c: &Company| c.ceo.clone(),
    |c, ceo| Company { ceo, ..c },
);
let name = Lens::new(
    |p: &Person| p.name.clone(),
    |p, name| Person { name, ..p },
);

let ceo_name = ceo.then(name);

let co = Company {
    name: "Acme".into(),
    ceo: Person { name: "Alice".into(), age: 30 },
};
assert_eq!(ceo_name.get(&co), "Alice");
let updated = ceo_name.set(co, "Bob".into());
assert_eq!(updated.ceo.name, "Bob");
```

<!-- example 5: README.md line 168 -->

```rust
use karpal_optics::Prism;

#[derive(Debug, Clone, PartialEq)]
enum Shape {
    Circle(f64),
    Rectangle(f64, f64),
}

let circle = Prism::new(
    |s| match s {
        Shape::Circle(r) => Ok(r),
        Shape::Rectangle(w, h) => Err(Shape::Rectangle(w, h)),
    },
    Shape::Circle,
);

// preview — extract if variant matches
assert_eq!(circle.preview(&Shape::Circle(5.0)), Some(5.0));
assert_eq!(circle.preview(&Shape::Rectangle(3.0, 4.0)), None);

// over — modify if matched, pass through otherwise
let doubled = circle.over(Shape::Circle(5.0), |r| r * 2.0);
assert_eq!(doubled, Shape::Circle(10.0));

let rect = Shape::Rectangle(3.0, 4.0);
assert_eq!(circle.over(rect.clone(), |r| r * 2.0), rect);

// review — construct the variant
assert_eq!(circle.review(7.0), Shape::Circle(7.0));
```

<!-- example 6: README.md line 204 -->

```rust
use karpal_optics::Prism;
use karpal_profunctor::FnP;

#[derive(Debug, Clone, PartialEq)]
enum Shape {
    Circle(f64),
    Rectangle(f64, f64),
}

let circle = Prism::new(
    |s| match s {
        Shape::Circle(r) => Ok(r),
        Shape::Rectangle(w, h) => Err(Shape::Rectangle(w, h)),
    },
    Shape::Circle,
);

let double: Box<dyn Fn(f64) -> f64> = Box::new(|r| r * 2.0);
let double_circle = circle.transform::<FnP>(double);
assert_eq!(double_circle(Shape::Circle(5.0)), Shape::Circle(10.0));
```

<!-- example 7: book/src/reference/optics.md line 114 -->

```rust
use karpal_optics::Iso;

// `String` <-> `Vec<char>`: a string *is* its sequence of characters, so this
// is a genuine isomorphism, and both of its laws are exact equalities.
let chars: Iso<String, String, Vec<char>, Vec<char>> = Iso::new(
    |s: &String| s.chars().collect::<Vec<char>>(),    // forward: String -> chars
    |v: Vec<char>| v.into_iter().collect::<String>(), // backward: chars -> String
);

assert_eq!(chars.get(&"karpal".to_string()), vec!['k', 'a', 'r', 'p', 'a', 'l']);
assert_eq!(chars.review(vec!['i', 's', 'o']), "iso");

// `set` ignores the source: the focus determines the result completely.
assert_eq!(chars.set("anything".to_string(), vec!['n', 'e', 'w']), "new");

// `over` modifies the focus in the other representation.
assert_eq!(chars.over("ab".to_string(), |mut v| { v.push('c'); v }), "abc");

// An iso converts into every other family. As a lens it is a lens whose setter
// ignores the source; as a prism it is a prism that always matches.
let lens = chars.to_lens();
assert_eq!(lens.get(&"karpal".to_string()), vec!['k', 'a', 'r', 'p', 'a', 'l']);
let prism = chars.to_prism();
assert_eq!(prism.preview(&"karpal".to_string()), Some(vec!['k', 'a', 'r', 'p', 'a', 'l']));
```

<!-- example 8: book/src/reference/optics.md line 229 -->

```rust
use karpal_optics::{Lens, SimpleLens};
use karpal_profunctor::FnP;

#[derive(Debug, Clone, PartialEq)]
struct Person {
    name: String,
    age: u32,
}

let age_lens: SimpleLens<Person, u32> = Lens::new(
    |p: &Person| p.age,
    |p, age| Person { age, ..p },
);

let alice = Person { name: "Alice".into(), age: 30 };

assert_eq!(age_lens.get(&alice), 30);
assert_eq!(age_lens.set(alice.clone(), 31).age, 31);
assert_eq!(age_lens.over(alice.clone(), |a| a + 1).age, 31);

// `transform` lifts an `A -> B` function into a reusable `S -> T` one.
let increment: Box<dyn Fn(u32) -> u32> = Box::new(|age| age + 1);
let birthday = age_lens.transform::<FnP>(increment);
assert_eq!(birthday(alice).age, 31);
```

<!-- example 9: book/src/reference/optics.md line 335 -->

```rust
use karpal_optics::{Prism, SimplePrism};

#[derive(Debug, Clone, PartialEq)]
enum Shape {
    Circle(f64),
    Rectangle(f64, f64),
}

// The matcher returns the source itself as the residual on a miss (law 3).
let circle: SimplePrism<Shape, f64> = Prism::new(
    |s| match s {
        Shape::Circle(r) => Ok(r),
        other => Err(other),
    },
    Shape::Circle,
);

// preview -- extract if the variant matches
assert_eq!(circle.preview(&Shape::Circle(5.0)), Some(5.0));
assert_eq!(circle.preview(&Shape::Rectangle(3.0, 4.0)), None);

// review -- construct the variant
assert_eq!(circle.review(10.0), Shape::Circle(10.0));

// set / over -- replace or modify the focus if it matched, pass through if not
assert_eq!(circle.set(Shape::Circle(5.0), 10.0), Shape::Circle(10.0));
assert_eq!(
    circle.set(Shape::Rectangle(3.0, 4.0), 10.0),
    Shape::Rectangle(3.0, 4.0),
);
assert_eq!(
    circle.over(Shape::Circle(5.0), |r| r * 2.0),
    Shape::Circle(10.0),
);
```

<!-- example 10: book/src/reference/optics.md line 454 -->

```rust
use karpal_optics::{SimpleTraversal, Traversal};
use karpal_profunctor::{FnP, ForgetF};

// Traverse all elements of a Vec
let each: SimpleTraversal<Vec<i32>, i32> = Traversal::new(
    |v: &Vec<i32>| v.clone(),
    |v: Vec<i32>, f: &dyn Fn(i32) -> i32| v.into_iter().map(f).collect(),
);

assert_eq!(each.get_all(&vec![1, 2, 3]), vec![1, 2, 3]);
assert_eq!(each.over(vec![1, 2, 3], |x| x * 10), vec![10, 20, 30]);
assert_eq!(each.set(vec![1, 2, 3], 0), vec![0, 0, 0]);

// FnP interprets the traversal as an update: apply the function to every focus.
let double: Box<dyn Fn(i32) -> i32> = Box::new(|x| x * 2);
assert_eq!(each.transform::<FnP>(double)(vec![1, 2, 3]), vec![2, 4, 6]);

// ForgetF interprets the same traversal as a read: summaries, no update.
let to_str: Box<dyn Fn(i32) -> String> = Box::new(|x| x.to_string());
assert_eq!(each.transform::<ForgetF<String>>(to_str)(vec![1, 2, 3]), "123");
```

<!-- example 11: book/src/reference/optics.md line 526 -->

```rust
use karpal_optics::{Lens, SimpleLens};

#[derive(Debug, Clone, PartialEq)]
struct Counter {
    value: i32,
}

let value: SimpleLens<Counter, i32> = Lens::new(
    |c: &Counter| c.value,
    |c, value| Counter { value, ..c },
);

// A lens converts into a setter...
let setter = value.to_setter();
assert_eq!(setter.over(Counter { value: 1 }, |v| v + 41).value, 42);
assert_eq!(setter.set(Counter { value: 1 }, 7).value, 7);

// ...and `then` stays in the family: a setter of setters is a setter.
let first: SimpleLens<(Counter, Counter), Counter> = Lens::new(
    |p: &(Counter, Counter)| p.0.clone(),
    |p, c| (c, p.1),
);
let both = first.to_setter().then(value.to_setter());
assert_eq!(
    both.over((Counter { value: 1 }, Counter { value: 2 }), |v| v * 10),
    (Counter { value: 10 }, Counter { value: 2 }),
);
```

<!-- example 12: book/src/reference/optics.md line 610 -->

```rust
use karpal_optics::Fold;

let fold = Fold::new(|v: &Vec<i32>| v.clone());
assert_eq!(fold.get_all(&vec![1, 2, 3]), vec![1, 2, 3]);

// fold_map: i32's Monoid is additive
let sum: i32 = fold.fold_map(&vec![1, 2, 3], |x| x);
assert_eq!(sum, 6);

// fold_map: String's Monoid is concatenation
let s: String = fold.fold_map(&vec![1, 2, 3], |x| x.to_string());
assert_eq!(s, "123");

// Derived queries
assert!(fold.any(&vec![1, 2, 3], |x| *x > 2));
assert!(fold.all(&vec![1, 2, 3], |x| *x > 0));
assert_eq!(fold.find(&vec![1, 2, 3], |x| *x > 1), Some(2));
assert_eq!(fold.length(&vec![1, 2, 3]), 3);

// `then` composes folds: a fold of vectors, flattened, is a fold.
let nested = Fold::new(|v: &Vec<Vec<i32>>| v.clone());
let flat = nested.then(fold);
assert_eq!(flat.get_all(&vec![vec![1, 2], vec![3]]), vec![1, 2, 3]);
```

<!-- example 13: book/src/reference/optics.md line 673 -->

```rust
use karpal_optics::{Getter, Lens, SimpleLens};

#[derive(Debug, Clone, PartialEq)]
struct Config {
    host: String,
    port: u16,
}

let host: SimpleLens<Config, String> = Lens::new(
    |c: &Config| c.host.clone(),
    |c, host| Config { host, ..c },
);

// A getter reads without being able to write.
let getter = host.to_getter();
let cfg = Config { host: "localhost".into(), port: 8080 };
assert_eq!(getter.get(&cfg), "localhost");

// Getters compose with getters: a getter of getters is a getter.
let len: Getter<String, usize> = Getter::new(|s: &String| s.len());
assert_eq!(host.to_getter().then(len).get(&cfg), 9);
```

<!-- example 14: book/src/reference/optics.md line 733 -->

```rust
use karpal_optics::{Prism, Review, SimplePrism};

#[derive(Debug, Clone, PartialEq)]
enum Event {
    Click(i32),
    Scroll(i32, i32),
}

let click: SimplePrism<Event, i32> = Prism::new(
    |e| match e {
        Event::Click(x) => Ok(x),
        other => Err(other),
    },
    Event::Click,
);

// A prism converts into a review: construction, no matching.
let review: Review<Event, i32> = click.to_review();
assert_eq!(review.review(3), Event::Click(3));

// Reviews compose with reviews: the inner build runs first. The builder must be
// total -- `char as i32` is the code point, defined for every `char`.
let code: Review<i32, char> = Review::new(|c: char| c as i32);
assert_eq!(click.to_review().then(code).review('A'), Event::Click(65));
```

<!-- example 15: book/src/reference/optics.md line 796 -->

```rust
use karpal_optics::{Lens, SimpleLens};

#[derive(Debug, Clone, PartialEq)]
struct Address {
    street: String,
    city: String,
}

#[derive(Debug, Clone, PartialEq)]
struct Customer {
    name: String,
    address: Address,
}

#[derive(Debug, Clone, PartialEq)]
struct Order {
    id: u32,
    customer: Customer,
}

let customer: SimpleLens<Order, Customer> = Lens::new(
    |o: &Order| o.customer.clone(),
    |o, customer| Order { customer, ..o },
);
let address: SimpleLens<Customer, Address> = Lens::new(
    |c: &Customer| c.address.clone(),
    |c, address| Customer { address, ..c },
);
let city: SimpleLens<Address, String> = Lens::new(
    |a: &Address| a.city.clone(),
    |a, city| Address { city, ..a },
);

// The composite is a `Lens`, so the annotation is the plain alias.
let order_city: SimpleLens<Order, String> = customer.then(address).then(city);

let order = Order {
    id: 1,
    customer: Customer {
        name: "Alice".into(),
        address: Address {
            street: "1 Main St".into(),
            city: "Springfield".into(),
        },
    },
};

assert_eq!(order_city.get(&order), "Springfield");
assert_eq!(
    order_city.set(order.clone(), "Shelbyville".into()).customer.address.city,
    "Shelbyville",
);
assert_eq!(
    order_city.over(order, |c| c.to_uppercase()).customer.address.city,
    "SPRINGFIELD",
);
```

<!-- example 16: book/src/reference/optics.md line 857 -->

```rust
use karpal_optics::{Lens, Prism, SimpleLens, SimplePrism};

#[derive(Debug, Clone, PartialEq)]
struct Frame {
    body: Body,
}

#[derive(Debug, Clone, PartialEq)]
enum Body {
    Text(String),
    Bytes(Vec<u8>),
}

let body: SimpleLens<Frame, Body> = Lens::new(
    |f: &Frame| f.body.clone(),
    |f, body| Frame { body },
);

let text: SimplePrism<Body, String> = Prism::new(
    |b| match b {
        Body::Text(s) => Ok(s),
        other => Err(other),
    },
    Body::Text,
);

// `Lens ∘ Prism` is an affine traversal, which this crate does not name: weaken
// the outer optic to `Traversal` and compose there.
let body_text = body.to_traversal().then(text);

let matched = Frame { body: Body::Text("hello".into()) };
let unmatched = Frame { body: Body::Bytes(vec![1, 2, 3]) };

// Match: one focus out, one focus updated.
assert_eq!(body_text.get_all(&matched), vec!["hello".to_string()]);
assert_eq!(
    body_text.over(matched, |s| s.to_uppercase()).body,
    Body::Text("HELLO".into()),
);

// Non-match: no focus, and the source passes through unchanged (law 3).
assert_eq!(body_text.get_all(&unmatched), Vec::<String>::new());
assert_eq!(body_text.over(unmatched.clone(), |s| s.to_uppercase()), unmatched);
```

<!-- example 17: book/src/examples/domain-model-optics.md line 61 -->

```rust
use karpal_optics::{Lens, SimpleLens};

# #[derive(Clone)] struct Address { street: String, city: String, zip: String }
# #[derive(Clone)] struct Customer { name: String, address: Address }
# #[derive(Clone)] struct Order { id: u32, customer: Customer }

fn customer_lens() -> SimpleLens<Order, Customer> {
    Lens::new(
        |o: &Order| o.customer.clone(),
        |o, customer| Order { customer, ..o },
    )
}

fn address_lens() -> SimpleLens<Customer, Address> {
    Lens::new(
        |c: &Customer| c.address.clone(),
        |c, address| Customer { address, ..c },
    )
}

fn city_lens() -> SimpleLens<Address, String> {
    Lens::new(
        |a: &Address| a.city.clone(),
        |a, city| Address { city, ..a },
    )
}
```

<!-- example 18: book/src/examples/domain-model-optics.md line 96 -->

```rust
use karpal_optics::{Lens, SimpleLens};

# #[derive(Clone)] struct Address { street: String, city: String, zip: String }
# #[derive(Clone)] struct Customer { name: String, address: Address }
# #[derive(Clone)] struct Order { id: u32, customer: Customer }
# fn customer_lens() -> SimpleLens<Order, Customer> {
#     Lens::new(|o: &Order| o.customer.clone(), |o, customer| Order { customer, ..o })
# }
# fn address_lens() -> SimpleLens<Customer, Address> {
#     Lens::new(|c: &Customer| c.address.clone(), |c, address| Customer { address, ..c })
# }
# fn city_lens() -> SimpleLens<Address, String> {
#     Lens::new(|a: &Address| a.city.clone(), |a, city| Address { city, ..a })
# }
# fn zip_lens() -> SimpleLens<Address, String> {
#     Lens::new(|a: &Address| a.zip.clone(), |a, zip| Address { zip, ..a })
# }
# let order = Order {
#     id: 1001,
#     customer: Customer {
#         name: "Alice Smith".into(),
#         address: Address {
#             street: "123 Main St".into(),
#             city: "Springfield".into(),
#             zip: "62701".into(),
#         },
#     },
# };

let order_city = customer_lens().then(address_lens()).then(city_lens());
let order_zip  = customer_lens().then(address_lens()).then(zip_lens());

// Deep get
println!("Order city: {}", order_city.get(&order));
println!("Order zip:  {}", order_zip.get(&order));

// Deep set (returns a new Order, original unchanged)
let updated = order_city.set(order.clone(), "Shelbyville".into());

// Deep over (apply a function to the focused value)
let uppercased = order_city.over(order.clone(), |c| c.to_uppercase());
```

<!-- example 19: book/src/examples/domain-model-optics.md line 146 -->

```rust
use karpal_optics::{Lens, SimpleLens};
use karpal_profunctor::FnP;

# #[derive(Clone)] struct Address { street: String, city: String, zip: String }
# fn city_lens() -> SimpleLens<Address, String> {
#     Lens::new(|a: &Address| a.city.clone(), |a, city| Address { city, ..a })
# }

let normalize_city: Box<dyn Fn(String) -> String> =
    Box::new(|c| c.trim().to_uppercase());
let normalize_order_city = city_lens().transform::<FnP>(normalize_city);

let addr = Address {
    street: "456 Oak Ave".into(),
    city: "  new york  ".into(),
    zip: "10001".into(),
};
let normalized = normalize_order_city(addr);
// normalized.city == "NEW YORK"
```

<!-- example 20: book/src/examples/domain-model-optics.md line 174 -->

```rust
use karpal_optics::{Prism, SimplePrism};

# #[derive(Clone)] enum Payment {
#     CreditCard { last4: String, exp: String },
#     BankTransfer { iban: String },
#     Wallet { provider: String, balance_cents: i64 },
# }

fn credit_card_prism() -> SimplePrism<Payment, (String, String)> {
    Prism::new(
        |p| match p {
            Payment::CreditCard { last4, exp } => Ok((last4, exp)),
            other => Err(other),
        },
        |(last4, exp)| Payment::CreditCard { last4, exp },
    )
}

fn wallet_prism() -> SimplePrism<Payment, (String, i64)> {
    Prism::new(
        |p| match p {
            Payment::Wallet { provider, balance_cents } => Ok((provider, balance_cents)),
            other => Err(other),
        },
        |(provider, balance_cents)| Payment::Wallet { provider, balance_cents },
    )
}

fn bank_transfer_prism() -> SimplePrism<Payment, String> {
    Prism::new(
        |p| match p {
            Payment::BankTransfer { iban } => Ok(iban),
            other => Err(other),
        },
        |iban| Payment::BankTransfer { iban },
    )
}
```

<!-- example 21: book/src/examples/domain-model-optics.md line 224 -->

```rust
use karpal_optics::{Prism, SimplePrism};

# #[derive(Clone)] enum Payment {
#     CreditCard { last4: String, exp: String },
#     BankTransfer { iban: String },
#     Wallet { provider: String, balance_cents: i64 },
# }
# struct Order { payment: Payment }
# fn credit_card_prism() -> SimplePrism<Payment, (String, String)> {
#     Prism::new(
#         |p| match p {
#             Payment::CreditCard { last4, exp } => Ok((last4, exp)),
#             other => Err(other),
#         },
#         |(last4, exp)| Payment::CreditCard { last4, exp },
#     )
# }
# fn wallet_prism() -> SimplePrism<Payment, (String, i64)> {
#     Prism::new(
#         |p| match p {
#             Payment::Wallet { provider, balance_cents } => Ok((provider, balance_cents)),
#             other => Err(other),
#         },
#         |(provider, balance_cents)| Payment::Wallet { provider, balance_cents },
#     )
# }
# let order = Order {
#     payment: Payment::CreditCard { last4: "4242".into(), exp: "12/25".into() },
# };

let cc = credit_card_prism();
let wallet = wallet_prism();

// preview: extract if matched
cc.preview(&order.payment);      // Some(("4242", "12/25"))
wallet.preview(&order.payment);  // None (order pays by credit card)

// review: construct a variant
let new_payment = wallet.review(("PayPal".into(), 5000));
// Payment::Wallet { provider: "PayPal", balance_cents: 5000 }

// over: modify only if matched
let updated_payment = cc.over(order.payment.clone(), |(last4, _exp)| {
    (last4, "01/28".into())
});
// Updates the expiry; leaves other fields intact

// over on non-matching variant: passes through unchanged
let unchanged = wallet.over(order.payment.clone(), |(prov, bal)| {
    (prov, bal + 1000)
});
// Still CreditCard — wallet.over is a no-op here
```

<!-- example 22: book/src/examples/domain-model-optics.md line 283 -->

```rust
use karpal_optics::{Prism, SimplePrism};
use karpal_profunctor::FnP;

# #[derive(Clone)] enum Payment {
#     CreditCard { last4: String, exp: String },
#     BankTransfer { iban: String },
#     Wallet { provider: String, balance_cents: i64 },
# }
# struct Order { payment: Payment }
# fn wallet_prism() -> SimplePrism<Payment, (String, i64)> {
#     Prism::new(
#         |p| match p {
#             Payment::Wallet { provider, balance_cents } => Ok((provider, balance_cents)),
#             other => Err(other),
#         },
#         |(provider, balance_cents)| Payment::Wallet { provider, balance_cents },
#     )
# }
# let order = Order {
#     payment: Payment::CreditCard { last4: "4242".into(), exp: "12/25".into() },
# };

let add_balance: Box<dyn Fn((String, i64)) -> (String, i64)> =
    Box::new(|(prov, bal)| (prov, bal + 2500));
let add_wallet_balance = wallet_prism().transform::<FnP>(add_balance);

let wallet_payment = Payment::Wallet {
    provider: "PayPal".into(),
    balance_cents: 10000,
};
let topped_up = add_wallet_balance(wallet_payment);
// Payment::Wallet { provider: "PayPal", balance_cents: 12500 }

// Apply to a non-wallet payment — passes through unchanged
let still_cc = add_wallet_balance(order.payment.clone());
// Still CreditCard { last4: "4242", exp: "12/25" }
```

<!-- example 23: book/src/examples/domain-model-optics.md line 326 -->

```rust
use karpal_optics::{Lens, Prism, SimpleLens, SimplePrism};

# #[derive(Clone)] struct Address { street: String, city: String, zip: String }
# #[derive(Clone)] struct Customer { name: String, address: Address }
# #[derive(Clone)] enum Payment {
#     CreditCard { last4: String, exp: String },
#     BankTransfer { iban: String },
#     Wallet { provider: String, balance_cents: i64 },
# }
# #[derive(Clone)] struct Order { id: u32, customer: Customer, payment: Payment }
# fn customer_lens() -> SimpleLens<Order, Customer> {
#     Lens::new(|o: &Order| o.customer.clone(), |o, customer| Order { customer, ..o })
# }
# fn address_lens() -> SimpleLens<Customer, Address> {
#     Lens::new(|c: &Customer| c.address.clone(), |c, address| Customer { address, ..c })
# }
# fn city_lens() -> SimpleLens<Address, String> {
#     Lens::new(|a: &Address| a.city.clone(), |a, city| Address { city, ..a })
# }
# fn name_lens() -> SimpleLens<Customer, String> {
#     Lens::new(|c: &Customer| c.name.clone(), |c, name| Customer { name, ..c })
# }
# fn bank_transfer_prism() -> SimplePrism<Payment, String> {
#     Prism::new(
#         |p| match p {
#             Payment::BankTransfer { iban } => Ok(iban),
#             other => Err(other),
#         },
#         |iban| Payment::BankTransfer { iban },
#     )
# }
# let orders = vec![Order {
#     id: 1001,
#     customer: Customer {
#         name: "Alice Smith".into(),
#         address: Address {
#             street: "123 Main St".into(),
#             city: "Springfield".into(),
#             zip: "62701".into(),
#         },
#     },
#     payment: Payment::CreditCard { last4: "4242".into(), exp: "12/25".into() },
# }];

let order_city_lens = customer_lens().then(address_lens()).then(city_lens());

for o in &orders {
    let city = order_city_lens.get(o);
    let name = name_lens().get(&o.customer);
    let payment_type = match &o.payment {
        Payment::CreditCard { .. } => "CC",
        Payment::BankTransfer { .. } => "Bank",
        Payment::Wallet { .. } => "Wallet",
    };
    println!("Order #{}: {} ({}, pays via {})", o.id, city, name, payment_type);
}

// Extract all bank IBANs using a prism
let bank = bank_transfer_prism();
for o in &orders {
    if let Some(iban) = bank.preview(&o.payment) {
        println!("Order #{}: {}", o.id, iban);
    }
}
```

<!-- example 24: book/src/examples/basic.md line 34 -->

```rust
use karpal_optics::{Lens, Prism, SimpleLens, SimplePrism};

// Lens: focus on a field
struct User { name: String, age: u32 }
let name_lens: SimpleLens<User, String> =
    Lens::new(|u: &User| u.name.clone(), |u: User, n: String| User { name: n, ..u });
let user = User { name: "Alice".into(), age: 30 };
let renamed = name_lens.set(user, "Bob".into());
assert_eq!(renamed.name, "Bob");

// Prism: focus on a variant. The matcher returns the source itself as the
// residual on a miss (prism law 3), so a non-match passes through unchanged.
let some_prism: SimplePrism<Option<i32>, i32> =
    Prism::new(|o: Option<i32>| o.ok_or(None), Some);
assert_eq!(some_prism.preview(&Some(3)), Some(3));
assert_eq!(some_prism.preview(&None), None);
```

<!-- example 25: book/src/examples/data-transformation.md line 105 -->

```rust
use karpal_optics::{Lens, SimpleLens};

# #[derive(Clone)] struct Transaction {
#     id: u32,
#     name: String,
#     amount_cents: i64,
#     category: String,
# }

fn amount_lens() -> SimpleLens<Transaction, i64> {
    Lens::new(
        |t: &Transaction| t.amount_cents,
        |t, amount_cents| Transaction {
            amount_cents,
            ..t
        },
    )
}

fn name_lens() -> SimpleLens<Transaction, String> {
    Lens::new(
        |t: &Transaction| t.name.clone(),
        |t, name| Transaction { name, ..t },
    )
}
```

<!-- example 26: book/src/introduction.md line 39 -->

```rust
use karpal_optics::{Lens, SimpleLens};

#[derive(Clone)]
struct Address { street: String, city: String }
#[derive(Clone)]
struct Company { name: String, hq: Address }

let hq: SimpleLens<Company, Address> = Lens::new(
    |c: &Company| c.hq.clone(),
    |c, hq| Company { hq, ..c },
);
let street: SimpleLens<Address, String> = Lens::new(
    |a: &Address| a.street.clone(),
    |a, street| Address { street, ..a },
);

// compose: a Company lens focusing on the street, two levels deep
let hq_street: SimpleLens<Company, String> = hq.then(street);

let co = Company { name: "Acme".into(), hq: Address { street: "1 Main St".into(), city: "Springfield".into() } };
let updated = hq_street.over(co, |s| format!("{s} (HQ)"));
// the lens changed the street and nothing else
assert_eq!(updated.hq.street, "1 Main St (HQ)");
assert_eq!(updated.hq.city, "Springfield");
```

<!-- example 27: book-ja/src/examples/domain-model-optics.md line 96 -->

```rust
use karpal_optics::{Lens, SimpleLens};

# #[derive(Clone)] struct Address { street: String, city: String, zip: String }
# #[derive(Clone)] struct Customer { name: String, address: Address }
# #[derive(Clone)] struct Order { id: u32, customer: Customer }
# fn customer_lens() -> SimpleLens<Order, Customer> {
#     Lens::new(|o: &Order| o.customer.clone(), |o, customer| Order { customer, ..o })
# }
# fn address_lens() -> SimpleLens<Customer, Address> {
#     Lens::new(|c: &Customer| c.address.clone(), |c, address| Customer { address, ..c })
# }
# fn city_lens() -> SimpleLens<Address, String> {
#     Lens::new(|a: &Address| a.city.clone(), |a, city| Address { city, ..a })
# }
# fn zip_lens() -> SimpleLens<Address, String> {
#     Lens::new(|a: &Address| a.zip.clone(), |a, zip| Address { zip, ..a })
# }
# let order = Order {
#     id: 1001,
#     customer: Customer {
#         name: "Alice Smith".into(),
#         address: Address {
#             street: "123 Main St".into(),
#             city: "Springfield".into(),
#             zip: "62701".into(),
#         },
#     },
# };

let order_city = customer_lens().then(address_lens()).then(city_lens());
let order_zip  = customer_lens().then(address_lens()).then(zip_lens());

// 深い取得
println!("Order city: {}", order_city.get(&order));
println!("Order zip:  {}", order_zip.get(&order));

// 深い設定 (新しい Order を返す、元は変更なし)
let updated = order_city.set(order.clone(), "Shelbyville".into());

// 深い over (焦点の値に関数を適用)
let uppercased = order_city.over(order.clone(), |c| c.to_uppercase());
```

<!-- example 28: book-ja/src/examples/domain-model-optics.md line 222 -->

```rust
use karpal_optics::{Prism, SimplePrism};

# #[derive(Clone)] enum Payment {
#     CreditCard { last4: String, exp: String },
#     BankTransfer { iban: String },
#     Wallet { provider: String, balance_cents: i64 },
# }
# struct Order { payment: Payment }
# fn credit_card_prism() -> SimplePrism<Payment, (String, String)> {
#     Prism::new(
#         |p| match p {
#             Payment::CreditCard { last4, exp } => Ok((last4, exp)),
#             other => Err(other),
#         },
#         |(last4, exp)| Payment::CreditCard { last4, exp },
#     )
# }
# fn wallet_prism() -> SimplePrism<Payment, (String, i64)> {
#     Prism::new(
#         |p| match p {
#             Payment::Wallet { provider, balance_cents } => Ok((provider, balance_cents)),
#             other => Err(other),
#         },
#         |(provider, balance_cents)| Payment::Wallet { provider, balance_cents },
#     )
# }
# let order = Order {
#     payment: Payment::CreditCard { last4: "4242".into(), exp: "12/25".into() },
# };

let cc = credit_card_prism();
let wallet = wallet_prism();

// preview: マッチすれば抽出
cc.preview(&order.payment);      // Some(("4242", "12/25"))
wallet.preview(&order.payment);  // None (注文はクレジットカード支払い)

// review: バリアントを構築
let new_payment = wallet.review(("PayPal".into(), 5000));
// Payment::Wallet { provider: "PayPal", balance_cents: 5000 }

// over: マッチ時のみ変更
let updated_payment = cc.over(order.payment.clone(), |(last4, _exp)| {
    (last4, "01/28".into())
});
// 有効期限を更新; 他のフィールドはそのまま

// 非マッチバリアントでの over: 変更なく通過
let unchanged = wallet.over(order.payment.clone(), |(prov, bal)| {
    (prov, bal + 1000)
});
// まだ CreditCard — wallet.over はここでは何もしない
```

<!-- example 29: book-ja/src/examples/domain-model-optics.md line 281 -->

```rust
use karpal_optics::{Prism, SimplePrism};
use karpal_profunctor::FnP;

# #[derive(Clone)] enum Payment {
#     CreditCard { last4: String, exp: String },
#     BankTransfer { iban: String },
#     Wallet { provider: String, balance_cents: i64 },
# }
# struct Order { payment: Payment }
# fn wallet_prism() -> SimplePrism<Payment, (String, i64)> {
#     Prism::new(
#         |p| match p {
#             Payment::Wallet { provider, balance_cents } => Ok((provider, balance_cents)),
#             other => Err(other),
#         },
#         |(provider, balance_cents)| Payment::Wallet { provider, balance_cents },
#     )
# }
# let order = Order {
#     payment: Payment::CreditCard { last4: "4242".into(), exp: "12/25".into() },
# };

let add_balance: Box<dyn Fn((String, i64)) -> (String, i64)> =
    Box::new(|(prov, bal)| (prov, bal + 2500));
let add_wallet_balance = wallet_prism().transform::<FnP>(add_balance);

let wallet_payment = Payment::Wallet {
    provider: "PayPal".into(),
    balance_cents: 10000,
};
let topped_up = add_wallet_balance(wallet_payment);
// Payment::Wallet { provider: "PayPal", balance_cents: 12500 }

// 非ウォレット支払いに適用 — 変更なく通過
let still_cc = add_wallet_balance(order.payment.clone());
// まだ CreditCard { last4: "4242", exp: "12/25" }
```

<!-- example 30: book-ja/src/examples/domain-model-optics.md line 324 -->

```rust
use karpal_optics::{Lens, Prism, SimpleLens, SimplePrism};

# #[derive(Clone)] struct Address { street: String, city: String, zip: String }
# #[derive(Clone)] struct Customer { name: String, address: Address }
# #[derive(Clone)] enum Payment {
#     CreditCard { last4: String, exp: String },
#     BankTransfer { iban: String },
#     Wallet { provider: String, balance_cents: i64 },
# }
# #[derive(Clone)] struct Order { id: u32, customer: Customer, payment: Payment }
# fn customer_lens() -> SimpleLens<Order, Customer> {
#     Lens::new(|o: &Order| o.customer.clone(), |o, customer| Order { customer, ..o })
# }
# fn address_lens() -> SimpleLens<Customer, Address> {
#     Lens::new(|c: &Customer| c.address.clone(), |c, address| Customer { address, ..c })
# }
# fn city_lens() -> SimpleLens<Address, String> {
#     Lens::new(|a: &Address| a.city.clone(), |a, city| Address { city, ..a })
# }
# fn name_lens() -> SimpleLens<Customer, String> {
#     Lens::new(|c: &Customer| c.name.clone(), |c, name| Customer { name, ..c })
# }
# fn bank_transfer_prism() -> SimplePrism<Payment, String> {
#     Prism::new(
#         |p| match p {
#             Payment::BankTransfer { iban } => Ok(iban),
#             other => Err(other),
#         },
#         |iban| Payment::BankTransfer { iban },
#     )
# }
# let orders = vec![Order {
#     id: 1001,
#     customer: Customer {
#         name: "Alice Smith".into(),
#         address: Address {
#             street: "123 Main St".into(),
#             city: "Springfield".into(),
#             zip: "62701".into(),
#         },
#     },
#     payment: Payment::CreditCard { last4: "4242".into(), exp: "12/25".into() },
# }];

let order_city_lens = customer_lens().then(address_lens()).then(city_lens());

for o in &orders {
    let city = order_city_lens.get(o);
    let name = name_lens().get(&o.customer);
    let payment_type = match &o.payment {
        Payment::CreditCard { .. } => "CC",
        Payment::BankTransfer { .. } => "Bank",
        Payment::Wallet { .. } => "Wallet",
    };
    println!("Order #{}: {} ({}, pays via {})", o.id, city, name, payment_type);
}

// Prism を使ってすべての銀行 IBAN を抽出
let bank = bank_transfer_prism();
for o in &orders {
    if let Some(iban) = bank.preview(&o.payment) {
        println!("Order #{}: {}", o.id, iban);
    }
}
```

<!-- example 31: book-ja/src/examples/basic.md line 34 -->

```rust
use karpal_optics::{Lens, Prism, SimpleLens, SimplePrism};

// Lens: フィールドに焦点を当てる
struct User { name: String, age: u32 }
let name_lens: SimpleLens<User, String> =
    Lens::new(|u: &User| u.name.clone(), |u: User, n: String| User { name: n, ..u });
let user = User { name: "Alice".into(), age: 30 };
let renamed = name_lens.set(user, "Bob".into());
assert_eq!(renamed.name, "Bob");

// Prism: バリアントに焦点を当てる。マッチャは不一致時にソースそのものを
// 残余として返す (Prism の法則 3) ので、非マッチは変更なく通過する。
let some_prism: SimplePrism<Option<i32>, i32> =
    Prism::new(|o: Option<i32>| o.ok_or(None), Some);
assert_eq!(some_prism.preview(&Some(3)), Some(3));
assert_eq!(some_prism.preview(&None), None);
```

<!-- example 32: book-ja/src/introduction.md line 39 -->

```rust
use karpal_optics::{Lens, SimpleLens};

#[derive(Clone)]
struct Address { street: String, city: String }
#[derive(Clone)]
struct Company { name: String, hq: Address }

let hq: SimpleLens<Company, Address> = Lens::new(
    |c: &Company| c.hq.clone(),
    |c, hq| Company { hq, ..c },
);
let street: SimpleLens<Address, String> = Lens::new(
    |a: &Address| a.street.clone(),
    |a, street| Address { street, ..a },
);

// 合成: Company から street へ二階層深く焦点を当てるレンズ
let hq_street: SimpleLens<Company, String> = hq.then(street);

let co = Company { name: "Acme".into(), hq: Address { street: "1 Main St".into(), city: "Springfield".into() } };
let updated = hq_street.over(co, |s| format!("{s} (HQ)"));
// レンズは street のみを変え、それ以外は変えない
assert_eq!(updated.hq.street, "1 Main St (HQ)");
assert_eq!(updated.hq.city, "Springfield");
```

<!-- example 33: README.md (workspace root) line 189 -->

```rust
use karpal_optics::Lens;
use karpal_profunctor::FnP;

struct Sensor { id: u32, reading: f64, location: String }

let reading_lens = Lens::new(
    |s: &Sensor| s.reading,
    |s, r| Sensor { reading: r, ..s },
);

// Build a reusable calibration function — it's just a Box<dyn Fn>
let calibrate: Box<dyn Fn(f64) -> f64> = Box::new(|r| r * 1.02 + 0.5);
let calibrate_sensor = reading_lens.transform::<FnP>(calibrate);

// Apply it to any sensor — the function carries the "which field" knowledge
let raw = Sensor { id: 1, reading: 98.6, location: "Lab A".into() };
let calibrated = calibrate_sensor(raw);
assert!((calibrated.reading - 101.072).abs() < 0.001);

// The same lens also gives you direct get/set/over
let s = Sensor { id: 2, reading: 50.0, location: "Lab B".into() };
assert_eq!(reading_lens.get(&s), 50.0);
let zeroed = reading_lens.set(s, 0.0);
assert_eq!(zeroed.reading, 0.0);
```

<!-- example 34: README.md (workspace root) line 220 -->

```rust
use karpal_optics::Prism;

#[derive(Debug, Clone, PartialEq)]
enum Shape {
    Circle(f64),
    Rectangle(f64, f64),
}

let circle = Prism::new(
    |s| match s {
        Shape::Circle(r) => Ok(r),
        Shape::Rectangle(w, h) => Err(Shape::Rectangle(w, h)),
    },
    Shape::Circle,
);

// preview — extract focus if variant matches
assert_eq!(circle.preview(&Shape::Circle(5.0)), Some(5.0));
assert_eq!(circle.preview(&Shape::Rectangle(3.0, 4.0)), None);

// over — modify focus only if matched, pass through otherwise
let doubled = circle.over(Shape::Circle(5.0), |r| r * 2.0);
assert_eq!(doubled, Shape::Circle(10.0));

// review — construct the variant
assert_eq!(circle.review(7.0), Shape::Circle(7.0));
```

<!-- example 35: README.md (workspace root) line 432 -->

```rust
use karpal_optics::Lens;

struct Company { name: String, ceo: Person }
#[derive(Clone)]
struct Person  { name: String, age: u32 }

let ceo = Lens::new(
    |c: &Company| c.ceo.clone(),
    |c, ceo| Company { ceo, ..c },
);
let age = Lens::new(
    |p: &Person| p.age,
    |p, age| Person { age, ..p },
);

// Compose: Company → ceo → age
let ceo_age = ceo.then(age);

let co = Company {
    name: "Acme".into(),
    ceo: Person { name: "Alice".into(), age: 30 },
};

assert_eq!(ceo_age.get(&co), 30);
let updated = ceo_age.over(co, |a| a + 1);
assert_eq!(updated.ceo.age, 31);
```
