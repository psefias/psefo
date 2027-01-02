//! `from things KIND` and `from relation NAME`: a question about the things of a book and of its packages, with no table of data.
use psefo::book::{self, Book, NoRows};
use psefo::rows::{MemoryRows, Row, Rows};
use serde_json::{Value, json};

const CLUB: &str = r#"package demo.club
  version "1.0.0"

kind person
  name en "person"

kind team
  name en "team"

kind guest
  name en "guest"

kind membership
  name en "membership"

relation who
  from membership to person, guest
  says en "is of"

relation in_team
  from membership to team
  says en "is in"

relation beat
  from team to team
  says en "beat"

thing red is team "Red"
  source "Club"
  beat blue, green

thing blue is team "Blue"
  source "Club"
  beat green

thing green is team "Green"
  source "Club"
  until 2019-12-31

thing ana is person "Ana"
  also "7"
  source "Club"

thing bia is person "Bia"
  also "8", "08"
  source "Club"

thing caio is guest "Caio"
  also "9"
  source "Club"

thing m1 is membership "1"
  source "Club"
  from 2018-02-01
  until 2020-05-09
  who ana
  in_team red

thing m2 is membership "2"
  source "Club"
  from 2020-05-10
  who ana
  in_team blue

thing m3 is membership "3"
  source "Club"
  from 2021-01-01
  who bia
  in_team blue
"#;
const WORDS: &str = r#"import demo.club.membership

period always
  covers 2018 to 2026

period that_day
  covers 2020-05-10

universe members
  from things membership
  key who of person
  label who.is
  size 2

measure team
  from things membership
  value in_team.is
  unit "text"
  during always

measure team_then
  from things membership on 2020-05-10
  value in_team.is
  unit "text"
  during that_day

"#;
fn book(text: &str, rows: &dyn Rows) -> Result<Book, String> {
    book::book(vec![("a.psefo".into(), text.into()), ("club.psefo".into(), CLUB.into())], Some(rows), false)
}
/// The answer of one question.
fn ask(text: &str) -> Value {
    let b = book(text, &NoRows).unwrap();
    let all = book::ask(&b, &NoRows).unwrap();
    let a = all.values().next().unwrap();
    a.answer.clone().unwrap_or_else(|| json!({ "none": a.reasons }))
}
fn with(question: &str) -> Value {
    ask(&format!("{WORDS}ask q\n  {question}\n"))
}

