//! Model Context Protocol (MCP) JSON-RPC 2.0 server over stdio (`psefo mcp`).
//! Exposes deterministic claim validation, structured diagnostics with mechanical fixes,
//! Level-3 causal recheck, record generation, SQL extraction, tree parsing, canonical formatting,
//! date formatting, diagnostic codes, normative Psefo/1 specification resources, and agent prompts.
use crate::{Access, Folder, now};
use indexmap::IndexMap;
#[cfg(feature = "source")]
use psefo::source::live::{self, Live};
use psefo::{
    CHECK_SCHEMA, GRAMMAR, LANGUAGE, MemoryRows, Problem, Row, Rows, SCHEMA, STANDARD, Verdict, Vocabulary, book, book::Frozen,
    codes::CODES, day, parse_without_rows, prints, recheck::RecheckStatus, rules,
};
use serde_json::{Map, Value, json};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    fs,
    io::{self, BufRead, Write},
    path::Path,
};

const SUPPORTED_PROTOCOLS: &[&str] = &["2025-03-26", "2024-11-05"];

/// Without the sources, there is nothing outside to ask.
#[cfg(not(feature = "source"))]
struct Live;
#[cfg(not(feature = "source"))]
impl Live {
    fn check(&self, _: Vec<(String, String)>) -> Result<Value, String> {
        Err(crate::left_out("source"))
    }
}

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
impl Frozen for InlineData {
    fn sha(&self, data: &str) -> Option<String> {
        self.shas.get(data).cloned()
    }
}

/// Produce a mechanical repair hint for structured agent self-repair loops.
pub fn suggested_fix(p: &Problem, source: &str) -> Option<Value> {
    let line_text = source.lines().nth(p.line.saturating_sub(1)).unwrap_or("");
    match p.code {
        "E101" => Some(json!({
            "title": "Declare the comparison universe/set",
            "hint": "Add `of <N> <universe>` (e.g. `of 4 cities`) or `of all <universe>`."
        })),
        "E102" => Some(json!({
            "title": "Declare tie policy (`without_ties` or `tied_with`)",
            "insert_after_line": p.line,
            "replacement": format!("{line_text}\n  without_ties"),
            "hint": "Append `without_ties` or `tied_with \"Entity\"` to the ranking claim."
        })),
        "E104" => Some(json!({
            "title": "Specify change basis (`in points`, `in percent`, or `in times`)",
            "replacement": line_text.replacen("change from", "change in points from", 1),
            "hint": "Write `change in points from ...`, `change in percent from ...`, or `change in times from ...`."
        })),
        "E105" => Some(json!({
            "title": "Specify `simple mean` or `mean weighted_by <measure> of`",
            "replacement": line_text.replacen("mean ", "simple mean ", 1),
            "hint": "Replace bare `mean` with `simple mean` or `mean weighted_by <weight_measure> of`."
        })),
        "E203" => {
            if let Some(idx) = p.message.find("did you mean \"") {
                let rest = &p.message[idx + 14..];
                if let Some(end) = rest.find('"') {
                    let cand = &rest[..end];
                    return Some(json!({
                        "title": format!("Replace misspelled identifier with `{cand}`"),
                        "candidate": cand,
                        "hint": format!("Replace the unknown symbol at {}:{} with `{cand}`.", p.line, p.column)
                    }));
                }
            }
            Some(json!({
                "title": "Define or import the missing symbol",
                "hint": "Check spelling or add the missing `period`, `universe`, `measure`, or `term` block."
            }))
        }
        "E207" => Some(json!({
            "title": "Use `points` instead of `%` for percentage-to-percentage movement",
            "replacement": line_text.replacen('%', " points", 1),
            "hint": "A change between two percentage measures uses `points`, not `%`."
        })),
        "E213" => Some(json!({
            "title": "Declare `rounded N` on the pre-rounded measure",
            "hint": "Add `rounded <N>` to the `measure` block so pre-rounded interval bounds are propagated."
        })),
        _ => None,
    }
}

