//! Layer 2 (Oracle): In-process deterministic RLVR reward oracle backed directly by the `psefo` crate.
//! Runs in microseconds on CPU with zero subprocess overhead.
use crate::neural::alignment::{AlignmentChecker, AlignmentReport};
use crate::{MemoryStore, Row, Rows, Verdict, book, format, prints};
use indexmap::IndexMap;
use serde::Serialize;
use serde_json::Value;
use std::{collections::HashMap, fs, path::Path};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RewardBreakdown {
    pub total: f64,
    pub parse_reward: f64,
    pub type_reward: f64,
    pub eval_reward: f64,
    pub canonical_bonus: f64,
    pub parsed: bool,
    pub typed: bool,
    pub canonical: bool,
    pub verdicts: IndexMap<String, Verdict>,
    pub diagnostics: Vec<String>,
}

/// Alignment-gated RLVR reward breakdown preventing semantic reward hacking between prose and AST.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AlignedRewardBreakdown {
    pub total: f64,
    pub reward_hacked: bool,
    pub base: RewardBreakdown,
    pub alignment: AlignmentReport,
}

/// Frozen dataset bundle with precomputed SHA-256 prints for in-process evaluation.
pub struct FrozenData {
    rows: MemoryStore,
    shas: HashMap<String, String>,
}
impl FrozenData {
    pub fn from_tables(tables: HashMap<String, Vec<Row>>) -> Self {
        let mut shas = HashMap::with_capacity(tables.len());
        for (name, rows) in &tables {
            let mut buf = String::new();
            for r in rows {
                if let Ok(line) = serde_json::to_string(r) {
                    buf.push_str(&line);
                    buf.push('\n');
                }
            }
            shas.insert(name.clone(), prints::sha256(buf.as_bytes()));
        }
        Self { rows: MemoryStore { tables, ..Default::default() }, shas }
    }

    pub fn from_dir(dir: &Path) -> Result<Self, String> {
        let mut tables = HashMap::new();
        let mut shas = HashMap::new();
        let entries = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(file) = path.file_name().and_then(|n| n.to_str()) else { continue };
            #[cfg(feature = "parquet")]
            if let Some(name) = file.strip_suffix(".parquet") {
                let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                shas.insert(name.to_owned(), prints::sha256(&bytes));
                tables.insert(name.to_owned(), crate::parquet::read_file(&path, None)?);
                continue;
            }
            let Some(name) = file.strip_suffix(".jsonl") else { continue };
            let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let text = std::str::from_utf8(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
            let mut rows = Vec::new();
            for (i, line) in text.lines().enumerate() {
                if line.trim().is_empty() {
                    continue;
                }
                let row: Row = serde_json::from_str(line).map_err(|e| format!("{}:{}: {e}", path.display(), i + 1))?;
                rows.push(row);
            }
            shas.insert(name.to_owned(), prints::sha256(&bytes));
            tables.insert(name.to_owned(), rows);
        }
        Ok(Self { rows: MemoryStore { tables, documents: crate::ledger::store::documents(dir)? }, shas })
    }
}
impl Rows for FrozenData {
    fn rows(&self, data: &str) -> &[Row] {
        self.rows.rows(data)
    }
    fn document(&self, id: &str) -> Option<&str> {
        self.rows.document(id)
    }
}
impl book::Frozen for FrozenData {
    fn sha(&self, data: &str) -> Option<String> {
        self.shas.get(data).cloned()
    }
}

/// Extract a `.psefo` code block from an LLM completion, or return trimmed text.
pub fn extract_psefo_block(text: &str) -> String {
    if let Some(start) = text.find("```") {
        let after_fence = &text[start + 3..];
        if let Some(nl) = after_fence.find('\n') {
            let body = &after_fence[nl + 1..];
            if let Some(end) = body.find("```") {
                return body[..end].trim().to_owned();
            }
        }
    }
    text.trim().to_owned()
}

