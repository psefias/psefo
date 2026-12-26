//! Rows kept outside the files: the block that says where they are, and the print that says which they are.
use psefo::{Row, book, prints};
use serde_json::{Value, json};
use std::io::Write;
use std::process::{Command, Output, Stdio};

const TEXT: &str = r#"book cities
  written_in en

source lake
  kind bigquery
  address "project.data.library"

dataset "loans"
  source "City libraries, yearly report"
  from lake
  rows 2
  rows_sha256 "PRINT"
  sql
    select id, city, loans from `{{lake}}`

period y2026
  covers 2026
  name en "2026"

universe cities
  from "loans"
  key id
  label city
  size 2
  name en "cities"

measure loans
  from "loans"
  value loans
  unit "loans"
  during y2026
  name en "books lent"

claim first
  "Beta" is 1st highest
  of 2 cities
  by loans
  without_ties
"#;

fn rows(v: Value) -> Vec<Row> {
    v.as_array().unwrap().iter().map(|r| r.as_object().unwrap().clone()).collect()
}
fn library() -> Vec<Row> {
    rows(json!([{ "id": 1, "city": "Alfa", "loans": 10 }, { "id": 2, "city": "Beta", "loans": 20 }]))
}
fn text() -> String {
    TEXT.replace("PRINT", &prints::rows(&library()))
}
fn check(name: &str, text: &str, brought: &str) -> Output {
    let file = std::env::temp_dir().join(format!("psefo-source-{}-{name}.psefo", std::process::id()));
    std::fs::write(&file, text).unwrap();
    let mut run = Command::new(env!("CARGO_BIN_EXE_psefo"))
        .args(["check", file.to_str().unwrap(), "--rows", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    run.stdin.take().unwrap().write_all(brought.as_bytes()).unwrap();
    let out = run.wait_with_output().unwrap();
    std::fs::remove_file(file).unwrap();
    out
}
fn lines(dataset: &str, rows: &[Row]) -> String {
    rows.iter().map(|r| json!({ "dataset": dataset, "row": r }).to_string() + "\n").collect()
}

#[test]
fn the_print_is_of_the_rows_and_not_of_how_they_are_written() {
    let other = rows(json!([{ "loans": 20.0, "city": "Beta", "id": 2, "note": null }, { "city": "Alfa", "id": 1, "loans": 10 }]));
    assert_eq!(prints::rows(&library()), prints::rows(&other));
    let twice = [library(), library()].concat();
    assert_ne!(prints::rows(&library()), prints::rows(&twice), "a row given twice counts twice");
    assert_ne!(prints::rows(&rows(json!([{ "id": 1 }]))), prints::rows(&rows(json!([{ "id": "1" }]))), "a text is not a number");
}

#[test]
fn rows_brought_from_a_source_are_checked() {
    let mut brought = library();
    brought.reverse();
    let out = check("whole", &text(), &lines("loans", &brought));
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn rows_that_changed_or_that_no_print_covers_are_refused() {
    let mut changed = library();
    changed[0].insert("loans".into(), json!(11));
    let mut with_unknown = lines("loans", &library());
    with_unknown.push_str(&lines("other", &library()));
    for (name, brought) in [("changed", lines("loans", &changed)), ("unknown", with_unknown)] {
        let out = check(name, &text(), &brought);
        let err = String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout);
        assert!(!out.status.success() && err.contains("E402"), "{name}: {err}");
    }
}

#[test]
fn the_query_names_the_address_once() {
    let b = book::book(vec![("a.psefo".into(), text())], None, true).unwrap();
    let all = book::sources(&b).unwrap();
    assert_eq!(all["loans"]["source"], json!({ "kind": "bigquery", "address": "project.data.library" }));
    assert!(all["loans"]["sql"].as_str().unwrap().contains("from `project.data.library`"));
}

#[test]
fn a_source_that_is_not_there_and_rows_without_a_print_are_refused() {
    let refused = |t: String| book::book(vec![("a.psefo".into(), t)], None, true).err().unwrap_or_default();
    assert!(refused(text().replace("from lake", "from sea")).contains("E203"));
    let old = text().replace("rows_sha256", "sha256");
    assert!(refused(old).contains("E103"));
}

#[test]
fn a_source_that_brought_nothing_is_said_before_any_name() {
    let out = check("nothing", &text(), "");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("E402: no rows came for \"loans\", which is kept in the source lake"), "{err}");
}
