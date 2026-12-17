//! Entries put in the texts by a program: only their blocks change, and nothing is lost in silence.
use psefo::book::{Book, book, put, tree};
use serde_json::{Value, json};

const A: &str = "# the first file\ndefaults\n  source \"Public Registry\"\n  written_by \"editor\"\n\ndataset \"city\"\n  source \"Public Registry\"\n  rows 1\n  sha256 \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"\n\n# kept as it is\nqueried   a.one 10\n  sql\n    select people from \"city\"\n\nqueried a.two 2\n  sql\n    select 2\n\n# at the end\n";
fn read(files: &[(&str, &str)]) -> Book {
    book(files.iter().map(|(f, t)| (f.to_string(), t.to_string())).collect(), None, true).unwrap()
}
fn change(b: &Book, changes: Value) -> Result<Vec<(String, String)>, String> {
    put(b, &serde_json::from_value(changes).unwrap())
}
fn check(value: Value, ok: bool, frozen: bool) -> Value {
    json!({ "by": "checker", "at": "2026-12-16T13:58:19.026Z", "value": value, "ok": ok, "note": "", "frozen": frozen })
}
fn two() -> Value {
    json!({ "value": 2, "decimals": 0, "query": "select 2", "source": "Public Registry", "by": "editor" })
}

#[test]
fn a_check_becomes_the_record_and_touches_nothing_else() {
    let b = read(&[("a.psefo", A)]);
    let new = change(&b, json!({ "a.two": { "entry": two(), "check": check(json!(2.04), true, false) } })).unwrap();
    let text = &new[0].1;
    assert!(
        text.starts_with(A.trim_end())
            && text.contains("\nrecord a.two\n  true at 2026-12-16T13:58:19.026Z engine \"checker\"\n  result \"2.04\"\n"),
        "{text}"
    );
    let t = tree(&read(&[("a.psefo", text)])).unwrap();
    assert_eq!(
        t["numbers"]["a.two"]["check"],
        json!({ "by": "checker", "at": "2026-12-16T13:58:19.026Z", "value": 2.04, "ok": true })
    );
    assert_eq!(t["numbers"]["a.two"]["record"], "recorded");
    // again the same: nothing to write
    assert_eq!(
        change(&read(&[("a.psefo", text)]), json!({ "a.two": { "entry": two(), "check": check(json!(2.04), true, false) } }))
            .unwrap(),
        vec![]
    );
}
#[test]
fn only_a_check_on_the_frozen_rows_says_which_rows_it_read() {
    let b = read(&[("a.psefo", A)]);
    let one = json!({ "value": 10, "decimals": 0, "query": "select people from \"city\"", "source": "Public Registry", "by": "editor" });
    for frozen in [true, false] {
        let new = change(&b, json!({ "a.one": { "entry": one, "check": check(json!(10), true, frozen) } })).unwrap();
        assert_eq!(new[0].1.contains("print data"), frozen)
    }
}
#[test]
fn an_entry_goes_to_the_file_of_its_text_and_may_leave() {
    let b = read(&[("a.psefo", A), ("x/b.psefo", "book b\n  written_in en\n")]);
    let new = json!({ "value": "Beta", "kind": "label", "query": "select 'Beta'", "source": "Statistics Bureau", "by": "editor", "ranAt": "2026-12-13T23:13:34.049Z" });
    let out = change(&b, json!({ "b.name": { "entry": new }, "a.one": null })).unwrap();
    assert_eq!(out.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["a.psefo", "x/b.psefo"]);
    assert!(!out[0].1.contains("a.one") && out[0].1.contains("# at the end") && out[0].1.contains("a.two 2"), "{}", out[0].1);
    let files: Vec<(&str, &str)> = out.iter().map(|(f, t)| (f.as_str(), t.as_str())).collect();
    let t = tree(&read(&files)).unwrap();
    assert_eq!(
        (&t["numbers"]["b.name"]["value"], &t["numbers"]["b.name"]["ranAt"], &t["numbers"]["b.name"]["record"]),
        (&json!("Beta"), &json!("2026-12-13T23:13:34.049Z"), &Value::Null)
    );
}
#[test]
fn what_cannot_be_kept_is_refused() {
    let b = read(&[("a.psefo", A)]);
    let with = |k: &str, v: Value| {
        let mut e = two();
        e[k] = v;
        change(&b, json!({ "a.two": { "entry": e } }))
    };
    assert!(with("color", json!("red")).unwrap_err().contains("no \"color\""));
    assert!(with("prelude", json!("gone")).unwrap_err().contains("no prelude \"gone\""));
    let day = json!({ "by": "checker", "at": "2026-12-16", "value": 2, "ok": true });
    assert!(change(&b, json!({ "a.two": { "entry": two(), "check": day } })).unwrap_err().contains("moment"));
    assert!(change(&b, json!({ "a.three": null })).unwrap_err().contains("no a.three"));
}
#[test]
fn a_changed_prelude_makes_the_record_stale() {
    let text = "prelude \"p\"\n  sql\n    create view v as select 1\n\nqueried a.one 1\n  source \"Public Registry\"\n  after \"p\"\n  sql\n    select * from v\n";
    let e = json!({ "value": 1, "decimals": 0, "query": "select * from v", "source": "Public Registry", "prelude": "p" });
    let new =
        change(&read(&[("a.psefo", text)]), json!({ "a.one": { "entry": e, "check": check(json!(1), true, false) } })).unwrap();
    let state = |t: &str| tree(&read(&[("a.psefo", t)])).unwrap()["numbers"]["a.one"]["record"].clone();
    assert_eq!(state(&new[0].1), "recorded");
    assert_eq!(state(&new[0].1.replace("as select 1", "as select 2")), "stale");
}
#[test]
fn an_entry_changed_without_a_check_loses_its_record() {
    // in the middle of a file, and as its last two blocks
    for text in [A, A.trim_end().trim_end_matches("# at the end")] {
        let b = read(&[("a.psefo", text)]);
        let checked = change(&b, json!({ "a.two": { "entry": two(), "check": check(json!(2), true, false) } })).unwrap();
        assert!(checked[0].1.contains("record a.two"));
        let mut three = two();
        three["value"] = json!(3);
        let new = change(&read(&[("a.psefo", &checked[0].1)]), json!({ "a.two": { "entry": three } })).unwrap();
        assert!(new[0].1.contains("a.two 3") && !new[0].1.contains("record"), "{}", new[0].1);
    }
}
#[test]
fn a_check_says_the_version_it_ran_on() {
    let text = format!("database \"archive@2026-12-15\"\n  frozen_on 2026-12-15\n\n{A}");
    let b = read(&[("a.psefo", &text)]);
    let on = |v: &str| {
        let mut c = check(json!(2), true, true);
        c["database"] = json!(v);
        change(&b, json!({ "a.two": { "entry": two(), "check": c } }))
    };
    let new = on("archive@2026-12-15").unwrap();
    assert!(new[0].1.contains("\n  database \"archive@2026-12-15\"\n"), "{}", new[0].1);
    let t = tree(&read(&[("a.psefo", &new[0].1)])).unwrap();
    assert_eq!(t["numbers"]["a.two"]["check"]["database"], json!("archive@2026-12-15"));
    assert!(on("archive@2026-12-13").unwrap_err().contains("no such database"));
}
