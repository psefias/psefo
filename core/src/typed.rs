//! The key of a universe that is a thing: `key code of city` says that each entity is a city of the vocabulary, or of the
//! package the kind came from. So a code that no city has is refused, in the rows and in a claim.
use crate::model::{Thing, Universe, Vocabulary};
use crate::pack::Package;
use crate::rows::{Rows, apply_joins, matches, rows_where, text};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

/// The packages that one of these kinds is of.
fn brought<'a>(v: &'a Vocabulary, kinds: &[String]) -> impl Iterator<Item = &'a Package> {
    let of = |p: &&Package| kinds.iter().any(|k| p.kind(k).is_some_and(|x| v.kinds.get(k) == Some(x)));
    v.packages.values().map(|p| &**p).filter(of)
}
/// The things of these kinds: the ones here, and all the others of the package that a kind is of. Who imports one city may
/// have a table of all of them.
pub fn things<'a, 'k>(v: &'a Vocabulary, kinds: &'k [String]) -> impl Iterator<Item = (&'a str, &'a Thing)> + use<'a, 'k> {
    let others = brought(v, kinds).flat_map(|p| p.own()).filter(|(id, _)| !v.things.contains_key(*id));
    v.things.iter().chain(others).filter(|(_, t)| kinds.contains(&t.kind)).map(|(id, t)| (id.as_str(), &**t))
}
/// What a key may be, for a thing: its name, what it is, or another way to write it.
pub(crate) fn spellings<'a>(id: &'a str, t: &'a Thing) -> impl Iterator<Item = &'a str> {
    [id, &t.is].into_iter().chain(t.also.iter().map(String::as_str))
}
/// Every thing that this key may be.
pub fn named<'a>(v: &'a Vocabulary, kinds: &'a [String], key: &str) -> Vec<(&'a str, &'a Thing)> {
    let of = |(_, t): &(&String, &std::sync::Arc<Thing>)| kinds.contains(&t.kind);
    let here = v.things.iter().filter(of).filter(|(id, t)| spellings(id, t).any(|s| s == key));
    let others = brought(v, kinds).flat_map(|p| p.spelt(key)).filter(of).filter(|(id, _)| !v.things.contains_key(*id));
    here.chain(others).map(|(id, t)| (id.as_str(), &**t)).collect()
}
/// The thing of these kinds that has this name.
pub fn thing<'a>(v: &'a Vocabulary, kinds: &'a [String], id: &str) -> Option<(&'a str, &'a Thing)> {
    let found = match v.things.get_key_value(id) {
        Some(here) => Some(here).filter(|(_, t)| kinds.contains(&t.kind)),
        None => brought(v, kinds)
            .filter(|p| p.own.contains(id))
            .find_map(|p| p.words.things.get_key_value(id).filter(|(_, t)| kinds.contains(&t.kind))),
    };
    found.map(|(id, t)| (id.as_str(), &**t))
}
/// The keys of a universe that are this thing, as the rows write them.
pub fn keys(rows: &dyn Rows, u: &Universe, id: &str, t: &Thing) -> Vec<Value> {
    let own: Vec<&str> = spellings(id, t).collect();
    let Ok(joined) = rows_where(rows, u, &u.key, &own) else { return vec![] };
    let here = joined.iter().filter(|r| matches(r, u.only.as_ref())).filter_map(|r| r.get(&u.key));
    let mut out: Vec<Value> = vec![];
    for k in here.chain(u.lacks.iter().map(|l| &l.key)) {
        if own.contains(&text(k).as_str()) && !out.iter().any(|o| text(o) == text(k)) {
            out.push(k.clone())
        }
    }
    out
}

/// Whether the days a value speaks of are out of the life of a thing: "2018", "2018/2022", "2018-05".
pub fn out_of_time(t: &Thing, covers: &str) -> Option<String> {
    let (first, last) = covers.split_once('/').unwrap_or((covers, covers));
    let day = |d: &str| {
        d.len() >= 4 && d.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() })
    };
    if !day(first) || !day(last) {
        return None;
    }
    // a year is before a day when it is before the year of that day
    let before = |a: &str, b: &str| {
        let n = a.len().min(b.len());
        a[..n] < b[..n]
    };
    let mut ended = None;
    for (from, until) in t.lives() {
        if let Some(from) = from.filter(|f| before(last, f)) {
            return Some(match ended {
                Some(u) => format!("it ended on {u}, and began again on {from}"),
                None => format!("it began on {from}"),
            });
        }
        ended = Some(until.filter(|u| before(u, first))?);
    }
    ended.map(|u| format!("it ended on {u}"))
}

/// The keys of the rows that are no thing, or are not the one that the label of their row names.
pub fn wrong(v: &Vocabulary, name: &str, u: &Universe, rows: &dyn Rows) -> Option<String> {
    const SHOWN: usize = 3;
    if u.kinds.is_empty() {
        return None;
    }
    let joined = apply_joins(rows, &u.data, &u.joins).ok()?;
    let mut by: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut called: HashMap<String, Vec<&str>> = HashMap::new();
    for (id, t) in things(v, &u.kinds) {
        for s in spellings(id, t) {
            let all = by.entry(s).or_default();
            if all.last() != Some(&id) {
                all.push(id)
            }
        }
        for s in spellings(id, t).chain(t.full.values().map(String::as_str)) {
            called.entry(s.to_lowercase()).or_default().push(id)
        }
    }
    let kinds = u.kinds.join(" or ");
    let (mut seen, mut out) = (HashSet::new(), vec![]);
    let here = joined.iter().filter(|r| matches(r, u.only.as_ref()));
    let here = here.filter_map(|r| Some((r.get(&u.key)?, u.label.as_ref().and_then(|l| r.get(l)))));
    for (key, label) in here.chain(u.lacks.iter().map(|l| (&l.key, None))).filter(|(k, _)| !k.is_null()) {
        let key = text(key);
        if seen.contains(&key) {
            continue;
        }
        let label = label.filter(|l| !l.is_null()).map(text);
        match by.get(key.as_str()) {
            None => {
                let who = label.map(|l| format!(" ({l})")).unwrap_or_default();
                out.push(format!("no {kinds} is \"{key}\"{who}"))
            }
            Some(ids) => {
                // a name of the rows may be written in another way; the name of another thing is another thing
                let other =
                    label.as_ref().and_then(|l| called.get(&l.to_lowercase())).filter(|o| !o.iter().any(|i| ids.contains(i)));
                if let (Some(other), Some(label)) = (other, &label) {
                    out.push(format!(
                        "\"{key}\" is {} and its row says \"{label}\", which is {}",
                        ids.join(" or "),
                        other.join(" or ")
                    ))
                }
            }
        }
        seen.insert(key);
    }
    let more = out.len().saturating_sub(SHOWN);
    out.truncate(SHOWN);
    let more = if more > 0 { format!("; and {more} more") } else { String::new() };
    (!out.is_empty()).then(|| format!("E406: {}, the rows of universe {name}: {}{more}", u.data, out.join("; ")))
}
