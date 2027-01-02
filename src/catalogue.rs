//! The things of a book and of its packages as a table, so that a question may be about them: `from things membership` has a row a
//! thing, and `from relation amended` a row for each two that it joins, and `from paths amended` one for each two that it joins in any number of
//! steps. With `on DAY`, only what was on that day.
use crate::{
    book::Frozen,
    model::{Thing, Vocabulary},
    rows::{Ready, Row, Rows},
};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

/// The most rows that the ways between things may have.
const MOST: usize = 2_000_000;

/// What a table is of. In the model it is the name of the data: "things city, capital on 2024-05-10".
#[derive(Clone, Debug, PartialEq)]
pub enum Of {
    Things(Vec<String>),
    Relation(String),
    /// What these relations join in any number of steps.
    Paths(Vec<String>),
    /// The values of a series, with where each is read.
    Series(String),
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
        ("paths", _) => Some((Of::Paths(names), day)),
        ("series", [one]) if day.is_none() => Some((Of::Series(one.clone()), None)),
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
pub struct Catalogue(HashMap<String, Arc<Vec<Row>>>, Option<String>);
impl Catalogue {
    pub fn of(v: &Vocabulary) -> Self {
        let (mut all, mut refused) = (HashMap::new(), None);
        for data in named(v) {
            if let Some((of, day)) = read(data)
                && !all.contains_key(data)
            {
                let found = table(v, of, day);
                if found.len() > MOST {
                    refused = Some(format!("E401: {data} has more than {MOST} rows"))
                }
                all.insert(data.clone(), found);
            }
        }
        Self(all, refused)
    }
    /// One table.
    pub(crate) fn only(v: &Vocabulary, data: &str) -> Self {
        let found = read(data).map(|(of, day)| (data.to_owned(), table(v, of, day)));
        Self(found.into_iter().collect(), None)
    }
    /// Why a table is not read: it is of everything with everything.
    pub fn refused(&self) -> Option<&str> {
        self.1.as_deref()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub(crate) fn own(&self, data: &str) -> Option<&[Row]> {
        self.0.get(data).map(|rows| rows.as_slice())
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
        self.own.0.get(data).map_or_else(|| self.outside.rows(data), |rows| rows.as_slice())
    }
    fn document(&self, id: &str) -> Option<&str> {
        self.outside.document(id)
    }
    fn has_things(&self) -> bool {
        true
    }
    /// What was made outside has these tables too, or it has none of them.
    fn ready(&self) -> Option<&Ready> {
        self.outside.ready()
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

/// The rows of a table: those of a series of a package are made once, whoever reads it.
fn table(v: &Vocabulary, of: Of, day: Option<&str>) -> Arc<Vec<Row>> {
    if let Of::Series(id) = &of
        && let Some(s) = v.series.get(id)
        && let Some(made) = v.packages.values().find_map(|p| p.rows(id, s))
    {
        return made;
    }
    Arc::new(rows(v, of, day))
}
fn rows<'a>(v: &'a Vocabulary, of: Of, day: Option<&str>) -> Vec<Row> {
    // the relations of a book may say a thing by any of its spellings, and a package is read with its own
    let index = crate::thing::Index::of(v);
    let end = |w: &str, relation: &str| {
        let brought = || v.packages.values().find_map(|p| p.words.things.get_key_value(w));
        let (id, t) = index.end(relation, w).and_then(|id| v.things.get_key_value(id)).or_else(brought)?;
        Some((id.as_str(), t))
    };
    let was = |t: &Thing| day.is_none_or(|d| t.life_on(d).is_some());
    // who a relation joins a thing to, on the day or ever: by its own lines, and by those of the others where it is symmetric
    let back = crate::thing::from_the_others(&index);
    let on = |id: &str, t: &'a Thing, r: &str| -> Vec<crate::thing::Link<'a>> {
        let own = t.relations.get(r).into_iter().flatten().map(|e| (e.to.as_str(), e));
        let others = if back.is_empty() { None } else { back.get(&(r, id)) };
        own.chain(others.into_iter().flatten().copied()).filter(|(_, e)| day.is_none_or(|d| e.was_on(d))).collect()
    };
    // the time that has the day, or from the first day of all to the last
    let life = |t: &Thing| match day.and_then(|d| t.life_on(d)) {
        Some((from, until)) => (json!(from), json!(until)),
        None => (json!(t.from), json!(t.lives().last().and_then(|(_, until)| until))),
    };
    let name = |w: &str, r: &str| end(w, r).map_or_else(|| json!(w), |(id, _)| json!(id));
    let is = |w: &str, r: &str| end(w, r).map_or(Value::Null, |(_, t)| json!(t.is));
    match of {
        Of::Things(kinds) => {
            let all: Vec<(&str, &Thing)> = psefo_core::typed::things(v, &kinds).collect();
            // one cell has one thing: a relation that a thing has with many is asked with `from relation`
            let one = |r: &str| all.iter().all(|(id, t)| on(id, t, r).len() < 2);
            let from = v.relations.iter().filter(|(_, r)| r.from.iter().any(|k| kinds.contains(k)));
            let relations: Vec<&String> = from.map(|(name, _)| name).filter(|r| one(r)).collect();
            let row = |(id, t): &(&'a str, &'a Thing)| {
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
                let (from, until) = life(t);
                out.insert("from".into(), from);
                out.insert("until".into(), until);
                let ends = relations.iter().map(|r| (r.as_str(), on(id, t, r).first().map(|(to, _)| *to)));
                for (column, end) in [("of", t.of.as_deref())].into_iter().chain(ends) {
                    out.insert(column.into(), end.map_or(Value::Null, |w| name(w, column)));
                    out.insert(format!("{column}.is"), end.map_or(Value::Null, |w| is(w, column)));
                }
                out
            };
            all.iter().filter(|(_, t)| was(t)).map(row).collect()
        }
        Of::Paths(names) => {
            let ties: Vec<_> = names.iter().filter_map(|n| v.relations.get(n)).collect();
            let kinds: Vec<String> = ties.iter().flat_map(|r| r.from.iter().cloned()).collect();
            let all: Vec<(&str, &Thing)> = psefo_core::typed::things(v, &kinds).filter(|(_, t)| was(t)).collect();
            let next: HashMap<&str, Vec<&str>> = all
                .iter()
                .map(|(id, t)| {
                    let ends = names.iter().flat_map(|n| on(id, t, n).into_iter().filter_map(|(to, _)| end(to, n)));
                    (*id, ends.filter(|(_, t)| was(t)).map(|(id, _)| id).collect())
                })
                .collect();
            let mut out = vec![];
            for (id, t) in all {
                // the nearest first, so that the steps are the least
                let (mut seen, mut queue) = (HashSet::new(), VecDeque::from([(id, 0u64)]));
                while let Some((at, steps)) = queue.pop_front() {
                    for &to in next.get(at).into_iter().flatten().filter(|to| seen.insert(**to)) {
                        let cells = [("from", json!(id)), ("from.is", json!(t.is)), ("to", json!(to)), ("to.is", is(to, ""))];
                        let row = cells.into_iter().chain([("steps", json!(steps + 1))]);
                        out.push(row.map(|(c, x)| (c.to_owned(), x)).collect());
                        if out.len() > MOST {
                            return out;
                        }
                        queue.push_back((to, steps + 1))
                    }
                }
            }
            out
        }
        Of::Series(s) => v.series.get(&s).map_or_else(Vec::new, |s| psefo_core::series::rows(v, s)),
        Of::Relation(r) => {
            let kinds = v.relations.get(&r).map_or(&[][..], |r| &r.from);
            let all = || psefo_core::typed::things(v, kinds);
            // a relation of which no line says more has the columns it always had, and so the same print
            let more = all().any(|(_, t)| t.relations.get(&r).into_iter().flatten().any(|e| e.tie.is_some()));
            let mut out = vec![];
            for (id, t) in all().filter(|(_, t)| was(t)) {
                for (w, e) in on(id, t, &r).into_iter().filter(|(w, _)| end(w, &r).is_none_or(|(_, t)| was(t))) {
                    let cells = [("from", json!(id)), ("from.is", json!(t.is)), ("to", name(w, &r)), ("to.is", is(w, &r))];
                    let ((since, until), source) = (e.days(), e.tie.as_ref().and_then(|t| t.origin.source.as_ref()));
                    let said =
                        [("as", json!(e.role())), ("since", json!(since)), ("until", json!(until)), ("source", json!(source))];
                    let cells = cells.into_iter().chain(said.into_iter().filter(|_| more));
                    out.push(cells.map(|(c, x)| (c.to_owned(), x)).collect())
                }
            }
            out
        }
    }
}
/// What a table is of and nothing declares: its name, and why it is refused.
pub(crate) fn unknown(v: &Vocabulary, data: &str) -> Option<(String, String)> {
    let near = |n: &str, known: Vec<&String>| crate::parse::hint(crate::parse::nearest(n, known.into_iter().map(String::as_str)));
    let relation = |r: String| {
        let why = (!v.relations.contains_key(&r)).then(|| near(&r, v.relations.keys().collect()))?;
        let why = format!("there is no relation \"{r}\"{why}");
        Some((r, why))
    };
    match read(data)?.0 {
        Of::Things(kinds) => {
            let k = kinds.into_iter().find(|k| !v.kinds.contains_key(k))?;
            let help = crate::pack::offer_kind(&k, v).unwrap_or_else(|| near(&k, v.kinds.keys().collect()));
            let why = format!("there is no kind \"{k}\"{help}");
            Some((k, why))
        }
        Of::Series(s) => {
            let why = (!v.series.contains_key(&s)).then(|| near(&s, v.series.keys().collect()))?;
            let help = crate::pack::offer_series(&s, v).unwrap_or(why);
            let why = format!("there is no series \"{s}\"{help}");
            Some((s, why))
        }
        Of::Relation(r) => relation(r),
        Of::Paths(all) => all.into_iter().find_map(relation),
    }
}
