//! Reproducible Precision / Recall / F1 empirical evaluation harness for Layer 1 (detection)
//! and Layer 3 (semantic alignment & anti-reward-hacking) over Psefo books and curated cross-domain suites.
use crate::neural::{
    alignment::{AlignmentChecker, AlignmentReport},
    dataset::export_corpus,
    detector::ClaimDetector,
    nn::TrainConfig,
};
use serde::Serialize;
use serde_json::{Value, json};
use std::{fs, path::PathBuf, time::Instant};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ClassificationMetrics {
    pub total: usize,
    pub tp: usize,
    pub fp: usize,
    pub tn: usize,
    pub fn_: usize,
    pub precision: f64,
    pub recall: f64,
    pub f1: f64,
    pub accuracy: f64,
}

pub fn compute_metrics(pairs: &[(bool, bool)]) -> ClassificationMetrics {
    let (mut tp, mut fp, mut tn, mut fn_) = (0usize, 0usize, 0usize, 0usize);
    for &(gold, pred) in pairs {
        match (gold, pred) {
            (true, true) => tp += 1,
            (false, true) => fp += 1,
            (false, false) => tn += 1,
            (true, false) => fn_ += 1,
        }
    }
    let total = pairs.len();
    let precision = if tp + fp == 0 { 0.0 } else { round4(tp as f64 / (tp + fp) as f64) };
    let recall = if tp + fn_ == 0 { 0.0 } else { round4(tp as f64 / (tp + fn_) as f64) };
    let f1 = if precision + recall == 0.0 { 0.0 } else { round4(2.0 * precision * recall / (precision + recall)) };
    let accuracy = if total == 0 { 0.0 } else { round4((tp + tn) as f64 / total as f64) };
    ClassificationMetrics { total, tp, fp, tn, fn_, precision, recall, f1, accuracy }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BenchmarkSuiteReport {
    pub corpus_books_passed: usize,
    pub corpus_claims: usize,
    pub corpus_alignment_pairs: usize,
    pub corpus_detection_samples: usize,
    pub layer1_baseline: Option<ClassificationMetrics>,
    pub layer1_neural: Option<ClassificationMetrics>,
    pub layer3_structural: Option<ClassificationMetrics>,
    pub layer3_neural: Option<ClassificationMetrics>,
    pub layer3_hybrid: Option<ClassificationMetrics>,
    pub curated_cross_domain_l1_baseline: ClassificationMetrics,
    pub curated_cross_domain_l3_structural: ClassificationMetrics,
    pub curated_l3_avg_us: f64,
}

struct CuratedAlignCase {
    sentence: &'static str,
    claim: &'static str,
    gold_aligned: bool,
}

fn curated_l1_cases() -> Vec<(&'static str, bool)> {
    vec![
        // Multilingual + TabFact/FEVEROUS-style quantitative/checkable claims -> true
        ("Beta ranked 1st highest among 4 cities with 62.0% turnout.", true),
        ("Revenue rose by 14.5% between 2023 and 2024 across all 12 districts.", true),
        ("More than 70% of respondents chose option A in the 2025 poll.", true),
        ("O município de Campinas registrou o maior PIB per capita do grupo, 41.2% acima da mediana.", true),
        ("Nenhum dos cinco estados superou o limite de 60% estabelecido pela lei.", true),
        ("En 2024, la participación cayó 3.8 puntos porcentuales respecto a 2020.", true),
        ("Das Bundesland verzeichnete 2025 einen höheren Anteil als der Durchschnitt.", true),
        ("Alpha exceeded Gamma by twice the baseline margin in Q4.", true),
        ("Only three municipalities remained below 12.0% after the revision.", true),
        ("Le taux de réussite a augmenté de plus de 5% en 2026.", true),
        // Narrative / qualitative / non-checkable prose -> false
        ("The committee adjourned until next Tuesday after procedural remarks.", false),
        ("Authors should document assumptions clearly in the appendix.", false),
        ("A cerimônia aconteceu no plenário principal durante a manhã.", false),
        ("Readers can inspect the source files in the repository documentation.", false),
        ("Methodology notes explain how municipal identifiers were normalized.", false),
        ("El informe incluye mapas ilustrativos de cada región.", false),
        ("Die Diskussion konzentrierte sich auf langfristige Planung.", false),
        ("Cette section présente le contexte historique du programme.", false),
        ("Formatting follows standard editorial conventions without commentary.", false),
        ("Data snapshots were archived alongside cryptographic checksums.", false),
    ]
}

fn curated_l3_cases() -> Vec<CuratedAlignCase> {
    let base_rank = "claim r1\n  \"Beta\" is 1st highest\n  of 4 cities\n  by reading\n  without_ties\n";
    let base_mv = "claim m1\n  rate\n  rise\n  is 12.5\n  from year 2024\n  to year 2025\n";
    let base_cmp = "claim c1\n  score of \"Alfa\" in cities\n  is higher_than\n  score of \"Beta\" in cities\n";
    let base_none = "claim n1\n  none cities where score > 100\n";
    let base_val = "claim v1\n  score of \"Gamma\" in cities\n  is 42.5%\n";
    vec![
        // Positive aligned cases across EN / PT / ES / DE
        CuratedAlignCase {
            sentence: "Beta is the highest ranked among 4 cities without ties.",
            claim: base_rank,
            gold_aligned: true,
        },
        CuratedAlignCase { sentence: "Rate rose by 12.5 points between 2024 and 2025.", claim: base_mv, gold_aligned: true },
        CuratedAlignCase { sentence: "A taxa subiu 12.5 pontos de 2024 para 2025.", claim: base_mv, gold_aligned: true },
        CuratedAlignCase { sentence: "Alfa is higher than Beta in cities.", claim: base_cmp, gold_aligned: true },
        CuratedAlignCase { sentence: "No cities have score above 100.", claim: base_none, gold_aligned: true },
        CuratedAlignCase { sentence: "Gamma reached 42.5% in cities.", claim: base_val, gold_aligned: true },
        // Adversarial semantic-drift / reward-hacking negatives
        CuratedAlignCase { sentence: "Beta is the lowest ranked among 4 cities.", claim: base_rank, gold_aligned: false },
        CuratedAlignCase { sentence: "Alfa is the highest ranked among 4 cities.", claim: base_rank, gold_aligned: false },
        CuratedAlignCase { sentence: "Rate fell by 12.5 points between 2024 and 2025.", claim: base_mv, gold_aligned: false },
        CuratedAlignCase { sentence: "A taxa caiu 12.5 pontos de 2024 para 2025.", claim: base_mv, gold_aligned: false },
        CuratedAlignCase { sentence: "Rate did not rise by 12.5 points.", claim: base_mv, gold_aligned: false },
        CuratedAlignCase { sentence: "Alfa is lower than Beta in cities.", claim: base_cmp, gold_aligned: false },
        CuratedAlignCase { sentence: "Every city has score above 100.", claim: base_none, gold_aligned: false },
        CuratedAlignCase { sentence: "Gamma reached 48.0% in cities.", claim: base_val, gold_aligned: false },
    ]
}

fn minimal_entry_for_claim(claim_psefo: &str) -> Value {
    if claim_psefo.contains("rise") {
        json!({ "value": 12.5, "claim": { "op": "movement", "direction": "rise" } })
    } else if claim_psefo.contains("fall") {
        json!({ "value": 12.5, "claim": { "op": "movement", "direction": "fall" } })
    } else if claim_psefo.contains("higher_than") {
        json!({ "claim": { "op": "compare", "is": "greater" } })
    } else if claim_psefo.contains("lower_than") {
        json!({ "claim": { "op": "compare", "is": "less" } })
    } else if claim_psefo.contains("none ") {
        json!({ "claim": { "op": "none" } })
    } else if claim_psefo.contains("42.5%") {
        json!({ "value": 42.5, "claim": { "op": "value" } })
    } else {
        json!({ "claim": { "op": "rank" } })
    }
}

/// Evaluate Layer 1 and Layer 3 with deterministic 80/20 held-out splits on Psefo book corpora
/// plus the built-in curated multilingual + TabFact/FEVEROUS-style evaluation suite.
pub fn evaluate_corpus(book_dirs: &[PathBuf]) -> Result<BenchmarkSuiteReport, String> {
    // 1. Curated cross-domain evaluation
    let l1_det = ClaimDetector::baseline();
    let curated_l1_pairs: Vec<(bool, bool)> =
        curated_l1_cases().into_iter().map(|(s, gold)| (gold, !l1_det.detect(s).is_empty())).collect();
    let curated_cross_domain_l1_baseline = compute_metrics(&curated_l1_pairs);

    let l3_struct = AlignmentChecker::structural();
    let l3_cases = curated_l3_cases();
    let t0 = Instant::now();
    let curated_l3_pairs: Vec<(bool, bool)> = l3_cases
        .iter()
        .map(|c| {
            let entry = minimal_entry_for_claim(c.claim);
            let rep: AlignmentReport = l3_struct.check(c.sentence, c.claim, &entry);
            (c.gold_aligned, rep.aligned)
        })
        .collect();
    let curated_l3_avg_us = round4(t0.elapsed().as_secs_f64() * 1e6 / l3_cases.len().max(1) as f64);
    let curated_cross_domain_l3_structural = compute_metrics(&curated_l3_pairs);

    // 2. Corpus export + deterministic 80/20 held-out train/test splits if books are provided
    if book_dirs.is_empty() {
        return Ok(BenchmarkSuiteReport {
            corpus_books_passed: 0,
            corpus_claims: 0,
            corpus_alignment_pairs: 0,
            corpus_detection_samples: 0,
            layer1_baseline: None,
            layer1_neural: None,
            layer3_structural: None,
            layer3_neural: None,
            layer3_hybrid: None,
            curated_cross_domain_l1_baseline,
            curated_cross_domain_l3_structural,
            curated_l3_avg_us,
        });
    }

    let tmp = std::env::temp_dir().join(format!("psefo-neural-eval-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let stats = export_corpus(book_dirs, &tmp)?;

    let (mut layer1_baseline, mut layer1_neural) = (None, None);
    let (mut layer3_structural, mut layer3_neural, mut layer3_hybrid) = (None, None, None);

    // Detection 80/20 split (deterministic modulo 5)
    let det_raw = fs::read_to_string(tmp.join("detection.jsonl")).unwrap_or_default();
    let det_rows: Vec<(String, bool)> = det_raw
        .lines()
        .filter(|l| !l.trim().is_empty())
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter_map(|v| Some((v["text"].as_str()?.to_owned(), v["label"].as_i64()? == 1)))
        .collect();
    if det_rows.len() >= 10 {
        let mut train = Vec::new();
        let mut test = Vec::new();
        for (i, item) in det_rows.iter().enumerate() {
            if i.is_multiple_of(5) {
                test.push(item.clone());
            } else {
                train.push(item.clone());
            }
        }
        let base_preds: Vec<(bool, bool)> = test.iter().map(|(s, y)| (*y, !l1_det.detect(s).is_empty())).collect();
        layer1_baseline = Some(compute_metrics(&base_preds));

        let cfg = TrainConfig { buckets: 512, hidden_dim: 24, epochs: 25, lr: 0.03, ..Default::default() };
        let (mlp_det, _) = ClaimDetector::train(&train, &cfg);
        let neural_preds: Vec<(bool, bool)> = test
            .iter()
            .map(|(s, y)| (*y, mlp_det.model.as_ref().is_some_and(|m| m.predict_text(s) >= mlp_det.threshold)))
            .collect();
        layer1_neural = Some(compute_metrics(&neural_preds));
    }

    // Alignment 80/20 split grouped by claim index so positive + its hard negatives stay in the same fold (no leakage)
    let align_raw = fs::read_to_string(tmp.join("alignment.jsonl")).unwrap_or_default();
    let mut align_groups: Vec<(String, String, bool, String)> = Vec::new();
    for line in align_raw.lines().filter(|l| !l.trim().is_empty()) {
        if let Ok(v) = serde_json::from_str::<Value>(line)
            && let (Some(s), Some(c), Some(y)) = (v["sentence"].as_str(), v["claim_psefo"].as_str(), v["label"].as_i64())
        {
            align_groups.push((s.to_owned(), c.to_owned(), y == 1, format!("{} {}", v["book"], v["claim_id"])));
        }
    }
    if align_groups.len() >= 10 {
        // Assign fold by claim: its sentences in all languages and their negatives stay together.
        let mut train = Vec::new();
        let mut test = Vec::new();
        let mut grp_idx = 0usize;
        let mut last = None;
        for (s, c, y, of) in &align_groups {
            if last.replace(of) != Some(of) {
                grp_idx += 1;
            }
            if grp_idx.is_multiple_of(5) {
                test.push((s.clone(), c.clone(), *y));
            } else {
                train.push((s.clone(), c.clone(), *y));
            }
        }
        if !test.is_empty() && !train.is_empty() {
            let cfg = TrainConfig { buckets: 512, hidden_dim: 24, epochs: 25, lr: 0.03, ..Default::default() };
            let (mlp_align, _) = AlignmentChecker::train(&train, &cfg);
            let mut struct_preds = Vec::with_capacity(test.len());
            let mut neural_preds = Vec::with_capacity(test.len());
            let mut hybrid_preds = Vec::with_capacity(test.len());
            for (s, c, y) in &test {
                // Note: include `generate_hard_negatives` sanity check via `minimal_entry_for_claim`
                let entry = minimal_entry_for_claim(c);
                let sr = l3_struct.check(s, c, &entry);
                let hr = mlp_align.check(s, c, &entry);
                let np = hr.neural_score.unwrap_or(0.0) >= mlp_align.threshold;
                struct_preds.push((*y, sr.aligned));
                neural_preds.push((*y, np));
                hybrid_preds.push((*y, hr.aligned));
            }
            layer3_structural = Some(compute_metrics(&struct_preds));
            layer3_neural = Some(compute_metrics(&neural_preds));
            layer3_hybrid = Some(compute_metrics(&hybrid_preds));
        }
    }

    let _ = fs::remove_dir_all(&tmp);
    Ok(BenchmarkSuiteReport {
        corpus_books_passed: book_dirs.len() - stats.skipped.len(),
        corpus_claims: stats.autoformalization,
        corpus_alignment_pairs: stats.alignment,
        corpus_detection_samples: stats.detection,
        layer1_baseline,
        layer1_neural,
        layer3_structural,
        layer3_neural,
        layer3_hybrid,
        curated_cross_domain_l1_baseline,
        curated_cross_domain_l3_structural,
        curated_l3_avg_us,
    })
}

fn round4(x: f64) -> f64 {
    (x * 10_000.0).round() / 10_000.0
}
