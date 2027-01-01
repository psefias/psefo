//! Layer 1: Claim detector scanning prose for sentences requiring a formal `.psefo` claim.
//! Combines a deterministic multilingual structural baseline (en, pt, es, fr, de) with a
//! trainable pure-Rust neural classifier (`nn::BinaryMlp`).
use crate::neural::nn::{BinaryMlp, TrainConfig, TrainMetrics, featurize_text};
use serde::Serialize;
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ClaimSpan {
    pub sentence: String,
    pub start: usize,
    pub end: usize,
    pub categories: Vec<String>,
    pub confidence: f64,
    pub linked_ids: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CoverageAudit {
    pub total_sentences: usize,
    pub checkable_sentences: usize,
    pub covered_sentences: usize,
    pub coverage_ratio: f64,
    pub uncovered: Vec<ClaimSpan>,
}

const SUPERLATIVES: &[&str] = &[
    "highest",
    "lowest",
    "largest",
    "smallest",
    "first",
    "second",
    "third",
    "top",
    "most",
    "least",
    "maior",
    "menor",
    "maiores",
    "menores",
    "primeiro",
    "primeira",
    "segundo",
    "segunda",
    "terceiro",
    "terceira",
    "lidera",
    "líder",
    "pico",
    "piso",
    "höchst",
    "niedrigst",
];
const COMPARISONS: &[&str] = &[
    "more than",
    "fewer than",
    "less than",
    "higher than",
    "lower than",
    "twice",
    "double",
    "half",
    "exceeds",
    "mais que",
    "mais de",
    "menos que",
    "menos de",
    "maior que",
    "menor que",
    "dobro",
    "metade",
    "vezes",
    "más que",
    "plus de",
    "moins de",
    "mehr als",
    "weniger als",
];
const TRENDS: &[&str] = &[
    "rose",
    "fell",
    "grew",
    "dropped",
    "declined",
    "increased",
    "decreased",
    "doubled",
    "halved",
    "cresceu",
    "caiu",
    "subiu",
    "recuou",
    "aumentou",
    "diminuiu",
    "dobrou",
    "reduziu",
    "creció",
    "cayó",
    "augmenté",
    "diminué",
];
const QUANTIFIERS: &[&str] = &[
    "all ",
    "every ",
    "none of",
    "only ",
    "majority",
    "most of",
    "todos os",
    "todas as",
    "nenhum",
    "nenhuma",
    "apenas ",
    "somente ",
    "maioria",
    "mais da metade",
];

/// Split Markdown/prose into sentences while masking headings and fenced code blocks.
pub fn split_sentences(text: &str) -> Vec<(String, usize, usize)> {
    let mut masked = String::with_capacity(text.len());
    let mut in_fence = false;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            masked.extend(std::iter::repeat_n(' ', line.len()));
        } else if in_fence || trimmed.starts_with('#') {
            masked.extend(std::iter::repeat_n(' ', line.len()));
        } else {
            masked.push_str(line);
        }
    }

    let mut out = Vec::new();
    let mut start = 0usize;
    let bytes = masked.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let is_para = bytes[i] == b'\n' && i + 1 < bytes.len() && bytes[i + 1] == b'\n';
        let is_end = matches!(bytes[i], b'.' | b'!' | b'?')
            && (i + 1 == bytes.len() || bytes[i + 1].is_ascii_whitespace())
            && !is_decimal_dot(bytes, i);
        if is_end || is_para {
            let end = if is_end { i + 1 } else { i };
            push_trimmed(&masked, start, end, &mut out);
            start = end;
        }
        i += 1;
    }
    if start < bytes.len() {
        push_trimmed(&masked, start, bytes.len(), &mut out);
    }
    out
}

fn is_decimal_dot(bytes: &[u8], i: usize) -> bool {
    bytes[i] == b'.' && i > 0 && i + 1 < bytes.len() && bytes[i - 1].is_ascii_digit() && bytes[i + 1].is_ascii_digit()
}

