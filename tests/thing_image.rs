//! `image` in a thing: where a picture is, with its credit, its license and its print.
use psefo::{Vocabulary, format, parse};

const PRINT: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
fn text(lines: &str) -> String {
    format!(
        "kind state\n  name pt \"Estado\" en \"State\"\n\nrelation near\n  from state to state\n  says pt \"perto de\" en \"near\"\n\nthing south is state \"South\"\n  source \"Gazette\"\n\nthing north is state \"North\"\n  source \"Gazette\"\n  note \"n\"\n{lines}  near south\n"
    )
}
fn flag(address: &str) -> String {
    format!("  image \"{address}\" credit \"State of North\" license \"CC-BY-4.0\" sha256 \"{PRINT}\"")
}
fn why(source: &str) -> Vec<(&'static str, String)> {
    parse(source, &Vocabulary::default(), None).problems.into_iter().map(|p| (p.code, p.message)).collect()
}

#[test]
fn a_thing_has_its_pictures() {
    let arms = flag("https://example.org/arms.svg").replace("0123", "3210") + " shows pt \"O brasão\" en \"The arms\"\n";
    let source = text(&(flag("https://example.org/flag.svg") + "\n" + &arms));
    let read = parse(&source, &Vocabulary::default(), None);
    assert!(read.problems.is_empty(), "{:?}", read.problems);
    assert_eq!(format(&read.document, &Vocabulary::default(), None), source);
    let north = &read.document.vocabulary().things["north"];
    assert_eq!(north.images.len(), 2);
    assert_eq!((north.images[0].license.as_str(), north.images[1].shows["en"].as_str()), ("CC-BY-4.0", "The arms"));
    let tree = serde_json::to_value(north).unwrap();
    assert_eq!(tree["images"][0]["sha256"], PRINT);
    assert!(serde_json::to_value(&read.document.vocabulary().things["south"]).unwrap().get("images").is_none());
    assert_eq!(serde_json::from_value::<psefo::model::Thing>(tree).unwrap(), **north);
}

#[test]
fn a_picture_without_its_credit_its_license_or_its_print_is_refused() {
    let whole = flag("https://example.org/flag.svg") + "\n";
    assert!(why(&text(&whole)).is_empty());
    for (from, to, code) in [
        (" credit \"State of North\"", "", "E103"),
        (" license \"CC-BY-4.0\"", "", "E103"),
        ("\"CC-BY-4.0\"", "\" \"", "E103"),
        (&format!(" sha256 \"{PRINT}\""), "", "E103"),
        ("89abcdef\"", "89abcde\"", "E003"),
        ("https://example.org/flag.svg", "http://example.org/flag.svg", "E003"),
        ("https://example.org/flag.svg", "flag.svg", "E003"),
    ] {
        assert!(whole.contains(from), "{from}");
        let found = why(&text(&whole.replacen(from, to, 1)));
        assert_eq!(found.first().map(|p| p.0), Some(code), "{from} -> {to}: {found:?}");
    }
    assert_eq!(why(&text(&(whole.clone() + &whole)))[0].0, "E204");
    assert_eq!(why("relation image\n  from a to a\n  says en \"x\"\n")[0].0, "E003");
}
