# オプティクス

プロ関手オプティクス: 第一級のフィールドアクセサ、パターンマッチャ、読み書きビュー。

オプティクスにより、データ構造の一部 — 入れ子になったフィールドや列挙型バリアントの読み取り・書き込み・変換 — に焦点を当てられ、カプセル化を壊しません。Karpal は 8 つのオプティクスファミリーを提供し、それぞれ異なるプロ関手クラスで制約されます:

| オプティクス                   | 焦点                   | プロ関手制約 | 読み取り | 書き込み |
|-------------------------|-------------------------|-----------------------|------|-------|
| [Iso](#iso)             | ちょうど 1 (同型) | Profunctor            | はい  | はい   |
| [Lens](#lens)           | ちょうど 1 (フィールド)       | Strong                | はい  | はい   |
| [Prism](#prism)         | 0 または 1 (バリアント)        | Choice                | はい  | はい   |
| [Traversal](#traversal) | 0 から多数               | Traversing            | はい  | はい   |
| [Getter](#getter)       | ちょうど 1 (読み取り専用)   | --                    | はい  | いいえ    |
| [Review](#review)       | 構築のみ       | --                    | いいえ    | はい   |
| [Setter](#setter)       | 変更のみ             | --                    | いいえ    | はい   |
| [Fold](#fold)           | 0 から多数 (読み取り専用)   | --                    | はい  | いいえ    |

どのオプティクスも同じ問いに答えます — 「構造体は注目したい部分をどこに保持しているか」 — そして答えで何ができるかが異なります。ラティスがそのまま API です: すべての `Iso` は他のすべてのファミリーに変換でき (`to_lens`、`to_prism`、`to_traversal`、`to_getter`、`to_review`、`to_setter`、`to_fold`)、すべての `Lens` は `Getter`、`Setter`、`Traversal`、`Fold` に、すべての `Prism` は `Review`、`Setter`、`Traversal`、`Fold` に、すべての `Traversal` は `Setter`、`Fold` に、すべての `Getter` は `Fold` に変換できます。各辺は `impl From<Outer> for Inner` と名前付きの `to_*` メソッドの両方として存在します — [合成とラティス](#合成とラティス) と [変換](#変換) を参照してください。

すべてのオプティクスはコールバックを `Arc<dyn Fn … + Send + Sync>` として保持するため、どのオプティクスも `Clone + Send + Sync` であり、どのコンストラクタも `impl Fn … + Send + Sync + 'static` を受け取ります。したがってコールバックは実行時のデータ — 設定されたインデックス、閾値、校正定数 — を捕捉でき、`fn` ポインタに制限されません。コンストラクタは型パラメータに一切の境界を課しません。合成は保持しているコールバックを共有し (`Arc::clone`)、同じファミリーを返すので、合成が `transform` を失うことはありません。

すべてのオプティクス型は `karpal-optics` クレートにあり、[`Optic`](#optic) マーカートレイトを実装します。


### Optic

オプティクスファミリーのマーカートレイト。


#### シグネチャ

```rust,ignore
/// Marker trait for all optics.
///
/// Exactly the eight optic types implement it: Iso, Lens, Prism, Traversal,
/// Setter, Fold, Getter and Review. It carries no methods.
pub trait Optic {}
```

`Optic` はメソッドを持ちません。型をオプティクスとして分類するためだけに存在し、トレイト境界やドキュメントに有用です。実装するのはちょうど 8 つの型です: `Iso`、`Lens`、`Prism`、`Traversal`、`Setter`、`Fold`、`Getter`、`Review`。他のオプティクス型は存在しません — 合成はこの 8 つのいずれかを返し、別の「合成済み」型を返すことはありません。


### Iso

同型: 二つの表現間の損失のない可逆変換。ファミリーの中で最も弱いオプティクスで、`Profunctor` だけを必要とし (`Strong` も `Choice` も不要)、他のすべてのファミリーに変換できる理由でもあります。


#### 構造体定義

```rust,ignore
pub struct Iso<S, T, A, B> {
    forward: Arc<dyn Fn(&S) -> A + Send + Sync>,
    backward: Arc<dyn Fn(B) -> T + Send + Sync>,
}

pub type SimpleIso<S, A> = Iso<S, S, A, A>;
```

`Iso` は `S` と `A` が同じ情報を運ぶことを証明します。`S` はソース、`T` は変更されたソース、`A` は焦点、`B` は置換です。`Iso` は変換先のどのファミリーの代わりにもなれるため、クロスファミリー表で `X ∘ Iso = X` と `Iso ∘ X = X` が成り立ちます。


#### メソッド

```rust,ignore
impl<S, T, A, B> Iso<S, T, A, B> {
    pub fn new(
        forward: impl Fn(&S) -> A + Send + Sync + 'static,
        backward: impl Fn(B) -> T + Send + Sync + 'static,
    ) -> Self;
    pub fn get(&self, s: &S) -> A;
    pub fn review(&self, b: B) -> T;
    pub fn set(&self, _s: S, b: B) -> T;                    // ignores the source
    pub fn over(&self, s: S, f: impl FnOnce(A) -> B) -> T;
    pub fn then<X, Y, I>(self, inner: I) -> Iso<S, T, X, Y>
    where
        I: Into<Iso<A, B, X, Y>>,
        S: 'static, T: 'static, A: 'static, B: 'static,
        X: 'static, Y: 'static;
    pub fn transform<P: Profunctor>(&self, pab: P::P<A, B>) -> P::P<S, T>
    where
        A: 'static, B: 'static, S: 'static, T: 'static;

    // Conversions -- see the bounds table under "Conversions"
    pub fn to_lens(&self) -> Lens<S, T, A, B> where T: 'static, B: 'static;
    pub fn to_prism(&self) -> Prism<S, T, A, B> where S: 'static, A: 'static;
    pub fn to_traversal(&self) -> Traversal<S, T, A, B>
    where S: 'static, T: 'static, A: 'static, B: 'static;
    pub fn to_getter(&self) -> Getter<S, A>;
    pub fn to_review(&self) -> Review<T, B>;
    pub fn to_setter(&self) -> Setter<S, T, A, B>
    where S: 'static, T: 'static, A: 'static, B: 'static;
    pub fn to_fold(&self) -> Fold<S, A> where S: 'static, A: 'static;
}
```


#### `transform` の仕組み (Profunctor)

`transform` は `Profunctor` だけを必要とします。任意のプロ関手 `P` と値 `pab: P<A, B>` に対し、単一の `P::dimap` で `P<S, T>` を生成します: 前方向 (`S -> A`) を前合成し、後方向 (`B -> T`) を後合成します。`Strong` も `Choice` も関与しません — 同型は直積も直和も分解する必要がないからです。


#### 法則

単純な同型 (`SimpleIso<S, A>`) について、`s: S`、`a: A` として:

1. `iso.review(iso.get(&s)) == s`
2. `iso.get(&iso.review(a)) == a`

多相同型 (`S ≠ T`、`A ≠ B`) はひとつの整合した同型族でなければなりません: `S == T`、`A == B` に具体化したすべてのインスタンスが両方の等式を満たします。`set`、`over`、`transform` は `get`/`review` から定義され、両法則を継承します。表現はどちらの等式も強制しません — `new` は呼び出し側を信頼します。

**適用範囲。** これらの等式は単純な具体化ごとに述べられています。*混合*した具体化の整合性はさらに別の義務です -- パラメトリックなファミリー (型パラメータを決して調べないコールバック) では成り立ち、強制はされません (`'static` な型パラメータではコールバックが `TypeId` を読めます。それが何を意味するかは `Lens` の法則にあります)。このクレートは混合した具体化に対する等式もテストも持ちません。


#### 例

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

**可逆に見える変換がすべて同型であるとは限りません。** 温度変換は典型的な罠です — 全域で、紙の上では可逆でも、日常的な値で往復が失敗します。したがって `Iso` ではありません (`Iso` の法則は等式であり、許容誤差ではありません):

```rust
// Celsius <-> Fahrenheit on `f64` is often written as an `Iso`. It is not one:
// rounding breaks the round trip, so `review(get(&s)) == s` fails.
let celsius = 1.0f64;
let fahrenheit = celsius * 9.0 / 5.0 + 32.0;
let back = (fahrenheit - 32.0) * 5.0 / 9.0;
assert_eq!(back, 0.9999999999999984);
assert_ne!(back, celsius);
```


### Lens

具象の get/set レンズ: getter と setter の対で、直積のひとつのフィールドに焦点を当てます。`transform` はそのプロ関手表現 — 任意の [`Strong`](profunctor-family.md) プロ関手 `P` に対する `P<A, B> → P<S, T>` — であり、[`karpal-profunctor`](profunctor-family.md) の階層と合成できるエンコーディングです。van Laarhoven エンコーディングではありません: レンズは getter と setter を保持し、`transform` はそこからプロ関手の作用を*導出*します。


#### 構造体定義

```rust,ignore
pub struct Lens<S, T, A, B> {
    getter: Arc<dyn Fn(&S) -> A + Send + Sync>,
    setter: Arc<dyn Fn(S, B) -> T + Send + Sync>,
}

pub type SimpleLens<S, A> = Lens<S, S, A, A>;
```

四つの型パラメータは **多相更新** をサポートします: 型 `A` のフィールドを型 `B` の値で置き換え、ソースを `S` から `T` に変更できます。実際にはほとんどのレンズは `S == T` かつ `A == B` の *単純* (単相) なレンズで、`SimpleLens` がそのケースをカバーします。レンズは実行時のデータを捕捉できます: *どのフィールドに焦点を当てるか*を実行時に決められます -- `Lens::new(move |p: &Pair| if first { p.a } else { p.b }, move |mut p: Pair, x| { if first { p.a = x } else { p.b = x }; p })` はどの `first` に対しても lawful なレンズであり、`fn` ポインタ表現では表せません。法則はなおコールバックの全域性を要求します: `Vec` の範囲外を索引する (`v[i]`) ゲッターは `Vec<T>` 上のレンズではありません。


#### メソッド

```rust,ignore
impl<S, T, A, B> Lens<S, T, A, B> {
    pub fn new(
        getter: impl Fn(&S) -> A + Send + Sync + 'static,
        setter: impl Fn(S, B) -> T + Send + Sync + 'static,
    ) -> Self;
    pub fn get(&self, s: &S) -> A;
    pub fn set(&self, s: S, b: B) -> T;
    pub fn over(&self, s: S, f: impl FnOnce(A) -> B) -> T;  // set(s, f(get(&s)))
    pub fn then<X, Y, I>(self, inner: I) -> Lens<S, T, X, Y>
    where
        I: Into<Lens<A, B, X, Y>>,
        S: 'static, T: 'static, A: 'static, B: 'static,
        X: 'static, Y: 'static;
    pub fn transform<P: Strong>(&self, pab: P::P<A, B>) -> P::P<S, T>
    where
        A: 'static, B: 'static, S: 'static, T: 'static;

    // Conversions -- see the bounds table under "Conversions"
    pub fn to_getter(&self) -> Getter<S, A>;
    pub fn to_setter(&self) -> Setter<S, T, A, B>
    where S: 'static, T: 'static, A: 'static, B: 'static;
    pub fn to_traversal(&self) -> Traversal<S, T, A, B>
    where S: 'static, T: 'static, A: 'static, B: 'static;
    pub fn to_fold(&self) -> Fold<S, A> where S: 'static, A: 'static;
}
```

`then` は `Lens<A, B, X, Y>` に変換できるもの — `Lens` 自身、または [`Iso`](#iso) (setter がソースを無視するレンズ) — を受け取り、`Lens` を返します。したがって合成結果も `transform` を持ちます。


#### `transform` の仕組み (Strong)

`transform` は具象レンズを [`Strong`](profunctor-family.md) トレイトを通してプロ関手階層に接続します。任意の `Strong` プロ関手 `P` と値 `pab: P<A, B>` に対し、次の手順で `P<S, T>` を生成します:

1.  `P::first(pab)` が `P<(A, S), (B, S)>` に持ち上げる
2.  `P::dimap` が `|s| (get(s), s)` を前合成し、`|(b, s)| set(s, b)` を後合成する

レンズの両半分がちょうど一度ずつ使われ、そのことが「lawful なレンズに対して lawful な `P<S, T>` になる」理由です。境界は `A: 'static, B: 'static, S: 'static, T: 'static` です: 二つのクロージャは `Arc<dyn Fn … + 'static>` の背後に保持されます。


#### 法則

単純なレンズ (`SimpleLens<S, A>`) について、`s: S`、`a, b: A` として:

1. GetPut: `lens.set(s.clone(), lens.get(&s)) == s`
2. PutGet: `lens.get(&lens.set(s, a)) == a`
3. PutPut: `lens.set(lens.set(s, a), b) == lens.set(s, b)`

`over(s, f)` は定義により `set(s, f(get(&s)))` です。多相レンズは三法則を満たす単純レンズに制限されなければなりません。三つのいずれも強制されません。

**適用範囲。** 等式は単純な具体化ごとに述べられており、それだけでは多相ファミリーの*混合*した具体化は定まりません。パラメトリックなファミリー (型パラメータを決して調べないコールバック) には、混合した具体化が食い違う余地がなく、その場合には単純な法則が義務のすべてです。表現はパラメトリック性を強制しません: `'static` な型パラメータではコールバックが `TypeId` を読み、具体化ごとに振る舞いを変えられます。このクレートのテストにはそのようなレンズがあります -- すべての対角では lawful であり、`u8 → u16 → u8` による書き込みは `(7, 2)` に、直接の `u8 → u8` による書き込みは `(7, 0)` になります。したがって混合した具体化の整合性はコンストラクタの呼び出し側の義務であり、このクレートはそれに対する等式もテストも持ちません。


#### 例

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


### Prism

直和型のひとつのバリアントに焦点を当てるパターンマッチャ。`Lens` が直積を分解するのに `Strong` を使うのに対し、`Prism` は直和を分解するのに [`Choice`](profunctor-family.md) を使います: マッチャは一致すれば `Ok(a)`、一致しなければ `Err(t)` を返し、元の値をそのまま通過させられます。


#### 構造体定義

```rust,ignore
pub struct Prism<S, T, A, B> {
    /// Attempt to match. `Ok(a)` = matched, `Err(t)` = didn't match
    /// (the residual; must be `s` itself -- see Laws).
    match_: Arc<dyn Fn(S) -> Result<A, T> + Send + Sync>,
    /// Construct a `T` from the replacement value.
    build: Arc<dyn Fn(B) -> T + Send + Sync>,
}

pub type SimplePrism<S, A> = Prism<S, S, A, A>;
```

マッチャは `S` を**消費**します。これにより不一致時にクローンせず `T` を返せます。そのため読み取りには `S: Clone` が必要です: `preview` (およびその上に構築された `to_traversal` と `to_fold`) はマッチャに渡すためにソースをクローンします。


#### メソッド

```rust,ignore
impl<S, T, A, B> Prism<S, T, A, B> {
    pub fn new(
        match_: impl Fn(S) -> Result<A, T> + Send + Sync + 'static,
        build: impl Fn(B) -> T + Send + Sync + 'static,
    ) -> Self;
    pub fn preview(&self, s: &S) -> Option<A> where S: Clone;
    pub fn review(&self, b: B) -> T;
    pub fn set(&self, s: S, b: B) -> T;                     // pass through on a miss
    pub fn over(&self, s: S, f: impl FnOnce(A) -> B) -> T;  // pass through on a miss
    pub fn then<X, Y, I>(self, inner: I) -> Prism<S, T, X, Y>
    where
        I: Into<Prism<A, B, X, Y>>,
        S: 'static, T: 'static, A: 'static, B: 'static,
        X: 'static, Y: 'static;
    pub fn transform<P: Choice>(&self, pab: P::P<A, B>) -> P::P<S, T>
    where
        A: 'static, B: 'static, T: 'static, S: 'static;

    // Conversions -- see the bounds table under "Conversions"
    pub fn to_review(&self) -> Review<T, B>;
    pub fn to_setter(&self) -> Setter<S, T, A, B>
    where S: 'static, T: 'static, A: 'static, B: 'static;
    pub fn to_traversal(&self) -> Traversal<S, T, A, B>
    where S: Clone + 'static, T: 'static, A: 'static, B: 'static;
    pub fn to_fold(&self) -> Fold<S, A>
    where S: Clone + 'static, T: 'static, A: 'static;
}
```


#### `transform` の仕組み (Choice)

`transform` は具象プリズムを [`Choice`](profunctor-family.md) トレイトを通してプロ関手階層に接続します。任意の `Choice` プロ関手 `P` と値 `pab: P<A, B>` に対し、次の手順で `P<S, T>` を生成します:

1.  `P::right(pab)` が `P<Result<T, A>, Result<T, B>>` に持ち上げる
2.  `P::dimap` がマッチャを前合成し (`Ok`/`Err` の腕を入れ替える)、ビルダーを後合成する (再構築)

腕の入れ替え (前合成で `Ok` を `Err` に、`Err` を `Ok` に) が必要なのは、`Choice::right` が `Result` の `Err` 側に作用するからです。


#### 法則

`m` をコンストラクタのマッチャ、`build` をビルダーとします。単純なプリズム (`SimplePrism<S, A>`) について、`s: S`、`a: A` として:

1. ReviewPreview: `prism.preview(&prism.review(a)) == Some(a)` (`m(build(a)) == Ok(a)`)
2. PreviewReview: `prism.preview(&s) == Some(a) ⟹ prism.review(a) == s`
3. Failure preservation: マッチャの残余はソースそのものです — 単純なプリズムでは `m(s) == Err(t) ⟹ t == s`。多相プリズム (`S ≠ T`) では残余が文字どおり `s` であることはできません; 義務は、マッチャがソースを*そのまま*通すことであり、それを具体化ごとに確認しなければなりません。一様なパラメトリックな定義でも、ある型ではこの法則を満たし、別の型では破ることがあります: `|mut s: Vec<A>| if s.len() == 1 { Ok(s.pop().unwrap()) } else { Err(Vec::new()) }` は `A = Infallible` では失敗を保存し (ソースは `[]` だけで、その残余は `[]` です)、`A = bool` では破ります (`[false, false]` が `[]` に置き換えられます)。一様性は証明ではありません。

法則 3 が、`set` と `over` が不一致のソースを*そのまま*通過させる理由です: 両者は `Err` の残余を返し、その残余が `s` であると言っているのは法則 3 だけです。`|s: Option<i32>| s.ok_or(Some(99))` のようなマッチャは法則 1-2 を満たし法則 3 に違反します — `over(None, |x| x)` は `Some(99)` を返してしまいます。三つのいずれも強制されません。法則は単純な具体化ごとに述べられており、各具体化に固有の確認が必要です — 上の法則 3 は一様性では決まりません。多相プリズムの混合した具体化の整合性はさらに別の義務であり、強制はされません (`Lens` の法則を参照)。


#### 例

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


### Traversal

0 個以上の焦点を読み書きする多焦点オプティクス。`Prism` は 0-or-1 のトラバーサル、`Lens` は 1 要素のトラバーサルなので、どちらも変換できます。


#### 構造体定義

```rust,ignore
pub struct Traversal<S, T, A, B> {
    get_all: Arc<dyn Fn(&S) -> Vec<A> + Send + Sync>,
    modify_all: Arc<dyn Fn(S, &dyn Fn(A) -> B) -> T + Send + Sync>,
}

pub type SimpleTraversal<S, A> = Traversal<S, S, A, A>;
```

二つのコールバックは独立です: 型は両者を保持するだけで、両者が一致することを**検査できません** (下の法則 3 は `new` の呼び出し側に対する前提条件です)。`Traversing::wander` もプロ関手レベルで同じ前提条件を述べています。


#### メソッド

```rust,ignore
impl<S, T, A, B> Traversal<S, T, A, B> {
    pub fn new(
        get_all: impl Fn(&S) -> Vec<A> + Send + Sync + 'static,
        modify_all: impl Fn(S, &dyn Fn(A) -> B) -> T + Send + Sync + 'static,
    ) -> Self;
    pub fn get_all(&self, s: &S) -> Vec<A>;
    pub fn over(&self, s: S, f: impl Fn(A) -> B) -> T;
    pub fn set(&self, s: S, b: B) -> T where B: Clone;
    pub fn then<X, Y, I>(self, inner: I) -> Traversal<S, T, X, Y>
    where
        I: Into<Traversal<A, B, X, Y>>,
        S: 'static, T: 'static, A: 'static, B: 'static,
        X: 'static, Y: 'static;
    pub fn transform<P: Traversing>(&self, pab: P::P<A, B>) -> P::P<S, T>
    where
        S: 'static, T: 'static, A: 'static, B: 'static;

    // Conversions -- see the bounds table under "Conversions"
    pub fn to_setter(&self) -> Setter<S, T, A, B>;
    pub fn to_fold(&self) -> Fold<S, A>;
}
```

`then` は `Traversal<A, B, X, Y>` に変換できるもの — `Traversal`、[`Lens`](#lens)、[`Prism`](#prism) (それぞれ 0-or-1 のトラバーサル) — を受け取ります。


#### `transform` の仕組み (Traversing)

`transform` はトラバーサルを [`Traversing`](profunctor-family.md) トレイトを通してプロ関手階層に接続します。`Traversing` は `Strong + Choice` です。`P::wander(get_all, modify_all, pab)` を呼び、各プロ関手インスタンスがトラバーサルの解釈を決めます:

- `FnP` は `modify_all` を使い、すべての焦点に関数を適用します
- `ForgetF<R: Monoid>` は `get_all` を使い、すべての焦点を抽出し、それぞれをプロ関手に通し、`Monoid` で結果を結合します

Rust にはここで使えるランク 2 型がないため両方のコールバックが必要であり、だからこそ両者の整合性は型が強制できるものではなく前提条件なのです。


#### 法則

純粋で全域なコールバックと観測的等価性を仮定します。単純なトラバーサル (`SimpleTraversal<S, A>`) について、`s: S`、`f, g: A -> A` として:

1. Identity: `trav.over(s, |x| x) == s`
2. Composition: `trav.over(trav.over(s, f), g) == trav.over(s, |x| g(f(x)))`
3. Coherence — 次の二つの等式が、すべての `k, k': A -> A` に対して `modify_all` を `get_all` に結びつけます:

   **(a) 更新の整合性:** `get_all(&trav.over(s, k)) == get_all(&s).into_iter().map(k).collect::<Vec<_>>()` — `over` は列挙されたすべての焦点を更新し、それ以外は列挙しません。

   **(b) 局所性:** `s` を固定すれば、`over(s, k)` は `k` にはそれらの焦点での値を通してのみ依存します: すべての焦点で `k` と `k'` が一致するならば `over(s, k) == over(s, k')`。

どちらも他方を含意しません。すべての焦点で `k` を呼び出してから `s` をそのまま返す `modify_all` は (b) を満たします — `k` にまったく依存しないからです — が (a) には失敗します: その `set` は何もしません。トラバーサルは列挙していないデータを*更新*することもできます: `(a, [x, y])` 上で `a` だけに焦点を当て、`over` がテーブルにも `k` を写すものは、1、2、(a) を満たして (b) に失敗します (焦点ではない値から残余を単に*設定*するだけでは (b) を孤立させられません: 法則 2 の二回目の適用は、一回目に変更された残余を見るからです)。`k` が*呼ばれる*値は法則ではありません: 純粋なコールバックの下では lawful なトラバーサルはどこで `k` を呼んでもよく、退屈なものはちょうど焦点だけで呼ぶこともあります。

4. **形 (Shape)** -- 前提条件であり、1-3 の帰結では**ありません**。lawful なトラバーサルは安定した形です: `s` は残余と順序付けられた焦点のリスト (`Σₙ Xₙ × Aⁿ`) に分解され、`over(s, k)` は*同じ*残余から、各焦点を `k` による自身の像で置き換えて再構築します -- 焦点は**独立したスロット**です。法則 1-3 はこれを含意しません: 対角 (`get_all = |s| vec![s, s]`、`modify_all = |s, k| k(s)`) は三つすべてを満たすのに、二つの焦点に異なる値を設定できません。法則 3 と同様、`new` の呼び出し側に対する前提条件です -- 型は独立した二つのクロージャを保持し、強制できません (`Traversing::wander` も同じ前提条件を述べています)。このクレートのハーネスは状態を持つ `k` でこれを探ります。

法則 1-2 は `modify_all` だけを制約します: 任意の `get_all` を組にしても両方を満たし、`k` を無視する `modify_all` も同様です。

**適用範囲。** 法則は単純な具体化ごとに述べられています。多相トラバーサルの*混合*した具体化の整合性はさらに別の義務です -- パラメトリックなファミリー (型パラメータを決して調べないコールバック) では成り立ち、強制はされません。`Lens` の法則を参照してください。


#### 例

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


### Setter

変更専用のオプティクス: 焦点に関数を適用できますが、読み出しもゼロからの構築もできません。焦点は 0 個でも 1 個でも多数でもかまいません。


#### 構造体定義

```rust,ignore
pub struct Setter<S, T, A, B> {
    modify: Arc<dyn Fn(S, &dyn Fn(A) -> B) -> T + Send + Sync>,
}

pub type SimpleSetter<S, A> = Setter<S, S, A, A>;
```


#### メソッド

```rust,ignore
impl<S, T, A, B> Setter<S, T, A, B> {
    pub fn new(
        modify: impl Fn(S, &dyn Fn(A) -> B) -> T + Send + Sync + 'static,
    ) -> Self;
    pub fn over(&self, s: S, f: impl Fn(A) -> B) -> T;
    pub fn set(&self, s: S, b: B) -> T where B: Clone;
    pub fn then<X, Y, I>(self, inner: I) -> Setter<S, T, X, Y>
    where
        I: Into<Setter<A, B, X, Y>>,
        S: 'static, T: 'static, A: 'static, B: 'static,
        X: 'static, Y: 'static;
}
```

`Setter` に `transform` はありません: 保持するのはひとつのコールバックであり、プロ関手エンコードされたオプティクスではないからです。変更できるすべてのファミリーが変換できます (`Iso::to_setter`、`Lens::to_setter`、`Prism::to_setter`、`Traversal::to_setter`)。`then` は `Setter<A, B, X, Y>` に変換できるものを受け取るので、`Setter ∘ Lens` や `Setter ∘ Prism` は内側のオプティクスの変換によって成立します。


#### 法則

`over` はモノイド `(A -> A, 合成, 恒等)` の `S` への作用です。単純な setter (`SimpleSetter<S, A>`) について、`s: S`、`f, g: A -> A` として:

1. Identity: `setter.over(s, |x| x) == s`
2. Composition: `setter.over(setter.over(s, f), g) == setter.over(s, |x| g(f(x)))`

恒等だけでは足りません — `|s, f| s + 2 * (f(s) - s)` は恒等を満たし、法則 2 に違反します。setter は*変更専用*で、焦点は 0 個でも 1 個でも多数でもかまいません; `Review` は構築専用のオプティクスです。どちらの法則も強制されません。法則は単純な具体化ごとに述べられており、多相 setter の混合した具体化の整合性はさらに別の義務です (`Lens` の法則を参照)。


#### 例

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


### Fold

読み取り専用の多焦点オプティクス: 変更能力を持たない `Traversal` のようなもので、読み取り専用アクセスが可能にする集約メソッドを備えます。


#### 構造体定義

```rust,ignore
pub struct Fold<S, A> {
    fold_fn: Arc<dyn Fn(&S) -> Vec<A> + Send + Sync>,
}
```


#### メソッド

```rust,ignore
impl<S, A> Fold<S, A> {
    pub fn new(fold_fn: impl Fn(&S) -> Vec<A> + Send + Sync + 'static) -> Self;
    pub fn get_all(&self, s: &S) -> Vec<A>;
    pub fn fold_map<R: Monoid>(&self, s: &S, f: impl Fn(A) -> R) -> R;
    pub fn any(&self, s: &S, f: impl Fn(&A) -> bool) -> bool;
    pub fn all(&self, s: &S, f: impl Fn(&A) -> bool) -> bool;
    pub fn find(&self, s: &S, f: impl Fn(&A) -> bool) -> Option<A>;
    pub fn length(&self, s: &S) -> usize;
    pub fn then<B, I>(self, inner: I) -> Fold<S, B>
    where
        I: Into<Fold<A, B>>,
        S: 'static, A: 'static, B: 'static;
}
```

`fold_map` は各焦点を `Monoid` の値に写して結合します; `any`、`all`、`find`、`length` は同じ列挙の上の便利なラッパーです。Fold は `Lens::to_fold`、`Prism::to_fold`、`Traversal::to_fold`、`Getter::to_fold`、`Iso::to_fold` から得られ、`then` は `Fold<A, B>` に変換できるものを受け取ります。


#### 法則

`get_all` は純粋で全域、順序付けられ、有限な列挙であり、`fold_map` はその列挙をちょうど左から折りたたみます。これを言い表す二つの事実が、lawful な `Monoid` `R` すべてに対して成り立ちます:

1. **列挙**: `fold_map(&s, |a| vec![a]) == get_all(&s)`（`Vec<A>` モノイドにおいて）。`Vec<A>` は焦点の自由モノイドであり、その連結は可換ではないため、この一つの等式が「どの焦点を、どの順で折りたたむか」を固定します。
2. **準同型**: `fold_map` はすべてのモノイド射 `h: R → Q`（`h(R::empty()) == Q::empty()` かつ `h(x.combine(y)) == h(x).combine(h(y))` を満たす関数）を保ちます: `h(fold_map(&s, f)) == fold_map(&s, |a| h(f(a)))`。

この二つを合わせると `fold_map` はすべての `f` に対して定まります。「リスト上で `f` を折りたたむ」ことはモノイド射 `Vec<A> → R` なので、2 を適用してから 1 を使うと、`fold_map(&s, f)` は `get_all(&s)` 上の `f` の左フォールドになります。

`R` が*可換*ならば、さらに各点ごとに分割できます:

`fold_map(&s, |a| f(a).combine(g(a))) == fold_map(&s, f).combine(fold_map(&s, g))`。

可換でなければこの等式は偽です: `String` で焦点が `[1, 2]`、`f(a) = "<a>"`、`g(a) = "[a]"` のとき、左辺は `"<1>[1]<2>[2]"`、右辺は `"<1><2>[1][2]"` になります。`any`、`all`、`find`、`length` は `get_all` から導かれます。


#### 例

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


### Getter

ソースからちょうどひとつの焦点を抽出する読み取り専用オプティクス — 変更能力を持たないレンズの getter 半分です。`transform` はありません。


#### 構造体定義

```rust,ignore
pub struct Getter<S, A> {
    get: Arc<dyn Fn(&S) -> A + Send + Sync>,
}
```


#### メソッド

```rust,ignore
impl<S, A> Getter<S, A> {
    pub fn new(get: impl Fn(&S) -> A + Send + Sync + 'static) -> Self;
    pub fn get(&self, s: &S) -> A;
    pub fn then<B, I>(self, inner: I) -> Getter<S, B>
    where
        I: Into<Getter<A, B>>,
        S: 'static, A: 'static, B: 'static;
    pub fn to_fold(&self) -> Fold<S, A> where S: 'static, A: 'static;
}
```


#### 法則

純粋で全域な関数であること以外にありません。`then` は通常の関数合成であり、その恒等と結合性を持ちます。(`Getter` は読み取り専用でちょうどひとつの焦点を持ち、`Review` は書き込み専用の構築です。)


#### 例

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


### Review

値から対象を構築する書き込み専用オプティクス — 一致能力を持たないプリズムまたは同型の構築半分です。`transform` はありません。


#### 構造体定義

```rust,ignore
pub struct Review<T, B> {
    build: Arc<dyn Fn(B) -> T + Send + Sync>,
}
```


#### メソッド

```rust,ignore
impl<T, B> Review<T, B> {
    pub fn new(build: impl Fn(B) -> T + Send + Sync + 'static) -> Self;
    pub fn review(&self, b: B) -> T;
    pub fn then<C, I>(self, inner: I) -> Review<T, C>
    where
        I: Into<Review<B, C>>,
        T: 'static, B: 'static, C: 'static;
}
```


#### 法則

純粋で全域な関数であること以外にありません。`then` は通常の関数合成であり、その恒等と結合性を持ちます。(`Getter` は読み取り専用でちょうどひとつの焦点を持ち、`Review` は書き込み専用の構築です。)


#### 例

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


## 合成とラティス

`then` が合成演算子であり、**ファミリー内で閉じています**: どのファミリーでも同じファミリーを返し、そこへ変換できるもの (`impl Into<Family>`) を受け取ります。`Lens::then` は `Lens` を、`Prism::then` は `Prism` を、`Traversal::then` は `Traversal` を返し、以下同様です — したがって合成結果が `transform` を失うことはなく、覚えるべき別の「合成済み」型もありません。`Lens::then` は `impl Into<Lens<A, B, X, Y>>` を受け取ります; `Iso` はすべてのファミリーに変換できるので、`lens.then(iso)` は `Lens` です。合成は結合的です: 構成要素がそれぞれの法則を満たすとき、`(a.then(b)).then(c)` と `a.then(b.then(c))` は観測的に一致します。

ファミリーを**またぐ**合成には単一の答えがありません。二つのファミリーの厳密な join は、しばしばこのクレートが名前を持たないファミリーになるからです。ドクトリンは次のとおりです:

**外側のオプティクスを結果ファミリーへ弱め、同じファミリーで合成する。**

join に名前がある場合は厳密です:

- `Lens ∘ Getter = Getter` — `lens.to_getter().then(getter)`
- `Lens ∘ Fold = Fold`、`Lens ∘ Setter = Setter` — 同様に `to_fold` / `to_setter` 経由
- `Prism ∘ Review = Review` — `prism.to_review().then(review)`
- `Traversal ∘ Getter = Fold` — `trav.to_fold().then(getter.to_fold())`
- `Iso ∘ X = X` と `X ∘ Iso = X` — `Iso` はすべてのファミリーに変換できます

`Lens ∘ Prism` と `Prism ∘ Lens` の厳密な join は **affine traversal** (高々ひとつの焦点、`Strong + Choice`) であり、`Prism ∘ Getter` と `Getter ∘ Prism` の厳密な join は **affine fold** (高々ひとつの焦点、読み取り専用) です。どちらもこのクレートが名前を持たないファミリーです。これらはそれぞれ `Traversal` と `Fold` を通して合成され、それは*意図的な弱化*であって厳密性の主張ではありません: `lens.to_traversal().then(prism)`、`prism.to_fold().then(getter.to_fold())`。`Traversal` は `Lens` と `Prism` の「join」ではなく、`Fold` も `Prism` と `Getter` の「join」ではなく、合成を表現できる、このクレートが持つファミリーであり、「焦点が高々ひとつ」という情報を失います。

行が外側のオプティクス、列が内側のオプティクスです。`A` は affine traversal、`Q` は affine fold (どちらもここでは無名) を表し、`—` は意味のある合成がないことを表します。

```text
          | Iso       | Lens      | Prism     | Traversal | Getter | Review | Setter | Fold
----------+-----------+-----------+-----------+-----------+--------+--------+--------+-----
Iso       | Iso       | Lens      | Prism     | Traversal | Getter | Review | Setter | Fold
Lens      | Lens      | Lens      | A→Trav    | Traversal | Getter | —      | Setter | Fold
Prism     | Prism     | A→Trav    | Prism     | Traversal | Q→Fold | Review | Setter | Fold
Traversal | Traversal | Traversal | Traversal | Traversal | Fold   | —      | Setter | Fold
Getter    | Getter    | Getter    | Q→Fold    | Fold      | Getter | —      | —      | Fold
Review    | Review    | —         | Review    | —         | —      | Review | —      | —
Setter    | Setter    | Setter    | Setter    | Setter    | —      | —      | Setter | —
Fold      | Fold      | Fold      | Fold      | Fold      | Fold   | —      | —      | Fold
```

合成の例を二つ。まず `Lens ∘ Lens` で、ファミリー内で閉じています:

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

次に `Lens ∘ Prism` で、`Traversal` へ弱化します — 一致と不一致の両方を示します:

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


## 変換

オプティクスはラティスを形成し、その各辺は二度利用できます: `impl From<Outer> for Inner` (したがって `Inner::from(outer)` と `.into()` が使えます) として、そして外側の型の名前付き `to_*` メソッドとして。両者の結果は一致します — `to_*` メソッドは `From` の辺に委譲するか、同じ保持済みコールバックを直接共有するかだからです — したがって下の境界は両方をカバーします。

| From        | To          | Bound on the edge                                              | Method         |
|-------------|-------------|----------------------------------------------------------------|----------------|
| `Iso`       | `Lens`      | `T: 'static, B: 'static`                                       | `to_lens`      |
| `Iso`       | `Prism`     | `S: 'static, A: 'static`                                       | `to_prism`     |
| `Iso`       | `Traversal` | `S: 'static, T: 'static, A: 'static, B: 'static`               | `to_traversal` |
| `Iso`       | `Getter`    | none                                                          | `to_getter`    |
| `Iso`       | `Review`    | none                                                          | `to_review`    |
| `Iso`       | `Setter`    | `S: 'static, T: 'static, A: 'static, B: 'static`               | `to_setter`    |
| `Iso`       | `Fold`      | `S: 'static, A: 'static`                                       | `to_fold`      |
| `Lens`      | `Getter`    | none                                                          | `to_getter`    |
| `Lens`      | `Setter`    | `S: 'static, T: 'static, A: 'static, B: 'static`               | `to_setter`    |
| `Lens`      | `Traversal` | `S: 'static, T: 'static, A: 'static, B: 'static`               | `to_traversal` |
| `Lens`      | `Fold`      | `S: 'static, A: 'static`                                       | `to_fold`      |
| `Prism`     | `Review`    | none                                                          | `to_review`    |
| `Prism`     | `Setter`    | `S: 'static, T: 'static, A: 'static, B: 'static`               | `to_setter`    |
| `Prism`     | `Traversal` | `S: Clone + 'static, T: 'static, A: 'static, B: 'static`       | `to_traversal` |
| `Prism`     | `Fold`      | `S: Clone + 'static, T: 'static, A: 'static`                   | `to_fold`      |
| `Traversal` | `Setter`    | none                                                          | `to_setter`    |
| `Traversal` | `Fold`      | none                                                          | `to_fold`      |
| `Getter`    | `Fold`      | `S: 'static, A: 'static`                                       | `to_fold`      |

境界の背後にある規則は機械的です。コンストラクタは型パラメータに**一切**の境界を課しません (`new` は `impl Fn … + Send + Sync + 'static` を受け取り、残りはクロージャ自身のシグネチャが決めます)。変換が `'static` を必要とするのは、それらの型をシグネチャに含む**新しい**クロージャを構築するときちょうどです — たとえば `Lens -> Setter` は getter と setter から修飾関数を構築するので、四つの型すべてが `'static` でなければなりません。変換がすでに保持されているコールバックを*共有*するだけなら、境界はまったく不要です: `Traversal::to_setter` と `Traversal::to_fold` は保持している `Arc` をひとつ移すだけで、`Iso::to_getter`、`Iso::to_review`、`Lens::to_getter`、`Prism::to_review` も同様です; `Iso::to_lens` は forward コールバックをそのまま移すので (`S` と `A` は制約されません)、`Iso::to_prism` は backward コールバックをそのまま移します (`T` と `B` は制約されません)。

`Prism` の読み取り専用の辺だけが `Clone` を要求し、クローン可能でなければならないのは**ソース**であってオプティクスの他の型パラメータではありません: マッチャは `S` を消費するので、すべての読み取り経路 (`preview`、`to_traversal`、`to_fold`) はソースをクローンして渡します。このクレートの変換でそれ以外の型パラメータに `Clone` を要求するものはなく、オプティクス自体に `Clone` を要求するものもありません — オプティクスのクローンは `Arc` を共有するだけで、何にも制約されません。


Karpal は Apache-2.0 + CLA でライセンスされています。[GitHub で見る](https://github.com/Industrial-Algebra/Karpal)。
