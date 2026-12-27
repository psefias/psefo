//! Native Python (PyO3) bindings for Psefo (`psefo/1`), `psefo-neural`, and `psefo-ledger`.
//!
//! All heavy compilation, exact `BigUint`/`Rat` evaluation, interval propagation, Kleene K3 logic,
//! Level-3 causal recheck, RLVR scoring, and RFC 6962 + Ed25519 verification run natively in Rust
//! with the Python GIL released (`py.allow_threads`), returning canonical JSON strings decoded by
//! the ergonomic `psefo` Python wrapper.
use indexmap::IndexMap;
use psefo::ledger::{
    export::{ExportFormat, export_receipt as ledger_export_receipt},
    schema::{ClaimReceipt, LedgerEntry},
    signing,
};
use psefo::neural::{
    alignment::AlignmentChecker,
    detector::ClaimDetector,
    reward::{FrozenData, PsefoOracle, extract_psefo_block},
};
use psefo::{
    Row, Rows, Verdict, Vocabulary,
    book::{self, Frozen},
    parse_without_rows, prints,
    recheck::RecheckStatus,
    rules,
};
use pyo3::{exceptions::PyValueError, prelude::*};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

type Texts = IndexMap<String, String>;

fn py_err(msg: impl Into<String>) -> PyErr {
    PyValueError::new_err(msg.into())
}

fn read_json<T: serde::de::DeserializeOwned>(what: &str, raw: &str) -> Result<T, String> {
    serde_json::from_str(raw).map_err(|e| format!("{what}: {e}"))
}

struct MemoryTables {
    tables: HashMap<String, (Vec<Row>, String)>,
    documents: HashMap<String, String>,
}

impl Rows for MemoryTables {
    fn rows(&self, data: &str) -> &[Row] {
        self.tables.get(data).map_or(&[], |(rows, _)| rows)
    }
    fn document(&self, id: &str) -> Option<&str> {
        self.documents.get(id).map(String::as_str)
    }
}

impl Frozen for MemoryTables {
    fn sha(&self, data: &str) -> Option<String> {
        self.tables.get(data).map(|(_, sha)| sha.clone())
    }
}

fn parse_store(tables_json: &str, documents_json: Option<&str>) -> Result<MemoryTables, String> {
    let raw: HashMap<String, String> = read_json("tables", tables_json)?;
    let mut parsed = HashMap::with_capacity(raw.len());
    for (name, text) in raw {
        let mut rows = Vec::new();
        for (idx, line) in text.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let row: Row = serde_json::from_str(line).map_err(|e| format!("{name}:{}: {e}", idx + 1))?;
            rows.push(row);
        }
        parsed.insert(name, (rows, prints::sha256(text.as_bytes())));
    }
    let documents = match documents_json.map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw_docs) => read_json("documents", raw_docs)?,
        None => HashMap::new(),
    };
    Ok(MemoryTables { tables: parsed, documents })
}

fn parse_frozen_data(tables_json: &str) -> Result<FrozenData, String> {
    let mem = parse_store(tables_json, None)?;
    let tables = mem.tables.into_iter().map(|(k, (rows, _))| (k, rows)).collect();
    Ok(FrozenData::from_tables(tables))
}

fn parse_expected_verdict(raw: &str) -> Result<Verdict, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "true" => Ok(Verdict::True),
        "false" => Ok(Verdict::False),
        "unproven" => Ok(Verdict::Unproven),
        other => Err(format!("invalid expected verdict {other:?}; expected 'true', 'false', or 'unproven'")),
    }
}

/// Full verification returning verdicts, SHA-256 prints (`claim`, `measures`, `data`, `proof`), and warnings.
#[pyfunction]
#[pyo3(signature = (texts_json, tables_json, documents_json = None))]
fn check_json(py: Python<'_>, texts_json: &str, tables_json: &str, documents_json: Option<&str>) -> PyResult<String> {
    let texts_owned = texts_json.to_owned();
    let tables_owned = tables_json.to_owned();
    let docs_owned = documents_json.map(str::to_owned);
    py.allow_threads(move || {
        let store = parse_store(&tables_owned, docs_owned.as_deref())?;
        let texts: Texts = read_json("texts", &texts_owned)?;
        let b = book::book(texts.into_iter().collect(), Some(&store), false)?;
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
        let ok = answers.values().all(|a| a.verdict == Verdict::True);
        serde_json::to_string(&json!({
            "ok": ok,
            "engine": engine,
            "verdicts": answers,
            "prints": print_map,
            "warnings": warnings
        }))
        .map_err(|e| e.to_string())
    })
    .map_err(py_err)
}

