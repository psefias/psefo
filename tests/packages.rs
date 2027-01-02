//! What a text imports by name from the packages that come with the language.
use psefo::{Vocabulary, format, parse};

fn problems(source: &str) -> Vec<(&'static str, String)> {
    parse(source, &Vocabulary::default(), None).problems.into_iter().map(|p| (p.code, p.message)).collect()
}
fn refused(source: &str, code: &str, says: &str) {
    let all = problems(source);
    assert!(all.iter().any(|(c, m)| *c == code && m.contains(says)), "{code} {says}: {all:?}");
}
fn tree(files: &[(&str, &str)]) -> Result<serde_json::Value, String> {
    let files = files.iter().map(|(f, t)| ((*f).to_owned(), (*t).to_owned())).collect();
    psefo::book::tree(&psefo::book::book(files, None, false)?)
}
fn says(text: &str) -> String {
    format!("psefo p\n\n  pt\n    {text}\n")
}

#[test]
fn one_law_is_imported_by_its_name_and_is_written_back() {
    let source = format!("import br.leis.lei_11445\n\n{}", says("A {lei_11445} e a {lei_11445 in_full}."));
    let read = parse(&source, &Vocabulary::default(), None);
    assert!(read.problems.is_empty(), "{:?}", read.problems);
    assert_eq!(format(&read.document, &Vocabulary::default(), None), source);
    let tree = tree(&[("a.psefo", &source)]).unwrap();
    let text = tree["psefos"]["p"].to_string();
    assert!(text.contains("11.445") && !text.contains("{lei_11445"), "{text}");
    assert_eq!(tree["packages"]["br.leis"].as_str().unwrap().len(), 64);
}

#[test]
fn a_law_brings_its_articles_and_what_it_names_and_no_more() {
    let tree = tree(&[("a.psefo", "import br.leis.lei_14026\n")]).unwrap();
    let things = tree["things"].as_object().unwrap();
    assert!(things.contains_key("lei_14026"));
    for t in things.values() {
        let named = t["relations"].as_object().into_iter().flat_map(|r| r.values()).flat_map(|e| e.as_array().unwrap());
        for id in named.chain(t.get("of")) {
            assert!(things.contains_key(id.as_str().unwrap()), "{id} is named and did not come")
        }
    }
    assert!(things.len() < 200, "{}", things.len());
    let one = "import br.leis.lei_11445\n\n".to_owned() + &says("O {lei_11445_art_50}.");
    assert!(problems(&one).is_empty(), "{:?}", problems(&one));
}

#[test]
fn an_import_in_one_file_serves_the_whole_book_and_twice_is_the_same() {
    let (a, b) = ("import br.leis.lei_11445\n", format!("import br.leis.lei_11445\n\n{}", says("A {lei_11445}.")));
    assert!(tree(&[("a.psefo", a), ("b.psefo", &b)]).is_ok());
    assert!(tree(&[("a.psefo", a), ("b.psefo", &says("A {lei_11445}."))]).is_ok());
}

#[test]
fn what_is_not_there_is_refused_with_the_nearest_name() {
    refused("import br.leis.lei_11446\n", "E203", "did you mean \"lei_");
    refused("import br.lei\n", "E203", "the packages are br.leis");
    refused("import br.leisx\n", "E203", "there is no package");
}

#[test]
fn a_law_that_is_not_imported_is_told_its_import() {
    refused(&says("A {lei_11445}."), "E303", "write import br.leis.lei_11445");
    refused(&says("O {lei_11445_art_50}."), "E303", "write import br.leis.lei_11445");
    refused(
        &format!("import br.leis.lei_11445\n\n{}", says("A Lei nº 14.026 vale.")),
        "E307",
        "write import br.leis.lei_14026 and {lei_14026}",
    );
}

#[test]
fn a_name_has_one_meaning() {
    let own = "thing lei_11445 is lei \"1\"\n  source \"Diário Oficial\"\n";
    refused(&format!("import br.leis.lei_11445\n\n{own}"), "E204", "thing lei_11445");
    assert!(tree(&[("a.psefo", "import br.leis.lei_11445\n"), ("b.psefo", own)]).unwrap_err().contains("E204"));
}

#[test]
fn an_import_that_no_text_says_is_warned() {
    let warned = |text: &str| {
        let source = format!("import br.leis.lei_11445\nimport br.leis.lei_14026\n\n{}", says(text));
        let b = psefo::book::book(vec![("a.psefo".into(), source)], None, false).unwrap();
        let all = psefo::book::checked(&b, &psefo::book::NoRows).unwrap().1;
        all.into_iter().filter(|w| w.kind == "import").map(|w| w.text).collect::<Vec<_>>()
    };
    assert_eq!(warned("A {lei_11445_art_50}."), ["import br.leis.lei_14026 is of no use: no text says it"]);
    assert!(warned("A {lei_11445} e a {lei_14026}.").is_empty());
}

/// Each package is whole: it has no problem of its own, and it is written as `psefo fmt` writes it.
#[test]
fn the_packages_are_good_texts() {
    let text = include_str!("../packages/br/leis.psefo");
    let read = parse(text, &Vocabulary::default(), None);
    assert!(read.problems.is_empty(), "{:?}", read.problems);
    assert!(format(&read.document, &Vocabulary::default(), None) == text, "psefo fmt packages/br/leis.psefo");
    for (id, t) in &read.document.vocabulary().things {
        assert!(t.origin.source.is_some() && t.origin.link.is_some(), "{id} has no source or no address");
        let ends: Vec<&String> = t.relations.values().flatten().collect();
        assert!(ends.iter().all(|e| read.document.vocabulary().things.contains_key(*e)), "{id}: {ends:?}");
    }
}

#[test]
fn they_can_be_looked_for() {
    assert!(psefo::pack::list("").starts_with("br.leis  790 things"));
    assert!(psefo::pack::list("11.445").contains("import br.leis.lei_11445  # Lei 11.445/2007"));
}
