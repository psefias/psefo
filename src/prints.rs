//! Prints: the sha256 of canonical JSON, one for each thing an answer depends on. Equal prints, equal answer.
use crate::model::*;
use crate::rules::Use;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;

pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// JSON with its keys sorted, no blanks, and text in NFC.
fn canonical(v: &Value, out: &mut String) {
    let text = |s: &str, out: &mut String| out.push_str(&Value::from(s.nfc().collect::<String>()).to_string());
    match v {
        Value::Object(o) => {
            let mut entries: Vec<(String, &Value)> = o.iter().map(|(k, v)| (k.nfc().collect::<String>(), v)).collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            out.push('{');
            for (i, (k, val)) in entries.into_iter().enumerate() {
                if i > 0 {
                    out.push(',')
                }
                out.push_str(&Value::from(k).to_string());
                out.push(':');
                canonical(val, out)
            }
            out.push('}');
        }
        Value::Array(a) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',')
                }
                canonical(x, out)
            }
            out.push(']')
        }
        Value::String(s) => text(s, out),
        _ => out.push_str(&v.to_string()),
    }
}
/// Serialize JSON with NFC-normalized keys sorted lexicographically and no whitespace.
pub fn canonical_json(v: &Value) -> String {
    let mut s = String::new();
    canonical(v, &mut s);
    s
}

fn print(v: &Value) -> String {
    sha256(canonical_json(v).as_bytes())
}

/// What is stated: the tree of the claim with what it prints. Not its id, nor who wrote it.
pub fn claim(e: &Entry) -> String {
    let mut v = json!({ "kind": e.kind, "value": e.value, "decimals": e.decimals, "claim": e.claim });
    if let Some(ex) = &e.exact {
        v["exact"] = json!(ex);
    }
    print(&v)
}

/// A number with a query of its own: what it says and what is run, with the text of its prelude and not its name.
pub fn queried(e: &Entry, prelude: Option<&str>) -> String {
    let mut v = json!({ "value": e.value, "decimals": e.decimals, "printed": e.printed, "query": e.query, "after": prelude });
    if let Some(rows) = &e.rows {
        v["rows"] = json!(rows)
    }
    print(&v)
}

/// Every definition the claim reaches, without the names shown to a reader.
pub fn measures(v: &Vocabulary, c: &Claim) -> String {
    let mut used = Use::of(c, &v.terms);
    used.expand_derived(&v.measures);
    let bare = |x: Option<Value>| {
        let mut x = x.unwrap_or_default();
        if let Value::Object(o) = &mut x {
            o.shift_remove("name");
            o.shift_remove("wording");
            o.shift_remove("unitNames");
        }
        x
    };
    fn tree<T: serde::Serialize>(x: Option<&T>) -> Option<Value> {
        x.and_then(|x| serde_json::to_value(x).ok())
    }
    let mut out = serde_json::Map::new();
    let mut add = |kind: &str, id: &String, x: Option<Value>| {
        out.insert(format!("{kind} {id}"), bare(x));
    };
    for id in &used.measures {
        add("measure", id, tree(v.measures.get(id)))
    }
    for id in &used.universes {
        add("universe", id, tree(v.universes.get(id)))
    }
    for id in &used.terms {
        add("term", id, tree(v.terms.get(id)))
    }
    for id in used.measures.iter().filter_map(|m| v.measures.get(m)).filter_map(|m| m.period.named()) {
        add("period", id, tree(v.periods.get(id)))
    }
    print(&Value::Object(out))
}

/// The frozen tables a claim reads.
pub fn tables(v: &Vocabulary, c: &Claim) -> Vec<String> {
    tables_of(v, Use::of(c, &v.terms))
}
/// The frozen tables behind what is used.
pub fn tables_of(v: &Vocabulary, mut used: Use) -> Vec<String> {
    used.expand_derived(&v.measures);
    used.measures
        .iter()
        .filter_map(|m| v.measures.get(m))
        .flat_map(|m| std::iter::once(&m.data).chain(m.joins.iter().map(|j| &j.table)))
        .filter(|d| !d.is_empty())
        .chain(
            used.universes
                .iter()
                .filter_map(|u| v.universes.get(u))
                .flat_map(|u| std::iter::once(&u.data).chain(u.joins.iter().map(|j| &j.table))),
        )
        .cloned()
        .collect()
}