/// Multi-source Belnap FOUR adjudication across named table stores.
#[pyfunction]
fn check_multi_source_json(py: Python<'_>, texts_json: &str, sources_json: &str) -> PyResult<String> {
    use psefo::multi::{Verdict4, evaluate_multi_source};

    let texts_owned = texts_json.to_owned();
    let sources_owned = sources_json.to_owned();
    py.allow_threads(move || {
        let raw_sources: IndexMap<String, String> = read_json("sources", &sources_owned)?;
        let mut stores: IndexMap<String, MemoryTables> = IndexMap::with_capacity(raw_sources.len());
        for (src_name, tables_json) in raw_sources {
            stores.insert(src_name, parse_store(&tables_json, None)?);
        }
        if stores.is_empty() {
            return Err("at least one frozen source is required".into());
        }
        let texts: Texts = read_json("texts", &texts_owned)?;
        let first = stores.values().next().unwrap();
        let b = book::book(texts.into_iter().collect(), Some(first), false)?;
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
    })
    .map_err(py_err)
}

/// Parse and statically type-check `{"file": "text"}` without row data, returning structured E001-E501 diagnostics.
#[pyfunction]
fn diagnose_json(py: Python<'_>, texts_json: &str) -> PyResult<String> {
    let texts_owned = texts_json.to_owned();
    py.allow_threads(move || {
        let files: Texts = read_json("texts", &texts_owned)?;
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
    })
    .map_err(py_err)
}

/// Format `{"file": "text"}` into canonical Psefo/1 text `{"file": "formatted"}`.
#[pyfunction]
fn format_json(py: Python<'_>, texts_json: &str) -> PyResult<String> {
    let texts_owned = texts_json.to_owned();
    py.allow_threads(move || {
        let texts: Texts = read_json("texts", &texts_owned)?;
        let b = book::book(texts.into_iter().collect(), None, true)?;
        let mut out = Map::new();
        for ((f, _), p) in b.files.iter().zip(&b.read) {
            out.insert(f.clone(), Value::String(psefo::format(&p.document, &b.vocabulary, None)));
        }
        serde_json::to_string(&Value::Object(out)).map_err(|e| e.to_string())
    })
    .map_err(py_err)
}

/// Build the canonical `psefo/1` JSON AST tree from `{"file": "text"}`.
#[pyfunction]
#[pyo3(signature = (texts_json, published = false))]
fn tree_json(py: Python<'_>, texts_json: &str, published: bool) -> PyResult<String> {
    let texts_owned = texts_json.to_owned();
    py.allow_threads(move || {
        let texts: Texts = read_json("texts", &texts_owned)?;
        let b = book::book(texts.into_iter().collect(), None, true)?;
        let t = book::tree(&b)?;
        Ok::<String, String>(if published { book::published(t) } else { t }.to_string())
    })
    .map_err(py_err)
}

/// Level-3 causal recheck comparing archived `record` blocks against fresh row verdicts.
#[pyfunction]
#[pyo3(signature = (texts_json, tables_json, documents_json = None))]
fn recheck_json(py: Python<'_>, texts_json: &str, tables_json: &str, documents_json: Option<&str>) -> PyResult<String> {
    let texts_owned = texts_json.to_owned();
    let tables_owned = tables_json.to_owned();
    let docs_owned = documents_json.map(str::to_owned);
    py.allow_threads(move || {
        let store = parse_store(&tables_owned, docs_owned.as_deref())?;
        let texts: Texts = read_json("texts", &texts_owned)?;
        let b = book::book(texts.into_iter().collect(), Some(&store), false)?;
        let report = book::recheck(&b, &store)?;
        let clean = report.values().all(|r| {
            matches!(r.status, RecheckStatus::Same | RecheckStatus::Moved | RecheckStatus::Repaired | RecheckStatus::New)
        });
        serde_json::to_string(&json!({ "clean": clean, "recheck": report })).map_err(|e| e.to_string())
    })
    .map_err(py_err)
}

