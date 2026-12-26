//! One program: the ledger, the neural part and the sources are commands of `psefo`.
#![cfg(all(feature = "source", feature = "ledger", feature = "neural"))]
use serde_json::{Value, json};
use std::io::Write;
use std::process::{Command, Stdio};

fn psefo(args: &[&str], input: &str) -> (Option<i32>, String, String) {
    let mut p = Command::new(env!("CARGO_BIN_EXE_psefo"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // a command that refuses at once may not read its input
    let _ = p.stdin.take().unwrap().write_all(input.as_bytes());
    let o = p.wait_with_output().unwrap();
    (o.status.code(), String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap())
}
/// A book whose only dataset is kept in a source.
fn book(tag: &str) -> String {
    let file = std::env::temp_dir().join(format!("psefo-one-{tag}-{}.psefo", std::process::id()));
    let print = "0".repeat(64);
    let text = format!(
        "source s\n  kind web\n  address \"https://api.example.org/list\"\n\ndataset \"loans\"\n  source \"the city\"\n  from s\n  rows 2\n  rows_sha256 \"{print}\"\n"
    );
    std::fs::write(&file, text).unwrap();
    file.to_str().unwrap().to_owned()
}

#[test]
fn each_part_answers_for_its_own_help() {
    let (code, all, _) = psefo(&["--help"], "");
    assert!(code == Some(0) && ["psefo draft", "psefo compare", "psefo ledger", "psefo neural"].iter().all(|c| all.contains(c)));
    for (part, says) in [("ledger", "psefo ledger verify RECEIPT.json"), ("neural", "psefo neural detect")] {
        for args in [&[part][..], &[part, "--help"]] {
            let (code, out, _) = psefo(args, "");
            assert!(code == Some(0) && out.contains(says) && !out.contains(&format!("psefo-{part}")), "{out}");
        }
        assert_eq!(psefo(&[part, "nothing"], "").0, Some(2));
    }
}

#[test]
fn a_source_is_read_only_when_its_host_is_named() {
    let file = book("host");
    for command in ["compare", "fetch"] {
        let (code, _, why) = psefo(&[command, &file], "");
        assert!(code == Some(2) && why.contains("--host"), "{why}");
    }
    let (_, _, why) = psefo(&["check", &file], "");
    assert!(why.contains("--data"), "{why}");
    for command in ["check", "compare", "fetch", "record", "recheck", "tables"] {
        let (code, _, why) = psefo(&[command, &file, "--host", "other.example.org"], "");
        assert!(code == Some(2) && why.contains("the host api.example.org is not allowed"), "{command}: {why}");
    }
    let (code, _, why) = psefo(&["draft", "https://api.example.org/list"], "");
    assert!(code == Some(2) && why.contains("is not allowed"), "{why}");
    let (_, _, why) = psefo(&["check", &file, "--host", "a.org", "--source", "x=/tmp"], "");
    assert!(why.contains("cannot be combined"), "{why}");
    std::fs::remove_file(file).unwrap();
}

#[test]
fn the_agent_has_the_query_only_with_a_source() {
    let ask =
        |method: &str, params: Value| format!("{}\n", json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }));
    let names = |args: &[&str]| -> Vec<String> {
        let v: Value = serde_json::from_str(&psefo(args, &ask("tools/list", json!({}))).1).unwrap();
        v["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_owned()).collect()
    };
    let (alone, with) = (names(&["mcp"]), names(&["mcp", "--host", "api.example.org"]));
    assert!(!alone.contains(&"psefo_query".into()) && with.len() == alone.len() + 1 && with.contains(&"psefo_query".into()));
    let call = |name: &str, args: Value| {
        let ask = ask("tools/call", json!({ "name": name, "arguments": args }));
        psefo(&["mcp", "--host", "api.example.org"], &ask).1
    };
    assert!(
        call("psefo_query", json!({ "address": "https://other.example.org/x" })).contains("other.example.org is not allowed")
    );
    let text = "dataset \"loans\"\n  source \"the city\"\n  rows 2\n  rows_sha256 \"00\"\n";
    let out = call("psefo_check", json!({ "files": { "a.psefo": text } }));
    assert!(out.contains("isError\":true"), "{out}");
}
