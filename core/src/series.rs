//! An indicator over time: each thing has a value at each date, and each value has where it is read. It is asked as a table is, by a
//! measure and a universe that have its name; and a text says one value of it, `{harbor.population.2022}`, as a number that is cited.
use crate::model::{Claim, Entry, Kind, Measure, Names, Origin, Point, Quantity, Series, Universe, Vocabulary, When};
use crate::rows::Row;
use indexmap::IndexMap;
use serde_json::{Value, json};
use std::sync::Arc;

/// What the dates of a series may be.
pub const EACH: [&str; 3] = ["year", "month", "day"];
/// The name of its rows, for who reads them as data.
pub fn table(id: &str) -> String {
    format!("series {id}")
}

impl Series {
    /// Where a point is read: its own source, or the one of the series.
    pub fn origin<'a>(&'a self, p: &'a Point) -> &'a Origin {
        if p.origin.source.is_some() { &p.origin } else { &self.origin }
    }
    /// A row for each thing at each date. `is`: what a thing is.
    pub fn rows<'a>(&'a self, is: impl Fn(&str) -> Value + 'a) -> impl Iterator<Item = Row> + 'a {
        self.points.iter().flat_map(move |(thing, all)| {
            let name = is(thing);
            all.iter().map(move |(date, p)| {
                let o = self.origin(p);
                let date = if self.each == "year" { date.parse::<u64>().map_or(json!(date), |y| json!(y)) } else { json!(date) };
                let mut row = Row::new();
                for (column, v) in [
                    ("id", json!(thing)),
                    ("is", name.clone()),
                    (self.each.as_str(), date),
                    ("value", json!(p.value)),
                    ("source", json!(o.source)),
                    ("link", json!(o.link)),
                ] {
                    row.insert(column.into(), v);
                }
                row
            })
        })
    }
    /// The sources of its points, each once.
    pub fn sources(&self) -> Vec<&str> {
        let mut out: Vec<&str> = vec![];
        for s in self.points.values().flat_map(|p| p.values()).filter_map(|p| self.origin(p).source.as_deref()) {
            if !out.contains(&s) {
                out.push(s)
            }
        }
        out
    }
}
impl Vocabulary {
    /// A series, with the measure and the universe of its name.
    pub fn add_series(&mut self, id: &str, s: Arc<Series>) {
        self.measures.insert(
            id.to_owned(),
            Measure {
                data: table(id),
                joins: vec![],
                only: None,
                column: Some("value".into()),
                ratio: None,
                sum: None,
                distinct: None,
                rows: false,
                leader: None,
                derived: None,
                unit: s.unit.clone(),
                unit_names: s.unit_names.clone(),
                base: s.base.clone(),
                period: When::Each { each: s.each.clone() },
                rounded: None,
                absent: None,
                partial: None,
                name: s.name.clone(),
            },
        );
        self.universes.insert(
            id.to_owned(),
            Universe {
                data: table(id),
                joins: vec![],
                only: None,
                key: "id".into(),
                kinds: vec![s.of.clone()],
                label: Some("is".into()),
                size: s.points.len() as u64,
                sizes: IndexMap::new(),
                key_in: IndexMap::new(),
                lacks: vec![],
                name: Names::new(),
            },
        );
        self.series.insert(id.to_owned(), s);
    }
}

/// The rows of a series, each thing with its name.
pub fn rows(v: &Vocabulary, s: &Series) -> Vec<Row> {
    let kind = std::slice::from_ref(&s.of);
    s.rows(|id| crate::typed::thing(v, kind, id).map_or(Value::Null, |(_, t)| json!(t.is))).collect()
}
/// The three names of a point: "harbor.population.2022".
pub fn parts(id: &str) -> Option<(&str, &str, &str)> {
    let (rest, date) = id.rsplit_once('.')?;
    let (thing, series) = rest.rsplit_once('.')?;
    (!thing.is_empty() && date.starts_with(|c: char| c.is_ascii_digit())).then_some((thing, series, date))
}
/// The value a name says, as a number cited from where the point is read.
pub fn entry(v: &Vocabulary, id: &str) -> Option<Entry> {
    let (thing, series, date) = parts(id)?;
    let s = v.series.get(series)?;
    let p = s.points.get(thing)?.get(date)?;
    Some(Entry {
        kind: Kind::Cited,
        value: Some(json!(p.value)),
        exact: p.exact.clone(),
        decimals: p.decimals,
        origin: s.origin(p).clone(),
        notes: p.notes.clone(),
        unit: Some(s.unit.clone()),
        base: s.base.clone(),
        period: Some(date.to_owned()),
        ..Entry::default()
    })
}
/// Why a name of a series says no point of it.
pub fn refused(v: &Vocabulary, id: &str) -> Option<String> {
    let (thing, series, date) = parts(id)?;
    let Some(s) = v.series.get(series) else {
        let p = v.packages.values().find(|p| p.words.series.contains_key(series))?;
        return Some(format!("there is no series {series} here: it is in a package, write import {}.{series}", p.name));
    };
    let Some(all) = s.points.get(thing) else { return Some(format!("series {series} has nothing of {thing}")) };
    if all.contains_key(date) {
        return None;
    }
    let (first, last) = (all.keys().min()?, all.keys().max()?);
    Some(format!("series {series} has no {date} of {thing}: it has {} date(s), from {first} to {last}", all.len()))
}
/// The point that a quantity of one thing at one date reads.
fn point<'a>(v: &'a Vocabulary, q: &Quantity) -> Option<(&'a Series, &'a str, &'a Point)> {
    let s = v.series.get(&q.scalar.measure)?;
    let text = |x: &Value| x.as_str().map_or_else(|| x.to_string(), str::to_owned);
    let thing = q.at.as_ref()?.get("id")?.as_str()?;
    let date = text(q.scalar.only.as_ref()?.get(&s.each)?);
    let (date, p) = s.points.get(thing)?.get_key_value(&date)?;
    Some((s, date, p))
}
/// Where the values that a claim compares are read, each with its date.
pub fn read<'a>(v: &'a Vocabulary, c: &Claim) -> Vec<(&'a str, &'a Origin)> {
    let all: Vec<&Quantity> = match c {
        Claim::Value { of, .. } => vec![of],
        Claim::Compare { left, right, .. } => vec![left, right],
        Claim::Change { from, to, .. } => vec![from, to],
        _ => vec![],
    };
    all.into_iter().filter_map(|q| point(v, q)).map(|(s, date, p)| (date, s.origin(p))).collect()
}
