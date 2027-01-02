//! The frozen rows a claim is checked against. The caller brings them.
use crate::model::{Filter, Join, Universe};
use crate::order::Ordered;
use crate::value::Rat;
use serde_json::Value;
use std::borrow::Cow;
use std::collections::HashMap;
use std::hash::Hash;
use std::sync::{Arc, PoisonError, RwLock};

pub type Row = serde_json::Map<String, Value>;
pub trait Rows {
    /// The rows of a frozen query or extract; none when it does not exist.
    fn rows(&self, data: &str) -> &[Row];
    /// Archived documentary text by document id (used by `quote`, `absence`, and `reference` claims).
    fn document(&self, _id: &str) -> Option<&str> {
        None
    }
    /// Whether the tables of things of the vocabulary are among these rows.
    fn has_things(&self) -> bool {
        false
    }
    /// What was already made of these rows, when they are kept open for many questions.
    fn ready(&self) -> Option<&Ready> {
        None
    }
}

type Made<K, T> = RwLock<HashMap<K, Arc<T>>>;
/// A table: its data, and what is joined to them.
type Table = (String, Vec<Join>);
/// The places of the rows by the text of a column. An empty cell is in none.
pub(crate) type Places = HashMap<String, Vec<usize>>;
/// What is made once of rows that do not change: the tables joined, the places of each value of a column, and the entities of a
/// universe. It is of one vocabulary and of one set of rows. A value that was rounded is never here: what it was rounded from is
/// known only to the evaluator that read it.
#[derive(Default)]
pub struct Ready {
    tables: Made<Table, Result<Vec<Row>, String>>,
    places: Made<(Table, String), Places>,
    sets: Made<(String, String), crate::eval::Members>,
    /// By universe, scope and measure.
    orders: Made<(String, String, String), Option<Ordered>>,
}
/// Filters that people write have no end, and the memory has.
const MOST_SETS: usize = 256;
const MOST_ORDERS: usize = 64;
fn made<K: Eq + Hash, T>(all: &Made<K, T>, most: usize, key: K, make: impl FnOnce() -> T) -> Arc<T> {
    if let Some(found) = all.read().unwrap_or_else(PoisonError::into_inner).get(&key) {
        return found.clone();
    }
    let new = Arc::new(make());
    let mut all = all.write().unwrap_or_else(PoisonError::into_inner);
    if all.len() >= most {
        all.clear()
    }
    all.entry(key).or_insert(new).clone()
}
impl Ready {
    /// A table with its joins.
    pub(crate) fn table(&self, rows: &dyn Rows, data: &str, joins: &[Join]) -> Arc<Result<Vec<Row>, String>> {
        made(&self.tables, usize::MAX, (data.to_owned(), joins.to_vec()), || joined(rows, rows.rows(data).to_vec(), joins))
    }
    pub(crate) fn places(&self, table: &[Row], data: &str, joins: &[Join], column: &str) -> Arc<Places> {
        made(&self.places, usize::MAX, ((data.to_owned(), joins.to_vec()), column.to_owned()), || {
            let mut all = Places::new();
            for (i, r) in table.iter().enumerate() {
                if let Some(k) = r.get(column).filter(|k| !k.is_null()) {
                    all.entry(text(k)).or_default().push(i)
                }
            }
            all
        })
    }
    pub(crate) fn order(&self, of: (String, String, String), make: impl FnOnce() -> Option<Ordered>) -> Arc<Option<Ordered>> {
        made(&self.orders, MOST_ORDERS, of, make)
    }
    pub(crate) fn set(
        &self,
        name: &str,
        scope: String,
        make: impl FnOnce() -> crate::eval::Members,
    ) -> Arc<crate::eval::Members> {
        made(&self.sets, MOST_SETS, (name.to_owned(), scope), make)
    }
}

#[derive(Default)]
pub struct MemoryRows(pub HashMap<String, Vec<Row>>);
impl Rows for MemoryRows {
    fn rows(&self, data: &str) -> &[Row] {
        self.0.get(data).map_or(&[], Vec::as_slice)
    }
}

/// In-memory store holding both frozen tabular rows and frozen documentary texts.
#[derive(Default)]
pub struct MemoryStore {
    pub tables: HashMap<String, Vec<Row>>,
    pub documents: HashMap<String, String>,
}
impl Rows for MemoryStore {
    fn rows(&self, data: &str) -> &[Row] {
        self.tables.get(data).map_or(&[], Vec::as_slice)
    }
    fn document(&self, id: &str) -> Option<&str> {
        self.documents.get(id).map(String::as_str)
    }
}

