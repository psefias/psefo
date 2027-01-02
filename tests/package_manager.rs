//! What a person does with packages from the first line of one to the day a version is withdrawn, over a folder that is the
//! place where they are published.
use serde_json::Value;
use std::path::PathBuf;
use std::{fs, process::Command};

struct Place(PathBuf);
impl Place {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("psefo-manager-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("book")).unwrap();
        Self(fs::canonicalize(dir).unwrap())
    }
    fn run(&self, args: &[&str]) -> Result<String, String> {
        let out = Command::new(env!("CARGO_BIN_EXE_psefo")).args(args).current_dir(self.0.join("book")).output().unwrap();
        let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
        if out.status.success() { Ok(text(out.stdout)) } else { Err(text(out.stderr) + &text(out.stdout)) }
    }
    fn ok(&self, args: &str) -> String {
        self.run(&args.split(' ').collect::<Vec<_>>()).unwrap_or_else(|e| panic!("{args}: {e}"))
    }
    fn no(&self, args: &str) -> String {
        self.run(&args.split(' ').collect::<Vec<_>>()).expect_err(args)
    }
    fn write(&self, file: &str, text: &str) {
        let path = self.0.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap()
    }
    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.0.join(file)).unwrap()
    }
    fn has(&self, file: &str) -> bool {
        self.0.join(file).exists()
    }
    fn publish(&self, text: &str) -> Result<String, String> {
        self.write("new.psefo", text);
        self.run(&["publish", "../new.psefo", "--to", "../registry"])
    }
    fn lock(&self) -> Value {
        serde_json::from_str(&self.read("book/psefo.lock")).unwrap()
    }
}
impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
/// A package with things, and what it needs: "a 1.0.0", ["b 1.0.0"], ["one", "two"].
fn package(is: &str, needs: &[&str], things: &[&str]) -> String {
    let (name, version) = is.split_once(' ').unwrap();
    let mut out = format!("package demo.{name}\n  version \"{version}\"\n  about en \"Things of {name}\"\n");
    for n in needs {
        let (other, least) = n.split_once(' ').unwrap();
        out += &format!("  needs demo.{other} \"{least}\"\n")
    }
    out += &format!("\nkind {name}_kind\n  name en \"{name}\"\n");
    for t in things {
        out += &format!("\nthing {t} is {name}_kind \"{t}\"\n  source \"Gazette\"\n")
    }
    out
}

#[test]
fn a_package_goes_from_its_first_line_to_a_book() {
    let p = Place::new("first");
    let said = p.ok("new demo.boats");
    assert!(said.contains("demo.boats 0.1.0"), "{said}");
    assert!(p.no("new demo.boats").contains("there already") && p.no("new Demo").contains("not the name of a package"));
    let text = p.read("book/packages/demo/boats.psefo");
    assert_eq!(p.ok("fmt packages/demo/boats.psefo"), text, "what it starts is canonical");
    p.ok("publish packages/demo/boats.psefo --to ../registry");
    assert!(p.ok("publish packages/demo/boats.psefo --to ../registry").contains("published already"));
    p.write("book/packages/demo/boats.psefo", &text.replace("where it is read", "Gazette"));
    assert!(p.no("publish packages/demo/boats.psefo --to ../registry").contains("another text"));
    assert!(p.no("publish packages/demo/boats.psefo --to https://example.org").contains("published in a folder"));
    // what the author writes is never written over
    assert!(p.no("add demo.boats --from ../registry").contains("not written over"));
}

