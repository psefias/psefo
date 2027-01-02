//! The command line over a small book: record, read without the data, stale claims, signatures, queries.
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
};

const WORDS: &str = r#"book small
  written_in en

database "v1"
  frozen_on 2026-11-18
  sql
    create view records as select 1;

dataset "city"
  source "Public Registry"
  database "v1"
  rows 2
  sha256 "SHA"
  sql
    select *
    from records where region = '{{REGION}}'

period now
  covers 2026

universe cities
  from "city"
  key id
  label name
  size 2

measure people
  from "city"
  value people
  unit "people"
  during now
"#;
const CLAIMS: &str = "claim a.one\n  people of \"Alfa\" in cities\n  is 10\n\nclaim a.two\n  \"Beta\" is 1st highest\n  of 2 cities\n  by people\n  without_ties\n";
const ROWS: &str = "{\"id\":1,\"name\":\"Alfa\",\"people\":10}\n{\"id\":2,\"name\":\"Beta\",\"people\":30}\n";

struct Book(PathBuf);
impl Book {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("psefo-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("data")).unwrap();
        let b = Self(dir);
        b.write("data/city.jsonl", ROWS);
        b.write("words.psefo", &WORDS.replace("SHA", &psefo::prints::sha256(ROWS.as_bytes())));
        b.write("a.psefo", CLAIMS);
        b
    }
    fn write(&self, f: &str, t: &str) {
        fs::write(self.0.join(f), t).unwrap()
    }
    fn read(&self, f: &str) -> String {
        fs::read_to_string(self.0.join(f)).unwrap()
    }
    fn run(&self, args: &str, input: &str) -> (i32, String, String) {
        let mut p = Command::new(env!("CARGO_BIN_EXE_psefo"))
            .args(args.split(' '))
            .current_dir(&self.0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        p.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
        let o = p.wait_with_output().unwrap();
        (o.status.code().unwrap(), String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap())
    }
    fn record(&self, at: &str) -> String {
        let (code, out, err) = self.run(&format!("record words.psefo a.psefo --data data --at {at}"), "");
        assert_eq!(code, 0, "{err}");
        out
    }
    fn tree(&self, files: &str) -> Value {
        let (code, out, err) = self.run(&format!("tree {files}"), "");
        assert_eq!(code, 0, "{err}");
        serde_json::from_str(&out).unwrap()
    }
    fn sign(&self) {
        let t = self.read("a.psefo").replacen(
            "\n\nrecord a.two",
            &format!("\n  signed en by \"checker\" at 2026-12-16T13:58:19Z pair \"{}\"\n\nrecord a.two", "b".repeat(64)),
            1,
        );
        assert!(t.contains("signed"));
        self.write("a.psefo", &t)
    }
}
impl Drop for Book {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn recording_twice_changes_nothing() {
    let b = Book::new("twice");
    assert_eq!(b.record("2026-12-16T13:58:19Z"), "2 true, 0 false, 0 unproven\n");
    let first = b.read("a.psefo");
    assert!(first.starts_with(CLAIMS) && first.contains("record a.one\n  true at 2026-12-16T13:58:19Z engine"));
    b.record("2026-12-20T13:58:19Z");
    assert_eq!(b.read("a.psefo"), first);
}
#[test]
fn a_claim_inside_a_passage_has_its_record() {
    let b = Book::new("passage");
    let claims: String = CLAIMS.trim_end().lines().map(|l| if l.is_empty() { "\n".into() } else { format!("  {l}\n") }).collect();
    let text = format!(
        "# kept\npsefo towns\n\n  title en \"Towns\"\n\n{claims}\n  en\n    Alfa has {{a.one}} people, and {{a.two}} is one more.\n"
    );
    b.write("a.psefo", &text);
    assert_eq!(b.record("2026-12-16T13:58:19Z"), "2 true, 0 false, 0 unproven\n");
    let first = b.read("a.psefo");
    assert!(first.starts_with(&text) && first.contains("\nrecord a.one\n  true at 2026-12-16T13:58:19Z engine"), "{first}");
    b.record("2026-12-20T13:58:19Z");
    assert_eq!(b.read("a.psefo"), first, "recorded twice, nothing changes");
    let t = b.tree("words.psefo a.psefo");
    assert_eq!(t["numbers"], b.tree("words.psefo a.psefo --data data")["numbers"], "the tree is one, with the data and without");
    assert_eq!(
        (&t["numbers"]["a.one"]["record"], &t["numbers"]["a.two"]["evaluation"]["verdict"]),
        (&json!("recorded"), &json!("true"))
    );
    assert_eq!(t["numbers"]["a.one"]["claim"]["of"]["at"], json!({ "id": 1 }));
    // a sentence of the passage is not the claim
    b.write("a.psefo", &first.replace("Alfa has", "The town of Alfa has"));
    assert_eq!(b.tree("words.psefo a.psefo")["numbers"]["a.one"]["record"], "recorded");
    b.write("a.psefo", &first.replace("is 10", "is >= 10"));
    let t = b.tree("words.psefo a.psefo");
    assert_eq!((&t["numbers"]["a.one"]["record"], &t["numbers"]["a.two"]["record"]), (&json!("stale"), &json!("recorded")));
}
#[test]
fn a_reader_without_the_data_gets_values_and_verdicts() {
    let b = Book::new("reader");
    b.record("2026-12-16T13:58:19Z");
    b.sign();
    let t = b.tree("words.psefo a.psefo");
    assert_eq!(t["numbers"], b.tree("words.psefo a.psefo --data data")["numbers"], "the tree is one, with the data and without");
    assert_eq!(t["numbers"]["a.one"]["claim"]["of"]["at"], json!({ "id": 1 }));
    assert_eq!(
        (&t["numbers"]["a.one"]["value"], &t["numbers"]["a.one"]["check"]["ok"], &t["numbers"]["a.two"]["evaluation"]["verdict"]),
        (&json!(10), &json!(true), &json!("true"))
    );
    assert!(t["numbers"]["a.two"].get("check").is_none(), "nobody signed it");
    let p = b.tree("words.psefo a.psefo --published").to_string();
    assert!(!p.contains("checker") && p.contains("\"ok\":true"), "{p}");
    let batch = json!({ "x": { "words.psefo": b.read("words.psefo"), "a.psefo": b.read("a.psefo") }, "y": { "words.psefo": b.read("words.psefo") } }).to_string();
    let (code, out, err) = b.run("tree --batch", &batch);
    assert_eq!(code, 0, "{err}");
    assert_eq!(serde_json::from_str::<Value>(&out).unwrap()["x"], t);
}
#[test]
fn a_claim_changed_after_its_record_is_stale() {
    let b = Book::new("stale");
    b.record("2026-12-16T13:58:19Z");
    let (text, words) = (b.read("a.psefo"), b.read("words.psefo"));
    b.write("a.psefo", &text.replace("is 10", "is   1_1"));
    let t = b.tree("words.psefo a.psefo");
    assert_eq!((&t["numbers"]["a.one"]["record"], &t["numbers"]["a.two"]["record"]), (&json!("stale"), &json!("recorded")));
    assert!(t["numbers"]["a.one"].get("evaluation").is_none());
    // layout, a source or a note is not the claim; the formula of a measure is
    b.write("a.psefo", &text.replace("is 10\n", "is    10\n  source \"Statistics Bureau\"\n  note \"estimate\"\n"));
    assert_eq!(b.tree("words.psefo a.psefo")["numbers"]["a.one"]["record"], "recorded");
    b.write("words.psefo", &words.replace("value people", "sum people"));
    assert_eq!(b.tree("words.psefo a.psefo")["numbers"]["a.one"]["record"], "stale");
}
#[test]
fn a_signature_follows_the_claim_and_not_the_file() {
    let b = Book::new("signature");
    b.record("2026-12-16T13:58:19Z");
    b.sign();
    b.record("2026-12-17T13:58:19Z");
    assert!(b.read("a.psefo").contains("signed en by \"checker\""));
    // the same claim in another file
    fs::rename(b.0.join("a.psefo"), b.0.join("b.psefo")).unwrap();
    assert_eq!(b.run("record words.psefo b.psefo --data data", "").0, 0);
    assert!(b.read("b.psefo").contains("signed en by \"checker\""));
    // another claim, true as well: what was signed is not this
    b.write("b.psefo", &b.read("b.psefo").replace("is 10\n", "is >= 10\n"));
    let (_, out, _) = b.run("record words.psefo b.psefo --data data", "");
    assert!(out.contains("1 lost their signatures: a.one"), "{out}");
    assert!(!b.read("b.psefo").contains("signed"));
}
#[test]
fn rows_that_are_not_the_frozen_ones_stop_the_record() {
    let b = Book::new("rows");
    b.write("data/city.jsonl", &ROWS.replace("10", "11"));
    let (code, _, err) = b.run("record words.psefo a.psefo --data data", "");
    assert!(code == 2 && err.contains("\"city\" are not the frozen ones"), "{err}");
    assert_eq!(b.read("a.psefo"), CLAIMS);
}
#[test]
fn a_query_runs_alone_and_says_where_it_is_written() {
    let b = Book::new("sql");
    let (code, out, _) = b.run("sql city words.psefo --set REGION=NORTH", "");
    assert_eq!(
        (code, out.as_str()),
        (
            0,
            "-- words.psefo:15: line n of this query is line 15 + n - 2 of the file\nselect *\nfrom records where region = 'NORTH'\n"
        )
    );
    let (code, _, err) = b.run("sql city words.psefo", "");
    assert_eq!((code, err.as_str()), (2, "words.psefo:16: {{REGION}} has no value: --set REGION=…\n"));
    assert!(b.run("sql city words.psefo --setup", "").1.ends_with("create view records as select 1;\n"));
    assert!(b.run("sql town words.psefo", "").2.contains("there are city"));
}
#[test]
fn a_name_of_two_places_needs_to_say_which() {
    let b = Book::new("homonym");
    let rows = "{\"id\":1,\"name\":\"Springfield\",\"region\":\"North\",\"people\":10}\n{\"id\":2,\"name\":\"Springfield\",\"region\":\"South\",\"people\":30}\n";
    b.write("data/city.jsonl", rows);
    b.write("words.psefo", &WORDS.replace("SHA", &psefo::prints::sha256(rows.as_bytes())));
    b.write("a.psefo", "claim a.one\n  people of \"Springfield\" in cities\n  is 10\n");
    let (code, _, err) = b.run("record words.psefo a.psefo --data data", "");
    assert!(code == 2 && err.contains("a.psefo:2:13 E211: \"Springfield\" is the name of 2 cities"), "{err}");
    b.write("a.psefo", "claim a.one\n  people of \"Springfield\" in cities, region \"North\"\n  is 10\n");
    b.record("2026-12-16T13:58:19Z");
    assert!(
        b.read("a.psefo").contains("of \"Springfield\" in cities, region \"North\"")
            && b.read("a.psefo").contains("entity \"Springfield\" in cities key 1"),
        "{}",
        b.read("a.psefo")
    );
    assert_eq!(b.tree("words.psefo a.psefo")["numbers"]["a.one"]["claim"]["of"]["at"], json!({ "id": 1, "region": "North" }));
}
#[test]
fn a_number_without_a_claim_keeps_its_query_and_its_answer() {
    let b = Book::new("queried");
    b.write("a.psefo", "prelude \"summary\"\n  sql\n    create view a as select 1\n\nqueried a.one 1.5 as \"one and a half\"\n  unit \"%\"\n  source \"Public Registry\"\n  after \"summary\"\n  sql\n    select 1.5\n\neditorial a.two 2022\n  source \"the prior edition\"\n\nrecord a.one\n  true at 2026-11-18T13:58:19Z engine \"checker\"\n  result \"1.4983\"\n");
    let e = psefo::Entry {
        value: Some(json!(1.5)),
        decimals: Some(1),
        printed: Some("one and a half".into()),
        query: Some("select 1.5".into()),
        prelude: Some("summary".into()),
        ..Default::default()
    };
    b.write(
        "a.psefo",
        &format!("{}  print written \"{}\"\n", b.read("a.psefo"), psefo::prints::queried(&e, Some("create view a as select 1"))),
    );
    let before = b.read("a.psefo");
    b.record("2026-12-16T13:58:19Z");
    assert_eq!(b.read("a.psefo"), before);
    let t = b.tree("words.psefo a.psefo");
    assert_eq!(
        (&t["numbers"]["a.one"]["query"], &t["numbers"]["a.one"]["check"], &t["numbers"]["a.two"]["editorial"]),
        (
            &json!("select 1.5"),
            &json!({ "by": "checker", "at": "2026-11-18T13:58:19Z", "value": 1.4983, "ok": true }),
            &json!(true)
        )
    );
    for (from, to) in [("a.one 1.5", "a.one 1.6"), ("and a half", "and a bit"), ("select 1.5", "select 1.4 + 0.1")] {
        b.write("a.psefo", &before.replace(from, to));
        let t = b.tree("words.psefo a.psefo");
        assert_eq!((&t["numbers"]["a.one"]["record"], t["numbers"]["a.one"].get("check")), (&json!("stale"), None), "{to}");
    }
}
#[test]
fn an_answer_falls_when_the_rows_it_read_are_frozen_again() {
    let b = Book::new("frozen-again");
    let sha = psefo::prints::sha256(ROWS.as_bytes());
    let query = "select people from \"city\" where id = 1";
    let e = psefo::Entry { value: Some(json!(10)), decimals: Some(0), query: Some(query.into()), ..Default::default() };
    let tables = psefo::prints::tables_of_query(query, ["city", "cit", "state"].into_iter());
    assert_eq!(tables, ["city"]);
    let data = psefo::prints::data(&tables, |_| Some(sha.clone())).unwrap();
    b.write("q.psefo", &format!("queried q.one 10\n  source \"Public Registry\"\n  sql\n    {query}\n\nrecord q.one\n  true at 2026-11-18T13:58:19.026Z engine \"checker\"\n  print written \"{}\"\n  print data \"{data}\"\n", psefo::prints::queried(&e, None)));
    b.record("2026-12-16T13:58:19Z");
    let files = "words.psefo a.psefo q.psefo";
    let state = |t: &Value| ["a.one", "q.one"].map(|id| t["numbers"][id]["record"].as_str().unwrap().to_owned());
    let before = b.tree(files);
    assert_eq!(
        (state(&before), &before["numbers"]["q.one"]["check"]["at"]),
        (["recorded", "recorded"].map(str::to_owned), &json!("2026-11-18T13:58:19.026Z"))
    );
    b.write("words.psefo", &b.read("words.psefo").replace(&sha, &"c".repeat(64)));
    let after = b.tree(files);
    assert_eq!(state(&after), ["stale", "stale"].map(str::to_owned));
    assert!(after["numbers"]["q.one"].get("check").is_none() && after["numbers"]["a.one"].get("evaluation").is_none());
}
#[test]
fn a_query_may_answer_a_name() {
    let b = Book::new("name");
    let e = psefo::Entry { value: Some(json!("Beta")), query: Some("select 'Beta'".into()), ..Default::default() };
    let text = format!(
        "queried a.one \"Beta\"\n  source \"Public Registry\"\n  sql\n    select 'Beta'\n\nrecord a.one\n  true at 2026-11-18T13:58:19Z engine \"checker\"\n  note \"by hand\"\n  print written \"{}\"\n",
        psefo::prints::queried(&e, None)
    );
    b.write("a.psefo", &text);
    assert_eq!(
        b.tree("words.psefo a.psefo")["numbers"]["a.one"]["check"],
        json!({ "by": "checker", "at": "2026-11-18T13:58:19Z", "value": "Beta", "ok": true, "note": "by hand" })
    );
    assert_eq!(
        b.tree("words.psefo a.psefo --published")["numbers"]["a.one"]["check"],
        json!({ "at": "2026-11-18T13:58:19Z", "value": "Beta", "ok": true })
    );
    b.write("a.psefo", &text.replace("one \"Beta\"", "one \"Alfa\""));
    assert_eq!(b.tree("words.psefo a.psefo")["numbers"]["a.one"]["record"], "stale");
}
#[test]
fn a_rounded_column_says_so_before_it_is_compared() {
    let b = Book::new("rounded");
    let words = b.read("words.psefo").replace("    select *\n", "    select id, name, round(people, 0) as people\n");
    b.write("words.psefo", &words);
    let (code, _, err) = b.run("record words.psefo a.psefo --data data", "");
    assert!(
        code == 2
            && err.contains("E213 measure people: people has 0 decimals (the query rounds it)")
            && err.contains("a.two compares it"),
        "{err}"
    );
    assert_eq!(b.read("a.psefo"), CLAIMS);
    // only printed: said, not refused
    b.write("a.psefo", CLAIMS.split("\n\n").next().unwrap());
    let (code, _, err) = b.run("check words.psefo a.psefo --data data", "");
    assert!(code == 0 && err.starts_with("warning: measure people"), "{err}");
    b.write("a.psefo", CLAIMS);
    b.write("words.psefo", &words.replace("  during now\n", "  during now\n  rounded 0\n"));
    b.record("2026-12-16T13:58:19Z");
}
#[test]
fn the_example_of_the_readme_is_true() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/library");
    let o = Command::new(env!("CARGO_BIN_EXE_psefo"))
        .args(["check", "book.psefo", "chapter.psefo", "--data", "data"])
        .current_dir(dir)
        .output()
        .unwrap();
    assert_eq!(String::from_utf8(o.stdout).unwrap(), "5 true, 0 false, 0 unproven\nnot checked against the data: 1 cited date\n");
}
#[test]
fn check_supports_multi_source_belnap_four_adjudication() {
    let b = Book::new("multisource");
    b.write(
        "vocab.psefo",
        "period p\n  covers 2026\n  name en \"2026\"\n\nuniverse cities\n  from \"stats\"\n  key id\n  label city\n  size 1\n  name en \"cities\"\n\nmeasure total\n  from \"stats\"\n  value v\n  unit \"votes\"\n  during p\n  name en \"total\"\n",
    );
    b.write("claims.psefo", "claim c.one\n  total of \"Alfa\" in cities\n  is 100\n");
    std::fs::create_dir_all(b.0.join("src_a")).unwrap();
    std::fs::create_dir_all(b.0.join("src_b")).unwrap();
    b.write("src_a/stats.jsonl", "{\"id\":1,\"city\":\"Alfa\",\"v\":100}\n");
    b.write("src_b/stats.jsonl", "{\"id\":1,\"city\":\"Alfa\",\"v\":90}\n");

    let (code, out, err) = b.run("check vocab.psefo claims.psefo --source ibge=src_a --source tse=src_b --json", "");
    assert_eq!(code, 1, "expected exit code 1 on Both contradiction; err={err}");
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["c.one"]["verdict4"], "both");
    assert_eq!(v["c.one"]["contradictory"], true);
    assert_eq!(v["c.one"]["by_source"]["ibge"], "true");
    assert_eq!(v["c.one"]["by_source"]["tse"], "false");

