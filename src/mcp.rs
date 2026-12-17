//! Model Context Protocol (MCP) JSON-RPC 2.0 server over stdio (`psefo mcp`).
//! Exposes deterministic claim validation, tree parsing, canonical formatting,
//! date formatting, diagnostic codes, and the normative Psefo/1 standard artifacts.
use crate::Folder;
use indexmap::IndexMap;
use psefo::{CHECK_SCHEMA, GRAMMAR, LANGUAGE, MemoryRows, Row, Rows, SCHEMA, STANDARD, Verdict, book, codes::CODES, day, prints};
use serde_json::{Map, Value, json};
use std::{
    collections::HashMap,
    fs,
    io::{self, BufRead, Write},
    path::Path,
};

const SUPPORTED_PROTOCOLS: &[&str] = &["2025-03-26", "2024-11-05"];

/// In-memory frozen rows with computed SHA-256 prints for MCP checks.
struct InlineData {
    rows: MemoryRows,
    shas: IndexMap<String, String>,
}
impl InlineData {
    fn from_value(val: &Value) -> Result<Self, String> {
        let map = val.as_object().ok_or("datasets must be an object mapping dataset names to arrays of row objects")?;
        let mut tables = HashMap::new();
        let mut shas = IndexMap::new();
        for (name, arr) in map {
            let list = arr.as_array().ok_or_else(|| format!("dataset \"{name}\" must be an array of row objects"))?;
            let mut parsed = Vec::with_capacity(list.len());
            let mut jsonl = String::new();
            for (i, item) in list.iter().enumerate() {
                let obj = item.as_object().ok_or_else(|| format!("dataset \"{name}\" row {i} must be a JSON object"))?.clone();
                jsonl.push_str(&serde_json::to_string(&obj).map_err(|e| e.to_string())?);
                jsonl.push('\n');
                parsed.push(obj);
            }
            shas.insert(name.clone(), prints::sha256(jsonl.as_bytes()));
            tables.insert(name.clone(), parsed);
        }
        Ok(Self { rows: MemoryRows(tables), shas })
    }
}
impl Rows for InlineData {
    fn rows(&self, data: &str) -> &[Row] {
        self.rows.rows(data)
    }
}
impl book::Frozen for InlineData {
    fn sha(&self, data: &str) -> Option<String> {
        self.shas.get(data).cloned()
    }
}