/// The frozen tables a query names, between double quotes as SQL writes them.
pub fn tables_of_query<'a>(query: &str, datasets: impl Iterator<Item = &'a str>) -> Vec<String> {
    datasets.filter(|d| query.contains(&format!("\"{d}\""))).map(str::to_owned).collect()
}

/// One cell as it is printed: 5, 5.0 and 5.00 are one number; a text is not the number it looks like.
fn cell(v: &Value) -> Value {
    match v {
        Value::Number(_) => crate::rows::exact(v).map_or_else(|| v.clone(), |x| json!({ "n": x.to_exact_string() })),
        other => other.clone(),
    }
}
/// The rows themselves, wherever they were kept: neither their order, nor that of their columns, nor how a number is written
/// changes the print. A cell without a value is a cell that is not there. A row given twice counts twice.
pub fn rows(rows: &[crate::rows::Row]) -> String {
    let mut each: Vec<String> = rows
        .iter()
        .map(|r| print(&Value::Object(r.iter().filter(|(_, v)| !v.is_null()).map(|(k, v)| (k.clone(), cell(v))).collect())))
        .collect();
    each.sort_unstable();
    sha256(each.join("\n").as_bytes())
}

/// The rows that were read: every table with its sha256. None when the sha256 of one is not known, or there is none.
pub fn data(tables: &[String], sha: impl Fn(&str) -> Option<String>) -> Option<String> {
    let all = tables.iter().map(|t| Some((t.clone(), Value::from(sha(t)?)))).collect::<Option<serde_json::Map<_, _>>>()?;
    (!all.is_empty()).then(|| print(&Value::Object(all)))
}

/// Data provenance print for any claim — tabular (table SHA-256s) or documentary (archived text/snapshot/search/adjudication hashes).
pub fn claim_data(
    v: &Vocabulary,
    c: &Claim,
    table_sha: impl Fn(&str) -> Option<String>,
    doc_sha: impl Fn(&str) -> Option<String>,
) -> Option<String> {
    match c {
        Claim::Quote { doc, text_sha256, .. } => {
            let h = doc_sha(doc).unwrap_or_else(|| text_sha256.clone());
            Some(print(&json!({ "kind": "quote", "doc": doc, "sha256": h })))
        }
        Claim::Absence { searches, .. } => {
            let items: Vec<Value> = searches
                .iter()
                .map(|s| {
                    let h = s.doc.as_deref().and_then(&doc_sha).or_else(|| doc_sha(&s.url)).unwrap_or_else(|| s.sha256.clone());
                    json!({ "url": s.url, "query": s.query, "at": s.at, "sha256": h })
                })
                .collect();
            Some(print(&json!({ "kind": "absence", "searches": items })))
        }
        Claim::Reference { doi, url, snapshot_sha256, doc, .. } => {
            let h = doc
                .as_deref()
                .and_then(&doc_sha)
                .or_else(|| url.as_deref().and_then(&doc_sha))
                .or_else(|| doi.as_deref().and_then(&doc_sha))
                .unwrap_or_else(|| snapshot_sha256.clone());
            Some(print(&json!({ "kind": "reference", "doi": doi, "url": url, "sha256": h })))
        }
        Claim::Adjudication { subject, coders, verdicts, decision, adjudicator, at, agreed, total, .. } => Some(print(&json!({
            "kind": "adjudication",
            "subject": subject,
            "coders": coders,
            "verdicts": verdicts,
            "decision": decision,
            "adjudicator": adjudicator,
            "at": at,
            "agreed": agreed,
            "total": total,
        }))),
        _ => data(&tables(v, c), table_sha),
    }
}

/// Canonical SHA-256 of the multilingual prose texts inside a `psefo` passage.
pub fn text(passage: &Passage) -> String {
    let v = serde_json::to_value(&passage.texts).unwrap_or_else(|_| json!({}));
    print(&v)
}

/// Combined cryptographic proof commitment binding a claim, its measures, its frozen data, and the engine version.
pub fn proof(claim: &str, measures: &str, data: &str, engine: &str) -> String {
    print(&json!({ "claim": claim, "measures": measures, "data": data, "engine": engine }))
}
