//! Speech, conclusions and every book of a folder as one context.
use psefo::prints::sha256;
use serde_json::Value;
use std::{fs, path::PathBuf, process::Command};

const ROWS: &str = "{\"city\":1,\"name\":\"North\",\"loans\":60}\n{\"city\":2,\"name\":\"South\",\"loans\":30}\n";
const SPEECH: &str = "Session of 4 March.\nAna Lima: We will open every library on Sunday,\nand nobody will pay for a book.\n";

struct Shelf(PathBuf);
impl Shelf {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("psefo-context-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Self(dir)
    }
    fn write(&self, path: &str, text: &str) {
        let p = self.0.join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap()
    }
    /// A book with two claims over the same rows, and what comes after them in its psefo.
    fn book(&self, name: &str, more: &str, text: &str) {
        self.write(&format!("{name}/data/city.jsonl"), ROWS);
        self.write(&format!("{name}/data/session.txt"), SPEECH);
        let head = format!(
            "book {name} written_in en\n  title\n    en \"{name}\"\n\ndataset \"city\"\n  source \"City libraries\"\n  rows 2\n  sha256 \"{}\"\n  sql\n    select city, name, loans from loans_2022\n\nperiod now\n  covers 2022\n\nuniverse cities\n  from \"city\"\n  key city\n  label name\n  size 2\n\nmeasure loans\n  from \"city\"\n  value loans\n  unit \"books\"\n  during now\n\npsefo {name}_a\n\n  claim {name}_north\n    loans of \"North\" in cities\n    is 60\n\n  claim {name}_south\n    loans of \"South\" in cities\n    is 30\n",
            sha256(ROWS.as_bytes())
        );
        self.write(
            &format!("{name}/psefo/book.psefo"),
            &format!("{head}{more}\n  en\n    # One\n\n    North lent {{{name}_north}} and South {{{name}_south}}. {text}\n"),
        )
    }
    fn run(&self, args: &[&str]) -> (i32, String, Value) {
        let o = Command::new(env!("CARGO_BIN_EXE_psefo")).args(args).current_dir(&self.0).output().unwrap();
        let out = String::from_utf8(o.stdout).unwrap() + &String::from_utf8(o.stderr).unwrap();
        (o.status.code().unwrap(), out.clone(), serde_json::from_str(&out).unwrap_or_default())
    }
}
impl Drop for Shelf {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn quote(more: &str) -> String {
    format!(
        "\n  claim vow\n    quote \"We will open every library on Sunday, and nobody will pay for a book.\"\n    in \"session\"\n    text_sha256 \"{}\"\n    normalize\n{more}",
        sha256(SPEECH.as_bytes())
    )
}
const WHO: &str = "    said_by \"Ana Lima\"\n    on 2022-03-04\n";

#[test]
fn a_speech_is_word_for_word_in_the_archived_text_and_so_is_who_said_it() {
    let s = Shelf::new("speech");
    let build = |more: &str, text: &str| {
        s.book("a", more, text);
        s.run(&["build", "a"])
    };
    let (code, out, _) = build(&quote(WHO), "Lima said “{vow: nobody will pay for a book}”.");
    assert!(code == 0 && !out.contains("session.txt"), "{out}");
    let (code, out, _) = build(&quote(WHO), "“{vow: We will open every library […] and nobody will pay}”, Lima said.");
    assert_eq!(code, 0, "{out}");
    for text in [
        "Lima said “{vow: nobody will buy a book}”.",
        // pieces in the order they were said, and no piece of a word
        "Lima said “{vow: nobody will pay […] open every library}”.",
        "Lima said “{vow: body will pay for a book}”.",
    ] {
        let (code, out, _) = build(&quote(WHO), text);
        assert!(code != 0 && out.contains("E308") && out.contains("does not have these words"), "{text}: {out}");
    }
    let (code, out, _) = build(&quote(&WHO.replace("Ana Lima", "Rui Costa")), "Costa said “{vow: nobody will pay}”.");
    assert!(code == 1 && out.contains("claim vow is unproven") && out.contains("does not name Rui Costa"), "{out}");
    let (code, out, _) = build(&quote(WHO).replace("nobody will", "no one will"), "Lima said “{vow: no one will pay}”.");
    assert!(code == 1 && out.contains("claim vow is false"), "{out}");
}

#[test]
fn a_speech_in_another_language_has_the_words_of_its_translation_and_trust_says_so() {
    let s = Shelf::new("translated");
    let more = quote(&format!("{WHO}    translated pt \"Ninguém pagará por um livro.\"\n"));
    let pt = |w: &str| {
        format!(
            "Lima: “{{vow: nobody will pay}}”.\n\n  pt\n    # Um\n\n    O norte emprestou {{a_north}} e o sul {{a_south}}. Lima: “{{vow: {w}}}”."
        )
    };
    s.book("a", &more, &pt("Ninguém pagará"));
    let path = s.0.join("a/psefo/book.psefo");
    let text = fs::read_to_string(&path).unwrap().replace("title\n    en \"a\"", "title\n    en \"a\" pt \"a\"");
    fs::write(&path, text).unwrap();
    let (code, out, _) = s.run(&["build", "a"]);
    assert_eq!(code, 0, "{out}");
    let (_, out, _) = s.run(&["trust", "a/psefo/book.psefo", "--data", "a/data"]);
    assert!(out.contains("vow: that Ana Lima said it") && out.contains("its translation (pt)"), "{out}");
    // what fmt writes is what it reads
    let (_, once, _) = s.run(&["fmt", "a/psefo/book.psefo", "--data", "a/data"]);
    assert!(once.contains("said_by \"Ana Lima\"") && once.contains("translated pt"), "{once}");
    s.write("a/psefo/book.psefo", &once);
    assert_eq!(s.run(&["fmt", "a/psefo/book.psefo", "--data", "a/data"]).1, once);
    s.book("a", &more, &pt("Todos pagarão"));
    assert!(s.run(&["build", "a"]).1.contains("E308"));
}

const IDEA: &str = "\n  concluded closer\n    from a_north, a_south\n    because \"the north lends the double\"\n";

#[test]
fn a_conclusion_falls_with_what_it_is_drawn_from() {
    let s = Shelf::new("idea");
    let build = |more: &str| {
        s.book("a", more, "So the north reads more.{=closer}");
        s.run(&["build", "a"])
    };
    assert_eq!(build(IDEA).0, 0, "{}", build(IDEA).1);
    let (_, out, _) = s.run(&["coverage", "a/psefo/book.psefo", "--data", "a/data"]);
    assert!(out.contains("1 concluded from what holds") && out.contains("1 proved"), "{out}");
    let (_, out, _) = s.run(&["why", "closer", "a/psefo/book.psefo", "--data", "a/data"]);
    assert!(out.contains("data: city") && out.contains("the step is of who wrote it: the north lends the double"), "{out}");
    let (_, out, _) = s.run(&["fmt", "a/psefo/book.psefo", "--data", "a/data"]);
    assert!(out.contains("concluded closer\n    from a_north, a_south\n    because"), "{out}");

    // a premise nobody checked is no ground, and neither is one under another conclusion
    let open = "\n  unchecked mood\n    because \"nobody asked\"\n";
    let on = |x: &str| IDEA.replace("a_south\n", &format!("{x}\n"));
    let text = "The north reads more.{=closer} They like it.{=mood}";
    s.book("a", &format!("{open}{}", on("mood")), text);
    let (code, out, _) = s.run(&["build", "a"]);
    assert!(code == 1 && out.contains("the conclusion closer falls: mood is not checked"), "{out}");
    let chain = "\n  concluded first\n    from mood\n    because \"they say so\"\n";
    s.book("a", &format!("{open}{chain}{}", on("first")), &format!("{text} It is known.{{=first}}"));
    assert!(s.run(&["build", "a"]).1.contains("closer falls: first falls: mood is not checked"));

    // what undoes it, once it holds
    let (code, out, _) = build(&IDEA.replace("    because", "    unless a_south\n    because"));
    assert!(code == 1 && out.contains("a_south holds, and undoes it"), "{out}");
    assert!(build(&on("a_sout")).1.contains("E203: closer is concluded from a_sout, and there is no such statement"));
    assert!(build(&on("closer")).1.contains("E203: a conclusion is drawn from itself: closer"));
    assert!(build(&IDEA.replace("    because \"the north lends the double\"\n", "")).1.contains("E103"));
}

#[test]
fn a_strict_build_takes_no_statement_with_nothing_behind_it() {
    let s = Shelf::new("strict");
    for (text, bare) in [
        ("It was a day like others.", false),
        ("Loans tripled.", true),
        ("Therefore the north reads more.", true),
        ("Lima said “we will open every library on Sunday morning”.", true),
        ("It is in “The Library”.", false),
    ] {
        s.book("a", "", text);
        assert_eq!(s.run(&["build", "a"]).0, 0, "{text}");
        let (code, out, _) = s.run(&["build", "a", "--strict"]);
        assert_eq!(code == 1 && out.contains("nothing is behind this sentence of psefo a_a"), bare, "{text}: {out}");
    }
}

#[test]
fn the_books_of_a_folder_are_one_context() {
    let s = Shelf::new("world");
    let lent = "\n  cited b_loans 60\n    source \"The book a\"\n    proved_in a claim a_north\n";
    s.book("a", "", "");
    s.book("b", lent, "The other book says {b_loans}.");
    let recorded = s.run(&["record", "a/psefo/book.psefo", "--data", "a/data", "--at", "2027-01-01T00:00:00Z"]);
    assert_eq!(recorded.0, 0, "{}", recorded.1);
    let world = || s.run(&["world", ".", "--json"]);
    let (code, out, v) = world();
    assert!(code == 0 && v["books"].as_object().unwrap().len() == 2, "{out}");
    assert_eq!(v["uses"]["b.b_loans"][0], "a.a_north");
    assert_eq!(v["shared"], 2);

    // the other book says another number now: this one falls, and neither was touched alone
    s.book("b", &lent.replace("60", "61"), "The other book says {b_loans}.");
    let (code, out, v) = world();
    assert!(code == 1 && v["errors"][0].as_str().unwrap().starts_with("b: E210: b_loans"), "{out}");

    // one question over one source, and two answers: the rows of b are others
    s.book("b", "", "");
    let other = ROWS.replace("60", "66");
    s.write("b/data/city.jsonl", &other);
    let path = s.0.join("b/psefo/book.psefo");
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, text.replace(&sha256(ROWS.as_bytes()), &sha256(other.as_bytes())).replace("is 60", "is 66")).unwrap();
    let (code, out, v) = world();
    assert!(code == 1 && v["errors"].as_array().unwrap().len() == 1, "{out}");
    assert!(
        v["errors"][0].as_str().unwrap().contains("a.a_north and b.b_north answer one question in two ways: 60 and 66"),
        "{out}"
    );
    assert!(v["warnings"][0].as_str().unwrap().contains("frozen at different times"), "{out}");

