//! New rows in a book, from end to end: what changed, what is computed from them, and the statements that moved.
use serde_json::{Value, json};
use std::{fs, path::PathBuf, process::Command};

const TEXT: &str = r#"book small
  written_in pt
  contains first
  title pt "Pequeno"

section first as method
  pt "Um"
  contains loans

dataset "yearly"
  source "Library"
  database "lake@2026-12-20"
  rows 3
  sha256 "@yearly"
  sql
    select city, year, loans from lake.loans

dataset "total"
  source "Library"
  rows 2
  sha256 "@total"
  reads "yearly" print "@yearly"
  sql
    select year, sum(loans) as loans from yearly group by year

dataset "other"
  source "Library"
  rows 1
  sha256 "@other"

universe cities
  from "yearly"
  key city
  size 2
  name pt "municípios"

measure loans
  from "yearly"
  value loans
  unit "livros"
  during each year
  name pt "empréstimos"

measure joined
  from "total"
  value loans
  unit "livros"
  during each year
  name pt "total"

psefo loans
  title pt "Empréstimos"

  claim last
    loans of city "a", year 2020
    is 4_799

  claim whole
    joined of year 2020
    is 5_000

  claim less
    loans of city "b", year 2020
    is < 300

  pt
    A cidade emprestou {last} livros em 2020. No total foram {whole}, e a outra, menos de {less}.
"#;
const YEARLY: [&str; 3] = [
    r#"{"city":"a","year":2019,"loans":10}"#,
    r#"{"city":"a","year":2020,"loans":4799}"#,
    r#"{"city":"b","year":2020,"loans":201}"#,
];
/// Adds the loans of each year: what a database would do with the query of "total".
const ADD: &str = r#"test "$PSEFO_READS" = yearly && grep -q 'group by year' && awk -F'[:,}]' '{s[$4]+=$6} END {for (y in s) printf "{\"year\":%s,\"loans\":%s}\n", y, s[y]}' yearly.jsonl | sort"#;

