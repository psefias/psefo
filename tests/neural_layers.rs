//! End-to-end integration tests for all 3 pure-Rust neuro-symbolic layers in `psefo-neural`.
//! Uses self-contained inline fixtures so `cargo package -p psefo-neural` verifies cleanly standalone.
use psefo::Verdict;
use psefo::neural::{
    alignment::{AlignmentChecker, canonical_reading, generate_hard_negatives},
    dataset::export_corpus,
    detector::{ClaimDetector, extract_linked_ids},
    formalizer::{Autoformalizer, GenerationBackend, Message},
    nn::{BinaryMlp, TrainConfig, featurize_pair, featurize_text},
    reward::{FrozenData, PsefoOracle},
};
use std::{
    collections::HashSet,
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

const BOOK_PSEFO: &str = r#"book library
  written_in en

database "loans@2026-11-18"
  frozen_on 2026-11-18

dataset "loans"
  source "City libraries, yearly report"
  database "loans@2026-11-18"
  rows 4
  sha256 "21ec694eb0e00a7e5004e07353693b5066e9fd16800b3fb71831ad312e0b6f46"
  sql
    select id, city, people, readers, loans, closed_on
    from library_report
    where year = 2026

period y2026
  covers 2026
  name en "2026"

universe cities
  from "loans"
  key id
  label city
  size 4
  name en "cities"

measure reading
  from "loans"
  ratio readers / people
  unit "%"
  base "people of the city"
  during y2026
  name en "people who borrowed a book"

measure loans
  from "loans"
  value loans
  unit "loans"
  during y2026
  name en "books lent"

measure closed_on
  from "loans"
  value closed_on
  unit "date"
  during y2026
  name en "the day the library sent its numbers"
"#;

const CHAPTER_PSEFO: &str = r#"# In Beta, 62.0% of the people borrowed a book in 2026, the highest share of the four cities.
claim beta.share
  reading of "Beta" in cities
  is 62.0%

claim beta.first
  "Beta" is 1st highest
  of 4 cities
  by reading
  without_ties

# In half of the cities, fewer than 40% did.
claim low.half
  2 of 4 cities
  have reading < 40%

# Alfa lent 9,100 books more than Beta.
claim alfa.margin
  loans of "Alfa" in cities
  is 9100 more_than
  loans of "Beta" in cities

claim beta.day
  closed_on of "Beta" in cities
  is 2026-11-10

psefo summary
  claim beta.loans
    loans of "Beta" in cities
    is 9100
  en
    Beta lent {beta.loans} books.

    Libraries remain important public gathering spaces.
"#;

const LOANS_JSONL: &str = "{\"id\":1,\"city\":\"Alfa\",\"people\":9000,\"readers\":4500,\"loans\":18200,\"closed_on\":\"2026-11-03\"}\n{\"id\":2,\"city\":\"Beta\",\"people\":2000,\"readers\":1240,\"loans\":9100,\"closed_on\":\"2026-11-10\"}\n{\"id\":3,\"city\":\"Gama\",\"people\":3000,\"readers\":900,\"loans\":2700,\"closed_on\":\"2026-11-04\"}\n{\"id\":4,\"city\":\"Delta\",\"people\":6000,\"readers\":1500,\"loans\":5200,\"closed_on\":\"2026-11-05\"}\n";

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn make_fixture_book() -> PathBuf {
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("psefo-neural-fixture-{}-{id}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("data")).unwrap();
    fs::write(dir.join("book.psefo"), BOOK_PSEFO).unwrap();
    fs::write(dir.join("chapter.psefo"), CHAPTER_PSEFO).unwrap();
    fs::write(dir.join("data/loans.jsonl"), LOANS_JSONL).unwrap();
    dir
}

#[test]
fn layer1_baseline_detector_single_brace_and_neural_training() {
    // Supports BOTH Psefo/1 single-brace `{id}` / `{=id1 id2}` AND legacy `{{...}}`
    assert_eq!(extract_linked_ids("In Beta, {beta.share} borrowed a book.{=beta.first}"), vec!["beta.share", "beta.first"]);
    assert_eq!(extract_linked_ids("In Beta, 62.0% borrowed.{{=beta.share, beta.first}}"), vec!["beta.share", "beta.first"]);
    assert_eq!(extract_linked_ids("The law is of {law.day in_full}."), vec!["law.day"]);

    let prose = "# Report\n\n\
        In Beta, 62.0% of the people borrowed a book in 2026, the highest share of the four cities.{=beta.share beta.first}\n\
        This introductory note contains no numbers.\n\
        Beta had 1_041 more loans than Alfa in 2026.\n";

    let det = ClaimDetector::baseline();
    let known: HashSet<String> = ["beta.share", "beta.first"].into_iter().map(str::to_owned).collect();
    let audit = det.audit(prose, Some(&known));
    assert_eq!(audit.checkable_sentences, 2);
    assert_eq!(audit.covered_sentences, 1);
    assert_eq!(audit.uncovered.len(), 1);
    assert!(audit.uncovered[0].sentence.contains("1_041"));

    // Guard zero-bucket featurization and malformed model loading
    assert!(featurize_text("hello 123", 0).is_empty());
    assert!(featurize_pair("a", "b", 0).is_empty());
    let bad_path = std::env::temp_dir().join(format!("psefo-neural-bad-model-{}.json", std::process::id()));
    fs::write(&bad_path, r#"{"buckets":4,"hidden_dim":2,"w1":[0.0],"b1":[0.0,0.0],"w2":[0.0,0.0],"b2":0.0}"#).unwrap();
    assert!(BinaryMlp::load(&bad_path).is_err());
    let _ = fs::remove_file(&bad_path);

    // Train a real pure-Rust neural claim detector and verify convergence + save/load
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
    let dir = make_fixture_book();
    let data = FrozenData::from_dir(&dir.join("data")).unwrap();
    let oracle = PsefoOracle;

    // 1. Syntax error -> reward 0.0
    let r_bad = oracle.score("claim x\n  ???", BOOK_PSEFO, Some(&data), Verdict::True);
    assert_eq!(r_bad.total, 0.0);
    assert!(!r_bad.parsed);

    // 2. Type error (missing universe on superlative -> E101) -> reward 0.20
    let r_type = oracle.score(
        "claim x\n  \"Beta\" is 1st highest\n  by reading\n  without_ties\n",
        BOOK_PSEFO,
        Some(&data),
        Verdict::True,
    );
    assert_eq!(r_type.total, 0.20);
    assert!(r_type.parsed && !r_type.typed);

    // 3. Valid & true & canonical -> maximum reward 1.10
    let good = "claim beta.share\n  reading of \"Beta\" in cities\n  is 62.0%";
    let r_good = oracle.score(good, BOOK_PSEFO, Some(&data), Verdict::True);
    assert_eq!(r_good.total, 1.10, "r_good={r_good:?}");
    assert_eq!(r_good.verdicts["beta.share"], Verdict::True);

    // 4. Closed-loop repair: round 1 fails E101, round 2 repairs to valid canonical `true` claim
    let backend = ScriptedBackend(vec![
        "```psefo\nclaim beta.first\n  \"Beta\" is 1st highest\n  by reading\n  without_ties\n```".into(),
        "```psefo\nclaim beta.first\n  \"Beta\" is 1st highest\n  of 4 cities\n  by reading\n  without_ties\n```".into(),
    ]);
    let mut auto = Autoformalizer::new(backend, 3);
    let res = auto
        .formalize("Beta has the highest reading share among the 4 cities.", BOOK_PSEFO, "beta.first", Some(&data), Verdict::True)
        .unwrap();
    assert!(res.success);
    assert_eq!(res.attempts.len(), 2);
    assert_eq!(res.reward.total, 1.10);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn layer3_alignment_canonical_readings_and_export() {
    let dir = make_fixture_book();
    let tree =
        PsefoOracle.tree(vec![("book.psefo".into(), BOOK_PSEFO.into()), ("chapter.psefo".into(), CHAPTER_PSEFO.into())]).unwrap();

    // Verify canonical_reading uses real `psefo/1` AST fields (no `claim ():` fallback!)
    let r_rank = canonical_reading(&tree["numbers"]["beta.first"]);
    assert!(
        r_rank.contains("#1 highest")
            && r_rank.contains("cities")
            && r_rank.contains("reading")
            && r_rank.contains("without ties"),
        "r_rank={r_rank}"
    );
    let r_val = canonical_reading(&tree["numbers"]["beta.share"]);
    assert!(r_val.contains("reading") && r_val.contains("62"), "r_val={r_val}");
    let r_diff = canonical_reading(&tree["numbers"]["alfa.margin"]);
    assert!(r_diff.contains("exceeds") && r_diff.contains("9100"), "r_diff={r_diff}");
    let r_day = canonical_reading(&tree["numbers"]["beta.day"]);
    assert!(r_day.contains("date 2026-11-10"), "r_day={r_day}");
    let r_cnt = canonical_reading(&tree["numbers"]["low.half"]);
    assert!(r_cnt.contains("2") && r_cnt.contains("cities"), "r_cnt={r_cnt}");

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

    // Export full training dataset including nested `psefo` claim and negative prose sample
    let out = std::env::temp_dir().join(format!("psefo-neural-export-{}", std::process::id()));
    let _ = fs::remove_dir_all(&out);
    let stats = export_corpus(std::slice::from_ref(&dir), &out).unwrap();
    assert_eq!(stats.autoformalization, 6, "should include 5 top-level + 1 nested psefo claim");
    assert!(stats.alignment > stats.autoformalization, "hard negatives must expand alignment set");

    let detect_raw = fs::read_to_string(out.join("detection.jsonl")).unwrap();
    let has_pos = detect_raw.lines().any(|l| serde_json::from_str::<serde_json::Value>(l).unwrap()["label"] == 1);
    let has_neg = detect_raw.lines().any(|l| serde_json::from_str::<serde_json::Value>(l).unwrap()["label"] == 0);
    assert!(has_pos && has_neg, "detection.jsonl must contain both positive and negative samples");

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
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn neural_audit_regressions_oracle_type_gate_decimals_and_nan_guards() {
    // 1. PsefoOracle catches static rules errors (e.g., E201 unit mismatch / E202 period mismatch) as typed: false
    let vocab = r#"
period y2026
  covers 2026
  name en "2026"

measure a
  from "t"
  value a
  unit "people"
  during y2026
  name en "a"

measure b
  from "t"
  value b
  unit "USD"
  during y2026
  name en "b"
"#;
    let bad_units = "claim mismatch\n  a of id 1\n  is higher_than\n  b of id 1\n";
    let score = PsefoOracle.score(bad_units, vocab, None, Verdict::True);
    assert!(score.parsed && !score.typed, "score={score:?}");
    assert_eq!(score.total, 0.20);
    assert!(score.diagnostics.iter().any(|d| d.contains("E201")), "{:?}", score.diagnostics);

    // 2. BinaryMlp::train ignores out-of-bounds indices & non-finite values safely without panicking
    let cfg = TrainConfig { buckets: 16, hidden_dim: 4, epochs: 3, lr: 0.05, ..Default::default() };
    let samples = vec![(vec![(0, 1.0), (999, 1.0), (1, f64::NAN)], true), (vec![(2, 1.0)], false)];
    let (model, _metrics) = psefo::neural::nn::BinaryMlp::train(&samples, &cfg);
    assert!(model.validate().is_ok());

    // 3. AlignmentChecker parses "0.125" as 0.125 (not 125.0)
    let tree = serde_json::json!({ "kind": "number", "value": 0.125, "claim": { "op": "value" } });
    let rep =
        AlignmentChecker::structural().check("The ratio is 0.125 across the cohort.", "claim x\n  r at id 1\n  is 0.125", &tree);
    assert!(rep.aligned, "issues={:?}", rep.structural_issues);
}

#[test]
fn layer3_movement_comparator_negation_and_anti_reward_hacking() {
    let checker = AlignmentChecker::structural();
    let mv_tree = serde_json::json!({
        "value": 12.5,
        "claim": { "op": "movement", "direction": "rise", "measure": "rate", "from": { "year": 2024 }, "to": { "year": 2025 }, "as": "points" }
    });
    let mv_claim = "claim c.rise\n  rate rose by 12.5 points\n  from year 2024\n  to year 2025\n";
    assert!(checker.check("The rate rose by 12.5 points from 2024 to 2025.", mv_claim, &mv_tree).aligned);
    let mv_inv = checker.check("The rate fell by 12.5 points from 2024 to 2025.", mv_claim, &mv_tree);
    assert!(!mv_inv.aligned);
    assert!(mv_inv.structural_issues.iter().any(|i| i.contains("movement polarity")));

    let cmp_tree = serde_json::json!({ "claim": { "op": "compare", "is": "greater" } });
    let cmp_claim = "claim c.cmp\n  a of \"X\" in cities\n  is higher_than\n  a of \"Y\" in cities\n";
    let cmp_inv = checker.check("X is lower than Y.", cmp_claim, &cmp_tree);
    assert!(!cmp_inv.aligned);
    assert!(cmp_inv.structural_issues.iter().any(|i| i.contains("comparator polarity")));

    let neg_inv = checker.check("The rate did not rise by 12.5 points.", mv_claim, &mv_tree);
    assert!(!neg_inv.aligned);
    assert!(neg_inv.structural_issues.iter().any(|i| i.contains("negation polarity")));

    let neg_mv = generate_hard_negatives("claim m\n  rise\n  of 10\n");
    assert!(neg_mv.iter().any(|n| n.mutation == "flip_movement_direction" && n.psefo.contains("fall")));
    let neg_cmp = generate_hard_negatives(cmp_claim);
    assert!(neg_cmp.iter().any(|n| n.mutation == "flip_comparison_rel" && n.psefo.contains("lower_than")));
    let neg_q = generate_hard_negatives("claim q\n  every row in cities has x > 0\n");
    assert!(neg_q.iter().any(|n| n.mutation == "flip_quantifier" && n.psefo.contains("none")));

    let vocab = "period y2026\n  covers 2026\n  name en \"2026\"\n\nuniverse cities\n  from \"t\"\n  key id\n  label city\n  size 2\n  name en \"cities\"\n\nmeasure val\n  from \"t\"\n  value v\n  unit \"pts\"\n  during y2026\n  name en \"score\"\n";
    let cand = "claim a.gt.b\n  val of \"Alfa\" in cities\n  is higher_than\n  val of \"Beta\" in cities\n";
    let mut tables = std::collections::HashMap::new();
    tables.insert(
        "t".into(),
        vec![
            [
                ("id".into(), serde_json::json!(1)),
                ("city".into(), serde_json::json!("Alfa")),
                ("v".into(), serde_json::json!(80)),
            ]
            .into_iter()
            .collect(),
            [
                ("id".into(), serde_json::json!(2)),
                ("city".into(), serde_json::json!("Beta")),
                ("v".into(), serde_json::json!(50)),
            ]
            .into_iter()
            .collect(),
        ],
    );
    let frozen = FrozenData::from_tables(tables);
    let ok_res =
        PsefoOracle.score_with_alignment(cand, vocab, Some(&frozen), Verdict::True, "Alfa is higher than Beta.", &checker);
    assert!(!ok_res.reward_hacked && ok_res.total >= 1.0, "ok_res={ok_res:?}");

    let hacked =
        PsefoOracle.score_with_alignment(cand, vocab, Some(&frozen), Verdict::True, "Alfa is lower than Beta.", &checker);
    assert!(hacked.reward_hacked && hacked.base.eval_reward > 0.0 && hacked.total < 0.5, "hacked={hacked:?}");
}

#[test]
fn benchmark_eval_computes_precision_recall_f1() {
    let report = psefo::neural::bench::evaluate_corpus(&[]).unwrap();
    assert_eq!(report.curated_cross_domain_l1_baseline.total, 20);
    assert_eq!(report.curated_cross_domain_l3_structural.total, 14);
    assert!(report.curated_cross_domain_l1_baseline.f1 >= 0.90, "l1={:?}", report.curated_cross_domain_l1_baseline);
    assert!(report.curated_cross_domain_l3_structural.f1 >= 0.95, "l3={:?}", report.curated_cross_domain_l3_structural);
}

#[test]
fn an_export_says_what_the_book_says_and_no_verdict_that_nobody_gave() {
    let top = std::env::temp_dir().join(format!("psefo-export-honest-{}", std::process::id()));
    let _ = fs::remove_dir_all(&top);
    let words = "period y\n  covers 2024\n\nmeasure reading\n  from \"t\"\n  value v\n  unit \"points\"\n  during y\n\n\
                 measure unused\n  from \"t\"\n  value w\n  unit \"points\"\n  during y\n\n\
                 universe cities\n  from \"t\"\n  key id\n  size 2\n\n";
    let text = |n: u8| {
        format!(
            "{words}psefo p\n  en \"Nothing here. Beta read {{b}} points.\"\n\n  claim b\n    reading of id 1\n    is {n}\n"
        )
    };
    let book = |name: &str, text: &str, data: bool| {
        let dir = top.join(name);
        fs::create_dir_all(dir.join("psefo")).unwrap();
        fs::write(dir.join("psefo/a.psefo"), text).unwrap();
        if data {
            fs::create_dir_all(dir.join("data")).unwrap();
            fs::write(dir.join("data/t.jsonl"), "{\"id\":1,\"v\":5,\"w\":1}\n{\"id\":2,\"v\":6,\"w\":2}\n").unwrap();
        }
        dir
    };
    let books = [
        book("right", &text(5), true),
        book("wrong", &text(7), true),
        book("no_data", &text(5), false),
        book("broken", "claim", false),
    ];
    let stats = export_corpus(&books, &top.join("out")).unwrap();
    assert_eq!((stats.autoformalization, stats.without_verdict, stats.without_sentence), (3, 1, 0), "{stats:?}");
    assert_eq!(stats.skipped.iter().map(|p| p.book.as_str()).collect::<Vec<_>>(), ["broken"]);
    assert!(stats.skipped[0].why.contains("broken") && stats.unchecked.is_empty(), "{stats:?}");

    let raw = fs::read_to_string(top.join("out/autoformalization.jsonl")).unwrap();
    let lines: Vec<serde_json::Value> = raw.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    let verdicts: Vec<_> = lines.iter().map(|l| (l["expected_verdict"].as_str(), l["verdict_from"].as_str())).collect();
    assert_eq!(verdicts, [(Some("true"), Some("data")), (Some("false"), Some("data")), (None, None)]);
    for l in &lines {
        assert_eq!(l["sentence_from"], "book");
        assert!(l["sentence"].as_str().unwrap().starts_with("Beta read ") && !l["sentence"].as_str().unwrap().contains('{'));
        let words = l["vocabulary"].as_str().unwrap();
        assert!(words.contains("measure reading") && words.contains("period y") && !words.contains("unused"), "{words}");
        // a line is enough to read its claim
        let files = vec![("v.psefo".into(), words.to_owned()), ("c.psefo".into(), l["completion"].as_str().unwrap().to_owned())];
        PsefoOracle.tree(files).unwrap();
    }
    let pairs = fs::read_to_string(top.join("out/alignment.jsonl")).unwrap();
    assert!(pairs.contains("swap_measure") && pairs.contains("perturb_value"));
    let _ = fs::remove_dir_all(&top);
}
