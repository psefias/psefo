//! `psefo-neural`: pure-Rust CLI for the 3 neuro-symbolic layers around Psefo.
use psefo::Verdict;
use psefo_neural::{
    alignment::AlignmentChecker,
    bench::evaluate_corpus,
    dataset::export_corpus,
    detector::ClaimDetector,
    nn::{BinaryMlp, TrainConfig},
    reward::{FrozenData, PsefoOracle},
};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

const HELP: &str = "psefo-neural: pure-Rust neuro-symbolic layers around Psefo

  psefo-neural detect PROSE_FILE [--model FILE]
      Layer 1: detect checkable claim spans in prose and report coverage.
  psefo-neural train-detector DATASET.jsonl --out MODEL.json [--epochs N]
      Layer 1: train a pure-Rust neural claim detector from labeled JSONL ({text, label}).
  psefo-neural reward CANDIDATE.psefo --vocab VOCAB.psefo [--data DIR] [--expected true|false]
      Layer 2: compute exact in-process RLVR reward breakdown (parse + type + eval + canonical).
  psefo-neural align --sentence TEXT --vocab VOCAB.psefo --claim CLAIM.psefo --id ID [--model FILE]
      Layer 3: check semantic alignment between prose and a formal Psefo claim.
  psefo-neural train-align ALIGNMENT.jsonl --out MODEL.json [--epochs N]
      Layer 3: train a pure-Rust neural alignment pair classifier from JSONL ({sentence, claim_psefo, label}).
  psefo-neural export BOOK_DIR... --out DIR
      Export autoformalization, alignment (+ hard negatives), and detection JSONL from Psefo books.
  psefo-neural eval [BOOK_DIR...]
      Evaluate Layer 1 (detection) and Layer 3 (alignment / anti-reward-hacking) Precision, Recall, and F1.";

fn flag_val(args: &[String], flag: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}

