//! End-to-end integration tests for the `psefo mcp` stdio JSON-RPC 2.0 server.
use serde_json::{Value, json};
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn call_mcp(requests: &[Value]) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_psefo"))
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().unwrap();
        for req in requests {
            writeln!(stdin, "{req}").unwrap();
        }
    }
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

#[test]
fn handshake_tools_and_resources() {
    let replies = call_mcp(&[
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" } }
        }),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "ping" }),
        json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/list" }),
        json!({ "jsonrpc": "2.0", "id": 4, "method": "resources/list" }),
        json!({ "jsonrpc": "2.0", "id": 5, "method": "resources/read", "params": { "uri": "psefo://spec/standard" } }),
    ]);
    // notification produces no reply -> 5 replies total
    assert_eq!(replies.len(), 5);
    assert_eq!(replies[0]["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(replies[0]["result"]["serverInfo"]["name"], "psefo");
    assert_eq!(replies[1]["id"], 2);
    let tool_names: Vec<&str> =
        replies[2]["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert!(tool_names.contains(&"psefo_check"));
    assert!(tool_names.contains(&"psefo_check_multi_source"));
    assert!(tool_names.contains(&"psefo_tree"));
    assert!(tool_names.contains(&"psefo_fmt"));
    assert!(tool_names.contains(&"psefo_day"));
    assert!(tool_names.contains(&"psefo_codes"));
    assert!(tool_names.contains(&"psefo_standard"));
    let res_uris: Vec<&str> =
        replies[3]["result"]["resources"].as_array().unwrap().iter().map(|r| r["uri"].as_str().unwrap()).collect();
    assert!(res_uris.contains(&"psefo://spec/standard"));
    assert!(res_uris.contains(&"psefo://spec/schema"));
    assert!(res_uris.contains(&"psefo://spec/check-schema"));
    assert!(replies[4]["result"]["contents"][0]["text"].as_str().unwrap().contains("Psefo/1 Standard"));
}

#[test]
fn check_inline_datasets_true_false_and_unproven() {
    let vocab = r#"period y2026
  covers 2026

universe cities
  from "loans"
  key id
  label city
  size 3

measure reading
  from "loans"
  ratio readers / people
  unit "%"
  base "people"
  during y2026
"#;
    let claims = r#"claim c.true
  reading of "Beta" in cities
  is 60.0%

claim c.false
  reading of "Alfa" in cities
  is 90.0%

claim c.unproven
  reading of "Gamma" in cities
  is 50.0%
"#;
    let replies = call_mcp(&[json!({
        "jsonrpc": "2.0",
        "id": 10,
        "method": "tools/call",
        "params": {
            "name": "psefo_check",
            "arguments": {
                "files": { "book.psefo": vocab, "chapter.psefo": claims },
                "datasets": {
                    "loans": [
                        { "id": 1, "city": "Alfa", "people": 100, "readers": 50 },
                        { "id": 2, "city": "Beta", "people": 100, "readers": 60 },
                        { "id": 3, "city": "Gamma", "people": 100, "readers": null }
                    ]
                }
            }
        }
    })]);
    let res = &replies[0]["result"];
    assert_eq!(res["isError"], false);
    let sc = &res["structuredContent"];
    assert_eq!(sc["ok"], false);
    assert_eq!(sc["summary"], json!({ "total": 3, "true": 1, "false": 1, "unproven": 1 }));
    assert_eq!(sc["verdicts"]["c.true"]["verdict"], "true");
    assert_eq!(sc["verdicts"]["c.false"]["verdict"], "false");
    assert_eq!(sc["verdicts"]["c.unproven"]["verdict"], "unproven");
}

#[test]
fn check_on_disk_example_library_and_other_tools() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/library");
    let replies = call_mcp(&[
        json!({
            "jsonrpc": "2.0",
            "id": 20,
            "method": "tools/call",
            "params": {
                "name": "psefo_check",
                "arguments": {
                    "paths": [format!("{dir}/book.psefo"), format!("{dir}/chapter.psefo")],
                    "data_dir": format!("{dir}/data")
                }
            }
        }),
        json!({
            "jsonrpc": "2.0",
            "id": 21,
            "method": "tools/call",
            "params": {
                "name": "psefo_tree",
                "arguments": {
                    "paths": [format!("{dir}/book.psefo"), format!("{dir}/chapter.psefo")],
                    "published": true
                }
            }
        }),
        json!({
            "jsonrpc": "2.0",
            "id": 22,
            "method": "tools/call",
            "params": {
                "name": "psefo_day",
                "arguments": { "date": "2026-11-13", "language": "en" }
            }
        }),
        json!({
            "jsonrpc": "2.0",
            "id": 23,
            "method": "tools/call",
            "params": { "name": "psefo_codes", "arguments": {} }
        }),
        json!({
            "jsonrpc": "2.0",
            "id": 24,
            "method": "tools/call",
            "params": { "name": "psefo_standard", "arguments": { "artifact": "check_schema" } }
        }),
    ]);
    assert_eq!(replies[0]["result"]["structuredContent"]["ok"], true);
    assert_eq!(replies[0]["result"]["structuredContent"]["summary"]["true"], 5);
    assert_eq!(replies[1]["result"]["structuredContent"]["version"], "psefo/1");
    assert_eq!(replies[2]["result"]["structuredContent"]["formatted"], "Nov. 13, 2026");
    assert!(replies[3]["result"]["structuredContent"].as_object().unwrap().contains_key("E101"));
    assert!(replies[4]["result"]["structuredContent"]["content"].as_str().unwrap().contains("Evaluation"));
}

#[test]
fn agentic_diagnose_recheck_record_sql_and_prompts() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/library");
    let bad_claim = r#"period y2026
  covers 2026

universe cities
  from "loans"
  key id
  label city
  size 2

measure reading
  from "loans"
  ratio readers / people
  unit "%"
  base "people"
  during y2026

claim missing_ties
  "Beta" is 1st highest
  of 2 cities
  by reading
"#;
    let replies = call_mcp(&[
        // 1. tools/list has every tool
        json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }),
        // 2. prompts/list + prompts/get
        json!({ "jsonrpc": "2.0", "id": 2, "method": "prompts/list" }),
        json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "prompts/get",
            "params": { "name": "formalize_claim", "arguments": { "sentence": "Beta had 62.0% reading share." } }
        }),
        // 3. psefo_diagnose returns structured E102 + mechanical suggested_fix
        json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": { "name": "psefo_diagnose", "arguments": { "files": { "bad.psefo": bad_claim } } }
        }),
        // 4. psefo_sql extracts frozen SQL from examples/library
        json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": {
                "name": "psefo_sql",
                "arguments": {
                    "paths": [format!("{dir}/book.psefo")],
                    "dataset": "loans"
                }
            }
        }),
        // 5. psefo_record returns updated files with stamped records
        json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "tools/call",
            "params": {
                "name": "psefo_record",
                "arguments": {
                    "paths": [format!("{dir}/book.psefo"), format!("{dir}/chapter.psefo")],
                    "data_dir": format!("{dir}/data"),
                    "at": "2026-12-18T00:00:00Z"
                }
            }
        }),
        // 6. psefo_recheck returns clean causal status
        json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "tools/call",
            "params": {
                "name": "psefo_recheck",
                "arguments": {
                    "paths": [format!("{dir}/book.psefo"), format!("{dir}/chapter.psefo")],
                    "data_dir": format!("{dir}/data")
                }
            }
        }),
    ]);

    let tools = replies[0]["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 17);
    let prompts = replies[1]["result"]["prompts"].as_array().unwrap();
    assert_eq!(prompts.len(), 3);
    assert!(replies[2]["result"]["messages"][0]["content"]["text"].as_str().unwrap().contains("Beta had 62.0%"));

    let diag_sc = &replies[3]["result"]["structuredContent"];
    assert_eq!(diag_sc["ok"], false);
    assert_eq!(diag_sc["diagnostics"][0]["code"], "E102");
    assert!(diag_sc["diagnostics"][0]["suggested_fix"]["replacement"].as_str().unwrap().contains("without_ties"));

    let sql_sc = &replies[4]["result"]["structuredContent"];
    assert!(sql_sc["sql"].as_str().unwrap().contains("select id, city"));

    let rec_sc = &replies[5]["result"]["structuredContent"];
    assert!(rec_sc["files"].as_object().unwrap().values().any(|v| v.as_str().unwrap().contains("record beta.share")));

    let recheck_sc = &replies[6]["result"]["structuredContent"];
    assert_eq!(recheck_sc["clean"], true);
    assert_eq!(recheck_sc["summary"]["total"], 5);

    // 7. psefo_check_multi_source returns Belnap FOUR verdicts including `both` on contradiction
    let ms_vocab = "period p\n  covers 2026\n  name en \"2026\"\nuniverse u\n  from \"t\"\n  key id\n  size 1\n  name en \"u\"\nmeasure v\n  from \"t\"\n  value v\n  unit \"pts\"\n  during p\n  name en \"v\"\n";
    let ms_claims = "claim c1\n  v of id 1 is 10\n";
    let ms_replies = call_mcp(&[json!({
        "jsonrpc": "2.0",
        "id": 99,
        "method": "tools/call",
        "params": {
            "name": "psefo_check_multi_source",
            "arguments": {
                "files": { "v.psefo": ms_vocab, "c.psefo": ms_claims },
                "sources": {
                    "src_a": { "t": [{ "id": 1, "v": 10 }] },
                    "src_b": { "t": [{ "id": 1, "v": 20 }] }
                }
            }
        }
    })]);
    let ms_sc = &ms_replies[0]["result"]["structuredContent"];
    assert_eq!(ms_sc["ok"], false);
    assert_eq!(ms_sc["summary"]["both"], 1);
    assert_eq!(ms_sc["verdicts"]["c1"]["verdict4"], "both");
    assert_eq!(ms_sc["verdicts"]["c1"]["contradictory"], true);
}

