#![cfg(feature = "source")]
use psefo::source::bigquery::{Api, BigQuery, Limits, query};
use psefo::source::{
    Reader, Readers, compare,
    live::{EXAMPLE, Live},
};
use psefo::{book, prints};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::rc::Rc;

/// A BigQuery of one table, which answers in two pages and counts the queries it ran.
struct Fake {
    statement: &'static str,
    dataset: &'static str,
    bytes: u64,
    fields: Value,
    rows: Vec<Vec<Value>>,
    ran: RefCell<Vec<String>>,
}
impl Fake {
    fn library() -> Self {
        Self {
            statement: "SELECT",
            dataset: "data",
            bytes: 1000,
            fields: json!([
                { "name": "id", "type": "INTEGER" }, { "name": "city", "type": "STRING" }, { "name": "loans", "type": "NUMERIC" }
            ]),
            rows: vec![vec![json!("1"), json!("Alfa"), json!("10")], vec![json!("2"), json!("Beta"), json!("20.0")]],
            ran: RefCell::default(),
        }
    }
    fn page(&self, i: usize) -> Value {
        let cells: Vec<Value> = self.rows[i].iter().map(|v| json!({ "v": v })).collect();
        let mut page = json!({
            "jobComplete": true, "jobReference": { "jobId": "j", "location": "US" }, "schema": { "fields": self.fields },
            "totalRows": self.rows.len().to_string(), "rows": [{ "f": cells }]
        });
        if i + 1 < self.rows.len() {
            page["pageToken"] = json!((i + 1).to_string())
        }
        page
    }
}
impl Api for Fake {
    fn post(&self, path: &str, body: &Value) -> Result<Value, String> {
        if path.ends_with("/jobs") {
            assert_eq!(body["configuration"]["dryRun"], true);
            return Ok(json!({ "statistics": { "query": {
                "statementType": self.statement, "totalBytesProcessed": self.bytes.to_string(),
                "referencedTables": [{ "projectId": "p", "datasetId": self.dataset, "tableId": "t" }]
            } } }));
        }
        assert_eq!(body["maximumBytesBilled"], "5000");
        self.ran.borrow_mut().push(body["query"].as_str().unwrap().to_owned());
        Ok(self.page(0))
    }
    fn get(&self, path: &str) -> Result<Value, String> {
        Ok(self.page(path.rsplit_once("pageToken=").unwrap().1.parse().unwrap()))
    }
}
fn limits() -> Limits {
    Limits { project: "p".into(), allowed: vec!["data".into()], max_bytes: 5000, max_rows: 10 }
}
fn readers(fake: &Rc<Fake>) -> Readers {
    Readers::from([("bigquery", Box::new(BigQuery { api: fake.clone(), limits: limits() }) as Box<dyn Reader>)])
}
fn text(print: &str, source: bool, winner: &str) -> String {
    let (block, from, sql) = if source {
        ("source lake\n  kind bigquery\n  address \"p.data.t\"\n\n", "  from lake\n", "  sql\n    select * from `{{lake}}`\n")
    } else {
        ("", "", "")
    };
    format!(
        "{block}dataset \"loans\"\n  source \"City libraries\"\n{from}  rows 2\n  rows_sha256 \"{print}\"\n{sql}
period y2026\n  covers 2026\n  name en \"2026\"\n
universe cities\n  from \"loans\"\n  key id\n  label city\n  size 2\n  name en \"cities\"\n
measure loans\n  from \"loans\"\n  value loans\n  unit \"loans\"\n  during y2026\n  name en \"books lent\"\n
claim first\n  \"{winner}\" is 1st highest\n  of 2 cities\n  by loans\n  without_ties\n"
    )
}
fn check(s: &Live, text: String) -> Result<Value, String> {
    s.check(vec![("a.psefo".into(), text)])
}

#[test]
fn every_page_is_read_and_the_cells_have_their_type() {
    let a = query(&Rc::new(Fake::library()), &limits(), "select 1").unwrap();
    assert_eq!(json!(a.rows), json!([{ "id": 1, "city": "Alfa", "loans": 10 }, { "id": 2, "city": "Beta", "loans": 20.0 }]));
    assert_eq!(a.print, prints::rows(&a.rows));
}