fn is_syntax_error(err: &str) -> bool {
    let mut found_any = false;
    for (idx, _) in err.match_indices('E') {
        if let Some(code) = err.get(idx..idx + 4)
            && code[1..].bytes().all(|b| b.is_ascii_digit())
        {
            found_any = true;
            if matches!(code, "E001" | "E002" | "E003") {
                return true;
            }
        }
    }
    !found_any
}

/// Deterministic RLVR reward oracle evaluating `.psefo` candidates in-process.
#[derive(Default)]
pub struct PsefoOracle;

impl PsefoOracle {
    pub fn score(
        &self,
        candidate_psefo: &str,
        vocabulary_psefo: &str,
        data: Option<&FrozenData>,
        expected: Verdict,
    ) -> RewardBreakdown {
        let candidate = format!("{}\n", candidate_psefo.trim());
        let files = vec![("vocab.psefo".into(), vocabulary_psefo.to_owned()), ("candidate.psefo".into(), candidate.clone())];
        let rows_ref = data.map(|d| d as &dyn Rows);

        // Step 1: Parse + static type checking
        let parsed_book = match book::book(files.clone(), rows_ref, data.is_none()) {
            Ok(b) => b,
            Err(err) => {
                if is_syntax_error(&err) {
                    return RewardBreakdown {
                        total: 0.0,
                        parse_reward: 0.0,
                        type_reward: 0.0,
                        eval_reward: 0.0,
                        canonical_bonus: 0.0,
                        parsed: false,
                        typed: false,
                        canonical: false,
                        verdicts: IndexMap::new(),
                        diagnostics: vec![err],
                    };
                }
                return RewardBreakdown {
                    total: 0.20,
                    parse_reward: 0.20,
                    type_reward: 0.0,
                    eval_reward: 0.0,
                    canonical_bonus: 0.0,
                    parsed: true,
                    typed: false,
                    canonical: false,
                    verdicts: IndexMap::new(),
                    diagnostics: vec![err],
                };
            }
        };

        let parse_reward = 0.20;

        // Step 1b: Static semantic/type checking (E101-E401) before evaluation
        let mut type_diags = Vec::new();
        for prob in crate::rules::check_document(&parsed_book.read[1].document, &parsed_book.vocabulary) {
            type_diags.push(format!("{} (line {}): {}", prob.code, prob.line, prob.message));
        }
        if !type_diags.is_empty() {
            return RewardBreakdown {
                total: parse_reward,
                parse_reward,
                type_reward: 0.0,
                eval_reward: 0.0,
                canonical_bonus: 0.0,
                parsed: true,
                typed: false,
                canonical: false,
                verdicts: IndexMap::new(),
                diagnostics: type_diags,
            };
        }

        let type_reward = 0.30;

        // Step 2: Canonical formatting check
        let canonical_text = format(&parsed_book.read[1].document, &parsed_book.vocabulary, rows_ref);
        let canonical = canonical_text == candidate;
        let canonical_bonus = if canonical { 0.10 } else { 0.0 };

        // Step 3: Evaluate against frozen data if supplied
        let Some(frozen) = data else {
            let total = round4(parse_reward + type_reward + canonical_bonus);
            return RewardBreakdown {
                total,
                parse_reward,
                type_reward,
                eval_reward: 0.0,
                canonical_bonus,
                parsed: true,
                typed: true,
                canonical,
                verdicts: IndexMap::new(),
                diagnostics: vec![],
            };
        };

        let (answers, warnings) = match book::checked(&parsed_book, frozen) {
            Ok(res) => res,
            Err(err) => {
                return RewardBreakdown {
                    total: round4(parse_reward + type_reward - 0.20),
                    parse_reward,
                    type_reward,
                    eval_reward: -0.20,
                    canonical_bonus: 0.0,
                    parsed: true,
                    typed: true,
                    canonical,
                    verdicts: IndexMap::new(),
                    diagnostics: vec![err],
                };
            }
        };

        let mut verdicts = IndexMap::new();
        // a true claim does not pay for a conclusion drawn from what does not hold
        let mut has_unproven_or_refused = warnings.iter().any(|w| w.kind == "premise");
        let mut all_expected = !answers.is_empty() && !has_unproven_or_refused;
        let mut diagnostics: Vec<String> = warnings.into_iter().map(|w| w.text).collect();

        for (cid, eval) in &answers {
            verdicts.insert(cid.clone(), eval.verdict);
            if eval.verdict == Verdict::Unproven || eval.result == "refused" {
                has_unproven_or_refused = true;
            }
            if eval.verdict != expected {
                all_expected = false;
                let mut parts = vec![eval.result.clone()];
                parts.extend(eval.reasons.iter().cloned());
                parts.extend(eval.evidence.iter().cloned());
                diagnostics.push(format!("{cid}: {:?} ({})", eval.verdict, parts.join("; ")));
            }
        }

        let eval_reward = if answers.is_empty() {
            diagnostics.push("no claim blocks found in candidate".into());
            -0.20
        } else if all_expected {
            0.50
        } else if has_unproven_or_refused {
            -0.20
        } else {
            0.0
        };

        RewardBreakdown {
            total: round4(parse_reward + type_reward + eval_reward + canonical_bonus),
            parse_reward,
            type_reward,
            eval_reward,
            canonical_bonus,
            parsed: true,
            typed: true,
            canonical,
            verdicts,
            diagnostics,
        }
    }

