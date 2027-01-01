//! What the people who make a book keep of it: every block of the desk is read, written back the same, and checked.
use psefo::{Vocabulary, book, desk, format, parse};

const BOOK: &str = r#"book small
  written_in pt
  contains one
  title pt "Pequeno" en "Small"

part one pt "Parte" en "Part"
  contains first

section first
  pt "Um" en "One"
  contains opening

psefo opening
  title pt "A prefeitura" en "The city hall"
  pt "A prefeitura paga o Bolsa Família."
  en "The city hall pays the Bolsa Família."
"#;
const DESK: &str = r##"glossary finance
  entry pt "prefeitura", "prefeituras" en "city hall" gloss because "The office, not the building."
  keep "Bolsa Família", "Comex Stat"
  note "Shared by every book of finance."

review facts_1
  of opening
  as facts
  written_by "Checagem" at 2026-12-31
  finding "The year is missing." in opening severity minor state fixed
  finding "Too long." state dismissed because "It is one sentence."
  verdict ready

correction paying
  of opening
  was "A prefeitura recebe"
  now "A prefeitura paga"
  because "The rows say who pays."
  written_by "Checagem" at 2026-12-31

question title_1
  of small
  asks "Keep the title?"
  option "Pequeno"
  option "Menor"
  answer "Pequeno" written_by "Autora" at 2026-12-31

pitch small
  shelf "Estado e orçamento"
  shape "essay"
  central "Who pays?"
  summary "A small book."
  audience "journalists"
  territory "Brasil"
  period "1997 a 2025"
  unit "município"
  outside "imports"
  question "Who pays the most?" data "loans", "cities" state exists
  source "Tesouro Nacional" link "https://example.org"
  part "Loans" chapters "Who lends", "Who pays"
  lacks "The loans of 1996."
  risk "Confusing who pays with who receives."
  drawing "A safe with its door open."
  trim "13x21"
  words 66_000
  approved_by "Autora" at 2026-12-31

plan first
  words 2500
  says "Who pays, and since when."
  data "loans"

listing small
  imprint "Psefia"
  stage review
  edition 1 revision 4
  short pt "Curto" en "Short"
  keyword pt "finanças" en "finance"
  subject "POL024000" scheme "BISAC"
  readers "01" scheme "ONIX 28"
  cip "Pending"
  product "epub" isbn "978-85-359-0277-8" pages 500 trim "13x21" published 2026-12-31 accessible "11", "22" summary "Tagged PDF."

jacket small
  lead pt "O livro" en "The book"
  title pt "pequeno" en "small"
  under pt "2026" en "2026"
  accent "#3f5f2a"
  ink "#12333f"
  revision 4
  art "cover/scene.jpg"

collection laws
  title pt "Leis" en "Laws"
  under pt "Medidas" en "Measured"
  author "Autora"
  license "All rights reserved"
  book small volume 1
  volume "II" title "A escada" period "2003–2010" holds "AC; AP" pages 232 spine "23.7 mm" accent "#3f5f2a"
  shop "amazon_kdp" formats "epub" because "No exclusive sale."

agenda ideas
  ask "Do rich cities vote otherwise?" volume "0" thread "Method" theme "Economy" law "EC 15/1996" crosses "GDP × vote" data "cities" stage "Wave A" method "regression"

house rules
  never "datatech", "acme" because "It is another company."
  never "PT", "PL" exact only listing because "A shop names no party."
  never "delve" in en because "Nobody says it."

script freeze
  language python
  reads "cities.csv"
  code
    import sys

    print("a  b")

file "cities.csv"
  source "IBGE" link "https://example.org/a.csv" accessed 2026-12-31
  sha256 "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"

asset "cover/scene.jpg"
  sha256 "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
  alt pt "Uma praça" en "A square"
  license "CC BY 4.0"
  credit "Natália"
