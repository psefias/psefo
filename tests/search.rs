//! To search by a piece of a text, to count each value once, and to ask for many measures at a time.
use psefo::book::{self, Frozen, Open};
use psefo::rows::{MemoryRows, Row, Rows};
use serde_json::{Value, json};

struct Data(MemoryRows);
impl Rows for Data {
    fn rows(&self, d: &str) -> &[Row] {
        self.0.rows(d)
    }
}
impl Frozen for Data {
    fn sha(&self, _: &str) -> Option<String> {
        None
    }
}
const BOOK: &str = r#"period y
  covers 2024

universe cities
  from "people"
  key code
  label name
  size 5
  sizes state "A" 3, "B" 2

measure people
  from "people"
  value people
  unit "people"
  during y

measure income
  from "people"
  value income
  unit "dollars"
  during y

measure share
  from "people"
  value share
  unit "%"
  base "everyone there"
  during y

measure parties
  from "votes"
  count_distinct party
  unit "parties"
  during y

measure known_parties
  from "votes"
  count_distinct party
  unit "parties"
  during y
  partial because "only the large ones were published"

"#;
fn data() -> Data {
    let rows = |v: Value| -> Vec<Row> { serde_json::from_value(v).unwrap() };
    let people = rows(json!([
        { "code": 1, "name": "São João", "state": "A", "people": 10, "income": 5, "share": 12.5 },
        { "code": 2, "name": "Santa Cruz", "state": "A", "people": 20, "income": null, "share": 30 },
        { "code": 3, "name": "Porto", "state": "A", "people": 30, "income": 7, "share": 1 },
        { "code": 4, "name": "SAO PEDRO", "state": "B", "people": 40, "income": 8, "share": 2 },
        { "code": 5, "name": "Lago", "state": "B", "people": 50, "income": 9, "share": 3 }
    ]));
    let votes = rows(json!([
        { "code": 1, "party": "X" }, { "code": 1, "party": "X" }, { "code": 1, "party": "Y" },
        { "code": 2, "party": "X" }, { "code": 3, "party": 5 }, { "code": 3, "party": 5.0 },
        { "code": 4, "party": "Z" }, { "code": 4, "party": null }, { "code": 5, "party": "Z" }
    ]));
    Data(MemoryRows([("people".into(), people), ("votes".into(), votes)].into()))
}
fn open_with(book: &str, d: Data) -> Open<Data> {
    Open::new(book::book(vec![("a.psefo".into(), book.into())], Some(&d), false).unwrap(), d).unwrap()
}
fn open() -> Open<Data> {
    open_with(BOOK, data())
}
fn ask(o: &Open<Data>, q: &str) -> psefo::ask::Answer {
    o.ask(&format!("ask q\n  {q}\n")).unwrap_or_else(|e| panic!("{q}: {e}"))["q"].clone()
}
fn refused(q: &str) -> String {
    open().ask(&format!("ask q\n  {q}\n")).unwrap_err()
}
/// What was answered, when it is proved again from its claim alone.
fn proved(q: &str) -> Value {
    let a = ask(&open(), q);
    let (Some(said), Some(claim)) = (a.answer.clone(), a.claim.clone()) else { panic!("{q}: {a:?}") };
    let d = data();
    let b = book::book(vec![("a.psefo".into(), format!("{BOOK}{claim}"))], Some(&d), false)
        .unwrap_or_else(|e| panic!("{claim}\n{e}"));
    let (all, _) = book::check(&b, &d).unwrap();
    assert!(!all.is_empty() && all.values().all(|e| e.verdict == psefo::eval::Verdict::True), "{claim}\n{all:?}");
    said
}