#[test]
fn who_was_in_a_team_and_in_which_team_somebody_was() {
    assert_eq!(with("only ? of 2 members have some row (team is \"Blue\")"), json!(["Ana", "Bia"]));
    assert_eq!(with("only ? of 2 members have some row (team is \"Red\")"), json!(["Ana"]));
    assert_eq!(with("team_then of ana in members is ?"), json!("Blue"));
    // the day before, by the last day of the other one
    let text = WORDS.replace("2020-05-10", "2020-05-09");
    assert_eq!(ask(&format!("{text}ask q\n  team_then of ana in members is ?\n")), json!("Red"));
    // nobody says where she was that day: no answer, and not a wrong one
    assert!(with("team_then of bia in members is ?").get("none").is_some());
}
#[test]
fn an_answer_is_a_claim_that_check_proves() {
    let b = book(&format!("{WORDS}ask q\n  team_then of ana in members is ?\n"), &NoRows).unwrap();
    let claim = book::ask(&b, &NoRows).unwrap()["q"].claim.clone().unwrap();
    for (text, verdict) in [(claim.clone(), "true"), (claim.replace("Blue", "Red"), "false")] {
        let b = book(&format!("{WORDS}{text}"), &NoRows).unwrap();
        let (answers, warnings) = book::check(&b, &NoRows).unwrap();
        assert_eq!(json!(answers["q"].verdict), json!(verdict));
        assert!(!warnings.iter().any(|w| w.contains("of no use")), "{warnings:?}");
    }
}
#[test]
fn what_a_record_rests_on_changes_with_the_package() {
    let text = format!("{WORDS}claim q\n  team_then of ana in members\n  is \"Blue\"\n");
    let record = |club: &str| {
        let b = book::book(vec![("a.psefo".into(), text.clone()), ("club.psefo".into(), club.into())], Some(&NoRows), false);
        let b = b.unwrap();
        (book::table_sha(&b, &NoRows, "things membership"), book::table_sha(&b, &NoRows, "other"))
    };
    let (now, none) = record(CLUB);
    assert!(now.is_some() && none.is_none());
    assert_ne!(now, record(&CLUB.replace("from 2021-01-01", "from 2021-01-02")).0);
}
#[test]
fn a_relation_with_many_is_a_row_for_each() {
    let text = r#"import demo.club.team

period always
  covers 2018 to 2026

universe winners
  from relation beat
  key from of team
  label from.is
  size 2

measure wins
  from relation beat
  count_rows
  unit "wins"
  during always

ask q
  ? is 1st highest of 2 winners by wins
"#;
    assert_eq!(ask(text), json!("Red"));
    // what had ended is out of that day, on either side
    let then = text.replace("from relation beat", "from relation beat on 2024-01-01").replace("size 2", "size 1");
    let then = then.replace("? is 1st highest of 2 winners by wins", "wins of red in winners is ?");
    assert_eq!(ask(&then), json!("1"));
}
#[test]
fn a_table_of_data_takes_the_things_that_its_codes_name() {
    let rows: Vec<Row> = [(7, 10), (8, 20), (9, 30)]
        .iter()
        .map(|(c, n)| serde_json::from_value(json!({ "code": c, "name": format!("P{c}"), "points": n })).unwrap())
        .collect();
    let data = MemoryRows([("points".to_owned(), rows)].into());
    let text = r#"import demo.club.person

period y
  covers 2024

universe people
  from "points"
  join things person, guest on code = also prefix "thing."
  key code of person, guest
  label name
  size 3
  sizes thing.is "Bia" 1, "Caio" 1

measure points
  from "points"
  value points
  unit "points"
  during y

ask q
  only ? of 1 people in thing.is "Bia" have points > 15
"#;
    let b = book(text, &data).unwrap();
    struct Data<'a>(&'a MemoryRows);
    impl Rows for Data<'_> {
        fn rows(&self, d: &str) -> &[Row] {
            self.0.rows(d)
        }
    }
    impl book::Frozen for Data<'_> {
        fn sha(&self, _: &str) -> Option<String> {
            None
        }
    }
    let a = &book::ask(&b, &Data(&data)).unwrap()["q"];
    assert_eq!(a.answer, Some(json!(["P8"])), "{a:?}");
}
#[test]
fn what_is_not_there_is_refused_where_it_is_written() {
    let why = |from: &str, to: &str| book(&WORDS.replace(from, to), &NoRows).err().unwrap();
    assert!(
        why("things membership\n  value", "things membershp\n  value")
            .contains("E203: there is no kind \"membershp\": did you mean")
    );
    assert!(why("things membership\n  value", "relation in_tem\n  value").contains("did you mean \"in_team\""));
    assert!(why("on 2020-05-10", "on 2020-05").contains("E003: things are of a day"));
    assert!(why("on 2020-05-10", "on 2020-02-30").contains("E003"));
}
#[test]
fn the_canonical_text_keeps_the_table() {
    let text = format!(
        "{WORDS}universe people\n  from \"points\"\n  join things person, guest on code = also prefix \"thing.\"\n  key code\n  size 3\n"
    );
    let p = psefo::parse_without_rows(&text, &book(WORDS, &NoRows).unwrap().vocabulary);
    let b = book(WORDS, &NoRows).unwrap();
    assert!(p.problems.iter().all(|x| x.code == "E204"), "{:?}", p.problems);
    let out = psefo::format::format(&p.document, &b.vocabulary, None);
    assert!(out.contains("from things membership on 2020-05-10\n"), "{out}");
    assert!(out.contains("join things person, guest on code = also prefix \"thing.\""), "{out}");
}
#[test]
fn a_relation_is_followed_as_far_as_it_goes() {
    let club = CLUB.replace(
        "  beat green\n\nthing green",
        "  beat green\n\nthing old is team \"Old\"\n  source \"Club\"\n  beat red\n\nthing green",
    );
    let read = |table: &str, club: &str| -> Result<Vec<(String, String, u64)>, String> {
        let text = format!(
            "import demo.club.team\n\nperiod y\n  covers 2024\n\nuniverse teams\n  from things team\n  key id of team\n  size 4\n  key_in {table} from\n\nmeasure steps\n  from {table}\n  value steps\n  unit \"steps\"\n  during y\n"
        );
        let b = book::book(vec![("a.psefo".into(), text), ("club.psefo".into(), club.into())], Some(&NoRows), false)?;
        let over = b.catalogue.over(&NoRows);
        let cell = |r: &Row, c: &str| r[c].as_str().unwrap().to_owned();
        let mut all: Vec<_> =
            over.rows(table).iter().map(|r| (cell(r, "from"), cell(r, "to"), r["steps"].as_u64().unwrap())).collect();
        all.sort();
        Ok(all)
    };
    let way = |a: &str, b: &str, n| (a.to_owned(), b.to_owned(), n);
    let all = [way("blue", "green", 1), way("old", "blue", 2), way("old", "green", 2), way("old", "red", 1)];
    let red = [way("red", "blue", 1), way("red", "green", 1)];
    assert_eq!(read("paths beat", &club).unwrap(), [&all[..], &red].concat());
    // green had ended
    let then = [way("old", "blue", 2), way("old", "red", 1), way("red", "blue", 1)];
    assert_eq!(read("paths beat on 2024-01-01", &club).unwrap(), then);
    // green beat old: everyone reaches everyone, and oneself
    let round = club.replace("  until 2019-12-31\n", "  until 2019-12-31\n  beat old\n");
    assert_eq!(read("paths beat", &round).unwrap().len(), 16);
    assert!(read("paths beat, in_team", &club).unwrap().len() >= 6);
    assert!(read("paths bet", &club).unwrap_err().contains("E203: there is no relation \"bet\": did you mean \"beat\""));
}

