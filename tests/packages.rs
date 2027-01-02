//! Packages: what one says of itself, what a text imports of it by name, and how `psefo add` brings it.
use psefo::{Vocabulary, format, pack, parse};
use std::path::{Path, PathBuf};
use std::{fs, process::Command};

const ACTS: &str = r#"package demo.acts
  version "1.2.0"
  about pt "Atos" en "Acts"

kind act
  name pt "ato" en "act"
  number pt "nº" en "No."

relation changes
  from act to act
  says pt "altera" en "changes"

thing act_1 is act "1.001"
  source "Gazette"
  link "https://example.org/1"

thing act_1_art_5 is act "5" of act_1
  source "Gazette"
  link "https://example.org/1#5"

thing act_2 is act "2.002"
  source "Gazette"
  link "https://example.org/2"
  changes act_1

thing act_3 is act "3.003"
  source "Gazette"
  link "https://example.org/3"
"#;
const CITIES: &str = r#"package demo.cities
  version "1.0.0"
  about en "Cities"
  needs demo.acts "1.1.0"

import demo.acts.act_3

kind city
  name en "city"

thing north is city "North"
  source "Gazette"
  link "https://example.org/north"
"#;

fn files(all: &[(&str, &str)]) -> Vec<(String, String)> {
    all.iter().map(|(f, t)| ((*f).to_owned(), (*t).to_owned())).collect()
}
fn tree(text: &str) -> Result<serde_json::Value, String> {
    psefo::book::tree(&psefo::book::book(files(&[("a.psefo", text), ("acts.psefo", ACTS)]), None, false)?)
}
fn refused(text: &str, code: &str, says: &str) {
    let why = tree(text).unwrap_err();
    assert!(why.contains(code) && why.contains(says), "{code} {says}: {why}");
}
fn says(text: &str) -> String {
    format!("psefo p\n\n  pt\n    {text}\n")
}
fn things(tree: &serde_json::Value) -> Vec<&str> {
    tree["things"].as_object().unwrap().keys().map(String::as_str).collect()
}

#[test]
fn a_package_is_written_back_as_it_was() {
    let (known, ..) = pack::apart(files(&[("a", ""), ("acts", ACTS)])).unwrap();
    let outer = Vocabulary { packages: known, ..Default::default() };
    for text in [ACTS, CITIES] {
        let read = parse(text, &outer, None);
        assert!(read.problems.is_empty(), "{:?}", read.problems);
        assert_eq!(format(&read.document, &outer, None), text);
    }
}

#[test]
fn a_thing_comes_with_its_parts_and_what_it_names() {
    let one = tree(&format!("import demo.acts.act_2\n\n{}", says("O {act_2}."))).unwrap();
    assert_eq!(things(&one), ["act_1", "act_2"]);
    assert_eq!(one["packages"]["demo.acts"].as_str().unwrap().len(), 64);
    let part = tree(&format!("import demo.acts.act_1\n\n{}", says("O {act_1_art_5}."))).unwrap();
    assert!(things(&part).contains(&"act_1_art_5"));
    assert_eq!(things(&tree(&format!("import demo.acts\n\n{}", says("O {act_1}."))).unwrap()).len(), 4);
}

#[test]
fn what_is_not_there_is_refused() {
    refused("import demo.acts.act_9\n", "E203", "there is no \"act_9\" in demo.acts 1.2.0");
    refused("import demo.actsx\n", "E203", "is of no package");
    refused(&says("O {act_1_art_5}."), "E303", "write import demo.acts.act_1");
    refused("import demo.acts.act_1\n\nthing act_1 is act \"9\"\n  source \"x\"\n", "E204", "act_1");
    let typed = format!("import demo.acts.act_1\n\n{}", says("O ato nº 3.003 vale."));
    refused(&typed, "E307", "write import demo.acts.act_3 and {act_3}");
}

#[test]
fn an_import_that_no_text_says_is_warned() {
    let text = format!("import demo.acts.act_1\nimport demo.acts.act_3\n\n{}", says("O {act_1}."));
    let b = psefo::book::book(files(&[("a.psefo", &text), ("acts.psefo", ACTS)]), None, false).unwrap();
    let all = psefo::book::checked(&b, &psefo::book::NoRows).unwrap().1;
    let all: Vec<String> = all.into_iter().filter(|w| w.kind == "import").map(|w| w.text).collect();
    assert_eq!(all, ["import demo.acts.act_3 is of no use: no text says it"]);
}

