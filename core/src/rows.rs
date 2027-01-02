//! The frozen rows a claim is checked against. The caller brings them.
use crate::model::{Filter, Join, Universe};
use crate::value::Rat;
use serde_json::Value;
use std::borrow::Cow;
use std::collections::HashMap;

pub type Row = serde_json::Map<String, Value>;
pub trait Rows {
    /// The rows of a frozen query or extract; none when it does not exist.
    fn rows(&self, data: &str) -> &[Row];
    /// Archived documentary text by document id (used by `quote`, `absence`, and `reference` claims).
    fn document(&self, _id: &str) -> Option<&str> {
        None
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
pub fn cell_is(v: Option<&Value>, want: &Value) -> bool {
    let Some(v) = v.filter(|v| !v.is_null()) else { return false };
    match want {
        Value::Array(ws) => ws.iter().any(|w| cell_is(Some(v), w)),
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
/// The rows of a universe where a column is what is looked for: only these are joined, when the column is not of a join. The others
/// may come too.
pub(crate) fn rows_where<'a>(
    rows: &'a dyn Rows,
    u: &Universe,
    column: &str,
    is: impl Fn(&Value) -> bool,
) -> Result<Cow<'a, [Row]>, String> {
    let base = rows.rows(&u.data);
    if u.joins.is_empty() || !base.iter().any(|r| r.contains_key(column)) {
        return apply_joins(rows, &u.data, &u.joins);
    }
    let some = base.iter().filter(|r| r.get(column).is_some_and(&is)).cloned().collect();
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
        current = crate::join::join_tables(&current, &right, &spec)?.rows;
    }
    Ok(current)
}

/// The name of an entity, from the rows of its universe.
pub fn name_of(rows: &dyn Rows, u: &Universe, key: &Value) -> Option<String> {
    let label = u.label.as_ref()?;
    let joined = rows_where(rows, u, &u.key, |v| cell_is(Some(v), key)).ok()?;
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
    let Ok(joined) = rows_where(rows, u, label, |v| text(v) == name) else { return vec![] };
    let mut out: Vec<Value> = vec![];
    for r in joined.iter() {
        if matches(r, u.only.as_ref())
            && matches(r, within)
            && r.get(label).is_some_and(|v| text(v) == name)
            && let Some(k) = r.get(&u.key)
            && !out.contains(k)
        {
            out.push(k.clone())
        }
    }
    out
}
