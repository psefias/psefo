//! The tree of a Psefo text. Serialized, it is the JSON of psefo/1: two notations of one tree.
use indexmap::IndexMap;
use serde::{Deserialize, Serialize, Serializer};
use serde_json::Value;

/// Column → a value, or a list of accepted values.
pub type Filter = IndexMap<String, Value>;
pub type Names = IndexMap<String, String>;

/// A number written as JSON writes it: 5, not 5.0.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(transparent)]
pub struct Num(pub f64);
impl Num {
    pub fn json(self) -> Value {
        if self.0.fract() == 0.0 && self.0.abs() < 9e15 { Value::from(self.0 as i64) } else { Value::from(self.0) }
    }
}
impl Serialize for Num {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.json().serialize(s)
    }
}
impl std::fmt::Display for Num {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.json())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Period {
    pub covers: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_as_of: Option<String>,
    pub name: Names,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Lack {
    pub key: Value,
    pub name: String,
    #[serde(rename = "in", skip_serializing_if = "Option::is_none")]
    pub scope: Option<Filter>,
    pub because: String,
}
/// Bounded deterministic `N:1` / `1:1` equi-join attached to a universe or measure (`join "right" on left = right [prefix "p_"]`).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Join {
    pub table: String,
    pub on_left: String,
    pub on_right: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub prefix: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Universe {
    pub data: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joins: Vec<Join>,
    #[serde(rename = "for", skip_serializing_if = "Option::is_none")]
    pub only: Option<Filter>,
    pub key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub size: u64,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub sizes: IndexMap<String, IndexMap<String, u64>>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub key_in: IndexMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lacks: Vec<Lack>,
    pub name: Names,
}
impl Universe {
    /// How many entities there are inside a filter; none when the vocabulary does not say.
    pub fn expected(&self, scope: Option<&Filter>) -> Option<u64> {
        let Some(f) = scope.filter(|f| !f.is_empty()) else { return Some(self.size) };
        let (column, v) = f.first().filter(|_| f.len() == 1)?;
        if let Value::Object(o) = v
            && column == &self.key
            && let (Some(a), Some(b)) = (o.get("from").and_then(Value::as_i64), o.get("to").and_then(Value::as_i64))
            && b >= a
        {
            return b.abs_diff(a).checked_add(1);
        }
        if v.is_array() || v.is_object() {
            return None;
        }
        self.sizes.get(column)?.get(&crate::rows::text(v)).copied()
    }
    /// The column that holds the key in another dataset.
    pub fn key_in(&self, data: &str) -> &str {
        self.key_in.get(data).unwrap_or(&self.key)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(untagged)]
pub enum Columns {
    One(String),
    Sum(Vec<String>),
}
impl Columns {
    pub fn list(&self) -> &[String] {
        match self {
            Self::One(c) => std::slice::from_ref(c),
            Self::Sum(cs) => cs,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Leader {
    pub by: String,
    pub of: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Absent {
    pub value: u8,
    pub because: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Partial {
    pub because: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_by: Option<String>,
}
/// The time of a measure: a period by name, or a column of the data with one value for each year, month…
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(untagged)]
pub enum When {
    Named(String),
    Each { each: String },
}
impl When {
    pub fn named(&self) -> Option<&String> {
        if let Self::Named(p) = self { Some(p) } else { None }
    }
    pub fn each(&self) -> Option<&str> {
        if let Self::Each { each } = self { Some(each) } else { None }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum DerivedOp {
    ShareOf,
    Ratio,
    Minus,
    Plus,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct DerivedPart {
    #[serde(flatten)]
    pub scalar: Scalar,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub over: Option<(u64, String)>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Derived {
    pub left: DerivedPart,
    pub op: DerivedOp,
    pub right: DerivedPart,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Measure {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub data: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joins: Vec<Join>,
    #[serde(rename = "for", skip_serializing_if = "Option::is_none")]
    pub only: Option<Filter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ratio: Option<(Columns, Columns)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sum: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rows: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leader: Option<Leader>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub derived: Option<Derived>,
    pub unit: String,
    /// The unit as each language says it.
    #[serde(default, rename = "unitNames", skip_serializing_if = "IndexMap::is_empty")]
    pub unit_names: Names,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    pub period: When,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rounded: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub absent: Option<Absent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub partial: Option<Partial>,
    pub name: Names,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Term {
    #[serde(rename = "where")]
    pub conditions: Vec<Condition>,
    pub name: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub wording: IndexMap<String, Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub computed_in: Option<String>,
}

/// A sort of things that have a name of their own: a law, a party.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ThingKind {
    pub name: Names,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short: Option<Short>,
    /// What goes between the name and the number, in full: "nº".
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub number: Names,
    /// What goes before it when a part of it is said in full: "da", in "artigo 5 da Lei 11.445".
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub of: Names,
    /// Other ways to write it, which are read and never printed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<String>,
}
/// The short name of a kind: one for every language, or one in each.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(untagged)]
pub enum Short {
    One(String),
    Each(Names),
}
/// How a thing may relate to another, and the verb that says it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Tie {
    pub from: Vec<String>,
    pub to: Vec<String>,
    pub says: Names,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inverse: Option<Inverse>,
}
/// The same relation said from its other side.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Inverse {
    pub name: String,
    pub says: Names,
}
/// The form of a statement that a rule needs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(untagged)]
pub enum Needed {
    /// A conclusion by a rule, with the values its words had: `by reads_more a "?x", b "?y"`.
    Concluded {
        by: String,
        with: IndexMap<String, Value>,
    },
    Claim(Box<Entry>),
}
/// A step that a book may take many times: when claims of these forms hold, these words may be said. The program does not
/// prove the rule, which `trust` names; it does check that each conclusion by it has claims of these forms.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Rule {
    /// The forms, in order. A cell that starts with "?" stands for any value, the same one everywhere in the rule.
    pub when: Vec<Needed>,
    /// What follows, with `{a}` for the value of "?a".
    pub says: Names,
    pub because: String,
}
/// A thing with a name of its own, where it is read, and the others it relates to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Thing {
    pub kind: String,
    /// Its number or its name: "900/2019".
    pub is: String,
    /// The thing it is a part of: the law of an article.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<String>,
    /// Its whole name, where it is not its kind and `is`: "Instituto Brasileiro de Geografia e Estatística".
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub full: Names,
    /// What goes before it, where it is not what its kind has: "da" Bahia, "do" Paraná.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub before: Names,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<String>,
    #[serde(flatten)]
    pub origin: Origin,
    /// The book of Psefo it is, by its name: a volume of the shelf.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub book: Option<String>,
    /// The first day it was, and the last. With no last day, it still is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deprecated: Option<Deprecated>,
    /// What who reads the catalogue has to know. No text prints it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub relations: IndexMap<String, Vec<String>>,
}
/// A name that texts stop using. It is of the name, and not of what it names: a party that ended has `until`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Deprecated {
    /// The thing to say in its place.
    #[serde(rename = "use", default, skip_serializing_if = "Option::is_none")]
    pub instead: Option<String>,
    pub because: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Scalar {
    pub measure: String,
    #[serde(rename = "for", skip_serializing_if = "Option::is_none")]
    pub only: Option<Filter>,
}
/// One number for many entities, each with its own value. Without it, the value of them all together.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum Summary {
    Mean,
    WeightedMean(Scalar),
    Median,
    Percentile(Num),
    Highest,
    Lowest,
}
/// The first (or last) n entities of a universe by a measure.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Top {
    pub n: u64,
    pub by: Scalar,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bottom: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Quantity {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<Summary>,
    #[serde(flatten)]
    pub scalar: Scalar,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<Filter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub over: Option<String>,
    #[serde(rename = "in", skip_serializing_if = "Option::is_none")]
    pub scope: Option<Filter>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub except: Vec<Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subset: Vec<Condition>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top: Option<Top>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(untagged)]
pub enum Operand {
    Number(Num),
    Exact { exact: String },
    Ratio { ratio: (Num, Num) },
    ValueOf { number: String },
    Quantity(Box<Quantity>),
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Bounds {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gt: Option<Operand>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gte: Option<Operand>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lt: Option<Operand>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lte: Option<Operand>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub equals: Option<Operand>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Gt,
    Gte,
    Lt,
    Lte,
    Equals,
}
impl Sign {
    pub fn mark(self) -> &'static str {
        match self {
            Self::Gt => ">",
            Self::Gte => ">=",
            Self::Lt => "<",
            Self::Lte => "<=",
            Self::Equals => "=",
        }
    }
    pub fn from_mark(s: &str) -> Option<Self> {
        [Self::Gt, Self::Gte, Self::Lt, Self::Lte, Self::Equals].into_iter().find(|x| x.mark() == s)
    }
}
impl Bounds {
    pub fn slot(&mut self, s: Sign) -> &mut Option<Operand> {
        match s {
            Sign::Gt => &mut self.gt,
            Sign::Gte => &mut self.gte,
            Sign::Lt => &mut self.lt,
            Sign::Lte => &mut self.lte,
            Sign::Equals => &mut self.equals,
        }
    }
    pub fn given(&self) -> impl Iterator<Item = (Sign, &Operand)> {
        [(Sign::Gt, &self.gt), (Sign::Gte, &self.gte), (Sign::Lt, &self.lt), (Sign::Lte, &self.lte), (Sign::Equals, &self.equals)]
            .into_iter()
            .filter_map(|(s, o)| o.as_ref().map(|o| (s, o)))
    }
    pub fn is_empty(&self) -> bool {
        self.given().next().is_none()
    }
}
/// One name or several.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(untagged)]
pub enum OneOrMore {
    One(String),
    More(Vec<String>),
}
impl OneOrMore {
    pub fn list(&self) -> &[String] {
        match self {
            Self::One(s) => std::slice::from_ref(s),
            Self::More(v) => v,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Measured {
    #[serde(flatten)]
    pub scalar: Scalar,
    #[serde(flatten)]
    pub bounds: Bounds,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is: Option<OneOrMore>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub among: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tied: bool,
    /// Another measure at the same entity: a text equal to it, or different from it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub against: Option<Against>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decimals: Option<u32>,
}
impl Measured {
    pub fn named(&self) -> bool {
        self.is.is_some() || self.among.is_some() || self.tied
    }
    /// The measures the condition reads, without those of its limits.
    pub fn scalars(&self) -> impl Iterator<Item = &Scalar> {
        std::iter::once(&self.scalar).chain(self.against.iter().map(|a| &a.scalar))
    }
}
/// The other side of a condition that compares two texts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Against {
    /// Only equal or different: texts have no order.
    pub is: Relation,
    #[serde(flatten)]
    pub scalar: Scalar,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Rise,
    Fall,
    Change,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum MoveUnit {
    Units,
    Percent,
    Points,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Movement {
    pub direction: Direction,
    #[serde(flatten)]
    pub scalar: Scalar,
    pub from: Filter,
    pub to: Filter,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(untagged)]
pub enum Condition {
    Not {
        not: Box<Condition>,
    },
    And {
        and: Vec<Condition>,
    },
    Or {
        or: Vec<Condition>,
    },
    Term {
        term: String,
    },
    Row {
        row: Vec<Measured>,
    },
    Previous {
        direction: Direction,
        #[serde(flatten)]
        scalar: Scalar,
        previous: String,
        #[serde(flatten)]
        bounds: Bounds,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        percent: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        decimals: Option<u32>,
    },
    Change {
        from: Scalar,
        to: Scalar,
        #[serde(flatten)]
        bounds: Bounds,
        #[serde(skip_serializing_if = "Option::is_none")]
        decimals: Option<u32>,
    },
    Measured(Measured),
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Set {
    pub over: String,
    #[serde(rename = "in", skip_serializing_if = "Option::is_none")]
    pub scope: Option<Filter>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub except: Vec<Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subset: Vec<Condition>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(untagged)]
pub enum By {
    Change { from: Scalar, to: Scalar },
    Value(Scalar),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum CountAs {
    Number,
    Percent,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Order {
    Highest,
    Lowest,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Relation {
    Greater,
    Less,
    Equal,
    /// Of two texts only.
    Different,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum ChangeAs {
    Points,
    Percent,
    Times,
}

/// One archived search performed to establish documentary absence (`absence` / `not_informed`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SearchLog {
    pub query: String,
    pub url: String,
    pub sha256: String,
    pub at: String,
    #[serde(rename = "in", skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "op", rename_all = "lowercase")]
pub enum Claim {
    Value {
        of: Quantity,
        #[serde(skip_serializing_if = "Option::is_none")]
        is: Option<Bounds>,
        #[serde(skip_serializing_if = "Option::is_none")]
        text: Option<OneOrMore>,
    },
    Count {
        #[serde(flatten)]
        set: Set,
        #[serde(rename = "where")]
        conditions: Vec<Condition>,
        #[serde(rename = "as", skip_serializing_if = "Option::is_none")]
        unit: Option<CountAs>,
        #[serde(skip_serializing_if = "Option::is_none")]
        is: Option<Bounds>,
    },
    Every {
        #[serde(flatten)]
        set: Set,
        #[serde(rename = "where")]
        conditions: Vec<Condition>,
    },
    Some {
        #[serde(flatten)]
        set: Set,
        #[serde(rename = "where")]
        conditions: Vec<Condition>,
    },
    None {
        #[serde(flatten)]
        set: Set,
        #[serde(rename = "where")]
        conditions: Vec<Condition>,
    },
    Most {
        #[serde(flatten)]
        set: Set,
        #[serde(rename = "where")]
        conditions: Vec<Condition>,
    },
    Only {
        #[serde(flatten)]
        set: Set,
        #[serde(rename = "where")]
        conditions: Vec<Condition>,
        who: Vec<Value>,
    },
    Rank {
        #[serde(flatten)]
        set: Set,
        by: By,
        order: Order,
        who: Value,
        position: u64,
        ties: Vec<Value>,
        #[serde(skip_serializing_if = "Option::is_none")]
        decimals: Option<u32>,
    },
    Compare {
        left: Quantity,
        right: Quantity,
        is: Relation,
        #[serde(skip_serializing_if = "Option::is_none")]
        decimals: Option<u32>,
    },
    Change {
        from: Quantity,
        to: Quantity,
        #[serde(rename = "as")]
        unit: ChangeAs,
        /// The direction said, and proved: a fall is stated without its sign.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        direction: Option<Direction>,
        #[serde(skip_serializing_if = "Option::is_none")]
        is: Option<Bounds>,
    },
    Times {
        left: Quantity,
        right: Quantity,
        #[serde(skip_serializing_if = "Option::is_none")]
        is: Option<Bounds>,
    },
    /// How much the left has more than the right (or less, as said), in their unit or in percent of the right.
    Difference {
        left: Quantity,
        right: Quantity,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        less: bool,
        #[serde(default, rename = "as", skip_serializing_if = "Option::is_none")]
        unit: Option<CountAs>,
        #[serde(skip_serializing_if = "Option::is_none")]
        is: Option<Bounds>,
    },
    Share {
        part: Quantity,
        whole: Quantity,
        #[serde(skip_serializing_if = "Option::is_none")]
        is: Option<Bounds>,
    },
    Movement {
        #[serde(flatten)]
        movement: Movement,
        #[serde(rename = "as")]
        unit: MoveUnit,
        #[serde(skip_serializing_if = "Option::is_none")]
        is: Option<Bounds>,
    },
    #[serde(rename = "compare_movements")]
    CompareMovements {
        left: Movement,
        right: Movement,
        is: Relation,
        #[serde(skip_serializing_if = "Option::is_none")]
        decimals: Option<u32>,
    },
    /// Verbatim or NFC/whitespace-normalized quote over an archived text verified by SHA-256.
    Quote {
        text: String,
        #[serde(rename = "in")]
        doc: String,
        text_sha256: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        normalize: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        offset: Option<u64>,
        /// Who said it: the archived text has the name too.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        said_by: Option<String>,
        /// The day it was said.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<String>,
        /// The same words in the other languages of the text.
        #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
        translated: Names,
    },
    /// Verified documentary absence / `not_informed` backed by hashed search logs.
    Absence {
        target: String,
        searches: Vec<SearchLog>,
        #[serde(skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
    /// Verifiable archived citation (DOI / URL + archived snapshot SHA-256).
    Reference {
        citation: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        doi: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        url: Option<String>,
        snapshot_sha256: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        accessed: Option<String>,
        #[serde(rename = "in", skip_serializing_if = "Option::is_none")]
        doc: Option<String>,
    },
    /// Human coder review / adjudication with exact rational agreement checking.
    Adjudication {
        subject: String,
        coders: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        verdicts: Vec<String>,
        decision: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        adjudicator: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        at: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        agreed: Option<u64>,
        #[serde(skip_serializing_if = "Option::is_none")]
        total: Option<u64>,
        #[serde(skip_serializing_if = "Option::is_none")]
        min_agreement: Option<Num>,
    },
}
impl Claim {
    pub fn op(&self) -> &'static str {
        match self {
            Self::Value { .. } => "value",
            Self::Count { .. } => "count",
            Self::Every { .. } => "every",
            Self::Some { .. } => "some",
            Self::None { .. } => "none",
            Self::Most { .. } => "most",
            Self::Only { .. } => "only",
            Self::Rank { .. } => "rank",
            Self::Compare { .. } => "compare",
            Self::Change { .. } => "change",
            Self::Times { .. } => "times",
            Self::Difference { .. } => "difference",
            Self::Share { .. } => "share",
            Self::Movement { .. } => "movement",
            Self::CompareMovements { .. } => "compare_movements",
            Self::Quote { .. } => "quote",
            Self::Absence { .. } => "absence",
            Self::Reference { .. } => "reference",
            Self::Adjudication { .. } => "adjudication",
        }
    }
    pub fn set(&self) -> Option<&Set> {
        match self {
            Self::Count { set, .. }
            | Self::Every { set, .. }
            | Self::Some { set, .. }
            | Self::None { set, .. }
            | Self::Most { set, .. }
            | Self::Only { set, .. }
            | Self::Rank { set, .. } => Some(set),
            _ => None,
        }
    }
    pub fn conditions(&self) -> &[Condition] {
        match self {
            Self::Count { conditions, .. }
            | Self::Every { conditions, .. }
            | Self::Some { conditions, .. }
            | Self::None { conditions, .. }
            | Self::Most { conditions, .. }
            | Self::Only { conditions, .. } => conditions,
            _ => &[],
        }
    }
    pub fn quantities(&self) -> Vec<&Quantity> {
        match self {
            Self::Value { of, .. } => vec![of],
            Self::Compare { left, right, .. } | Self::Times { left, right, .. } | Self::Difference { left, right, .. } => {
                vec![left, right]
            }
            Self::Share { part, whole, .. } => vec![part, whole],
            Self::Change { from, to, .. } => vec![from, to],
            _ => vec![],
        }
    }
    pub fn limits(&self) -> Option<&Bounds> {
        match self {
            Self::Value { is, .. }
            | Self::Count { is, .. }
            | Self::Change { is, .. }
            | Self::Times { is, .. }
            | Self::Difference { is, .. }
            | Self::Share { is, .. }
            | Self::Movement { is, .. } => is.as_ref(),
            _ => None,
        }
    }
}

/// The database the data were frozen from: its version, the snapshot of each table, and what is prepared before the queries.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Database {
    pub frozen_on: String,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub tables: Names,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sql: Option<String>,
}
/// A place outside the files that keeps the rows. The engine never opens it: it says where they are, and `rows_sha256` of
/// the dataset says which they are, so rows that changed there are refused. `kind` is a label the engine does not interpret.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Source {
    pub kind: String,
    pub address: String,
}
/// What a computed dataset was made from, and the print it had then.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ReadFrom {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub print: Option<String>,
}
/// Whether rows that are published later belong to the dataset.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Reach {
    /// The newest there is of this column: older rows are old.
    Latest(String),
    /// It ends where it ends, for this reason.
    Fixed(String),
}
/// A frozen table: where it comes from, the query/collection/rule that made it, and the sha256 of its rows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
// one print at least: without it nothing says which rows they are
#[cfg_attr(feature = "schema", schemars(extend("anyOf" = [
    { "required": ["sha256"], "properties": { "sha256": { "type": "string" } } },
    { "required": ["rowsSha256"], "properties": { "rowsSha256": { "type": "string" } } }
])))]
pub struct Dataset {
    #[serde(flatten)]
    pub origin: Origin,
    /// How the frozen rows are kept. Parquet is the default; other formats use the same `rows_sha256`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub storage: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub database: Option<String>,
    /// The `source` block that keeps the rows, when they are not only in a file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    pub rows: u64,
    /// The print of the file of the rows, byte by byte.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    /// The print of the rows themselves, the same in any order and in any format.
    #[serde(default, rename = "rowsSha256", skip_serializing_if = "Option::is_none")]
    pub rows_sha256: Option<String>,
    /// The `script` block that made it, when no query did.
    #[serde(default, rename = "madeBy", skip_serializing_if = "Option::is_none")]
    pub made_by: Option<String>,
    /// The datasets and files it was computed from.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reads: Vec<ReadFrom>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach: Option<Reach>,
    /// The totals somebody else published: rows that do not add up to them are refused.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub controls: Vec<Control>,
    /// Who published the data, as the reader is told: the tables and figures that read them are credited from it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub public: Vec<PublicSource>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sql: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collection: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
}
impl Dataset {
    /// The declared print of the rows, or that of their file.
    pub fn print(&self) -> Option<String> {
        self.rows_sha256.clone().or_else(|| self.sha256.clone())
    }
}
/// Who published the data, in the words of each language: institution, survey, what it covers and its table.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PublicSource {
    pub institution: Names,
    pub survey: Names,
    /// A year, a month, a day, or two of them with "/" between.
    pub covers: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table: Option<String>,
}
impl PublicSource {
    /// "National Statistics, Census, 2022, table 4709". None when it does not speak the language.
    pub fn said(&self, language: &str) -> Option<String> {
        let covers = crate::day::span(&self.covers, language).ok()?;
        let table = match language {
            "pt" => "tabela",
            "en" => "table",
            "es" => "tabla",
            "fr" => "tableau",
            _ => "Tabelle",
        };
        let table = self.table.as_ref().map(|t| format!(", {table} {t}")).unwrap_or_default();
        Some(format!("{}, {}, {covers}{table}", self.institution.get(language)?, self.survey.get(language)?))
    }
}
/// What a source outside the data says of a column: its total, `control total people for year 2022 is 203_080_756`, or a
/// limit of every row, `control every price <= 200_000`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Control {
    pub column: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub only: Option<Filter>,
    #[serde(flatten)]
    pub states: Published,
    #[serde(flatten)]
    pub origin: Origin,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(untagged)]
pub enum Published {
    Total {
        is: Num,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        within: Option<Tolerance>,
    },
    /// The limits are numbers, of the column or of the column divided by another in the same row.
    Every {
        every: Bounds,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        per: Option<String>,
    },
}
/// How far from the published total the rows may be, and why they are.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Tolerance {
    pub value: Num,
    /// The value is a percentage of the published total.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub percent: bool,
    pub because: String,
}
/// A source outside the data: who says it, where and when it was read.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Origin {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accessed: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Signature {
    pub by: String,
    pub at: String,
    pub pair: String,
}
/// What the engine recorded of a claim. Only the engine writes it; it is outside every print.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Record {
    pub verdict: crate::eval::Verdict,
    pub at: String,
    pub engine: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
    /// What the checker says about the check, for the people who make the book.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// The version of the database the check ran on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub database: Option<String>,
    /// written, claim, measures, data
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub prints: Names,
    /// The key of every entity the claim names, by universe: who reads without the data needs them.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub entities: IndexMap<String, Filter>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub signatures: IndexMap<String, Signature>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Number,
    Fact,
    Label,
    /// A day, 2026-11-18, that the data give. A day that is only cited has the kind "cited".
    Date,
    Cited,
    Unchecked,
    Gap,
    /// What the writer concludes from other statements: it falls with them.
    Concluded,
}
impl Kind {
    fn is_number(&self) -> bool {
        *self == Self::Number
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Entry {
    #[serde(default, skip_serializing_if = "Kind::is_number")]
    pub kind: Kind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
    /// Exact decimal string when a numeric literal exceeds IEEE-754 f64 exactness (e.g. 20-digit accounting amounts).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exact: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decimals: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub claim: Option<Claim>,
    #[serde(flatten)]
    pub origin: Origin,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// What the text shows when it is not the value: a name in the place of its code, a year without grouping.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub printed: Option<String>,
    /// What the number is, in a few words: "% das cadeiras". A limit of its reading is a note.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// A number that still has a query of its own instead of a claim.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
    /// When who wrote the entry ran its query. The checker's moment is in the record.
    #[serde(rename = "ranAt", skip_serializing_if = "Option::is_none")]
    pub ran_at: Option<String>,
    /// The table the query answers, when the book prints it whole; the value is then how many rows it has.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rows: Option<Vec<Vec<Value>>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub columns: Vec<String>,
    /// The tables of the book these rows go to.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fills: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prelude: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// What a share or a rate is counted in: "valid votes". A claim has it in its measure.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub period: Option<String>,
    /// A number of the text that no data gives: the year of the election before.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub editorial: bool,
    /// Why a sentence is unchecked, or what is missing in a gap.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Where a gap is being solved, for the people who make the book.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub issue: Option<String>,
    /// The claim of another book that proves what is cited: the shelf says whether it still does.
    #[serde(default, rename = "provedIn", skip_serializing_if = "Option::is_none")]
    pub proved_in: Option<ProvedIn>,
    /// The rule a conclusion follows by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
    /// The statements a conclusion is drawn from.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub premises: Vec<String>,
    /// The statements that undo a conclusion when they hold.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unless: Vec<String>,
}
/// A claim of another book.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ProvedIn {
    pub book: String,
    pub claim: String,
}
impl Entry {
    pub fn number(&self) -> Option<f64> {
        self.value.as_ref().and_then(Value::as_f64)
    }
    pub fn exact_rat(&self) -> Option<crate::value::Rat> {
        if let Some(s) = &self.exact {
            return crate::value::Rat::parse_decimal(s);
        }
        self.value.as_ref().and_then(crate::rows::exact)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Vocabulary {
    #[serde(default)]
    pub periods: IndexMap<String, Period>,
    #[serde(default)]
    pub universes: IndexMap<String, Universe>,
    #[serde(default)]
    pub measures: IndexMap<String, Measure>,
    #[serde(default)]
    pub terms: IndexMap<String, Term>,
    /// Names that carry a number of their own (`BR-101`), which the texts may say without a claim.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub named: Vec<String>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub kinds: IndexMap<String, ThingKind>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub relations: IndexMap<String, Tie>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub things: IndexMap<String, Thing>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub rules: IndexMap<String, Rule>,
    /// The packages that came with the texts, for an import to name.
    #[serde(skip)]
    pub packages: crate::pack::Packages,
}
/// What a package says of itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Manifest {
    /// Three numbers: "1.0.0".
    pub version: String,
    pub about: Names,
    /// The packages it imports, with the least version of each.
    pub needs: IndexMap<String, String>,
}
impl Vocabulary {
    pub fn extend(&mut self, other: &Self) {
        self.periods.extend(other.periods.clone());
        self.universes.extend(other.universes.clone());
        self.measures.extend(other.measures.clone());
        self.terms.extend(other.terms.clone());
        self.kinds.extend(other.kinds.clone());
        self.relations.extend(other.relations.clone());
        self.things.extend(other.things.clone());
        self.rules.extend(other.rules.clone());
        self.packages.extend(other.packages.clone());
        self.named.extend(other.named.iter().filter(|n| !self.named.contains(n)).cloned().collect::<Vec<_>>());
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Drawn {
    Line,
    /// The measures one on another, the parts of a whole.
    Area,
    /// Multiple measures stacked as bars, optionally normalized to 100%.
    StackedBars {
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        normalized: bool,
    },
    /// Bars that may go above and below zero (variations / rises and falls).
    Diverging,
    /// Slope chart comparing two points (`from A to B`) across `over`.
    Slope,
    /// Distribution box plot (min, Q1, median, Q3, max) of rows grouped by `by`.
    Box,
    /// Waffle chart (100-unit grid of parts of a whole).
    Waffle {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        columns: Option<u32>,
    },
    /// Treemap of parts of a whole.
    Treemap,
    /// Choropleth map by state (`br-uf`) or municipality (`br-municipality`).
    Map(String),
    /// Proportional symbol map (`br-uf`, `br-municipality`).
    SymbolMap(String),
    /// Animated ranking bar race over a period column (`over`).
    Race,
    Beeswarm,
    Histogram {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bins: Option<u32>,
    },
    DotPlot,
    Donut,
    Pie,
    Marimekko,
    Sankey,
    BubbleMap(String),
    SpikeMap(String),
    Horizon,
    CalendarHeatmap,
    Scatter,
    Difference,
    Ridgeline,
    Pyramid,
    Pack,
    Partition,
    ParallelSets,
    Cartogram(String),
    Hexbin,
    Choropleth(String),
}
impl Drawn {
    /// Whether this form requires multiple measures (`a and b`) as parts of one whole or paired series.
    pub fn multi_measure(&self) -> bool {
        matches!(self, Self::Area | Self::StackedBars { .. } | Self::Marimekko | Self::Difference | Self::Pyramid | Self::Scatter)
    }
    /// Whether this form accepts multiple measures (`a and b`), including multi-series line charts.
    pub fn allows_multi_measure(&self) -> bool {
        self.multi_measure() || matches!(self, Self::Line)
    }
    /// Whether this form represents non-negative parts/counts (cannot draw values below zero).
    pub fn non_negative(&self) -> bool {
        matches!(
            self,
            Self::Area
                | Self::StackedBars { .. }
                | Self::Waffle { .. }
                | Self::Treemap
                | Self::Donut
                | Self::Pie
                | Self::Marimekko
                | Self::Pack
                | Self::Partition
        )
    }
    /// Geographic map name, if this figure is a map variant.
    pub fn map_name(&self) -> Option<&str> {
        match self {
            Self::Map(name)
            | Self::SymbolMap(name)
            | Self::BubbleMap(name)
            | Self::SpikeMap(name)
            | Self::Cartogram(name)
            | Self::Choropleth(name) => Some(name.as_str()),
            _ => None,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Figure {
    #[serde(flatten)]
    pub scalar: Scalar,
    /// The other parts of the whole, of a figure drawn as area or stacked_bars.
    #[serde(default, rename = "and", skip_serializing_if = "Vec::is_empty")]
    pub others: Vec<Scalar>,
    /// How it is drawn, when the columns do not say it.
    #[serde(default, rename = "as", skip_serializing_if = "Option::is_none")]
    pub drawn: Option<Drawn>,
    pub by: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub over: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<Value>,
    /// Where the classes of a map turn, in increasing order: a value equal to a limit is in the class above it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<Num>,
    /// What the figure says of itself, by language; its numbers come from claims, as in the texts.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub titles: Names,
    /// Entities or categories emphasized visually in the figure.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub highlight: Vec<String>,
    /// What the reader is told instead of the name of a column.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub words: IndexMap<String, Names>,
    /// Words of the data as each language says them.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub says: IndexMap<String, Names>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub note: Names,
}
impl Figure {
    /// What it shows, in the order written.
    pub fn scalars(&self) -> impl Iterator<Item = &Scalar> {
        std::iter::once(&self.scalar).chain(&self.others)
    }
}
/// Official Psefia book types accepted in `book ... kind "..."`.
pub const BOOK_KINDS: [&str; 5] = ["ensaio-dados", "atlas-territorial", "guia-indicadores", "relatorio-tematico", "coletanea"];
/// Official output artifacts accepted in `book ... outputs "..."`.
pub const BOOK_OUTPUTS: [&str; 4] = ["cover", "html", "pdf", "epub"];

/// What a book says of itself before its first page: who made it, how it is sold, how it looks. Nothing of it is a claim, so
/// a number a reader is told here comes from one, as in the texts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, rename_all = "camelCase")]
pub struct Front {
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub title: Names,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub subtitle: Names,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub authors: Vec<Names>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub publisher: Option<String>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub series: Names,
    /// Its place in the series.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volume: Option<u64>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub edition: Names,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub published: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub isbn: Option<String>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub license: Names,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub credits: Vec<Credit>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub colophon: Vec<Names>,
    /// What a shop says of it: one sentence, a paragraph and a list.
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub hook: Names,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub blurb: Names,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub highlights: Vec<Names>,
    /// The numbers a shop shows beside it, each from a claim.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub facts: Vec<FrontFact>,
    /// Who it is written for.
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub audience: Names,
    /// The words of the cover under the title.
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub cover: Names,
    /// What the cover shows, for who does not see it.
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub cover_alt: Names,
    /// Path to the vector cover art file (e.g. `cover/drawing.svg`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover_art: Option<String>,
    /// Editorial book type (`ensaio-dados`, `atlas-territorial`, `guia-indicadores`, `relatorio-tematico`, `coletanea`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Output targets to build (`cover`, `html`, `pdf`, `epub`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub outputs: Vec<String>,
    /// Names of the tool that prints the book: its trim size, its style and the colour of its cover.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Credit {
    pub role: Names,
    pub names: Vec<String>,
}
/// A number a shop shows beside a book: `{cities}` and what it counts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct FrontFact {
    pub value: Names,
    pub label: Names,
}
impl Front {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    /// Everything a reader reads of it, and what each is.
    pub fn said(&self) -> Vec<(&'static str, &Names)> {
        let one = [("title", &self.title), ("subtitle", &self.subtitle), ("series", &self.series), ("edition", &self.edition)];
        let shop = [("license", &self.license), ("hook", &self.hook), ("blurb", &self.blurb), ("cover", &self.cover)];
        let mut out: Vec<_> = one.into_iter().chain(shop).filter(|(_, n)| !n.is_empty()).collect();
        out.extend(self.authors.iter().map(|n| ("author", n)));
        out.extend(self.credits.iter().map(|c| ("credit", &c.role)));
        out.extend(self.colophon.iter().map(|n| ("colophon", n)));
        out.extend(self.highlights.iter().map(|n| ("highlight", n)));
        out.extend(self.facts.iter().flat_map(|f| [("fact", &f.value), ("label of a fact", &f.label)]));
        out.extend([("audience", &self.audience), ("cover_alt", &self.cover_alt)].into_iter().filter(|(_, n)| !n.is_empty()));
        out
    }
}
/// Numbers side by side, each a statement of the psefo with its words.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Panel {
    pub titles: Names,
    pub shows: IndexMap<String, Names>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub note: Names,
}
/// A legal or institutional promise cited verbatim (`PromiseText` in books, `promise` in videos).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Promise {
    pub norm: Names,
    pub text: Names,
    pub scope: Names,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub urn: Option<String>,
}
/// Proof badge state of an editorial verdict, cross-checked against its backing claim.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum VerdictState {
    Proved,
    Refuted,
    Pending,
    NotDisclosed,
}
impl VerdictState {
    pub const ALL: [(&str, Self); 4] =
        [("proved", Self::Proved), ("refuted", Self::Refuted), ("pending", Self::Pending), ("not_disclosed", Self::NotDisclosed)];
    pub fn word(self) -> &'static str {
        Self::ALL.iter().find(|(_, s)| *s == self).map_or("", |(w, _)| w)
    }
}
/// An editorial verdict box bound to a verified claim or absence statement of the passage.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct EditorialVerdict {
    pub statement: Names,
    pub of: String,
    pub state: VerdictState,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub detail: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub rule: Names,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta: Option<String>,
}
/// One item in a `limits` block (what the data cannot establish, or a rule step).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct LimitItem {
    pub claim: Names,
    pub reason: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub cue: Names,
}
/// What the data cannot say (`CannotClaim` in books, `limits` in videos).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Limits {
    pub titles: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub badge: Names,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub steps: bool,
    pub items: Vec<LimitItem>,
}
/// Explicit sort order for `table of all` or `dossier of all`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TableOrder {
    pub by: Scalar,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub asc: bool,
}
/// What a column of a table shows: a measure of each row, or a column of the data printed as it is written.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum Shown {
    Measure(Scalar),
    Words(String),
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TableColumn {
    pub shows: Shown,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decimals: Option<u32>,
    /// `beside median`: the median of the entities of the dossier is shown with each value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beside: Option<Beside>,
    pub titles: Names,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Beside {
    Median,
}
/// `with total of all cities in region "N" pt "Norte"`: the same columns, over another set of the universe of the table.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TableTotal {
    #[serde(default, rename = "in", skip_serializing_if = "Option::is_none")]
    pub scope: Option<Filter>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub except: Vec<Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subset: Vec<Condition>,
    pub titles: Names,
}
/// A cell of a written row: a claim of the psefo, or words in each language, which may have slots.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum WrittenCell {
    Claim(String),
    Said(Names),
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct WrittenRow {
    pub titles: Names,
    pub cells: Vec<WrittenCell>,
}
/// The rows of a `table of claims` or a `table of words`. Every row has a cell for each column.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Written {
    /// Whether the cells are words, and not claims.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub words: bool,
    /// The head over the titles of the rows.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub labels: Names,
    pub columns: Vec<Names>,
    pub rows: Vec<WrittenRow>,
}
/// A table of the entities of a universe, or of rows that are written. Its numbers are read from the frozen rows: none is typed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Table {
    pub titles: Names,
    /// The universe of its rows; none when the rows are written.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub over: String,
    #[serde(default, rename = "in", skip_serializing_if = "Option::is_none")]
    pub scope: Option<Filter>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub except: Vec<Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subset: Vec<Condition>,
    /// The first (or last) rows, in order; without it, all of them in the order of the data (or `order`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top: Option<Top>,
    /// Explicit ordering of all rows by a measure.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<TableOrder>,
    /// The reader opens one row at a time: the keys of the rows shown first, the one it opens with before the others.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lookup: Option<Vec<Value>>,
    /// Render as a visual ranking table with inline bars (`RankingTable`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ranking: bool,
    /// Entities emphasized in the table.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub highlight: Vec<Value>,
    /// Computed summary total row (`with total pt "Total" en "Total"`).
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub total: Names,
    /// Rows with the total of other sets, before the total of the table: a subtotal, or the whole beside a part.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub totals: Vec<TableTotal>,
    pub columns: Vec<TableColumn>,
    /// Rows written one by one, of claims or of words, in the place of the entities of a universe.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub written: Option<Written>,
    /// Words of the data as each language says them.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub says: IndexMap<String, Names>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub note: Names,
}
impl Table {
    /// The sentences it says: its title, its note, and the words of its written rows.
    pub fn sentences(&self) -> impl Iterator<Item = &Names> {
        let rows = self.written.iter().filter(|w| w.words).flat_map(|w| &w.rows);
        let cells = rows.flat_map(|r| {
            std::iter::once(&r.titles).chain(r.cells.iter().filter_map(|c| match c {
                WrittenCell::Said(n) => Some(n),
                WrittenCell::Claim(_) => None,
            }))
        });
        [&self.titles, &self.note].into_iter().chain(cells)
    }
}
/// A parametric profile template instantiated for every entity of a universe (e.g. municipality atlas or MP profiles).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Dossier {
    pub titles: Names,
    pub over: String,
    #[serde(rename = "in", skip_serializing_if = "Option::is_none")]
    pub scope: Option<Filter>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub except: Vec<Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subset: Vec<Condition>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top: Option<Top>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<TableOrder>,
    /// Entities offered first to the reader.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub first: Vec<Value>,
    /// Scalar fields and word columns displayed in each entity profile.
    pub fields: Vec<TableColumn>,
    /// Per-entity figures filtered automatically by the entity key.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub figures: Vec<Figure>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub says: IndexMap<String, Names>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub note: Names,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Passage {
    /// The heading printed over it.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub titles: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub entries: IndexMap<String, Entry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub figures: Vec<Figure>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tables: Vec<Table>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub panels: Vec<Panel>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub promises: Vec<Promise>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub verdicts: Vec<EditorialVerdict>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub limits: Vec<Limits>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dossiers: Vec<Dossier>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub texts: IndexMap<String, String>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Section {
    /// What it is, when it is not a chapter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub titles: Names,
    /// What the chapter asks, printed where it opens.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub question: Names,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub contains: Vec<String>,
}
/// A section that is not a chapter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Presentation,
    Method,
    Appendix,
}
impl Role {
    pub const ALL: [(&str, Role); 3] =
        [("presentation", Role::Presentation), ("method", Role::Method), ("appendix", Role::Appendix)];
    pub fn word(self) -> &'static str {
        Self::ALL.iter().find(|(_, r)| *r == self).map_or("", |(w, _)| w)
    }
}
/// Official video aspect ratios accepted in `video ... format "..."`.
pub const VIDEO_FORMATS: [&str; 4] = ["9:16", "4:5", "1:1", "16:9"];
/// Official 27 Brazilian federation units (UFs) accepted in `municipal_map`.
pub const BR_UFS: [&str; 27] = [
    "AC", "AL", "AM", "AP", "BA", "CE", "DF", "ES", "GO", "MA", "MG", "MS", "MT", "PA", "PB", "PE", "PI", "PR", "RJ", "RN", "RO",
    "RR", "RS", "SC", "SE", "SP", "TO",
];