#[test]
fn what_came_only_for_another_goes_with_it() {
    let p = Place::new("remove");
    p.publish(&package("base 1.0.0", &[], &["b1"])).unwrap();
    p.publish(&package("one 1.0.0", &["base 1.0.0"], &["o1"])).unwrap();
    p.publish(&package("two 1.0.0", &["base 1.0.0"], &["t1"])).unwrap();
    p.ok("add demo.one --from ../registry");
    p.ok("add demo.two --from ../registry");
    assert_eq!(p.ok("packages tree"), "demo.one 1.0.0\n  demo.base 1.0.0\ndemo.two 1.0.0\n  demo.base 1.0.0\n");
    assert_eq!(p.lock()["packages"]["demo.base"]["needed"], true);
    assert!(p.lock()["packages"]["demo.one"].get("needed").is_none());

    let why = p.no("remove demo.base");
    assert!(why.contains("demo.base stays: demo.one, demo.two needs it"), "{why}");
    assert_eq!(p.ok("remove demo.one"), "demo.one 1.0.0 goes\n");
    assert!(!p.has("book/packages/demo/one.psefo") && p.has("book/packages/demo/base.psefo"));
    let said = p.ok("remove demo.two");
    assert!(said.contains("demo.base 1.0.0 goes") && !p.has("book/packages/demo/base.psefo"), "{said}");
    assert!(p.no("remove demo.two").contains("not in psefo.lock"));

    // one that somebody asked for stays when the other goes
    p.ok("add demo.one --from ../registry");
    p.ok("add demo.base");
    assert_eq!(p.ok("remove demo.one"), "demo.one 1.0.0 goes\n");
    assert!(p.has("book/packages/demo/base.psefo"));
}

#[test]
fn an_update_brings_what_breaks_nothing() {
    let p = Place::new("update");
    p.publish(&package("base 1.0.0", &[], &["b1"])).unwrap();
    p.publish(&package("one 1.0.0", &["base 1.0.0"], &["o1"])).unwrap();
    p.ok("add demo.one --from ../registry");
    assert!(p.ok("packages outdated").contains("every package is the newest"));
    p.publish(&package("base 1.1.0", &[], &["b1", "b2"])).unwrap();
    p.publish(&package("base 2.0.0", &[], &["b2"])).unwrap();
    p.publish(&package("one 1.10.0", &["base 1.0.0"], &["o1"])).unwrap();
    p.publish(&package("one 1.9.0", &["base 1.0.0"], &["o1"])).unwrap();
    // add with no name does not move what is here
    assert!(p.ok("add").contains("nothing to bring"));
    let old = p.ok("packages outdated");
    assert!(old.contains("demo.base 1.0.0  1.1.0: psefo update demo.base  2.0.0 may change"), "{old}");
    assert!(old.contains("demo.one 1.0.0  1.10.0: psefo update demo.one\n"), "{old}");
    let json: Value = serde_json::from_str(&p.ok("packages outdated --json")).unwrap();
    assert_eq!((json[0]["new"].as_str(), json[0]["newest"].as_str()), (Some("1.1.0"), Some("2.0.0")));

    let said = p.ok("update demo.one");
    assert!(said.contains("demo.one 1.0.0 -> 1.10.0") && !said.contains("demo.base"), "{said}");
    assert!(p.ok("update").contains("demo.base 1.0.0 -> 1.1.0"));
    assert!(p.ok("update").contains("nothing to bring"));
    assert!(p.no("update demo.two").contains("not in psefo.lock"));
}

#[test]
fn versions_that_do_not_agree_are_put_together_another_way() {
    let p = Place::new("agree");
    p.publish(&package("base 1.0.0", &[], &["b1"])).unwrap();
    p.publish(&package("base 2.0.0", &[], &["b2"])).unwrap();
    p.publish(&package("one 1.0.0", &["base 1.0.0"], &["o1"])).unwrap();
    p.publish(&package("two 1.0.0", &["base 1.0.0"], &["t1"])).unwrap();
    p.publish(&package("two 2.0.0", &["base 2.0.0"], &["t1"])).unwrap();
    p.ok("add demo.one --from ../registry");
    // the newest needs another base, and the one before it agrees with what is here
    let said = p.ok("add demo.two --from ../registry");
    assert!(said.contains("demo.two 1.0.0"), "{said}");
    let lock = p.read("book/psefo.lock");
    let why = p.no("add demo.two 2.0.0");
    assert!(why.contains("demo.one needs demo.base \"1.0.0\"") && why.contains("\"2.0.0\""), "{why}");
    assert_eq!(p.read("book/psefo.lock"), lock);

    // a package that is here is moved when the new one needs it
    p.publish(&package("base 1.5.0", &[], &["b1", "b5"])).unwrap();
    p.publish(&package("three 1.0.0", &["base 1.5.0"], &["h1"])).unwrap();
    let said = p.ok("add demo.three --from ../registry");
    assert!(said.contains("demo.base 1.0.0 -> 1.5.0") && said.contains("demo.three 1.0.0"), "{said}");
    assert!(p.ok("packages check").contains("4 package(s)"));
}

