//! Psefo for JavaScript: JSON in, JSON out. A problem in the text is thrown, with the file, the line and the code.
use indexmap::IndexMap;
use psefo::{
    Row, Rows,
    book::{self, Frozen},
    prints,
};
use std::collections::HashMap;
use wasm_bindgen::prelude::*;

type Texts = IndexMap<String, String>;
fn read<T: serde::de::DeserializeOwned>(what: &str, json: &str) -> Result<T, String> {
    serde_json::from_str(json).map_err(|e| format!("{what}: {e}"))
}

struct Memory(HashMap<String, (Vec<Row>, String)>);
impl Rows for Memory {
    fn rows(&self, data: &str) -> &[Row] {
        self.0.get(data).map_or(&[], |(rows, _)| rows)
    }
}
impl Frozen for Memory {
    fn sha(&self, data: &str) -> Option<String> {
        self.0.get(data).map(|(_, sha)| sha.clone())
    }
}

/// `texts` is {"file": "text"}. The tree of a book, with the answers its records hold; no rows are needed.
#[wasm_bindgen]
pub fn tree(texts: &str, published: bool) -> Result<String, String> {
    let b = book::book(read::<Texts>("texts", texts)?.into_iter().collect(), None, true)?;
    let t = book::tree(&b)?;
    Ok(if published { book::published(t) } else { t }.to_string())
}

/// `tables` is {"name": "one JSON row a line"}. The verdict of every claim: {"id": {"verdict", "result", …}}.
#[wasm_bindgen]
pub fn check(texts: &str, tables: &str) -> Result<String, String> {
    let rows = read::<HashMap<String, String>>("tables", tables)?
        .into_iter()
        .map(|(name, text)| {
            let list = text
                .lines()
                .filter(|l| !l.trim().is_empty())
                .map(serde_json::from_str)
                .collect::<Result<Vec<Row>, _>>()
                .map_err(|e| format!("{name}: {e}"))?;
            Ok((name, (list, prints::sha256(text.as_bytes()))))
        })
        .collect::<Result<_, String>>()?;
    let rows = Memory(rows);
    let b = book::book(read::<Texts>("texts", texts)?.into_iter().collect(), Some(&rows), false)?;
    serde_json::to_string(&book::check(&b, &rows)?.0).map_err(|e| e.to_string())
}

/// `changes` is {"id": {"entry", "check"} or null}: the entry as the tree has it, the checker's answer; null takes it out.
/// The files that change: {"file": "text"}.
#[wasm_bindgen]
pub fn put(texts: &str, changes: &str) -> Result<String, String> {
    let b = book::book(read::<Texts>("texts", texts)?.into_iter().collect(), None, true)?;
    let changed: Texts = book::put(&b, &read("changes", changes)?)?.into_iter().collect();
    serde_json::to_string(&changed).map_err(|e| e.to_string())
}

/// A day as a language prints it: "2026-11-18" is 18/11/2026 in pt, es and fr, 18.11.2026 in de and Nov. 18, 2026 in en.
#[wasm_bindgen]
pub fn day(day: &str, language: &str) -> Result<String, String> {
    psefo::day::print(day, language)
}

/// The JSON Schema of what `tree` returns.
#[wasm_bindgen]
pub fn schema() -> String {
    psefo::SCHEMA.into()
}

/// Every code a problem may have: {"E101": "what it means"}.
#[wasm_bindgen]
pub fn codes() -> String {
    serde_json::json!(psefo::codes::CODES.iter().copied().collect::<IndexMap<_, _>>()).to_string()
}
