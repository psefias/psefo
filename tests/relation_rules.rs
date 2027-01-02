//! What a relation says of itself: it is there from both sides, a thing has one at a time, and nothing comes back by it.
use psefo::book::{self, Book, NoRows};
use psefo::rows::Rows;

const WORLD: &str = r#"
kind country
  name en "country"

kind money
  name en "money"

relation beside
  from country to country
  says en "is beside"
  symmetric

relation uses
  from country to money
  says en "uses"
  one_at_a_time

relation follows
  from country to country
  says en "comes after"
  inverse before en "comes before"
  no_cycle

thing crown is money "Crown"
  source "List"

thing mark is money "Mark"
  source "List"

thing harbor is country "Harbor"
  source "List"
  beside ridge, valley from 2000-01-01
  uses crown until 1998-12-31
  uses mark from 1999-01-01

thing ridge is country "Ridge"
  source "List"
  follows harbor

thing valley is country "Valley"
  source "List"
  follows ridge
"#;
fn book(text: &str) -> Result<Book, String> {
    book::book(vec![("a.psefo".into(), text.into())], None, false)
}
fn pairs(table: &str, a: &str, b: &str) -> Vec<String> {
    let measure = format!("\nperiod y\n  covers 2024\n\nmeasure m\n  from {table}\n  value {a}\n  unit \"text\"\n  during y\n");
    let b_ = book(&format!("{WORLD}{measure}")).unwrap();
    let all = b_.catalogue.over(&NoRows);
    all.rows(table).iter().map(|r| format!("{} {}", r[a].as_str().unwrap_or("-"), r[b].as_str().unwrap_or("-"))).collect()
}
fn wrong(a: &str, b: &str) -> String {
    let text = WORLD.replace(a, b);
    assert_ne!(text, WORLD);
    book(&text).err().unwrap_or_default()
}

#[test]
fn what_is_written_from_one_side_is_there_from_both() {
    assert_eq!(pairs("relation beside", "from", "to"), ["harbor ridge", "harbor valley", "ridge harbor", "valley harbor"]);
    assert!(pairs("relation beside on 1999-01-01", "from", "to").is_empty());
    // from ridge to valley, by harbor
    assert!(pairs("paths beside", "from", "to").contains(&"ridge valley".to_owned()));
    assert_eq!(pairs("things country on 2020-01-01", "id", "uses"), ["harbor mark", "ridge -", "valley -"]);
    let twice = wrong("  follows harbor\n", "  follows harbor\n  beside harbor\n");
    assert!(twice.contains("E204") && twice.contains("harbor says it of ridge already"), "{twice}");
}

#[test]
fn a_text_says_it_from_either_side() {
    for slot in ["harbor.beside.ridge", "ridge.beside.harbor"] {
        let text = format!("{WORLD}\npsefo p\n  en\n    Here it is: {{{slot}}}.\n");
        let all = book(&text).map(|_| ()).err().unwrap_or_default();
        assert!(!all.contains("E303"), "{all}");
    }
    let none = book(&format!("{WORLD}\npsefo p\n  en\n    Here it is: {{ridge.beside.valley}}.\n")).err().unwrap_or_default();
    assert!(none.contains("E303"), "{none}");
}

#[test]
fn two_at_a_time_are_refused() {
    let both = wrong("until 1998-12-31", "until 2001-12-31");
    assert!(both.contains("harbor has uses crown and uses mark on one day"), "{both}");
    let ever = wrong("  uses crown until 1998-12-31\n  uses mark from 1999-01-01\n", "  uses crown, mark\n");
    assert!(ever.contains("E204") && ever.contains("on one day"), "{ever}");
}

#[test]
fn a_circle_is_refused_with_its_way() {
    let round = wrong("  uses crown until", "  follows valley\n  uses crown until");
    assert!(round.contains("E003") && round.contains("follows comes back to where it began: "), "{round}");
    assert!(["harbor, valley, ridge, harbor"].iter().any(|w| round.contains(w)), "{round}");
    assert_eq!(round.matches("comes back").count(), 1, "{round}");
}

#[test]
fn rules_that_do_not_go_together_are_refused() {
    let no = |a: &str, b: &str, why: &str| {
        let got = wrong(a, b);
        assert!(got.contains(why), "{got}");
    };
    no("  symmetric\n", "  symmetric\n  no_cycle\n", "always comes back");
    no("  symmetric\n", "  inverse near en \"is near\"\n  symmetric\n", "it has no inverse");
    no("  one_at_a_time\n", "  symmetric\n", "the same kinds");
}

#[test]
fn the_text_is_written_back() {
    let b = book(WORLD).unwrap();
    let text = psefo::format(&b.all, &b.vocabulary, None);
    for line in ["  symmetric\n", "  one_at_a_time\n", "  no_cycle\n"] {
        assert!(text.contains(line), "{text}");
    }
    let again = book(&text).unwrap();
    assert_eq!(psefo::format(&again.all, &again.vocabulary, None), text);
}