    /// Score an RLVR candidate together with Layer 3 semantic alignment against target prose,
    /// suppressing positive evaluation rewards when prose and AST polarity/content disagree.
    pub fn score_with_alignment(
        &self,
        candidate_psefo: &str,
        vocabulary_psefo: &str,
        data: Option<&FrozenData>,
        expected: Verdict,
        sentence: &str,
        checker: &AlignmentChecker,
    ) -> AlignedRewardBreakdown {
        let base = self.score(candidate_psefo, vocabulary_psefo, data, expected);
        let entry_tree = self
            .tree(vec![
                ("vocab.psefo".into(), vocabulary_psefo.to_owned()),
                ("candidate.psefo".into(), candidate_psefo.to_owned()),
            ])
            .ok()
            .and_then(|t| t["numbers"].as_object().and_then(|m| m.values().next().cloned()))
            .unwrap_or_else(|| serde_json::json!({}));

        let alignment = checker.check(sentence, candidate_psefo, &entry_tree);
        let reward_hacked = base.typed && !alignment.aligned;
        let total = if reward_hacked {
            round4((base.parse_reward + base.type_reward - 0.30).max(0.0))
        } else if base.eval_reward > 0.0 {
            round4(base.total * alignment.score)
        } else {
            base.total
        };
        AlignedRewardBreakdown { total, reward_hacked, base, alignment }
    }

    /// Vectorized GRPO/RLVR reward evaluation over a batch of raw model completions.
    pub fn score_batch(
        &self,
        completions: &[String],
        vocabulary_psefo: &str,
        data: Option<&FrozenData>,
        expected: Verdict,
    ) -> Vec<f64> {
        completions.iter().map(|c| self.score(&extract_psefo_block(c), vocabulary_psefo, data, expected).total).collect()
    }

    /// Format a valid candidate cleanly in-process.
    pub fn format_candidate(
        &self,
        candidate_psefo: &str,
        vocabulary_psefo: &str,
        data: Option<&FrozenData>,
    ) -> Result<String, String> {
        let files = vec![
            ("vocab.psefo".into(), vocabulary_psefo.to_owned()),
            ("candidate.psefo".into(), format!("{}\n", candidate_psefo.trim())),
        ];
        let rows_ref = data.map(|d| d as &dyn Rows);
        let parsed = book::book(files, rows_ref, data.is_none())?;
        Ok(format(&parsed.read[1].document, &parsed.vocabulary, rows_ref).trim_end().to_owned())
    }

    /// Parse vocabulary + candidate into the canonical `psefo/1` JSON tree.
    pub fn tree(&self, files: Vec<(String, String)>) -> Result<Value, String> {
        let parsed = book::book(files, None, true)?;
        book::tree(&parsed)
    }
}

fn round4(x: f64) -> f64 {
    (x * 10_000.0).round() / 10_000.0
}