fn run(args: &[String]) -> Result<bool, String> {
    let cmd = args.first().map(String::as_str).unwrap_or_default();
    let rest = &args[1..];
    match cmd {
        "detect" => {
            let prose_path = rest.first().ok_or("detect requires PROSE_FILE")?;
            let text = fs::read_to_string(prose_path).map_err(|e| format!("{prose_path}: {e}"))?;
            let detector = match flag_val(rest, "--model") {
                Some(m) => ClaimDetector::with_model(BinaryMlp::load(Path::new(&m))?, 0.5),
                None => ClaimDetector::baseline(),
            };
            let audit = detector.audit(&text, None);
            let spans = detector.detect(&text);
            println!("{:#}", json!({ "audit": audit, "spans": spans }));
            Ok(true)
        }
        "train-detector" => {
            let ds_path = rest.first().ok_or("train-detector requires DATASET.jsonl")?;
            let out_path = flag_val(rest, "--out").ok_or("train-detector requires --out MODEL.json")?;
            let mut cfg = TrainConfig::default();
            if let Some(ep) = flag_val(rest, "--epochs") {
                cfg.epochs = ep.parse().map_err(|_| "--epochs must be an integer")?;
            }
            let raw = fs::read_to_string(ds_path).map_err(|e| format!("{ds_path}: {e}"))?;
            let mut samples = Vec::new();
            for (i, line) in raw.lines().enumerate() {
                if line.trim().is_empty() {
                    continue;
                }
                let row: Value = serde_json::from_str(line).map_err(|e| format!("{ds_path}:{}: {e}", i + 1))?;
                let text = row["text"].as_str().ok_or("missing text")?.to_owned();
                let label = row["label"].as_i64().map(|v| v != 0).or_else(|| row["label"].as_bool()).ok_or("missing label")?;
                samples.push((text, label));
            }
            let (det, metrics) = ClaimDetector::train(&samples, &cfg);
            det.model.as_ref().unwrap().save(Path::new(&out_path))?;
            println!("{:#}", json!({ "saved": out_path, "metrics": metrics }));
            Ok(true)
        }
        "reward" => {
            let cand_path = rest.first().ok_or("reward requires CANDIDATE.psefo")?;
            let vocab_path = flag_val(rest, "--vocab").ok_or("reward requires --vocab VOCAB.psefo")?;
            let cand = fs::read_to_string(cand_path).map_err(|e| format!("{cand_path}: {e}"))?;
            let vocab = fs::read_to_string(&vocab_path).map_err(|e| format!("{vocab_path}: {e}"))?;
            let data = flag_val(rest, "--data").map(|d| FrozenData::from_dir(Path::new(&d))).transpose()?;
            let expected = match flag_val(rest, "--expected").as_deref() {
                Some("false") => Verdict::False,
                _ => Verdict::True,
            };
            let bd = PsefoOracle.score(&cand, &vocab, data.as_ref(), expected);
            println!("{:#}", json!(bd));
            Ok(bd.total >= 1.0 || (data.is_none() && bd.parsed && bd.typed))
        }
        "align" => {
            let sentence = flag_val(rest, "--sentence").ok_or("align requires --sentence")?;
            let vocab_path = flag_val(rest, "--vocab").ok_or("align requires --vocab")?;
            let claim_path = flag_val(rest, "--claim").ok_or("align requires --claim")?;
            let cid = flag_val(rest, "--id").ok_or("align requires --id")?;
            let vocab = fs::read_to_string(&vocab_path).map_err(|e| format!("{vocab_path}: {e}"))?;
            let claim = fs::read_to_string(&claim_path).map_err(|e| format!("{claim_path}: {e}"))?;
            let tree = PsefoOracle.tree(vec![(vocab_path, vocab), (claim_path, claim.clone())])?;
            let entry = tree["numbers"].get(&cid).ok_or_else(|| format!("claim id \"{cid}\" not found"))?;
            let checker = match flag_val(rest, "--model") {
                Some(m) => AlignmentChecker::with_model(BinaryMlp::load(Path::new(&m))?, 0.5),
                None => AlignmentChecker::structural(),
            };
            let report = checker.check(&sentence, &claim, entry);
            println!("{:#}", json!(report));
            Ok(report.aligned)
        }
        "train-align" => {
            let ds_path = rest.first().ok_or("train-align requires ALIGNMENT.jsonl")?;
            let out_path = flag_val(rest, "--out").ok_or("train-align requires --out MODEL.json")?;
            let mut cfg = TrainConfig::default();
            if let Some(ep) = flag_val(rest, "--epochs") {
                cfg.epochs = ep.parse().map_err(|_| "--epochs must be an integer")?;
            }
            let raw = fs::read_to_string(ds_path).map_err(|e| format!("{ds_path}: {e}"))?;
            let mut samples = Vec::new();
            for (i, line) in raw.lines().enumerate() {
                if line.trim().is_empty() {
                    continue;
                }
                let row: Value = serde_json::from_str(line).map_err(|e| format!("{ds_path}:{}: {e}", i + 1))?;
                let s = row["sentence"].as_str().ok_or("missing sentence")?.to_owned();
                let c = row["claim_psefo"].as_str().ok_or("missing claim_psefo")?.to_owned();
                let y = row["label"].as_i64().map(|v| v != 0).or_else(|| row["label"].as_bool()).ok_or("missing label")?;
                samples.push((s, c, y));
            }
            let (checker, metrics) = AlignmentChecker::train(&samples, &cfg);
            checker.model.as_ref().unwrap().save(Path::new(&out_path))?;
            println!("{:#}", json!({ "saved": out_path, "metrics": metrics }));
            Ok(true)
        }
        "export" => {
            let out = flag_val(rest, "--out").ok_or("export requires --out DIR")?;
            let mut books = Vec::new();
            let mut skip = false;
            for a in rest {
                if skip {
                    skip = false;
                    continue;
                }
                if a == "--out" {
                    skip = true;
                    continue;
                }
                books.push(PathBuf::from(a));
            }
            if books.is_empty() {
                return Err("export requires at least one BOOK_DIR".into());
            }
            let stats = export_corpus(&books, Path::new(&out))?;
            println!("{:#}", json!(stats));
            Ok(true)
        }
        "eval" => {
            let books: Vec<PathBuf> = rest.iter().filter(|a| !a.starts_with("--")).map(PathBuf::from).collect();
            let report = evaluate_corpus(&books)?;
            println!("{:#}", json!(report));
            Ok(true)
        }
        _ => Err(HELP.into()),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| matches!(a.as_str(), "--help" | "-h" | "help")) {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    match run(&args) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(why) => {
            eprintln!("{why}");
            ExitCode::from(2)
        }
    }
}
