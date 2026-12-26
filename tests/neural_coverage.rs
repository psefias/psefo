//! Comprehensive coverage tests for `psefo-neural`: canonical reading across all claim AST shapes,
//! hard-negative mutations, alignment checking (numeric formats, dates, polarity, neural scoring),
//! RLVR reward oracle edge cases, MLP validation, detector categories, formalizer exhaustion, and CLI.
#![cfg(feature = "neural")]
use psefo::neural::{
    alignment::{AlignmentChecker, canonical_reading, generate_hard_negatives},
    dataset::export_corpus,
    detector::ClaimDetector,
    formalizer::{Autoformalizer, GenerationBackend, Message},
    nn::{BinaryMlp, TrainConfig, featurize_pair, featurize_text},
    reward::{FrozenData, PsefoOracle},
};
use psefo::{Row, Verdict};
use serde_json::json;
use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn tmp_dir(tag: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("psefo-neural-cov-{tag}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn row(v: serde_json::Value) -> Row {
    v.as_object().unwrap().clone()
}

#[test]
fn alignment_canonical_reading_all_claim_shapes_and_hard_negatives() {
    // Non-claim entry fallback.
    let r_plain = canonical_reading(&json!({ "value": 42, "unit": "%", "label": "turnout" }));
    assert!(r_plain.contains("turnout equals 42%"));

    // Value with text, exact, bounds, over/top/bottom/scope, summary (str, weightedMean, percentile).
    let r_text = canonical_reading(&json!({
        "claim": { "op": "value", "of": { "measure": "winner", "over": "cities", "top": { "n": 2, "bottom": true, "by": { "measure": "votes" } }, "in": { "region": "N" } }, "text": "Alice" }
    }));
    assert!(r_text.contains("bottom 2 cities by votes"));
    assert!(r_text.contains("Alice"));

    let r_wm = canonical_reading(&json!({
        "exact": "12.50",
        "claim": {
            "op": "value",
            "of": { "measure": "rate", "over": "cities", "summary": { "weightedMean": { "measure": "pop" } } },
            "is": { "gte": 10, "lte": 20 }
        }
    }));
    assert!(r_wm.contains("weighted mean (by pop)"));
    assert!(r_wm.contains("12.50"));
    assert!(r_wm.contains(">= 10 and <= 20"));

    let r_pct = canonical_reading(&json!({
        "value": 50,
        "claim": {
            "op": "value",
            "of": { "measure": "rate", "over": "cities", "summary": { "percentile": 90 }, "scope": { "state": "SP" } }
        }
    }));
    assert!(r_pct.contains("percentile 90"));

    let r_str_sum = canonical_reading(&json!({
        "value": 5,
        "claim": { "op": "value", "of": { "measure": "x", "summary": "median" } }
    }));
    assert!(r_str_sum.contains("median of x"));

    // Rank by change + set with `in`.
    let r_rank = canonical_reading(&json!({
        "claim": {
            "op": "rank",
            "over": "cities",
            "in": { "region": "S" },
            "who": "Beta",
            "position": 1,
            "order": "highest",
            "by": { "from": { "measure": "m1" }, "to": { "measure": "m2" } }
        }
    }));
    assert!(r_rank.contains("change from m1 to m2"));
    assert!(r_rank.contains("cities in (region=\"S\")"));

    // Rank fallback `fmt_by` with non-object.
    let r_rank2 = canonical_reading(&json!({
        "claim": { "op": "rank", "over": "cities", "who": "Beta", "position": 2, "order": "lowest", "by": 99 }
    }));
    assert!(r_rank2.contains("99"));

    // Share, times, compare (greater/less/equal/other), change, movement, compare_movements (greater/less/equal/other),
    // every/some/none/most, only, unknown op.
    let q = json!({ "measure": "pts", "at": { "id": 1 } });
    let mv = json!({ "direction": "rise", "measure": "s", "from": { "year": 2024 }, "to": { "year": 2025 } });
    assert!(canonical_reading(&json!({ "value": 25, "claim": { "op": "share", "part": q, "whole": q } })).contains("share of"));
    assert!(canonical_reading(&json!({ "value": 2, "claim": { "op": "times", "left": q, "right": q } })).contains("times"));
    for (rel, word) in [("greater", "higher than"), ("less", "lower than"), ("equal", "equal to"), ("other", "other")] {
        let rc = canonical_reading(&json!({ "claim": { "op": "compare", "left": q, "right": q, "is": rel } }));
        assert!(rc.contains(word));
        let rm = canonical_reading(&json!({ "claim": { "op": "compare_movements", "left": mv, "right": mv, "is": rel } }));
        assert!(rm.contains(word));
    }
    assert!(
        canonical_reading(&json!({ "value": 10, "claim": { "op": "change", "from": q, "to": q, "as": "points" } }))
            .contains("Change in points")
    );
    assert!(
        canonical_reading(&json!({ "value": 5, "claim": { "op": "movement", "direction": "fall", "measure": "s", "from": { "year": 2024 }, "to": { "year": 2025 }, "as": "units" } }))
            .contains("fall in s")
    );
    for op in ["every", "some", "none", "most"] {
        let rq = canonical_reading(&json!({ "claim": { "op": op, "over": "cities", "where": [] } }));
        assert!(rq.contains(op));
    }
    let ro = canonical_reading(&json!({ "claim": { "op": "only", "over": "cities", "who": ["A", "B"], "where": [] } }));
    assert!(ro.contains("Only A, B"));
    let runk = canonical_reading(&json!({ "claim": { "op": "custom_op" } }));
    assert!(runk.contains("custom_op"));

    // Hard negatives: lowest -> highest, and ordinals (10th->11th, 1st->2nd, 2nd->3rd, 3rd->4th, 20th->21st).
    let hn_low = generate_hard_negatives("claim c\n  \"Beta\" is 2nd lowest of cities by score without_ties\n");
    assert!(hn_low.iter().any(|h| h.mutation == "flip_superlative" && h.psefo.contains(" highest")));
    assert!(hn_low.iter().any(|h| h.psefo.contains("3rd")));
    for (ord, expected) in [("10th", "11th"), ("20th", "21st"), ("3rd", "4th")] {
        let hns = generate_hard_negatives(&format!("claim c\n  \"Beta\" is {ord} highest of cities by score without_ties\n"));
        assert!(hns.iter().any(|h| h.psefo.contains(expected)), "ord={ord} expected={expected}, got={hns:?}");
    }
}

#[test]
fn alignment_checker_numbers_dates_polarity_and_neural_model() {
    let checker = AlignmentChecker::structural();
    // Missing entity, polarity mismatch (highest vs lowest), missing number, missing ISO date.
    let res = checker.check(
        "Alpha had the lowest turnout at 1.234,56 on 01/02/2020 with 12,5 and 1.234.567.",
        "claim c\n  \"Beta\" is 1st highest of cities by score without_ties\n  is 999\n  closed 2026-11-18\n",
        &json!({ "value": 999, "claim": { "op": "rank", "over": "cities", "who": "Beta", "position": 1, "order": "highest", "by": { "measure": "score" } } }),
    );
    assert!(!res.aligned);
    assert!(res.structural_issues.iter().any(|i| i.contains("Beta")));
    assert!(res.structural_issues.iter().any(|i| i.contains("superlative polarity mismatch")));
    assert!(res.structural_issues.iter().any(|i| i.contains("999")));
    assert!(res.structural_issues.iter().any(|i| i.contains("2026-11-18")));

    // Matching European & US number formats and d/m/y date format.
    let ok = checker.check(
        "On 18/11/2026 Beta recorded 1,234.56 units.",
        "claim c\n  score of \"Beta\" in cities is 1234.56\n  # 2026-11-18\n",
        &json!({ "value": 1234.56, "claim": { "op": "value", "of": { "measure": "score", "at": { "city": "Beta" } } } }),
    );
    assert!(ok.structural_issues.is_empty(), "issues: {:?}", ok.structural_issues);

    // AlignmentChecker with neural model (passing and failing threshold).
    let cfg = TrainConfig { buckets: 64, hidden_dim: 8, epochs: 20, lr: 0.05, weight_decay: 1e-4, seed: 7 };
    let samples = vec![
        (featurize_pair("Beta has 60%", "claim c\n  reading of \"Beta\" is 60%\n", 64), true),
        (featurize_pair("Alfa has 10%", "claim c\n  reading of \"Beta\" is 90%\n", 64), false),
    ];
    let (mlp, _) = BinaryMlp::train(&samples, &cfg);
    let high_thresh = AlignmentChecker::with_model(mlp.clone(), 0.9999);
    let r_fail = high_thresh.check(
        "Alfa has 10%",
        "claim c\n  reading of \"Beta\" is 90%\n",
        &json!({ "value": 90, "claim": { "op": "value", "of": { "measure": "reading" } } }),
    );
    assert!(r_fail.neural_score.is_some());
    assert!(r_fail.structural_issues.iter().any(|i| i.contains("below threshold")));

    let low_thresh = AlignmentChecker::with_model(mlp, 0.0);
    let r_ok = low_thresh.check(
        "Beta has 60%",
        "claim c\n  reading of \"Beta\" is 60%\n",
        &json!({ "value": 60, "claim": { "op": "value", "of": { "measure": "reading" } } }),
    );
    assert!(r_ok.neural_score.is_some());
}

#[test]
fn reward_oracle_nn_detector_formalizer_and_dataset_edge_cases() {
    let vocab = r#"period y2026
  covers 2026
  name en "2026"

dataset "t"
  source "s"
  rows 2
  sha256 "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"

universe items
  from "t"
  key id
  size 2
  name en "items"

measure pts
  from "t"
  value pts
  unit "points"
  during y2026
  name en "pts"
"#;
    // FrozenData::from_tables and FrozenData::load_dir (with non-jsonl file + blank line).
    let mut tables = HashMap::new();
    tables.insert("t".into(), vec![row(json!({"id": 1, "pts": 10})), row(json!({"id": 2, "pts": null}))]);
    let fd_mem = FrozenData::from_tables(tables);

    let ddir = tmp_dir("reward_data");
    fs::write(ddir.join("README.txt"), "ignored").unwrap();
    let jsonl = "{\"id\":1,\"pts\":10}\n\n{\"id\":2,\"pts\":null}\n";
    let real_sha = psefo::prints::sha256(jsonl.as_bytes());
    fs::write(ddir.join("t.jsonl"), jsonl).unwrap();
    let fd_disk = FrozenData::from_dir(&ddir).unwrap();

    let oracle = PsefoOracle;
    let claim_ok = "claim c1\n  pts of id 1 is 10\n";
    let claim_false = "claim c1\n  pts of id 1 is 99\n";
    let claim_unproven = "claim c1\n  pts of id 2 is 10\n";
    let no_claims = "period y2027\n  covers 2027\n  name en \"2027\"\n";

    // 1. data: None
    let r_nodata = oracle.score(claim_ok, vocab, None, Verdict::True);
    assert!(r_nodata.parsed && r_nodata.typed);
    assert_eq!(r_nodata.eval_reward, 0.0);

    // 2. book::check error (E402 sha256 mismatch using vocab with fake sha)
    let r_e402 = oracle.score(claim_ok, vocab, Some(&fd_mem), Verdict::True);
    assert_eq!(r_e402.eval_reward, -0.20);
    assert!(!r_e402.diagnostics.is_empty());

    // 3. Matching sha256: False verdict, Unproven verdict, empty claims, and score_batch.
    let vocab_real = vocab.replace("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", &real_sha);
    let r_false = oracle.score(claim_false, &vocab_real, Some(&fd_disk), Verdict::True);
    assert_eq!(r_false.eval_reward, 0.0);
    let r_unp = oracle.score(claim_unproven, &vocab_real, Some(&fd_disk), Verdict::True);
    assert_eq!(r_unp.eval_reward, -0.20);
    let r_empty = oracle.score(no_claims, &vocab_real, Some(&fd_disk), Verdict::True);
    assert_eq!(r_empty.eval_reward, -0.20);

    let batch = oracle.score_batch(
        &[claim_ok.to_owned(), format!("```psefo\n{claim_false}```")],
        &vocab_real,
        Some(&fd_disk),
        Verdict::True,
    );
    assert_eq!(batch.len(), 2);
    assert!(batch[0] > batch[1]);

    // NN edge cases: buckets=0, validate failures (dims, b1, w2, NaN), predict_pair, train on empty samples.
    assert!(featurize_text("hello", 0).is_empty());
    let small_cfg = TrainConfig { buckets: 16, hidden_dim: 4, epochs: 5, lr: 0.01, weight_decay: 0.0, seed: 1 };
    let (empty_m, empty_metrics) = BinaryMlp::train(&[], &small_cfg);
    assert_eq!(empty_metrics.epochs, 0);
    let _ = empty_m.predict_pair("a", "b");

    let mut bad_m = BinaryMlp::init(&small_cfg);
    bad_m.buckets = 0;
    assert!(bad_m.validate().is_err());
    let mut bad_b1 = BinaryMlp::init(&small_cfg);
    bad_b1.b1.pop();
    assert!(bad_b1.validate().is_err());
    let mut bad_w2 = BinaryMlp::init(&small_cfg);
    bad_w2.w2.pop();
    assert!(bad_w2.validate().is_err());
    let mut bad_nan = BinaryMlp::init(&small_cfg);
    bad_nan.b2 = f64::NAN;
    assert!(bad_nan.validate().is_err());

    // Detector edge cases: fenced code blocks, headings, ISO dates, comparisons, trends, quantifiers, empty prose.
    let det = ClaimDetector::baseline();
    let doc = "# Heading\n\n```psefo\nignored 100%\n```\n\nOn 2026-11-18 all cities rose higher than 50%.\n   \n";
    let spans = det.detect(doc);
    assert!(!spans.is_empty());
    let cats = &spans[0].categories;
    assert!(cats.iter().any(|c| c == "date"));
    assert!(cats.iter().any(|c| c == "comparison"));
    assert!(cats.iter().any(|c| c == "trend"));
    assert!(cats.iter().any(|c| c == "quantifier"));

    // Formalizer exhaustion returning success = false (both non-empty diagnostics and empty diagnostics).
    struct AlwaysWrong;
    impl GenerationBackend for AlwaysWrong {
        fn generate(&mut self, _system: &str, _messages: &[Message]) -> Result<String, String> {
            Ok("claim c1\n  pts of id 1 is 99\n".into())
        }
    }
    let mut af = Autoformalizer::new(AlwaysWrong, 2);
    let fres = af.formalize("Pts is 10", &vocab_real, "c1", Some(&fd_disk), Verdict::True).unwrap();
    assert!(!fres.success);
    assert_eq!(fres.attempts.len(), 2);

    // Formalizer with data: None (reward < 0.80 and diagnostics is empty -> hits line 94!).
    struct NonCanonical;
    impl GenerationBackend for NonCanonical {
        fn generate(&mut self, _system: &str, _messages: &[Message]) -> Result<String, String> {
            Ok("claim c1\n  pts of id 1 is 10\n".into())
        }
    }
    let mut af2 = Autoformalizer::new(NonCanonical, 2);
    let fres2 = af2.formalize("Pts is 10", &vocab_real, "c1", None, Verdict::True).unwrap();
    assert!(fres2.success);

    // Dataset export_corpus with empty book dir + book with non-claim entry + prose with non-claim link.
    let empty_book = tmp_dir("empty_book");
    let non_claim_book = tmp_dir("non_claim_book");
    let out_corpus = tmp_dir("out_corpus");
    fs::write(
        non_claim_book.join("a.psefo"),
        "cited c1\n  source \"ext\"\n\npsefo p1\n  en \"Just prose without claims [foo](bar).\"\n",
    )
    .unwrap();
    let exported = export_corpus(&[empty_book.clone(), non_claim_book.clone()], &out_corpus).unwrap();
    assert_eq!(exported.autoformalization, 0);

    let _ = fs::remove_dir_all(&ddir);
    let _ = fs::remove_dir_all(&empty_book);
    let _ = fs::remove_dir_all(&non_claim_book);
    let _ = fs::remove_dir_all(&out_corpus);
}

#[test]
fn neural_cli_extra_flags_and_error_paths() {
    let bin = env!("CARGO_BIN_EXE_psefo");
    let dir = tmp_dir("cli_extra");

    // train-detector with --epochs and blank lines, train-align with --epochs and blank lines, align --model, export missing arg, failing score exit 1.
    let det_ds = dir.join("det.jsonl");
    fs::write(&det_ds, "{\"text\":\"Turnout was 60%\",\"label\":true}\n\n{\"text\":\"Hello world\",\"label\":false}\n").unwrap();
    let det_model = dir.join("det.json");
    let out1 = Command::new(bin)
        .arg("neural")
        .args(["train-detector", det_ds.to_str().unwrap(), "--out", det_model.to_str().unwrap(), "--epochs", "5"])
        .output()
        .unwrap();
    assert!(out1.status.success(), "stderr: {}", String::from_utf8_lossy(&out1.stderr));

    let al_ds = dir.join("al.jsonl");
    fs::write(
        &al_ds,
        "{\"sentence\":\"Beta has 60%\",\"claim_psefo\":\"claim c\\n  r of \\\"Beta\\\" is 60%\\n\",\"label\":true}\n\n{\"sentence\":\"Alfa has 10%\",\"claim_psefo\":\"claim c\\n  r of \\\"Beta\\\" is 90%\\n\",\"label\":false}\n",
    )
    .unwrap();
    let al_model = dir.join("al.json");
    let out2 = Command::new(bin)
        .arg("neural")
        .args(["train-align", al_ds.to_str().unwrap(), "--out", al_model.to_str().unwrap(), "--epochs", "5"])
        .output()
        .unwrap();
    assert!(out2.status.success(), "stderr: {}", String::from_utf8_lossy(&out2.stderr));

    let vocab_f = dir.join("vocab.psefo");
    fs::write(
        &vocab_f,
        "period y2026\n  covers 2026\n  name en \"2026\"\n\nuniverse cities\n  from \"t\"\n  key id\n  label city\n  size 2\n  name en \"cities\"\n\nmeasure score\n  from \"t\"\n  value score\n  unit \"pts\"\n  during y2026\n  name en \"score\"\n",
    )
    .unwrap();
    let claim_f = dir.join("claim.psefo");
    fs::write(&claim_f, "claim c\n  \"Beta\" is 1st highest of cities by score without_ties\n").unwrap();
    let out3 = Command::new(bin)
        .arg("neural")
        .args([
            "align",
            "--sentence",
            "Alfa is lowest",
            "--vocab",
            vocab_f.to_str().unwrap(),
            "--claim",
            claim_f.to_str().unwrap(),
            "--id",
            "c",
            "--model",
            al_model.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    // Misaligned returns Ok(false) -> exit code 1!
    assert_eq!(out3.status.code(), Some(1), "stderr: {}", String::from_utf8_lossy(&out3.stderr));

    // export with no BOOK_DIR -> error.
    let out4 = Command::new(bin).arg("neural").args(["export"]).output().unwrap();
    assert!(!out4.status.success());

    let _ = fs::remove_dir_all(&dir);
}
