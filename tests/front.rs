//! A book says of itself, in its own texts, what its first pages, its cover and a shop say.
use psefo::{
    MemoryRows, Row, Rows,
    book::{Book, Frozen, book, check, tree},
};
use serde_json::json;

struct Nothing(MemoryRows);
impl Rows for Nothing {
    fn rows(&self, data: &str) -> &[Row] {
        self.0.rows(data)
    }
}
impl Frozen for Nothing {
    fn sha(&self, _: &str) -> Option<String> {
        None
    }
}
const FRONT: &str = "book libraries
  written_in pt
  title pt \"Quem lê\" en \"Who reads\"
  subtitle pt \"As bibliotecas\" en \"The libraries\"
  author pt \"Obra coletiva\" en \"A collective work\"
  author pt \"Ana Lima\" en \"Ana Lima\"
  publisher \"City Press\"
  series pt \"Cidades\" en \"Cities\" volume 4
  edition pt \"1ª edição\" en \"1st edition\"
  published 2026-12-20
  isbn \"978-0-00-000000-2\"
  license pt \"Todos os direitos reservados.\" en \"All rights reserved.\"
  credit pt \"Edição\" en \"Editing\" names \"Ana Lima\", \"Rui Melo\"
  colophon pt \"Composto em Serif.\" en \"Set in Serif.\"
  hook pt \"São {city.count} bibliotecas.\" en \"There are {city.count} libraries.\"
  blurb pt \"Um retrato.\" en \"A portrait.\"
  highlight pt \"Todas as cidades\" en \"Every city\"
  cover pt \"Onde se lê?\" en \"Where do people read?\"
  format \"13x21\"
  style \"cream\"
  accent \"#2f4a6b\"
";
const CITED: &str = "\ncited city.count \"twelve\"\n  source \"City report\"\n";
fn read(front: &str) -> Result<Book, String> {
    book(vec![("a.psefo".into(), format!("{front}{CITED}"))], None, true)
}
fn refused(from: &str, to: &str, code: &str) {
    assert!(FRONT.contains(from), "{from}");
    let e = read(&FRONT.replace(from, to)).err().unwrap_or_default();
    assert!(e.contains(code), "{to}: {e}");
}

#[test]
fn the_tree_gives_the_whole_front() {
    let t = tree(&read(FRONT).unwrap()).unwrap();
    let f = &t["front"];
    assert_eq!(f["title"], json!({ "pt": "Quem lê", "en": "Who reads" }));
    assert_eq!(f["authors"][1]["en"], "Ana Lima");
    assert_eq!((&f["volume"], &f["published"], &f["format"]), (&json!(4), &json!("2026-12-20"), &json!("13x21")));
    assert_eq!(f["credits"][0], json!({ "role": { "pt": "Edição", "en": "Editing" }, "names": ["Ana Lima", "Rui Melo"] }));
    assert_eq!(f["highlights"][0]["pt"], "Todas as cidades");
}

#[test]
fn the_format_keeps_it_and_a_book_without_it_is_as_it_was() {
    let b = read(FRONT).unwrap();
    assert_eq!(psefo::format(&b.read[0].document, &b.vocabulary, None), format!("{FRONT}{CITED}"));
    let bare = read("book libraries\n  written_in pt\n").unwrap();
    assert!(tree(&bare).unwrap().get("front").is_none());
}

#[test]
fn what_is_sold_says_no_loose_number() {
    refused("São {city.count} bibliotecas.", "São 12 bibliotecas.", "E305");
    refused("Onde se lê?", "Onde estão as 12?", "E305");
    refused("{city.count} libraries", "{city.other} libraries", "E203");
}

#[test]
fn everything_is_said_in_every_language_of_the_title() {
    refused(" en \"The libraries\"", "", "E301");
    refused(" en \"Editing\"", "", "E301");
    refused("  title pt \"Quem lê\" en \"Who reads\"\n", "", "E103");
    // the texts speak a language the title does not
    let text = format!("{}{CITED}\npsefo a\n\n  fr\n    Bonjour.\n", FRONT);
    let e = book(vec![("a.psefo".into(), text)], None, true).err().unwrap();
    assert!(e.contains("E301") && e.contains("fr"), "{e}");
}

#[test]
fn a_word_given_twice_or_unknown_is_refused() {
    refused("  style \"cream\"\n", "  style \"cream\"\n  style \"blue\"\n", "E204");
    refused("  blurb pt", "  hook pt \"a\" en \"b\"\n  blurb pt", "E204");
    refused("  style \"cream\"", "  smell \"cream\"", "E002");
    refused("2026-12-20", "2026-13-20", "E003");
    refused(" names \"Ana Lima\", \"Rui Melo\"", "", "E103");
}

#[test]
fn a_strong_word_on_the_cover_is_seen() {
    let b = read(&FRONT.replace("A portrait.", "The largest portrait.")).unwrap();
    let w = check(&b, &Nothing(MemoryRows(Default::default()))).unwrap().1;
    assert!(w.iter().any(|w| w.contains("the blurb of the book") && w.contains("the largest")), "{w:?}");
}