/// Structured edition-to-edition diff between two snapshots.
#[pyfunction]
#[pyo3(signature = (old_texts_json, old_tables_json, new_texts_json, new_tables_json, old_documents_json = None, new_documents_json = None))]
fn recheck_diff_json(
    py: Python<'_>,
    old_texts_json: &str,
    old_tables_json: Option<&str>,
    new_texts_json: &str,
    new_tables_json: &str,
    old_documents_json: Option<&str>,
    new_documents_json: Option<&str>,
) -> PyResult<String> {
    let old_texts_owned = old_texts_json.to_owned();
    let old_tables_owned = old_tables_json.map(str::to_owned);
    let new_texts_owned = new_texts_json.to_owned();
    let new_tables_owned = new_tables_json.to_owned();
    let old_docs_owned = old_documents_json.map(str::to_owned);
    let new_docs_owned = new_documents_json.map(str::to_owned);
    py.allow_threads(move || {
        let old_store = match old_tables_owned.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(t) => Some(parse_store(t, old_docs_owned.as_deref())?),
            None => None,
        };
        let new_store = parse_store(&new_tables_owned, new_docs_owned.as_deref())?;
        let old_texts: Texts = read_json("old_texts", &old_texts_owned)?;
        let new_texts: Texts = read_json("new_texts", &new_texts_owned)?;
        let old_book =
            book::book(old_texts.into_iter().collect(), old_store.as_ref().map(|s| s as &dyn Rows), old_store.is_none())?;
        let new_book = book::book(new_texts.into_iter().collect(), Some(&new_store), false)?;
        let report = book::recheck_diff(&old_book, old_store.as_ref().map(|s| s as &dyn Frozen), &new_book, &new_store)?;
        let clean = report.values().all(|r| {
            matches!(r.status, RecheckStatus::Same | RecheckStatus::Moved | RecheckStatus::Repaired | RecheckStatus::New)
        });
        serde_json::to_string(&json!({ "clean": clean, "recheck": report })).map_err(|e| e.to_string())
    })
    .map_err(py_err)
}

/// Evaluate every claim and seal canonical `record` blocks (with all 4 SHA-256 prints) into `.psefo` texts.
#[pyfunction]
#[pyo3(signature = (texts_json, tables_json, at, documents_json = None))]
fn seal_json(py: Python<'_>, texts_json: &str, tables_json: &str, at: &str, documents_json: Option<&str>) -> PyResult<String> {
    let texts_owned = texts_json.to_owned();
    let tables_owned = tables_json.to_owned();
    let at_owned = at.to_owned();
    let docs_owned = documents_json.map(str::to_owned);
    py.allow_threads(move || {
        let store = parse_store(&tables_owned, docs_owned.as_deref())?;
        let parsed_texts: Texts = read_json("texts", &texts_owned)?;
        let b = book::book(parsed_texts.clone().into_iter().collect(), Some(&store), false)?;
        let recorded = book::record(&b, &store, &at_owned)?;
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
    })
    .map_err(py_err)
}

