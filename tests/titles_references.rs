//! A psefo has a title, its texts send the reader to tables and figures, and a figure says when it is a line or a map.
use psefo::book::{Book, book, tree};
use serde_json::json;

const TEXT: &str = "dataset \"yearly\"
  source \"City report\"
  rows 2
  sha256 \"0000000000000000000000000000000000000000000000000000000000000000\"

universe cities
  from \"yearly\"
  key city
  size 2

measure loans
  from \"yearly\"
  value loans
  unit \"books\"
  during each year

psefo place
  title pt \"Onde se lê\" en \"Where people read\"

  figure shows loans for year 2021 by city as map \"cities\"
    pt \"Mapa\" en \"Map\"

  figure shows loans for city \"Alfa\" by year as line
    pt \"Linha\" en \"Line\"

  table of all cities
    pt \"Tabela\" en \"Table\"
    column loans for year 2021 pt \"Livros\" en \"Books\"

  pt
    Veja a {table place} e a {figure place 2}.

  en
    See {table place} and {figure place 2}.
";
fn read(text: &str) -> Result<Book, String> {
    book(vec![("a.psefo".into(), text.into())], None, true)
}
fn refused(from: &str, to: &str, code: &str) {
    assert!(TEXT.contains(from), "{from}");
    let e = read(&TEXT.replacen(from, to, 1)).err().unwrap_or_default();
    assert!(e.contains(code), "{to}: {e}");
}

#[test]
fn the_tree_gives_the_title_the_drawing_and_the_text_as_written() {
    let t = tree(&read(TEXT).unwrap()).unwrap();
    let p = &t["psefos"]["place"];
    assert_eq!(p["titles"], json!({ "pt": "Onde se lê", "en": "Where people read" }));
    assert_eq!((&p["figures"][0]["as"], &p["figures"][1]["as"]), (&json!({ "map": "cities" }), &json!("line")));
    assert_eq!(p["texts"]["en"], "See {table place} and {figure place 2}.");
}

#[test]
fn the_format_keeps_them() {
    let b = read(TEXT).unwrap();
    let once = psefo::format(&b.read[0].document, &b.vocabulary, None);
    for line in
        ["  title pt \"Onde se lê\" en \"Where people read\"", "by city as map \"cities\"", "by year as line", "{figure place 2}"]
    {
        assert!(once.contains(line), "{line}: {once}");
    }
    let again = read(&once).unwrap();
    assert_eq!(psefo::format(&again.read[0].document, &again.vocabulary, None), once);
    assert_eq!(tree(&again).unwrap(), tree(&b).unwrap());
}

#[test]
fn a_reference_to_nothing_is_refused() {
    refused("{table place} e", "{table place 2} e", "E301");
    let both = TEXT.replace("{table place}", "{table place 2}");
    assert!(read(&both).err().unwrap().contains("E303"));
    assert!(read(&TEXT.replace("{figure place 2}", "{figure place 0}")).err().unwrap().contains("E303"));
    assert!(read(&TEXT.replace("{table place}", "{table nowhere}")).err().unwrap().contains("E303"));
    refused("a {figure place 2}", "a figura", "E301");
    refused("{table place} e", "{table place 1 2} e", "E303");
}

#[test]
fn only_a_psefo_sends_its_reader_to_a_table() {
    let section = format!("{TEXT}\nsection where\n  pt \"Veja {{table place}}\" en \"See {{table place}}\"\n  contains place\n");
    assert!(read(&section).err().unwrap().contains("E303"));
}

#[test]
fn a_title_is_held_to_the_rule_of_the_texts() {
    refused("Onde se lê", "Os 12 lugares", "E305");
    refused(" en \"Where people read\"", "", "E301");
    refused("  title pt", "  title pt \"a\" en \"b\"\n  title pt", "E204");
}

#[test]
fn a_drawing_there_is_not_is_refused() {
    refused("as line", "as cloud", "E002");
    refused("as map \"cities\"", "as map", "E002");
    refused("by year as line", "by city over year as line", "E002");
}