fn read_inputs(args: &Map<String, Value>) -> Result<Vec<(String, String)>, String> {
    let mut texts = Vec::new();
    let mut visited = HashSet::new();
    if let Some(files) = args.get("files") {
        let map = files.as_object().ok_or("files must be an object mapping filename to .psefo text")?;
        for (name, content) in map {
            let text = content.as_str().ok_or_else(|| format!("files[\"{name}\"] must be a string"))?;
            visited.insert(name.clone());
            texts.push((name.clone(), text.to_owned()));
        }
    }
    if let Some(paths) = args.get("paths") {
        let list = paths.as_array().ok_or("paths must be an array of file paths")?;
        let mut queue: VecDeque<String> = VecDeque::new();
        for item in list {
            let p = item.as_str().ok_or("each path in paths must be a string")?;
            queue.push_back(p.to_owned());
        }
        while let Some(f) = queue.pop_front() {
            let key = fs::canonicalize(&f).map(|p| p.display().to_string()).unwrap_or_else(|_| f.clone());
            if !visited.insert(key) {
                continue;
            }
            let text = fs::read_to_string(&f).map_err(|e| format!("{f}: {e}"))?;
            let base = Path::new(&f).parent().unwrap_or_else(|| Path::new("."));
            for line in text.lines() {
                if let Some(rest) = line.strip_prefix("import ")
                    && let Ok(rel) = serde_json::from_str::<String>(rest.trim())
                {
                    queue.push_back(base.join(rel).display().to_string());
                }
            }
            texts.push((f, text));
        }
    }
    if texts.is_empty() {
        return Err("provide at least one .psefo input via \"files\" or \"paths\"".into());
    }
    if args.contains_key("paths") {
        let packages = crate::add::beside(&texts)?;
        texts.extend(packages);
    }
    Ok(texts)
}

fn common_file_props() -> Value {
    json!({
        "files": {
            "type": "object",
            "description": "Map of filename to .psefo source text.",
            "additionalProperties": { "type": "string" }
        },
        "paths": {
            "type": "array",
            "description": "List of filesystem paths to .psefo files (follows `import \"...\"` recursively).",
            "items": { "type": "string" }
        }
    })
}

fn data_props() -> Value {
    json!({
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
    })
}

fn merge_props(a: Value, b: Value) -> Value {
    let mut out = a.as_object().cloned().unwrap_or_default();
    if let Some(m) = b.as_object() {
        for (k, v) in m {
            out.insert(k.clone(), v.clone());
        }
    }
    Value::Object(out)
}

