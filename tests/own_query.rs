//! A query that reads only its own dataset is a warning, never a refusal: it says nothing of where the rows came from.
use psefo::{
    MemoryRows, Row, Rows,
    book::{Frozen, book, check},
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
        Some("a".repeat(64))
    }
}
fn warned(sql: &str) -> bool {
    let row: Row = serde_json::from_str("{\"city\":1,\"loans\":6}").unwrap();
    let d = Data(MemoryRows(HashMap::from([("yearly".to_owned(), vec![row])])));
    let text = format!(
        "database \"lake\"\n  frozen_on 2026-12-31\n\ndataset \"yearly\"\n  source \"Library\"\n  database \"lake\"\n  rows 1\n  sha256 \"{}\"\n  sql\n    {sql}\n",
        "a".repeat(64)
    );
    let b = book(vec![("a.psefo".into(), text)], Some(&d), false).unwrap();
    check(&b, &d).unwrap().1.iter().any(|w| w.contains("reads only the dataset itself") && w.contains("yearly"))
}

#[test]
fn a_query_of_itself_is_seen() {
    for sql in [
        "select * from yearly",
        "SELECT city, loans FROM \"yearly\" -- from loans",
        "with yearly_2 as (select * from yearly) select * from yearly_2",
        "select * from (select * from yearly) where city <> 'from loans'",
    ] {
        assert!(warned(sql), "{sql}");
    }
}

#[test]
fn a_query_of_something_else_is_not() {
    for sql in [
        "select * from loans",
        "select * from lake.yearly",
        "select * from yearly, loans",
        "select * from yearly as y, loans l where y.city = l.city",
        "select * from yearly join loans using (city)",
        "select * from read_csv('yearly.csv')",
        "select 1 as city, 6 as loans",
    ] {
        assert!(!warned(sql), "{sql}");
    }
}
