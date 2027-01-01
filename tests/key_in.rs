//! A universe whose key has another name in the dataset of the measure: `key_in "loans" city`.
use psefo::{
    Evaluator, MemoryRows, Row, Verdict,
    book::{Book, book, tree},
};
use serde_json::{Value, json};
use std::collections::HashMap;

const DATA: &str = "dataset \"cities\"
  source \"City report\"
  rows 2
  sha256 \"0000000000000000000000000000000000000000000000000000000000000000\"

dataset \"loans\"
  source \"City report\"
  rows 2
  sha256 \"0000000000000000000000000000000000000000000000000000000000000000\"

period y2020
  covers 2020

universe cities
  from \"cities\"
  key id
  label name
  size 2
  key_in \"loans\" city

measure copies
  from \"loans\"
  value copies
  unit \"books\"
  during y2020

measure people
  from \"cities\"
  value people
  unit \"people\"
  during y2020
";
fn data() -> MemoryRows {
    let rows = |of: &[Value]| -> Vec<Row> { of.iter().map(|v| v.as_object().unwrap().clone()).collect() };
    MemoryRows(HashMap::from([
        (
            "cities".to_owned(),
            rows(&[json!({"id": 1, "name": "Alfa", "people": 7}), json!({"id": 2, "name": "Beta", "people": 9})]),
        ),
        ("loans".to_owned(), rows(&[json!({"city": 1, "copies": 10}), json!({"city": 2, "copies": 20})])),
    ]))
}
fn read(text: &str) -> Book {
    book(vec![("a.psefo".into(), text.to_owned())], Some(&data()), false).unwrap_or_else(|e| panic!("{text}: {e}"))
}
fn written(b: &Book) -> String {
    psefo::format(&b.read[0].document, &b.vocabulary, Some(&data()))
}
fn verdicts(b: &Book) -> Vec<Verdict> {
    let (rows, entries) = (data(), b.all.entries());
    let ev = Evaluator::new(&b.vocabulary, &entries, &rows);
    entries.values().map(|e| ev.evaluate(e).verdict).collect()
}

#[test]
fn a_name_is_looked_for_in_the_column_of_the_dataset_of_the_measure() {
    for of in ["city 1", "\"Alfa\" in cities", "key 1 in cities"] {
        let b = read(&format!("{DATA}\npsefo p\n  claim a\n    copies of {of}\n    is 10\n"));
        assert_eq!(verdicts(&b), [Verdict::True], "{of}");
        let once = written(&b);
        assert!(once.contains("copies of \"Alfa\" in cities"), "{once}");
        let again = read(&once);
        assert_eq!(written(&again), once);
        assert_eq!(tree(&again).unwrap(), tree(&b).unwrap());
        assert_eq!(verdicts(&again), [Verdict::True]);
    }
}
#[test]
fn the_dataset_of_the_universe_keeps_its_own_key() {
    let b = read(&format!("{DATA}\npsefo p\n  claim a\n    people of \"Beta\" in cities\n    is 9\n"));
    assert_eq!(verdicts(&b), [Verdict::True]);
    assert!(written(&b).contains("people of \"Beta\" in cities"));
}
#[test]
fn a_question_is_answered_over_that_column_too() {
    for (asked, said) in [("copies of \"Beta\" in cities\n  is ?", "20"), ("copies of each cities is ?", "Alfa")] {
        let b = read(&format!("{DATA}\nask a\n  {asked}\n"));
        let answer = &psefo::ask::answers(&b.all, &b.vocabulary, &data())["a"];
        assert!(answer.whole() && answer.said().contains(said), "{answer:?}");
    }
}
