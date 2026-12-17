//! End-to-end integration tests for all 3 pure-Rust neuro-symbolic layers in `psefo-neural`.
use psefo::Verdict;
use psefo_neural::{
    alignment::{AlignmentChecker, generate_hard_negatives},
    dataset::export_corpus,
    detector::ClaimDetector,
    formalizer::{Autoformalizer, GenerationBackend, Message},
    nn::{BinaryMlp, TrainConfig},
    reward::{FrozenData, PsefoOracle},
};
use std::{collections::HashSet, fs, path::Path};

fn library_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/library")
}

#[test]
fn layer1_baseline_detector_and_neural_training() {
    let prose = "# Report\n\n\
        In Beta, 62.0% of the people borrowed a book in 2026, the highest share of the four cities.{{=beta.share, beta.first}}\n\
        This introductory note contains no numbers.\n\
        Beta had 1_041 more loans than Alfa in 2026.\n";

    let det = ClaimDetector::baseline();
    let known: HashSet<String> = ["beta.share", "beta.first"].into_iter().map(str::to_owned).collect();
    let audit = det.audit(prose, Some(&known));
    assert_eq!(audit.checkable_sentences, 2);
    assert_eq!(audit.covered_sentences, 1);
    assert_eq!(audit.uncovered.len(), 1);
    assert!(audit.uncovered[0].sentence.contains("1_041"));

    // Train a real pure-Rust neural claim detector and verify convergence + save/load!
    let training = vec![
        ("In Beta, 62.0% of residents borrowed a book.".into(), true),
        ("Beta ranked 1st highest among four cities.".into(), true),
        ("Total loans rose by 15% between 2024 and 2026.".into(), true),
        ("Alfa had 250 fewer loans than Beta.".into(), true),
        ("All four cities exceeded the 40% target.".into(), true),
        ("The report introduces the methodology clearly.".into(), false),
        ("Libraries remain important public gathering spaces.".into(), false),
        ("Readers enjoy quiet study rooms on weekends.".into(), false),
        ("Staff members organize seasonal reading clubs.".into(), false),
        ("This preface summarizes the editorial approach.".into(), false),
    ];
    let cfg = TrainConfig { buckets: 256, hidden_dim: 16, epochs: 45, lr: 0.03, ..Default::default() };
    let (trained, metrics) = ClaimDetector::train(&training, &cfg);
    assert!(metrics.train_accuracy >= 0.9, "metrics={metrics:?}");

    let tmp = std::env::temp_dir().join(format!("psefo-neural-det-{}.json", std::process::id()));
    trained.model.as_ref().unwrap().save(&tmp).unwrap();
    let reloaded = ClaimDetector::with_model(BinaryMlp::load(&tmp).unwrap(), 0.5);
    let _ = fs::remove_file(&tmp);

    let detected =
        reloaded.detect("In Beta, 62.0% of residents borrowed a book. Libraries remain important public gathering spaces.");
    assert_eq!(detected.len(), 1);
    assert!(detected[0].sentence.contains("62.0%"));
}

struct ScriptedBackend(Vec<String>);
impl GenerationBackend for ScriptedBackend {
    fn generate(&mut self, _system: &str, _messages: &[Message]) -> Result<String, String> {
        Ok(self.0.remove(0))
    }
}