#[test]
fn a_version_that_breaks_who_has_the_one_before_changes_its_first_number() {
    let p = Place::new("breaks");
    p.publish(&package("base 1.0.0", &[], &["b1", "b2"])).unwrap();
    let why = p.publish(&package("base 1.1.0", &[], &["b2"])).unwrap_err();
    assert!(why.contains("so it is 2.0.0") && why.contains("the thing b1 is not there any more"), "{why}");
    assert!(!p.has("registry/demo/base/1.1.0.psefo"));
    let why = p.publish(&package("base 1.1.0", &[], &["b1", "b2"]).replace("base_kind", "k")).unwrap_err();
    assert!(why.contains("b1 was base_kind and is k") && why.contains("the kind base_kind is not there"), "{why}");
    p.publish(&package("base 2.0.0", &[], &["b2"])).unwrap();
    // who still has the first may get more of it
    p.publish(&package("base 1.1.0", &[], &["b1", "b2", "b3"])).unwrap();
    // one that is wrong is not published, and neither is one that needs what is not there
    assert!(p.publish(&package("bad 1.0.0", &[], &["x"]).replace("  source \"Gazette\"\n", "")).unwrap_err().contains("E103"));
    assert!(p.publish(&package("bad 1.0.0", &["none 1.0.0"], &["x"])).unwrap_err().contains("none"));
    assert!(!p.has("registry/demo/bad"));
}

#[test]
fn a_version_that_was_withdrawn_is_kept_and_not_taken() {
    let p = Place::new("withdraw");
    p.publish(&package("base 1.0.0", &[], &["b1"])).unwrap();
    p.publish(&package("base 1.1.0", &[], &["b1"])).unwrap();
    p.ok("add demo.base --from ../registry");
    let out = p.run(&["withdraw", "demo.base", "1.1.0", "--to", "../registry", "--because", "a \"wrong\" date"]);
    assert!(out.unwrap().contains("is withdrawn"));
    assert!(p.read("registry/demo/base/index.psefo").contains("withdrawn because \"a \\\"wrong\\\" date\""));
    assert!(p.ok("packages info demo.base --from ../registry").contains("version 1.1.0"));
    assert!(p.ok("packages outdated").contains("withdrawn: a \"wrong\" date"));
    // who has it goes on, also when its text is gone and when nothing else serves
    fs::remove_dir_all(p.0.join("book/packages")).unwrap();
    assert!(p.no("packages check").contains("psefo add"));
    assert!(p.ok("add").contains("demo.base 1.1.0"));
    assert!(p.ok("update").contains("nothing to bring"));
    // and nobody new takes it
    let why = p.no("add demo.base 1.1.0");
    assert!(why.contains("was withdrawn: a \"wrong\" date"), "{why}");
    fs::remove_file(p.0.join("book/psefo.lock")).unwrap();
    fs::remove_dir_all(p.0.join("book/packages")).unwrap();
    assert!(p.ok("add demo.base --from ../registry").contains("demo.base 1.0.0"));
    assert!(p.no("withdraw demo.base 9.0.0 --to ../registry --because x").contains("has no demo.base 9.0.0"));
    assert!(p.no("withdraw demo.base 1.0.0 --to ../registry").contains("--because"));
}

const LIST: &str = r#"package psefo.packages
  version "1.0.0"

kind package_name
  name en "package"

thing demo_base is package_name "demo.base"
  full pt "Ações públicas" en "Public actions"
  source "here"

thing demo_one is package_name "demo.one"
  full pt "Barcos" en "Boats"
  source "here"
"#;

