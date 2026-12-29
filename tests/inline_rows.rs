//! Parquet dataset storage, column pruning, tamper verification, and `psefo pack` migration from JSONL.
#![cfg(feature = "parquet")]
use psefo::{Row, prints};
use serde_json::json;
use std::process::Command;

fn row_obj(v: serde_json::Value) -> Row {
    v.as_object().unwrap().clone()
}

fn sample_rows() -> Vec<Row> {
    vec![
        row_obj(json!({"code": "01", "name": "Alfa #1", "loans": 120, "rate": 12.5, "ok": true, "note": null})),
        row_obj(json!({"code": "02", "name": "Beta", "loans": 300, "rate": -3.25, "ok": false, "note": "said \"hi\""})),
        row_obj(json!({"code": "03", "name": "Gama", "loans": 80, "rate": 0, "ok": true, "note": ["a", 2]})),
    ]
}

const VOCAB_AND_CLAIMS: &str = r#"period y2026
  covers 2026

universe cities
  from "cities"
  key code
  label name
  size 3

measure loans
  from "cities"
  value loans
  unit "books"
  during y2026

claim beta.first
  "Beta" is 1st highest
  of 3 cities
  by loans
  without_ties
  source "Test"

claim alfa.loans
  loans of "Alfa #1" in cities
  is 120
  source "Test"

ask who.first
  ? is 1st highest
  of 3 cities
  by loans
"#;

