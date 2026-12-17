//! End-to-end integration test for the built-in zero-dependency `psefo lsp` server.
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
};

fn send(stdin: &mut impl Write, payload: &Value) {
    let body = serde_json::to_string(payload).unwrap();
    write!(stdin, "Content-Length: {}\r\n\r\n{}", body.len(), body).unwrap();
    stdin.flush().unwrap();
}

fn recv(reader: &mut impl BufRead) -> Value {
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
fn lsp_diagnostics_hover_definition_completion_and_format() {
    let mut child =
        Command::new(env!("CARGO_BIN_EXE_psefo")).arg("lsp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());

    send(&mut stdin, &json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }));
    let init = recv(&mut stdout);
    assert_eq!(init["id"], 1);
    assert_eq!(init["result"]["serverInfo"]["name"], "psefo-lsp");
    assert_eq!(init["result"]["capabilities"]["hoverProvider"], true);

    send(&mut stdin, &json!({ "jsonrpc": "2.0", "method": "initialized", "params": {} }));

    let uri = "file:///test.psefo";
    let bad_doc = r#"period p
  covers 2026
  name en "2026"

universe cities
  from "city"
  key id
  size 2
  name en "cities"

measure share
  from "city"
  ratio a / b
  unit "%"
  base "total"
  during p
  name en "share"

claim vacuous
  share of all cities is >= 0%
"#;
    send(
        &mut stdin,
        &json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didOpen",
            "params": { "textDocument": { "uri": uri, "languageId": "psefo", "version": 1, "text": bad_doc } }
        }),
    );
    let diag = recv(&mut stdout);
    assert_eq!(diag["method"], "textDocument/publishDiagnostics");
    let diags = diag["params"]["diagnostics"].as_array().unwrap();
    assert!(diags.iter().any(|d| d["code"] == "E205"), "expected E205 vacuous limit diagnostic, got: {diags:?}");

    // Hover on `share` on line 19 ("  share of all cities is >= 0%")
    send(
        &mut stdin,
        &json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "textDocument/hover",
            "params": { "textDocument": { "uri": uri }, "position": { "line": 19, "character": 4 } }
        }),
    );
    let hover = recv(&mut stdout);
    assert!(hover["result"]["contents"]["value"].as_str().unwrap().contains("measure"));

    // Go-to-definition on `share` -> jumps to line 10 (0-based)
    send(
        &mut stdin,
        &json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "textDocument/definition",
            "params": { "textDocument": { "uri": uri }, "position": { "line": 19, "character": 4 } }
        }),
    );
    let def = recv(&mut stdout);
    assert_eq!(def["result"]["range"]["start"]["line"], 10);

    // Completion returns defined symbols (`share`, `cities`, `p`) and keywords
    send(
        &mut stdin,
        &json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "textDocument/completion",
            "params": { "textDocument": { "uri": uri }, "position": { "line": 19, "character": 2 } }
        }),
    );
    let comp = recv(&mut stdout);
    let labels: Vec<&str> = comp["result"].as_array().unwrap().iter().filter_map(|x| x["label"].as_str()).collect();
    assert!(labels.contains(&"share") && labels.contains(&"cities") && labels.contains(&"claim"));

    // Formatting returns canonical edit
    send(
        &mut stdin,
        &json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "textDocument/formatting",
            "params": { "textDocument": { "uri": uri }, "options": { "tabSize": 2, "insertSpaces": true } }
        }),
    );
    let fmt = recv(&mut stdout);
    assert!(!fmt["result"].as_array().unwrap().is_empty());

    send(&mut stdin, &json!({ "jsonrpc": "2.0", "id": 6, "method": "shutdown", "params": null }));
    let _ = recv(&mut stdout);
    send(&mut stdin, &json!({ "jsonrpc": "2.0", "method": "exit", "params": null }));
    assert!(child.wait().unwrap().success());
}