const OFFICE: &str = r#"
kind president
  name en "president"

thing jane is president "Jane"
  source "List"
  from 2017-01-20 until 2021-01-20
  from 2025-01-20

thing john is president "John"
  source "List"
  from 2021-01-20
  until 2025-01-20
"#;

#[test]
fn who_was_twice_is_not_there_between() {
    let book = |text: &str| book::book(vec![("office.psefo".into(), text.into())], None, false).unwrap();
    let b = book(OFFICE);
    let text = psefo::format(&b.all, &b.vocabulary, None);
    assert!(text.contains("  from 2017-01-20 until 2021-01-20\n  from 2025-01-20\n"), "{text}");
    assert!(text.contains("  from 2021-01-20\n  until 2025-01-20\n"), "{text}");
    let who = |day: &str| -> Vec<String> {
        let table = format!("things president{day}");
        let text = format!(
            "{OFFICE}\nperiod y\n  covers 2024\n\nmeasure names\n  from {table}\n  value is\n  unit \"text\"\n  during y\n"
        );
        let b = book(&text);
        let said = |v: &Value| v.as_str().unwrap_or("null").to_owned();
        b.catalogue
            .over(&NoRows)
            .rows(&table)
            .iter()
            .map(|r| format!("{} {} {}", said(&r["id"]), said(&r["from"]), said(&r["until"])))
            .collect()
    };
    assert_eq!(who(" on 2023-06-01"), ["john 2021-01-20 2025-01-20"]);
    assert_eq!(who(" on 2018-06-01"), ["jane 2017-01-20 2021-01-20"]);
    assert_eq!(who(" on 2026-06-01"), ["jane 2025-01-20 null"]);
    assert_eq!(who(" on 2016-06-01"), [""; 0]);
    assert_eq!(who(""), ["jane 2017-01-20 null", "john 2021-01-20 2025-01-20"]);
}

#[test]
fn the_times_of_a_thing_are_in_order_and_apart() {
    let wrong = |a: &str, b: &str| {
        let text = OFFICE.replace(a, b);
        assert_ne!(text, OFFICE);
        book(&text, &NoRows).err().unwrap()
    };
    let (first, again) = ("from 2017-01-20 until 2021-01-20", "  from 2025-01-20\n\n");
    let short = wrong(again, "  from 2025\n\n");
    assert!(short.contains("E002") && short.contains("expected a whole date"), "{short}");
    for (why, text) in [
        ("did not end before", wrong(first, "from 2017-01-20")),
        ("was there until 2021-01-20", wrong(again, "  from 2021-01-20\n\n")),
        ("before it begins", wrong(again, "  from 2025-01-20 until 2024-01-01\n\n")),
    ] {
        assert!(text.contains("E003") && text.contains(why), "{text}");
    }
}
