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

#[test]
fn lsp_multifile_workspace_codeaction_symbols_and_semantic_tokens() {
    let dir = std::env::temp_dir().join(format!("psefo-lsp-ws-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let vocab_path = dir.join("book.psefo");
    let chap_path = dir.join("chapter.psefo");
    std::fs::write(
        &vocab_path,
        r#"period y2026
  covers 2026
  name pt "2026"

universe cidades
  from "city"
  key id
  label nome
  size 2
  name pt "cidades"

measure taxa_leitura
  from "city"
  ratio a / b
  unit "%"
  base "população"
  during y2026
  name pt "taxa de leitura"
"#,
    )
    .unwrap();

    let chap_text = r#"import "book.psefo"

# População e leitura — acentuação UTF-16 testada!
claim c.ok
  taxa_leitura of all cidades
  is 50.0%

claim c.fix
  "Alfa" is 1st highest
  of 2 cidades
  by taxa_leitura
"#;
    std::fs::write(&chap_path, chap_text).unwrap();

    let root_uri = format!("file://{}", dir.display());
    let chap_uri = format!("file://{}", chap_path.display());

    let mut child =
        Command::new(env!("CARGO_BIN_EXE_psefo")).arg("lsp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());

    send(
        &mut stdin,
        &json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "rootUri": root_uri }
        }),
    );
    let init = recv(&mut stdout);
    assert_eq!(init["result"]["capabilities"]["codeActionProvider"], true);
    assert_eq!(init["result"]["capabilities"]["documentSymbolProvider"], true);

    send(&mut stdin, &json!({ "jsonrpc": "2.0", "method": "initialized", "params": {} }));
    send(
        &mut stdin,
        &json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didOpen",
            "params": { "textDocument": { "uri": chap_uri, "languageId": "psefo", "version": 1, "text": chap_text } }
        }),
    );
    let diag = recv(&mut stdout);
    let diags = diag["params"]["diagnostics"].as_array().unwrap();
    // Multi-file import resolved: NO false E203 for `taxa_leitura` or `cidades`, ONLY real E102 on `c.fix`!
    assert!(!diags.iter().any(|d| d["code"] == "E203"), "false E203 on multi-file import: {diags:?}");
    assert!(diags.iter().any(|d| d["code"] == "E102"), "expected E102 on c.fix: {diags:?}");

    // Cross-file hover on `taxa_leitura` (line 4, col 3)
    send(
        &mut stdin,
        &json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "textDocument/hover",
            "params": { "textDocument": { "uri": chap_uri }, "position": { "line": 4, "character": 3 } }
        }),
    );
    let hover = recv(&mut stdout);
    assert!(hover["result"]["contents"]["value"].as_str().unwrap().contains("taxa_leitura"));

    // Cross-file go-to-definition jumps into book.psefo
    send(
        &mut stdin,
        &json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "textDocument/definition",
            "params": { "textDocument": { "uri": chap_uri }, "position": { "line": 4, "character": 3 } }
        }),
    );
    let def = recv(&mut stdout);
    assert!(def["result"]["uri"].as_str().unwrap().ends_with("book.psefo"));

    // CodeAction quick-fix for E102
    send(
        &mut stdin,
        &json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "textDocument/codeAction",
            "params": {
                "textDocument": { "uri": chap_uri },
                "range": { "start": { "line": 7, "character": 0 }, "end": { "line": 10, "character": 20 } },
                "context": { "diagnostics": diags }
            }
        }),
    );
    let ca = recv(&mut stdout);
    assert!(!ca["result"].as_array().unwrap().is_empty(), "expected E102 quickfix codeAction");

    // DocumentSymbol outline
    send(
        &mut stdin,
        &json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "textDocument/documentSymbol",
            "params": { "textDocument": { "uri": chap_uri } }
        }),
    );
    let syms = recv(&mut stdout);
    let sym_names: Vec<&str> = syms["result"].as_array().unwrap().iter().filter_map(|s| s["name"].as_str()).collect();
    assert!(sym_names.contains(&"c.ok"));

    // Semantic tokens
    send(
        &mut stdin,
        &json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "textDocument/semanticTokens/full",
            "params": { "textDocument": { "uri": chap_uri } }
        }),
    );
    let toks = recv(&mut stdout);
    assert!(!toks["result"]["data"].as_array().unwrap().is_empty());

    // Hover on joined universe & measure in an open document
    let join_uri = format!("{root_uri}/join_hover.psefo");
    let join_text = "period p\n  covers 2026\n\nuniverse joined_u\n  from \"l\"\n  join \"r\" on rid = id prefix \"r_\"\n  key id\n  size 1\n\nmeasure joined_m\n  from \"l\"\n  join \"r\" on rid = id prefix \"r_\"\n  value r_v\n  unit \"pts\"\n  during p\n\nclaim jc\n  joined_m of id 1 in joined_u is 1\n";
    send(
        &mut stdin,
        &json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didOpen",
            "params": { "textDocument": { "uri": join_uri, "languageId": "psefo", "version": 1, "text": join_text } }
        }),
    );
    let _ = recv(&mut stdout);
    send(
        &mut stdin,
        &json!({
            "jsonrpc": "2.0",
            "id": 8,
            "method": "textDocument/hover",
            "params": { "textDocument": { "uri": join_uri }, "position": { "line": 17, "character": 4 } }
        }),
    );
    let jh = recv(&mut stdout);
    assert!(jh["result"]["contents"]["value"].as_str().unwrap().contains("joined with"), "{jh}");
    send(
        &mut stdin,
        &json!({
            "jsonrpc": "2.0",
            "id": 9,
            "method": "textDocument/hover",
            "params": { "textDocument": { "uri": join_uri }, "position": { "line": 17, "character": 24 } }
        }),
    );
    let jh2 = recv(&mut stdout);
    assert!(jh2["result"]["contents"]["value"].as_str().unwrap().contains("joined with"), "{jh2}");

    send(&mut stdin, &json!({ "jsonrpc": "2.0", "id": 7, "method": "shutdown", "params": null }));
    let _ = recv(&mut stdout);
    send(&mut stdin, &json!({ "jsonrpc": "2.0", "method": "exit", "params": null }));
    assert!(child.wait().unwrap().success());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn lsp_semantic_tokens_raw_blocks_escapes_and_full_completions() {
    let mut child =
        Command::new(env!("CARGO_BIN_EXE_psefo")).arg("lsp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());

    send(&mut stdin, &json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }));
    let _ = recv(&mut stdout);
    send(&mut stdin, &json!({ "jsonrpc": "2.0", "method": "initialized", "params": {} }));

    let uri = "file:///rich.psefo";
    let rich_doc = r#"dataset "city-stats"
  storage "parquet"
  sql
    select id, count(*) as n -- claim keyword inside raw sql must not be highlighted
    from city_table
  note "escaped \"quote\" inside string"