#[test]
fn a_short_check_and_a_translation_by_mcp() {
    let text = "book small\n  written_in en\n  title en \"Small\"\n\npsefo a\n  title en \"Always half\"\n\n  en\n    Nothing to count.\n";
    let call = |id: u64, name: &str, extra: serde_json::Value| {
        let mut args = json!({ "files": { "a.psefo": text }, "into": ["pt"] });
        args.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": args } })
    };
    let payload = |r: &serde_json::Value| -> serde_json::Value {
        serde_json::from_str(r["result"]["content"][0]["text"].as_str().unwrap()).unwrap_or_else(|e| panic!("{r}: {e}"))
    };
    let replies = call_mcp(&[
        call(1, "psefo_check", json!({ "datasets": {}, "brief": true, "kind": "word" })),
        call(2, "psefo_missing", json!({})),
        call(3, "psefo_merge", json!({ "datasets": {}, "answers": {}, "write": true })),
    ]);
    let brief = payload(&replies[0]);
    assert_eq!((&brief["warnings"]["size"], &brief["warnings"]["word"]), (&json!(1), &json!(1)));
    assert_eq!(brief["lines"].as_array().unwrap().len(), 1);
    let asked = payload(&replies[1]);
    assert_eq!(asked["segments_left"], 3);
    assert_eq!(replies[2]["result"]["isError"], true, "the texts given by who calls are not files");
    let answers: serde_json::Map<_, _> = asked["segments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["id"].as_str().unwrap().to_owned(), json!({ "pt": format!("pt {}", s["text"].as_str().unwrap()) })))
        .collect();
    let merged = payload(&call_mcp(&[call(1, "psefo_merge", json!({ "datasets": {}, "answers": answers }))])[0]);
    assert_eq!((&merged["entered"], &merged["refused"], &merged["waits"]), (&json!(3), &json!([]), &json!({})));
    assert!(merged["files"]["a.psefo"].as_str().unwrap().contains("pt Nothing to count."), "{merged}");
}
