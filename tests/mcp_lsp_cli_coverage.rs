//! End-to-end integration tests covering `src/mcp.rs`, `src/lsp.rs`, and `src/main.rs` CLI branches,
//! JSON-RPC error handling, LSP workspace/hover/code-action/symbol/change/close flows, and CLI commands.
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("psefo_cov_{tag}_{}_{nanos}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn call_mcp_raw(lines: &[String]) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_psefo"))
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().unwrap();
        for l in lines {
            writeln!(stdin, "{l}").unwrap();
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

fn call_mcp(requests: &[Value]) -> Vec<Value> {
    let lines: Vec<String> = requests.iter().map(|r| r.to_string()).collect();
    call_mcp_raw(&lines)
}

#[test]
fn mcp_rpc_errors_resources_prompts_and_tools_coverage() {
    // 1. Parse error, blank line, missing method, unknown method, missing required params.
    let raw_replies = call_mcp_raw(&[
        "".into(),
        "not valid json{".into(),
        json!({ "jsonrpc": "2.0", "id": 1 }).to_string(),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "no/such_method" }).to_string(),
        json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {} }).to_string(),
        json!({ "jsonrpc": "2.0", "id": 4, "method": "resources/read", "params": {} }).to_string(),
        json!({ "jsonrpc": "2.0", "id": 5, "method": "resources/read", "params": { "uri": "psefo://spec/nope" } }).to_string(),
        json!({ "jsonrpc": "2.0", "id": 6, "method": "prompts/get", "params": {} }).to_string(),
        json!({ "jsonrpc": "2.0", "id": 7, "method": "prompts/get", "params": { "name": "nope" } }).to_string(),
    ]);
    assert_eq!(raw_replies[0]["error"]["code"], -32700);
    assert_eq!(raw_replies[1]["error"]["code"], -32600);
    assert_eq!(raw_replies[2]["error"]["code"], -32601);
    assert_eq!(raw_replies[3]["error"]["code"], -32602);
    assert_eq!(raw_replies[4]["error"]["code"], -32602);
    assert_eq!(raw_replies[5]["error"]["code"], -32002);
    assert_eq!(raw_replies[6]["error"]["code"], -32602);
    assert_eq!(raw_replies[7]["error"]["code"], -32602);

    // 2. All resources + all prompts (success & missing required args).
    let rp = call_mcp(&[
        json!({ "jsonrpc": "2.0", "id": 10, "method": "resources/read", "params": { "uri": "psefo://spec/language" } }),
        json!({ "jsonrpc": "2.0", "id": 11, "method": "resources/read", "params": { "uri": "psefo://spec/grammar" } }),
        json!({ "jsonrpc": "2.0", "id": 12, "method": "resources/read", "params": { "uri": "psefo://spec/schema" } }),
        json!({ "jsonrpc": "2.0", "id": 13, "method": "resources/read", "params": { "uri": "psefo://spec/check-schema" } }),
        json!({ "jsonrpc": "2.0", "id": 14, "method": "prompts/get", "params": { "name": "formalize_claim", "arguments": {} } }),
        json!({ "jsonrpc": "2.0", "id": 15, "method": "prompts/get", "params": { "name": "repair_diagnostics", "arguments": {} } }),
        json!({ "jsonrpc": "2.0", "id": 16, "method": "prompts/get", "params": { "name": "repair_diagnostics", "arguments": { "source": "claim x\n", "diagnostics": "[]" } } }),
        json!({ "jsonrpc": "2.0", "id": 17, "method": "prompts/get", "params": { "name": "audit_passage_alignment", "arguments": {} } }),
        json!({ "jsonrpc": "2.0", "id": 18, "method": "prompts/get", "params": { "name": "audit_passage_alignment", "arguments": { "passage": "psefo p\n  en \"hi\"\n" } } }),
    ]);
    assert!(rp[0]["result"]["contents"][0]["text"].is_string());
    assert!(rp[1]["result"]["contents"][0]["text"].is_string());
    assert!(rp[2]["result"]["contents"][0]["text"].is_string());
    assert!(rp[3]["result"]["contents"][0]["text"].is_string());
    assert_eq!(rp[4]["error"]["code"], -32602);
    assert_eq!(rp[5]["error"]["code"], -32602);
    assert!(rp[6]["result"]["messages"][0]["content"]["text"].as_str().unwrap().contains("psefo_diagnose"));
    assert_eq!(rp[7]["error"]["code"], -32602);
    assert!(rp[8]["result"]["messages"][0]["content"]["text"].as_str().unwrap().contains("E301"));

    // 3. Tools: fmt, day (all langs + invalid), standard (bad artifact), sql (params ok + bad param), unknown tool,
    //    check/recheck/record inline datasets & error branches, diagnose multi-file + quickfixes (E101, E104, E105, E203, E207).
    let vocab = r#"period y2025
  covers 2025
  name en "2025"