period y2026
  covers 2026
  name pt-BR "2026"
"#;
    send(
        &mut stdin,
        &json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didOpen",
            "params": { "textDocument": { "uri": uri, "languageId": "psefo", "version": 1, "text": rich_doc } }
        }),
    );
    let _ = recv(&mut stdout);

    send(
        &mut stdin,
        &json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "textDocument/semanticTokens/full",
            "params": { "textDocument": { "uri": uri } }
        }),
    );
    let toks = recv(&mut stdout);
    let data: Vec<u32> = toks["result"]["data"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as u32).collect();
    // Decode (line, start, len, token_type)
    let mut line = 0u32;
    let mut col = 0u32;
    let mut decoded = Vec::new();
    for i in (0..data.len()).step_by(5) {
        let chunk = &data[i..i + 5];
        if chunk[0] > 0 {
            line += chunk[0];
            col = chunk[1];
        } else {
            col += chunk[1];
        }
        decoded.push((line, col, chunk[2], chunk[3]));
    }
    // Raw SQL lines (lines 3 and 4, 0-based) must not emit any keyword/number/comment tokens.
    assert!(
        decoded.iter().all(|(l, _, _, _)| *l != 3 && *l != 4),
        "raw sql lines should not be lexed as psefo tokens: {decoded:?}"
    );
    // Line 5 (`  note "escaped \"quote\" inside string"`): single string token (type 1) covering full escaped literal.
    let line5_strings: Vec<_> = decoded.iter().filter(|(l, _, _, t)| *l == 5 && *t == 1).collect();
    assert_eq!(line5_strings.len(), 1, "escaped string must stay a single token: {decoded:?}");
    assert_eq!(line5_strings[0].2, 33, "escaped string length mismatch: {line5_strings:?}");
    // Line 9 (`  name pt-BR "2026"`): hyphenated BCP-47 tag `pt-BR` must stay one identifier, not split a keyword `pt`.
    assert!(
        decoded.iter().all(|(l, c, _, _)| !(*l == 9 && *c == 7)),
        "hyphenated identifier pt-BR should not emit a bogus keyword token for `pt`: {decoded:?}"
    );

    // Completions include storage, video, scene, ask, quote, absence, reference, note.
    send(
        &mut stdin,
        &json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "textDocument/completion",
            "params": { "textDocument": { "uri": uri }, "position": { "line": 1, "character": 2 } }
        }),
    );
    let comp = recv(&mut stdout);
    let labels: Vec<&str> = comp["result"].as_array().unwrap().iter().filter_map(|x| x["label"].as_str()).collect();
    for kw in ["storage", "video", "scene", "ask", "quote", "absence", "reference", "note"] {
        assert!(labels.contains(&kw), "missing completion keyword `{kw}`");
    }

    send(&mut stdin, &json!({ "jsonrpc": "2.0", "id": 4, "method": "shutdown", "params": null }));
    let _ = recv(&mut stdout);
    send(&mut stdin, &json!({ "jsonrpc": "2.0", "method": "exit", "params": null }));
    assert!(child.wait().unwrap().success());
}