fn push_trimmed(src: &str, start: usize, end: usize, out: &mut Vec<(String, usize, usize)>) {
    let slice = &src[start..end];
    let trimmed = slice.trim();
    if trimmed.is_empty() {
        return;
    }
    let offset = slice.find(trimmed).unwrap_or(0);
    let abs_start = start + offset;
    out.push((trimmed.to_owned(), abs_start, abs_start + trimmed.len()));
}

fn is_valid_slot_body(inner: &str) -> bool {
    let trimmed = inner.trim();
    if trimmed.is_empty() {
        return false;
    }
    let body = trimmed.strip_prefix('=').unwrap_or(trimmed).trim();
    !body.is_empty() && body.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-' | ',' | ' '))
}

/// Extract `{id}`, `{id in_full}`, `{=id1 id2}`, `{{id}}`, or `{{=id1, id2}}` claim markers from a sentence.
pub fn extract_linked_ids(sentence: &str) -> Vec<String> {
    let mut ids = Vec::new();
    let bytes = sentence.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{' {
            let double = i + 1 < bytes.len() && bytes[i + 1] == b'{';
            let open_len = if double { 2 } else { 1 };
            let close = if double { "}}" } else { "}" };
            if let Some(rel) = sentence[i + open_len..].find(close) {
                let inner = &sentence[i + open_len..i + open_len + rel];
                if let Some((id, _)) = crate::bound::bound(inner) {
                    ids.push(id.to_owned());
                    i += open_len + rel + close.len();
                    continue;
                }
                if is_valid_slot_body(inner) {
                    let body = inner.trim().trim_start_matches('=');
                    // `{id in_full}` writes the day of one statement in full
                    let body = body.strip_suffix(" in_full").unwrap_or(body);
                    for part in body.split(|c: char| c == ',' || c.is_whitespace()) {
                        let cid = part.trim();
                        if !cid.is_empty() {
                            ids.push(cid.to_owned());
                        }
                    }
                    i += open_len + rel + close.len();
                    continue;
                }
            }
        }
        i += 1;
    }
    ids
}

