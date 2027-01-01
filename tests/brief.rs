//! What a check says in few lines, and the warnings that were missing: a size in words, and the first rows of an order with ties.
use psefo::{
    MemoryRows, Row, Rows,
    book::{Frozen, book, checked},
    warning::{Asked, KINDS, PAGE, Warning, brief},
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
const VOCAB: &str = "universe cities
  from \"yearly\"
  key city
  size 3

measure loans
  from \"yearly\"
  value loans
  unit \"books\"
  during each year

measure digital
  from \"yearly\"
  value digital
  unit \"%\"
  base \"loans\"
  during each year

";
fn data() -> Data {
    let rows = [(1, 2020, 100, 27.7), (1, 2021, 264, 34.1), (2, 2020, 50, 50.0), (3, 2020, 25, 10.0)].map(|(c, y, n, d)| {
        serde_json::from_str(&format!("{{\"city\":{c},\"year\":{y},\"loans\":{n},\"digital\":{d}}}")).unwrap()
    });
    Data(MemoryRows(HashMap::from([("yearly".to_owned(), rows.to_vec())])))
}
fn warned(text: &str) -> Vec<Warning> {
    let d = data();
    let b = book(vec![("a.psefo".into(), format!("{VOCAB}{text}"))], Some(&d), false).unwrap_or_else(|e| panic!("{text}: {e}"));
    checked(&b, &d).unwrap_or_else(|e| panic!("{text}: {e}")).1
}
/// Whether a sentence with this claim behind it is warned of.
fn size(claim: &str, language: &str, text: &str) -> bool {
    let w = warned(&format!("psefo p\n  claim x\n    {claim}\n\n  {language}\n    {text}\n"));
    w.iter().any(|w| w.kind == "size")
}

#[test]
fn the_three_wrong_words_of_real_books_are_seen() {
    let digital = |year: i32, is: &str| format!("digital of city 1, year {year}\n    is {is}%");
    assert!(size(&digital(2020, "27.7"), "pt", "Foram {x}%, mais de um terço do total."));
    assert!(!size(&digital(2021, "34.1"), "pt", "Foram {x}%, mais de um terço do total."));
    let times = "loans of city 1, year 2021\n    is 2.64 times loans of city 1, year 2020";
    assert!(size(times, "pt", "Subiu {x} vezes, quase o triplo."));
    let step = "psefo p\n  claim x\n    change in loans for city 1 from year 2020 to year 2021\n    is 164\n\n  pt\n    Um ciclo ininterrupto, de {x}.\n";
    assert!(warned(step).iter().any(|w| w.kind == "word" && w.text.contains("previous")), "{:?}", warned(step));
}

#[test]
fn a_statement_with_the_size_proves_the_word() {
    let more = "digital of city 1, year 2021\n    is > 33.4%";
    assert!(!size(more, "pt", "É mais de um terço.{=x}"));
    assert!(size(more, "pt", "É menos de um terço.{=x}"));
    assert!(size(more, "pt", "É mais da metade.{=x}"));
    let half = "digital of city 2, year 2020\n    is 50%";
    for (language, text) in [
        ("pt", "É a metade: {x}%."),
        ("en", "It is half of them: {x}%."),
        ("es", "Es la mitad: {x}%."),
        ("fr", "C’est la moitié : {x} %."),
        ("de", "Das ist die Hälfte: {x} %."),
    ] {
        assert!(!size(half, language, text), "{text}");
        assert!(size("digital of city 3, year 2020\n    is 10%", language, text), "{text}");
    }
    let two = "psefo p\n  claim a\n    loans of city 1, year 2020\n    is 100\n\n  claim b\n    loans of city 1, year 2021\n    is 264\n\n  pt\n    De {a} para {b}, WORD.\n";
    let sized = |word: &str| warned(&two.replace("WORD", word)).iter().any(|w| w.kind == "size");
    assert!(!sized("mais que o dobro") && sized("quase o triplo") && sized("mais do triplo"));
    let quoted = "psefo p\n  cited a \"62,3\"\n    source \"Census\"\n\n  pt\n    WORD dos moradores, {a}%.\n";
    let sized = |word: &str| warned(&quoted.replace("WORD", word)).iter().any(|w| w.kind == "size");
    assert!(!sized("Mais da metade") && sized("Mais de um quarto") && sized("Menos da metade"));
    // one of three cities is a third of them
    assert!(!size("1 of 3 cities have digital for year 2020 >= 50%", "en", "One third of them have it.{=x}"));
}

#[test]
fn what_is_not_a_size_is_not_warned_of() {
    let none = "digital of city 3, year 2020\n    is 10%";
    for (language, text) in [
        ("pt", "Na segunda metade do século foram {x}%, no quarto lugar."),
        ("en", "In the first half of the year, half a million people had {x}%."),
        ("pt", "Ao longo de um quarto de século, {x}%."),
        ("fr", "L’autre moitié a {x} %."),
    ] {
        assert!(!size(none, language, text), "{text}");
    }
    let two = warned("psefo p\n\n  pt\n    Metade deles.\n\n  en\n    Half of them.\n");
    let two: Vec<_> = two.iter().filter(|w| w.kind == "size").collect();
    assert!(two.len() == 1 && two[0].text.contains("in pt, en:"), "one warning for a text and its translations: {two:?}");
    assert!(warned("psefo p\n\n  pt\n    Metade deles.\n").iter().any(|w| w.kind == "size"), "no statement at all");
}

fn tied(sql: &str) -> bool {
    let text = format!(
        "database \"lake\"\n  frozen_on 2026-12-31\n\ndataset \"yearly\"\n  source \"Library\"\n  database \"lake\"\n  rows 4\n  rows_sha256 \"{}\"\n  sql\n    {sql}\n",
        psefo::prints::rows(data().rows("yearly"))
    );
    warned(&text).iter().any(|w| w.kind == "tie")
}
#[test]
fn the_first_rows_of_an_order_need_a_key_at_its_end() {
    for sql in [
        "select * from lake.t order by loans desc limit 4",
        "select * from lake.t limit 4",
        "select * from lake.t order by sum(loans) desc limit 4",
        "select * from lake.t order by city limit 4",
        "select * from lake.t order by 3 desc nulls last limit 4",
    ] {
        assert!(tied(sql), "{sql}");
    }
    for sql in [
        "select * from lake.t order by loans desc, city, year limit 4",
        "select * from lake.t order by t.city asc, \"year\" desc limit 4",
        "select * from lake.t order by 3 desc, 1, 2 limit 4",
        "select * from lake.t order by loans desc, code limit 4",
        "select * from lake.t order by loans desc limit 100",
        "select * from lake.t order by loans desc",
        "select * from (select * from lake.t order by loans limit 4)",
    ] {
        assert!(!tied(sql), "{sql}");
    }
}

#[test]
fn the_counts_come_first_then_what_is_wrong_then_each_kind_in_pages() {
    let d = data();
    let text = "psefo p\n  claim x\n    digital of city 1, year 2020\n    is 99%\n\n  pt\n    Foram {x}%.\n\n".to_owned()
        + &"    Sempre foi a metade.\n\n".repeat(PAGE);
    let b = book(vec![("a.psefo".into(), format!("{VOCAB}{text}"))], Some(&d), false).unwrap();
    let (answers, warnings) = checked(&b, &d).unwrap();
    let page = |n, kind: Option<&str>| brief(&answers, &warnings, &Asked { kind: kind.map(str::to_owned), page: n });
    let one = page(1, None).unwrap();
    assert!(!one.ok);
    assert_eq!((one.counts, one.pages, one.lines.len()), ([0, 1, 0], 3, PAGE));
    assert_eq!((one.kinds["size"], one.kinds["word"]), (PAGE, PAGE));
    assert!(one.lines[0].0 == "false" && one.lines[0].1.starts_with("x: 28%"), "{:?}", one.lines[0]);
    assert!(one.lines[1..].iter().all(|(kind, _)| *kind == "size"));
    let said = one.to_string();
    assert!(said.starts_with("0 true, 1 false, 0 unproven\nwarnings: 20 size, 20 word\n"), "{said}");
    assert!(said.ends_with("page 1 of 3: --page 2 for the next\n"), "{said}");
    // the counts are of the book, whatever is asked for
    let words = page(2, Some("word")).unwrap();
    assert_eq!((words.lines.len(), words.pages, words.kinds["size"]), (1, 2, PAGE));
    assert!(page(4, None).is_err());
    let unknown = page(1, Some("nothing")).err().unwrap();
    assert!(KINDS.iter().all(|(k, _)| unknown.contains(k)), "{unknown}");
    assert_eq!(one.json()["summary"]["false"], 1);
}