#[test]
fn what_is_not_a_cheap_select_of_an_allowed_dataset_never_runs() {
    let cases = [
        (Fake { statement: "DELETE", ..Fake::library() }, "only a SELECT"),
        (Fake { dataset: "secret", ..Fake::library() }, "p.secret, which is not allowed"),
        (Fake { bytes: 5001, ..Fake::library() }, "the limit is 5000"),
    ];
    for (fake, why) in cases {
        let fake = Rc::new(fake);
        let e = query(&fake, &limits(), "x").unwrap_err();
        assert!(e.contains(why), "{e}");
        assert!(fake.ran.borrow().is_empty(), "{why}: it ran");
    }
}

#[test]
fn a_cell_that_cannot_be_frozen_is_refused() {
    for (field, value, why) in [
        (json!({ "name": "x", "type": "TIMESTAMP" }), "1.7E9", "the query converts it"),
        (json!({ "name": "x", "type": "STRING", "mode": "REPEATED" }), "a", "one value a column"),
        (json!({ "name": "x", "type": "FLOAT" }), "NaN", "not a finite number"),
    ] {
        let fake = Rc::new(Fake { fields: json!([field]), rows: vec![vec![json!(value)]], ..Fake::library() });
        let e = query(&fake, &limits(), "x").unwrap_err();
        assert!(e.contains(why), "{e}");
    }
    let long = "12345678901234567890.5";
    let fake =
        Rc::new(Fake { fields: json!([{ "name": "x", "type": "NUMERIC" }]), rows: vec![vec![json!(long)]], ..Fake::library() });
    assert_eq!(query(&fake, &limits(), "x").unwrap().rows[0]["x"], long, "no digit is lost");
}

#[test]
fn an_agent_queries_and_checks_over_the_rows_that_were_kept() {
    let fake = Rc::new(Fake::library());
    let mut s = Live::new(readers(&fake));
    let q = s.query(&json!({ "sql": "select 1" })).unwrap();
    let print = q["rows_sha256"].as_str().unwrap();
    for (winner, ok) in [("Beta", true), ("Alfa", false)] {
        assert_eq!(check(&s, text(print, false, winner)).unwrap()["ok"], ok);
    }
    assert_eq!(fake.ran.borrow().len(), 1, "the rows were kept");
    assert!(check(&s, text(&"0".repeat(64), false, "Beta")).is_err(), "rows nobody read");
}

#[test]
fn a_declared_source_is_read_and_a_change_in_it_is_refused() {
    let fake = Rc::new(Fake::library());
    let print = query(&fake, &limits(), "x").unwrap().print;
    let s = Live::new(readers(&fake));
    assert_eq!(check(&s, text(&print, true, "Beta")).unwrap()["ok"], true);
    assert_eq!(fake.ran.borrow()[1].lines().last().unwrap(), "select * from `p.data.t`");
    let old = text(&"0".repeat(64), true, "Beta");
    assert!(check(&s, old.clone()).unwrap_err().contains("E402"));
    let b = book::book(vec![("a.psefo".into(), old)], None, true).unwrap();
    let c = compare(&readers(&fake), &b).unwrap();
    assert_eq!((&c["loans"]["same"], &c["loans"]["rows_sha256"]), (&json!(false), &json!(print)));
}

#[test]
fn the_example_the_agent_sees_is_true() {
    let fake = Rc::new(Fake {
        fields: json!([{ "name": "uf", "type": "STRING" }, { "name": "name", "type": "STRING" }, { "name": "total", "type": "INTEGER" }]),
        rows: vec![["AA", "Alfa", "30"], ["BB", "Beta", "20"], ["CC", "Gama", "10"]]
            .into_iter()
            .map(|r| r.into_iter().map(Value::from).collect())
            .collect(),
        ..Fake::library()
    });
    let print = query(&fake, &limits(), "x").unwrap().print;
    let mut s = Live::new(readers(&fake));
    s.query(&json!({ "sql": "x" })).unwrap();
    let text = EXAMPLE.replace("ROWS_SHA256", &print);
    assert_eq!(check(&s, text).unwrap()["summary"]["true"], 2);
}
