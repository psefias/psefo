//! Rows for Psefo from where they are kept. The verifier has no network: this part reads the `source` blocks, brings the
//! rows of each kind it knows, and never writes to a source.
use crate::book::{self, Book, Frozen};
use crate::{Row, Rows, prints};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap};

pub mod bigquery;
pub mod cli;
pub mod draft;
pub mod live;
mod pages;
pub mod pg;
pub mod select;
pub mod web;

/// The rows of a query, with the print that names them.
#[derive(Clone, Debug)]
pub struct Answer {
    pub rows: Vec<Row>,
    pub print: String,
    pub bytes: u64,
}

/// What brings the rows of one kind of source: all of an address, or a query of it.
pub trait Reader {
    fn read(&self, address: &str, sql: Option<&str>) -> Result<Answer, String>;
    /// A `.psefo` drafted from what is at an address.
    fn draft(&self, _address: &str) -> Result<draft::Draft, String> {
        Err("only a source of kind web is drafted".into())
    }
}
/// The readers, by the `kind` they answer for.
pub type Readers = BTreeMap<&'static str, Box<dyn Reader>>;

/// The rows that were brought, by dataset. They have no file, so no print of a file.
#[derive(Default)]
pub struct Brought(pub HashMap<String, Vec<Row>>);
impl Rows for Brought {
    fn rows(&self, data: &str) -> &[Row] {
        self.0.get(data).map_or(&[], Vec::as_slice)
    }
}
impl Frozen for Brought {
    fn sha(&self, _data: &str) -> Option<String> {
        None
    }
}

/// The rows of every dataset with a source of a kind that is known. `kept` gives the ones already read, by their print.
pub fn fetch(readers: &Readers, b: &Book, kept: &HashMap<String, Vec<Row>>) -> Result<Brought, String> {
    let declared = b.all.datasets();
    let mut out = HashMap::new();
    for (id, d) in &declared {
        if let Some(rows) = d.rows_sha256.as_ref().and_then(|p| kept.get(p)) {
            out.insert((*id).to_owned(), rows.clone());
        }
    }
    for (id, s) in book::sources(b)?.as_object().into_iter().flatten() {
        let (kind, address) = (s["source"]["kind"].as_str(), s["source"]["address"].as_str().unwrap_or_default());
        let Some(reader) = kind.and_then(|k| readers.get(k)).filter(|_| !out.contains_key(id)) else { continue };
        out.insert(id.clone(), reader.read(address, s["sql"].as_str()).map_err(|e| format!("dataset \"{id}\": {e}"))?.rows);
    }
    Ok(Brought(out))
}

/// The verdict of every claim, over rows that were read now or kept from a query.
pub fn check(readers: &Readers, files: Vec<(String, String)>, kept: &HashMap<String, Vec<Row>>) -> Result<Value, String> {
    let read = book::book(files.clone(), None, true)?;
    let rows = fetch(readers, &read, kept)?;
    if let Some(id) = read.all.datasets().keys().find(|id| !rows.0.contains_key(**id)) {
        return Err(format!(
            "no rows for dataset \"{id}\": it says `from` a source of kind {}, or the rows_sha256 of a query",
            readers.keys().copied().collect::<Vec<_>>().join(", ")
        ));
    }
    let b = book::book(files, Some(&rows), false)?;
    let (answers, warnings) = book::check(&b, &rows)?;
    let count = |v| answers.values().filter(|a| a.verdict == v).count();
    let (yes, no, open) = (count(crate::Verdict::True), count(crate::Verdict::False), count(crate::Verdict::Unproven));
    let not_checked = book::not_checked(&b);
    Ok(json!({
        "ok": !answers.is_empty() && yes == answers.len(),
        "summary": { "total": answers.len(), "true": yes, "false": no, "unproven": open },
        "verdicts": answers,
        "warnings": warnings,
        "not_checked": not_checked
    }))
}

/// The declared print of each dataset beside the one its source gives today.
pub fn compare(readers: &Readers, b: &Book) -> Result<Value, String> {
    let rows = fetch(readers, b, &HashMap::new())?;
    let mut out = Map::new();
    for (id, d) in b.all.datasets() {
        let Some(now) = rows.0.get(id) else {
            let why = "no `source` block says where it is read: bring its rows with `psefo refresh --new`";
            out.insert(id.to_owned(), json!({ "same": null, "why": why }));
            continue;
        };
        let print = prints::rows(now);
        out.insert(
            id.to_owned(),
            json!({ "same": d.rows_sha256.as_ref() == Some(&print), "rows": now.len(), "rows_sha256": print, "declared": d.rows_sha256 }),
        );
    }
    Ok(Value::Object(out))
}
