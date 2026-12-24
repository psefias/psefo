//! A dataset states a total that somebody else published. Rows that do not add up to it are refused before any claim.
use psefo::{
    MemoryRows, Row, Rows, Verdict,
    book::{Frozen, book, check, recheck, record, tables, tree},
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
const GOOD: [&str; 4] = [
    r#"{"city":1,"year":2022,"people":1000,"area":0.1}"#,
    r#"{"city":2,"year":2022,"people":500,"area":0.2}"#,
    r#"{"city":1,"year":2010,"people":900,"area":0.1}"#,
    r#"{"city":3,"year":2022,"people":null,"area":0.3}"#,
];
fn data(rows: &[&str]) -> Data {
    let cities = rows.iter().map(|r| serde_json::from_str(r).unwrap()).collect();
    let loans = vec![serde_json::from_str(r#"{"city":1,"rate":12}"#).unwrap()];
    Data(MemoryRows(HashMap::from([("cities".to_owned(), cities), ("loans".to_owned(), loans)])))
}
/// The claim reads "loans", which has no people in it: the wrong total is of another table of the same book.
fn text(controls: &str) -> String {
    let sha = "a".repeat(64);
    format!(
        "dataset \"cities\"\n  source \"Library survey\"\n  rows 4\n  sha256 \"{sha}\"\n{controls}  note \"Frozen once.\"\n\nperiod y2022\n  covers 2022\n\nuniverse libraries\n  from \"loans\"\n  key city\n  size 1\n\nmeasure rate\n  from \"loans\"\n  value rate\n  unit \"books\"\n  during y2022\n\nclaim rate.one\n  rate of key 1 in libraries\n  is 12\n"
    )
}
/// The remarks of a check that refuses nothing.
fn said(controls: &str, rows: &[&str]) -> Vec<String> {
    let d = data(rows);
    let b = book(vec![("a.psefo".into(), text(controls))], Some(&d), false).unwrap();
    check(&b, &d).unwrap().1
}
const CONTROL: &str = "  control total people for year 2022 is 1500\n    source \"Census 2022\" link \"https://example.org/census\" accessed 2026-12-24\n";

fn run(controls: &str, rows: &[&str]) -> Result<Verdict, String> {
    let d = data(rows);
    let b = book(vec![("a.psefo".into(), text(controls))], Some(&d), false)?;
    check(&b, &d).map(|(answers, _)| answers["rate.one"].verdict)
}

#[test]
fn rows_that_add_up_are_read() {
    assert_eq!(run(CONTROL, &GOOD), Ok(Verdict::True));
    // decimals are added exactly: 0.1 + 0.2 + 0.3 is 0.6
    let area = "  control total area for year 2022 is 0.6\n    source \"Land office\"\n";
    assert_eq!(run(area, &GOOD), Ok(Verdict::True));
}

#[test]
fn a_wrong_total_refuses_the_whole_book() {
    let wrong = GOOD.map(|r| r.replace("500", "620"));
    let wrong = wrong.each_ref().map(String::as_str);
    assert_eq!(run("", &wrong), Ok(Verdict::True), "without a control nobody sees it");
    let e = run(CONTROL, &wrong).unwrap_err();
    for part in ["E404", "\"cities\"", "people for year 2022", "1620", "1500", "120 more", "Census 2022"] {
        assert!(e.contains(part), "{part}: {e}");
    }
    let less = GOOD.map(|r| r.replace("500", "480"));
    assert!(run(CONTROL, &less.each_ref().map(String::as_str)).unwrap_err().contains("20 less"));

    let d = data(&wrong);
    let b = book(vec![("a.psefo".into(), text(CONTROL))], Some(&d), false).unwrap();
    assert!(tables(&b, &d).unwrap_err().contains("E404"));
    assert!(recheck(&b, &d).unwrap_err().contains("E404"));
    assert!(record(&b, &d, "2026-12-24T12:00:00Z").err().unwrap().contains("E404"));
}

#[test]
fn every_wrong_total_is_said() {
    let e = run(
        "  control total people for year 2022 is 1\n    source \"A\"\n  control total people for year 2010 is 2\n    source \"B\"\n",
        &GOOD,
    )
    .unwrap_err();
    assert_eq!(e.matches("E404").count(), 2, "{e}");
}

#[test]
fn a_total_that_cannot_be_made_is_refused() {
    let refused = |control: &str, rows: &[&str], why: &str| {
        let e = run(control, rows).unwrap_err();
        assert!(e.contains("E404") && e.contains(why), "{why}: {e}");
    };
    refused(&CONTROL.replace("people", "persons"), &GOOD, "no number");
    refused(&CONTROL.replace("2022 is", "1991 is"), &GOOD, "no row");
    refused(CONTROL, &[], "no row");
    refused(CONTROL, &[GOOD[0], r#"{"city":2,"year":2022,"people":"many"}"#], "not a number");
}

#[test]
fn a_control_says_its_number_and_its_source_once() {
    let refused = |control: &str, code: &str| {
        let e = run(control, &GOOD).unwrap_err();
        assert!(e.contains(code), "{control}: {e}");
    };
    refused("  control total people is 1500\n", "E103");
    refused("  control people is 1500\n    source \"Census\"\n", "E002");
    refused("  control total people 1500\n    source \"Census\"\n", "E002");
    refused(&CONTROL.repeat(2), "E204");
    refused(&CONTROL.replace("1500", "0.12345678901234567890123"), "E401");
}

#[test]
fn the_format_and_the_tree_keep_it() {
    let source = text(&CONTROL.replace("1500", "203080756"));
    let b = book(vec![("a.psefo".into(), source)], None, true).unwrap();
    let once = psefo::format(&b.read[0].document, &b.vocabulary, None);
    assert!(once.contains(
        "  control total people for year 2022 is 203_080_756\n    source \"Census 2022\" link \"https://example.org/census\" accessed 2026-12-24\n"
    ), "{once}");
    let again = book(vec![("a.psefo".into(), once.clone())], None, true).unwrap();
    assert_eq!(psefo::format(&again.read[0].document, &again.vocabulary, None), once);
    assert_eq!(
        tree(&b).unwrap()["datasets"]["cities"]["controls"],
        serde_json::json!([{ "column": "people", "only": { "year": 2022 }, "is": 203080756, "source": "Census 2022", "link": "https://example.org/census", "accessed": "2026-12-24" }])
    );
    // a dataset without a control keeps the tree it had
    let plain = book(vec![("a.psefo".into(), text(""))], None, true).unwrap();
    assert!(tree(&plain).unwrap()["datasets"]["cities"].get("controls").is_none());
}

const NEAR: &str =
    "  control total people for year 2022 is 1460 within 3% because \"the source was revised\"\n    source \"Census 2022\"\n";

#[test]
fn a_declared_tolerance_lets_a_small_difference_pass_and_says_it() {
    // 1500 is 40 more than 1460, and 3% of it is 43.8
    assert_eq!(run(NEAR, &GOOD), Ok(Verdict::True));
    let w = said(NEAR, &GOOD);
    assert!(w.iter().any(|w| w.contains("40 more") && w.contains("the source was revised")), "{w:?}");
    assert!(said(CONTROL, &GOOD).is_empty());
    let e = run(&NEAR.replace("3%", "2%"), &GOOD).unwrap_err();
    assert!(e.contains("E404") && e.contains("outside the 2% declared"), "{e}");
    // without %, it is in the unit of the column, and its edge is inside
    assert_eq!(run(&NEAR.replace("3%", "40"), &GOOD), Ok(Verdict::True));
    assert!(run(&NEAR.replace("3%", "39"), &GOOD).is_err());
}

#[test]
fn a_tolerance_says_why() {
    let refused = |to: &str, code: &str| {
        let e = run(&NEAR.replace("within 3% because \"the source was revised\"", to), &GOOD).unwrap_err();
        assert!(e.contains(code), "{to}: {e}");
    };
    refused("within 3%", "E103");
    refused("within 3% because \"\"", "E103");
    refused("within 0 because \"x\"", "E205");
    refused("within 100% because \"x\"", "E205");
}

const EVERY: &str = "  control every people for year 2022 > 0 and <= 1000\n    source \"Rule of the programme\"\n";

#[test]
fn a_limit_of_every_row_refuses_the_book() {
    assert_eq!(run(EVERY, &GOOD), Ok(Verdict::True));
    let e = run(&EVERY.replace("1000", "900"), &GOOD).unwrap_err();
    for part in ["E404", "1 row(s)", "row 1 (city 1)", "1000", "<= 900", "Rule of the programme"] {
        assert!(e.contains(part), "{part}: {e}");
    }
    let e = run(&EVERY.replace("> 0", "> 1000").replace("1000\n", "5000\n"), &GOOD).unwrap_err();
    assert!(e.contains("2 row(s)"), "{e}");
    assert!(run(&EVERY.replace("2022", "1991"), &GOOD).unwrap_err().contains("no row"));
}

#[test]
fn a_limit_is_a_limit() {
    let refused = |to: &str, code: &str| {
        let e = run(&EVERY.replace("> 0 and <= 1000", to), &GOOD).unwrap_err();
        assert!(e.contains(code), "{to}: {e}");
    };
    refused("", "E103");
    refused("> 10 and < 5", "E205");
    refused("> 1 and > 2", "E204");
    refused("is 5", "E103");
    refused("<= 5 within 3%", "E103");
    assert!(run(&EVERY.repeat(2), &GOOD).unwrap_err().contains("E204"));
    // a total and a limit of one column are two controls
    assert_eq!(run(&format!("{CONTROL}{EVERY}"), &GOOD), Ok(Verdict::True));
}

#[test]
fn the_format_and_the_tree_keep_tolerances_and_limits() {
    let both = format!("{}{EVERY}", NEAR.replace("1460", "1_460_000"));
    let b = book(vec![("a.psefo".into(), text(&both))], None, true).unwrap();
    assert!(psefo::format(&b.read[0].document, &b.vocabulary, None).contains(&both));
    let t = tree(&b).unwrap();
    let c = &t["datasets"]["cities"]["controls"];
    assert_eq!(c[0]["within"], serde_json::json!({ "value": 3, "percent": true, "because": "the source was revised" }));
    assert_eq!(c[1]["every"], serde_json::json!({ "gt": 0, "lte": 1000 }));
    let again: psefo::model::Dataset = serde_json::from_value(t["datasets"]["cities"].clone()).unwrap();
    assert_eq!(&again, b.all.datasets()["cities"]);
}

#[test]
fn a_limit_may_be_of_one_column_by_another() {
    let rows = |last: &str| {
        let first = r#"{"city":1,"year":2022,"cost":1000,"houses":10}"#;
        let empty = r#"{"city":2,"year":2022,"cost":0,"houses":0}"#;
        let open = r#"{"city":3,"year":2022,"cost":null,"houses":4}"#;
        [first, empty, open, last].map(str::to_owned)
    };
    let check = |control: &str, last: &str| run(control, &rows(last).each_ref().map(String::as_str));
    let each = "  control every cost / houses for year 2022 <= 100\n    source \"Rule of the programme\"\n";
    assert_eq!(check(each, r#"{"city":4,"year":2022,"cost":300,"houses":3}"#), Ok(Verdict::True));
    let e = check(each, r#"{"city":4,"year":2022,"cost":301,"houses":3}"#).unwrap_err();
    assert!(e.contains("E404") && e.contains("cost / houses") && e.contains("row 4 (city 4)") && e.contains("100.33"), "{e}");
    let e = check(each, r#"{"city":4,"year":2022,"cost":5,"houses":0}"#).unwrap_err();
    assert!(e.contains("E404") && e.contains("row 4 has 5 for 0 of houses"), "{e}");
    assert!(check(each, r#"{"city":4,"year":2022,"cost":5,"houses":"many"}"#).unwrap_err().contains("not a number"));
    assert!(check(&each.replace("/ houses", "/ homes"), "{\"city\":4}").unwrap_err().contains("no number"));
    // the column alone and the column by another are two controls; a total has no division
    let alone = each.replace(" / houses", "").replace("<= 100", "<= 5000");
    assert_eq!(check(&format!("{each}{alone}"), "{\"city\":4}"), Ok(Verdict::True));
    assert!(check(&each.repeat(2), "{\"city\":4}").unwrap_err().contains("E204"));
    assert!(check(&each.replace("every", "total"), "{\"city\":4}").unwrap_err().contains("E002"));

    let b = book(vec![("a.psefo".into(), text(each))], None, true).unwrap();
    assert!(psefo::format(&b.read[0].document, &b.vocabulary, None).contains(each));
    let t = tree(&b).unwrap();
    assert_eq!(t["datasets"]["cities"]["controls"][0]["per"], "houses");
}
