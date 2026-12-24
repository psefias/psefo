//! The points of a figure are read from the frozen rows, as the claims are.
use psefo::{
    MemoryRows, Row, Rows,
    book::{Frozen, book, check, figures},
};
use serde_json::{Value, json};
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
const VOCAB: &str = "universe cities\n  from \"yearly\"\n  key city\n  size 2\n\nmeasure loans\n  from \"yearly\"\n  value loans\n  unit \"books\"\n  during each year\n\nmeasure share\n  from \"yearly\"\n  ratio loans / people\n  unit \"%\"\n  base \"people\"\n  during each year\n\n";
fn data() -> Data {
    let rows = [
        json!({"city": "Alfa", "kind": "A", "year": 2020, "loans": 10, "people": 30}),
        json!({"city": "Alfa", "kind": "A", "year": 2021, "loans": 12.5, "people": 50}),
        json!({"city": "Alfa", "kind": "A", "year": 2022, "loans": 14, "people": 50}),
        json!({"city": "Beta", "kind": "A", "year": 2021, "loans": null, "people": 50}),
        json!({"city": "Beta", "kind": "A", "year": 2022, "loans": 9, "people": 50}),
    ];
    let rows = rows.map(|r| serde_json::from_value(r).unwrap()).to_vec();
    Data(MemoryRows(HashMap::from([("yearly".to_owned(), rows)])))
}
fn read(figure: &str) -> Result<Value, String> {
    let d = data();
    let b = book(vec![("a.psefo".into(), format!("{VOCAB}psefo a\n\n  {figure}\n"))], Some(&d), false)?;
    figures(&b, &d).map(|f| serde_json::to_value(&f["a"][0]).unwrap())
}

#[test]
fn a_point_for_each_pair_of_words_in_the_order_of_the_data() {
    let points = read("figure shows loans by city over year from 2021 to 2022").unwrap();
    assert_eq!(points.as_array().unwrap().len(), 4);
    assert_eq!(points[0], json!({"by": "Alfa", "over": "2021", "value": {"number": "12.5"}}));
    assert_eq!(points[1], json!({"by": "Alfa", "over": "2022", "value": {"number": "14"}}));
    assert!(points[2]["value"]["missing"].is_string(), "{points}");
    assert_eq!(points[3], json!({"by": "Beta", "over": "2022", "value": {"number": "9"}}));
}

#[test]
fn a_figure_of_one_year_and_one_of_a_ratio() {
    let points = read("figure shows loans for year 2022 by city").unwrap();
    assert_eq!(points, json!([{"by": "Alfa", "value": {"number": "14"}}, {"by": "Beta", "value": {"number": "9"}}]));
    let points = read("figure shows share for year 2022 by city").unwrap();
    assert_eq!(points[0]["value"], json!({"number": "28"}));
}

#[test]
fn many_rows_in_one_point_are_not_one_number() {
    // three years of a city are three numbers: which one would the figure draw?
    let points = read("figure shows loans by city").unwrap();
    assert!(points[0]["value"]["missing"].is_string(), "{points}");
}

#[test]
fn a_figure_that_cannot_be_drawn_is_refused_and_the_check_warns() {
    let e = read("figure shows loans by town over year").unwrap_err();
    assert!(e.contains("E403: figure 1 of psefo a") && e.contains("no column \"town\""), "{e}");
    let e = read("figure shows loans by city over year from 1990 to 1991").unwrap_err();
    assert!(e.contains("no row"), "{e}");
    let d = data();
    let said = |figure: &str| {
        let b = book(vec![("a.psefo".into(), format!("{VOCAB}psefo a\n\n  {figure}\n"))], Some(&d), false).unwrap();
        check(&b, &d).unwrap().1.join("\n")
    };
    assert!(said("figure shows loans by town over year").contains("figure 1 of psefo a cannot be drawn"));
    let w = said("figure shows loans by city over year");
    assert!(w.contains("1 point(s) without a value; the first is of Beta, 2021"), "{w}");
}