fn read_inputs(args: &Map<String, Value>) -> Result<Vec<(String, String)>, String> {
    let mut texts = Vec::new();
    if let Some(files) = args.get("files") {
        let map = files.as_object().ok_or("files must be an object mapping filename to .psefo text")?;
        for (name, content) in map {
            let text = content.as_str().ok_or_else(|| format!("files[\"{name}\"] must be a string"))?;
            texts.push((name.clone(), text.to_owned()));
        }
    }
    if let Some(paths) = args.get("paths") {
        let list = paths.as_array().ok_or("paths must be an array of file paths")?;
        for item in list {
            let p = item.as_str().ok_or("each path in paths must be a string")?;
            let text = fs::read_to_string(p).map_err(|e| format!("{p}: {e}"))?;
            texts.push((p.to_owned(), text));
        }
    }
    if texts.is_empty() {
        return Err("provide at least one .psefo input via \"files\" or \"paths\"".into());
    }
    Ok(texts)
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "psefo_check",
            "description": "Validate .psefo claims deterministically against frozen data (inline JSON datasets or a directory of <dataset>.jsonl files). Returns per-claim verdicts (true, false, unproven), exact results, evidence, reasons, and summary counts.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "files": {
                        "type": "object",
                        "description": "Map of filename to .psefo source text.",
                        "additionalProperties": { "type": "string" }
                    },
                    "paths": {
                        "type": "array",
                        "description": "List of filesystem paths to .psefo files.",
                        "items": { "type": "string" }
                    },
                    "datasets": {
                        "type": "object",
                        "description": "Optional map of dataset name to array of JSON row objects.",
                        "additionalProperties": {
                            "type": "array",
                            "items": { "type": "object" }
                        }
                    },
                    "data_dir": {
                        "type": "string",
                        "description": "Optional path to a directory containing frozen <dataset>.jsonl files."
                    }
                }
            }
        },
        {
            "name": "psefo_tree",
            "description": "Parse and statically type-check .psefo files into the canonical psefo/1 JSON tree without requiring row data.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "files": {
                        "type": "object",
                        "description": "Map of filename to .psefo source text.",
                        "additionalProperties": { "type": "string" }
                    },
                    "paths": {
                        "type": "array",
                        "description": "List of filesystem paths to .psefo files.",
                        "items": { "type": "string" }
                    },
                    "published": {
                        "type": "boolean",
                        "description": "When true, strips internal author/checker/issue metadata.",
                        "default": false
                    }
                }
            }
        },
        {
            "name": "psefo_fmt",
            "description": "Format .psefo source files into canonical Psefo/1 text.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "files": {
                        "type": "object",
                        "description": "Map of filename to .psefo source text.",
                        "additionalProperties": { "type": "string" }
                    },
                    "paths": {
                        "type": "array",
                        "description": "List of filesystem paths to .psefo files.",
                        "items": { "type": "string" }
                    }
                }
            }
        },
        {
            "name": "psefo_day",
            "description": "Validate a calendar ISO date (YYYY-MM-DD) and format it according to Psefo localized date rules (pt, en, es, fr, de).",
            "inputSchema": {
                "type": "object",
                "required": ["date"],
                "properties": {
                    "date": {
                        "type": "string",
                        "description": "Calendar date in YYYY-MM-DD format."
                    },
                    "language": {
                        "type": "string",
                        "description": "Optional locale code (pt, en, es, fr, de). Omit to return all supported languages."
                    }
                }
            }
        },
        {
            "name": "psefo_codes",
            "description": "Return the normative Psefo/1 registry of static diagnostic codes and their meanings.",
            "inputSchema": {
                "type": "object",
                "properties": {}
            }
        },
        {
            "name": "psefo_standard",
            "description": "Retrieve a normative Psefo/1 specification artifact: standard, language, grammar, schema, or check_schema.",
            "inputSchema": {
                "type": "object",
                "required": ["artifact"],
                "properties": {
                    "artifact": {
                        "type": "string",
                        "enum": ["standard", "language", "grammar", "schema", "check_schema"],
                        "description": "Which specification artifact to return."
                    }
                }
            }
        }
    ])
}

fn resource_definitions() -> Value {
    json!([
        {
            "uri": "psefo://spec/standard",
            "name": "Psefo/1 Standard",
            "description": "Normative RFC-style specification for Psefo/1 conformance levels, determinism, prints, and schemas.",
            "mimeType": "text/markdown"
        },
        {
            "uri": "psefo://spec/language",
            "name": "Psefo Language Semantics",
            "description": "Language definitions, type rules, three-valued evaluation semantics, and record format.",
            "mimeType": "text/markdown"
        },
        {
            "uri": "psefo://spec/grammar",
            "name": "Psefo Formal Grammar (EBNF)",
            "description": "Concrete EBNF grammar for .psefo source files.",
            "mimeType": "text/plain"
        },
        {
            "uri": "psefo://spec/schema",
            "name": "Psefo/1 Tree JSON Schema",
            "description": "JSON Schema (Draft 2020-12) for the canonical psefo/1 tree output.",
            "mimeType": "application/schema+json"
        },
        {
            "uri": "psefo://spec/check-schema",
            "name": "Psefo/1 Check Output JSON Schema",
            "description": "JSON Schema (Draft 2020-12) for psefo check --json evaluation verdicts.",
            "mimeType": "application/schema+json"
        }
    ])
}