/// A cell as text: 5 and 5.0 are "5".
pub fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => match n.as_f64() {
            // an integer is written many times faster than a float with no decimals; only -0 differs between the two
            Some(x) if x.fract() == 0.0 && x.abs() < 9e15 && (x != 0.0 || x.is_sign_positive()) => (x as i64).to_string(),
            Some(x) if x.fract() == 0.0 && x.abs() < 9e15 => format!("{x:.0}"),
            Some(x) => x.to_string(),
            None => n.to_string(),
        },
        other => other.to_string(),
    }
}
pub fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok().filter(|x| x.is_finite()),
        _ => None,
    }
}
/// Exact arbitrary-precision rational value of a JSON cell without intermediate floating-point rounding.
pub fn exact(v: &Value) -> Option<Rat> {
    match v {
        Value::Number(n) => Rat::parse_decimal(&n.to_string()),
        Value::String(s) => Rat::parse_decimal(s),
        _ => None,
    }
}
/// A text as it is searched: small letters, with no accents. "São" is "sao".
pub fn folded(s: &str) -> String {
    use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};
    if s.is_ascii() {
        return s.to_ascii_lowercase();
    }
    s.nfd().filter(|c| !is_combining_mark(*c)).collect::<String>().to_lowercase()
}
/// A filter may ask for a piece of a text: `name contains "harb"`.
pub fn is_search(want: &Value) -> bool {
    want.get("contains").is_some()
}
pub fn cell_is(v: Option<&Value>, want: &Value) -> bool {
    let Some(v) = v.filter(|v| !v.is_null()) else { return false };
    match want {
        Value::Array(ws) => ws.iter().any(|w| cell_is(Some(v), w)),
        Value::Object(o) if o.contains_key("contains") => {
            let piece = folded(&text(&o["contains"]));
            let has = |v: &Value| !v.is_null() && folded(&text(v)).contains(&piece);
            // a cell of a table of things may have many spellings
            if let Value::Array(all) = v { all.iter().any(has) } else { has(v) }
        }
        Value::Object(o) if o.contains_key("from") && o.contains_key("to") => {
            let (lo, hi) = (&o["from"], &o["to"]);
            if let (Some(x), Some(a), Some(b)) = (exact(v), exact(lo), exact(hi)) {
                x >= a && x <= b
            } else {
                let (x, a, b) = (text(v), text(lo), text(hi));
                x >= a && x <= b
            }
        }
        w => {
            v == w
                || match (v.as_f64(), w.as_f64()) {
                    (Some(a), Some(b)) => a.to_bits() == b.to_bits(),
                    _ => text(v) == text(w),
                }
        }
    }
}
/// The texts that a cell may have to be this value, for who looks for it in an index: 5 is also "5.0". None when an index does not
/// tell, as in a range. `cell_is` is still who says that it is.
pub(crate) fn spelt(want: &Value) -> Option<Vec<String>> {
    const WHOLE: u64 = 1 << 53;
    match want {
        Value::String(s) => Some(vec![s.clone()]),
        Value::Number(n) => n.as_i64().filter(|n| n.unsigned_abs() < WHOLE).map(|n| vec![n.to_string(), format!("{n}.0")]),
        _ => None,
    }
}
pub fn matches(row: &Row, f: Option<&Filter>) -> bool {
    f.is_none_or(|f| f.iter().all(|(c, want)| cell_is(row.get(c), want)))
}

