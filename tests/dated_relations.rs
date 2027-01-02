//! What a line of a relation says: as what, when, and where it is read.
use psefo::book::{self, Book, NoRows};
use psefo::rows::Rows;
use serde_json::{Value, json};

const WORLD: &str = r#"
kind country
  name en "country"

kind bloc
  name en "bloc"

kind city
  name en "city"

relation member_of
  from country to bloc
  says en "is a member of"

relation capital
  from country to city
  says en "has the capital"

relation beside
  from country to country
  says en "is beside"

thing oil is bloc "Oil"
  source "List"

thing trade is bloc "Trade"
  source "List"

thing coast is city "Coast"
  source "List"

thing inland is city "Inland"
  source "List"

thing harbor is country "Harbor"
  source "List"
  member_of trade
  member_of oil from 1973-11-19 until 1992-12-31
    source "Act of 1973" link "https://example.org/1973" accessed 2027-01-02
    note "A second act says the same."
  member_of oil as "observer" from 2007-10-01
  capital coast until 1960-04-20
  capital inland from 1960-04-21
  beside ridge

thing ridge is country "Ridge"
  source "List"
  beside valley from 2000-01-01

thing valley is country "Valley"
  source "List"
"#;
fn book(text: &str) -> Result<Book, String> {
    book::book(vec![("a.psefo".into(), text.into())], None, false)
}
fn rows(table: &str) -> Vec<Value> {
    let text =
        format!("{WORLD}\nperiod y\n  covers 2024\n\nmeasure m\n  from {table}\n  value from\n  unit \"text\"\n  during y\n");
    let b = book(&text).unwrap();
    b.catalogue.over(&NoRows).rows(table).iter().map(|r| json!(r)).collect()
}
/// These cells of each row, with a space between.
fn cells(table: &str, columns: &[&str]) -> Vec<String> {
    let said = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_owned);
    rows(table).iter().map(|r| columns.iter().map(|c| said(&r[c])).collect::<Vec<_>>().join(" ")).collect()
}

#[test]
fn a_relation_is_of_a_day() {
    let all = ["from", "to", "as", "since", "until", "source"];
    assert_eq!(
        cells("relation member_of", &all),
        [
            "harbor trade null null null null",
            "harbor oil null 1973-11-19 1992-12-31 Act of 1973",
            "harbor oil observer 2007-10-01 null null"
        ]
    );
    let on = |day: &str| cells(&format!("relation member_of on {day}"), &["to", "since"]);
    assert_eq!(on("1992-12-31"), ["trade null", "oil 1973-11-19"]);
    assert_eq!(on("2000-01-01"), ["trade null"]);
    assert_eq!(on("2008-01-01"), ["trade null", "oil 2007-10-01"]);
}

#[test]
fn a_cell_has_the_one_of_the_day() {
    assert_eq!(cells("things country on 1950-01-01", &["id", "capital"])[0], "harbor coast");
    assert_eq!(cells("things country on 2020-01-01", &["id", "capital"])[0], "harbor inland");
    // it had two, and a cell has one
    assert!(rows("things country")[0].get("capital").is_none());
}

#[test]
fn a_way_is_of_a_day_too() {
    assert_eq!(cells("paths beside on 1999-12-31", &["from", "to"]), ["harbor ridge"]);
    assert_eq!(cells("paths beside on 2000-01-01", &["from", "to"]), ["harbor ridge", "harbor valley", "ridge valley"]);
}

#[test]
fn a_relation_that_says_nothing_has_the_columns_it_had() {
    let plain = WORLD.replace("beside valley from 2000-01-01", "beside valley");
    let text = format!(
        "{plain}\nperiod y\n  covers 2024\n\nmeasure m\n  from relation beside\n  value to\n  unit \"text\"\n  during y\n"
    );
    let b = book(&text).unwrap();
    let all = b.catalogue.over(&NoRows);
    let columns: Vec<&String> = all.rows("relation beside")[0].keys().collect();
    assert_eq!(columns, ["from", "from.is", "to", "to.is"]);
}

#[test]
fn the_text_and_the_tree_keep_what_a_line_says() {
    let b = book(WORLD).unwrap();
    let text = psefo::format(&b.all, &b.vocabulary, None);
    assert!(text.contains(
        "  member_of oil from 1973-11-19 until 1992-12-31\n    source \"Act of 1973\"\n    link \"https://example.org/1973\" accessed 2027-01-02\n    note \"A second act says the same.\"\n  member_of oil as \"observer\" from 2007-10-01\n"
    ), "{text}");
    let again = book(&text).unwrap();
    assert_eq!(psefo::format(&again.all, &again.vocabulary, None), text);
    let harbor = json!(b.vocabulary.things["harbor"]);
    assert_eq!(harbor["relations"]["beside"], json!(["ridge"]));
    assert_eq!(harbor["relations"]["member_of"][0], json!("trade"));
    assert_eq!(harbor["relations"]["member_of"][2], json!({ "to": "oil", "as": "observer", "from": "2007-10-01" }));
    let read: psefo::model::Thing = serde_json::from_value(harbor).unwrap();
    assert_eq!(read, *b.vocabulary.things["harbor"]);
}

#[test]
fn a_line_that_does_not_hold_is_refused() {
    let wrong = |a: &str, b: &str| {
        let text = WORLD.replace(a, b);
        assert_ne!(text, WORLD);
        book(&text).err().unwrap_or_default()
    };
    let twice = wrong("as \"observer\" from 2007-10-01", "from 1990-01-01");
    assert!(twice.contains("E204") && twice.contains("harbor says member_of oil twice"), "{twice}");
    let back = wrong("until 1992-12-31", "until 1972-12-31");
    assert!(back.contains("E003") && back.contains("before it begins"), "{back}");
    let plain = wrong("  member_of trade\n", "  member_of trade\n  member_of oil\n");
    assert!(plain.contains("one line has all its things"), "{plain}");
}