/// The proof beside the sentence: the slot says its claim, its answer and what it prints.
#[test]
fn a_slot_shows_its_claim_and_what_it_prints() {
    let text = "universe cities\n  from \"city\"\n  key city\n  label name\n  size 2\n\nperiod now\n  covers 2022\n\nmeasure loans\n  from \"city\"\n  value loans\n  unit \"books\"\n  during now\n\npsefo a\n\n  claim north\n    loans of city 1\n    is 1200\n\n  cited law 1964\n    source \"Library Act\"\n\n  pt\n    Foram {north} livros, pela {law} lei.\n";
    let mut child =
        Command::new(env!("CARGO_BIN_EXE_psefo")).arg("lsp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let (mut stdin, mut stdout) = (child.stdin.take().unwrap(), BufReader::new(child.stdout.take().unwrap()));
    send(&mut stdin, &json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}));
    assert_eq!(recv(&mut stdout)["result"]["capabilities"]["inlayHintProvider"], true);
    let doc = json!({"uri":"file:///none/a.psefo","text":text});
    send(&mut stdin, &json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":doc}}));
    assert_eq!(recv(&mut stdout)["params"]["diagnostics"], json!([]));
    let line = text.lines().position(|l| l.contains("Foram")).unwrap();
    let mut ask = |id: i32, method: &str, rest: Value| {
        let mut params = json!({"textDocument":{"uri":"file:///none/a.psefo"}});
        params.as_object_mut().unwrap().extend(rest.as_object().unwrap().clone());
        send(&mut stdin, &json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}));
        recv(&mut stdout)["result"].clone()
    };
    let at = |c: usize| json!({"position":{"line":line,"character":c}});
    let said = ask(2, "textDocument/hover", at(13))["contents"]["value"].as_str().unwrap().to_owned();
    assert!(said.contains("**claim** `north`") && said.contains("is 1200") && said.contains("no answer is recorded"), "{said}");
    let said = ask(3, "textDocument/hover", at(33))["contents"]["value"].as_str().unwrap().to_owned();
    assert!(said.contains("nobody computed it: Library Act"), "{said}");
    let hints =
        ask(4, "textDocument/inlayHint", json!({"range":{"start":{"line":0,"character":0},"end":{"line":99,"character":0}}}));
    let labels: Vec<_> = hints.as_array().unwrap().iter().map(|h| h["label"].as_str().unwrap()).collect();
    assert_eq!(labels, ["1.200", "1.964"]);
    assert_eq!(hints[0]["position"], json!({"line":line,"character":17}));
    send(&mut stdin, &json!({"jsonrpc":"2.0","method":"exit"}));
    child.wait().unwrap();
}

/// Two files of a book import the same package, and one says a thing that the other declares.
#[test]
fn the_editor_knows_the_packages_and_the_things_of_the_other_files() {
    let dir = std::env::temp_dir().join(format!("psefo-lsp-packages-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("packages/demo")).unwrap();
    let dir = std::fs::canonicalize(dir).unwrap();
    let package = "package demo.acts\n  version \"1.0.0\"\n\nkind act\n  name en \"act\"\n\nthing act_1 is act \"1.001\"\n  source \"Gazette\"\n";
    std::fs::write(dir.join("packages/demo/acts.psefo"), package).unwrap();
    let a = "import demo.acts.act_1\n\nthing act_2 is act \"2.002\"\n  source \"Gazette\"\n";
    let b = "import demo.acts.act_1\n\npsefo p\n\n  en\n    The {act_1} and the {act_2}.\n";

    let mut child =
        Command::new(env!("CARGO_BIN_EXE_psefo")).arg("lsp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let (mut stdin, mut stdout) = (child.stdin.take().unwrap(), BufReader::new(child.stdout.take().unwrap()));
    send(&mut stdin, &json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }));
    recv(&mut stdout);
    let mut problems = |file: &str, text: &str| {
        let uri = format!("file://{}", dir.join(file).display());
        let doc = json!({ "uri": uri, "languageId": "psefo", "version": 1, "text": text });
        send(&mut stdin, &json!({ "jsonrpc": "2.0", "method": "textDocument/didOpen", "params": { "textDocument": doc } }));
        loop {
            let m = recv(&mut stdout);
            if m["params"]["uri"] == uri.as_str() {
                return m["params"]["diagnostics"].as_array().unwrap().clone();
            }
        }
    };
    let (of_a, of_b) = (problems("a.psefo", a), problems("b.psefo", b));
    let unknown = problems("c.psefo", "psefo q\n\n  en\n    The {act_9}.\n");
    child.kill().unwrap();
    child.wait().unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(of_a.is_empty() && of_b.is_empty(), "{of_a:?} {of_b:?}");
    assert!(unknown.iter().any(|d| d.to_string().contains("act_9")), "{unknown:?}");
}
