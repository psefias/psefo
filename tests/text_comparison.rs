//! Two texts compared: the tree a program writes, the prints and the evidence.
//! The verdicts are in conformance/cases.json.
use psefo::{Document, Entry, Evaluator, MemoryRows, Verdict, Vocabulary, parse};
use serde_json::{Value, json};

const TEXT: &str = r#"period p
  covers 2026
  name en "2026"

universe items
  from "items"
  key id
  label id
  size 3
  name en "items"

measure made_with
  from "items"
  value made_with
  unit "text"
  during p
  name en "made with"

measure current
  from "now"
  value current
  unit "text"
  during p
  name en "current"

measure party
  from "votes"
  leader_of party by votes
  unit "text"
  base "votes"
  during p
  name en "party"

measure winner
  from "result"
  value party
  unit "text"
  base "votes"
  during p
  name en "winner"

claim each
  all 3 items
  have made_with is equal_to current
"#;

fn rows() -> MemoryRows {
    let of = |v: Value| serde_json::from_value(v).unwrap();
    MemoryRows(
        [
            ("items", json!([{"id": "a", "made_with": "1"}, {"id": "b", "made_with": "2"}, {"id": "c", "made_with": "3"}])),
            ("now", json!([{"id": "a", "current": "1"}, {"id": "b", "current": "9"}, {"id": "c", "current": "3"}])),
            (
                "votes",
                json!([
                    {"id": "a", "party": "X", "votes": 5}, {"id": "a", "party": "Y", "votes": 5},
                    {"id": "b", "party": "X", "votes": 7}, {"id": "b", "party": "Y", "votes": 5}
                ]),
            ),
            ("result", json!([{"id": "a", "party": "X"}, {"id": "b", "party": "X"}])),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), of(v)))
        .collect(),
    )
}
fn read(text: &str) -> Document {
    let read = parse(text, &Vocabulary::default(), Some(&rows()));
    assert_eq!(read.problems, []);
    read.document
}
fn answer(text: &str) -> psefo::Evaluation {
    let d = read(text);
    let (v, entries, rows) = (d.vocabulary(), d.entries(), rows());
    Evaluator::new(&v, &entries, &rows).evaluate(entries.values().last().unwrap())
}
fn claim(statement: &str) -> String {
    format!("{TEXT}\nclaim t\n  {statement}\n")
}
/// The codes and messages for a tree changed by a program.
fn refused(statement: &str, change: impl Fn(&mut Value)) -> Vec<(&'static str, String)> {
    let d = read(&claim(statement));
    let (v, entries) = (d.vocabulary(), d.entries());
    let mut tree = serde_json::to_value(&entries["t"]).unwrap();
    change(&mut tree);
    let e: Entry = serde_json::from_value(tree).unwrap();
    psefo::rules::diagnose(&v, &entries, &e).into_iter().map(|d| (d.code, d.message)).collect()
}

#[test]
fn the_ones_that_differ_are_named() {
    let e = answer(TEXT);
    assert_eq!((e.verdict, e.result.as_str()), (Verdict::False, "2 of 3"));
    assert_eq!(e.evidence, ["missing b"]);
}

#[test]
fn the_two_texts_are_shown() {
    let e = answer(&claim("made_with of \"b\" in items\n  is equal_to\n  current of \"b\" in items"));
    assert_eq!((e.verdict, e.result.as_str()), (Verdict::False, "2 against 9"));
}

#[test]
fn a_tie_is_equal_only_to_the_same_names() {
    for (who, right, want) in [("a", "winner", Verdict::False), ("b", "winner", Verdict::True), ("a", "party", Verdict::True)] {
        let said = |word: &str| claim(&format!("party of \"{who}\" in items\n  is {word}\n  {right} of \"{who}\" in items"));
        assert_eq!(answer(&said("equal_to")).verdict, want, "{who} {right}");
        let other = if want == Verdict::True { Verdict::False } else { Verdict::True };
        assert_eq!(answer(&said("different_from")).verdict, other, "{who} {right}");
    }
}

#[test]
fn the_tree_says_the_relation_and_the_other_measure() {
    let tree = serde_json::to_value(&read(TEXT).entries()["each"]).unwrap();
    assert_eq!(tree["claim"]["where"], json!([{ "measure": "made_with", "against": { "is": "equal", "measure": "current" } }]));
}

#[test]
fn the_prints_cover_the_other_measure_and_its_table() {
    let d = read(TEXT);
    let (v, entries) = (d.vocabulary(), d.entries());
    let c = entries["each"].claim.as_ref().unwrap();
    assert!(psefo::prints::tables(&v, c).contains(&"now".to_owned()));
    let mut other = v.clone();
    other.measures["current"].column = Some("another".into());
    assert_ne!(psefo::prints::measures(&v, c), psefo::prints::measures(&other, c));
}

#[test]
fn a_tree_that_no_text_writes_is_refused() {
    let each = "all 3 items\n  have made_with is equal_to current";
    let at = |t: &mut Value, k: &str, v: Value| t["claim"]["where"][0][k] = v;
    assert_eq!(refused(each, |_| {}), []);
    assert_eq!(refused(each, |t| at(t, "against", json!({ "is": "greater", "measure": "current" })))[0].0, "E209");
    assert_eq!(refused(each, |t| at(t, "is", json!("1")))[0].0, "E210");
    assert_eq!(refused(each, |t| at(t, "decimals", json!(1)))[0].0, "E210");
    let unknown = refused(each, |t| at(t, "against", json!({ "is": "equal", "measure": "nobody" })));
    assert_eq!(unknown[0].0, "E203", "{unknown:?}");
    let row = "all 3 items\n  have some row (made_with is equal_to made_with)";
    let two = refused(row, |t| t["claim"]["where"][0]["row"][0]["against"]["measure"] = json!("current"));
    assert_eq!(two[0].0, "E209", "one row reads one table: {two:?}");
}

#[test]
fn two_movements_are_not_texts() {
    let text = TEXT.split("claim each").next().unwrap().to_owned()
        + "measure stock\n  from \"stock\"\n  sum amount\n  unit \"boxes\"\n  during each year\n  name en \"stock\"\n\nclaim t\n  \
           rise in stock from year 2024 to year 2025\n  is equal_to\n  rise in stock from year 2025 to year 2026\n";
    let d = read(&text);
    let (v, entries) = (d.vocabulary(), d.entries());
    let mut tree = serde_json::to_value(&entries["t"]).unwrap();
    assert_eq!(psefo::rules::diagnose(&v, &entries, &entries["t"]).len(), 0);
    tree["claim"]["is"] = json!("different");
    let e: Entry = serde_json::from_value(tree).unwrap();
    assert_eq!(psefo::rules::diagnose(&v, &entries, &e)[0].code, "E209");
}

#[test]
fn a_text_has_no_summary() {
    let said = refused("made_with of \"a\" in items\n  is equal_to\n  current of \"a\" in items", |t| {
        t["claim"]["left"] = json!({ "summary": "median", "measure": "made_with", "over": "items" })
    });
    assert_eq!(said[0].0, "E209", "{said:?}");
}