#[test]
fn a_published_package_is_found_by_what_it_has() {
    let p = Place::new("find");
    assert!(p.no("packages find boats --from ../registry").contains("no list of its packages"));
    p.publish(LIST).unwrap();
    // any order, with no accents and no capitals
    let said = p.ok("packages find PUBLICAS acoes --from ../registry");
    assert_eq!(said, "psefo add demo.base  # pt \"Ações públicas\" en \"Public actions\"\n");
    assert!(p.ok("packages find demo. --from ../registry").lines().count() == 2);
    assert!(p.ok("packages find trains --from ../registry").contains("no package has \"trains\""));
    let json: Value = serde_json::from_str(&p.ok("packages find boats --from ../registry --json")).unwrap();
    assert_eq!((json[0]["name"].as_str(), json[0]["about"]["en"].as_str()), (Some("demo.one"), Some("Boats")));
    p.publish(&package("base 1.0.0", &[], &["b1", "b2"])).unwrap();
    let said = p.ok("packages info demo.base --from ../registry");
    assert!(said.contains("about en \"Things of base\"") && said.contains("1 kinds, 0 relations, 2 things"), "{said}");
}

#[test]
fn an_agent_finds_and_adds_a_package() {
    use std::io::Write;
    let p = Place::new("agent");
    p.publish(LIST).unwrap();
    p.publish(&package("base 1.0.0", &[], &["b1"])).unwrap();
    let (book, registry) = (p.0.join("book"), p.0.join("registry"));
    let call = |id: u8, name: &str, args: Value| serde_json::json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": args } });
    let asked = [
        call(1, "psefo_packages_find", serde_json::json!({ "words": "public", "from": registry })),
        call(2, "psefo_packages_add", serde_json::json!({ "dir": book, "name": "demo.base", "from": registry })),
        call(3, "psefo_packages_info", serde_json::json!({ "name": "demo.base", "from": registry })),
        call(4, "psefo_packages_add", serde_json::json!({ "name": "demo.base" })),
    ];
    let mut c = Command::new(env!("CARGO_BIN_EXE_psefo"));
    let mut c = c.arg("mcp").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
    let mut to = c.stdin.take().unwrap();
    asked.iter().for_each(|a| writeln!(to, "{a}").unwrap());
    drop(to);
    let out = String::from_utf8(c.wait_with_output().unwrap().stdout).unwrap();
    let all: Vec<&str> = out.lines().collect();
    assert!(all[0].contains("demo.base") && all[2].contains("1.0.0"), "{out}");
    assert!(p.has("book/packages/demo/base.psefo") && p.has("book/psefo.lock"), "{out}");
    assert!(all[3].contains("needs \\\"dir\\\"") || all[3].contains("needs \\\\\\\"dir"), "{}", all[3]);
}

#[test]
fn what_is_not_of_a_command_is_refused() {
    let p = Place::new("refused");
    for (args, says) in [
        ("remove", "remove needs a package"),
        ("new", "new needs the name"),
        ("publish x.psefo", "--to DIR"),
        ("publish", "publish needs"),
        ("withdraw a", "withdraw needs"),
        ("packages find", "find needs words"),
        ("packages info", "info needs one package"),
        ("packages tree x", "takes nothing more"),
        ("update --from ../registry", "--from is of"),
        ("add a --to x", "--to is of"),
        ("add ../up", "not the name of a package"),
        ("packages info ../up", "not the name of a package"),
    ] {
        let why = p.no(args);
        assert!(why.contains(says), "{args}: {why}");
    }
}

/// A country and its capital, and a language: what two packages say of one name when it is of two kinds.
#[test]
fn two_kinds_may_have_things_of_one_name() {
    use psefo::{Vocabulary, parse};
    let text = |kind: &str, end: &str| {
        format!(
            "kind country\n  name en \"Country\"\n\nkind city\n  name en \"City\"\n\n\
             relation capital_of\n  from city to country\n  says en \"is the capital of\"\n\n\
             thing sg is country \"SG\"\n  full en \"Singapore\"\n  source \"S\"\n\n\
             thing sg_city is {kind} \"Singapore city\"\n  full en \"Singapore\"\n  source \"S\"\n{end}"
        )
    };
    let wrong = |t: &str| parse(t, &Vocabulary::default(), None).problems.iter().map(|p| p.code.to_string()).collect::<Vec<_>>();
    // the end of the relation is the one of the kind it goes to
    assert!(wrong(&text("city", "  capital_of \"Singapore\"\n")).is_empty());
    assert_eq!(wrong(&text("country", "")), ["E204", "E204"]);
}