/// Build canonical RFC 6962 `psefo-receipt/1` receipts (Ed25519 + optional hybrid PQC).
#[pyfunction]
#[pyo3(signature = (texts_json, tables_json, origin, timestamp, secret_key_hex = None, documents_json = None, pq_algorithm = None, pq_seed_hex = None))]
#[allow(clippy::too_many_arguments)]
fn build_receipts_json(
    py: Python<'_>,
    texts_json: &str,
    tables_json: &str,
    origin: &str,
    timestamp: &str,
    secret_key_hex: Option<&str>,
    documents_json: Option<&str>,
    pq_algorithm: Option<&str>,
    pq_seed_hex: Option<&str>,
) -> PyResult<String> {
    let texts_owned = texts_json.to_owned();
    let tables_owned = tables_json.to_owned();
    let origin_owned = origin.to_owned();
    let ts_owned = timestamp.to_owned();
    let sk_owned = secret_key_hex.map(str::to_owned);
    let docs_owned = documents_json.map(str::to_owned);
    let pq_algo_owned = pq_algorithm.map(str::to_owned);
    let pq_seed_owned = pq_seed_hex.map(str::to_owned);
    py.allow_threads(move || {
        let store = parse_store(&tables_owned, docs_owned.as_deref())?;
        let texts: Texts = read_json("texts", &texts_owned)?;
        let b = book::book(texts.into_iter().collect(), Some(&store), false)?;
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
                ts_owned.clone(),
                engine.clone(),
                written,
                cp,
                mp,
                dp,
            ));
        }
        let kp = match sk_owned.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(sk) => Some(signing::resolve_signing_keypair(sk, pq_algo_owned.as_deref(), pq_seed_owned.as_deref())?),
            None => None,
        };
        let signed = kp.is_some();
        let (checkpoint, receipts) = signing::build_receipts_with_keypair(ledger_entries, &origin_owned, &ts_owned, kp.as_ref())?;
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
    })
    .map_err(py_err)
}

/// Sign a canonical `psefo-receipt/1` receipt JSON with an Ed25519 key and optional hybrid PQC algorithm.
#[pyfunction]
#[pyo3(signature = (receipt_json, secret_key_hex, pq_algorithm = None, pq_seed_hex = None))]
fn sign_receipt_json(
    py: Python<'_>,
    receipt_json: &str,
    secret_key_hex: &str,
    pq_algorithm: Option<&str>,
    pq_seed_hex: Option<&str>,
) -> PyResult<String> {
    let raw = receipt_json.to_owned();
    let sk = secret_key_hex.to_owned();
    let pq_algo = pq_algorithm.map(str::to_owned);
    let pq_seed = pq_seed_hex.map(str::to_owned);
    py.allow_threads(move || {
        let receipt: ClaimReceipt = read_json("receipt", &raw)?;
        let kp = signing::resolve_signing_keypair(&sk, pq_algo.as_deref(), pq_seed.as_deref())?;
        let signed = signing::sign_receipt_with_keypair(receipt, &kp)?;
        serde_json::to_string(&signed).map_err(|e| e.to_string())
    })
    .map_err(py_err)
}

/// Export a `psefo-receipt/1` receipt as W3C PROV-DM (`prov-dm`), C2PA (`c2pa`), or Sigstore (`sigstore`).
#[pyfunction]
#[pyo3(signature = (receipt_json, format = "prov-dm", asset_sha256 = None))]
fn export_receipt_json(py: Python<'_>, receipt_json: &str, format: &str, asset_sha256: Option<&str>) -> PyResult<String> {
    let raw = receipt_json.to_owned();
    let fmt_owned = format.to_owned();
    let asset_owned = asset_sha256.map(str::to_owned);
    py.allow_threads(move || {
        let receipt: ClaimReceipt = read_json("receipt", &raw)?;
        let fmt = ExportFormat::parse(&fmt_owned)?;
        let out = ledger_export_receipt(&receipt, fmt, asset_owned.as_deref().map(str::trim).filter(|s| !s.is_empty()))?;
        serde_json::to_string(&out).map_err(|e| e.to_string())
    })
    .map_err(py_err)
}

/// Derive the lowercase-hex Ed25519 public key from a 32-byte hex secret key.
#[pyfunction]
fn derive_pubkey(secret_key_hex: &str) -> PyResult<String> {
    signing::derive_pubkey(secret_key_hex).map_err(py_err)
}

/// Offline verification of a `psefo-receipt/1` cryptographic claim receipt (RFC 6962 Merkle + Ed25519).
#[pyfunction]
#[pyo3(signature = (receipt_json, pinned_pubkey = None))]
fn verify_receipt_json(py: Python<'_>, receipt_json: &str, pinned_pubkey: Option<String>) -> PyResult<String> {
    let raw = receipt_json.to_owned();
    py.allow_threads(move || {
        let receipt: ClaimReceipt = read_json("receipt", &raw)?;
        let pin = pinned_pubkey.as_deref().map(str::trim).filter(|s| !s.is_empty());
        let report = signing::verify_receipt(&receipt, pin)?;
        serde_json::to_string(&report).map_err(|e| e.to_string())
    })
    .map_err(py_err)
}

