//! The things of a book and of its packages as a table, so that a question may be about them: `from things membership` has a row a
//! thing, and `from relation amended` a row for each two that it joins. With `on DAY`, only what was on that day.
use crate::{
    book::Frozen,
    model::{Thing, Vocabulary},
    rows::{Row, Rows},
};
use serde_json::{Value, json};
use std::collections::HashMap;

/// What a table is of. In the model it is the name of the data: "things city, capital on 2024-05-10".
#[derive(Clone, Debug, PartialEq)]
pub enum Of {
    Things(Vec<String>),
    Relation(String),
}
/// What the name of some data says, when it is a table of things, and the day it is of.
pub fn read(data: &str) -> Option<(Of, Option<&str>)> {
    let (what, rest) = data.split_once(' ')?;
    let (names, day) = rest.split_once(" on ").map_or((rest, None), |(n, d)| (n, Some(d)));
    let names: Vec<String> = names.split(", ").map(str::to_owned).collect();
    if names.iter().any(|n| n.is_empty() || n.contains(' ')) {
        return None;
    }
    match (what, &names[..]) {
        ("things", _) => Some((Of::Things(names), day)),
        ("relation", [one]) => Some((Of::Relation(one.clone()), day)),
        _ => None,
    }
}
/// The name of every table that the universes and the measures read.
pub(crate) fn named(v: &Vocabulary) -> impl Iterator<Item = &String> {
    let universes = v.universes.values().flat_map(|u| [&u.data].into_iter().chain(u.joins.iter().map(|j| &j.table)));
    universes.chain(v.measures.values().flat_map(|m| [&m.data].into_iter().chain(m.joins.iter().map(|j| &j.table))))
}

/// The tables of things that a vocabulary reads.
#[derive(Default)]
pub struct Catalogue(HashMap<String, Vec<Row>>);
impl Catalogue {
    pub fn of(v: &Vocabulary) -> Self {
        let mut all = HashMap::new();
        for data in named(v) {
            if let Some((of, day)) = read(data)
                && !all.contains_key(data)
            {
                all.insert(data.clone(), rows(v, of, day));
            }
        }
        Self(all)
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    /// The rows that came from outside, and these.
    pub fn over<'a, R: Rows + ?Sized>(&'a self, outside: &'a R) -> Over<'a, R> {
        Over { own: self, outside }
    }
}
pub struct Over<'a, R: ?Sized> {
    own: &'a Catalogue,
    outside: &'a R,
}
impl<R: Rows + ?Sized> Rows for Over<'_, R> {
    fn rows(&self, data: &str) -> &[Row] {
        self.own.0.get(data).map_or_else(|| self.outside.rows(data), Vec::as_slice)
    }
    fn document(&self, id: &str) -> Option<&str> {
        self.outside.document(id)
    }
}
impl<R: Frozen + ?Sized> Frozen for Over<'_, R> {
    fn sha(&self, data: &str) -> Option<String> {
        self.own.0.get(data).map(|rows| crate::prints::rows(rows)).or_else(|| self.outside.sha(data))
    }
    fn doc_sha(&self, id: &str) -> Option<String> {
        self.outside.doc_sha(id)
    }
}

fn rows(v: &Vocabulary, of: Of, day: Option<&str>) -> Vec<Row> {
    // the relations of a book may say a thing by any of its spellings, and a package is read with its own
    let index = crate::thing::Index::of(v);
    let end = |w: &str| {
        let brought = || v.packages.values().find_map(|p| p.words.things.get_key_value(w));
        let (id, t) = index.find(w).and_then(|id| v.things.get_key_value(id)).or_else(brought)?;
        Some((id.as_str(), t))
    };
    let was =
        |t: &Thing| day.is_none_or(|d| t.from.as_deref().is_none_or(|f| f <= d) && t.until.as_deref().is_none_or(|u| d <= u));
    let name = |w: &str| end(w).map_or_else(|| json!(w), |(id, _)| json!(id));
    let is = |w: &str| end(w).map_or(Value::Null, |(_, t)| json!(t.is));
    match of {
        Of::Things(kinds) => {
            let all: Vec<(&str, &Thing)> = psefo_core::typed::things(v, &kinds).collect();
            // one cell has one thing: a relation that a thing has with many is asked with `from relation`
            let one = |r: &str| all.iter().all(|(_, t)| t.relations.get(r).is_none_or(|ends| ends.len() < 2));
            let from = v.relations.iter().filter(|(_, r)| r.from.iter().any(|k| kinds.contains(k)));
            let relations: Vec<&String> = from.map(|(name, _)| name).filter(|r| one(r)).collect();
            let row = |(id, t): &(&str, &Thing)| {
                let mut out = Row::new();
                out.insert("id".into(), json!(id));
                out.insert("is".into(), json!(t.is));
                out.insert(
                    "also".into(),
                    match &t.also[..] {
                        [] => Value::Null,
                        [one] => json!(one),
                        many => json!(many),
                    },
                );
                out.insert("from".into(), json!(t.from));
                out.insert("until".into(), json!(t.until));
                let ends = relations.iter().map(|r| (r.as_str(), t.relations.get(*r).and_then(|e| e.first())));
                for (column, end) in [("of", t.of.as_ref())].into_iter().chain(ends) {
                    out.insert(column.into(), end.map_or(Value::Null, |w| name(w)));
                    out.insert(format!("{column}.is"), end.map_or(Value::Null, |w| is(w)));
                }
                out
            };
            all.iter().filter(|(_, t)| was(t)).map(row).collect()
        }
        Of::Relation(r) => {
            let kinds = v.relations.get(&r).map_or(&[][..], |r| &r.from);
            let mut out = vec![];
            for (id, t) in psefo_core::typed::things(v, kinds).filter(|(_, t)| was(t)) {
                for w in t.relations.get(&r).into_iter().flatten().filter(|w| end(w).is_none_or(|(_, t)| was(t))) {
                    let cells = [("from", json!(id)), ("from.is", json!(t.is)), ("to", name(w)), ("to.is", is(w))];
                    out.push(cells.into_iter().map(|(c, x)| (c.to_owned(), x)).collect())
                }
            }
            out
        }
    }
}
/// What a table is of and nothing declares: its name, and why it is refused.
pub(crate) fn unknown(v: &Vocabulary, data: &str) -> Option<(String, String)> {
    let near = |n: &str, known: Vec<&String>| crate::parse::hint(crate::parse::nearest(n, known.into_iter().map(String::as_str)));
    match read(data)?.0 {
        Of::Things(kinds) => {
            let k = kinds.into_iter().find(|k| !v.kinds.contains_key(k))?;
            let help = crate::pack::offer_kind(&k, v).unwrap_or_else(|| near(&k, v.kinds.keys().collect()));
            let why = format!("there is no kind \"{k}\"{help}");
            Some((k, why))
        }
        Of::Relation(r) if !v.relations.contains_key(&r) => {
            let why = format!("there is no relation \"{r}\"{}", near(&r, v.relations.keys().collect()));
            Some((r, why))
        }
        Of::Relation(_) => None,
    }
}
