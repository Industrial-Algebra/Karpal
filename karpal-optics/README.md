# karpal-optics

Profunctor optics for Rust: composable, type-safe accessors for nested data
structures.

Every optic stores its callbacks as `Arc<dyn Fn … + Send + Sync>`, so every
optic is `Clone + Send + Sync`, and a callback may capture run-time data
(an index, a threshold, a calibration constant) instead of being restricted to
a `fn` pointer. Constructors take `impl Fn … + Send + Sync + 'static`, and
composition returns the same family — a composed `Lens` is a `Lens`.

## What's inside

### Lens

A lens isolates a single field inside a struct, giving you `get`, `set`, and
`over` as first-class values you can store, pass to functions, and compose.

Where plain field access breaks down is when you have nested structs and want
to build reusable field modifiers:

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

### Capturing run-time data

Because a callback is a boxed closure rather than a function pointer, a lens can
close over data known only at run time — here, *which field* to focus:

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

For every choice of `first` this is an ordinary field lens and satisfies the
three lens laws (GetPut, PutGet, PutPut — stated on `Lens`). Capturing does
not relax the laws: the callbacks must still be
total (a getter that indexes out of range is not a lens).

### Profunctor transform — first-class field modifiers

`transform` is where lenses connect to the profunctor hierarchy. Given
any `Strong` profunctor `P<A, B>`, it lifts it into `P<S, T>` — turning
a function on the *field* into a function on the *whole struct*.

The result is a `Box<dyn Fn(Sensor) -> Sensor>` you can store, pass around,
or compose with other functions — something you can't do by writing
`sensor.reading = new_value` inline:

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

### Why not just write a method?

You could write `impl Sensor { fn calibrate(self) -> Self { ... } }` — and
for a single struct, that's fine. Lenses pay off when:

- You have many structs with similar fields (multiple sensor types, nested
  configs) and want to reuse the same transformation logic across them.
- You're building a pipeline of field transformations that gets assembled
  at runtime (e.g., user-configured data processing steps).
- You want to abstract over "which field" — pass a lens as a parameter,
  letting the caller decide what to focus on.

### Lens composition

Chain lenses with `.then()` to focus multiple levels deep. The result is a
`Lens` — the same family, with the same `get`, `set`, and `over` interface, and
`transform` still available:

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

Composition no longer loses the profunctor encoding: `ceo_name` is an ordinary
`Lens`, so `ceo_name.transform::<FnP>(f)` works exactly like it does on a
hand-written lens.

### Prism

A prism focuses on one variant of an enum — the dual of `Lens` for sum types.
Where `Lens` uses `Strong`, `Prism` uses `Choice`.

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

Prism also supports `transform` via `Choice`, turning a function on the
variant's inner value into a function on the whole enum (the prism and its
type are repeated here so the example stands alone):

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

### Full optic family

| Optic | Focus | Constraint | Description |
|-------|-------|-----------|-------------|
| `Iso` | Single, invertible | `Profunctor` | Isomorphism between two representations |
| `Lens` | Single field | `Strong` | Read/write access to a product field |
| `Prism` | Single variant | `Choice` | Read/write access to a sum variant |
| `Getter` | Exactly one, read-only | — | Extract a value without modification |
| `Review` | Construction only | — | Construct a value |
| `Setter` | Zero, one, or many, modify-only | — | Modify foci without reading them |
| `Traversal` | Multi-focus | `Traversing` | Read/write access to multiple targets |
| `Fold` | Multi-focus, read-only | — | Read multiple targets with `Monoid` |

Every optic implements the `Optic` marker trait, is `Clone + Send + Sync`, and
composes within its own family. Cross-family composition **weakens the outer
optic to the result family, then composes same-family**: `lens.to_getter().then(g)`
is a `Getter`, `prism.to_review().then(r)` is a `Review`, `lens.to_fold().then(f)`
is a `Fold`, and an `Iso` converts into every family, so it composes anywhere.
`Lens ∘ Prism` has no name in this crate — the exact join is an affine traversal
— so it weakens deliberately: `lens.to_traversal().then(prism)`. Likewise
`Prism ∘ Getter` and `Getter ∘ Prism`, whose exact join is an affine fold:
`prism.to_fold().then(getter.to_fold())`. The crate docs
carry the full composition table.

## License

Apache-2.0