/// Video narration configuration: explicit silent pacing (`none`) or synthesized voice (`voice`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum VideoNarration {
    None {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        wpm: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        min: Option<Num>,
    },
    Voice {
        provider: String,
        model: String,
        voice: String,
        pace: Num,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        style: Option<String>,
    },
}

/// Optional reference from a `video` to an associated `book` (for `cta` inheritance).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct VideoBookRef {
    pub book: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ratio: Option<Num>,
}

/// Top-level `video` block mirroring `book`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Video {
    pub written_in: String,
    pub format: String,
    pub fps: u32,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub title: Names,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub book: Option<VideoBookRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub narration: Option<VideoNarration>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub contains: Vec<String>,
}

/// All 18 video scene kinds (1:1 parity with `SCENE_TYPES`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SceneKind {
    Hook,
    Promise,
    Headline,
    Number,
    Map,
    MunicipalMap,
    City,
    Ranking,
    Method,
    Verdict,
    Limits,
    Chart,
    Trace,
    Windows,
    Chat,
    Terminal,
    Cta,
    Closing,
}
impl SceneKind {
    pub const ALL: [(&str, Self); 18] = [
        ("hook", Self::Hook),
        ("promise", Self::Promise),
        ("headline", Self::Headline),
        ("number", Self::Number),
        ("map", Self::Map),
        ("municipal_map", Self::MunicipalMap),
        ("city", Self::City),
        ("ranking", Self::Ranking),
        ("method", Self::Method),
        ("verdict", Self::Verdict),
        ("limits", Self::Limits),
        ("chart", Self::Chart),
        ("trace", Self::Trace),
        ("windows", Self::Windows),
        ("chat", Self::Chat),
        ("terminal", Self::Terminal),
        ("cta", Self::Cta),
        ("closing", Self::Closing),
    ];
    pub fn word(self) -> &'static str {
        Self::ALL.iter().find(|(_, k)| *k == self).map_or("", |(w, _)| w)
    }
    pub fn is_data_scene(self) -> bool {
        matches!(self, Self::Chart | Self::Map | Self::MunicipalMap | Self::Ranking | Self::Method | Self::Headline | Self::City)
    }
}

