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
    /// The kinds of thing that an entity may be: `key code of city`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kinds: Vec<String>,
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
    /// Whether the vocabulary says how many there are. Of a search ("name contains …") it says it of the set that is searched: when
    /// nobody is missing there, nobody is missing in what is found.
    pub fn declared(&self, scope: Option<&Filter>) -> bool {
        self.expected(searched(scope).as_ref().or(scope)).is_some()
    }
    /// The column that holds the key in another dataset.
    pub fn key_in(&self, data: &str) -> &str {
        self.key_in.get(data).unwrap_or(&self.key)
    }
}
/// The scope in which a search looks: the rest of the filter. None when nothing is searched.
pub fn searched(scope: Option<&Filter>) -> Option<Filter> {
    let scope = scope.filter(|f| f.values().any(crate::rows::is_search))?;
    Some(scope.iter().filter(|(_, v)| !crate::rows::is_search(v)).map(|(c, v)| (c.clone(), v.clone())).collect())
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
    /// How many values a column has, each counted once.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub distinct: Option<String>,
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
/// How a name is spoken: what is written for the voice, in each language.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Pronunciation {
    /// "~" joins the pieces of one spoken word.
    pub say: Names,
    /// Other ways to write the name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<String>,
    /// Who heard it and approved. Without it, it is only proposed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    pub because: String,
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
    /// It is said from one side, and is there from both: a border.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub symmetric: bool,
    /// A thing has at most one at a time: a spouse, a capital.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub one_at_a_time: bool,
    /// Nothing comes back to itself by it: who came after whom.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_cycle: bool,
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
    /// The other times it was, after the first: an office held twice, with somebody else between.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub again: Vec<Life>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deprecated: Option<Deprecated>,
    /// What who reads the catalogue has to know. No text prints it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// Its photo, its flag, its arms.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<Image>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub relations: IndexMap<String, Vec<End>>,
}
/// The other side of a relation, and what its line says of it. In a tree, one of which nothing is said is its name alone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(with = "Written"))]
#[serde(from = "Written", into = "Written")]
pub struct End {
    pub to: String,
    /// In a box, because a package has thousands of ends and few of them say more.
    pub tie: Option<Box<Bond>>,
}
/// What a line of a relation says: as what, when, and where it is read.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Bond {
    #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<String>,
    #[serde(default, flatten)]
    pub origin: Origin,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}
#[derive(Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(untagged)]
enum Written {
    Name(String),
    Line {
        to: String,
        #[serde(flatten)]
        tie: Bond,
    },
}
impl From<Written> for End {
    fn from(w: Written) -> Self {
        match w {
            Written::Name(to) => End { to, tie: None },
            Written::Line { to, tie } => End { to, tie: Some(Box::new(tie)) },
        }
    }
}
impl From<End> for Written {
    fn from(e: End) -> Self {
        match e.tie {
            None => Written::Name(e.to),
            Some(tie) => Written::Line { to: e.to, tie: *tie },
        }
    }
}
impl End {
    /// Its first day and its last, where its line says them.
    pub fn days(&self) -> (Option<&str>, Option<&str>) {
        self.tie.as_ref().map_or((None, None), |t| (t.from.as_deref(), t.until.as_deref()))
    }
    pub fn was_on(&self, day: &str) -> bool {
        let (from, until) = self.days();
        from.is_none_or(|f| f <= day) && until.is_none_or(|u| day <= u)
    }
    pub fn role(&self) -> Option<&str> {
        self.tie.as_ref().and_then(|t| t.role.as_deref())
    }
}
/// One more time that a thing was.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Life {
    pub from: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<String>,
}
impl Thing {
    /// Each time it was, in order: its first day and its last, where they are known.
    pub fn lives(&self) -> impl Iterator<Item = (Option<&str>, Option<&str>)> {
        let again = self.again.iter().map(|l| (Some(l.from.as_str()), l.until.as_deref()));
        std::iter::once((self.from.as_deref(), self.until.as_deref())).chain(again)
    }
    /// The time it was that has this day.
    pub fn life_on(&self, day: &str) -> Option<(Option<&str>, Option<&str>)> {
        self.lives().find(|(from, until)| from.is_none_or(|f| f <= day) && until.is_none_or(|u| day <= u))
    }
}
/// An indicator of the things of a kind, a value at each date, with where each value is read.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Series {
    /// The kind of the things it is of.
    pub of: String,
    pub unit: String,
    #[serde(default, rename = "unitNames", skip_serializing_if = "IndexMap::is_empty")]
    pub unit_names: Names,
    /// What a percentage is counted in: "of who works".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    /// What its dates are: "year", "month" or "day".
    pub each: String,
    /// Where a point that has no source of its own is read.
    #[serde(flatten)]
    pub origin: Origin,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub name: Names,
    /// By thing, and by date.
    pub points: IndexMap<String, IndexMap<String, Point>>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename = "SeriesPoint")]
pub struct Point {
    pub value: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exact: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decimals: Option<u32>,
    #[serde(flatten)]
    pub origin: Origin,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}
/// A picture kept by who publishes it: who made it, what it may be used for, and the print of the file, so that another picture at
/// the same address is not taken for it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Image {
    pub address: String,
    pub credit: String,
    pub license: String,
    pub sha256: String,
    /// What it shows, for who does not see it.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub shows: Names,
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
    /// Shared: every text that imports a package has the same ones.
    pub things: IndexMap<String, std::sync::Arc<Thing>>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub rules: IndexMap<String, Rule>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub pronunciations: IndexMap<String, Pronunciation>,
    /// Each has a measure and a universe with its name.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub series: IndexMap<String, std::sync::Arc<Series>>,
    /// The packages that came with the texts, for an import to name.
    #[serde(skip)]
    pub packages: crate::pack::Packages,
}
/// One version of a package, where it is published.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub sha256: String,
    /// Why nobody is to take it any more. Who has it keeps it.
    pub withdrawn: Option<String>,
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
        self.pronunciations.extend(other.pronunciations.clone());
        for (id, s) in &other.series {
            self.add_series(id, s.clone())
        }
        self.packages.extend(other.packages.clone());
        self.named.extend(other.named.iter().filter(|n| !self.named.contains(n)).cloned().collect::<Vec<_>>());
    }
}