/// Microsecond in-process RLVR reward oracle (`psefo::neural::reward::PsefoOracle`).
#[pyfunction]
#[pyo3(signature = (candidate_psefo, vocabulary_psefo, tables_json = None, expected = "true"))]
fn score_rlvr_json(
    py: Python<'_>,
    candidate_psefo: &str,
    vocabulary_psefo: &str,
    tables_json: Option<&str>,
    expected: &str,
) -> PyResult<String> {
    let cand = candidate_psefo.to_owned();
    let vocab = vocabulary_psefo.to_owned();
    let tbl = tables_json.map(str::to_owned);
    let exp = parse_expected_verdict(expected).map_err(py_err)?;
    py.allow_threads(move || {
        let data = match tbl {
            Some(ref raw) => Some(parse_frozen_data(raw)?),
            None => None,
        };
        let oracle = PsefoOracle;
        let breakdown = oracle.score(&cand, &vocab, data.as_ref(), exp);
        serde_json::to_string(&breakdown).map_err(|e| e.to_string())
    })
    .map_err(py_err)
}

/// Alignment-gated RLVR reward oracle preventing semantic reward hacking between prose and AST.
#[pyfunction]
#[pyo3(signature = (candidate_psefo, vocabulary_psefo, prose, tables_json = None, expected = "true"))]
fn score_rlvr_aligned_json(
    py: Python<'_>,
    candidate_psefo: &str,
    vocabulary_psefo: &str,
    prose: &str,
    tables_json: Option<&str>,
    expected: &str,
) -> PyResult<String> {
    let cand = candidate_psefo.to_owned();
    let vocab = vocabulary_psefo.to_owned();
    let sent = prose.to_owned();
    let tbl = tables_json.map(str::to_owned);
    let exp = parse_expected_verdict(expected).map_err(py_err)?;
    py.allow_threads(move || {
        let data = match tbl {
            Some(ref raw) => Some(parse_frozen_data(raw)?),
            None => None,
        };
        let checker = AlignmentChecker::structural();
        let breakdown = PsefoOracle.score_with_alignment(&cand, &vocab, data.as_ref(), exp, &sent, &checker);
        serde_json::to_string(&breakdown).map_err(|e| e.to_string())
    })
    .map_err(py_err)
}

/// Batch RLVR reward scoring with a single GIL release across all candidates (ideal for GRPO rollouts).
#[pyfunction]
#[pyo3(signature = (candidates, vocabulary_psefo, tables_json = None, expected = "true"))]
fn score_rlvr_batch_json(
    py: Python<'_>,
    candidates: Vec<String>,
    vocabulary_psefo: &str,
    tables_json: Option<&str>,
    expected: &str,
) -> PyResult<String> {
    let vocab = vocabulary_psefo.to_owned();
    let tbl = tables_json.map(str::to_owned);
    let exp = parse_expected_verdict(expected).map_err(py_err)?;
    py.allow_threads(move || {
        let data = match tbl {
            Some(ref raw) => Some(parse_frozen_data(raw)?),
            None => None,
        };
        let oracle = PsefoOracle;
        let results: Vec<_> = candidates.iter().map(|c| oracle.score(c, &vocab, data.as_ref(), exp)).collect();
        serde_json::to_string(&results).map_err(|e| e.to_string())
    })
    .map_err(py_err)
}

/// Layer 1: Multilingual quantitative claim-span detector (`psefo::neural::detector`).
#[pyfunction]
fn detect_claims_json(py: Python<'_>, prose: &str) -> PyResult<String> {
    let text = prose.to_owned();
    py.allow_threads(move || {
        let spans = ClaimDetector::baseline().detect(&text);
        serde_json::to_string(&spans).map_err(|e| e.to_string())
    })
    .map_err(py_err)
}

