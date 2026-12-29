//! Inline dataset rows: `columns` + `row` inside `dataset`, verified by `rows_sha256`, plus `psefo inline`.
use psefo::{
    Row, Verdict,
    book::{self, NoRows},
    format, parse_legacy, prints,
};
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

fn sample_dataset(print: &str) -> String {
    format!(
        r#"dataset "cities"
  source "Test"
  rows 3
  rows_sha256 "{print}"
  columns code name loans rate ok note
  row "01" "Alfa #1" 120 12.5 true empty
  row "02" "Beta" 300 -3.25 false "said \"hi\""
  row "03" "Gama" 80 0 true ["a",2]
"#
    )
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

#[test]
fn inline_dataset_roundtrips_and_evaluates_without_external_data() {
    let print = prints::rows(&sample_rows());
    let src = format!("{}\n{VOCAB_AND_CLAIMS}", sample_dataset(&print));

    // Single-file parse + lossless format roundtrip
    let p1 = parse_legacy(&src, &Default::default(), None);
    assert!(p1.problems.is_empty(), "problems: {:?}", p1.problems);
    let formatted = format(&p1.document, &p1.document.vocabulary(), None);
    let p2 = parse_legacy(&formatted, &Default::default(), None);
    assert!(p2.problems.is_empty(), "roundtrip problems: {:?}", p2.problems);
    assert_eq!(p1.document, p2.document);

    // Book evaluation, ask, record, recheck, and tree without external data
    let b = book::book_with_legacy_inline(
        vec![("dados.psefo".into(), sample_dataset(&print)), ("cap01.psefo".into(), VOCAB_AND_CLAIMS.into())],
        None,
        false,
    )
    .unwrap();
    assert!(b.has_inline_rows());

    let (answers, warnings) = book::check(&b, &NoRows).unwrap();
    assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
    assert_eq!(answers["beta.first"].verdict, Verdict::True);
    assert_eq!(answers["alfa.loans"].verdict, Verdict::True);

    let asked = book::ask(&b, &NoRows).unwrap();
    assert!(asked["who.first"].whole());
    assert!(asked["who.first"].claim.as_deref().unwrap().contains("Beta"));

    // Tree keeps `written`, published strips `written`, both valid against SCHEMA
    let tree = book::tree(&b).unwrap();
    assert!(tree["datasets"]["cities"]["written"]["rows"].as_array().unwrap().len() == 3);
    let pub_tree = book::published(tree.clone());
    assert!(pub_tree["datasets"]["cities"].get("written").is_none());

    let schema: serde_json::Value = serde_json::from_str(psefo::SCHEMA).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    assert!(validator.is_valid(&tree), "tree failed schema");
    assert!(validator.is_valid(&pub_tree), "published tree failed schema");
}

#[test]
fn inline_dataset_rejects_tampered_rows_and_bad_syntax() {
    let print = prints::rows(&sample_rows());
    // Tamper one cell: 300 -> 301 without updating rows_sha256
    let tampered = sample_dataset(&print).replace("300", "301");
    let b = book::book_with_legacy_inline(
        vec![("dados.psefo".into(), tampered), ("cap01.psefo".into(), VOCAB_AND_CLAIMS.into())],
        None,
        false,
    )
    .unwrap();
    let err = book::check(&b, &NoRows).unwrap_err();
    assert!(err.contains("E402"), "expected E402, got: {err}");

    // Wrong row count -> E402 at parse time
    let bad_count = sample_dataset(&print).replace("rows 3", "rows 2");
    let p = parse_legacy(&bad_count, &Default::default(), None);
    assert!(p.problems.iter().any(|x| x.code == "E402"), "{:?}", p.problems);

    // Wrong cell count on a row -> E003
    let bad_cells = sample_dataset(&print).replace("300 -3.25 false", "300 -3.25");
    let p = parse_legacy(&bad_cells, &Default::default(), None);
    assert!(p.problems.iter().any(|x| x.code == "E003"), "{:?}", p.problems);

    // sha256 instead of rows_sha256 -> E103
    let bad_sha = sample_dataset(&print).replace("rows_sha256", "sha256");
    let p = parse_legacy(&bad_sha, &Default::default(), None);
    assert!(p.problems.iter().any(|x| x.code == "E103"), "{:?}", p.problems);

    // Duplicate column -> E204
    let dup_col = sample_dataset(&print).replace("columns code name loans rate ok note", "columns code code loans rate ok note");
    let p = parse_legacy(&dup_col, &Default::default(), None);
    assert!(p.problems.iter().any(|x| x.code == "E204"), "{:?}", p.problems);
}

#[test]
fn cli_pack_moves_inline_to_parquet_and_check_runs_offline() {
    let tmp = std::env::temp_dir().join(format!("psefo-inline-test-{}", std::process::id()));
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

    // 1. Inline the .jsonl into dados.psefo
    let out = Command::new(bin)
        .args(["inline", dados.to_str().unwrap(), cap.to_str().unwrap(), "--data", data_dir.to_str().unwrap(), "--write"])
        .output()
        .unwrap();
    assert!(out.status.success(), "inline failed: {}", String::from_utf8_lossy(&out.stderr));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("inlined 1 dataset(s) (3 rows)"), "stdout={stdout}");

    // 2. Keep the folder for the Parquet migration; the old JSONL is removed by `pack`.

    // 3. Psefo 0.11 refuses legacy inline rows and `pack` migrates them to Parquet.
    let legacy = Command::new(bin).args(["check", dados.to_str().unwrap(), cap.to_str().unwrap()]).output().unwrap();
    assert!(!legacy.status.success());
    assert!(String::from_utf8_lossy(&legacy.stderr).contains("inline rows belong to Psefo/1"));

    let pack = Command::new(bin)
        .args(["pack", dados.to_str().unwrap(), cap.to_str().unwrap(), "--data", data_dir.to_str().unwrap(), "--write"])
        .output()
        .unwrap();
    assert!(pack.status.success(), "pack failed: {}", String::from_utf8_lossy(&pack.stderr));
    assert!(String::from_utf8_lossy(&pack.stdout).contains("packed 1 dataset(s) (3 rows) as Parquet"));
    assert!(!std::fs::read_to_string(&dados).unwrap().contains("  row "));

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

    // 4. `psefo fmt --write` preserves the Parquet declaration cleanly
    let fmt = Command::new(bin)
        .args(["fmt", dados.to_str().unwrap(), cap.to_str().unwrap(), "--data", data_dir.to_str().unwrap(), "--write"])
        .output()
        .unwrap();
    assert!(fmt.status.success(), "fmt failed: {}", String::from_utf8_lossy(&fmt.stderr));

    let _ = std::fs::remove_dir_all(&tmp);
}

