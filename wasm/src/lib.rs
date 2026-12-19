//! Psefo for JavaScript / Browser WebAssembly: JSON in, JSON out.
//! Exposes the full deterministic compiler, exact-rational evaluator, Level-3 causal recheck,
//! canonical formatter, structured diagnostics, and offline RFC 6962 + Ed25519 receipt verification.
use indexmap::{IndexMap, IndexSet};
use psefo::{
    Evaluator, Row, Rows, Vocabulary,
    book::{self, Frozen},
    model::Names,
    parse_without_rows, prints,
    recheck::{RecheckStatus, Snapshot, compare},
    rules,
};
use psefo_ledger::{schema::ClaimReceipt, signing};
use serde_json::{Map, Value, json};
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

fn parse_tables(tables: &str) -> Result<Memory, String> {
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
    Ok(Memory(rows))
}

/// `texts` is {"file": "text"}. The tree of a book, with the answers its records hold; no rows are needed.
#[wasm_bindgen]
pub fn tree(texts: &str, published: bool) -> Result<String, String> {
    let b = book::book(read::<Texts>("texts", texts)?.into_iter().collect(), None, true)?;
    let t = book::tree(&b)?;
    Ok(if published { book::published(t) } else { t }.to_string())
}

/// Format `{"file": "text"}` into canonical Psefo/1 text `{"file": "formatted"}`.
#[wasm_bindgen]
pub fn fmt(texts: &str) -> Result<String, String> {
    let b = book::book(read::<Texts>("texts", texts)?.into_iter().collect(), None, true)?;
    let mut out = Map::new();
    for ((f, _), p) in b.files.iter().zip(&b.read) {
        out.insert(f.clone(), Value::String(psefo::format(&p.document, &b.vocabulary, None)));
    }
    serde_json::to_string(&Value::Object(out)).map_err(|e| e.to_string())
}

/// Parse and statically type-check `{"file": "text"}` without row data, returning structured E001-E501 diagnostics.
#[wasm_bindgen]
pub fn diagnose(texts: &str) -> Result<String, String> {
    let files = read::<Texts>("texts", texts)?;
    let mut parsed_files: Vec<_> = files.values().map(|t| parse_without_rows(t, &Vocabulary::default())).collect();
    for _ in 0..if files.len() > 1 { 2 } else { 0 } {
        let own: Vec<Vocabulary> = parsed_files.iter().map(|p| p.document.vocabulary()).collect();
        parsed_files = files
            .values()
            .enumerate()
            .map(|(i, t)| {
                let mut outer = Vocabulary::default();
                for (k, v) in own.iter().enumerate() {
                    if k != i {
                        outer.extend(v);
                    }
                }
                parse_without_rows(t, &outer)
            })
            .collect();
    }
    let own: Vec<Vocabulary> = parsed_files.iter().map(|p| p.document.vocabulary()).collect();
    let mut diags = Vec::new();
    for (i, ((file, _), parsed)) in files.iter().zip(parsed_files).enumerate() {
        let mut outer = Vocabulary::default();
        for (k, v) in own.iter().enumerate() {
            if k != i {
                outer.extend(v);
            }
        }
        let mut problems = parsed.problems;
        problems.extend(rules::check_document(&parsed.document, &outer));
        for p in problems {
            diags.push(json!({
                "file": file,
                "code": p.code,
                "line": p.line,
                "column": p.column,
                "message": p.message
            }));
        }
    }
    serde_json::to_string(&json!({
        "ok": diags.is_empty(),
        "count": diags.len(),
        "diagnostics": diags
    }))
    .map_err(|e| e.to_string())
}

/// `tables` is {"name": "one JSON row a line"}. The verdict of every claim: {"id": {"verdict", "result", …}}.
#[wasm_bindgen]
pub fn check(texts: &str, tables: &str) -> Result<String, String> {
    let rows = parse_tables(tables)?;
    let b = book::book(read::<Texts>("texts", texts)?.into_iter().collect(), Some(&rows), false)?;
    serde_json::to_string(&book::check(&b, &rows)?.0).map_err(|e| e.to_string())
}

