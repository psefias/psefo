//! Psefo for JavaScript / Browser WebAssembly: JSON in, JSON out.
//! Exposes the full deterministic compiler, exact-rational evaluator, documentary evidence verifier,
//! strict dataset SHA-256 verification (`E402`), Level-3 causal recheck & snapshot diff,
//! auto-sealing (`seal`), canonical formatter, structured diagnostics, and offline RFC 6962 + Ed25519
//! receipt creation, signing, and verification.
use indexmap::IndexMap;
use psefo::ledger::{
    export::{ExportFormat, export_receipt as ledger_export_receipt},
    schema::{ClaimReceipt, LedgerEntry},
    signing,
};
use psefo::{
    Row, Rows, Vocabulary,
    book::{self, Frozen},
    parse_without_rows, prints,
    recheck::RecheckStatus,
    rules,
};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use wasm_bindgen::prelude::*;

type Texts = IndexMap<String, String>;

fn read<T: serde::de::DeserializeOwned>(what: &str, json: &str) -> Result<T, String> {
    serde_json::from_str(json).map_err(|e| format!("{what}: {e}"))
}

struct Memory {
    tables: HashMap<String, (Vec<Row>, String)>,
    documents: HashMap<String, String>,
}
impl Rows for Memory {
    fn rows(&self, data: &str) -> &[Row] {
        self.tables.get(data).map_or(&[], |(rows, _)| rows)
    }
    fn document(&self, id: &str) -> Option<&str> {
        self.documents.get(id).map(String::as_str)
    }
}
impl Frozen for Memory {
    fn sha(&self, data: &str) -> Option<String> {
        self.tables.get(data).map(|(_, sha)| sha.clone())
    }
}

fn parse_store(tables: &str, documents: Option<&str>) -> Result<Memory, String> {
    let tables = read::<HashMap<String, String>>("tables", tables)?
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
    let documents = match documents.map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => read::<HashMap<String, String>>("documents", raw)?,
        None => HashMap::new(),
    };
    Ok(Memory { tables, documents })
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

/// `tables` is {"name": "one JSON row a line"}; optional `documents` is {"doc_id": "raw archived text"}.
/// The verdict of every claim: {"id": {"verdict", "result", …}}. Enforces strict dataset `sha256` (`E402`).
#[wasm_bindgen]
pub fn check(texts: &str, tables: &str, documents: Option<String>) -> Result<String, String> {
    let store = parse_store(tables, documents.as_deref())?;
    let b = book::book(read::<Texts>("texts", texts)?.into_iter().collect(), Some(&store), false)?;
    serde_json::to_string(&book::check(&b, &store)?.0).map_err(|e| e.to_string())
}

/// The answer of every `ask`: {"id": {"answer", "verdict", "claim", …}}. An answer comes with the claims that state it, proved.
#[wasm_bindgen]
pub fn ask(texts: &str, tables: &str) -> Result<String, String> {
    let store = parse_store(tables, None)?;
    let b = book::book(read::<Texts>("texts", texts)?.into_iter().collect(), Some(&store), false)?;
    serde_json::to_string(&book::ask(&b, &store)?).map_err(|e| e.to_string())
}

/// The points of the figures of each psefo, read from the frozen rows: {"psefo": [[{"by", "over", "value": {"number": "24"}}]]}.
#[wasm_bindgen]
pub fn read_figures(texts: &str, tables: &str) -> Result<String, String> {
    let store = parse_store(tables, None)?;
    let b = book::book(read::<Texts>("texts", texts)?.into_iter().collect(), Some(&store), false)?;
    serde_json::to_string(&book::figures(&b, &store)?).map_err(|e| e.to_string())
}

/// The rows of the tables of each psefo, read from the frozen rows: {"psefo": [[{"key", "name", "cells": [{"number": "6.85"}]}]]}.
#[wasm_bindgen]
pub fn read_tables(texts: &str, tables: &str) -> Result<String, String> {
    let store = parse_store(tables, None)?;
    let b = book::book(read::<Texts>("texts", texts)?.into_iter().collect(), Some(&store), false)?;
    serde_json::to_string(&book::tables(&b, &store)?).map_err(|e| e.to_string())
}

