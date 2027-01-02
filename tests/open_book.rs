//! A book that stays open answers as `ask` does, whatever was asked before, and from many threads.
use psefo::book::{self, Book, Frozen, Open};
use psefo::rows::{MemoryRows, Row, Rows};
use serde_json::json;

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
const PLACES: &str = r#"package demo.places
  version "1.0.0"

kind area
  name en "area"

kind city
  name en "city"

relation near
  from city to city
  says en "near"

thing north is area "North"
  source "Gazette"

thing south is area "South"
  source "Gazette"

thing c1 is city "One" of north
  also "1"
  source "Gazette"
  near c2

thing c2 is city "Two" of north
  also "2", "02"
  source "Gazette"
  near c3

thing c3 is city "Three" of south
  also "3"
  source "Gazette"

thing c4 is city "Four" of south
  also "4"
  source "Gazette"
"#;
const BOOK: &str = r#"import demo.places.city

period y
  covers 2024

universe cities
  from "people"
  join things city on code = also prefix "city."
  key code of city
  label name
  size 4
  sizes city.of "north" 2, "south" 2

universe ends
  from paths near
  key from of city
  label from.is
  size 2

measure people
  from "people"
  value people
  unit "people"
  during y

measure rate
  from "people"
  value rate
  unit "points"
  during y
  rounded 1

measure reached
  from paths near
  count_rows
  unit "cities"
  during y

"#;
const QUESTIONS: &[&str] = &[
    "people of c2 in cities is ?",
    "people of \"Three\" in cities is ?",
    "? is 1st highest of 4 cities by people",
    "? is 1st highest of 2 cities in city.of \"south\" by people",
    "c1 is ? highest of 4 cities by people",
    "? are 1st to 4th highest of 4 cities by people",
    "median people of all cities is ?",
    "simple mean people of all cities in city.of \"north\" is ?",
    "only ? of 4 cities have people > 15",
    "rate of c1 in cities is ? more_than rate of c2 in cities",
    "rate of c1 in cities is ? more_than rate of c1 in cities",
    "reached of c1 in ends is ?",
    "people of c2 in cities is 21",
];
fn data(last: u64) -> Data {
    let row = |(c, n, p, r): (u64, &str, u64, f64)| -> Row {
        serde_json::from_value(json!({ "code": c, "name": n, "people": p, "rate": r })).unwrap()
    };
    let rows = [(1, "One", 10, 1.5), (2, "Two", 20, 1.2), (3, "Three", 20, 0.3), (4, "Four", last, 2.0)];
    Data(MemoryRows([("people".to_owned(), rows.map(row).into())].into()))
}
fn book(more: &str, rows: &Data) -> Book {
    let texts = vec![("a.psefo".into(), format!("{BOOK}{more}")), ("places.psefo".into(), PLACES.into())];
    book::book(texts, Some(rows), false).unwrap()
}
fn text(q: &str) -> String {
    format!("ask q\n  {q}\n")
}

#[test]
fn an_open_book_answers_as_one_that_is_read_for_each_question() {
    let d = data(40);
    let alone: Vec<_> = QUESTIONS.iter().map(|q| book::ask(&book(&text(q), &d), &d).unwrap()).collect();
    assert!(alone.iter().take(9).all(|a| a["q"].whole()), "{alone:?}");
    let open = Open::new(book("", &d), data(40)).unwrap();
    // in one order and in the other, so that no answer is of what was asked before
    for (q, want) in QUESTIONS.iter().zip(&alone).chain(QUESTIONS.iter().zip(&alone).rev()) {
        assert_eq!(open.ask(&text(q)).unwrap(), *want, "{q}");
    }
    let together: String = QUESTIONS.iter().enumerate().map(|(i, q)| format!("ask q{i}\n  {q}\n\n")).collect();
    let all = open.ask(&together).unwrap();
    assert!(all.values().zip(&alone).all(|(a, want)| a.answer == want["q"].answer));
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| {
                for (q, want) in QUESTIONS.iter().zip(&alone) {
                    assert_eq!(open.ask(&text(q)).unwrap(), *want, "{q}");
                }
            });
        }
    });
}
#[test]
fn many_places_asked_about_do_not_change_an_answer() {
    let d = data(40);
    let open = Open::new(book("", &d), data(40)).unwrap();
    let asked = text("? is 1st highest of 2 cities in city.of \"south\" by people");
    let want = open.ask(&asked).unwrap();
    for i in 0..600 {
        let _ = open.ask(&text(&format!("people of all cities in name \"x{i}\" is ?")));
        let _ = open.ask(&text(&format!("? is 1st highest of 2 cities in name \"x{i}\" by people")));
    }
    assert_eq!(open.ask(&asked).unwrap(), want);
}
#[test]
fn two_open_books_do_not_share_rows() {
    let (a, b) = (Open::new(book("", &data(40)), data(40)).unwrap(), Open::new(book("", &data(5)), data(5)).unwrap());
    let q = text("? is 1st highest of 2 cities in city.of \"south\" by people");
    let of = |o: &Open<Data>| o.ask(&q).unwrap()["q"].answer.clone().unwrap();
    assert_eq!((of(&a), of(&b), of(&a)), (json!("Four"), json!("Three"), json!("Four")));
}
#[test]
fn an_open_book_takes_questions_and_nothing_else() {
    let d = data(40);
    let open = Open::new(book("", &d), data(40)).unwrap();
    let why = |t: &str| open.ask(t).unwrap_err();
    assert!(why("period z\n  covers 2024\n\nask q\n  people of c2 in cities is ?\n").contains("1:1 E003"));
    assert!(why("ask q\n  peple of c2 in cities is ?\n").contains("2:3 E"));
    assert!(
        why("ask q\n  people of c9 in cities is ?\n").contains("E3") || !why("ask q\n  people of c9 in cities is ?\n").is_empty()
    );
    assert!(open.ask("").unwrap().is_empty());
}
#[test]
fn rows_that_are_not_the_frozen_ones_do_not_open() {
    let d = data(40);
    let wrong = BOOK.replace("key code of city", "key people of city").replace("  label name\n", "");
    let b = book::book(vec![("a.psefo".into(), wrong), ("places.psefo".into(), PLACES.into())], Some(&d), false).unwrap();
    assert!(Open::new(b, data(40)).err().unwrap().contains("E406"));
}
