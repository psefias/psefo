//! Built-in zero-dependency Language Server Protocol (LSP) server over stdio (`psefo lsp`).
//!
//! Provides live lexical/syntactic + static type-checking diagnostics (`E001`–`E501`),
//! canonical formatting, hover documentation, go-to-definition, and symbol/keyword completion.
use psefo::{
    Vocabulary, format,
    model::{Body, Document},
    parse_without_rows, rules,
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    io::{self, BufRead, BufReader, Write},
};

const COMPLETION_KEYWORDS: &[&str] = &[
    "book",
    "claim",
    "cited",
    "unchecked",
    "gap",
    "defaults",
    "import",
    "section",
    "psefo",
    "figure",
    "period",
    "universe",
    "measure",
    "term",
    "database",
    "dataset",
    "record",
    "queried",
    "editorial",
    "prelude",
    "from",
    "only",
    "key",
    "label",
    "size",
    "sizes",
    "value",
    "ratio",
    "sum",
    "count_rows",
    "leader_of",
    "unit",
    "base",
    "during",
    "each",
    "rounded",
    "absent",
    "partial",
    "means",
    "have",
    "where",
    "except",
    "all",
    "some",
    "no",
    "most",
    "top",
    "bottom",
    "simple",
    "mean",
    "weighted_by",
    "median",
    "percentile",
    "highest",
    "lowest",
    "rise",
    "fall",
    "change",
    "points",
    "percent",
    "times",
    "more_than",
    "share_of",
    "higher_than",
    "lower_than",
    "equal_to",
    "without_ties",
    "tied_with",
    "and",
    "or",
    "not",
    "meets",
    "previous",
];

fn read_message(reader: &mut impl BufRead) -> io::Result<Option<Value>> {
    let mut content_length: Option<usize> = None;
    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line)?;
        if n == 0 {
            return Ok(None);
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':')
            && k.eq_ignore_ascii_case("content-length")
        {
            content_length = v.trim().parse().ok();
        }
    }
    let Some(len) = content_length else {
        return Ok(None);
    };
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf)?;
    let msg: Value = serde_json::from_slice(&buf).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    Ok(Some(msg))
}

fn write_message(out: &mut impl Write, payload: &Value) -> io::Result<()> {
    let body = serde_json::to_string(payload).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    write!(out, "Content-Length: {}\r\n\r\n{}", body.len(), body)?;
    out.flush()
}

fn word_at(text: &str, line: usize, character: usize) -> Option<String> {
    let l = text.lines().nth(line)?;
    let chars: Vec<char> = l.chars().collect();
    if chars.is_empty() {
        return None;
    }
    let idx = character.min(chars.len().saturating_sub(1));
    let is_id = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | '.');
    if !is_id(chars[idx]) {
        return None;
    }
    let mut start = idx;
    while start > 0 && is_id(chars[start - 1]) {
        start -= 1;
    }
    let mut end = idx;
    while end + 1 < chars.len() && is_id(chars[end + 1]) {
        end += 1;
    }
    Some(chars[start..=end].iter().collect())
}

fn diagnostics_for(text: &str) -> Vec<Value> {
    let parsed = parse_without_rows(text, &Vocabulary::default());
    let mut problems = parsed.problems;
    problems.extend(rules::check_document(&parsed.document, &Vocabulary::default()));
    problems
        .into_iter()
        .map(|p| {
            let line = p.line.saturating_sub(1);
            let col = p.column.saturating_sub(1);
            json!({
                "range": {
                    "start": { "line": line, "character": col },
                    "end": { "line": line, "character": col + 1 }
                },
                "severity": 1,
                "code": p.code,
                "source": "psefo",
                "message": p.message
            })
        })
        .collect()
}

