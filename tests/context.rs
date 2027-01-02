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

const RULE: &str = "\nrule reads_more\n  when loans of \"?a\" in cities\n       is higher_than\n       loans of \"?b\" in cities\n  says en \"{a} reads more than {b}\"\n  because \"a loan is a book that was read\"\n";
const STEP: &str = "\n  claim double\n    loans of \"North\" in cities\n    is higher_than\n    loans of \"South\" in cities\n\n  concluded more\n    by reads_more\n    from double\n";

#[test]
fn a_conclusion_by_a_rule_has_its_step_checked_and_says_only_what_the_rule_gives() {
    let s = Shelf::new("rule");
    let build = |rule: &str, step: &str, text: &str| {
        s.book("a", step, text);
        let path = s.0.join("a/psefo/book.psefo");
        let book = fs::read_to_string(&path).unwrap().replace("\npsefo a_a\n", &format!("{rule}\npsefo a_a\n"));
        fs::write(path, book).unwrap();
        s.run(&["build", "a", "--strict"])
    };
    let said = "So {more}.";
    let (code, out, _) = build(RULE, STEP, said);
    assert_eq!(code, 0, "{out}");
    let (_, out, tree) = s.run(&["tree", "a/psefo/book.psefo", "--data", "a/data"]);
    assert!(out.contains("So North reads more than South{=more}."), "{out}");
    assert_eq!(tree["rules"]["reads_more"]["because"], "a loan is a book that was read");
    // a reader without the data prints the same words
    fs::rename(s.0.join("a/data"), s.0.join("a/away")).unwrap();
    let (_, out, _) = s.run(&["tree", "a/psefo/book.psefo"]);
    assert!(out.contains("So North reads more than South{=more}."), "{out}");
    fs::rename(s.0.join("a/away"), s.0.join("a/data")).unwrap();
    // the rule is taken on trust, once, and the step is not
    for args in [vec!["trust"], vec!["why", "more"]] {
        let args: Vec<&str> = args.into_iter().chain(["a/psefo/book.psefo", "--data", "a/data"]).collect();
        let (_, out, _) = s.run(&args);
        assert!(out.contains("rule reads_more is taken as true: a loan is a book that was read"), "{out}");
        assert!(!out.contains("the step is of who wrote it"), "{out}");
    }
    let (_, once, _) = s.run(&["fmt", "a/psefo/book.psefo", "--data", "a/data"]);
    assert!(once.contains("  when loans of city \"?a\"\n") && once.contains("    by reads_more\n"), "{once}");
    s.write("a/psefo/book.psefo", &once);
    assert_eq!(s.run(&["fmt", "a/psefo/book.psefo", "--data", "a/data"]).1, once);
    assert_eq!(s.run(&["build", "a"]).0, 0);

    for (rule, step, why) in [
        // another form, another rule, another number of statements
        (
            RULE.to_owned(),
            STEP.replace("from double", "from a_north"),
            "E309: more follows by reads_more, and a_north does not have",
        ),
        (RULE.to_owned(), STEP.replace("by reads_more", "by reads_mor"), "E203: more is concluded by reads_mor"),
        (
            RULE.to_owned(),
            STEP.replace("from double", "from double, a_north"),
            "E309: more is drawn from 2, and the rule reads_more needs 1",
        ),
        // the size a form says is a part of it
        (RULE.replace("is higher_than", "is 2 times"), STEP.replace("is higher_than", "is 3 times"), "E309"),
        // one name is one value everywhere in the rule
        (RULE.replace("?b", "?a").replace("{b}", "{a}"), STEP.to_owned(), "E309"),
        // a rule says nothing that its claims do not give, and no number
        (RULE.replace("{b}", "{c}"), STEP.to_owned(), "say {c}, in en"),
        (RULE.replace("reads more", "reads 3 times more"), STEP.to_owned(), "have a number, in en"),
        (RULE.replace("  because \"a loan is a book that was read\"\n", ""), STEP.to_owned(), "E103"),
        // a claim written with a key has no name to print
        (RULE.to_owned(), STEP.replace("\"North\"", "key 1"), "E309: more would print the code 1"),
        // what it is drawn from still has to hold
        (
            RULE.to_owned(),
            STEP.replace("North", "x").replace("South", "North").replace("x", "South"),
            "the conclusion more falls: double is false",
        ),
    ] {
        let (code, out, _) = build(&rule, &step, "So {more}. It is double.{=double}");
        assert!(code != 0 && out.contains(why), "{why}: {out}");
    }
}