fn strip_markers(sentence: &str) -> String {
    let mut out = String::with_capacity(sentence.len());
    let bytes = sentence.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{' {
            let double = i + 1 < bytes.len() && bytes[i + 1] == b'{';
            let open_len = if double { 2 } else { 1 };
            let close = if double { "}}" } else { "}" };
            if let Some(rel) = sentence[i + open_len..].find(close) {
                let inner = &sentence[i + open_len..i + open_len + rel];
                // words bound to a claim are words of the sentence
                if let Some((_, words)) = crate::bound::bound(inner) {
                    out.push_str(words);
                    i += open_len + rel + close.len();
                    continue;
                }
                if is_valid_slot_body(inner) {
                    i += open_len + rel + close.len();
                    continue;
                }
            }
        }
        let ch = sentence[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn has_iso_date(s: &str) -> bool {
    let b = s.as_bytes();
    for i in 0..b.len().saturating_sub(9) {
        if b[i..i + 4].iter().all(u8::is_ascii_digit)
            && b[i + 4] == b'-'
            && b[i + 5..i + 7].iter().all(u8::is_ascii_digit)
            && b[i + 7] == b'-'
            && b[i + 8..i + 10].iter().all(u8::is_ascii_digit)
        {
            return true;
        }
    }
    false
}

fn has_ordinal(lower: &str) -> bool {
    lower.split_whitespace().any(|w| {
        let w = w.trim_matches(|c: char| !c.is_alphanumeric());
        (w.ends_with("st") || w.ends_with("nd") || w.ends_with("rd") || w.ends_with("th"))
            && w.len() >= 3
            && w[..w.len() - 2].bytes().all(|b| b.is_ascii_digit())
    })
}

fn structural_categories(bare: &str) -> Vec<String> {
    let lower = bare.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let mut cats = Vec::new();
    if bare.contains('%') || lower.contains("percent") || lower.contains("por cento") || lower.contains("pour cent") {
        cats.push("percentage".into());
    }
    if bare.bytes().any(|b| b.is_ascii_digit()) {
        cats.push("number".into());
    }
    if has_ordinal(&lower) || words.iter().any(|w| SUPERLATIVES.contains(w)) {
        cats.push("superlative_or_rank".into());
    }
    if COMPARISONS.iter().any(|p| lower.contains(p)) {
        cats.push("comparison".into());
    }
    if words.iter().any(|w| TRENDS.contains(w)) {
        cats.push("trend".into());
    }
    if has_iso_date(bare) {
        cats.push("date".into());
    }
    if QUANTIFIERS.iter().any(|p| lower.contains(p)) {
        cats.push("quantifier".into());
    }
    if crate::strong::speech(bare) {
        cats.push("speech".into());
    }
    let plain = crate::strong::words(bare);
    if crate::day::LANGUAGES.iter().any(|l| crate::strong::concludes(&plain, l)) {
        cats.push("conclusion".into());
    }
    cats
}

/// Layer 1 detector: structural baseline or pure-Rust neural classifier (`BinaryMlp`).
#[derive(Default)]
pub struct ClaimDetector {
    pub model: Option<BinaryMlp>,
    pub threshold: f64,
}

impl ClaimDetector {
    pub fn baseline() -> Self {
        Self { model: None, threshold: 0.5 }
    }

    pub fn with_model(model: BinaryMlp, threshold: f64) -> Self {
        Self { model: Some(model), threshold }
    }

    /// Train a pure-Rust neural claim detector from `(sentence, is_claim)` pairs.
    pub fn train(examples: &[(String, bool)], cfg: &TrainConfig) -> (Self, TrainMetrics) {
        let feats: Vec<_> = examples.iter().map(|(s, y)| (featurize_text(s, cfg.buckets), *y)).collect();
        let (model, metrics) = BinaryMlp::train(&feats, cfg);
        (Self::with_model(model, 0.5), metrics)
    }

    pub fn detect(&self, prose: &str) -> Vec<ClaimSpan> {
        let mut found = Vec::new();
        for (sentence, start, end) in split_sentences(prose) {
            let bare = strip_markers(&sentence);
            let bare_trimmed = bare.trim();
            if bare_trimmed.is_empty() {
                continue;
            }
            let mut cats = structural_categories(bare_trimmed);
            if crate::bound::any(&sentence) {
                cats.push("bound_words".into());
            }
            let (keep, conf) = if let Some(model) = &self.model {
                let p = model.predict_text(bare_trimmed);
                (p >= self.threshold, (p * 10_000.0).round() / 10_000.0)
            } else {
                let c = (0.55 + 0.15 * cats.len() as f64).min(0.99);
                (!cats.is_empty(), (c * 1000.0).round() / 1000.0)
            };
            if keep {
                let categories = if cats.is_empty() { vec!["neural".into()] } else { cats };
                found.push(ClaimSpan {
                    linked_ids: extract_linked_ids(&sentence),
                    sentence,
                    start,
                    end,
                    categories,
                    confidence: conf,
                });
            }
        }
        found
    }

    pub fn audit(&self, prose: &str, known_ids: Option<&HashSet<String>>) -> CoverageAudit {
        let total_sentences = split_sentences(prose).len();
        let flagged = self.detect(prose);
        let mut covered = 0usize;
        let mut uncovered = Vec::new();
        for span in flagged {
            let has_link =
                !span.linked_ids.is_empty() && known_ids.is_none_or(|known| span.linked_ids.iter().any(|id| known.contains(id)));
            if has_link {
                covered += 1;
            } else {
                uncovered.push(span);
            }
        }
        let checkable_sentences = covered + uncovered.len();
        let coverage_ratio = if checkable_sentences == 0 {
            1.0
        } else {
            (covered as f64 / checkable_sentences as f64 * 10_000.0).round() / 10_000.0
        };
        CoverageAudit { total_sentences, checkable_sentences, covered_sentences: covered, coverage_ratio, uncovered }
    }
}