/// Layer 1: Audit prose coverage against optional known claim IDs.
#[pyfunction]
#[pyo3(signature = (prose, known_ids = None))]
fn audit_prose_json(py: Python<'_>, prose: &str, known_ids: Option<Vec<String>>) -> PyResult<String> {
    let text = prose.to_owned();
    py.allow_threads(move || {
        let known_set: Option<HashSet<String>> = known_ids.map(|v| v.into_iter().collect());
        let report = ClaimDetector::baseline().audit(&text, known_set.as_ref());
        serde_json::to_string(&report).map_err(|e| e.to_string())
    })
    .map_err(py_err)
}

/// Layer 3: Structural prose-to-claim semantic alignment checker (`psefo::neural::alignment`).
#[pyfunction]
fn check_alignment_json(py: Python<'_>, prose: &str, claim_psefo: &str, vocabulary_psefo: &str) -> PyResult<String> {
    let sentence = prose.to_owned();
    let claim_src = claim_psefo.to_owned();
    let vocab_src = vocabulary_psefo.to_owned();
    py.allow_threads(move || {
        let files = vec![("vocab.psefo".into(), vocab_src), ("claim.psefo".into(), claim_src.clone())];
        let b = book::book(files, None, true)?;
        let tree = book::tree(&b)?;
        let entry = tree
            .get("numbers")
            .and_then(Value::as_object)
            .and_then(|m| m.values().next())
            .ok_or_else(|| "no claim entry found in claim_psefo".to_owned())?;
        let report = AlignmentChecker::structural().check(&sentence, &claim_src, entry);
        serde_json::to_string(&report).map_err(|e| e.to_string())
    })
    .map_err(py_err)
}

/// Extract a `.psefo` code block from an LLM completion, or return trimmed text.
#[pyfunction]
fn extract_block(text: &str) -> String {
    extract_psefo_block(text)
}

/// Format an ISO date (`YYYY-MM-DD`) in a supported Psefo locale (`en`, `pt`, `es`, `fr`, `de`).
#[pyfunction]
fn format_day(day: &str, language: &str) -> PyResult<String> {
    psefo::day::print(day, language).map_err(py_err)
}

/// A day, a month or a year in full in a language: "November 18, 2026".
#[pyfunction]
fn day_in_full(date: &str, language: &str) -> PyResult<String> {
    psefo::day::long(date, language).map_err(py_err)
}

/// What a slot of a text prints, from the entry `tree` gives under `numbers`.
#[pyfunction]
fn print_slot(entry_json: &str, modifiers: &str, language: &str) -> PyResult<String> {
    psefo::slot::print_json(entry_json, modifiers, language).map_err(py_err)
}

/// Answer every `ask` from frozen tables: each answer with the claims that state it, proved.
#[pyfunction]
fn ask_json(py: Python<'_>, texts_json: &str, tables_json: &str) -> PyResult<String> {
    let texts_owned = texts_json.to_owned();
    let tables_owned = tables_json.to_owned();
    py.allow_threads(move || {
        let store = parse_store(&tables_owned, None)?;
        let texts: Texts = read_json("texts", &texts_owned)?;
        let b = book::book(texts.into_iter().collect(), Some(&store), false)?;
        serde_json::to_string(&book::ask(&b, &store)?).map_err(|e| e.to_string())
    })
    .map_err(py_err)
}

/// Read the rows of the tables of each psefo from frozen tables.
#[pyfunction]
fn read_tables_json(py: Python<'_>, texts_json: &str, tables_json: &str) -> PyResult<String> {
    let texts_owned = texts_json.to_owned();
    let tables_owned = tables_json.to_owned();
    py.allow_threads(move || {
        let store = parse_store(&tables_owned, None)?;
        let texts: Texts = read_json("texts", &texts_owned)?;
        let b = book::book(texts.into_iter().collect(), Some(&store), false)?;
        serde_json::to_string(&book::tables(&b, &store)?).map_err(|e| e.to_string())
    })
    .map_err(py_err)
}