#[test]
fn a_rule_may_need_another_conclusion_and_the_second_verifier_follows_each_step() {
    let s = Shelf::new("chain");
    let rows = format!("{ROWS}{{\"city\":3,\"name\":\"East\",\"loans\":10}}\n");
    let rules = format!(
        "{RULE}\nrule reads_more_through\n  when by reads_more a \"?x\", b \"?y\"\n  when by reads_more a \"?y\", b \"?z\"\n  says en \"{{x}}, through {{y}}, reads more than {{z}}\"\n  because \"more than more is more\"\n"
    );
    let over = |id: &str, a: &str, b: &str| {
        format!(
            "\n  claim {id}\n    loans of \"{a}\" in cities\n    is higher_than\n    loans of \"{b}\" in cities\n\n  concluded {id}_more\n    by reads_more\n    from {id}\n"
        )
    };
    let chain = |from: &str| format!("\n  concluded far\n    by reads_more_through\n    from {from}\n");
    let build = |steps: &str, rules: &str| {
        s.book("a", steps, "So {far}. It is so.{=two_more}");
        s.write("a/data/city.jsonl", &rows);
        let path = s.0.join("a/psefo/book.psefo");
        let book = fs::read_to_string(&path).unwrap();
        let book = book.replace("\npsefo a_a\n", &format!("{rules}\npsefo a_a\n")).replace("rows 2", "rows 3");
        let book = book.replace("size 2", "size 3").replace(&sha256(ROWS.as_bytes()), &sha256(rows.as_bytes()));
        fs::write(path, book).unwrap();
        s.run(&["build", "a", "--strict"])
    };
    let steps = |last: (&str, &str)| over("one", "North", "South") + &over("two", last.0, last.1);
    let (code, out, _) = build(&(steps(("South", "East")) + &chain("one_more, two_more")), &rules);
    assert_eq!(code, 0, "{out}");
    let (_, tree, _) = s.run(&["tree", "a/psefo/book.psefo", "--data", "a/data"]);
    assert!(tree.contains("So North, through South, reads more than East{=far}."), "{tree}");
    let (_, once, _) = s.run(&["fmt", "a/psefo/book.psefo", "--data", "a/data"]);
    assert!(once.contains("  when by reads_more a \"?x\", b \"?y\"\n"), "{once}");
    let (_, why, _) = s.run(&["why", "far", "a/psefo/book.psefo", "--data", "a/data"]);
    assert!(why.contains("rule reads_more is taken") && why.contains("rule reads_more_through is taken"), "{why}");

    // a verifier with no code of this one follows the steps of the tree, and refuses a tree with another middle
    let second = |tree: &str| {
        s.write("tree.json", tree);
        s.write("answer.json", &s.run(&["check", "a/psefo/book.psefo", "--data", "a/data", "--json"]).1);
        let verify = concat!(env!("CARGO_MANIFEST_DIR"), "/second/verify.py");
        let args = ["tree.json", "a/data", "--against", "answer.json"];
        let o = Command::new("python3").arg(verify).args(args).current_dir(&s.0).output().unwrap();
        (o.status.code().unwrap(), String::from_utf8(o.stdout).unwrap() + &String::from_utf8(o.stderr).unwrap())
    };
    let (code, out) = second(&tree);
    assert!(code == 0 && out.contains("3 of 3 conclusions hold"), "{out}");
    let mut other: Value = serde_json::from_str(&tree).unwrap();
    other["numbers"]["far"]["premises"] = serde_json::json!(["two_more", "one_more"]);
    let (code, out) = second(&other.to_string());
    assert!(code == 1 && out.contains("DIFFERENT far: here no step"), "{out}");

    for (steps, rules, why) in [
        // the middle is not the same one
        (
            steps(("North", "East")) + &chain("one_more, two_more"),
            rules.clone(),
            "E309: far follows by reads_more_through, and two_more",
        ),
        // a claim is not a conclusion
        (
            steps(("South", "East")) + &chain("one_more, two"),
            rules.clone(),
            "E309: far follows by reads_more_through, and two does",
        ),
        (steps(("South", "East")) + &chain("one_more, far"), rules.clone(), "E309"),
        (
            steps(("South", "East")) + &chain("one_more, two_more"),
            rules.replace("when by reads_more a", "when by reads_mor a"),
            "E203: the rule reads_more_through needs a conclusion by reads_mor",
        ),
        (steps(("South", "East")) + &chain("one_more, two_more"), rules.replace("b \"?z\"", "c \"?z\""), "has no \"?c\""),
        // a false claim brings down what is two steps away
        (
            over("one", "South", "North") + &over("two", "North", "East") + &chain("one_more, two_more"),
            rules.clone(),
            "far falls: one_more falls: one is false",
        ),
    ] {
        let (code, out, _) = build(&steps, &rules);
        assert!(code != 0 && out.contains(why), "{why}: {out}");
    }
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
