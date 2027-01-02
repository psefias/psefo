//! What a person sees in a terminal, and that a program sees none of it.
use std::process::Command;

fn psefo(args: &[&str], env: &[(&str, &str)]) -> (Option<i32>, String, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_psefo"));
    c.args(args).env_remove("CLICOLOR_FORCE").env_remove("NO_COLOR").env("TERM", "xterm").envs(env.iter().copied());
    let o = c.output().unwrap();
    (o.status.code(), String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap())
}
const PERSON: (&str, &str) = ("CLICOLOR_FORCE", "1");
const PLAIN: (&str, &str) = ("NO_COLOR", "1");
fn file(name: &str, text: &str) -> String {
    let dir = std::env::temp_dir().join(format!("psefo-terminal-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    path.to_str().unwrap().to_owned()
}
const WRONG: &str = "period y\n  covers 2022\n\nmeasure m\n  from \"d\"\n  value \"ação\" nothing\n  unit \"x\"\n";

#[test]
fn a_problem_has_its_line_and_a_mark_under_its_place() {
    let f = file("wrong.psefo", WRONG);
    let (code, _, plain) = psefo(&["tree", &f], &[]);
    assert_eq!(code, Some(2));
    let first = plain.lines().next().unwrap();
    let at = first.strip_prefix(&format!("{f}:")).unwrap().split(' ').next().unwrap().to_owned();
    let (row, column) = at.split_once(':').unwrap();
    assert!(!plain.contains('\u{1b}') && !plain.contains('^'), "{plain}");
    let (code, _, seen) = psefo(&["tree", &f], &[PERSON, PLAIN]);
    let own = WRONG.lines().nth(row.parse::<usize>().unwrap() - 1).unwrap();
    assert!(code == Some(2) && seen.starts_with("error E") && seen.contains(&format!("at {f}:{at}\n{row} │ {own}\n")), "{seen}");
    let mark = seen.lines().find(|l| l.contains('^')).unwrap().split_once("│ ").unwrap().1;
    assert_eq!(mark.find('^').unwrap() + 1, column.parse::<usize>().unwrap(), "{seen}");
    assert!(psefo(&["tree", &f], &[PERSON]).2.contains("\u{1b}[1;31m"));
}

#[test]
fn a_text_is_shown_with_its_colors_or_without() {
    let f = file("show.psefo", "# a note\nperiod y\n  covers 2022\n  label \"ação 😀\" x\n");
    let (code, plain, _) = psefo(&["show", &f], &[]);
    assert_eq!((code, plain.as_str()), (Some(0), "1 │ # a note\n2 │ period y\n3 │   covers 2022\n4 │   label \"ação 😀\" x\n"));
    let (_, colored, _) = psefo(&["show", &f], &[PERSON]);
    assert!(
        colored.contains("\u{1b}[35mperiod\u{1b}[0m\u{1b}[1m y\u{1b}[0m") && colored.contains("\u{1b}[32m\"ação 😀\"\u{1b}[0m x")
    );
    let mut bare = colored.clone();
    while let Some(i) = bare.find('\u{1b}') {
        let end = i + bare[i..].find('m').unwrap();
        bare.replace_range(i..=end, "")
    }
    assert_eq!(bare, plain);
}

#[test]
fn a_text_does_not_control_the_terminal() {
    let f = file("escape.psefo", "# \u{1b}[2J gone\nperiod \u{1b}]0;title\u{7}\n");
    for env in [&[][..], &[PERSON, PLAIN]] {
        for command in ["show", "tree"] {
            let (_, out, why) = psefo(&[command, &f], env);
            let seen = if command == "show" {
                out
            } else if env.is_empty() {
                continue;
            } else {
                why
            };
            assert!(!seen.contains('\u{1b}') && !seen.contains('\u{7}') && !seen.is_empty(), "{seen:?}");
        }
    }
}

#[test]
fn each_command_has_its_help() {
    let (code, all, _) = psefo(&["help"], &[]);
    assert!(code == Some(0) && !all.contains('\u{1b}') && all == psefo(&["--help"], &[]).1 && all == psefo(&[], &[]).1);
    let names: Vec<&str> = all.lines().filter_map(|l| l.strip_prefix("  psefo ")?.split(' ').next()).collect();
    let names: Vec<&str> = names.into_iter().filter(|n| !["help", "--version"].contains(n)).collect();
    assert!(names.len() > 25);
    for n in names {
        let (code, one, _) = psefo(&["help", n], &[]);
        assert!(code == Some(0) && one.starts_with(&format!("psefo {n}: ")) && one.contains("\nTry\n  psefo "), "{one}");
        if !["ledger", "neural"].contains(&n) {
            assert_eq!(psefo(&[n, "--help"], &[]).1, one);
        }
    }
    assert!(
        psefo(&["help", "rows"], &[]).1.contains("--max-bytes") && psefo(&["help", "all"], &[]).1.contains("psefo narration")
    );
}

#[test]
fn a_command_that_is_not_there_has_the_nearest_one() {
    for args in [&["chek"][..], &["help", "chek"], &["chek", "a.psefo"]] {
        let (code, out, why) = psefo(args, &[]);
        assert!(code == Some(2) && out.is_empty() && why.contains("did you mean psefo check?"), "{why}");
    }
    let (code, _, why) = psefo(&["check"], &[]);
    assert!(code == Some(2) && why.starts_with("check needs a file\n") && why.contains("--data"), "{why}");
}