    b.write("src_b/stats.jsonl", "{\"id\":1,\"city\":\"Alfa\",\"v\":100}\n");
    let (code2, out2, _) = b.run("check vocab.psefo claims.psefo --source ibge=src_a --source tse=src_b", "");
    assert_eq!(code2, 0);
    assert!(out2.contains("1 true, 0 false, 0 unproven, 0 both"), "{out2}");

    // Plain-text reporting for false, unproven, both, and invalid --source combinations
    b.write("claims.psefo", "claim c.false\n  total of \"Alfa\" in cities\n  is 999\n");
    let (code_f, out_f, _) = b.run("check vocab.psefo claims.psefo --source ibge=src_a --source tse=src_b", "");
    assert_eq!(code_f, 1);
    assert!(out_f.contains("false   ") && out_f.contains("0 true, 1 false, 0 unproven, 0 both"), "{out_f}");

    b.write("src_a/stats.jsonl", "{\"id\":1,\"city\":\"Alfa\",\"v\":null}\n");
    b.write("src_b/stats.jsonl", "{\"id\":1,\"city\":\"Alfa\",\"v\":null}\n");
    let (code_u, out_u, _) = b.run("check vocab.psefo claims.psefo --source ibge=src_a --source tse=src_b", "");
    assert_eq!(code_u, 1);
    assert!(out_u.contains("unproven") && out_u.contains("0 true, 0 false, 1 unproven, 0 both"), "{out_u}");