fn hover_for(doc: &Document, symbol: &str) -> Option<String> {
    for b in &doc.blocks {
        if b.id != symbol {
            continue;
        }
        let info = match &b.body {
            Body::Period(p) => format!("**period** `{symbol}` — covers `{}`", p.covers),
            Body::Universe(u) => format!("**universe** `{symbol}` — from `\"{}\"` (key `{}`, size `{}`)", u.data, u.key, u.size),
            Body::Measure(m) => {
                let kind = if m.derived.is_some() {
                    "derived"
                } else if m.ratio.is_some() {
                    "ratio"
                } else if m.sum.is_some() {
                    "sum"
                } else if m.leader.is_some() {
                    "leader_of"
                } else if m.rows {
                    "count_rows"
                } else {
                    "value"
                };
                let base = m.base.as_ref().map(|b| format!(", base `\"{b}\"`")).unwrap_or_default();
                format!("**measure** `{symbol}` ({kind}) — unit `\"{}\"`{base}", m.unit)
            }
            Body::Term(t) => format!("**term** `{symbol}` — {} condition(s)", t.conditions.len()),
            Body::Entry(e) => {
                let op = e.claim.as_ref().map(|c| c.op()).unwrap_or("entry");
                format!("**claim** `{symbol}` (`{op}`)")
            }
            _ => continue,
        };
        return Some(info);
    }
    None
}

fn completions_for(doc: &Document) -> Vec<Value> {
    let mut items = vec![];
    for b in &doc.blocks {
        let (kind, detail) = match &b.body {
            Body::Period(p) => (14, format!("period ({})", p.covers)),
            Body::Universe(u) => (7, format!("universe (size {})", u.size)),
            Body::Measure(m) => (6, format!("measure (unit \"{}\")", m.unit)),
            Body::Term(_) => (12, "term".into()),
            Body::Entry(_) => (21, "claim".into()),
            _ => continue,
        };
        items.push(json!({ "label": b.id, "kind": kind, "detail": detail }));
    }
    for kw in COMPLETION_KEYWORDS {
        items.push(json!({ "label": kw, "kind": 14, "detail": "keyword" }));
    }
    items
}