fn read_resource(uri: &str) -> Result<(&'static str, &'static str), String> {
    match uri {
        "psefo://spec/standard" => Ok(("text/markdown", STANDARD)),
        "psefo://spec/language" => Ok(("text/markdown", LANGUAGE)),
        "psefo://spec/grammar" => Ok(("text/plain", GRAMMAR)),
        "psefo://spec/schema" => Ok(("application/schema+json", SCHEMA)),
        "psefo://spec/check-schema" => Ok(("application/schema+json", CHECK_SCHEMA)),
        _ => Err(format!("unknown resource URI: {uri}")),
    }
}

fn tool_ok(payload: Value) -> Value {
    let text = serde_json::to_string_pretty(&payload).unwrap_or_else(|_| payload.to_string());
    json!({
        "content": [{ "type": "text", "text": text }],
        "structuredContent": payload,
        "isError": false
    })
}

fn tool_err(message: String) -> Value {
    json!({
        "content": [{ "type": "text", "text": message }],
        "isError": true
    })
}

fn call_tool(name: &str, args: &Map<String, Value>) -> Value {
    match run_tool(name, args) {
        Ok(payload) => tool_ok(payload),
        Err(why) => tool_err(why),
    }
}

fn run_tool(name: &str, args: &Map<String, Value>) -> Result<Value, String> {
    match name {
        "psefo_check" => {
            let texts = read_inputs(args)?;
            let has_dir = args.get("data_dir").and_then(Value::as_str);
            let has_inline = args.get("datasets");
            let (b, answers, warnings) = match (has_dir, has_inline) {
                (Some(dir), None) => {
                    let folder = Folder::open(Path::new(dir)).map_err(|e| format!("{dir}: {e}"))?;
                    let b = book::book(texts, Some(&folder), false)?;
                    let (answers, warnings) = book::check(&b, &folder)?;
                    folder.whole()?;
                    (b, answers, warnings)
                }
                (None, Some(ds)) => {
                    let inline = InlineData::from_value(ds)?;
                    let b = book::book(texts, Some(&inline), false)?;
                    let (answers, warnings) = book::check(&b, &inline)?;
                    (b, answers, warnings)
                }
                (Some(_), Some(_)) => return Err("provide either \"data_dir\" or \"datasets\", not both".into()),
                (None, None) => return Err("psefo_check requires either \"datasets\" or \"data_dir\"".into()),
            };
            let count = |v| answers.values().filter(|a| a.verdict == v).count();
            let n_true = count(Verdict::True);
            let n_false = count(Verdict::False);
            let n_unproven = count(Verdict::Unproven);
            Ok(json!({
                "ok": n_true == answers.len(),
                "summary": {
                    "total": answers.len(),
                    "true": n_true,
                    "false": n_false,
                    "unproven": n_unproven
                },
                "verdicts": answers,
                "warnings": warnings,
                "not_checked": book::not_checked(&b)
            }))
        }
        "psefo_tree" => {
            let texts = read_inputs(args)?;
            let published = args.get("published").and_then(Value::as_bool).unwrap_or(false);
            let b = book::book(texts, None, true)?;
            let tree = book::tree(&b)?;
            Ok(if published { book::published(tree) } else { tree })
        }
        "psefo_fmt" => {
            let texts = read_inputs(args)?;
            let b = book::book(texts, None, true)?;
            let mut formatted = Map::new();
            for ((f, _), p) in b.files.iter().zip(&b.read) {
                formatted.insert(f.clone(), Value::String(psefo::format(&p.document, &b.vocabulary, None)));
            }
            Ok(Value::Object(formatted))
        }
        "psefo_day" => {
            let date = args.get("date").and_then(Value::as_str).ok_or("\"date\" must be a YYYY-MM-DD string")?;
            if let Some(why) = day::problem(date) {
                return Err(why);
            }
            if let Some(lang) = args.get("language").and_then(Value::as_str) {
                let formatted = day::print(date, lang)?;
                Ok(json!({ "date": date, "language": lang, "formatted": formatted }))
            } else {
                let mut all = Map::new();
                for lang in day::LANGUAGES {
                    all.insert(lang.to_owned(), Value::String(day::print(date, lang)?));
                }
                Ok(json!({ "date": date, "formatted": all }))
            }
        }
        "psefo_codes" => {
            let mut map = Map::new();
            for (code, desc) in CODES {
                map.insert((*code).to_owned(), Value::String((*desc).to_owned()));
            }
            Ok(Value::Object(map))
        }
        "psefo_standard" => {
            let artifact = args.get("artifact").and_then(Value::as_str).ok_or("\"artifact\" must be a string")?;
            let (mime, content) = match artifact {
                "standard" => ("text/markdown", STANDARD),
                "language" => ("text/markdown", LANGUAGE),
                "grammar" => ("text/plain", GRAMMAR),
                "schema" => ("application/schema+json", SCHEMA),
                "check_schema" => ("application/schema+json", CHECK_SCHEMA),
                _ => return Err(format!("unknown artifact \"{artifact}\"")),
            };
            Ok(json!({ "artifact": artifact, "mimeType": mime, "content": content }))
        }
        _ => Err(format!("unknown tool \"{name}\"")),
    }
}

