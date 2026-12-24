//! A table of a book reads its cells from the frozen rows: no number is typed in it.
use psefo::{
    MemoryRows, Row, Rows,
    book::{Frozen, book, check, tables, tree},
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
    let rows = [
        r#"{"city":1,"name":"Alfa","kind":"LARGE","loans":9100,"rate":6.85}"#,
        r#"{"city":2,"name":"Beta","kind":"SMALL","loans":120,"rate":11.5}"#,
        r#"{"city":3,"name":"Gama","kind":"SMALL","loans":4500,"rate":null}"#,
    ];
    let rows = rows.iter().map(|r| serde_json::from_str(r).unwrap()).collect();
    Data(MemoryRows(HashMap::from([("cities".to_owned(), rows)])))
}
const VOCAB: &str = "period y2022\n  covers 2022\n\nuniverse cities\n  from \"cities\"\n  key city\n  label name\n  size 3\n\nmeasure loans\n  from \"cities\"\n  value loans\n  unit \"books\"\n  during y2022\n\nmeasure rate\n  from \"cities\"\n  value rate\n  unit \"%\"\n  base \"people\"\n  during y2022\n  rounded 2\n";
const TABLE: &str = "psefo loans.table\n\n  table of top 2 cities by loans\n    pt \"As cidades que mais emprestam\"\n    en \"The cities that lend most\"\n    words name pt \"Cidade\" en \"City\"\n    words kind pt \"Porte\" en \"Size\"\n    column loans pt \"Livros por 1.000 habitantes\" en \"Books per 1,000 people\"\n    column rate pt \"Taxa\" en \"Rate\"\n    says \"LARGE\" pt \"Grande\" en \"Large\"\n    says \"SMALL\" pt \"Pequena\" en \"Small\"\n    note pt \"Sem Beta.\" en \"Without Beta.\"\n";

fn files(table: &str) -> Vec<(String, String)> {
    vec![("vocab.psefo".into(), VOCAB.into()), ("table.psefo".into(), table.into())]
}
fn rows(table: &str) -> Result<serde_json::Value, String> {
    let d = data();
    let b = book(files(table), Some(&d), false)?;
    tables(&b, &d).map(|t| serde_json::to_value(t).unwrap())
}

#[test]
fn a_table_reads_its_rows_in_order() {
    let t = rows(TABLE).unwrap();
    let t = &t["loans.table"][0];
    assert_eq!(t[0]["name"], "Alfa");
    assert_eq!(t[0]["cells"], serde_json::json!([{"words": "Alfa"}, {"words": "LARGE"}, {"number": "9100"}, {"number": "6.85"}]));
    assert_eq!(t[1]["name"], "Gama");
    assert!(t[1]["cells"][3]["missing"].is_string());
    assert_eq!(t.as_array().unwrap().len(), 2);
}

#[test]
fn the_check_says_which_cell_is_open() {
    let d = data();
    let b = book(files(TABLE), Some(&d), false).unwrap();
    let (_, warnings) = check(&b, &d).unwrap();
    assert!(
        warnings.iter().any(|w| w.contains("table 1 of psefo loans.table: 1 cell(s) without a value; the first is of Gama")),
        "{warnings:?}"
    );
}

#[test]
fn all_rows_come_in_the_order_of_the_data() {
    let t = rows(&TABLE.replace("top 2 cities by loans", "all cities where loans < 5000")).unwrap();
    let names: Vec<_> = t["loans.table"][0].as_array().unwrap().iter().map(|r| r["name"].as_str().unwrap().to_owned()).collect();
    assert_eq!(names, ["Beta", "Gama"]);
}

#[test]
fn the_tree_and_the_format_keep_the_table() {
    let b = book(files(TABLE), None, true).unwrap();
    let t = tree(&b).unwrap();
    let table = &t["psefos"]["loans.table"]["tables"][0];
    assert_eq!(table["titles"]["en"], "The cities that lend most");
    assert_eq!(table["columns"][2]["shows"]["measure"]["measure"], "loans");
    assert_eq!(table["says"]["SMALL"]["pt"], "Pequena");
    assert_eq!(psefo::format(&b.read[1].document, &b.vocabulary, None), TABLE);
    for t in ["bottom 1 cities by rate for city 1 to 2", "all cities except 1 where loans < 5000"] {
        let text = TABLE.replace("top 2 cities by loans", t);
        let once = book(files(&text), None, true).map(|b| psefo::format(&b.read[1].document, &b.vocabulary, None));
        if let Ok(once) = once {
            let again = book(files(&once), None, true).unwrap();
            assert_eq!(psefo::format(&again.read[1].document, &again.vocabulary, None), once);
        }
    }
}

#[test]
fn a_table_speaks_every_language_and_types_no_number() {
    let refused = |from: &str, to: &str, code: &str| {
        let e = rows(&TABLE.replace(from, to)).unwrap_err();
        assert!(e.contains(code), "{to}: {e}");
    };
    refused(" en \"Rate\"", "", "E301");
    refused(" en \"Small\"", "", "E301");
    refused("The cities that lend most", "The cities that lend 9100", "E305");
    refused("Without Beta.", "Without 120.", "E305");
    refused("column rate", "column rates", "E203");
    refused("words kind", "words size", "E403");
    refused("words kind", "wrods kind", "E002");
    refused("    en \"The cities that lend most\"\n", "", "E30");
}

#[test]
fn a_column_that_is_not_whole_says_its_decimals() {
    let vocab = VOCAB.replace("  rounded 2\n", "");
    let run = |table: &str| {
        let d = data();
        let b = book(vec![("v".into(), vocab.clone()), ("t".into(), table.into())], Some(&d), false).unwrap();
        tables(&b, &d).map(|t| serde_json::to_value(t).unwrap())
    };
    assert!(run(TABLE).unwrap_err().contains("say how many decimals"));
    let t = run(&TABLE.replace("column rate", "column rate decimals 1")).unwrap();
    assert_eq!(t["loans.table"][0][0]["cells"][3]["number"], "6.9");
}
