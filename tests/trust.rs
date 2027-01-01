//! What a book proves and what it takes on trust: `psefo build`, `coverage`, `why` and `trust`.
use psefo::prints::sha256;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const ROWS: &str = "{\"city\":1,\"name\":\"North\",\"loans\":60}\n{\"city\":2,\"name\":\"South\",\"loans\":30}\n";
fn text() -> String {
    format!(
        r#"book library written_in en
  title
    en "Library"

dataset "city"
  source "City libraries, yearly report"
  rows 2
  sha256 "{}"

period now
  covers 2022

universe cities
  from "city"
  key city
  label name
  size 2

measure loans
  from "city"
  value loans
  unit "books"
  during now
  rounded 0

psefo a

  claim north
    loans of "North" in cities
    is 60

  cited law 1_964
    source "Library Act"

  unchecked mood
    because "nobody asked the readers"

  en
    # The largest library

    North lent {{north}} books. The act is of {{law}}. People liked it.{{=mood}} Loans tripled in the south. It was a day like others.
"#,
        sha256(ROWS.as_bytes())
    )
}
struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("psefo-trust-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("psefo")).unwrap();
        fs::create_dir_all(dir.join("data")).unwrap();
        let f = Self(dir);
        f.write("psefo/book.psefo", &text());
        f.write("data/city.jsonl", ROWS);
        f
    }
    fn write(&self, path: &str, text: &str) {
        fs::write(self.0.join(path), text).unwrap()
    }
    fn path(&self, path: &str) -> String {
        self.0.join(path).display().to_string()
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn psefo(args: &[&str]) -> (i32, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_psefo")).args(args).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap())
}
fn build(f: &Folder) -> (i32, Value) {
    let (code, out, err) = psefo(&["build", f.0.to_str().unwrap(), "--json"]);
    (code, serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}{err}")))
}
fn errors(f: &Folder) -> Vec<String> {
    let (code, v) = build(f);
    assert_eq!(code, 1, "{v}");
    v["errors"].as_array().unwrap().iter().map(|e| e.as_str().unwrap().to_owned()).collect()
}

#[test]
fn a_whole_book_compiles_and_nothing_is_written() {
    let f = Folder::new("whole");
    let (code, v) = build(&f);
    assert_eq!((code, &v["ok"]), (0, &Value::Bool(true)), "{v}");
    assert_eq!(v["summary"], "1 file(s), 1 dataset(s), 1 claim(s) proved");
    assert_eq!(fs::read_to_string(f.0.join("psefo/book.psefo")).unwrap(), text());
    let (code, out, _) = psefo(&["build", f.0.to_str().unwrap()]);
    assert!(code == 0 && out.contains("compiles: 1 file(s)"), "{out}");
}

#[test]
fn every_error_of_the_text_is_told_at_once_with_its_place() {
    let f = Folder::new("text");
    f.write("psefo/book.psefo", &text().replace("{{north}}", "{north}").replace("is 60", "is sixty").replace("size 2", "size"));
    let all = errors(&f);
    assert!(all.len() >= 2 && all.iter().all(|e| e.contains("book.psefo:") && e.contains(" E")), "{all:?}");
}

#[test]
fn a_false_claim_does_not_compile() {
    let f = Folder::new("false");
    f.write("psefo/book.psefo", &text().replace("is 60", "is 61"));
    let all = errors(&f);
    assert!(all.len() == 1 && all[0].contains("claim north is false"), "{all:?}");
}

#[test]
fn rows_that_changed_and_rows_that_are_not_there_do_not_compile() {
    let f = Folder::new("rows");
    f.write("data/city.jsonl", &format!("{ROWS}\n"));
    assert!(errors(&f)[0].contains("E402: the file of dataset city is not the frozen one"));
    fs::remove_file(f.0.join("data/city.jsonl")).unwrap();
    assert!(errors(&f).iter().any(|e| e.contains("city")), "{:?}", errors(&f));
}

#[test]
fn a_picture_that_is_not_the_one_the_book_names_does_not_compile() {
    let f = Folder::new("picture");
    let asset = |path: &str| format!("\nasset \"{path}\"\n  sha256 \"{}\"\n  license \"own\"\n", sha256(b"picture"));
    f.write("psefo/book.psefo", &(text() + &asset("one.svg") + &asset("two.svg")));
    f.write("one.svg", "other");
    let all = errors(&f);
    assert!(all.iter().any(|e| e.contains("one.svg")) && all.iter().any(|e| e.contains("two.svg")), "{all:?}");
}

#[test]
fn a_file_no_text_names_is_a_warning() {
    let f = Folder::new("left");
    f.write("data/old.jsonl", ROWS);
    f.write("data/.DS_Store", "");
    let (code, v) = build(&f);
    let left: Vec<_> = v["warnings"].as_array().unwrap().iter().filter(|w| w.as_str().unwrap().contains("no text")).collect();
    assert!(code == 0 && left.len() == 1 && left[0].as_str().unwrap().starts_with("data/old.jsonl"), "{v}");
}

#[test]
fn a_folder_without_a_book_says_what_a_book_is() {
    let f = Folder::new("none");
    fs::remove_file(f.0.join("psefo/book.psefo")).unwrap();
    let (code, _, err) = psefo(&["build", f.0.to_str().unwrap()]);
    assert!(code == 2 && err.contains("psefo/ and data/"), "{err}");
}

#[test]
fn each_sentence_says_what_is_behind_it() {
    let f = Folder::new("coverage");
    let (book, data) = (f.path("psefo/book.psefo"), f.path("data"));
    let (code, out, _) = psefo(&["coverage", &book, "--data", &data, "--json"]);
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(code, 1);
    let behind: Vec<_> = v["sentences"].as_array().unwrap().iter().map(|s| s["behind"].as_str().unwrap().to_owned()).collect();
    assert_eq!(behind, ["proved", "cited", "declared", "bare", "prose"], "{v:#}");
    let (_, said, _) = psefo(&["coverage", &book, "--data", &data]);
    assert!(said.contains("3 of the 4 sentences") && said.contains("nothing behind: Loans tripled in the south."), "{said}");
    f.write("psefo/book.psefo", &text().replace("is 60", "is 61"));
    let (_, said, _) = psefo(&["coverage", &book, "--data", &data]);
    assert!(said.contains("unproven: North lent"), "{said}");
}

#[test]
fn a_claim_says_what_its_proof_rests_on() {
    let f = Folder::new("why");
    let (book, data) = (f.path("psefo/book.psefo"), f.path("data"));
    let (code, out, _) = psefo(&["why", "north", &book, "--data", &data]);
    for part in ["claim north", "answer: true, 60", "measures: loans", "data: city ", "City libraries", "rounded to 0 decimals"] {
        assert!(code == 0 && out.contains(part), "{part}: {out}");
    }
    assert!(psefo(&["why", "mood", &book]).1.contains("mood is not checked: nobody asked the readers"));
    assert!(psefo(&["why", "nothing", &book]).2.contains("no statement \"nothing\""));
}

#[test]
fn a_book_says_all_that_it_takes_on_trust() {
    let f = Folder::new("trust");
    let (code, out, _) = psefo(&["trust", &f.path("psefo/book.psefo")]);
    for part in ["law is cited: Library Act", "mood is not checked", "the rows of city are right"] {
        assert!(code == 0 && out.contains(part), "{part}: {out}");
    }
    assert!(!out.contains("north"), "{out}");
    assert!(Path::new(&f.path("data/city.jsonl")).is_file());
}

/// A theorem of another book: the number is cited, and the shelf says whether the other book still proves it.
#[test]
fn a_book_takes_a_claim_that_another_book_proves() {
    let f = Folder::new("shelf");
    let (book, data) = (f.path("psefo/book.psefo"), f.path("data"));
    let taker = |said: &str, from: &str| {
        let text = format!(
            "book taker written_in en\n  title\n    en \"T\"\n\npsefo t\n\n  cited north {said}\n    source \"Library\"\n    proved_in {from}\n\n  en\n    North lent {{north}}.\n"
        );
        let own = f.0.join("taker");
        fs::create_dir_all(&own).unwrap();
        fs::write(own.join("t.psefo"), &text).unwrap();
        let (_, written, _) = psefo(&["fmt", own.join("t.psefo").to_str().unwrap()]);
        assert!(written.contains(&format!("proved_in {from}\n")), "{written}");
        let (code, out, _) = psefo(&["build", own.to_str().unwrap(), "--shelf", f.0.to_str().unwrap()]);
        (code, out)
    };
    let (code, out) = taker("60", "library claim north");
    assert!(code == 1 && out.contains("no answer recorded"), "{out}");
    assert_eq!(psefo(&["record", &book, "--data", &data]).0, 0);
    let (code, out) = taker("60", "library claim north");
    assert_eq!(code, 0, "{out}");
    for (said, from, why) in [
        ("61", "library claim north", "E210: north says 61, and claim north of the book library proves 60"),
        ("60", "library claim nort", "no such claim"),
        ("60", "other claim north", "no such book"),
        ("60", "library claim mood", "no such claim"),
    ] {
        let (code, out) = taker(said, from);
        assert!(code == 1 && out.contains(why), "{why}: {out}");
    }
}

#[test]
fn a_batch_reads_what_a_text_imports() {
    let f = Folder::new("batch");
    f.write("laws.psefo", "kind law\n  name en \"Law\"\n\nthing act is law \"5\"\n  source \"Gazette\"\n");
    let run = |file: &str, import: &str| {
        let text = format!("import \"{import}\"\n\npsefo a\n\n  en\n    See {{act in_full}}.\n");
        let input = serde_json::json!({ "one": { file: text } }).to_string();
        let mut c = Command::new(env!("CARGO_BIN_EXE_psefo"))
            .args(["tree", "--batch"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        std::io::Write::write_all(c.stdin.as_mut().unwrap(), input.as_bytes()).unwrap();
        let o = c.wait_with_output().unwrap();
        (String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap())
    };
    let (out, err) = run(&f.path("psefo/other.psefo"), "../laws.psefo");
    assert!(out.contains("See Law 5."), "{out}{err}");
    let (_, err) = run("other.psefo", "../nowhere/laws.psefo");
    assert!(err.contains("E203") && err.contains("nowhere"), "{err}");
}

/// The data have the value and the page does not: the reader loses it, and nobody would know.
#[test]
fn a_cell_that_loses_its_value_is_told_and_does_not_compile() {
    let f = Folder::new("lost");
    let rows = ROWS.replace("\"loans\":30", "\"loans\":null");
    f.write("data/city.jsonl", &rows);
    let table = |column: &str| {
        let t = format!(
            "\n  table of all cities\n    en \"Loans\"\n    words name en \"City\"\n    column {column} en \"Books\"\n\n  en\n    # The"
        );
        let text = text().replace(&sha256(ROWS.as_bytes()), &sha256(rows.as_bytes())).replace("\n  en\n    # The", &t);
        f.write("psefo/book.psefo", &text);
        build(&f)
    };
    // South is empty in the data: that is no loss
    let (code, v) = table("loans");
    let warned =
        |v: &Value| v["warnings"].as_array().unwrap().iter().any(|w| w.as_str().unwrap().contains("1 cell(s) without a value"));
    assert!(code == 0 && warned(&v), "{v}");
    let (code, v) = table("loans decimals 2");
    assert!(code == 1 && warned(&v), "{v}");
    let said = v["errors"][0].as_str().unwrap();
    assert!(
        said.contains("1 cell(s) of column 2 print empty") && said.contains("North") && said.contains("frozen with 0 decimals"),
        "{said}"
    );
}

#[test]
fn a_number_cited_as_words_is_told_when_the_book_speaks_several_languages() {
    let f = Folder::new("comma");
    let with = |cited: &str, other: &str| {
        let text = text().replace("cited law 1_964", &format!("cited law {cited}")).replace(
            "    en \"Library\"",
            &format!("    en \"Library\"{}", if other.is_empty() { "" } else { " pt \"Biblioteca\"" }),
        );
        f.write("psefo/book.psefo", &(text + other));
        let (_, v) = build(&f);
        v["warnings"].as_array().unwrap().iter().any(|w| w.as_str().unwrap().contains("cited as words"))
    };
    let pt = "\n  pt\n    # A maior biblioteca\n\n    O norte emprestou {north} livros. A lei é a {law}. As pessoas gostaram.{=mood} Foi um dia como os outros.\n";
    assert!(with("\"49,13\"", pt) && with("\"1.049,13\"", pt));
    assert!(!with("49.13", pt) && !with("\"12.527\"", pt) && !with("\"49,13\"", ""));
}