/// Callout synchronized to a caption cue word inside a `method` scene.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SceneCallout {
    pub text: Names,
    pub cue: Names,
}

/// Pin/marker on a `municipal_map` scene.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SceneMark {
    pub code: String,
    pub label: Names,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub emphasis: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<(Num, Num)>,
}

/// Step kind inside a `trace` scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum TraceStepKind {
    Number,
    Query,
    Table,
    Source,
    Version,
}
impl TraceStepKind {
    pub const ALL: [(&str, Self); 5] = [
        ("number", Self::Number),
        ("query", Self::Query),
        ("table", Self::Table),
        ("source", Self::Source),
        ("version", Self::Version),
    ];
    pub fn word(self) -> &'static str {
        Self::ALL.iter().find(|(_, k)| *k == self).map_or("", |(w, _)| w)
    }
}

/// One provenance step inside a `trace` scene.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SceneTraceStep {
    pub kind: TraceStepKind,
    pub label: Names,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_dataset: Option<String>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub text: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub note: Names,
}

/// Book call-to-action payload inside a `cta` scene.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SceneCta {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub from_book: bool,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub book_title: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub book_subtitle: Names,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ratio: Option<Num>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub offer: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub button: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub hint: Names,
}

/// Top-level `scene` block mirroring `psefo` for video timelines.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Scene {
    pub kind: SceneKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<Num>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub kicker: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub title: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub lead: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub note: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub entries: IndexMap<String, Entry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub figures: Vec<Figure>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub panels: Vec<Panel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promise: Option<Promise>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verdict: Option<EditorialVerdict>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limits: Option<Limits>,
    // headline / number
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub highlight: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub label: Names,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comparison: Option<String>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub comparison_text: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub comparison_label: Names,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta: Option<String>,
    // map / municipal_map
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uf: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threshold: Option<Num>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zoom: Option<Num>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marks_count: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map_style: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<SceneMark>,
    // city
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity_in: Option<String>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub example: Names,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub before_label: Names,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub after_label: Names,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change: Option<String>,
    // ranking / chart
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u32>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub options: IndexMap<String, String>,
    // method
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub whole: Vec<String>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub part_name: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub rest_name: Names,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub callouts: Vec<SceneCallout>,
    // trace / windows / chat / terminal / cta / closing
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trace_steps: Vec<SceneTraceStep>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub windows: Vec<Names>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub header: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub question: Names,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cta: Option<SceneCta>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub closing_cta: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub prompt: Names,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub signature: Names,
    /// Spoken/caption text by language.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub captions: IndexMap<String, String>,
}
impl Scene {
    pub fn new(kind: SceneKind) -> Self {
        Self {
            kind,
            duration: None,
            kicker: Names::new(),
            title: Names::new(),
            lead: Names::new(),
            note: Names::new(),
            entries: IndexMap::new(),
            figures: vec![],
            panels: vec![],
            promise: None,
            verdict: None,
            limits: None,
            value: None,
            highlight: Names::new(),
            label: Names::new(),
            comparison: None,
            comparison_text: Names::new(),
            comparison_label: Names::new(),
            delta: None,
            uf: None,
            threshold: None,
            zoom: None,
            marks_count: None,
            map_style: None,
            marks: vec![],
            entity_key: None,
            entity_in: None,
            example: Names::new(),
            before: None,
            before_label: Names::new(),
            after: None,
            after_label: Names::new(),
            change: None,
            count: None,
            options: IndexMap::new(),
            part: None,
            whole: vec![],
            part_name: Names::new(),
            rest_name: Names::new(),
            form: None,
            callouts: vec![],
            trace_steps: vec![],
            windows: vec![],
            header: Names::new(),
            question: Names::new(),
            lines: vec![],
            cta: None,
            closing_cta: Names::new(),
            prompt: Names::new(),
            signature: Names::new(),
            captions: IndexMap::new(),
        }
    }
}