universe items
  from "t"
  key id
  size 2
  name en "items"

measure pts
  from "t"
  value pts
  unit "points"
  during y2025
  name en "pts"

measure pct
  from "t"
  value pct
  unit "%"
  base "total"
  during each year
  name en "pct"
"#;
    let claims = r#"claim c.ok
  pts of id 1 is 10
"#;
    let bad_diags = r#"claim e101
  pts is 5

claim e104
  change from pts of id 1 to pts of id 2 is 5

claim e105
  mean pts of all items is 5

claim e203_typo
  ptss of id 1 is 5

claim e203_unknown
  zzzzzz of id 1 is 5

claim e207
  rise in pct from year 2024 to year 2025 is 5%
"#;
    let dir = temp_dir("mcp_imports");
    let imported = dir.join("vocab.psefo");
    let main_f = dir.join("main.psefo");
    fs::write(&imported, vocab).unwrap();
    fs::write(&main_f, format!("import \"vocab.psefo\"\n\n{claims}")).unwrap();

    let tr = call_mcp(&[
        // psefo_fmt
        json!({ "jsonrpc": "2.0", "id": 20, "method": "tools/call", "params": { "name": "psefo_fmt", "arguments": { "files": { "a.psefo": vocab } } } }),
        // psefo_day all languages + invalid date
        json!({ "jsonrpc": "2.0", "id": 21, "method": "tools/call", "params": { "name": "psefo_day", "arguments": { "date": "2026-11-18" } } }),
        json!({ "jsonrpc": "2.0", "id": 22, "method": "tools/call", "params": { "name": "psefo_day", "arguments": { "date": "2026-02-30" } } }),
        // psefo_standard unknown artifact + unknown tool
        json!({ "jsonrpc": "2.0", "id": 23, "method": "tools/call", "params": { "name": "psefo_standard", "arguments": { "artifact": "bogus" } } }),
        json!({ "jsonrpc": "2.0", "id": 24, "method": "tools/call", "params": { "name": "psefo_nonexistent", "arguments": {} } }),
        // psefo_check errors: empty inputs, neither datasets nor data_dir, both datasets and data_dir
        json!({ "jsonrpc": "2.0", "id": 25, "method": "tools/call", "params": { "name": "psefo_check", "arguments": {} } }),
        json!({ "jsonrpc": "2.0", "id": 26, "method": "tools/call", "params": { "name": "psefo_check", "arguments": { "files": { "a.psefo": vocab } } } }),
        json!({ "jsonrpc": "2.0", "id": 27, "method": "tools/call", "params": { "name": "psefo_check", "arguments": { "files": { "a.psefo": vocab }, "datasets": {}, "data_dir": "/tmp" } } }),
        // psefo_recheck & psefo_record with inline datasets + paths/import + duplicate path + errors
        json!({ "jsonrpc": "2.0", "id": 28, "method": "tools/call", "params": { "name": "psefo_record", "arguments": { "paths": [main_f.display().to_string(), main_f.display().to_string()], "datasets": { "t": [{ "id": 1, "pts": 10 }, { "id": 2, "pts": 20 }] }, "at": "2026-01-01T00:00:00Z" } } }),
        json!({ "jsonrpc": "2.0", "id": 29, "method": "tools/call", "params": { "name": "psefo_recheck", "arguments": { "files": { "v.psefo": vocab, "c.psefo": claims }, "datasets": { "t": [{ "id": 1, "pts": 10 }, { "id": 2, "pts": 20 }] } } } }),
        json!({ "jsonrpc": "2.0", "id": 30, "method": "tools/call", "params": { "name": "psefo_recheck", "arguments": { "files": { "v.psefo": vocab }, "datasets": {}, "data_dir": "/tmp" } } }),
        json!({ "jsonrpc": "2.0", "id": 31, "method": "tools/call", "params": { "name": "psefo_recheck", "arguments": { "files": { "v.psefo": vocab } } } }),
        json!({ "jsonrpc": "2.0", "id": 32, "method": "tools/call", "params": { "name": "psefo_record", "arguments": { "files": { "v.psefo": vocab }, "datasets": {}, "data_dir": "/tmp" } } }),
        json!({ "jsonrpc": "2.0", "id": 33, "method": "tools/call", "params": { "name": "psefo_record", "arguments": { "files": { "v.psefo": vocab } } } }),
        // psefo_diagnose multi-file + quickfixes
        json!({ "jsonrpc": "2.0", "id": 34, "method": "tools/call", "params": { "name": "psefo_diagnose", "arguments": { "files": { "v.psefo": vocab, "bad.psefo": bad_diags } } } }),
        // psefo_sql with params (valid string & invalid non-string)
        json!({ "jsonrpc": "2.0", "id": 35, "method": "tools/call", "params": { "name": "psefo_sql", "arguments": { "files": { "s.psefo": "dataset \"d\"\n  source \"s\"\n  rows 1\n  sha256 \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"\n  sql\n    SELECT {year}\n" }, "dataset": "d", "params": { "year": "2026" } } } }),
        json!({ "jsonrpc": "2.0", "id": 36, "method": "tools/call", "params": { "name": "psefo_sql", "arguments": { "files": { "s.psefo": "dataset \"d\"\n  source \"s\"\n  rows 1\n  sha256 \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"\n  sql\n    SELECT 1\n" }, "dataset": "d", "params": { "year": 2026 } } } }),
    ]);

    assert_eq!(tr[0]["result"]["isError"], false, "tr[0]={}", tr[0]);
    assert!(tr[1]["result"]["structuredContent"]["formatted"]["en"].is_string());
    assert_eq!(tr[2]["result"]["isError"], true);
    assert_eq!(tr[3]["result"]["isError"], true);
    assert_eq!(tr[4]["result"]["isError"], true);
    assert_eq!(tr[5]["result"]["isError"], true);
    assert_eq!(tr[6]["result"]["isError"], true);
    assert_eq!(tr[7]["result"]["isError"], true);
    assert_eq!(tr[8]["result"]["isError"], false, "tr[8]={}", tr[8]);
    assert_eq!(tr[9]["result"]["isError"], false, "tr[9]={}", tr[9]);
    assert_eq!(tr[10]["result"]["isError"], true);
    assert_eq!(tr[11]["result"]["isError"], true);
    assert_eq!(tr[12]["result"]["isError"], true);
    assert_eq!(tr[13]["result"]["isError"], true);
    let diags = tr[14]["result"]["structuredContent"]["diagnostics"].as_array().unwrap();
    assert!(!diags.is_empty());
    assert_eq!(tr[15]["result"]["isError"], false, "tr[15]={}", tr[15]);
    assert_eq!(tr[16]["result"]["isError"], true);

    let _ = fs::remove_dir_all(&dir);
}

fn lsp_send(stdin: &mut impl Write, payload: &Value) {
    let body = serde_json::to_string(payload).unwrap();
    write!(stdin, "Content-Length: {}\r\n\r\n{}", body.len(), body).unwrap();
    stdin.flush().unwrap();
}

fn lsp_recv(reader: &mut impl BufRead) -> Value {
    let mut len = 0usize;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':')
            && k.eq_ignore_ascii_case("content-length")
        {
            len = v.trim().parse().unwrap();
        }
    }
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf).unwrap();
    serde_json::from_slice(&buf).unwrap()
}

#[test]
fn lsp_full_protocol_workspace_symbols_hover_actions_and_errors() {
    let ws_dir = temp_dir("lsp_ws");
    let sub = ws_dir.join("chapters");
    fs::create_dir_all(&sub).unwrap();
    let shared_file = sub.join("shared.psefo");
    fs::write(
        &shared_file,
        "period y2024\n  covers 2024\n  name en \"2024\"\n\nmeasure ext_m\n  from \"t\"\n  value x\n  unit \"u\"\n  during y2024\n  name en \"ext\"\n",
    )
    .unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_psefo"))
        .arg("lsp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());

    let ws_uri = format!("file://{}", ws_dir.display());
    lsp_send(
        &mut stdin,
        &json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "workspaceFolders": [{ "uri": ws_uri, "name": "ws" }] }
        }),
    );
    let init = lsp_recv(&mut stdout);
    assert_eq!(init["id"], 1);

    let doc_uri = format!("file://{}/main.psefo", ws_dir.display());
    let rich_doc = r#"book demo
  written_in en

defaults
  source "default"

import "chapters/shared.psefo"

database "db"
  frozen_on 2026-01-01

dataset "t"
  source "src"
  rows 2
  sha256 "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"

prelude "pre"
  sql
    SELECT 1

period y2025
  covers 2025
  name en "2025"

universe items
  from "t"
  key id
  size 2
  name en "items"

measure m_val
  from "t"
  value x
  unit "u"
  during y2025
  name en "v"

measure m_sum
  from "t"
  sum x
  unit "u"
  during y2025
  name en "s"

measure m_ratio
  from "t"
  ratio a / b
  unit "%"
  base "b"
  during y2025
  name en "r"

measure m_lead
  from "t"
  leader_of c by x
  unit "text"
  base "x"
  during y2025
  name en "l"

measure m_rows
  from "t"
  count_rows
  unit "rows"
  during y2025
  name en "cr"

measure m_der
  is m_val - m_sum
  unit "u"
  name en "d"

term high
  means m_val >= 1
  name en "high"

claim c1
  m_val of id 1 is 1

record c1
  true
  at 2026-01-01T00:00:00Z
  engine "0.2.0"

section s1
  en "Sec"
  contains p1

psefo p1
  claim inner
    m_val of id 1 is 1

  en "Hello {inner}"
"#;
    lsp_send(
        &mut stdin,
        &json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didOpen",
            "params": { "textDocument": { "uri": doc_uri, "languageId": "psefo", "version": 1, "text": rich_doc } }
        }),
    );
    let _diag = lsp_recv(&mut stdout);

    // documentSymbol covers all Body variants.
    lsp_send(
        &mut stdin,
        &json!({ "jsonrpc": "2.0", "id": 2, "method": "textDocument/documentSymbol", "params": { "textDocument": { "uri": doc_uri } } }),
    );
    let syms = lsp_recv(&mut stdout);
    assert!(syms["result"].as_array().unwrap().len() >= 14);

    // Hover on Period (y2025), Universe (items), all 6 Measure kinds, Term (high), Entry (c1), blank line, non-id char.
    for (req_id, line, col) in [
        (10, 20, 8),  // y2025
        (11, 24, 10), // items
        (12, 30, 9),  // m_val
        (13, 37, 9),  // m_sum
        (14, 44, 9),  // m_ratio
        (15, 52, 9),  // m_lead
        (16, 60, 9),  // m_rows
        (17, 67, 9),  // m_der
        (18, 72, 6),  // high
        (19, 76, 7),  // c1
        (20, 2, 0),   // empty line
        (21, 1, 2),   // keyword/non-symbol
        (22, 4, 9),   // quote char (non-id)
    ] {
        lsp_send(
            &mut stdin,
            &json!({ "jsonrpc": "2.0", "id": req_id, "method": "textDocument/hover", "params": { "textDocument": { "uri": doc_uri }, "position": { "line": line, "character": col } } }),
        );
        let h = lsp_recv(&mut stdout);
        assert_eq!(h["id"], req_id);
    }

    // Definition on non-existent symbol returns null.
    lsp_send(
        &mut stdin,
        &json!({ "jsonrpc": "2.0", "id": 25, "method": "textDocument/definition", "params": { "textDocument": { "uri": doc_uri }, "position": { "line": 1, "character": 3 } } }),
    );
    let def_none = lsp_recv(&mut stdout);
    assert!(def_none["result"].is_null());

    // Completion includes workspace other_docs + Term.
    lsp_send(
        &mut stdin,
        &json!({ "jsonrpc": "2.0", "id": 26, "method": "textDocument/completion", "params": { "textDocument": { "uri": doc_uri }, "position": { "line": 77, "character": 2 } } }),
    );
    let comp = lsp_recv(&mut stdout);
    let labels: Vec<&str> = comp["result"].as_array().unwrap().iter().map(|i| i["label"].as_str().unwrap()).collect();
    assert!(labels.contains(&"ext_m"));
    assert!(labels.contains(&"high"));

    // didChange with misspelled symbol triggers E203 "did you mean" -> codeAction candidate quickfix + formatting on broken doc returns [].
    let typo_doc = "period y2025\n  covers 2025\n  name en \"2025\"\n\nmeasure m_val\n  from \"t\"\n  value x\n  unit \"u\"\n  during y2025\n  name en \"v\"\n\nclaim bad\n  m_vall of id 1 is 1\n";
    lsp_send(
        &mut stdin,
        &json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didChange",
            "params": { "textDocument": { "uri": doc_uri, "version": 2 }, "contentChanges": [{ "text": typo_doc }] }
        }),
    );
    let d2 = lsp_recv(&mut stdout);
    assert!(!d2["params"]["diagnostics"].as_array().unwrap().is_empty());

    // codeAction on line 12 (the typo) + codeAction far away (line 0, triggers range skip).
    lsp_send(
        &mut stdin,
        &json!({
            "jsonrpc": "2.0",
            "id": 27,
            "method": "textDocument/codeAction",
            "params": { "textDocument": { "uri": doc_uri }, "range": { "start": { "line": 12, "character": 0 }, "end": { "line": 12, "character": 20 } }, "context": { "diagnostics": [] } }
        }),
    );
    let ca = lsp_recv(&mut stdout);
    assert!(!ca["result"].as_array().unwrap().is_empty());

    lsp_send(
        &mut stdin,
        &json!({
            "jsonrpc": "2.0",
            "id": 28,
            "method": "textDocument/codeAction",
            "params": { "textDocument": { "uri": doc_uri }, "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 0, "character": 1 } }, "context": { "diagnostics": [] } }
        }),
    );
    let ca_empty = lsp_recv(&mut stdout);
    assert!(ca_empty["result"].as_array().unwrap().is_empty());

    // formatting on broken doc returns [].
    lsp_send(
        &mut stdin,
        &json!({ "jsonrpc": "2.0", "id": 29, "method": "textDocument/formatting", "params": { "textDocument": { "uri": doc_uri } } }),
    );
    let fmt_broken = lsp_recv(&mut stdout);
    assert_eq!(fmt_broken["result"], json!([]));

    // Unknown method with id -> -32601.
    lsp_send(&mut stdin, &json!({ "jsonrpc": "2.0", "id": 30, "method": "workspace/nope", "params": {} }));
    let unk = lsp_recv(&mut stdout);
    assert_eq!(unk["error"]["code"], -32601);

    // didClose clears diagnostics.
    lsp_send(
        &mut stdin,
        &json!({ "jsonrpc": "2.0", "method": "textDocument/didClose", "params": { "textDocument": { "uri": doc_uri } } }),
    );
    let closed = lsp_recv(&mut stdout);
    assert_eq!(closed["params"]["diagnostics"], json!([]));

    // Drop stdin (EOF without exit) -> clean exit.
    drop(stdin);
    let status = child.wait().unwrap();
    assert!(status.success());

    // Oversized Content-Length -> error exit.
    let mut bad_child = Command::new(env!("CARGO_BIN_EXE_psefo"))
        .arg("lsp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    write!(bad_child.stdin.as_mut().unwrap(), "Content-Length: 99999999\r\n\r\n").unwrap();
    let bad_out = bad_child.wait_with_output().unwrap();
    assert!(!bad_out.status.success());

    // Missing Content-Length header -> clean EOF exit.
    let mut nohdr = Command::new(env!("CARGO_BIN_EXE_psefo"))
        .arg("lsp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    write!(nohdr.stdin.as_mut().unwrap(), "X-Other: 1\r\n\r\n").unwrap();
    let nohdr_out = nohdr.wait_with_output().unwrap();
    assert!(nohdr_out.status.success());

    let _ = fs::remove_dir_all(&ws_dir);
}

#[test]
fn cli_subcommands_flags_imports_recheck_fmt_docs_and_errors() {
    let bin = env!("CARGO_BIN_EXE_psefo");
    // --version, --help, schema, schema --check, unknown command.
    let v = Command::new(bin).arg("--version").output().unwrap();
    assert!(v.status.success());
    assert!(String::from_utf8_lossy(&v.stdout).contains("psefo"));

    let h = Command::new(bin).arg("--help").output().unwrap();
    assert!(h.status.success());

    let s1 = Command::new(bin).arg("schema").output().unwrap();
    assert!(s1.status.success());
    assert!(String::from_utf8_lossy(&s1.stdout).contains("$schema"));

    let s2 = Command::new(bin).args(["schema", "--check"]).output().unwrap();
    assert!(s2.status.success());
    assert!(String::from_utf8_lossy(&s2.stdout).contains("$schema"));

    let bad_cmd = Command::new(bin).arg("bogus").output().unwrap();
    assert!(!bad_cmd.status.success());

    // Prepare temp workspace with import, data dir (including a subdir, a .txt doc, a broken jsonl, and a valid jsonl).
    let dir = temp_dir("cli_all");
    let data = dir.join("data");
    fs::create_dir_all(data.join("nested_ignored_dir")).unwrap();
    let jsonl = "{\"id\":1,\"pts\":10}\n{\"id\":2,\"pts\":null}\n";
    let sha = psefo::prints::sha256(jsonl.as_bytes());
    fs::write(data.join("t.jsonl"), jsonl).unwrap();
    fs::write(data.join("bad.jsonl"), "{not-json\n").unwrap();
    let doc_text = "Exact archived sentence here.";
    let doc_sha = psefo::prints::sha256(doc_text.as_bytes());
    fs::write(data.join("note.txt"), doc_text).unwrap();

    let vocab_path = dir.join("vocab.psefo");
    let main_path = dir.join("main.psefo");
    fs::write(
        &vocab_path,
        format!(
            "period y2025\n  covers 2025\n  name en \"2025\"\n\ndataset \"t\"\n  source \"s\"\n  rows 2\n  sha256 \"{sha}\"\n\nmeasure pts\n  from \"t\"\n  value pts\n  unit \"pts\"\n  during y2025\n  name en \"pts\"\n"
        ),
    )
    .unwrap();
    fs::write(
        &main_path,
        format!(
            "import \"vocab.psefo\"\n\nclaim c.ok\n  pts of id 1 is 10\n\nclaim c.quote\n  quote \"Exact archived\" in \"note\" text_sha256 \"{doc_sha}\"\n"
        ),
    )
    .unwrap();

    // check with import + duplicate file + documentary note.txt.
    let chk = Command::new(bin)
        .args(["check", "--data", data.to_str().unwrap(), main_path.to_str().unwrap(), main_path.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(chk.status.success(), "stderr: {}", String::from_utf8_lossy(&chk.stderr));

    // recheck (plain text + --json + missing --data error).
    let r_err = Command::new(bin).args(["recheck", main_path.to_str().unwrap()]).output().unwrap();
    assert!(!r_err.status.success());
    let r_txt =
        Command::new(bin).args(["recheck", "--data", data.to_str().unwrap(), main_path.to_str().unwrap()]).output().unwrap();
    assert!(r_txt.status.success());
    let r_json = Command::new(bin)
        .args(["recheck", "--json", "--data", data.to_str().unwrap(), main_path.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(r_json.status.success());

    // fmt stdout and fmt --write.
    let fmt_out = Command::new(bin).args(["fmt", main_path.to_str().unwrap()]).output().unwrap();
    assert!(fmt_out.status.success());
    fs::write(&main_path, "import \"vocab.psefo\"\n\n\n\nclaim c.ok\n  pts of id 1 is 10\n").unwrap();
    let fmt_w = Command::new(bin).args(["fmt", "--write", main_path.to_str().unwrap()]).output().unwrap();
    assert!(fmt_w.status.success());

    // check with false + unproven claims (exit code 1 and formatted non-true output).
    let fail_path = dir.join("fail.psefo");
    fs::write(
        &fail_path,
        "import \"vocab.psefo\"\n\nclaim c.false\n  pts of id 1 is 99\n\nclaim c.unproven\n  pts of id 2 is 10\n",
    )
    .unwrap();
    let chk_fail =
        Command::new(bin).args(["check", "--data", data.to_str().unwrap(), fail_path.to_str().unwrap()]).output().unwrap();
    assert_eq!(chk_fail.status.code(), Some(1));
    let out_s = String::from_utf8_lossy(&chk_fail.stdout);
    assert!(out_s.contains("false"));
    assert!(out_s.contains("unproven"));

    // check with missing dataset + broken JSONL triggers Folder::fail.
    let bad_ds = dir.join("badds.psefo");
    fs::write(
        &bad_ds,
        "period y2025\n  covers 2025\n  name en \"2025\"\n\nmeasure m1\n  from \"missing_table\"\n  value x\n  unit \"u\"\n  during y2025\n  name en \"m1\"\n\nmeasure m2\n  from \"bad\"\n  value x\n  unit \"u\"\n  during y2025\n  name en \"m2\"\n\nclaim c1\n  m1 of id 1 is 1\n\nclaim c2\n  m2 of id 1 is 1\n",
    )
    .unwrap();
    let chk_bad = Command::new(bin).args(["check", "--data", data.to_str().unwrap(), bad_ds.to_str().unwrap()]).output().unwrap();
    assert!(!chk_bad.status.success());

    // Reading from stdin (`-`) with `fmt`.
    let mut stdin_cmd = Command::new(bin).args(["fmt", "-"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    write!(stdin_cmd.stdin.as_mut().unwrap(), "period y2025\n  covers 2025\n  name en \"2025\"\n").unwrap();
    let stdin_out = stdin_cmd.wait_with_output().unwrap();
    assert!(stdin_out.status.success());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cli_record_warning_and_mcp_unmapped_diagnostic_quickfix() {
    // Trigger CLI `record` warning output (stderr "warning: ...") with a pre-rounded-looking column (25 distinct 2-decimal values, no ROUND in SQL).
    let bin = env!("CARGO_BIN_EXE_psefo");
    let dir = temp_dir("cli_warn");
    let data = dir.join("data");
    fs::create_dir_all(&data).unwrap();
    let mut jsonl = String::new();
    for i in 1..=25 {
        jsonl.push_str(&format!("{{\"id\":{i},\"x\":{i}.25}}\n"));
    }
    let sha = psefo::prints::sha256(jsonl.as_bytes());
    fs::write(data.join("t.jsonl"), &jsonl).unwrap();

    let pfile = dir.join("book.psefo");
    fs::write(
        &pfile,
        format!(
            "period y2025\n  covers 2025\n  name en \"2025\"\n\ndataset \"t\"\n  source \"s\"\n  rows 25\n  sha256 \"{sha}\"\n\nmeasure x\n  from \"t\"\n  value x\n  unit \"u\"\n  during y2025\n  name en \"x\"\n\nclaim c.warn\n  x of id 1 is >= 1\n"
        ),
    )
    .unwrap();
    let rec = Command::new(bin).args(["record", "--data", data.to_str().unwrap(), pfile.to_str().unwrap()]).output().unwrap();
    assert!(rec.status.success(), "stderr: {}", String::from_utf8_lossy(&rec.stderr));
    assert!(String::from_utf8_lossy(&rec.stderr).contains("warning:"));

    // MCP diagnose with E201 (hits quickfix `_ => None` fallback cleanly).
    let e201_src = "period y2025\n  covers 2025\n  name en \"2025\"\n\nmeasure a\n  from \"t\"\n  value a\n  unit \"u1\"\n  during y2025\n  name en \"a\"\n\nmeasure b\n  from \"t\"\n  value b\n  unit \"u2\"\n  during y2025\n  name en \"b\"\n\nclaim c\n  a of id 1 is higher_than b of id 1\n";
    let rep = call_mcp(&[json!({
        "jsonrpc": "2.0",
        "id": 99,
        "method": "tools/call",
        "params": { "name": "psefo_diagnose", "arguments": { "files": { "a.psefo": e201_src } } }
    })]);
    let diags = rep[0]["result"]["structuredContent"]["diagnostics"].as_array().unwrap();
    assert!(diags.iter().any(|d| d["code"] == "E201"));

    let _ = fs::remove_dir_all(&dir);
}