fn tool_definitions() -> Value {
    let file_and_data = merge_props(common_file_props(), data_props());
    let record_props = merge_props(
        file_and_data.clone(),
        json!({
            "at": {
                "type": "string",
                "description": "Optional UTC timestamp (YYYY-MM-DDTHH:MM:SSZ) for recorded verdicts."
            }
        }),
    );
    let sql_props = merge_props(
        common_file_props(),
        json!({
            "dataset": {
                "type": "string",
                "description": "Dataset name whose frozen SQL query should be extracted."
            },
            "setup": {
                "type": "boolean",
                "description": "When true, prepends the database setup SQL before the dataset query.",
                "default": false
            },
            "params": {
                "type": "object",
                "description": "Optional map of {{KEY}} template substitutions.",
                "additionalProperties": { "type": "string" }
            }
        }),
    );
    let tree_props = merge_props(
        common_file_props(),
        json!({
            "published": {
                "type": "boolean",
                "description": "When true, strips internal author/checker/issue metadata.",
                "default": false
            }
        }),
    );

    let into = json!({
        "type": "array",
        "items": { "type": "string", "enum": psefo::desk::LANGUAGES },
        "description": "The languages; every one but the book's own when left out."
    });
    let place = json!({ "type": "string", "description": "A folder or an https address; the public packages when left out." });
    json!([
        {
            "name": "psefo_check",
            "description": "Validate .psefo claims deterministically against frozen data (inline JSON datasets or a directory of <dataset>.jsonl files). Returns per-claim verdicts (true, false, unproven), exact results, evidence, reasons, and summary counts. With \"brief\", a short answer in pages instead: the counts, what is wrong, then the warnings by kind.",
            "inputSchema": { "type": "object", "properties": merge_props(file_and_data.clone(), json!({
                "brief": { "type": "boolean", "description": "Counts, what is false or unproven, then the warnings by kind, 20 lines a page. Over `datasets` or `data_dir`." },
                "kind": { "type": "string", "enum": psefo::warning::KINDS.map(|(kind, _)| kind), "description": "With brief: only the warnings of this kind." },
                "page": { "type": "integer", "minimum": 1, "description": "With brief: the page, from 1." }
            })) }
        },
        {
            "name": "psefo_ask",
            "description": "Answer questions over frozen data. A question is a block `ask NAME` with a claim that has one \"?\" in the place of what is not known: `population of \"Alfa\" in cities is ?`, `? is 1st highest of 6 cities by population`, `\"Alfa\" is ? highest of …`, `? of 6 cities have …`, `only ? of 6 cities have …`, `? are 1st to 5th highest of 6 cities by population`, `population of each cities is ?`; without a \"?\" it is a yes-or-no question. Every answer comes with the claim that states it, already proved; without a proof there is no answer, and the reasons say why.",
            "inputSchema": { "type": "object", "properties": file_and_data }
        },
        {
            "name": "psefo_packages_find",
            "description": "The published packages that have all these words: what many texts share, such as the laws of a country, its cities or the units of measure. Each has its name, for psefo_packages_add, and what it has. Reads the place where packages are published.",
            "inputSchema": { "type": "object", "required": ["words"], "properties": { "words": { "type": "string" }, "from": place } }
        },
        {
            "name": "psefo_packages_info",
            "description": "One published package: what it has, what it needs, and each version with its SHA-256.",
            "inputSchema": { "type": "object", "required": ["name"], "properties": { "name": { "type": "string" }, "from": place } }
        },
        {
            "name": "psefo_packages_add",
            "description": "Brings a package, and the ones it needs, to packages/ in the folder of a book, and writes psefo.lock. Then a text says `import NAME`, or `import NAME.THING`. Nothing that comes is executed.",
            "inputSchema": { "type": "object", "required": ["dir", "name"], "properties": {
                "dir": { "type": "string", "description": "The folder of the book." },
                "name": { "type": "string" },
                "version": { "type": "string", "description": "The newest when left out." },
                "from": place
            } }
        },
        {
            "name": "psefo_check_multi_source",
            "description": "Adjudicate .psefo claims across multiple authoritative or conflicting data sources under Belnap four-valued logic (true, false, unproven, both).",
            "inputSchema": {
                "type": "object",
                "required": ["sources"],
                "properties": merge_props(
                    common_file_props(),
                    json!({
                        "sources": {
                            "type": "object",
                            "description": "Map of source name to either inline dataset tables ({ table: [rows...] }) or a folder path string.",
                            "additionalProperties": true
                        }
                    })
                )
            }
        },
        {
            "name": "psefo_diagnose",
            "description": "Parse and statically type-check .psefo files without requiring row data, returning structured E001-E613 diagnostics with line/column positions and mechanical suggested fixes for agent self-repair.",
            "inputSchema": { "type": "object", "properties": common_file_props() }
        },
        {
            "name": "psefo_missing",
            "description": "What a book does not say yet in another language, or said before its words changed: segments with an id, the words with the value of each slot as `{1:25,3}`, and the languages that lack them. Answer with psefo_merge.",
            "inputSchema": { "type": "object", "properties": merge_props(common_file_props(), json!({
                "into": into,
                "words": { "type": "integer", "minimum": 1, "description": "The most words of a page (2200)." },
                "page": { "type": "integer", "minimum": 1, "description": "The page, from 1." }
            })) }
        },
        {
            "name": "psefo_merge",
            "description": "Put translations in their places. An answer with other slots or other numbers than its source is refused, and a new language enters a book only whole: until then it waits, and nothing is written. Returns the texts of the files that change, or writes them with \"write\".",
            "inputSchema": { "type": "object", "required": ["answers"], "properties": merge_props(file_and_data.clone(), json!({
                "answers": {
                    "type": "object",
                    "description": "{\"id of the segment\": {\"en\": \"…\"}}. A slot is written by its number, {1}, as many times as in the source.",
                    "additionalProperties": { "type": "object", "additionalProperties": { "type": "string" } }
                },
                "into": into,
                "by": { "type": "string", "description": "Who translated. Each text then says from which words it was translated, so that a later change asks for it again." },
                "at": { "type": "string", "description": "The day (YYYY-MM-DD) of the translation; today when left out." },
                "write": { "type": "boolean", "description": "Write the files of `paths`. Only with `paths`.", "default": false }
            })) }
        },
        {
            "name": "psefo_recheck",
            "description": "Run Level-3 causal recheck comparing archived `record` blocks against fresh verdicts over frozen data, classifying status (`same`, `moved`, `broken`, `repaired`, `unsettled`, `drift`), causes, and `E501` engine drift.",
            "inputSchema": { "type": "object", "properties": file_and_data }
        },
        {
            "name": "psefo_record",
            "description": "Evaluate claims against frozen data and return updated .psefo file texts with stamped `record` blocks (verdict, UTC timestamp, engine version, and canonical SHA-256 prints) without mutating disk.",
            "inputSchema": { "type": "object", "properties": record_props }
        },
        {
            "name": "psefo_sql",
            "description": "Extract the frozen SQL extraction query for a declared dataset (with optional database setup prelude and {{PARAMETER}} substitution).",
            "inputSchema": { "type": "object", "required": ["dataset"], "properties": sql_props }
        },
        {
            "name": "psefo_tree",
            "description": "Parse and statically type-check .psefo files into the canonical psefo/1 JSON tree without requiring row data.",
            "inputSchema": { "type": "object", "properties": tree_props }
        },
        {
            "name": "psefo_fmt",
            "description": "Format .psefo source files into canonical Psefo/1 text.",
            "inputSchema": { "type": "object", "properties": common_file_props() }
        },
        {
            "name": "psefo_day",
            "description": "Validate a calendar ISO date (YYYY-MM-DD) and format it according to Psefo localized date rules (pt, en, es, fr, de).",
            "inputSchema": {
                "type": "object",
                "required": ["date"],
                "properties": {
                    "date": { "type": "string", "description": "Calendar date in YYYY-MM-DD format." },
                    "language": { "type": "string", "description": "Optional locale code (pt, en, es, fr, de). Omit to return all supported languages." }
                }
            }
        },
        {
            "name": "psefo_codes",
            "description": "Return the normative Psefo/1 registry of static diagnostic codes and their meanings.",
            "inputSchema": { "type": "object", "properties": {} }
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

fn prompt_definitions() -> Value {
    json!([
        {
            "name": "formalize_claim",
            "description": "Translate a factual natural-language sentence into a canonical, verified Psefo/1 claim using the declared vocabulary.",
            "arguments": [
                { "name": "sentence", "description": "Natural-language factual sentence to formalize.", "required": true },
                { "name": "vocabulary", "description": "Optional .psefo vocabulary block defining periods, universes, and measures.", "required": false }
            ]
        },
        {
            "name": "repair_diagnostics",
            "description": "Repair Psefo/1 static diagnostics (E001-E613) using structured diagnostics and mechanical fix hints.",
            "arguments": [
                { "name": "source", "description": "Original .psefo source text containing diagnostics.", "required": true },
                { "name": "diagnostics", "description": "JSON output from psefo_diagnose.", "required": true }
            ]
        },
        {
            "name": "audit_passage_alignment",
            "description": "Audit a multilingual `psefo` passage for slot completeness (E301-E305) and semantic prose-to-claim alignment.",
            "arguments": [
                { "name": "passage", "description": "Multilingual `psefo` block containing claims and language prose sections.", "required": true }
            ]
        }
    ])
}

fn get_prompt(name: &str, args: &Map<String, Value>) -> Result<Value, String> {
    let arg = |k: &str| args.get(k).and_then(Value::as_str).unwrap_or("");
    match name {
        "formalize_claim" => {
            let sentence = arg("sentence");
            if sentence.is_empty() {
                return Err("formalize_claim requires \"sentence\"".into());
            }
            let vocab = arg("vocabulary");
            let vocab_sec = if vocab.is_empty() { String::new() } else { format!("\n\nVocabulary:\n```psefo\n{vocab}\n```") };
            Ok(json!({
                "description": "Formalize a prose sentence into a valid Psefo/1 claim and verify it via MCP.",
                "messages": [{
                    "role": "user",
                    "content": {
                        "type": "text",
                        "text": format!(
                            "Formalize the following sentence as a canonical Psefo/1 `claim` block. \
                             Always declare explicit universes (`of N <universe>`), tie policies (`without_ties` or `tied_with`), \
                             and exact units/periods. Then call `psefo_diagnose` to ensure zero E001-E613 errors and `psefo_fmt` to canonicalize.\n\nSentence:\n\"{sentence}\"{vocab_sec}"
                        )
                    }
                }]
            }))
        }
        "repair_diagnostics" => {
            let source = arg("source");
            let diags = arg("diagnostics");
            if source.is_empty() {
                return Err("repair_diagnostics requires \"source\"".into());
            }
            Ok(json!({
                "description": "Repair Psefo/1 static diagnostics using mechanical fix suggestions.",
                "messages": [{
                    "role": "user",
                    "content": {
                        "type": "text",
                        "text": format!(
                            "Fix every Psefo/1 diagnostic below without changing the intended factual meaning. \
                             Verify the repaired source with `psefo_diagnose` until `ok == true` and format with `psefo_fmt`.\n\nSource:\n```psefo\n{source}\n```\n\nDiagnostics:\n```json\n{diags}\n```"
                        )
                    }
                }]
            }))
        }
        "audit_passage_alignment" => {
            let passage = arg("passage");
            if passage.is_empty() {
                return Err("audit_passage_alignment requires \"passage\"".into());
            }
            Ok(json!({
                "description": "Audit multilingual passage slot coverage and semantic polarity alignment.",
                "messages": [{
                    "role": "user",
                    "content": {
                        "type": "text",
                        "text": format!(
                            "Audit this multilingual `psefo` passage:\n\
                             1. Run `psefo_diagnose` to check E301 (missing spans), E302 (paragraph parity), E303 (unknown spans), E304 (unused claims), and E305 (unbacked prose numbers).\n\
                             2. Verify every language faithfully matches the polarity (rise vs fall, highest vs lowest) and entity names of its bound claims.\n\n```psefo\n{passage}\n```"
                        )
                    }
                }]
            }))
        }
        _ => Err(format!("unknown prompt \"{name}\"")),
    }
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

fn call_tool(name: &str, args: &Map<String, Value>, live: &mut Option<Live>) -> Value {
    let done = match (name, live) {
        #[cfg(feature = "source")]
        ("psefo_query", Some(live)) => live.query(&Value::Object(args.clone())),
        ("psefo_check", Some(live))
            if !args.contains_key("data_dir") && !args.contains_key("datasets") && !args.contains_key("brief") =>
        {
            read_inputs(args).and_then(|texts| live.check(texts))
        }
        _ => run_tool(name, args),
    };
    match done {
        Ok(payload) => tool_ok(payload),
        Err(why) => tool_err(why),
    }
}

fn run_recheck_with<F: Rows + Frozen>(b: &book::Book, frozen: &F) -> Result<Value, String> {
    let report = book::recheck(b, frozen)?;
    let clean = report
        .values()
        .all(|r| matches!(r.status, RecheckStatus::Same | RecheckStatus::Moved | RecheckStatus::Repaired | RecheckStatus::New));
    let drift = report.values().filter(|r| r.status == RecheckStatus::Drift).count();
    let broken = report.values().filter(|r| r.status == RecheckStatus::Broken).count();
    Ok(json!({
        "clean": clean,
        "summary": {
            "total": report.len(),
            "broken": broken,
            "drift": drift
        },
        "recheck": report
    }))
}

fn into(args: &Map<String, Value>) -> Result<Vec<String>, String> {
    let Some(v) = args.get("into") else { return Ok(vec![]) };
    serde_json::from_value(v.clone()).map_err(|_| "\"into\" is a list of languages".into())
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
                    let (answers, warnings) = book::checked(&b, &folder)?;
                    folder.whole()?;
                    (b, answers, warnings)
                }
                (None, Some(ds)) => {
                    let inline = InlineData::from_value(ds)?;
                    let b = book::book(texts, Some(&inline), false)?;
                    let (answers, warnings) = book::checked(&b, &inline)?;
                    (b, answers, warnings)
                }
                (Some(_), Some(_)) => return Err("provide either \"data_dir\" or \"datasets\", not both".into()),
                (None, None) => return Err("psefo_check requires either \"datasets\" or \"data_dir\"".into()),
            };
            if args.get("brief").and_then(Value::as_bool) == Some(true) {
                let page = args.get("page").and_then(Value::as_u64).unwrap_or(1);
                let asked = psefo::warning::Asked {
                    kind: args.get("kind").and_then(Value::as_str).map(str::to_owned),
                    page: usize::try_from(page).map_err(|e| e.to_string())?,
                };
                let mut out = psefo::warning::brief(&answers, &warnings, &asked)?.json();
                out["not_checked"] = json!(book::not_checked(&b));
                return Ok(out);
            }
            let warnings: Vec<String> = warnings.into_iter().map(|w| w.text).collect();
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
        "psefo_ask" => {
            let texts = read_inputs(args)?;
            let answers = match (args.get("data_dir").and_then(Value::as_str), args.get("datasets")) {
                (Some(dir), None) => {
                    let folder = Folder::open(Path::new(dir)).map_err(|e| format!("{dir}: {e}"))?;
                    let answers = book::ask(&book::book(texts, Some(&folder), false)?, &folder)?;
                    folder.whole()?;
                    answers
                }
                (None, Some(ds)) => {
                    let inline = InlineData::from_value(ds)?;
                    book::ask(&book::book(texts, Some(&inline), false)?, &inline)?
                }
                (Some(_), Some(_)) => return Err("provide either \"data_dir\" or \"datasets\", not both".into()),
                (None, None) => return Err("psefo_ask requires either \"datasets\" or \"data_dir\"".into()),
            };
            Ok(json!({ "ok": !answers.is_empty() && answers.values().all(|a| a.whole()), "answers": answers }))
        }
        "psefo_packages_find" | "psefo_packages_info" | "psefo_packages_add" => {
            let given = |k: &str| match args.get(k) {
                None | Some(Value::Null) => Ok(None),
                Some(v) => v.as_str().map(Some).ok_or_else(|| format!("\"{k}\" is a text")),
            };
            let need = |k: &str| given(k)?.ok_or_else(|| format!("{name} needs \"{k}\""));
            let from = given("from")?;
            match name {
                "psefo_packages_find" => Ok(json!({ "packages": crate::add::find(need("words")?, from)? })),
                "psefo_packages_info" => crate::add::info(need("name")?, from),
                _ => {
                    let asked: Vec<String> =
                        [Some(need("name")?), given("version")?].into_iter().flatten().map(str::to_owned).collect();
                    let dir = need("dir")?;
                    let here = std::fs::canonicalize(dir).map_err(|e| format!("{dir}: {e}"))?;
                    let said = crate::add::add(&here, &asked, from)?;
                    Ok(json!({ "ok": true, "said": said.lines().collect::<Vec<_>>() }))
                }
            }
        }
        "psefo_check_multi_source" => {
            use psefo::multi::{Verdict4, evaluate_multi_source};
            enum SrcStore {
                Dir(Folder),
                Inline(InlineData),
            }
            impl Rows for SrcStore {
                fn rows(&self, data: &str) -> &[Row] {
                    match self {
                        Self::Dir(f) => f.rows(data),
                        Self::Inline(i) => i.rows(data),
                    }
                }
                fn document(&self, id: &str) -> Option<&str> {
                    match self {
                        Self::Dir(f) => f.document(id),
                        Self::Inline(i) => i.document(id),
                    }
                }
            }
            impl Frozen for SrcStore {
                fn sha(&self, data: &str) -> Option<String> {
                    match self {
                        Self::Dir(f) => f.sha(data),
                        Self::Inline(i) => i.sha(data),
                    }
                }
            }
            let texts = read_inputs(args)?;
            let sources_obj =
                args.get("sources").and_then(Value::as_object).ok_or("psefo_check_multi_source requires \"sources\" object")?;
            if sources_obj.is_empty() {
                return Err("psefo_check_multi_source requires at least one source".into());
            }
            let mut loaded = Vec::with_capacity(sources_obj.len());
            for (src_name, spec) in sources_obj {
                let store = if let Some(dir) = spec.as_str() {
                    SrcStore::Dir(Folder::open(Path::new(dir)).map_err(|e| format!("{dir}: {e}"))?)
                } else {
                    SrcStore::Inline(InlineData::from_value(spec)?)
                };
                loaded.push((src_name.clone(), store));
            }
            let b = book::book(texts, Some(&loaded[0].1), false)?;
            let refs: Vec<(&str, &dyn Frozen)> = loaded.iter().map(|(n, s)| (n.as_str(), s as &dyn Frozen)).collect();
            let answers = evaluate_multi_source(&b, &refs)?;
            for (_, s) in &loaded {
                if let SrcStore::Dir(f) = s {
                    f.whole()?;
                }
            }
            let count4 = |v: Verdict4| answers.values().filter(|a| a.verdict4 == v).count();
            let n_true = count4(Verdict4::True);
            Ok(json!({
                "ok": n_true == answers.len(),
                "summary": {
                    "total": answers.len(),
                    "true": n_true,
                    "false": count4(Verdict4::False),
                    "unproven": count4(Verdict4::Unproven),
                    "both": count4(Verdict4::Both),
                },
                "verdicts": answers,
                "not_checked": book::not_checked(&b),
            }))
        }
        "psefo_diagnose" => {
            let texts = read_inputs(args)?;
            let mut parsed_files: Vec<_> = texts.iter().map(|(_, t)| parse_without_rows(t, &Vocabulary::default())).collect();
            for _ in 0..if texts.len() > 1 { 2 } else { 0 } {
                let own: Vec<Vocabulary> = parsed_files.iter().map(|p| p.document.vocabulary()).collect();
                parsed_files = texts
                    .iter()
                    .enumerate()
                    .map(|(i, (_, t))| {
                        let mut outer = Vocabulary::default();
                        for (k, v) in own.iter().enumerate() {
                            if k != i {
                                outer.extend(v);
                            }
                        }
                        parse_without_rows(t, &outer)
                    })
                    .collect();
            }
            let own: Vec<Vocabulary> = parsed_files.iter().map(|p| p.document.vocabulary()).collect();
            let mut diags = Vec::new();
            for (i, ((file, text), parsed)) in texts.iter().zip(parsed_files).enumerate() {
                let mut outer = Vocabulary::default();
                for (k, v) in own.iter().enumerate() {
                    if k != i {
                        outer.extend(v);
                    }
                }
                let mut problems = parsed.problems;
                problems.extend(rules::check_document(&parsed.document, &outer));
                for p in problems {
                    let fix = suggested_fix(&p, text);
                    diags.push(json!({
                        "file": file,
                        "code": p.code,
                        "line": p.line,
                        "column": p.column,
                        "message": p.message,
                        "suggested_fix": fix
                    }));
                }
            }
            Ok(json!({
                "ok": diags.is_empty(),
                "count": diags.len(),
                "diagnostics": diags
            }))
        }
        "psefo_recheck" => {
            let texts = read_inputs(args)?;
            let has_dir = args.get("data_dir").and_then(Value::as_str);
            let has_inline = args.get("datasets");
            match (has_dir, has_inline) {
                (Some(dir), None) => {
                    let folder = Folder::open(Path::new(dir)).map_err(|e| format!("{dir}: {e}"))?;
                    let b = book::book(texts, Some(&folder), false)?;
                    let out = run_recheck_with(&b, &folder)?;
                    folder.whole()?;
                    Ok(out)
                }
                (None, Some(ds)) => {
                    let inline = InlineData::from_value(ds)?;
                    let b = book::book(texts, Some(&inline), false)?;
                    run_recheck_with(&b, &inline)
                }
                (Some(_), Some(_)) => Err("provide either \"data_dir\" or \"datasets\", not both".into()),
                (None, None) => Err("psefo_recheck requires either \"datasets\" or \"data_dir\"".into()),
            }
        }
        "psefo_record" => {
            let texts = read_inputs(args)?;
            let has_dir = args.get("data_dir").and_then(Value::as_str);
            let has_inline = args.get("datasets");
            let at = args.get("at").and_then(Value::as_str).map(str::to_owned).unwrap_or_else(now);
            let rec = match (has_dir, has_inline) {
                (Some(dir), None) => {
                    let folder = Folder::open(Path::new(dir)).map_err(|e| format!("{dir}: {e}"))?;
                    let b = book::book(texts, Some(&folder), false)?;
                    let r = book::record(&b, &folder, &at)?;
                    folder.whole()?;
                    r
                }
                (None, Some(ds)) => {
                    let inline = InlineData::from_value(ds)?;
                    let b = book::book(texts, Some(&inline), false)?;
                    book::record(&b, &inline, &at)?
                }
                (Some(_), Some(_)) => return Err("provide either \"data_dir\" or \"datasets\", not both".into()),
                (None, None) => return Err("psefo_record requires either \"datasets\" or \"data_dir\"".into()),
            };
            let files: Map<String, Value> = rec.changed.into_iter().map(|(f, t)| (f, Value::String(t))).collect();
            Ok(json!({
                "summary": rec.summary,
                "warnings": rec.warnings,
                "files": files
            }))
        }
        "psefo_missing" => {
            let b = book::book(read_inputs(args)?, None, true)?;
            let all = psefo::translate::missing(&b, &into(args)?, &[])?;
            let of = |name: &str, other: u64| {
                usize::try_from(args.get(name).and_then(Value::as_u64).unwrap_or(other).max(1)).map_err(|e| e.to_string())
            };
            psefo::translate::told(&all, of("words", 2200)?, of("page", 1)?)
        }
        "psefo_merge" => {
            let write = args.get("write").and_then(Value::as_bool).unwrap_or(false);
            if write && args.contains_key("files") {
                return Err("\"write\" is for the files of \"paths\": the texts of \"files\" are given back".into());
            }
            let texts = read_inputs(args)?;
            let answers: psefo::translate::Answers =
                serde_json::from_value(args.get("answers").cloned().unwrap_or_default()).map_err(|e| format!("answers: {e}"))?;
            let at = args.get("at").and_then(Value::as_str).map(str::to_owned).unwrap_or_else(now);
            let day = at.get(..10).filter(|d| psefo::day::problem(d).is_none()).ok_or("\"at\" is a day")?;
            let by = args.get("by").and_then(Value::as_str).map(|name| psefo::translate::By { name, day });
            let into = into(args)?;
            let merge = |rows: &dyn Rows| {
                let b = book::book(texts.clone(), Some(rows), false)?;
                psefo::translate::merge(&b, rows, &into, &answers, by.as_ref())
            };
            let r = match (args.get("data_dir").and_then(Value::as_str), args.get("datasets")) {
                (Some(dir), None) => {
                    let folder = Folder::open(Path::new(dir)).map_err(|e| format!("{dir}: {e}"))?;
                    let r = merge(&folder)?;
                    folder.whole()?;
                    r
                }
                (None, Some(ds)) => merge(&InlineData::from_value(ds)?)?,
                (Some(_), Some(_)) => return Err("provide either \"data_dir\" or \"datasets\", not both".into()),
                (None, None) => return Err("psefo_merge requires either \"datasets\" or \"data_dir\"".into()),
            };
            let mut out = json!({ "entered": r.entered, "refused": r.refused, "waits": r.waits });
            if write {
                for (f, text) in &r.changed {
                    std::fs::write(f, text).map_err(|e| format!("{f}: {e}"))?
                }
                out["written"] = r.changed.iter().map(|(f, _)| f.as_str()).collect();
            } else {
                out["files"] = r.changed.into_iter().map(|(f, t)| (f, Value::String(t))).collect::<Map<_, _>>().into();
            }
            Ok(out)
        }
        "psefo_sql" => {
            let texts = read_inputs(args)?;
            let dataset = args.get("dataset").and_then(Value::as_str).ok_or("\"dataset\" must be a string")?;
            let setup = args.get("setup").and_then(Value::as_bool).unwrap_or(false);
            let mut params = Vec::new();
            if let Some(map) = args.get("params").and_then(Value::as_object) {
                for (k, v) in map {
                    let val = v.as_str().ok_or_else(|| format!("params[\"{k}\"] must be a string"))?;
                    params.push((k.clone(), val.to_owned()));
                }
            }
            let b = book::book(texts, None, true)?;
            let sql = book::sql(&b, dataset, setup, &params)?;
            Ok(json!({ "dataset": dataset, "setup": setup, "sql": sql }))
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
                Ok(json!({ "date": date, "language": lang, "formatted": formatted, "in_full": day::long(date, lang)? }))
            } else {
                let (mut all, mut full) = (Map::new(), Map::new());
                for lang in day::LANGUAGES {
                    all.insert(lang.to_owned(), Value::String(day::print(date, lang)?));
                    full.insert(lang.to_owned(), Value::String(day::long(date, lang)?));
                }
                Ok(json!({ "date": date, "formatted": all, "in_full": full }))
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

fn handle(req: &Value, live: &mut Option<Live>) -> Option<Value> {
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
                        "resources": {},
                        "prompts": {}
                    },
                    "serverInfo": {
                        "name": "psefo",
                        "version": env!("CARGO_PKG_VERSION")
                    },
                    "instructions": "Psefo deterministic claim verification server. Use psefo_diagnose for structured self-repair diagnostics, psefo_check to verify claims against frozen datasets, psefo_recheck for Level-3 causal attribution, psefo_record to stamp SHA-256 prints, psefo_sql to extract dataset SQL, and psefo_fmt for canonical formatting."
                }),
            )
        }
        "ping" => rpc_ok(id, json!({})),
        "tools/list" => {
            #[allow(unused_mut)]
            let mut tools = tool_definitions();
            #[cfg(feature = "source")]
            if let (Some(all), true) = (tools.as_array_mut(), live.is_some()) {
                all.push(live::tool())
            }
            rpc_ok(id, json!({ "tools": tools }))
        }
        "tools/call" => {
            let empty = Map::new();
            let p = params.unwrap_or(&empty);
            let Some(name) = p.get("name").and_then(Value::as_str) else {
                return Some(rpc_err(id, -32602, "tools/call requires \"name\""));
            };
            let args = p.get("arguments").and_then(Value::as_object).unwrap_or(&empty);
            rpc_ok(id, call_tool(name, args, live))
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
        "prompts/list" => rpc_ok(id, json!({ "prompts": prompt_definitions() })),
        "prompts/get" => {
            let empty = Map::new();
            let p = params.unwrap_or(&empty);
            let Some(name) = p.get("name").and_then(Value::as_str) else {
                return Some(rpc_err(id, -32602, "prompts/get requires \"name\""));
            };
            let args = p.get("arguments").and_then(Value::as_object).unwrap_or(&empty);
            match get_prompt(name, args) {
                Ok(result) => rpc_ok(id, result),
                Err(why) => rpc_err(id, -32602, why),
            }
        }
        _ => rpc_err(id, -32601, format!("method not found: {method}")),
    };
    Some(response)
}

/// With a source that may be read, an agent has `psefo_query` too, and `psefo_check` needs no data.
pub fn serve(access: Access) -> Result<(), String> {
    #[cfg(feature = "source")]
    let mut live = access.any().then(|| Live::new(access.readers()));
    #[cfg(not(feature = "source"))]
    let mut live = access.any().then_some(Live);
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
            Ok(req) => handle(&req, &mut live),
            Err(e) => Some(rpc_err(Value::Null, -32700, format!("parse error: {e}"))),
        };
        if let Some(msg) = reply {
            writeln!(out, "{msg}").map_err(|e| e.to_string())?;
            out.flush().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