    // another source is another question
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, text.replace("City libraries", "State libraries")).unwrap();
    assert_eq!(world().0, 0, "{}", world().1);

    fs::write(&path, text.replace("book b written_in", "book a written_in")).unwrap();
    assert!(world().1.contains("E204: two books are named a"));
}

/// The signed record reads the archived text of a quote, and its leaf has the print of that text.
#[test]
fn a_speech_is_in_the_ledger_as_it_was_checked() {
    let s = Shelf::new("ledger");
    let more = format!("{}{IDEA}", quote(WHO)).replace("closer", "idea");
    s.book("a", &more, "Lima said “{vow: nobody will pay}”. So the north reads more.{=idea}");
    let data = psefo::ledger::store::DirData::from_dir(&s.0.join("a/data")).unwrap();
    let key = psefo::ledger::signing::KeyPair::from_seed([7; 32]);
    let store = psefo::ledger::store::LedgerStore::open(s.0.join("log"));
    store.init("books.test").unwrap();
    let text = fs::read_to_string(s.0.join("a/psefo/book.psefo")).unwrap();
    store.commit_book(vec![("book.psefo".into(), text)], &data, &key, "2027-01-01T00:00:00Z").unwrap();
    let all = store.load_entries().unwrap();
    let vow = all.iter().find(|e| e.claim_id == "vow").unwrap();
    assert_eq!(vow.verdict, psefo::Verdict::True);
    assert_ne!(vow.prints.data, sha256(b"{}"));
    // a conclusion is not a verdict, so nobody signs one
    assert!(all.iter().all(|e| e.claim_id != "idea") && all.len() == 3);
}