/// The things that the rows name. A code is a number in the rows and a text in the thing: 1100015 is "1100015".
fn things_of(left: &[Row], things: &[Row], j: &Join) -> Vec<Row> {
    let named: HashMap<String, &Value> =
        left.iter().filter_map(|r| r.get(&j.on_left)).filter(|v| !v.is_null()).map(|v| (text(v), v)).collect();
    let of = |t: &Row| {
        let key = match t.get(&j.on_right)? {
            Value::Null => None,
            // any of its spellings
            Value::Array(all) => all.iter().find_map(|s| named.get(&text(s))),
            one => named.get(&text(one)),
        }?;
        let mut t = t.clone();
        t.insert(j.on_right.clone(), (*key).clone());
        Some(t)
    };
    things.iter().filter_map(of).collect()
}
/// Materialize declarative bounded `N:1` / `1:1` equi-joins sequentially from frozen tables.
pub fn apply_joins<'a>(rows: &'a dyn Rows, base: &str, joins: &[Join]) -> Result<Cow<'a, [Row]>, String> {
    let base_rows = rows.rows(base);
    if joins.is_empty() { Ok(Cow::Borrowed(base_rows)) } else { joined(rows, base_rows.to_vec(), joins).map(Cow::Owned) }
}
/// The rows of a universe where the text of a column is one of these: only they are joined, when the column is not of a join. The
/// others may come too.
pub(crate) fn rows_where<'a>(rows: &'a dyn Rows, u: &Universe, column: &str, wanted: &[&str]) -> Result<Cow<'a, [Row]>, String> {
    let base = rows.rows(&u.data);
    if let Some(ready) = rows.ready() {
        let whole = if u.joins.is_empty() { None } else { Some(ready.table(rows, &u.data, &u.joins)) };
        let table = match whole.as_deref() {
            None => base,
            Some(Ok(t)) => t,
            Some(Err(why)) => return Err(why.clone()),
        };
        let places = ready.places(table, &u.data, &u.joins, column);
        let mut all: Vec<usize> = wanted.iter().filter_map(|w| places.get(*w)).flatten().copied().collect();
        all.sort_unstable();
        all.dedup();
        return Ok(all.into_iter().map(|i| table[i].clone()).collect());
    }
    if u.joins.is_empty() || !base.iter().any(|r| r.contains_key(column)) {
        return apply_joins(rows, &u.data, &u.joins);
    }
    let some = base.iter().filter(|r| r.get(column).is_some_and(|v| wanted.contains(&text(v).as_str()))).cloned().collect();
    joined(rows, some, &u.joins).map(Cow::Owned)
}
fn joined(rows: &dyn Rows, mut current: Vec<Row>, joins: &[Join]) -> Result<Vec<Row>, String> {
    for j in joins {
        let right = match j.table.starts_with("things ") {
            true => Cow::Owned(things_of(&current, rows.rows(&j.table), j)),
            false => Cow::Borrowed(rows.rows(&j.table)),
        };
        let spec =
            crate::join::JoinSpec { left_key: j.on_left.clone(), right_key: j.on_right.clone(), right_prefix: j.prefix.clone() };
        current = crate::join::joined(current, &right, &spec)?;
    }
    Ok(current)
}

/// The name of an entity, from the rows of its universe.
pub fn name_of(rows: &dyn Rows, u: &Universe, key: &Value) -> Option<String> {
    let label = u.label.as_ref()?;
    let joined = rows_where(rows, u, &u.key, &[&text(key)]).ok()?;
    joined
        .iter()
        .find(|r| matches(r, u.only.as_ref()) && cell_is(r.get(&u.key), key))
        .and_then(|r| r.get(label))
        .filter(|v| !v.is_null())
        .map(text)
}
/// Every key with that name, inside the filter when there is one.
pub fn keys_of(rows: &dyn Rows, u: &Universe, name: &str, within: Option<&Filter>) -> Vec<Value> {
    let Some(label) = &u.label else { return vec![] };
    let Ok(joined) = rows_where(rows, u, label, &[name]) else { return vec![] };
    let mut out: Vec<Value> = vec![];
    for r in joined.iter() {
        if matches(r, u.only.as_ref())
            && matches(r, within)
            && r.get(label).is_some_and(|v| !v.is_null() && text(v) == name)
            && let Some(k) = r.get(&u.key)
            && !out.contains(k)
        {
            out.push(k.clone())
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Whatever `cell_is` takes as the value is found in an index by one of the texts.
    #[test]
    fn an_index_misses_no_cell() {
        let some = [
            json!(5),
            json!(5.0),
            json!("5"),
            json!("5.0"),
            json!(0),
            json!(0.0),
            json!(-0.0),
            json!(-5),
            json!(-5.0),
            json!("-5"),
            json!("05"),
            json!("x"),
            json!(""),
            json!(true),
            json!("true"),
            json!(1100015),
            json!(1100015.0),
            json!("1100015"),
            json!(9007199254740991u64),
            json!(9007199254740991.0),
            json!(4503599627370496u64),
            json!(4503599627370496.0),
            json!(5.5),
        ];
        for want in &some {
            let Some(texts) = spelt(want) else { continue };
            for cell in some.iter().filter(|c| cell_is(Some(c), want)) {
                assert!(texts.contains(&text(cell)), "{cell} is {want}");
            }
        }
        assert!(spelt(&json!(9007199254740993u64)).is_none() && spelt(&json!({ "from": 1, "to": 2 })).is_none());
    }
}