fn rpc_ok(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn rpc_err(id: Value, code: i64, message: impl Into<String>) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message.into() }
    })
}

fn handle(req: &Value) -> Option<Value> {
    let id = req.get("id").cloned();
    let method = match req.get("method").and_then(Value::as_str) {
        Some(m) => m,
        None => return id.map(|i| rpc_err(i, -32600, "invalid request: missing method")),
    };
    // Notifications have no id and expect no response.
    let id = id?;
    let params = req.get("params").and_then(Value::as_object);
    let response = match method {
        "initialize" => {
            let requested = params.and_then(|p| p.get("protocolVersion")).and_then(Value::as_str).unwrap_or("2024-11-05");
            let version = if SUPPORTED_PROTOCOLS.contains(&requested) { requested } else { "2024-11-05" };
            rpc_ok(
                id,
                json!({
                    "protocolVersion": version,
                    "capabilities": {
                        "tools": {},
                        "resources": {}
                    },
                    "serverInfo": {
                        "name": "psefo",
                        "version": env!("CARGO_PKG_VERSION")
                    },
                    "instructions": "Psefo deterministic claim verification server. Use psefo_check to verify .psefo claims against frozen datasets, psefo_tree to parse and type-check, and psefo_fmt to produce canonical text."
                }),
            )
        }
        "ping" => rpc_ok(id, json!({})),
        "tools/list" => rpc_ok(id, json!({ "tools": tool_definitions() })),
        "tools/call" => {
            let empty = Map::new();
            let p = params.unwrap_or(&empty);
            let Some(name) = p.get("name").and_then(Value::as_str) else {
                return Some(rpc_err(id, -32602, "tools/call requires \"name\""));
            };
            let args = p.get("arguments").and_then(Value::as_object).unwrap_or(&empty);
            rpc_ok(id, call_tool(name, args))
        }
        "resources/list" => rpc_ok(id, json!({ "resources": resource_definitions() })),
        "resources/read" => {
            let Some(uri) = params.and_then(|p| p.get("uri")).and_then(Value::as_str) else {
                return Some(rpc_err(id, -32602, "resources/read requires \"uri\""));
            };
            match read_resource(uri) {
                Ok((mime, text)) => rpc_ok(
                    id,
                    json!({
                        "contents": [{
                            "uri": uri,
                            "mimeType": mime,
                            "text": text
                        }]
                    }),
                ),
                Err(why) => rpc_err(id, -32002, why),
            }
        }
        _ => rpc_err(id, -32601, format!("method not found: {method}")),
    };
    Some(response)
}

pub fn serve() -> Result<(), String> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(trimmed) {
            Ok(req) => handle(&req),
            Err(e) => Some(rpc_err(Value::Null, -32700, format!("parse error: {e}"))),
        };
        if let Some(msg) = reply {
            writeln!(out, "{msg}").map_err(|e| e.to_string())?;
            out.flush().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