/// The entity profiles of the dossiers of each psefo, read from the frozen rows.
#[wasm_bindgen]
pub fn read_dossiers(texts: &str, tables: &str) -> Result<String, String> {
    let store = parse_store(tables, None)?;
    let b = book::book(read::<Texts>("texts", texts)?.into_iter().collect(), Some(&store), false)?;
    serde_json::to_string(&book::dossiers(&b, &store)?).map_err(|e| e.to_string())
}

/// Full verification returning verdicts, real SHA-256 prints (`claim`, `measures`, `data`, `proof`), and warnings.
/// Enforces strict `dataset.sha256` validation (`E402`) and supports optional archived `documents` for documentary claims.
#[wasm_bindgen]
pub fn check_full(texts: &str, tables: &str, documents: Option<String>) -> Result<String, String> {
    let store = parse_store(tables, documents.as_deref())?;
    let b = book::book(read::<Texts>("texts", texts)?.into_iter().collect(), Some(&store), false)?;
    let (answers, warnings) = book::check(&b, &store)?;
    let entries = b.all.entries();
    let engine = format!("psefo {}", env!("CARGO_PKG_VERSION"));
    let mut print_map = Map::new();
    for (cid, entry) in &entries {
        if let Some(claim) = &entry.claim {
            let cp = prints::claim(entry);
            let mp = prints::measures(&b.vocabulary, claim);
            let dp = prints::claim_data(&b.vocabulary, claim, |t| book::table_sha(&b, &store, t), |d| store.doc_sha(d))
                .unwrap_or_else(|| prints::sha256(b"{}"));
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

/// Multi-source Belnap FOUR adjudication: `sources` is {"source_name": {"table": "jsonl..."}}.
#[wasm_bindgen]
pub fn check_multi_source(texts: &str, sources: &str) -> Result<String, String> {
    use psefo::multi::{Verdict4, evaluate_multi_source};

    let raw_sources = read::<IndexMap<String, String>>("sources", sources)?;
    let mut stores: IndexMap<String, Memory> = IndexMap::with_capacity(raw_sources.len());
    for (src_name, tables_json) in raw_sources {
        stores.insert(src_name, parse_store(&tables_json, None)?);
    }
    if stores.is_empty() {
        return Err("at least one frozen source is required".into());
    }
    let first = stores.values().next().unwrap();
    let b = book::book(read::<Texts>("texts", texts)?.into_iter().collect(), Some(first), false)?;
    let refs: Vec<(&str, &dyn Frozen)> = stores.iter().map(|(n, s)| (n.as_str(), s as &dyn Frozen)).collect();
    let answers = evaluate_multi_source(&b, &refs)?;
    let count4 = |v: Verdict4| answers.values().filter(|a| a.verdict4 == v).count();
    let n_true = count4(Verdict4::True);
    serde_json::to_string(&json!({
        "ok": n_true == answers.len(),
        "summary": {
            "total": answers.len(),
            "true": n_true,
            "false": count4(Verdict4::False),
            "unproven": count4(Verdict4::Unproven),
            "both": count4(Verdict4::Both),
        },
        "verdicts": answers
    }))
    .map_err(|e| e.to_string())
}

/// Level-3 causal recheck in WebAssembly comparing archived `record` blocks against fresh verdicts.
/// Enforces strict `dataset.sha256` validation (`E402`) and supports optional archived `documents`.
#[wasm_bindgen]
pub fn recheck(texts: &str, tables: &str, documents: Option<String>) -> Result<String, String> {
    let store = parse_store(tables, documents.as_deref())?;
    let b = book::book(read::<Texts>("texts", texts)?.into_iter().collect(), Some(&store), false)?;
    let report = book::recheck(&b, &store)?;
    let clean = report
        .values()
        .all(|r| matches!(r.status, RecheckStatus::Same | RecheckStatus::Moved | RecheckStatus::Repaired | RecheckStatus::New));
    serde_json::to_string(&json!({ "clean": clean, "recheck": report })).map_err(|e| e.to_string())
}

/// Structured edition-to-edition diff between two snapshots without requiring embedded `record` blocks.
/// If `old_tables` is provided, `old_texts` is evaluated directly against `old_tables` (and optional `old_documents`);
/// if `old_tables` is `None`/empty, embedded `record` blocks in `old_texts` are used as the baseline.
#[wasm_bindgen]
pub fn recheck_diff(
    old_texts: &str,
    old_tables: Option<String>,
    new_texts: &str,
    new_tables: &str,
    old_documents: Option<String>,
    new_documents: Option<String>,
) -> Result<String, String> {
    let old_store = match old_tables.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(t) => Some(parse_store(t, old_documents.as_deref())?),
        None => None,
    };
    let new_store = parse_store(new_tables, new_documents.as_deref())?;
    let old_book = book::book(
        read::<Texts>("old_texts", old_texts)?.into_iter().collect(),
        old_store.as_ref().map(|s| s as &dyn Rows),
        old_store.is_none(),
    )?;
    let new_book = book::book(read::<Texts>("new_texts", new_texts)?.into_iter().collect(), Some(&new_store), false)?;
    let report = book::recheck_diff(&old_book, old_store.as_ref().map(|s| s as &dyn Frozen), &new_book, &new_store)?;
    let clean = report
        .values()
        .all(|r| matches!(r.status, RecheckStatus::Same | RecheckStatus::Moved | RecheckStatus::Repaired | RecheckStatus::New));
    serde_json::to_string(&json!({ "clean": clean, "recheck": report })).map_err(|e| e.to_string())
}

/// Evaluate every claim and automatically seal canonical `record` blocks (with all 4 SHA-256 prints) into the `.psefo` texts.
#[wasm_bindgen]
pub fn seal(texts: &str, tables: &str, at: &str, documents: Option<String>) -> Result<String, String> {
    let store = parse_store(tables, documents.as_deref())?;
    let parsed_texts = read::<Texts>("texts", texts)?;
    let b = book::book(parsed_texts.clone().into_iter().collect(), Some(&store), false)?;
    let recorded = book::record(&b, &store, at)?;
    let mut all_files = parsed_texts;
    let mut changed_map = Map::new();
    for (file, content) in recorded.changed {
        all_files.insert(file.clone(), content.clone());
        changed_map.insert(file, Value::String(content));
    }
    serde_json::to_string(&json!({
        "files": all_files,
        "changed": changed_map,
        "summary": recorded.summary,
        "warnings": recorded.warnings
    }))
    .map_err(|e| e.to_string())
}

/// Build canonical RFC 6962 `psefo-receipt/1` receipts directly in WebAssembly (signed with Ed25519 when `secret_key_hex`
/// is supplied, or canonical unsigned receipts when omitted/empty).
#[wasm_bindgen]
pub fn build_receipts(
    texts: &str,
    tables: &str,
    origin: &str,
    timestamp: &str,
    secret_key_hex: Option<String>,
    documents: Option<String>,
) -> Result<String, String> {
    build_receipts_hybrid(texts, tables, origin, timestamp, secret_key_hex, None, None, documents)
}

/// Build canonical RFC 6962 `psefo-receipt/1` receipts with optional hybrid post-quantum co-signatures
/// (`pq_algorithm`: `"ml-dsa-65"` | `"slh-dsa-sha2-128s"` | `"none"`).
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn build_receipts_hybrid(
    texts: &str,
    tables: &str,
    origin: &str,
    timestamp: &str,
    secret_key_hex: Option<String>,
    pq_algorithm: Option<String>,
    pq_seed_hex: Option<String>,
    documents: Option<String>,
) -> Result<String, String> {
    let store = parse_store(tables, documents.as_deref())?;
    let b = book::book(read::<Texts>("texts", texts)?.into_iter().collect(), Some(&store), false)?;
    let (answers, warnings) = book::check(&b, &store)?;
    let entries = b.all.entries();
    let written_map = b.all.written();
    let engine = format!("psefo {}", env!("CARGO_PKG_VERSION"));
    let mut ledger_entries = Vec::new();
    for (idx, (cid, eval)) in answers.iter().enumerate() {
        let entry = &entries[cid];
        let Some(claim) = &entry.claim else { continue };
        let cp = prints::claim(entry);
        let mp = prints::measures(&b.vocabulary, claim);
        let dp = prints::claim_data(&b.vocabulary, claim, |t| book::table_sha(&b, &store, t), |d| store.doc_sha(d))
            .unwrap_or_else(|| prints::sha256(b"{}"));
        let written = written_map.get(cid.as_str()).map(|s| s.to_string());
        ledger_entries.push(LedgerEntry::build(
            idx as u64,
            cid.clone(),
            eval.verdict,
            eval.result.clone(),
            timestamp,
            engine.clone(),
            written,
            cp,
            mp,
            dp,
        ));
    }
    let kp = match secret_key_hex.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(sk) => Some(signing::resolve_signing_keypair(sk, pq_algorithm.as_deref(), pq_seed_hex.as_deref())?),
        None => None,
    };
    let signed = kp.is_some();
    let (checkpoint, receipts) = signing::build_receipts_with_keypair(ledger_entries, origin, timestamp, kp.as_ref())?;
    let mut receipt_map = Map::new();
    for r in receipts {
        receipt_map.insert(r.entry.claim_id.clone(), serde_json::to_value(r).map_err(|e| e.to_string())?);
    }
    serde_json::to_string(&json!({
        "origin": checkpoint.origin,
        "tree_size": checkpoint.tree_size,
        "root_hash": checkpoint.root_hash,
        "signed": signed,
        "checkpoint": checkpoint,
        "receipts": receipt_map,
        "warnings": warnings
    }))
    .map_err(|e| e.to_string())
}

/// Sign (or re-sign) a canonical `psefo-receipt/1` receipt JSON with a 32-byte hex Ed25519 secret key.
#[wasm_bindgen]
pub fn sign_receipt(receipt_json: &str, secret_key_hex: &str) -> Result<String, String> {
    sign_receipt_hybrid(receipt_json, secret_key_hex, None, None)
}

/// Sign (or re-sign) a canonical `psefo-receipt/1` receipt JSON with hybrid Ed25519 + NIST PQC (`ML-DSA-65` / `SLH-DSA`).
#[wasm_bindgen]
pub fn sign_receipt_hybrid(
    receipt_json: &str,
    secret_key_hex: &str,
    pq_algorithm: Option<String>,
    pq_seed_hex: Option<String>,
) -> Result<String, String> {
    let receipt: ClaimReceipt = read("receipt", receipt_json)?;
    let kp = signing::resolve_signing_keypair(secret_key_hex, pq_algorithm.as_deref(), pq_seed_hex.as_deref())?;
    let signed = signing::sign_receipt_with_keypair(receipt, &kp)?;
    serde_json::to_string(&signed).map_err(|e| e.to_string())
}

/// Export a `psefo-receipt/1` receipt as W3C PROV-DM (`"prov-dm"`), C2PA assertion (`"c2pa"`), or Sigstore `"sigstore"`.
#[wasm_bindgen]
pub fn export_receipt(receipt_json: &str, format: &str, asset_sha256: Option<String>) -> Result<String, String> {
    let receipt: ClaimReceipt = read("receipt", receipt_json)?;
    let fmt = ExportFormat::parse(format)?;
    let val = ledger_export_receipt(&receipt, fmt, asset_sha256.as_deref().map(str::trim).filter(|s| !s.is_empty()))?;
    serde_json::to_string(&val).map_err(|e| e.to_string())
}

/// Derive the lowercase-hex Ed25519 public key from a 32-byte hex secret key.
#[wasm_bindgen]
pub fn derive_pubkey(secret_key_hex: &str) -> Result<String, String> {
    signing::derive_pubkey(secret_key_hex)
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

/// A day, a month or a year in full, as `{id in_full}` prints it: "18 de novembro de 2026", "November 2026".
#[wasm_bindgen]
pub fn day_in_full(date: &str, language: &str) -> Result<String, String> {
    psefo::day::long(date, language)
}

/// What `{id modifiers}` prints in a language, from the entry `tree` gives under `numbers`: "1,2 bilhão", "2ª", "3,85".
/// A slot the claim does not decide is refused with its code.
#[wasm_bindgen]
pub fn print_slot(entry: &str, modifiers: &str, language: &str) -> Result<String, String> {
    psefo::slot::print_json(entry, modifiers, language)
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
