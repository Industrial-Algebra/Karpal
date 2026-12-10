# Runnable examples from the published `karpal-optics` books

Verbatim copies of every runnable Rust code fence in the four pages that
document the optics family: `book/src/reference/optics.md`,
`book/src/examples/domain-model-optics.md`, and their Japanese translations
`book-ja/src/reference/optics.md` and
`book-ja/src/examples/domain-model-optics.md` -- that is, every fence that has
not opted out of being run with a `rust,ignore` info string. The schematics
(fences that cannot compile standalone -- struct and method listings, the
cross-family table) are marked `ignore` in the books themselves and are
deliberately absent here. An example whose comments are translated appears once
per distinct body, so the same code can be here twice.

`karpal-optics/src/book_examples.rs` includes this file as a doctest source
under `cfg(doctest)`, so `cargo test --doc -p karpal-optics` compiles every one
of them. `karpal-optics/tests/book_examples_sync.rs` derives this inventory from
the books on every run: a runnable example added to any of the four pages
without being copied here fails that test, naming it.

Do not edit these by hand: change the book, then copy the fence here.

<!-- example 1: book/src/reference/optics.md line 114 -->

```rust
use karpal_optics::{Iso, SimpleIso};

// Celsius <-> Fahrenheit
let temp: SimpleIso<f64, f64> = Iso::new(
    |c: &f64| c * 9.0 / 5.0 + 32.0,    // forward: C -> F
    |f: f64| (f - 32.0) * 5.0 / 9.0,   // backward: F -> C
);

assert!((temp.get(&100.0) - 212.0).abs() < 1e-10);
assert!((temp.review(212.0) - 100.0).abs() < 1e-10);

// `set` ignores the source: the focus determines the result completely.
assert!((temp.set(999.0, 32.0) - 0.0).abs() < 1e-10);

// `over` modifies the focus in the other representation.
assert!((temp.over(0.0, |f| f + 18.0) - 10.0).abs() < 1e-10);

// An iso converts into every other family. As a lens it is a lens whose setter
// ignores the source; as a prism it is a prism that always matches.
let lens = temp.to_lens();
assert!((lens.get(&100.0) - 212.0).abs() < 1e-10);
let prism = temp.to_prism();
assert_eq!(prism.preview(&100.0), Some(212.0));
```

<!-- example 2: book/src/reference/optics.md line 216 -->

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

<!-- example 3: book/src/reference/optics.md line 322 -->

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

<!-- example 4: book/src/reference/optics.md line 431 -->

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

<!-- example 5: book/src/reference/optics.md line 503 -->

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

<!-- example 6: book/src/reference/optics.md line 576 -->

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

<!-- example 7: book/src/reference/optics.md line 639 -->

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

<!-- example 8: book/src/reference/optics.md line 699 -->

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

// Reviews compose with reviews: the inner build runs first.
let digit: Review<i32, char> = Review::new(|c: char| c.to_digit(10).unwrap() as i32);
assert_eq!(click.to_review().then(digit).review('7'), Event::Click(7));
```

<!-- example 9: book/src/reference/optics.md line 761 -->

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

<!-- example 10: book/src/reference/optics.md line 822 -->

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

<!-- example 11: book/src/examples/domain-model-optics.md line 18 -->

```rust
#[derive(Debug, Clone, PartialEq)]
struct Order {
    id: u32,
    customer: Customer,
    items: Vec<Item>,
    payment: Payment,
}

#[derive(Debug, Clone, PartialEq)]
struct Customer {
    name: String,
    address: Address,
}

#[derive(Debug, Clone, PartialEq)]
struct Address {
    street: String,
    city: String,
    zip: String,
}

#[derive(Debug, Clone, PartialEq)]
struct Item {
    name: String,
    price_cents: i64,
    quantity: u32,
}

#[derive(Debug, Clone, PartialEq)]
enum Payment {
    CreditCard { last4: String, exp: String },
    BankTransfer { iban: String },
    Wallet { provider: String, balance_cents: i64 },
}
```

<!-- example 12: book/src/examples/domain-model-optics.md line 61 -->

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

<!-- example 13: book/src/examples/domain-model-optics.md line 96 -->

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

<!-- example 14: book/src/examples/domain-model-optics.md line 146 -->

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

<!-- example 15: book/src/examples/domain-model-optics.md line 174 -->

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

<!-- example 16: book/src/examples/domain-model-optics.md line 224 -->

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

<!-- example 17: book/src/examples/domain-model-optics.md line 283 -->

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

<!-- example 18: book/src/examples/domain-model-optics.md line 326 -->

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

<!-- example 19: book-ja/src/examples/domain-model-optics.md line 96 -->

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

<!-- example 20: book-ja/src/examples/domain-model-optics.md line 222 -->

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

<!-- example 21: book-ja/src/examples/domain-model-optics.md line 281 -->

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

<!-- example 22: book-ja/src/examples/domain-model-optics.md line 324 -->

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
