//! A column frozen already rounded, and a measure that does not say so: "at least 2" would take 1.95 for 2.
use crate::model::*;
use crate::rows::{Rows, number};
use crate::rules::Use;
use indexmap::{IndexMap, IndexSet};

#[derive(Clone, Debug, PartialEq)]
pub struct Undeclared {
    pub measure: String,
    pub column: String,
    pub decimals: u32,
    /// The query rounds it. Else only the values look so: an amount in cents looks so too, and is exact.
    pub by_query: bool,
    /// A claim that compares it.
    pub claim: Option<String>,
}
impl Undeclared {
    pub fn refused(&self) -> bool {
        self.by_query && self.claim.is_some()
    }
}
impl std::fmt::Display for Undeclared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self { measure, column, decimals, .. } = self;
        let why = if self.by_query { "the query rounds it" } else { "no value has more" };
        write!(
            f,
            "measure {measure}: {column} has {decimals} decimals ({why}) and the measure does not say \"rounded {decimals}\""
        )?;
        if let Some(c) = &self.claim { write!(f, "; {c} compares it") } else { Ok(()) }
    }
}

/// The columns a query rounds, by the name it gives them: "round(a / b, 1) as share". A name rounded in one part of the
/// query and passed on keeps its name, so any part counts; with two roundings, the coarser.
pub fn rounded_columns(sql: &str) -> IndexMap<String, u32> {
    let text: String = sql.lines().map(|l| l.split("--").next().unwrap_or_default()).collect::<Vec<_>>().join(" ").to_lowercase();
    let mut out = IndexMap::new();
    // the decimals of the roundings of the item being read, one list for each open parenthesis
    let mut open: Vec<Vec<u32>> = vec![vec![]];
    let mut calls: Vec<Option<(usize, usize)>> = vec![];
    let word = |c: char| c.is_alphanumeric() || c == '_';
    // the end of an item: its name may stand without "as", "round(a) share"
    let bare = |item: &str, here: Option<&mut Vec<u32>>, out: &mut IndexMap<String, u32>| {
        let Some(here) = here else { return };
        let name = item.rsplit(')').next().unwrap_or_default().trim();
        let name = name.strip_prefix("end ").unwrap_or(name).trim().trim_matches('"');
        if let Some(d) = here.iter().min()
            && !name.is_empty()
            && name.chars().all(word)
        {
            let e = out.entry(name.to_owned()).or_insert(*d);
            *e = (*e).min(*d)
        }
        here.clear();
    };
    let (mut i, mut quoted) = (0, false);
    while let Some(c) = text[i..].chars().next() {
        let before = text[..i].chars().next_back().is_none_or(|c| !word(c));
        if c == '\'' {
            quoted = !quoted
        }
        if quoted {
            i += c.len_utf8();
            continue;
        }
        match c {
            '(' => {
                let name = text[..i].trim_end();
                calls
                    .push((name.ends_with("round") && !name.trim_end_matches("round").ends_with(word)).then_some((i + 1, i + 1)));
                open.push(vec![])
            }
            ',' if matches!(calls.last(), Some(Some(_))) => {
                if let Some(Some(call)) = calls.last_mut() {
                    call.1 = i
                }
            }
            ',' => bare(&text[..i], open.last_mut(), &mut out),
            ')' => {
                let inner = if open.len() > 1 { open.pop().unwrap_or_default() } else { vec![] };
                let here = open.last_mut().expect("the outermost list stays");
                match calls.pop().flatten() {
                    Some((from, comma)) => {
                        here.push(if comma == from { 0 } else { text[comma + 1..i].trim().parse().unwrap_or(0) })
                    }
                    None => here.extend(inner),
                }
            }
            'a' if before && text[i..].starts_with("as ") => {
                let name: String = text[i + 3..].trim_start().trim_start_matches('"').chars().take_while(|c| word(*c)).collect();
                // the alias of the item: "cast(x as double)" names a type, and has no rounding beside it after the call
                if let Some(d) = open.last().and_then(|o| o.iter().min())
                    && !name.is_empty()
                    && !["double", "float", "decimal", "numeric", "integer", "bigint", "varchar", "real"].contains(&name.as_str())
                {
                    let e = out.entry(name).or_insert(*d);
                    *e = (*e).min(*d)
                }
            }
            's' if before && text[i..].starts_with("select ") => {
                if let Some(o) = open.last_mut() {
                    o.clear()
                }
            }
            'f' if before && text[i..].starts_with("from ") => bare(&text[..i], open.last_mut(), &mut out),
            _ => {}
        }
        i += c.len_utf8();
    }
    out
}