/// Full verification returning verdicts, real SHA-256 prints (`claim`, `measures`, `data`, `proof`), and warnings.
#[wasm_bindgen]
pub fn check_full(texts: &str, tables: &str) -> Result<String, String> {
    let rows = parse_tables(tables)?;
    let b = book::book(read::<Texts>("texts", texts)?.into_iter().collect(), Some(&rows), false)?;
    let (answers, warnings) = book::check(&b, &rows)?;
    let entries = b.all.entries();
    let engine = format!("psefo {}", env!("CARGO_PKG_VERSION"));
    let mut print_map = Map::new();
    for (cid, entry) in &entries {
        if let Some(claim) = &entry.claim {
            let cp = prints::claim(entry);
            let mp = prints::measures(&b.vocabulary, claim);
            let dp =
                prints::data(&prints::tables(&b.vocabulary, claim), |t| rows.sha(t)).unwrap_or_else(|| prints::sha256(b"{}"));
            let pp = prints::proof(&cp, &mp, &dp, &engine);
            print_map.insert(cid.clone(), json!({ "claim": cp, "measures": mp, "data": dp, "proof": pp }));
        }
    }
    let ok = answers.values().all(|a| a.verdict == psefo::Verdict::True);
    serde_json::to_string(&json!({
        "ok": ok,
        "engine": engine,
        "verdicts": answers,
        "prints": print_map,
        "warnings": warnings
    }))
    .map_err(|e| e.to_string())
}

/// Level-3 causal recheck in WebAssembly comparing archived `record` blocks against fresh verdicts.
#[wasm_bindgen]
pub fn recheck(texts: &str, tables: &str) -> Result<String, String> {
    let rows = parse_tables(tables)?;
    let b = book::book(read::<Texts>("texts", texts)?.into_iter().collect(), Some(&rows), false)?;
    let engine = format!("psefo {}", env!("CARGO_PKG_VERSION"));
    let entries = b.all.entries();
    let records = b.all.records();
    let ev = Evaluator::new(&b.vocabulary, &entries, &rows);
    let mut report = IndexMap::new();
    let mut all_ids: IndexSet<String> = entries.keys().cloned().collect();
    all_ids.extend(records.keys().map(|k| (*k).to_owned()));
    for id in all_ids {
        let was = records.get(id.as_str()).map(|r| Snapshot::from_record(r));
        let now_snap = entries.get(&id).and_then(|e| {
            let claim = e.claim.as_ref()?;
            let eval = ev.evaluate(e);
            let mut pr = Names::new();
            pr.insert("claim".into(), prints::claim(e));
            pr.insert("measures".into(), prints::measures(&b.vocabulary, claim));
            if let Some(d) = prints::data(&prints::tables(&b.vocabulary, claim), |t| rows.sha(t)) {
                pr.insert("data".into(), d);
            }
            Some(Snapshot::from_eval(&eval, engine.clone(), eval.result.clone(), pr))
        });
        if was.is_some() || now_snap.is_some() {
            report.insert(id, compare(was.as_ref(), now_snap.as_ref(), None));
        }
    }
    let clean = report
        .values()
        .all(|r| matches!(r.status, RecheckStatus::Same | RecheckStatus::Moved | RecheckStatus::Repaired | RecheckStatus::New));
    serde_json::to_string(&json!({ "clean": clean, "recheck": report })).map_err(|e| e.to_string())
}

/// Verify an offline `psefo-receipt/1` cryptographic claim receipt (RFC 6962 Merkle + Ed25519) in the browser.
#[wasm_bindgen]
pub fn verify_receipt(receipt_json: &str, pinned_pubkey: Option<String>) -> Result<String, String> {
    let receipt: ClaimReceipt = read("receipt", receipt_json)?;
    let pin = pinned_pubkey.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let report = signing::verify_receipt(&receipt, pin)?;
    serde_json::to_string(&report).map_err(|e| e.to_string())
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
