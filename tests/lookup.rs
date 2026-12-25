//! A table that its reader opens one row at a time: every row is read from the frozen data, and the book says which come first.
use psefo::{
    MemoryRows, Row, Rows,
    book::{Frozen, book, tables, tree},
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
        r#"{"city":"1","name":"Alfa","kind":"LARGE","loans":9100}"#,
        r#"{"city":"2","name":"Beta","kind":"SMALL","loans":120}"#,
        r#"{"city":"3","name":"Gama","kind":"SMALL","loans":4500}"#,
    ];
    let rows = rows.iter().map(|r| serde_json::from_str(r).unwrap()).collect();
    Data(MemoryRows(HashMap::from([("cities".to_owned(), rows)])))
}
const VOCAB: &str = "period y2022\n  covers 2022\n\nuniverse cities\n  from \"cities\"\n  key city\n  label name\n  size 3\n\nmeasure loans\n  from \"cities\"\n  value loans\n  unit \"books\"\n  during y2022\n";
const TABLE: &str = "psefo your_city\n\n  table of all cities as lookup first \"Gama\", \"Alfa\"\n    en \"In your city\"\n    column loans en \"Books lent\"\n    words kind en \"Size\"\n    says \"LARGE\" en \"Large\"\n    says \"SMALL\" en \"Small\"\n\n  en\n    Find your city.\n";

fn read(table: &str) -> Result<(serde_json::Value, serde_json::Value, String), String> {
    let d = data();
    let files = vec![("vocab.psefo".into(), VOCAB.into()), ("table.psefo".into(), table.into())];
    let b = book(files, Some(&d), false)?;
    let rows = serde_json::to_value(tables(&b, &d)?).unwrap();
    Ok((tree(&b)?, rows, psefo::format(&b.read[1].document, &b.vocabulary, Some(&d))))
}
fn refused(from: &str, to: &str, code: &str) {
    let e = read(&TABLE.replace(from, to)).unwrap_err();
    assert!(e.contains(code), "{to}: {e}");
}

#[test]
fn every_row_is_there_and_the_tree_says_which_come_first() {
    let (tree, rows, text) = read(TABLE).unwrap();
    assert_eq!(tree["psefos"]["your_city"]["tables"][0]["lookup"], serde_json::json!(["3", "1"]));
    let keys: Vec<_> = rows["your_city"][0].as_array().unwrap().iter().map(|r| r["key"].as_str().unwrap()).collect();
    assert_eq!(keys, ["1", "2", "3"]);
    assert_eq!(text, TABLE);
}

#[test]
fn the_first_places_are_optional() {
    let table = TABLE.replace(" first \"Gama\", \"Alfa\"", "");
    let (tree, _, text) = read(&table).unwrap();
    assert_eq!(tree["psefos"]["your_city"]["tables"][0]["lookup"], serde_json::json!([]));
    assert_eq!(text, table);
    let (tree, _, _) = read(&TABLE.replace(" as lookup first \"Gama\", \"Alfa\"", "")).unwrap();
    assert!(tree["psefos"]["your_city"]["tables"][0].get("lookup").is_none());
}

#[test]
fn a_place_that_is_not_in_the_table_is_refused() {
    refused("\"Gama\"", "\"Delta\"", "E211");
    refused("\"Gama\"", "key \"9\"", "E403");
    refused("all cities", "all cities except \"Gama\"", "E403");
    refused("\"Gama\", \"Alfa\"", "\"Gama\", \"Gama\"", "E204");
}

#[test]
fn a_lookup_is_whole_and_has_no_number_to_send_the_reader_to() {
    refused("all cities as lookup", "top 2 cities by loans as lookup", "E002");
    refused("as lookup", "as list", "E002");
    refused("Find your city.", "See {table your_city}.", "E303");
}