#[test]
fn layer2_rlvr_oracle_and_closed_loop_autoformalizer() {
    let dir = library_dir();
    let vocab = fs::read_to_string(dir.join("book.psefo")).unwrap();
    let data = FrozenData::from_dir(&dir.join("data")).unwrap();
    let oracle = PsefoOracle;

    // 1. Syntax error -> reward 0.0
    let r_bad = oracle.score("claim x\n  ???", &vocab, Some(&data), Verdict::True);
    assert_eq!(r_bad.total, 0.0);
    assert!(!r_bad.parsed);

    // 2. Type error (missing universe on superlative -> E101) -> reward 0.20
    let r_type =
        oracle.score("claim x\n  \"Beta\" is 1st highest\n  by reading\n  without_ties\n", &vocab, Some(&data), Verdict::True);
    assert_eq!(r_type.total, 0.20);
    assert!(r_type.parsed && !r_type.typed);

    // 3. Valid & true & canonical -> maximum reward 1.10
    let good = "claim beta.share\n  reading of \"Beta\" in cities\n  is 62.0%";
    let r_good = oracle.score(good, &vocab, Some(&data), Verdict::True);
    assert_eq!(r_good.total, 1.10, "r_good={r_good:?}");
    assert_eq!(r_good.verdicts["beta.share"], Verdict::True);

    // 4. Closed-loop repair: round 1 fails E101, round 2 repairs to valid canonical `true` claim
    let backend = ScriptedBackend(vec![
        "```psefo\nclaim beta.first\n  \"Beta\" is 1st highest\n  by reading\n  without_ties\n```".into(),
        "```psefo\nclaim beta.first\n  \"Beta\" is 1st highest\n  of 4 cities\n  by reading\n  without_ties\n```".into(),
    ]);
    let mut auto = Autoformalizer::new(backend, 3);
    let res = auto
        .formalize("Beta has the highest reading share among the 4 cities.", &vocab, "beta.first", Some(&data), Verdict::True)
        .unwrap();
    assert!(res.success);
    assert_eq!(res.attempts.len(), 2);
    assert_eq!(res.reward.total, 1.10);
}

#[test]
fn layer3_alignment_hard_negatives_neural_training_and_export() {
    let dir = library_dir();
    let vocab = fs::read_to_string(dir.join("book.psefo")).unwrap();
    let chapter = fs::read_to_string(dir.join("chapter.psefo")).unwrap();
    let tree = PsefoOracle.tree(vec![("book.psefo".into(), vocab), ("chapter.psefo".into(), chapter)]).unwrap();

    let good_claim = "claim beta.first\n  \"Beta\" is 1st highest\n  of 4 cities\n  by reading\n  without_ties";
    let checker = AlignmentChecker::structural();
    let ok = checker.check("Beta has the highest reading share among the 4 cities.", good_claim, &tree["numbers"]["beta.first"]);
    assert!(ok.aligned, "issues={:?}", ok.structural_issues);

    // Hard negative: flipped superlative (highest -> lowest) caught immediately
    let negs = generate_hard_negatives(good_claim);
    assert!(negs.iter().any(|n| n.mutation == "flip_superlative"));
    assert!(negs.iter().any(|n| n.mutation == "shift_rank"));
    let flipped = negs.iter().find(|n| n.mutation == "flip_superlative").unwrap();
    let bad =
        checker.check("Beta has the highest reading share among the 4 cities.", &flipped.psefo, &tree["numbers"]["beta.first"]);
    assert!(!bad.aligned);

    // Export full training dataset from examples/library and train pure-Rust Layer 3 pair neural net!
    let out = std::env::temp_dir().join(format!("psefo-neural-export-{}", std::process::id()));
    let _ = fs::remove_dir_all(&out);
    let stats = export_corpus(&[dir], &out).unwrap();
    assert!(stats.autoformalization >= 5);
    assert!(stats.alignment > stats.autoformalization, "hard negatives must expand alignment set");

    let align_raw = fs::read_to_string(out.join("alignment.jsonl")).unwrap();
    let pairs: Vec<(String, String, bool)> = align_raw
        .lines()
        .map(|l| {
            let v: serde_json::Value = serde_json::from_str(l).unwrap();
            (v["sentence"].as_str().unwrap().into(), v["claim_psefo"].as_str().unwrap().into(), v["label"].as_i64().unwrap() == 1)
        })
        .collect();
    let cfg = TrainConfig { buckets: 256, hidden_dim: 16, epochs: 40, lr: 0.03, ..Default::default() };
    let (_neural_checker, metrics) = AlignmentChecker::train(&pairs, &cfg);
    assert!(metrics.train_accuracy >= 0.85, "metrics={metrics:?}");
    let _ = fs::remove_dir_all(&out);
}