"##;
const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn read(more: &str) -> Result<book::Book, String> {
    book::book(vec![("book.psefo".into(), format!("{BOOK}\n{more}"))], None, true)
}
fn warned(more: &str) -> Vec<String> {
    desk::warnings(&read(more).unwrap())
}
fn problem(text: &str) -> &'static str {
    parse(text, &Vocabulary::default(), None).problems.first().map_or("none", |p| p.code)
}

#[test]
fn every_block_is_written_back_as_it_was() {
    let read = parse(DESK, &Vocabulary::default(), None);
    assert_eq!(read.problems.iter().map(|p| format!("{p:?}")).collect::<Vec<_>>(), Vec::<String>::new());
    assert_eq!(format(&read.document, &Vocabulary::default(), None), DESK);
    let kinds: std::collections::HashSet<_> = read.document.desk().iter().map(|(_, d)| d.kind).collect();
    // `translation` needs the print of a text, and has its own test
    assert_eq!(kinds.len(), desk::SHEETS.len() - 1);
}
#[test]
fn the_grammar_says_every_word_of_the_table() {
    for s in desk::SHEETS {
        let start = psefo::GRAMMAR.find(&format!("\n{} ", s.kind)).unwrap_or_else(|| panic!("{}", s.kind));
        let rule = &psefo::GRAMMAR[start..start + psefo::GRAMMAR[start..].find(" ;").unwrap()];
        for l in s.lines {
            assert!(l.word == "note" || rule.contains(&format!("\"{}\"", l.word)), "{} {}", s.kind, l.word);
            l.then.iter().for_each(|t| assert!(rule.contains(&format!("\"{}\"", t.word)), "{} {}", s.kind, t.word))
        }
    }
}
#[test]
fn a_whole_book_has_nothing_to_look_at_and_its_reader_sees_no_desk() {
    let b = read(DESK).unwrap();
    assert_eq!(desk::warnings(&b), Vec::<String>::new());
    let tree = book::tree(&b).unwrap();
    assert_eq!(tree["desk"]["plan"]["first"]["words"][0]["value"], 2500);
    let schema = jsonschema::validator_for(&serde_json::from_str(psefo::SCHEMA).unwrap()).unwrap();
    let errors: Vec<_> = schema.iter_errors(&tree).map(|e| e.to_string()).collect();
    assert_eq!(errors, Vec::<String>::new());
    assert!(book::published(tree).get("desk").is_none());
}
#[test]
fn a_term_said_otherwise_and_a_name_that_changed_are_told() {
    let w = warned("glossary g\n  entry pt \"prefeitura\" en \"municipal government\"\n  keep \"Bolsa Família\"\n");
    assert_eq!(w, ["\"prefeitura\" is \"municipal government\" in en, and 1 text(s) say it otherwise: opening"]);
    // an ending is still the term: a plural, a case
    assert_eq!(warned("glossary g\n  entry pt \"prefeitura\" en \"city hal\"\n"), Vec::<String>::new());
    let changed = format!("{BOOK}\nglossary g\n  keep \"Bolsa Família\"\n").replace("the Bolsa Família", "the Family Grant");
    let b = book::book(vec![("b".into(), changed)], None, true).unwrap();
    assert_eq!(desk::warnings(&b).len(), 1);
}
#[test]
fn a_translation_of_an_older_text_is_told() {
    let now = desk::source_print(&read("").unwrap(), "opening").unwrap();
    let kept = format!("translation opening\n  into en from \"{now}\" written_by \"Tradução\"\n  into de from \"{A}\"\n");
    assert_eq!(warned(&kept), ["opening changed after it was translated: look again at de"]);
    let text = format!("{BOOK}\n{kept}").replace("prefeitura paga", "prefeitura pagou");
    let b = book::book(vec![("b".into(), text)], None, true).unwrap();
    assert_eq!(desk::warnings(&b), ["opening changed after it was translated: look again at en, de"]);
}
#[test]
fn what_is_open_is_told() {
    let w = warned(
        "question q\n  of small\n  asks \"Which?\"\n\ncorrection c\n  of opening\n  was \"A prefeitura paga\"\n  now \"x\"\n  because \"y\"\n",
    );
    assert_eq!(w, ["question q has no answer: Which?", "correction c was not made: the text still says \"A prefeitura paga\""]);
}
#[test]
fn what_cannot_be_is_refused() {
    let review = "review r\n  of opening\n  as facts\n  written_by \"x\" at 2026-12-31\n";
    assert_eq!(problem(&format!("{review}  finding \"a\" state open\n  verdict ready\n")), "E003");
    assert_eq!(problem(&format!("{review}  finding \"a\" state dismissed\n")), "E003");
    assert_eq!(problem(&format!("{review}  finding \"a\" state maybe\n")), "E002");
    assert_eq!(problem(&format!("{review}  verdict ready\n  verdict ready\n")), "E204");
    assert_eq!(problem("review r\n  of opening\n"), "E103");
    assert_eq!(problem("question q\n  of small\n  asks \"a\"\n  answer \"b\"\n"), "E103");
    assert_eq!(problem("listing l\n  product \"epub\" isbn \"978-85-359-0277-9\"\n"), "E003");
    assert_eq!(problem("glossary g\n  entry pt \"só\"\n"), "E003");
    assert!(read("glossary g\n  entry pt \"SINESP\" gloss because \"A name.\"\n\nplan small\n  note \"Order.\"\n").is_ok());
    assert_eq!(problem("glossary g\n  other \"só\"\n"), "E002");
    let refused = |t: &str| read(t).err().unwrap()[..4].to_owned();
    assert_eq!(refused("plan nowhere\n  words 10\n"), "E203");
    assert_eq!(refused("question q\n  of nowhere\n  asks \"a\"\n"), "E203");
    assert_eq!(refused(&format!("translation nowhere\n  into en from \"{A}\"\n")), "E203");
    assert_eq!(refused("house h\n  never \"city hall\" in en because \"x\"\n"), "E701");
    // a word that only the shop may not print: the text says it, the description does not
    let shop = |short: &str| {
        format!(
            "house h\n  never \"prefeitura\" only listing because \"x\"\n\nlisting small\n  short pt \"{short}\" en \"Short\"\n"
        )
    };
    assert_eq!(refused(&shop("Uma prefeitura")), "E701");
    // an acronym is its capital letters: "A" is a party, and "a" is a word
    let exact = |term: &str| format!("house h\n  never \"{term}\" exact in pt because \"x\"\n");
    assert!(read(&exact("PAGA")).is_ok() && refused(&exact("paga")) == "E701");
    assert!(read(&shop("Curto")).is_ok());
    assert_eq!(refused("house h\n  never \"acme\" because \"x\"\n\njacket small\n  title pt \"Acme\" en \"Small\"\n"), "E701");
    assert!(read("house h\n  never \"city hall\" in pt because \"x\"\n").is_ok());
    assert!(read("house h\n  never \"prefeit\" because \"x\"\n").is_ok(), "part of a word is not the word");
}
#[test]
fn a_computed_dataset_says_what_it_read() {
    let data = |print: &str| {
        format!(
            "file \"a.csv\"\n  source \"x\"\n  sha256 \"{B}\"\n\nscript s\n  language python\n  code\n    run()\n\ndataset \"base\"\n  source \"x\"\n  rows 1\n  rows_sha256 \"{A}\"\n  latest year\n\ndataset \"made\"\n  source \"x\"\n  rows 1\n  rows_sha256 \"{B}\"\n  made_by s\n  reads \"base\" print \"{print}\"\n  reads \"a.csv\" print \"{B}\"\n  fixed because \"The law ended.\"\n"
        )
    };
    let b = read(&data(A)).unwrap();
    assert_eq!(book::tree(&b).unwrap()["datasets"]["made"]["madeBy"], "s");
    let p = parse(&data(A), &Vocabulary::default(), None).document;
    let again = format(&p, &Vocabulary::default(), None);
    assert_eq!(parse(&again, &Vocabulary::default(), None).document.datasets(), p.datasets());
    assert!(read(&data(B)).err().unwrap().starts_with("E405"));
    assert!(read(&data(A).replace("reads \"base\"", "reads \"gone\"")).err().unwrap().starts_with("E203"));
    assert!(read(&data(A).replace("reads \"base\"", "reads \"made\"")).err().unwrap().contains("reads itself"));
    assert!(read(&data(A).replace("made_by s", "made_by other")).err().unwrap().starts_with("E203"));
}
#[test]
fn a_cited_number_is_a_number() {
    let text = "cited rate 40.5\n  source \"IBGE\"\n\ncited people 1_234_567\n  source \"IBGE\"\n";
    let read = parse(text, &Vocabulary::default(), None);
    assert!(read.problems.is_empty());
    let e = read.document.entries()["rate"].clone();
    assert_eq!((e.value, e.decimals), (Some(serde_json::json!(40.5)), Some(1)));
    assert_eq!(format(&read.document, &Vocabulary::default(), None), text);
    assert_eq!(problem("cited rate 40.5%\n  source \"IBGE\"\n"), "E201");
}
#[test]
fn the_files_a_book_names_are_the_ones_that_are_there() {
    let text = format!("asset \"a.jpg\"\n  sha256 \"{A}\"\n");
    let b = read(&text).unwrap();
    assert_eq!(desk::files(&b, |_| Ok(A.into())), Ok(1));
    assert!(desk::files(&b, |_| Ok(B.into())).unwrap_err().starts_with("E402"));
    assert!(desk::files(&b, |_| Err("gone".into())).unwrap_err().contains("gone"));
    for path in ["/etc/a.csv", "../a.csv", "data/../../a.csv"] {
        let b = read(&format!("file \"{path}\"\n  source \"x\"\n  sha256 \"{A}\"\n")).unwrap();
        assert!(desk::files(&b, |_| Ok(A.into())).unwrap_err().contains("outside the folder"), "{path}");
    }
}
#[test]
fn who_translates_says_from_what_and_a_stale_one_waits_to_be_read_again() {
    let told = |text: String, again: &[String]| {
        let b = book::book(vec![("b".into(), text)], None, true).unwrap();
        let t = desk::translated(&b, &book::NoRows, Some("Tradução"), "2026-12-31", again).unwrap();
        (t.told, t.changed.into_iter().next().map(|(_, text)| text))
    };
    let (n, text) = told(BOOK.into(), &[]);
    assert_eq!(n, 4, "the book, the part, the section and the psefo");
    let text = text.unwrap();
    let warned = |t: &str| desk::warnings(&book::book(vec![("b".into(), t.into())], None, true).unwrap());
    assert_eq!(warned(&text), Vec::<String>::new());
    assert_eq!(told(text.clone(), &[]), (0, None));
    let changed = text.replace("prefeitura paga", "prefeitura pagou");
    assert_eq!(warned(&changed).len(), 1);
    assert_eq!(told(changed.clone(), &[]).0, 0, "a stale one is not hidden");
    let (n, text) = told(changed, &["opening".into()]);
    assert_eq!((n, warned(&text.unwrap())), (1, vec![]));
}

#[test]
fn two_glossaries_with_one_term_accept_the_forms_of_both() {
    let house = "glossary house\n  entry pt \"prefeitura\" en \"municipal government\"\n";
    let own = "\nglossary own\n  entry pt \"prefeitura\" en \"city hall\"\n";
    assert_eq!(warned(house).len(), 1);
    assert!(warned(&format!("{house}{own}")).is_empty());
}

#[test]
fn a_book_of_a_collection_is_followed_by_a_volume() {
    // `volume` is the number of the book when a number follows, and another volume when a text does
    let text = "collection laws\n  title pt \"Leis\"\n  book small\n  volume \"II\" title \"A escada\"\n";
    let read = psefo::parse(text, &psefo::Vocabulary::default(), None);
    assert!(read.problems.is_empty(), "{:?}", read.problems);
    assert_eq!(psefo::format(&read.document, &psefo::Vocabulary::default(), None), text);
}