#[test]
fn a_package_says_the_truth_of_itself() {
    let bad = |text: &str, says: &str| {
        let why = pack::apart(files(&[("a", ""), ("x", text), ("acts", ACTS)])).unwrap_err();
        assert!(why.contains(says), "{says}: {why}");
    };
    bad(&CITIES.replace("  needs demo.acts \"1.1.0\"\n", ""), "needs demo.acts \"1.2.0\"");
    bad(&CITIES.replace("\"1.1.0\"", "\"1.3.0\""), "it needs demo.acts \"1.3.0\", and the one here is \"1.2.0\"");
    bad(&CITIES.replace("\"1.1.0\"", "\"2.0.0\""), "it needs demo.acts \"2.0.0\"");
    bad(&CITIES.replace("version \"1.0.0\"", "version \"1.0\""), "three numbers");
    bad(&format!("{CITIES}\n{}", says("Text.")), "no other block");
    bad(ACTS, "came twice");
    bad("package Demo\n  version \"1.0.0\"\n", "small letters");
}

#[test]
fn packages_that_import_each_other_are_refused() {
    let one = "package a\n  version \"1.0.0\"\n  needs b \"1.0.0\"\n\nimport b\n";
    let two = "package b\n  version \"1.0.0\"\n  needs a \"1.0.0\"\n\nimport a\n";
    assert!(pack::apart(files(&[("t", ""), ("a", one), ("b", two)])).unwrap_err().contains("import each other"));
}

#[test]
fn a_version_serves_when_it_is_not_older_and_nothing_was_broken() {
    assert!(pack::serves("1.10.0", "1.9.3") && pack::serves("1.9.3", "1.9.3"));
    assert!(!pack::serves("1.9.2", "1.9.3") && !pack::serves("2.0.0", "1.9.3") && pack::version("1.01.0").is_none());
}

/// What decides the versions runs with no disk and no network.
#[test]
fn the_versions_are_decided_over_two_ports() {
    use psefo::resolve::{Asked, Kept, Lock, Published, plan};
    use std::collections::BTreeMap;
    struct Nothing;
    impl Kept for Nothing {
        fn text(&self, _: &str) -> Result<Option<String>, String> {
            Ok(None)
        }
    }
    struct Shelf(Vec<(&'static str, &'static str, String)>);
    impl Published for Shelf {
        fn versions(&self, _: &str, name: &str) -> Result<BTreeMap<String, String>, String> {
            let of = self.0.iter().filter(|(n, ..)| *n == name);
            Ok(of.map(|(_, v, t)| ((*v).to_owned(), psefo::prints::sha256(t.as_bytes()))).collect())
        }
        fn text(&self, _: &str, name: &str, version: &str) -> Result<String, String> {
            self.0.iter().find(|(n, v, _)| *n == name && *v == version).map(|(.., t)| t.clone()).ok_or("none".into())
        }
    }
    let old = ACTS.replace("1.2.0", "1.0.0");
    let shelf =
        Shelf(vec![("demo.acts", "1.0.0", old), ("demo.acts", "1.2.0", ACTS.into()), ("demo.cities", "1.0.0", CITIES.into())]);
    let asked = |name, version| Some(Asked { name, version });
    let got = plan(Lock::default(), asked("demo.cities", None), "here", &Nothing, &shelf).unwrap();
    assert_eq!(got.lock.packages["demo.acts"].version, "1.2.0");
    assert_eq!(plan(got.lock.clone(), None, "here", &Nothing, &shelf).unwrap().lock, got.lock);
    let why = plan(got.lock, asked("demo.acts", Some("1.0.0")), "here", &Nothing, &shelf).unwrap_err();
    assert!(why.contains("demo.cities needs demo.acts \"1.1.0\""), "{why}");
}

