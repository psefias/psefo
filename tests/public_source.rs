//! A dataset says its public source in every language, and the tables and figures that read it are credited from it.
use psefo::{
    MemoryRows, Row, Rows,
    book::{Frozen, book, check, tree},
    day::{long, span},
};
use std::collections::HashMap;

struct Data(MemoryRows);
impl Rows for Data {
    fn rows(&self, data: &str) -> &[Row] {
        self.0.rows(data)
    }
}
impl Frozen for Data {
    fn sha(&self, _: &str) -> Option<String> {
        None
    }
}
fn data() -> Data {
    let rows = |t: &[&str]| t.iter().map(|r| serde_json::from_str(r).unwrap()).collect();
    Data(MemoryRows(HashMap::from([
        ("cities".to_owned(), rows(&[r#"{"city":1,"name":"Alfa","year":2022,"loans":10}"#])),
        ("people".to_owned(), rows(&[r#"{"city":1,"people":5}"#])),
    ])))
}
const LOANS: &str = "  public\n    institution pt \"Bibliotecas\" en \"City libraries\"\n    survey pt \"Relatório anual\" en \"Yearly report\"\n    covers 2021 to 2022\n    table \"12\"\n";
const PEOPLE: &str =
    "  public\n    institution pt \"Instituto\" en \"Bureau\"\n    survey pt \"Censo\" en \"Census\"\n    covers 2022-08\n";
const PSEFO: &str = "psefo loans.table\n\n  figure shows loans by city\n    pt \"Empréstimos\"\n    en \"Loans\"\n\n  table of all cities\n    pt \"Por pessoa\"\n    en \"Per person\"\n    words name pt \"Cidade\" en \"City\"\n    column each pt \"Livros\" en \"Books\"\n";
fn files(loans: &str, people: &str, psefo: &str) -> Vec<(String, String)> {
    let sha = "a".repeat(64);
    let set = |name: &str, public: &str| {
        format!("dataset \"{name}\"\n  source \"frozen by hand\"\n  rows 1\n  sha256 \"{sha}\"\n{public}  note \"Once.\"\n\n")
    };
    let vocabulary = "period y2022\n  covers 2022\n\nuniverse cities\n  from \"cities\"\n  key city\n  label name\n  size 1\n\nmeasure loans\n  from \"cities\"\n  value loans\n  unit \"books\"\n  during y2022\n\nmeasure people\n  from \"people\"\n  value people\n  unit \"people\"\n  during y2022\n\nmeasure each\n  is loans / people\n  unit \"books per person\"\n";
    vec![("data.psefo".into(), set("cities", loans) + &set("people", people) + vocabulary), ("table.psefo".into(), psefo.into())]
}

#[test]
fn a_table_is_credited_to_every_dataset_it_reads() {
    let b = book(files(LOANS, PEOPLE, PSEFO), None, true).unwrap();
    let t = tree(&b).unwrap();
    let p = &t["psefos"]["loans.table"];
    // the measure of the column is derived from two datasets
    assert_eq!(
        p["tables"][0]["source"],
        serde_json::json!({
            "pt": "Bibliotecas, Relatório anual, 2021–2022, tabela 12; Instituto, Censo, agosto de 2022",
            "en": "City libraries, Yearly report, 2021–2022, table 12; Bureau, Census, August 2022"
        })
    );
    assert_eq!(p["figures"][0]["source"]["en"], "City libraries, Yearly report, 2021–2022, table 12");
    assert_eq!(p["figures"][0]["measure"], "loans");
    assert_eq!(t["datasets"]["cities"]["public"][0]["table"], "12");
}

#[test]
fn one_source_is_said_once_and_a_dataset_may_have_two() {
    let t = tree(&book(files(&format!("{LOANS}{PEOPLE}"), PEOPLE, PSEFO), None, true).unwrap()).unwrap();
    let said = t["psefos"]["loans.table"]["tables"][0]["source"]["en"].as_str().unwrap().to_owned();
    assert_eq!(said.matches("Bureau").count(), 1, "{said}");
    assert!(said.contains("City libraries"));
}

#[test]
fn a_missing_source_is_said_and_a_missing_language_is_refused() {
    let d = data();
    let b = book(files(LOANS, "", PSEFO), Some(&d), false).unwrap();
    let (_, warnings) = check(&b, &d).unwrap();
    assert!(
        warnings.iter().any(|w| w.contains("table 1 of psefo loans.table") && w.contains("\"people\" has no public source")),
        "{warnings:?}"
    );
    assert!(!warnings.iter().any(|w| w.contains("figure 1") && w.contains("no public source")), "{warnings:?}");
    let t = tree(&b).unwrap();
    assert!(t["psefos"]["loans.table"]["tables"][0].get("source").is_none(), "half a source is not a source");

    let only_pt = PEOPLE.replace(" en \"Bureau\"", "").replace(" en \"Census\"", "");
    let e = book(files(LOANS, &only_pt, PSEFO), None, true).err().unwrap();
    assert!(e.contains("E301") && e.contains("\"people\"") && e.contains("\"en\""), "{e}");
}

#[test]
fn a_public_source_is_whole_and_shows_no_file() {
    let refused = |from: &str, to: &str, code: &str| {
        let e = book(files(&LOANS.replace(from, to), PEOPLE, PSEFO), None, true).err().unwrap_or_default();
        assert!(e.contains(code), "{to}: {e}");
    };
    refused(" en \"Yearly report\"", "", "E301");
    refused("    covers 2021 to 2022\n", "", "E002");
    refused("Yearly report", "loans_by_city", "E003");
    refused("Yearly report", "report (loans.jsonl)", "E003");
    refused("Yearly report", "", "E003");
    refused("2021 to 2022", "2022 to 2021", "E003");
    let note = format!("{PSEFO}    note pt \"Ver ufs_receita.\" en \"See the report.\"\n");
    assert!(book(files(LOANS, PEOPLE, &note), None, true).err().unwrap().contains("E003"));
}

#[test]
fn the_format_keeps_it() {
    let b = book(files(LOANS, PEOPLE, PSEFO), None, true).unwrap();
    let once = psefo::format(&b.read[0].document, &b.vocabulary, None);
    assert!(once.contains(LOANS) && once.contains(PEOPLE), "{once}");
}

#[test]
fn a_day_a_month_and_a_year_are_said_in_each_language() {
    let all = |d: &str| psefo::day::LANGUAGES.map(|l| long(d, l).unwrap());
    assert_eq!(
        all("2026-11-18"),
        ["18 de novembro de 2026", "November 18, 2026", "18 de noviembre de 2026", "18 novembre 2026", "18. November 2026"]
    );
    assert_eq!(
        all("2026-01-01"),
        ["1º de janeiro de 2026", "January 1, 2026", "1 de enero de 2026", "1er janvier 2026", "1. Januar 2026"]
    );
    assert_eq!(all("2026-03"), ["março de 2026", "March 2026", "marzo de 2026", "mars 2026", "März 2026"]);
    assert_eq!(all("2026"), ["2026"; 5]);
    assert!(long("2026-02-30", "pt").is_err() && long("2026-13", "pt").is_err() && long("2026", "it").is_err());
    assert_eq!(span("2021/2022", "pt").unwrap(), "2021–2022");
    assert_eq!(span("2021-05/2022-06", "de").unwrap(), "Mai 2021 bis Juni 2022");
}