#[test]
fn a_piece_of_a_name_finds_who_has_it_whatever_the_accents() {
    for piece in ["sao", "SÃO", "São"] {
        let found = proved(&format!("only ? of cities in name contains \"{piece}\" have people > 0"));
        assert_eq!(found, json!(["São João", "SAO PEDRO"]), "{piece}");
    }
    assert_eq!(proved("? is 1st highest of cities in name contains \"sao\" by people"), json!("SAO PEDRO"));
    assert_eq!(proved("? is 1st highest of cities in state \"A\", name contains \"sa\" by people"), json!("Santa Cruz"));
    assert_eq!(proved("? of cities in name contains \"o\" have people >= 30"), json!("3"));
    assert_eq!(proved("median people of all cities in name contains \"sao\" is ?"), json!("25"));
}
#[test]
fn a_search_that_finds_nobody_proves_nothing() {
    for q in [
        "all cities in name contains \"zzz\" have people > 0",
        "no cities in name contains \"zzz\" have people > 0",
        "most cities in name contains \"zzz\" have people > 0",
        "some cities in name contains \"zzz\" have people > 0",
        "? is 1st highest of cities in name contains \"zzz\" by people",
        "median people of all cities in name contains \"zzz\" is ?",
        "people of each cities in name contains \"zzz\" is ?",
    ] {
        let a = ask(&open(), q);
        assert!(a.answer.is_none() && a.reasons.concat().contains("nobody"), "{q}: {a:?}");
    }
}
#[test]
fn who_cannot_be_searched_is_said() {
    let mut d = data();
    let Some(r) = d.0.0.get_mut("people") else { panic!() };
    r[2].insert("name".into(), Value::Null);
    let a = ask(&open_with(BOOK, d), "only ? of cities in name contains \"sao\" have people > 0");
    assert!(a.answer.is_none() && a.reasons.iter().any(|r| r.contains("name is empty for 3")), "{a:?}");
    // where it does not look, it does not matter
    let mut d = data();
    d.0.0.get_mut("people").unwrap()[2].insert("name".into(), Value::Null);
    let a = ask(&open_with(BOOK, d), "only ? of cities in state \"B\", name contains \"sao\" have people > 0");
    assert_eq!(a.answer, Some(json!(["SAO PEDRO"])), "{a:?}");
}
#[test]
fn a_search_needs_the_size_of_where_it_looks() {
    let a = open().ask("ask q\n  only ? of cities in people > 3, name contains \"sao\" have people > 0\n");
    assert!(a.is_err());
    let a = ask(&open(), "only ? of cities in people 10, name contains \"sao\" have people > 0");
    assert!(a.answer.is_none() && a.reasons.iter().any(|r| r.contains("size is not declared")), "{a:?}");
    assert!(refused("only ? of 2 cities in name contains \"sao\" have people > 0").contains("E212"));
    assert!(refused("only ? of cities in name contains \" \" have people > 0").contains("E003"));
    // somebody is missing in the data: what is found may not be all
    let d = data();
    let less = BOOK.replace("size 5", "size 6");
    let a = ask(&open_with(&less, d), "only ? of cities in name contains \"sao\" have people > 0");
    assert!(a.answer.is_none(), "{a:?}");
}
#[test]
fn who_is_declared_as_lacking_is_searched_by_name() {
    let known = "  sizes state \"A\" 3, \"B\" 2\n";
    let more = format!("{known}  lacks \"6\" \"São Lucas\" because \"it was created later\"\n");
    let lacks = BOOK.replace("size 5", "size 6").replace(known, &more);
    let o = open_with(&lacks, data());
    let a = ask(&o, "only ? of cities in name contains \"sao\" have people > 0");
    assert!(a.answer.is_none() && format!("{a:?}").contains("São Lucas"), "{a:?}");
    assert_eq!(ask(&o, "only ? of cities in name contains \"cruz\" have people > 0").answer, Some(json!(["Santa Cruz"])));
}
#[test]
fn each_value_is_counted_once() {
    assert_eq!(proved("parties of \"São João\" in cities is ?"), json!("2"));
    assert_eq!(proved("parties of \"Porto\" in cities is ?"), json!("1")); // 5 is 5.0
    // over many places it is not the sum: X is in two of them
    assert_eq!(proved("parties of code one_of 1, 2 is ?"), json!("2"));
    let a = ask(&open(), "parties of \"SAO PEDRO\" in cities is ?");
    assert!(a.answer.is_none() && a.reasons.iter().any(|r| r.contains("party is empty in a row")), "{a:?}");
    // a part of the rows gives the least there are
    let a = ask(&open(), "known_parties of \"São João\" in cities is ?");
    assert!(a.answer.is_none(), "{a:?}");
    assert_eq!(ask(&open(), "known_parties of \"São João\" in cities is >= 2").answer, Some(json!(true)));
}
#[test]
fn many_measures_come_in_one_answer() {
    let a = ask(&open(), "people and share of each cities in state \"A\" is ?");
    assert_eq!(a.verdict, psefo::eval::Verdict::True, "{a:?}");
    let all = a.answer.unwrap();
    assert_eq!(
        all[0],
        json!({ "who": "São João", "measures": [
            { "measure": "people", "value": "10", "unit": "people" }, { "measure": "share", "value": "12.5%" }
        ]})
    );
    proved("people and share of each cities in state \"A\" is ?");
    proved("? are 1st to 3rd highest of 5 cities by people with share and parties for party \"Z\"");
    // one value that is not there leaves the others
    let a = ask(&open(), "? are 1st to 4th highest of 5 cities by people with income");
    assert_eq!(a.verdict, psefo::eval::Verdict::Unproven);
    let all = a.answer.clone().unwrap();
    assert_eq!((&all[3]["who"], &all[3]["measures"][0]["value"]), (&json!("Santa Cruz"), &json!("20")));
    assert!(all[3]["measures"][1]["why"].as_str().unwrap().contains("income is empty"), "{all}");
    assert!(a.said().contains("\n  1. Lago\n    people: 50 people\n    income: 9 dollars"), "{}", a.said());
    // one measure is as it was
    let one = ask(&open(), "people of each cities in state \"B\" is ?").answer.unwrap();
    assert_eq!(one[0], json!({ "who": "SAO PEDRO", "value": "40", "unit": "people" }));
    assert!(refused("people and share of each cities is ? %").contains("E003"));
}
#[test]
fn the_three_are_written_back_as_they_were_read() {
    for text in [
        "ask q\n  people and share of each cities in state \"A\", name contains \"São\"\n  is ?\n",
        "ask q\n  ? are 1st to 2nd highest\n  of 5 cities\n  by people\n  with share and income\n",
    ] {
        let d = data();
        let b = book::book(vec![("a.psefo".into(), format!("{BOOK}{text}"))], Some(&d), false).unwrap();
        let once = psefo::format(&b.all, &Default::default(), Some(&d));
        for piece in
            ["count_distinct party", if text.contains("with") { "with share and income" } else { "`name` contains \"São\"" }]
        {
            assert!(once.contains(piece), "{once}");
        }
        let again = book::book(vec![("a.psefo".into(), once.clone())], Some(&d), false).unwrap();
        assert_eq!(psefo::format(&again.all, &Default::default(), Some(&d)), once);
    }
}
#[test]
fn of_nobody_nothing_is_said() {
    for q in ["all", "no", "most"] {
        let a = ask(&open(), &format!("{q} cities where people > 1000 have income > 0"));
        assert!(a.answer.is_none() && a.reasons.concat().contains("nobody is in the set"), "{q}: {a:?}");
    }
    assert_eq!(ask(&open(), "some cities where people > 1000 have people > 0").answer, Some(json!(false)));
    assert_eq!(proved("? of cities where people > 1000 have people > 0"), json!("0"));
    // somebody is there, and none of them has it
    assert_eq!(proved("no cities where people > 20 have people > 1000"), json!(true));
    assert_eq!(proved("only ? of cities where people > 20 have people > 1000"), json!([]));
}
#[test]
fn only_who_is_there_is_left_out() {
    let a = ask(&open(), "? of cities in state \"A\" except key 4 have people > 0");
    assert!(a.answer.is_none() && a.reasons.concat().contains("4 is not in the set"), "{a:?}");
    assert_eq!(proved("? of cities in state \"A\" except key 3 have people > 0"), json!("2"));
}
#[test]
fn a_piece_may_have_any_sign() {
    let mut d = data();
    let rows = d.0.0.get_mut("people").unwrap();
    rows[0].insert("name".into(), json!("D'Oeste \"Velha\" (50%) a\\b.*"));
    let o = open_with(BOOK, d);
    for piece in ["d'oeste", "\\\"velha\\\"", "(50%)", "a\\\\b", ".*"] {
        let a = ask(&o, &format!("? of cities in name contains \"{piece}\" have people > 0"));
        assert_eq!(a.answer, Some(json!("1")), "{piece}: {a:?}");
    }
}