#[test]
fn what_scores_a_model_knows_speech_bound_words_and_conclusions() {
    use psefo::neural::{alignment::canonical_reading, detector::*, reward::*};
    let text = "Lima said “{vow: nobody will pay}” and loans {north: almost tripled}.";
    assert_eq!(extract_linked_ids(text), ["vow", "north"]);
    let audit = ClaimDetector::baseline().audit(text, None);
    assert_eq!((audit.covered_sentences, audit.uncovered.len()), (1, 0));
    let found = |t: &str| ClaimDetector::baseline().detect(t).into_iter().flat_map(|s| s.categories).collect::<Vec<_>>();
    assert!(found("Portanto, o plano falhou.").contains(&"conclusion".to_owned()));
    assert!(found("Lima said “we will open every library on Sunday”.").contains(&"speech".to_owned()));
    let quoted = serde_json::json!({"claim": {"op": "quote", "text": "We will open.", "said_by": "Ana Lima"}});
    assert_eq!(canonical_reading(&quoted), "Ana Lima said: \"We will open.\".");

    let s = Shelf::new("reward");
    s.book("a", "", "");
    let book = fs::read_to_string(s.0.join("a/psefo/book.psefo")).unwrap();
    let vocabulary = book.split_once("psefo a_a").unwrap().0;
    let data = FrozenData::from_dir(&s.0.join("a/data")).unwrap();
    let claim = "claim north\n  loans of \"North\" in cities\n  is 60\n";
    let idea = |from: &str| {
        format!("{claim}\nunchecked mood\n  because \"nobody asked\"\n\nconcluded more\n  from {from}\n  because \"so\"\n")
    };
    let score = |c: &str| PsefoOracle.score(c, vocabulary, Some(&data), psefo::Verdict::True);
    assert_eq!(score(&idea("north")).eval_reward, 0.5, "{:?}", score(&idea("north")).diagnostics);
    assert!(score(&idea("mood")).eval_reward < 0.0);
    let vow = quote(WHO).lines().map(|l| l.strip_prefix("  ").unwrap_or(l)).collect::<Vec<_>>().join("\n");
    assert_eq!(score(&vow).eval_reward, 0.5, "{:?}", score(&vow).diagnostics);
}