/// Read the points of the figures of each psefo from frozen tables.
#[pyfunction]
fn read_figures_json(py: Python<'_>, texts_json: &str, tables_json: &str) -> PyResult<String> {
    let texts_owned = texts_json.to_owned();
    let tables_owned = tables_json.to_owned();
    py.allow_threads(move || {
        let store = parse_store(&tables_owned, None)?;
        let texts: Texts = read_json("texts", &texts_owned)?;
        let b = book::book(texts.into_iter().collect(), Some(&store), false)?;
        serde_json::to_string(&book::figures(&b, &store)?).map_err(|e| e.to_string())
    })
    .map_err(py_err)
}

/// Read the entity profiles of the dossiers of each psefo from frozen tables.
#[pyfunction]
fn read_dossiers_json(py: Python<'_>, texts_json: &str, tables_json: &str) -> PyResult<String> {
    let texts_owned = texts_json.to_owned();
    let tables_owned = tables_json.to_owned();
    py.allow_threads(move || {
        let store = parse_store(&tables_owned, None)?;
        let texts: Texts = read_json("texts", &texts_owned)?;
        let b = book::book(texts.into_iter().collect(), Some(&store), false)?;
        serde_json::to_string(&book::dossiers(&b, &store)?).map_err(|e| e.to_string())
    })
    .map_err(py_err)
}

/// Return the JSON dictionary of all stable diagnostic codes (`E001`–`E607`).
#[pyfunction]
fn codes_json() -> String {
    json!(psefo::codes::CODES.iter().copied().collect::<IndexMap<_, _>>()).to_string()
}

/// Return the normative Draft 2020-12 JSON Schema for the `psefo/1` AST.
#[pyfunction]
fn schema_json() -> &'static str {
    psefo::SCHEMA
}

/// Return the normative Draft 2020-12 JSON Schema for `psefo check --json` verdicts.
#[pyfunction]
fn check_schema_json() -> &'static str {
    psefo::CHECK_SCHEMA
}

#[pymodule]
fn _psefo(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    m.add_function(wrap_pyfunction!(check_json, m)?)?;
    m.add_function(wrap_pyfunction!(check_multi_source_json, m)?)?;
    m.add_function(wrap_pyfunction!(diagnose_json, m)?)?;
    m.add_function(wrap_pyfunction!(format_json, m)?)?;
    m.add_function(wrap_pyfunction!(tree_json, m)?)?;
    m.add_function(wrap_pyfunction!(ask_json, m)?)?;
    m.add_function(wrap_pyfunction!(read_tables_json, m)?)?;
    m.add_function(wrap_pyfunction!(read_figures_json, m)?)?;
    m.add_function(wrap_pyfunction!(read_dossiers_json, m)?)?;
    m.add_function(wrap_pyfunction!(recheck_json, m)?)?;
    m.add_function(wrap_pyfunction!(recheck_diff_json, m)?)?;
    m.add_function(wrap_pyfunction!(seal_json, m)?)?;
    m.add_function(wrap_pyfunction!(build_receipts_json, m)?)?;
    m.add_function(wrap_pyfunction!(sign_receipt_json, m)?)?;
    m.add_function(wrap_pyfunction!(export_receipt_json, m)?)?;
    m.add_function(wrap_pyfunction!(derive_pubkey, m)?)?;
    m.add_function(wrap_pyfunction!(verify_receipt_json, m)?)?;
    m.add_function(wrap_pyfunction!(score_rlvr_json, m)?)?;
    m.add_function(wrap_pyfunction!(score_rlvr_aligned_json, m)?)?;
    m.add_function(wrap_pyfunction!(score_rlvr_batch_json, m)?)?;
    m.add_function(wrap_pyfunction!(detect_claims_json, m)?)?;
    m.add_function(wrap_pyfunction!(audit_prose_json, m)?)?;
    m.add_function(wrap_pyfunction!(check_alignment_json, m)?)?;
    m.add_function(wrap_pyfunction!(extract_block, m)?)?;
    m.add_function(wrap_pyfunction!(format_day, m)?)?;
    m.add_function(wrap_pyfunction!(day_in_full, m)?)?;
    m.add_function(wrap_pyfunction!(print_slot, m)?)?;
    m.add_function(wrap_pyfunction!(codes_json, m)?)?;
    m.add_function(wrap_pyfunction!(schema_json, m)?)?;
    m.add_function(wrap_pyfunction!(check_schema_json, m)?)?;
    Ok(())
}