/// Sections under one title.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Part {
    pub titles: Names,
    pub contains: Vec<String>,
}

/// What a block `ask` asks.
#[derive(Clone, Debug, PartialEq)]
#[allow(clippy::large_enum_variant)]
pub enum Question {
    /// A claim with a place left open: see `ask::open`.
    One(Entry),
    /// Who is in each place, from one to another, with the value that puts them there.
    Places { set: Set, by: By, order: Order, from: u64, to: u64, decimals: Option<u32> },
    /// The value of each entity of a set.
    Each { scalar: Scalar, set: Set, decimals: Option<u32> },
}
#[derive(Clone, Debug, PartialEq)]
#[allow(clippy::large_enum_variant)]
pub enum Body {
    Defaults {
        source: Option<String>,
        by: Option<String>,
    },
    Import {
        path: String,
    },
    /// An import of a package, by its name; the block has it.
    Package(std::sync::Arc<crate::pack::Import>),
    /// This text is a package.
    Manifest(Manifest),
    Section(Section),
    Part(Part),
    Psefo(Passage),
    Video(Video),
    Scene(Box<Scene>),
    Period(Period),
    Universe(Universe),
    Measure(Measure),
    Term(Term),
    /// Names with a number in them, which is part of the name.
    Named(Vec<String>),
    Kind(ThingKind),
    Relation(Tie),
    Thing(Thing),
    Rule(Rule),
    Entry(Entry),
    Ask(Question),
    Database(Database),
    Source(Source),
    Dataset(Dataset),
    Record(Record),
    Book {
        original: String,
        front: Box<Front>,
        /// Its parts and the sections outside them, in order.
        contains: Vec<String>,
    },
    /// What runs before a query that says `after` its name.
    Prelude {
        sql: String,
    },
    /// What the people who make the book keep of it.
    Desk(crate::desk::Desk),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub id: String,
    pub body: Body,
    pub comments: Vec<String>,
    pub line: usize,
    /// The print of a claim as it is written, for who has no data to read its names with.
    pub written: Option<String>,
    /// The entities it names, by universe, with their keys.
    pub entities: IndexMap<String, Filter>,
    /// The same two of every claim written inside it, in a psefo or in a scene.
    pub inside: IndexMap<String, (String, IndexMap<String, Filter>)>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Document {
    pub blocks: Vec<Block>,
    pub trailing: Vec<String>,
}
impl Document {
    pub fn vocabulary(&self) -> Vocabulary {
        let mut v = Vocabulary::default();
        for b in &self.blocks {
            match &b.body {
                Body::Period(x) => {
                    v.periods.insert(b.id.clone(), x.clone());
                }
                Body::Universe(x) => {
                    v.universes.insert(b.id.clone(), x.clone());
                }
                Body::Measure(x) => {
                    v.measures.insert(b.id.clone(), x.clone());
                }
                Body::Term(x) => {
                    v.terms.insert(b.id.clone(), x.clone());
                }
                Body::Package(x) => v.extend(&x.words),
                Body::Kind(x) => {
                    v.kinds.insert(b.id.clone(), x.clone());
                }
                Body::Relation(x) => {
                    v.relations.insert(b.id.clone(), x.clone());
                }
                Body::Thing(x) => {
                    v.things.insert(b.id.clone(), x.clone());
                }
                Body::Rule(x) => {
                    v.rules.insert(b.id.clone(), x.clone());
                }
                Body::Named(x) => v.named.extend(x.iter().filter(|n| !v.named.contains(n)).cloned().collect::<Vec<_>>()),
                _ => {}
            }
        }
        v
    }
    /// The language the book or video was written in.
    pub fn original(&self) -> Option<&str> {
        self.blocks.iter().find_map(|b| match &b.body {
            Body::Book { original, .. } => Some(original.as_str()),
            Body::Video(v) => Some(v.written_in.as_str()),
            _ => None,
        })
    }
    pub fn preludes(&self) -> IndexMap<&str, &str> {
        self.blocks
            .iter()
            .filter_map(|b| if let Body::Prelude { sql } = &b.body { Some((b.id.as_str(), sql.as_str())) } else { None })
            .collect()
    }
    pub fn databases(&self) -> IndexMap<&str, &Database> {
        self.blocks.iter().filter_map(|b| if let Body::Database(x) = &b.body { Some((b.id.as_str(), x)) } else { None }).collect()
    }
    pub fn desk(&self) -> Vec<(&str, &crate::desk::Desk)> {
        self.blocks.iter().filter_map(|b| if let Body::Desk(x) = &b.body { Some((b.id.as_str(), x)) } else { None }).collect()
    }
    pub fn sources(&self) -> IndexMap<&str, &Source> {
        self.blocks.iter().filter_map(|b| if let Body::Source(x) = &b.body { Some((b.id.as_str(), x)) } else { None }).collect()
    }
    pub fn datasets(&self) -> IndexMap<&str, &Dataset> {
        self.blocks.iter().filter_map(|b| if let Body::Dataset(x) = &b.body { Some((b.id.as_str(), x)) } else { None }).collect()
    }
    /// The print of every claim as it is written, the ones inside a psefo or a scene too.
    pub fn written(&self) -> IndexMap<&str, &str> {
        let own = self.blocks.iter().filter_map(|b| Some((b.id.as_str(), b.written.as_deref()?)));
        let inside = self.blocks.iter().flat_map(|b| &b.inside).map(|(id, (w, _))| (id.as_str(), w.as_str()));
        own.chain(inside).collect()
    }
    pub fn questions(&self) -> IndexMap<&str, &Question> {
        self.blocks.iter().filter_map(|b| if let Body::Ask(x) = &b.body { Some((b.id.as_str(), x)) } else { None }).collect()
    }
    pub fn records(&self) -> IndexMap<&str, &Record> {
        self.blocks.iter().filter_map(|b| if let Body::Record(x) = &b.body { Some((b.id.as_str(), x)) } else { None }).collect()
    }
    pub fn front(&self) -> Option<&Front> {
        self.blocks.iter().find_map(|b| if let Body::Book { front, .. } = &b.body { Some(&**front) } else { None })
    }
    pub fn contents(&self) -> &[String] {
        self.blocks
            .iter()
            .find_map(|b| if let Body::Book { contains, .. } = &b.body { Some(&contains[..]) } else { None })
            .unwrap_or(&[])
    }
    pub fn parts(&self) -> IndexMap<&str, &Part> {
        self.blocks.iter().filter_map(|b| if let Body::Part(x) = &b.body { Some((b.id.as_str(), x)) } else { None }).collect()
    }
    pub fn sections(&self) -> IndexMap<&str, &Section> {
        self.blocks.iter().filter_map(|b| if let Body::Section(x) = &b.body { Some((b.id.as_str(), x)) } else { None }).collect()
    }
    pub fn psefos(&self) -> IndexMap<&str, &Passage> {
        self.blocks.iter().filter_map(|b| if let Body::Psefo(x) = &b.body { Some((b.id.as_str(), x)) } else { None }).collect()
    }
    pub fn videos(&self) -> IndexMap<&str, &Video> {
        self.blocks.iter().filter_map(|b| if let Body::Video(x) = &b.body { Some((b.id.as_str(), x)) } else { None }).collect()
    }
    pub fn scenes(&self) -> IndexMap<&str, &Scene> {
        self.blocks
            .iter()
            .filter_map(|b| if let Body::Scene(x) = &b.body { Some((b.id.as_str(), x.as_ref())) } else { None })
            .collect()
    }
    /// The entries, with the defaults written above them.
    pub fn entries(&self) -> IndexMap<String, Entry> {
        let mut out = IndexMap::new();
        let mut defaults: (Option<String>, Option<String>) = (None, None);
        for b in &self.blocks {
            match &b.body {
                Body::Defaults { source, by } => defaults = (source.clone(), by.clone()),
                Body::Entry(e) => {
                    let mut e = e.clone();
                    if e.claim.is_some() || e.query.is_some() {
                        e.origin.source = e.origin.source.or_else(|| defaults.0.clone());
                        e.by = e.by.or_else(|| defaults.1.clone())
                    }
                    out.insert(b.id.clone(), e);
                }
                Body::Psefo(p) => {
                    for (id, e) in &p.entries {
                        let mut e = e.clone();
                        if e.claim.is_some() || e.query.is_some() {
                            e.origin.source = e.origin.source.or_else(|| defaults.0.clone());
                            e.by = e.by.or_else(|| defaults.1.clone())
                        }
                        out.insert(id.clone(), e);
                    }
                }
                Body::Scene(s) => {
                    for (id, e) in &s.entries {
                        let mut e = e.clone();
                        if e.claim.is_some() || e.query.is_some() {
                            e.origin.source = e.origin.source.or_else(|| defaults.0.clone());
                            e.by = e.by.or_else(|| defaults.1.clone())
                        }
                        out.insert(id.clone(), e);
                    }
                }
                _ => {}
            }
        }
        out
    }
}