    b.write("src_a/stats.jsonl", "{\"id\":1,\"city\":\"Alfa\",\"v\":999}\n");
    b.write("src_b/stats.jsonl", "{\"id\":1,\"city\":\"Alfa\",\"v\":100}\n");
    let (code_b, out_b, _) = b.run("check vocab.psefo claims.psefo --source ibge=src_a --source tse=src_b", "");
    assert_eq!(code_b, 1);
    assert!(out_b.contains("both    ") && out_b.contains("0 true, 0 false, 0 unproven, 1 both"), "{out_b}");

    assert_eq!(b.run("check vocab.psefo claims.psefo --source missing_eq", "").0, 2);
    assert_eq!(b.run("check vocab.psefo claims.psefo --data src_a --source ibge=src_a", "").0, 2);
    assert_eq!(b.run("fmt vocab.psefo --source ibge=src_a", "").0, 2);
}
#[test]
fn a_check_in_few_lines_and_a_translation_from_end_to_end() {
    let b = Book::new("translate");
    b.write(
        "a.psefo",
        "psefo towns\n\n  title en \"Towns\"\n\n  claim a.one\n    people of \"Alfa\" in cities\n    is 10\n\n  en\n    Alfa has {a.one} people, half of them.\n",
    );
    let (code, out, _) = b.run("check words.psefo a.psefo --data data --brief", "");
    assert_eq!(code, 0);
    assert!(out.starts_with("1 true, 0 false, 0 unproven\nwarnings: 1 size\n\nsize\n"), "{out}");
    assert_eq!(b.run("check words.psefo a.psefo --data data --page 2", "").0, 2);
    assert_eq!(b.run("check words.psefo a.psefo --data data --brief --kind none", "").0, 2);

    let (code, out, _) = b.run("missing words.psefo a.psefo --into fr", "");
    assert_eq!(code, 1, "something is missing");
    let asked: Value = serde_json::from_str(&out).unwrap();
    let said = |mark: &str| -> String {
        let all = asked["segments"].as_array().unwrap().iter();
        let all = all
            .map(|s| (s["id"].as_str().unwrap().to_owned(), json!({ "fr": format!("{mark}{}", s["text"].as_str().unwrap()) })));
        Value::Object(all.collect()).to_string()
    };
    let args = "merge words.psefo a.psefo --data data --into fr --answer -";
    let before = b.read("a.psefo");
    let (code, out, _) = b.run(args, &said("9 "));
    assert!(code == 1 && out.contains("refused") && out.contains("fr waits for"), "{out}");
    let (code, out, err) = b.run(args, &said("fr "));
    assert!(code == 0 && out.contains("to write, with --write") && b.read("a.psefo") == before, "{out}{err}");
    let (code, _, err) = b.run(&format!("{args} --by Ana --at 2026-12-31 --write"), &said("fr "));
    assert_eq!(code, 0, "{err}");
    let now = b.read("a.psefo");
    assert!(now.contains("fr Alfa has {a.one} people") && now.contains("written_by \"Ana\" at 2026-12-31"), "{now}");
    assert_eq!(b.run("missing words.psefo a.psefo --into fr", "").0, 0, "nothing is missing");
}

#[test]
fn a_book_of_series_is_checked_with_no_data() {
    let dir = std::env::temp_dir().join(format!("psefo-series-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("a.psefo");
    let text = "kind city\n  name en \"city\"\n\nthing harbor is city \"Harbor\"\n  source \"List\"\n\nseries population of city\n  unit \"people\"\n  each year\n  source \"Census\"\n\n  harbor\n    2022 1250\n\nclaim c\n  population for year 2022 of harbor is 1250\n";
    for (text, ok) in [(text.to_owned(), true), (text.replace("is 1250", "is 1251"), false)] {
        fs::write(&file, text).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_psefo")).arg("check").arg(&file).output().unwrap();
        assert_eq!(out.status.success(), ok, "{}", String::from_utf8_lossy(&out.stderr));
    }
}
