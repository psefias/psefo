//! An object of a catalogue shown in a psefo: it exists, its options are its own, and it speaks every language.
use psefo::{
    MemoryRows, Row, Rows,
    book::{Frozen, book, check, tree},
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
    let read = |rows: &[&str]| rows.iter().map(|r| serde_json::from_str(r).unwrap()).collect::<Vec<Row>>();
    Data(MemoryRows(HashMap::from([
        ("cities".to_owned(), read(&[r#"{"city":1,"year":2022,"loans":10}"#])),
        (
            "catalogue".to_owned(),
            read(&[
                r#"{"id":"house","kind":"urban","wall":"cream","rooms":2,"lit":false,"cover":null,"goods":["a"]}"#,
                r#"{"id":"bus","kind":"city"}"#,
            ]),
        ),
    ])))
}
const VOCAB: &str = "period y2022\n  covers 2022\n\nuniverse cities\n  from \"cities\"\n  key city\n  size 1\n\nmeasure loans\n  from \"cities\"\n  value loans\n  unit \"books\"\n  during y2022\n";
const CATALOGUE: &str = "\nuniverse objects\n  from \"catalogue\"\n  key id\n  size 2\n";
const PSEFO: &str = "psefo housing\n\n  claim lent\n    loans of city 1\n    is 10\n\n  object \"house\"\n    option kind \"plain\"\n    option rooms 3\n    option lit true\n    option cover \"front\"\n    alt pt \"Casa térrea em miniatura\" en \"Miniature single-storey house\"\n    caption pt \"A casa de {lent} livros\" en \"The house of {lent} books\"\n\n  pt\n    Uma casa.\n\n  en\n    A house.\n";

fn run(vocabulary: &str, psefo: &str) -> Result<serde_json::Value, String> {
    let d = data();
    let b = book(vec![("v.psefo".into(), vocabulary.into()), ("p.psefo".into(), psefo.into())], Some(&d), false)?;
    check(&b, &d)?;
    tree(&b)
}
fn vocabulary() -> String {
    format!("{VOCAB}{CATALOGUE}")
}
fn refused(from: &str, to: &str, code: &str, says: &str) {
    assert!(PSEFO.contains(from), "{from}");
    let e = run(&vocabulary(), &PSEFO.replace(from, to)).unwrap_err();
    assert!(e.contains(code) && e.contains(says), "{to}: {e}");
}

#[test]
fn the_tree_has_the_object_as_written() {
    let t = run(&vocabulary(), PSEFO).unwrap();
    let o = &t["psefos"]["housing"]["objects"][0];
    assert_eq!(o["object"], "house");
    assert_eq!(o["options"], serde_json::json!({ "kind": "plain", "rooms": 3, "lit": true, "cover": "front" }));
    assert_eq!(o["alt"]["en"], "Miniature single-storey house");
    assert_eq!(o["caption"]["pt"], "A casa de {lent} livros");
}

#[test]
fn an_object_may_be_all_a_psefo_has() {
    let only = "psefo housing\n\n  object \"bus\"\n    alt pt \"Ônibus\" en \"Bus\"\n";
    let t = run(&vocabulary(), only).unwrap();
    assert_eq!(
        t["psefos"]["housing"]["objects"][0],
        serde_json::json!({ "object": "bus", "alt": { "pt": "Ônibus", "en": "Bus" } })
    );
    let e = run(&vocabulary(), &only.replace("Bus", "Bus 14")).unwrap_err();
    assert!(e.contains("E305"), "{e}");
}

#[test]
fn it_is_in_the_catalogue_with_its_options() {
    refused("object \"house\"", "object \"huose\"", "E211", "did you mean \"house\"?");
    refused("option kind", "option knid", "E203", "did you mean \"kind\"?");
    // an option of another object, and the key of the catalogue, are not options of this one
    refused("object \"house\"", "object \"bus\"", "E203", "\"rooms\"");
    refused("option kind \"plain\"", "option id \"plain\"", "E203", "\"id\"");
    refused("option rooms 3", "option rooms \"three\"", "E209", "takes a number");
    refused("option lit true", "option lit \"yes\"", "E209", "takes true or false");
    refused("option kind \"plain\"", "option kind 2", "E209", "takes a text");
    refused("option kind \"plain\"", "option goods \"a\"", "E209", "a list");
}

#[test]
fn a_catalogue_is_needed() {
    let e = run(VOCAB, PSEFO).unwrap_err();
    assert!(e.contains("E203") && e.contains("universe objects"), "{e}");
}

/// The rows may come after the text was read without them.
#[test]
fn check_looks_again() {
    let d = data();
    let files = |p: String| vec![("v.psefo".to_owned(), vocabulary()), ("p.psefo".to_owned(), p)];
    let b = book(files(PSEFO.replace("object \"house\"", "object \"hut\"")), None, true).unwrap();
    let e = check(&b, &d).unwrap_err();
    assert!(e.contains("E211") && e.contains("object 1 of psefo housing"), "{e}");
}

#[test]
fn it_speaks_every_language_and_types_no_number() {
    refused(" en \"Miniature single-storey house\"", "", "E301", "alternative text");
    refused(" en \"The house of {lent} books\"", "", "E301", "caption");
    refused("The house of {lent} books", "The house of 10 books", "E305", "caption");
    refused("The house of {lent} books", "The house of {borrowed} books", "E303", "caption");
    refused("The house of {lent} books", "See {table housing}", "E303", "table");
}

#[test]
fn each_part_is_said_once() {
    let alt = "    alt pt \"Casa térrea em miniatura\" en \"Miniature single-storey house\"\n";
    refused(alt, "", "E103", "alternative text");
    refused(alt, &alt.repeat(2), "E204", "alt");
    refused("option rooms 3", "option kind \"x\"", "E204", "kind");
    refused("    option lit true\n", "    colour \"red\"\n", "E002", "expected option, alt or caption");
}