/// The most decimals of a column, when it looks rounded: many values with a fraction, none with more than three places.
fn looks_rounded(rows: &dyn Rows, data: &str, column: &str) -> Option<u32> {
    let (mut most, mut seen) = (0, IndexSet::new());
    for x in rows.rows(data).iter().filter_map(|r| r.get(column).and_then(number)) {
        let places = x.to_string().split_once('.').map_or(0, |(_, d)| d.len() as u32);
        if places > 3 {
            return None;
        }
        if places > 0 {
            seen.insert(x.to_bits());
        }
        most = most.max(places);
    }
    (seen.len() >= 20).then_some(most)
}

pub fn undeclared(
    v: &Vocabulary,
    entries: &IndexMap<String, Entry>,
    datasets: &IndexMap<&str, &Dataset>,
    rows: &dyn Rows,
) -> Vec<Undeclared> {
    let mut compared: IndexMap<String, &String> = IndexMap::new();
    let mut used: IndexSet<String> = IndexSet::new();
    for (id, e) in entries {
        let Some(c) = &e.claim else { continue };
        let reached = Use::of(c, &v.terms).measures;
        // a value that is only printed, at the decimals of its column, is not compared
        if !matches!(c, Claim::Value { is: None, .. }) {
            for m in &reached {
                compared.entry(m.clone()).or_insert(id);
            }
        }
        used.extend(reached);
    }
    let mut queries: IndexMap<&str, IndexMap<String, u32>> = IndexMap::new();
    let mut out = vec![];
    for (id, m) in used.iter().filter_map(|id| Some((id, v.measures.get(id)?))) {
        let Some(column) = m.column.as_ref().filter(|_| m.rounded.is_none() && m.unit != "text") else { continue };
        let query = queries.entry(m.data.as_str()).or_insert_with(|| {
            datasets.get(m.data.as_str()).and_then(|d| d.sql.as_deref()).map(rounded_columns).unwrap_or_default()
        });
        let by_query = query.get(&column.to_lowercase()).copied();
        if let Some(decimals) = by_query.or_else(|| looks_rounded(rows, &m.data, column)) {
            out.push(Undeclared {
                measure: id.clone(),
                column: column.clone(),
                decimals,
                by_query: by_query.is_some(),
                claim: compared.get(id).map(|c| (*c).clone()),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::rounded_columns;
    fn of(sql: &str) -> Vec<(String, u32)> {
        rounded_columns(sql).into_iter().collect()
    }
    #[test]
    fn finds_what_a_query_rounds() {
        assert_eq!(of("select a, round(100.0 * b / c, 1) as share, d as total from t"), [("share".into(), 1)]);
        assert_eq!(
            of("SELECT ROUND(x) AS whole, round(coalesce(f(a, b), 0), 2) AS \"Two\" FROM t"),
            [("whole".into(), 0), ("two".into(), 2)]
        );
        assert_eq!(
            of("with p as (select cast(round(a, 1) as double) as x, n as y from t) select x, y from p"),
            [("x".into(), 1)]
        );
        assert_eq!(of("select max(round(a, 3)) as m, 'round(a, 1) as z' as s, background(a, 1) as g from t"), [("m".into(), 3)]);
        assert_eq!(
            of(
                "select round(100 * percent_rank() over (partition by a order by b)) pct_br, count(*) n, case when a then round(c, 2) end last from t"
            ),
            [("pct_br".into(), 0), ("last".into(), 2)]
        );
        assert_eq!(of("select a -- round(a, 1) as a\nfrom t"), []);
    }
}
