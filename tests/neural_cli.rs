//! End-to-end CLI tests covering all 6 subcommands of `psefo-neural`.
#![cfg(feature = "neural")]
use serde_json::Value;
use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};

static CLI_COUNTER: AtomicUsize = AtomicUsize::new(0);

fn tmp_dir(tag: &str) -> PathBuf {
    let n = CLI_COUNTER.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("psefo-neural-cli-{tag}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn bin() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_psefo"));
    c.arg("neural");
    c
}

const VOCAB: &str = r#"book library
  written_in en

period y2026
  covers 2026
  name en "2026"

universe cities
  from "loans"
  key id
  label city
  size 2
  name en "cities"

measure reading
  from "loans"
  ratio readers / people
  unit "%"
  base "people of the city"
  during y2026
  name en "people who borrowed a book"
"#;

const CLAIM: &str = "claim beta.share\n  reading of \"Beta\" in cities\n  is 62.0%\n";
const LOANS: &str = "{\"id\":1,\"city\":\"Alfa\",\"people\":1000,\"readers\":500}\n{\"id\":2,\"city\":\"Beta\",\"people\":1000,\"readers\":620}\n";

#[test]
fn cli_all_six_subcommands_and_help() {
    let dir = tmp_dir("all6");
    let book_dir = dir.join("book");
    fs::create_dir_all(book_dir.join("data")).unwrap();
    let vocab_path = book_dir.join("book.psefo");
    let claim_path = book_dir.join("chapter.psefo");
    let prose_path = dir.join("prose.md");
    let out_ds = dir.join("dataset");
    let det_model = dir.join("det.json");
    let align_model = dir.join("align.json");

    fs::write(&vocab_path, VOCAB).unwrap();
    fs::write(&claim_path, format!("{CLAIM}\npsefo p\n  claim alfa.share\n    reading of \"Alfa\" in cities\n    is 50.0%\n  en\n    Alfa reached {{alfa.share}}.\n\n    Libraries welcome everyone.\n")).unwrap();
    fs::write(book_dir.join("data/loans.jsonl"), LOANS).unwrap();
    fs::write(&prose_path, "In Beta, 62.0% borrowed a book.{beta.share}\nLibraries welcome everyone.\n").unwrap();

    // 0. --help
    let help = bin().arg("--help").output().unwrap();
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("psefo neural"));

    // 1. export
    let exp = bin().args(["export", book_dir.to_str().unwrap(), "--out", out_ds.to_str().unwrap()]).output().unwrap();
    assert!(exp.status.success(), "stderr={}", String::from_utf8_lossy(&exp.stderr));
    let exp_v: Value = serde_json::from_slice(&exp.stdout).unwrap();
    assert_eq!(exp_v["autoformalization"], 2);

    // 2. train-detector
    let tr_det = bin()
        .args([
            "train-detector",
            out_ds.join("detection.jsonl").to_str().unwrap(),
            "--out",
            det_model.to_str().unwrap(),
            "--epochs",
            "15",
        ])
        .output()
        .unwrap();
    assert!(tr_det.status.success(), "stderr={}", String::from_utf8_lossy(&tr_det.stderr));
    assert!(det_model.exists());

    // 3. detect (baseline + trained model)
    let det1 = bin().args(["detect", prose_path.to_str().unwrap()]).output().unwrap();
    assert!(det1.status.success(), "stderr={}", String::from_utf8_lossy(&det1.stderr));
    let det1_v: Value = serde_json::from_slice(&det1.stdout).unwrap();
    assert_eq!(det1_v["audit"]["covered_sentences"], 1);
    let det2 = bin().args(["detect", prose_path.to_str().unwrap(), "--model", det_model.to_str().unwrap()]).output().unwrap();
    assert!(det2.status.success(), "stderr={}", String::from_utf8_lossy(&det2.stderr));

    // 4. reward
    let rew = bin()
        .args([
            "reward",
            claim_path.to_str().unwrap(),
            "--vocab",
            vocab_path.to_str().unwrap(),
            "--data",
            book_dir.join("data").to_str().unwrap(),
            "--expected",
            "true",
        ])
        .output()
        .unwrap();
    assert!(rew.status.success(), "stderr={}", String::from_utf8_lossy(&rew.stderr));
    let rew_v: Value = serde_json::from_slice(&rew.stdout).unwrap();
    assert!(rew_v["total"].as_f64().unwrap() >= 1.0);

    // 5. train-align
    let tr_al = bin()
        .args([
            "train-align",
            out_ds.join("alignment.jsonl").to_str().unwrap(),
            "--out",
            align_model.to_str().unwrap(),
            "--epochs",
            "15",
        ])
        .output()
        .unwrap();
    assert!(tr_al.status.success(), "stderr={}", String::from_utf8_lossy(&tr_al.stderr));
    assert!(align_model.exists());

    // 6. align (structural + trained model)
    let single_claim = dir.join("single.psefo");
    fs::write(&single_claim, CLAIM).unwrap();
    let al = bin()
        .args([
            "align",
            "--sentence",
            "In Beta, 62.0% borrowed a book.",
            "--vocab",
            vocab_path.to_str().unwrap(),
            "--claim",
            single_claim.to_str().unwrap(),
            "--id",
            "beta.share",
        ])
        .output()
        .unwrap();
    assert!(al.status.success(), "stderr={}", String::from_utf8_lossy(&al.stderr));
    let al_v: Value = serde_json::from_slice(&al.stdout).unwrap();
    assert_eq!(al_v["aligned"], true);

    // Error exit code 2 on unknown command
    let bad = bin().arg("unknown-cmd").output().unwrap();
    assert_eq!(bad.status.code(), Some(2));

    let _ = fs::remove_dir_all(&dir);
}