#[cfg(feature = "parquet")]
#[test]
fn parquet_roundtrip_column_pruning_and_hybrid_cli() {
    let tmp = std::env::temp_dir().join(format!("psefo-parquet-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let data_dir = tmp.join("data");
    std::fs::create_dir_all(&data_dir).unwrap();

    // 1. Direct Zstd Parquet write + metadata + full read + column-pruned partial read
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

    // Partial read (column pruning): only `code` and `loans` are read from disk
    let partial = psefo::parquet::read_file(&pq_path, Some(&["code", "loans"])).unwrap();
    assert_eq!(partial.len(), 3);
    for r in &partial {
        assert_eq!(r.len(), 2);
        assert!(r.contains_key("code") && r.contains_key("loans"));
        assert!(!r.contains_key("name") && !r.contains_key("note"));
    }

    // 2. Hybrid CLI: small dataset (2 rows) inlined into .psefo, larger dataset (3 rows) exported to Zstd .parquet
    std::fs::remove_file(&pq_path).unwrap();
    let regions_rows = [row_obj(json!({"region": "N", "total": 10})), row_obj(json!({"region": "S", "total": 20}))];
    let regions_jsonl = regions_rows.iter().map(|r| serde_json::to_string(r).unwrap()).collect::<Vec<_>>().join("\n") + "\n";
    let cities_jsonl = rows.iter().map(|r| serde_json::to_string(r).unwrap()).collect::<Vec<_>>().join("\n") + "\n";
    std::fs::write(data_dir.join("regions.jsonl"), &regions_jsonl).unwrap();
    std::fs::write(data_dir.join("cities.jsonl"), &cities_jsonl).unwrap();

    let dados = tmp.join("dados.psefo");
    let cap = tmp.join("cap01.psefo");
    std::fs::write(
        &dados,
        format!(
            "dataset \"regions\"\n  source \"Test\"\n  rows 2\n  sha256 \"{}\"\n\ndataset \"cities\"\n  source \"Test\"\n  rows 3\n  sha256 \"{}\"\n",
            prints::sha256(regions_jsonl.as_bytes()),
            prints::sha256(cities_jsonl.as_bytes()),
        ),
    )
    .unwrap();
    std::fs::write(&cap, VOCAB_AND_CLAIMS).unwrap();

    let bin = env!("CARGO_BIN_EXE_psefo");
    let out = Command::new(bin)
        .args([
            "inline",
            dados.to_str().unwrap(),
            cap.to_str().unwrap(),
            "--data",
            data_dir.to_str().unwrap(),
            "--max-rows",
            "2",
            "--parquet",
            "--write",
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "hybrid inline failed: {}", String::from_utf8_lossy(&out.stderr));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("inlined 1 dataset(s) (2 rows), wrote 1 parquet file(s) (3 rows)"), "stdout={stdout}");
    assert!(data_dir.join("cities.parquet").exists());
    assert!(!data_dir.join("regions.parquet").exists());

    // Migrate the small inline dataset too: the whole book is Parquet-backed after this step.
    let pack = Command::new(bin)
        .args(["pack", dados.to_str().unwrap(), cap.to_str().unwrap(), "--data", data_dir.to_str().unwrap(), "--write"])
        .output()
        .unwrap();
    assert!(pack.status.success(), "pack failed: {}", String::from_utf8_lossy(&pack.stderr));

    // No JSONL files remain: only Parquet datasets and their declarations.
    assert!(!data_dir.join("regions.jsonl").exists());
    assert!(!data_dir.join("cities.jsonl").exists());

    let chk = Command::new(bin)
        .args(["check", dados.to_str().unwrap(), cap.to_str().unwrap(), "--data", data_dir.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(chk.status.success(), "hybrid check failed: {}", String::from_utf8_lossy(&chk.stderr));
    assert!(String::from_utf8_lossy(&chk.stdout).contains("2 true, 0 false, 0 unproven"));

    // Tamper one cell in cities.parquet -> must be rejected with E402
    let mut tampered = rows.clone();
    tampered[1].insert("loans".into(), json!(301));
    psefo::parquet::write_file(&data_dir.join("cities.parquet"), "cities", &tampered).unwrap();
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