#[cfg(feature = "parquet")]
#[test]
fn cli_pack_converts_jsonl_to_parquet_and_verifies_offline() {
    let tmp = std::env::temp_dir().join(format!("psefo-pack-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let data_dir = tmp.join("data");
    std::fs::create_dir_all(&data_dir).unwrap();

    let jsonl = sample_rows().iter().map(|r| serde_json::to_string(r).unwrap()).collect::<Vec<_>>().join("\n") + "\n";
    let sha = prints::sha256(jsonl.as_bytes());
    std::fs::write(data_dir.join("cities.jsonl"), &jsonl).unwrap();

    let dados = tmp.join("dados.psefo");
    let cap = tmp.join("cap01.psefo");
    std::fs::write(&dados, format!("dataset \"cities\"\n  source \"Test\"\n  rows 3\n  sha256 \"{sha}\"\n")).unwrap();
    std::fs::write(&cap, VOCAB_AND_CLAIMS).unwrap();

    let bin = env!("CARGO_BIN_EXE_psefo");

    let pack = Command::new(bin)
        .args(["pack", dados.to_str().unwrap(), cap.to_str().unwrap(), "--data", data_dir.to_str().unwrap(), "--write"])
        .output()
        .unwrap();
    assert!(pack.status.success(), "pack failed: {}", String::from_utf8_lossy(&pack.stderr));
    assert!(String::from_utf8_lossy(&pack.stdout).contains("packed 1 dataset(s) (3 rows) as Parquet"));
    assert!(data_dir.join("cities.parquet").exists());
    assert!(!data_dir.join("cities.jsonl").exists());

    let chk = Command::new(bin)
        .args(["check", dados.to_str().unwrap(), cap.to_str().unwrap(), "--data", data_dir.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(chk.status.success(), "check failed: {}", String::from_utf8_lossy(&chk.stderr));
    assert!(String::from_utf8_lossy(&chk.stdout).contains("2 true, 0 false, 0 unproven"));

    let ask = Command::new(bin)
        .args(["ask", dados.to_str().unwrap(), cap.to_str().unwrap(), "--data", data_dir.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(ask.status.success(), "ask failed: {}", String::from_utf8_lossy(&ask.stderr));
    assert!(String::from_utf8_lossy(&ask.stdout).contains("Beta"));

    let fmt = Command::new(bin)
        .args(["fmt", dados.to_str().unwrap(), cap.to_str().unwrap(), "--data", data_dir.to_str().unwrap(), "--write"])
        .output()
        .unwrap();
    assert!(fmt.status.success(), "fmt failed: {}", String::from_utf8_lossy(&fmt.stderr));

    let _ = std::fs::remove_dir_all(&tmp);
}

#[cfg(feature = "parquet")]
#[test]
fn parquet_roundtrip_column_pruning_and_tamper_rejection() {
    let tmp = std::env::temp_dir().join(format!("psefo-parquet-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let data_dir = tmp.join("data");
    std::fs::create_dir_all(&data_dir).unwrap();

    let rows = sample_rows();
    let expected_sha = prints::rows(&rows);
    let pq_path = data_dir.join("cities.parquet");
    let written_sha = psefo::parquet::write_file(&pq_path, "cities", &rows).unwrap();
    assert_eq!(written_sha, expected_sha);

    let meta = psefo::parquet::read_meta(&pq_path).unwrap();
    assert_eq!(meta.num_rows, 3);
    assert_eq!(meta.dataset.as_deref(), Some("cities"));
    assert_eq!(meta.rows_sha256.as_deref(), Some(expected_sha.as_str()));
    assert_eq!(meta.columns, vec!["code", "name", "loans", "rate", "ok", "note"]);

    let back = psefo::parquet::read_file(&pq_path, None).unwrap();
    assert_eq!(prints::rows(&back), expected_sha);
    assert_eq!(back[2]["note"], json!(["a", 2]));

    let partial = psefo::parquet::read_file(&pq_path, Some(&["code", "loans"])).unwrap();
    assert_eq!(partial.len(), 3);
    for r in &partial {
        assert_eq!(r.len(), 2);
        assert!(r.contains_key("code") && r.contains_key("loans"));
        assert!(!r.contains_key("name") && !r.contains_key("note"));
    }

    let file_sha = prints::sha256(&std::fs::read(&pq_path).unwrap());
    let dados = tmp.join("dados.psefo");
    let cap = tmp.join("cap01.psefo");
    std::fs::write(
        &dados,
        format!("dataset \"cities\"\n  source \"Test\"\n  storage \"parquet\"\n  rows 3\n  sha256 \"{file_sha}\"\n"),
    )
    .unwrap();
    std::fs::write(&cap, VOCAB_AND_CLAIMS).unwrap();

    let bin = env!("CARGO_BIN_EXE_psefo");
    let chk = Command::new(bin)
        .args(["check", dados.to_str().unwrap(), cap.to_str().unwrap(), "--data", data_dir.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(chk.status.success(), "check failed: {}", String::from_utf8_lossy(&chk.stderr));
    assert!(String::from_utf8_lossy(&chk.stdout).contains("2 true, 0 false, 0 unproven"));

    // Tamper one cell in cities.parquet -> must be rejected with E402
    let mut tampered = rows.clone();
    tampered[1].insert("loans".into(), json!(301));
    psefo::parquet::write_file(&pq_path, "cities", &tampered).unwrap();
    let bad = Command::new(bin)
        .args(["check", dados.to_str().unwrap(), cap.to_str().unwrap(), "--data", data_dir.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("E402"), "stderr={}", String::from_utf8_lossy(&bad.stderr));

    let _ = std::fs::remove_dir_all(&tmp);
}

#[cfg(feature = "parquet")]
#[test]
fn parquet_column_pruning_keeps_table_words_columns() {
    let tmp = std::env::temp_dir().join(format!("psefo_pq_words_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let data_dir = tmp.join("data");
    std::fs::create_dir_all(&data_dir).unwrap();

    let rows = vec![
        row_obj(json!({"code": "01", "name": "Alfa", "loans": 120, "status": "ok"})),
        row_obj(json!({"code": "02", "name": "Beta", "loans": 300, "status": "pending"})),
    ];
    let pq_path = data_dir.join("cities.parquet");
    let _ = psefo::parquet::write_file(&pq_path, "cities", &rows).unwrap();
    let file_sha = prints::sha256(&std::fs::read(&pq_path).unwrap());

    let book_file = tmp.join("book.psefo");
    std::fs::write(
        &book_file,
        format!(
            r#"dataset "cities"
  source "Test"
  rows 2
  sha256 "{}"

period y2026
  covers 2026

universe cities
  from "cities"
  key code
  label name
  size 2

measure loans
  from "cities"
  value loans
  unit "books"
  during y2026

psefo panel
  claim c1
    loans of "Alfa" in cities
    is 120

  table of all cities
    pt "Cidades"
    words status pt "Situação"
    column loans pt "Livros"

  pt
    Alfa teve {{c1}} livros.
"#,
            file_sha
        ),
    )
    .unwrap();

    let bin = env!("CARGO_BIN_EXE_psefo");
    let chk =
        Command::new(bin).args(["check", book_file.to_str().unwrap(), "--data", data_dir.to_str().unwrap()]).output().unwrap();
    assert!(
        chk.status.success(),
        "table words column should be preserved by Parquet pruning: stderr={}",
        String::from_utf8_lossy(&chk.stderr)
    );
    assert!(String::from_utf8_lossy(&chk.stdout).contains("1 true, 0 false, 0 unproven"));
    let _ = std::fs::remove_dir_all(&tmp);
}