struct Book(PathBuf);
impl Drop for Book {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
impl Book {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("psefo-refresh-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("data")).unwrap();
        fs::create_dir_all(dir.join("new")).unwrap();
        let b = Self(dir);
        let total = "{\"year\":2019,\"loans\":10}\n{\"year\":2020,\"loans\":5000}\n";
        let yearly = YEARLY.map(|l| format!("{l}\n")).concat();
        let mut text = TEXT.to_owned();
        for (name, rows) in [("yearly", yearly.as_str()), ("total", total), ("other", "{\"x\":1}\n")] {
            b.write(&format!("data/{name}.jsonl"), rows);
            text = text.replace(&format!("@{name}"), &psefo::prints::sha256(rows.as_bytes()));
        }
        b.write("a.psefo", &text);
        assert_eq!(b.run("check a.psefo --data data", &[]).0, 0, "{}", b.run("check a.psefo --data data", &[]).1);
        b
    }
    fn write(&self, f: &str, text: &str) {
        fs::write(self.0.join(f), text).unwrap()
    }
    fn read(&self, f: &str) -> String {
        fs::read_to_string(self.0.join(f)).unwrap()
    }
    fn run(&self, args: &str, more: &[&str]) -> (i32, String) {
        let out =
            Command::new(env!("CARGO_BIN_EXE_psefo")).args(args.split(' ')).args(more).current_dir(&self.0).output().unwrap();
        let text = [out.stdout, out.stderr].map(|t| String::from_utf8(t).unwrap()).concat();
        (out.status.code().unwrap(), text)
    }
    fn fresh(&self, lines: &[&str]) {
        self.write("new/yearly.jsonl", &lines.join("\n"))
    }
}
/// "other" has no query, so nobody can read it again: it is left out on purpose.
const REFRESH: &str = "refresh a.psefo --data data --new new --database lake@2026-12-31 --skip other";
/// Answers "yearly", which reads the database, with the rows of `lake.jsonl`; any other, as `ADD`.
const LAKE: &str =
    r#"if [ "$PSEFO_DATASET" = yearly ]; then test -z "$PSEFO_READS" && grep -q lake.loans && cat "$LAKE"; else ADD; fi"#;

#[test]
fn the_same_rows_change_nothing() {
    let b = Book::new("same");
    // in another order, and a whole number written with decimals
    b.fresh(&[YEARLY[2], YEARLY[0], r#"{"loans":4799.0,"year":2020,"city":"a"}"#]);
    let before = b.read("a.psefo");
    let (code, out) = b.run(&format!("{REFRESH} --write"), &["--run", ADD]);
    assert!(code == 0 && out.contains("0 dataset(s) with new rows"), "{out}");
    assert_eq!(b.read("a.psefo"), before);
}

#[test]
fn a_mark_inside_a_text_of_the_query_hides_no_dataset() {
    let select = "select year, sum(loans) as loans from yearly";
    for (name, text) in [("bigquery", r"format('%\'.2f', 1)"), ("escape", r"'a_' like 'a\_' escape '\'")] {
        let b = Book::new(name);
        let read = b.read("a.psefo").lines().filter(|l| !l.starts_with("  reads ")).map(|l| format!("{l}\n")).collect::<String>();
        b.write("a.psefo", &read.replace(select, &format!("select year, sum(loans) as loans, {text} as said from yearly")));
        b.fresh(&[YEARLY[0], r#"{"city":"a","year":2020,"loans":4899}"#, YEARLY[2]]);
        let (code, out) = b.run(REFRESH, &[]);
        assert!(code == 1 && out.contains("total waits: computed from yearly"), "{name}: {out}");
    }
}

#[test]
fn what_is_computed_from_new_rows_waits_for_who_computes_it() {
    let b = Book::new("waits");
    b.fresh(&[YEARLY[0], r#"{"city":"a","year":2020,"loans":4899}"#, YEARLY[2]]);
    let before = (b.read("a.psefo"), b.read("data/yearly.jsonl"));
    let (code, out) = b.run(&format!("{REFRESH} --write"), &[]);
    assert!(code == 1 && out.contains("a · 2020 · loans: 4799 → 4899"), "{out}");
    assert!(out.contains("total waits: computed from yearly"), "{out}");
    assert_eq!((b.read("a.psefo"), b.read("data/yearly.jsonl")), before, "nothing is written of a book that is not whole");
}

#[test]
fn new_rows_are_computed_on_and_the_statements_take_their_values() {
    let b = Book::new("moved");
    b.fresh(&[YEARLY[0], r#"{"city":"a","year":2020,"loans":14899}"#, r#"{"city":"b","year":2020,"loans":301}"#]);
    let (code, out) = b.run(REFRESH, &["--run", ADD, "--json"]);
    assert_eq!(code, 1, "one statement is not true any more: {out}");
    let said: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(said["datasets"]["total"]["differences"], json!(["2020 · loans: 5000 → 15200"]));
    assert_eq!((&said["moved"]["last"]["before"], &said["moved"]["last"]["now"]), (&json!("4799"), &json!("14_899")));
    assert_eq!(said["moved"]["whole"]["sentences"], json!(["No total foram {whole}, e a outra, menos de {less}."]));
    assert_eq!(said["open"]["less"]["verdict"], "false");
    assert!(b.read("a.psefo").contains("is 4_799"), "nothing is written without --write");

    let (_, out) = b.run(&format!("{REFRESH} --write"), &["--run", ADD]);
    assert!(out.contains("whole: 5000 → 15_200") && out.contains("less is false now"), "{out}");
    let text = b.read("a.psefo");
    assert!(text.contains("is 14_899") && text.contains("is 15_200") && text.contains("is < 300"), "{text}");
    assert!(text.contains("database \"lake@2026-12-31\"") && b.read("data/yearly.jsonl").contains("14899"), "{text}");
    // the prints are the new ones: what is left is only the statement of a person
    let (code, out) = b.run("check a.psefo --data data", &[]);
    assert!(code == 1 && out.contains("2 true, 1 false"), "{out}");
    b.write("a.psefo", &text.replace("is < 300", "is < 400"));
    assert_eq!(b.run("check a.psefo --data data", &[]).0, 0);
}

#[test]
fn a_book_that_already_says_a_new_row_is_read() {
    let b = Book::new("ahead");
    b.fresh(&[YEARLY[0], YEARLY[1], r#"{"city":"c","year":2020,"loans":201}"#]);
    b.write("a.psefo", &b.read("a.psefo").replace("city \"b\"", "city \"c\""));
    let (code, out) = b.run(&format!("{REFRESH} --write"), &["--run", ADD]);
    assert!(code == 0 && out.contains("row gone: b · 2020") && out.contains("row new: c · 2020"), "{out}");
    assert_eq!(b.run("check a.psefo --data data", &[]).0, 0);
}

#[test]
fn rows_that_are_not_of_the_dataset_are_refused() {
    let b = Book::new("refused");
    b.fresh(&[r#"{"city":"a","year":2020}"#]);
    let (code, out) = b.run(REFRESH, &["--run", ADD]);
    assert!(code == 2 && out.contains("do not have loans"), "{out}");
    b.fresh(&[]);
    assert!(b.run(REFRESH, &[]).1.contains("there is no row"));
    b.fresh(&[YEARLY[0], r#"{"city":"a","year":2020,"loans":4899}"#, YEARLY[2]]);
    let (_, out) = b.run(REFRESH, &["--run", "echo no such table >&2; exit 3"]);
    assert!(out.contains("total waits: its query did not run: no such table"), "{out}");
    let (code, out) = b.run("refresh a.psefo --data data --new new", &["--run", ADD]);
    assert!(code == 2 && out.contains("say which, with --database"), "{out}");
    // kept as it was on purpose, its base is not the one it read
    let (code, out) = b.run(REFRESH, &["--skip", "total"]);
    assert!(code == 2 && out.contains("E405"), "{out}");
}

#[test]
#[cfg(feature = "parquet")]
fn a_book_in_parquet_stays_in_parquet_and_says_where_its_rows_came_from() {
    let b = Book::new("parquet");
    b.write("a.psefo", &b.read("a.psefo").lines().filter(|l| !l.starts_with("  reads")).collect::<Vec<_>>().join("\n"));
    let (code, out) = b.run("pack a.psefo --data data --write", &[]);
    assert_eq!(code, 0, "{out}");
    b.fresh(&[YEARLY[0], r#"{"city":"a","year":2020,"loans":4899}"#, YEARLY[2]]);
    let (code, out) = b.run(&format!("{REFRESH} --write"), &["--run", ADD]);
    assert_eq!(code, 0, "{out}");
    assert!(b.0.join("data/yearly.parquet").exists() && !b.0.join("data/yearly.jsonl").exists());
    assert_eq!(b.run("check a.psefo --data data", &[]).0, 0);
    let said: Value = serde_json::from_str(&b.run("sources a.psefo", &[]).1).unwrap();
    assert_eq!((&said["yearly"]["kept"], &said["yearly"]["database"]), (&json!("parquet"), &json!("lake@2026-12-31")));
}

#[test]
fn rows_are_compared_by_what_names_them() {
    let rows = |v: Value| -> Vec<psefo::Row> { serde_json::from_value(v).unwrap() };
    let d = |a, b| psefo::refresh::differences(&rows(a), &rows(b)).unwrap();
    // one more in ten million is a difference; what a computer loses when it adds is not
    assert_eq!(d(json!([{"k":"a","n":10_000_000}]), json!([{"k":"a","n":10_000_001}])), ["a · n: 10000000 → 10000001"]);
    assert!(d(json!([{"k":"a","n":0.3}]), json!([{"k":"a","n":0.300_000_000_000_000_04}])).is_empty());
    // no column names a row: the whole row does
    assert_eq!(
        d(json!([{"x":0.5},{"x":0.5},{"x":1.5}]), json!([{"x":1.5},{"x":0.5},{"x":2.5}])),
        ["row gone: 0.5", "row new: 2.5"]
    );
}

#[test]
fn a_column_the_query_gained_is_a_difference_and_is_kept() {
    let rows = |v: Value| -> Vec<psefo::Row> { serde_json::from_value(v).unwrap() };
    let d = |a, b| psefo::refresh::differences(&rows(a), &rows(b));
    assert_eq!(d(json!([{"k":"a","n":1}]), json!([{"k":"a","n":1,"m":2}])).unwrap(), ["column new: m"]);
    assert_eq!(d(json!([{"x":0.5},{"x":0.5}]), json!([{"x":0.5,"m":2},{"x":0.5,"m":3}])).unwrap(), ["column new: m"]);
    // a column without a value in any row says nothing, and a file may leave it out
    assert!(d(json!([{"k":"a"}]), json!([{"k":"a","m":null}])).unwrap().is_empty());
    assert!(d(json!([{"k":"a","n":1}]), json!([{"k":"a"}])).unwrap_err().contains("do not have n"));
}

#[test]
fn what_nobody_read_is_said_and_is_not_a_zero() {
    let b = Book::new("unread");
    let all = "refresh a.psefo --data data --new new --database lake@2026-12-31";
    // no row was brought: only "total" can be computed again, and it is the same
    let (code, out) = b.run(all, &["--run", ADD]);
    assert!(code == 1 && out.contains("yearly was not read: its query did not run"), "{out}");
    assert!(out.contains("other was not read: it has no query"), "{out}");
    assert!(out.contains("2 dataset(s) NOT READ, which may have changed: yearly, other"), "{out}");
    // without --run, what is computed is not known either
    b.fresh(&YEARLY);
    let (code, out) = b.run(all, &["--json"]);
    let said: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        (code, said["unread"].as_object().unwrap().keys().collect::<Vec<_>>()),
        (1, vec![&"total".to_owned(), &"other".to_owned()])
    );
    let (code, out) = b.run(REFRESH, &["--skip", "total"]);
    assert!(code == 0 && !out.contains("NOT READ"), "{out}");
}

#[test]
fn a_dataset_of_the_database_is_read_with_run() {
    let b = Book::new("lake");
    let lake = b.0.join("lake.jsonl").display().to_string();
    let run = LAKE.replace("ADD", ADD).replace("$LAKE", &lake);
    b.write("lake.jsonl", &YEARLY.join("\n"));
    let (code, out) = b.run(REFRESH, &["--run", &run]);
    assert!(code == 0 && out.contains("0 dataset(s) with new rows, 0 computed again"), "{out}");
    b.write("lake.jsonl", &[YEARLY[0], r#"{"city":"a","year":2020,"loans":4899}"#, YEARLY[2]].join("\n"));
    let (code, out) = b.run(&format!("{REFRESH} --write"), &["--run", &run]);
    assert!(code == 0 && out.contains("a · 2020 · loans: 4799 → 4899") && out.contains("whole: 5000 → 5100"), "{out}");
    assert!(out.contains("1 dataset(s) with new rows, 1 computed again"), "{out}");
    assert_eq!(b.run("check a.psefo --data data", &[]).0, 0);
}

#[test]
fn a_query_nobody_can_run_says_why() {
    let b = Book::new("nobody");
    let text = b.read("a.psefo");
    for (from, why) in [
        ("lake.loans join other using (x)", "its query reads the book and the database together"),
        ("yearly", "its query reads the dataset itself"),
        ("read_csv('loans.csv')", "its query reads a file or a function, not a table with a name"),
    ] {
        b.write("a.psefo", &text.replace("loans from lake.loans", &format!("loans from {from}")));
        let (code, out) = b.run(REFRESH, &["--run", ADD]);
        assert!(code == 1 && out.contains(&format!("yearly was not read: {why}")), "{out}");
    }
}