pub fn serve() -> Result<(), String> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = BufReader::new(stdin.lock());
    let mut out = stdout.lock();
    let mut docs: HashMap<String, String> = HashMap::new();

    while let Some(msg) = read_message(&mut reader).map_err(|e| e.to_string())? {
        let method = msg.get("method").and_then(Value::as_str).unwrap_or_default();
        let id = msg.get("id").cloned();
        let params = msg.get("params").cloned().unwrap_or(Value::Null);

        match method {
            "initialize" => {
                if let Some(id) = id {
                    write_message(
                        &mut out,
                        &json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "result": {
                                "capabilities": {
                                    "textDocumentSync": 1,
                                    "documentFormattingProvider": true,
                                    "hoverProvider": true,
                                    "definitionProvider": true,
                                    "completionProvider": { "triggerCharacters": [" ", "."] }
                                },
                                "serverInfo": {
                                    "name": "psefo-lsp",
                                    "version": env!("CARGO_PKG_VERSION")
                                }
                            }
                        }),
                    )
                    .map_err(|e| e.to_string())?;
                }
            }
            "initialized" => {}
            "shutdown" => {
                if let Some(id) = id {
                    write_message(&mut out, &json!({ "jsonrpc": "2.0", "id": id, "result": null })).map_err(|e| e.to_string())?;
                }
            }
            "exit" => break,
            "textDocument/didOpen" => {
                if let (Some(uri), Some(text)) = (
                    params.pointer("/textDocument/uri").and_then(Value::as_str),
                    params.pointer("/textDocument/text").and_then(Value::as_str),
                ) {
                    docs.insert(uri.to_owned(), text.to_owned());
                    let diags = diagnostics_for(text);
                    write_message(
                        &mut out,
                        &json!({
                            "jsonrpc": "2.0",
                            "method": "textDocument/publishDiagnostics",
                            "params": { "uri": uri, "diagnostics": diags }
                        }),
                    )
                    .map_err(|e| e.to_string())?;
                }
            }
            "textDocument/didChange" => {
                if let (Some(uri), Some(text)) = (
                    params.pointer("/textDocument/uri").and_then(Value::as_str),
                    params.pointer("/contentChanges/0/text").and_then(Value::as_str),
                ) {
                    docs.insert(uri.to_owned(), text.to_owned());
                    let diags = diagnostics_for(text);
                    write_message(
                        &mut out,
                        &json!({
                            "jsonrpc": "2.0",
                            "method": "textDocument/publishDiagnostics",
                            "params": { "uri": uri, "diagnostics": diags }
                        }),
                    )
                    .map_err(|e| e.to_string())?;
                }
            }
            "textDocument/didClose" => {
                if let Some(uri) = params.pointer("/textDocument/uri").and_then(Value::as_str) {
                    docs.remove(uri);
                    write_message(
                        &mut out,
                        &json!({
                            "jsonrpc": "2.0",
                            "method": "textDocument/publishDiagnostics",
                            "params": { "uri": uri, "diagnostics": [] }
                        }),
                    )
                    .map_err(|e| e.to_string())?;
                }
            }
            "textDocument/formatting" => {
                if let Some(id) = id {
                    let result = params
                        .pointer("/textDocument/uri")
                        .and_then(Value::as_str)
                        .and_then(|uri| docs.get(uri))
                        .map(|text| {
                            let parsed = parse_without_rows(text, &Vocabulary::default());
                            if !parsed.problems.is_empty() {
                                return json!([]);
                            }
                            let formatted = format(&parsed.document, &Vocabulary::default(), None);
                            let lines = text.lines().count();
                            json!([{
                                "range": {
                                    "start": { "line": 0, "character": 0 },
                                    "end": { "line": lines + 1, "character": 0 }
                                },
                                "newText": formatted
                            }])
                        })
                        .unwrap_or_else(|| json!([]));
                    write_message(&mut out, &json!({ "jsonrpc": "2.0", "id": id, "result": result }))
                        .map_err(|e| e.to_string())?;
                }
            }
            "textDocument/hover" => {
                if let Some(id) = id {
                    let result = (|| {
                        let uri = params.pointer("/textDocument/uri").and_then(Value::as_str)?;
                        let line = params.pointer("/position/line").and_then(Value::as_u64)? as usize;
                        let ch = params.pointer("/position/character").and_then(Value::as_u64)? as usize;
                        let text = docs.get(uri)?;
                        let sym = word_at(text, line, ch)?;
                        let parsed = parse_without_rows(text, &Vocabulary::default());
                        let md = hover_for(&parsed.document, &sym)?;
                        Some(json!({ "contents": { "kind": "markdown", "value": md } }))
                    })()
                    .unwrap_or(Value::Null);
                    write_message(&mut out, &json!({ "jsonrpc": "2.0", "id": id, "result": result }))
                        .map_err(|e| e.to_string())?;
                }
            }
            "textDocument/definition" => {
                if let Some(id) = id {
                    let result = (|| {
                        let uri = params.pointer("/textDocument/uri").and_then(Value::as_str)?;
                        let line = params.pointer("/position/line").and_then(Value::as_u64)? as usize;
                        let ch = params.pointer("/position/character").and_then(Value::as_u64)? as usize;
                        let text = docs.get(uri)?;
                        let sym = word_at(text, line, ch)?;
                        let parsed = parse_without_rows(text, &Vocabulary::default());
                        let blk = parsed.document.blocks.iter().find(|b| b.id == sym)?;
                        let target_line = blk.line.saturating_sub(1);
                        Some(json!({
                            "uri": uri,
                            "range": {
                                "start": { "line": target_line, "character": 0 },
                                "end": { "line": target_line, "character": sym.len() }
                            }
                        }))
                    })()
                    .unwrap_or(Value::Null);
                    write_message(&mut out, &json!({ "jsonrpc": "2.0", "id": id, "result": result }))
                        .map_err(|e| e.to_string())?;
                }
            }
            "textDocument/completion" => {
                if let Some(id) = id {
                    let items = params
                        .pointer("/textDocument/uri")
                        .and_then(Value::as_str)
                        .and_then(|uri| docs.get(uri))
                        .map(|text| completions_for(&parse_without_rows(text, &Vocabulary::default()).document))
                        .unwrap_or_default();
                    write_message(&mut out, &json!({ "jsonrpc": "2.0", "id": id, "result": items }))
                        .map_err(|e| e.to_string())?;
                }
            }
            _ => {
                if let Some(id) = id {
                    write_message(
                        &mut out,
                        &json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": format!("method not found: {method}") } }),
                    )
                    .map_err(|e| e.to_string())?;
                }
            }
        }
    }
    Ok(())
}
