//! Native Python (PyO3) bindings for Psefo (`psefo/1`), `psefo-neural`, and `psefo-ledger`.
//!
//! All heavy compilation, exact `BigUint`/`Rat` evaluation, interval propagation, Kleene K3 logic,
//! Level-3 causal recheck, RLVR scoring, and RFC 6962 + Ed25519 verification run natively in Rust
//! with the Python GIL released (`py.allow_threads`), returning canonical JSON strings decoded by
//! the ergonomic `psefo` Python wrapper.
use indexmap::{IndexMap, IndexSet};
use psefo::{
    Evaluator, Row, Rows, Verdict, Vocabulary,
    book::{self, Frozen},
    model::Names,
    parse_without_rows, prints,
    recheck::{RecheckStatus, Snapshot, compare},
    rules,
};
use psefo_ledger::{schema::ClaimReceipt, signing};
use psefo_neural::{
    alignment::AlignmentChecker,
    detector::ClaimDetector,
    reward::{FrozenData, PsefoOracle, extract_psefo_block},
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

struct MemoryTables(HashMap<String, (Vec<Row>, String)>);

impl Rows for MemoryTables {
    fn rows(&self, data: &str) -> &[Row] {
        self.0.get(data).map_or(&[], |(rows, _)| rows)
    }
}

impl Frozen for MemoryTables {
    fn sha(&self, data: &str) -> Option<String> {
        self.0.get(data).map(|(_, sha)| sha.clone())
    }
}

fn parse_tables(tables_json: &str) -> Result<MemoryTables, String> {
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
    Ok(MemoryTables(parsed))
}

fn parse_frozen_data(tables_json: &str) -> Result<FrozenData, String> {
    let mem = parse_tables(tables_json)?;
    let tables = mem.0.into_iter().map(|(k, (rows, _))| (k, rows)).collect();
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
fn check_json(py: Python<'_>, texts_json: &str, tables_json: &str) -> PyResult<String> {
    let texts_owned = texts_json.to_owned();
    let tables_owned = tables_json.to_owned();
    py.allow_threads(move || {
        let rows = parse_tables(&tables_owned)?;
        let texts: Texts = read_json("texts", &texts_owned)?;
        let b = book::book(texts.into_iter().collect(), Some(&rows), false)?;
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
fn recheck_json(py: Python<'_>, texts_json: &str, tables_json: &str) -> PyResult<String> {
    let texts_owned = texts_json.to_owned();
    let tables_owned = tables_json.to_owned();
    py.allow_threads(move || {
        let rows = parse_tables(&tables_owned)?;
        let texts: Texts = read_json("texts", &texts_owned)?;
        let b = book::book(texts.into_iter().collect(), Some(&rows), false)?;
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
        let clean = report.values().all(|r| {
            matches!(r.status, RecheckStatus::Same | RecheckStatus::Moved | RecheckStatus::Repaired | RecheckStatus::New)
        });
        serde_json::to_string(&json!({ "clean": clean, "recheck": report })).map_err(|e| e.to_string())
    })
    .map_err(py_err)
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

/// Microsecond in-process RLVR reward oracle (`psefo_neural::reward::PsefoOracle`).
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

/// Layer 1: Multilingual quantitative claim-span detector (`psefo_neural::detector`).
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

/// Layer 3: Structural prose-to-claim semantic alignment checker (`psefo_neural::alignment`).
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

/// Return the JSON dictionary of all 28 stable diagnostic codes (`E001`–`E501`).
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
    m.add_function(wrap_pyfunction!(diagnose_json, m)?)?;
    m.add_function(wrap_pyfunction!(format_json, m)?)?;
    m.add_function(wrap_pyfunction!(tree_json, m)?)?;
    m.add_function(wrap_pyfunction!(recheck_json, m)?)?;
    m.add_function(wrap_pyfunction!(verify_receipt_json, m)?)?;
    m.add_function(wrap_pyfunction!(score_rlvr_json, m)?)?;
    m.add_function(wrap_pyfunction!(score_rlvr_batch_json, m)?)?;
    m.add_function(wrap_pyfunction!(detect_claims_json, m)?)?;
    m.add_function(wrap_pyfunction!(audit_prose_json, m)?)?;
    m.add_function(wrap_pyfunction!(check_alignment_json, m)?)?;
    m.add_function(wrap_pyfunction!(extract_block, m)?)?;
    m.add_function(wrap_pyfunction!(format_day, m)?)?;
    m.add_function(wrap_pyfunction!(codes_json, m)?)?;
    m.add_function(wrap_pyfunction!(schema_json, m)?)?;
    m.add_function(wrap_pyfunction!(check_schema_json, m)?)?;
    Ok(())
}