struct Place(PathBuf);
impl Place {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("psefo-packages-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("book")).unwrap();
        Self(fs::canonicalize(dir).unwrap())
    }
    fn publish(&self, name: &str, text: &str) {
        let dir = self.0.join("registry").join(name.replace('.', "/"));
        fs::create_dir_all(&dir).unwrap();
        let version = text.split('"').nth(1).unwrap();
        let index = fs::read_to_string(dir.join("index.json")).unwrap_or("{}".into());
        let mut all: serde_json::Value = serde_json::from_str(&index).unwrap();
        all[version] = psefo::prints::sha256(text.as_bytes()).into();
        fs::write(dir.join("index.json"), all.to_string()).unwrap();
        fs::write(dir.join(format!("{version}.psefo")), text).unwrap()
    }
    fn run(&self, args: &[&str]) -> Result<String, String> {
        let out = Command::new(env!("CARGO_BIN_EXE_psefo")).args(args).current_dir(self.0.join("book")).output().unwrap();
        let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
        if out.status.success() { Ok(text(out.stdout)) } else { Err(text(out.stderr) + &text(out.stdout)) }
    }
    fn write(&self, file: &str, text: &str) {
        let path = self.0.join("book").join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap()
    }
    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.0.join("book").join(file)).unwrap()
    }
    fn has(&self, file: &str) -> bool {
        Path::new(&self.0).join("book").join(file).exists()
    }
}
impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn add_brings_a_package_with_what_it_needs_and_the_book_compiles() {
    let p = Place::new("add");
    p.publish("demo.acts", &ACTS.replace("1.2.0", "1.0.0"));
    p.publish("demo.acts", ACTS);
    p.publish("demo.acts", &ACTS.replace("1.2.0", "2.0.0"));
    p.publish("demo.cities", CITIES);
    p.write("a.psefo", &format!("import demo.cities.north\nimport demo.acts.act_1\n\n{}", says("{north} e {act_1}.")));
    assert!(p.run(&["tree", "a.psefo"]).unwrap_err().contains("psefo add NAME"));

    let said = p.run(&["add", "demo.cities", "--from", "../registry"]).unwrap();
    assert!(said.contains("demo.cities 1.0.0") && said.contains("demo.acts 1.2.0"), "{said}");
    assert_eq!(p.read("packages/demo/acts.psefo"), ACTS);
    assert!(p.read("psefo.lock").contains(&psefo::prints::sha256(ACTS.as_bytes())));
    assert!(p.run(&["tree", "a.psefo"]).unwrap().contains("1.001"));
    assert!(p.run(&["packages"]).unwrap().contains("demo.acts 1.2.0  4 things"));
    assert!(p.run(&["packages", "3.003"]).unwrap().contains("import demo.acts.act_3  # Gazette"));

    // another version that what is here cannot take is refused, and nothing is written
    let lock = p.read("psefo.lock");
    let why = p.run(&["add", "demo.acts", "2.0.0", "--from", "../registry"]).unwrap_err();
    assert!(why.contains("demo.cities needs demo.acts \"1.1.0\""), "{why}");
    assert_eq!((p.read("psefo.lock"), p.read("packages/demo/acts.psefo")), (lock, ACTS.to_owned()));

    // with no name, what the lock has comes again
    fs::remove_dir_all(p.0.join("book/packages")).unwrap();
    assert!(p.run(&["tree", "a.psefo"]).unwrap_err().contains("run psefo add"));
    p.run(&["add"]).unwrap();
    assert!(p.run(&["tree", "a.psefo"]).is_ok());
    assert!(p.run(&["add"]).unwrap().contains("nothing to bring"));
}

#[test]
fn what_writes_in_a_book_reads_its_packages_and_writes_in_none() {
    let p = Place::new("write");
    p.publish("demo.acts", ACTS);
    p.run(&["add", "demo.acts", "--from", "../registry"]).unwrap();
    p.write("a.psefo", &format!("import demo.acts.act_1\n\n\n{}", says("O {act_1}.")));
    p.write("data/none.jsonl", "");
    p.run(&["fmt", "a.psefo", "--write"]).unwrap();
    assert!(p.read("a.psefo").starts_with("import demo.acts.act_1\n\npsefo p"));
    p.run(&["record", "a.psefo", "--data", "data", "--at", "2027-01-02T00:00:00Z"]).unwrap();
    p.run(&["build", "."]).unwrap();
    assert_eq!(p.read("packages/demo/acts.psefo"), ACTS);
}

#[test]
fn a_text_that_is_not_the_one_of_its_print_is_refused() {
    let p = Place::new("print");
    p.publish("demo.acts", ACTS);
    p.write("a.psefo", &format!("import demo.acts.act_1\n\n{}", says("O {act_1}.")));
    let there = p.0.join("registry/demo/acts/1.2.0.psefo");
    fs::write(&there, ACTS.replace("1.001", "1.009")).unwrap();
    assert!(p.run(&["add", "demo.acts", "--from", "../registry"]).unwrap_err().contains("E402"));
    assert!(!p.has("packages") && !p.has("psefo.lock"));

    fs::write(&there, ACTS).unwrap();
    p.run(&["add", "demo.acts", "--from", "../registry"]).unwrap();
    p.write("packages/demo/acts.psefo", &ACTS.replace("1.001", "1.009"));
    assert!(p.run(&["tree", "a.psefo"]).unwrap_err().contains("not changed by hand"));
    assert!(p.run(&["add"]).unwrap_err().contains("not changed by hand"));
}

#[test]
fn a_package_of_the_author_is_found_and_never_written_over() {
    let p = Place::new("own");
    p.publish("demo.acts", ACTS);
    p.write("packages/demo/acts.psefo", &ACTS.replace("1.001", "1.009"));
    p.write("psefo/a.psefo", &format!("import demo.acts.act_1\n\n{}", says("O {act_1}.")));
    assert!(p.run(&["tree", "psefo/a.psefo"]).unwrap().contains("1.009"));
    assert!(p.run(&["add", "demo.acts", "--from", "../registry"]).unwrap_err().contains("not written over"));
    assert!(p.run(&["add", "../x", "--from", "../registry"]).unwrap_err().contains("is not the name of a package"));
    assert!(p.run(&["add", "demo.acts", "--from", "http://example.org"]).is_err());
    p.write("packages/demo/acts.psefo", CITIES);
    assert!(p.run(&["tree", "psefo/a.psefo"]).unwrap_err().contains("does not say package demo.acts"));
}
