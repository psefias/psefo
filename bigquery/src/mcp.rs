//! An MCP server for agents, over the standard input and output. `query` reads BigQuery and names the rows by their print;
//! `check` verifies what the agent wrote over those rows. The rows of a check never pass through the agent.
use crate::{Api, Limits, check, query};
use psefo::Row;
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, Write};

/// How many queries keep their rows. An older one is read again from its source.
const KEPT: usize = 32;
/// How many rows the agent sees. All of them are checked.
const SHOWN: usize = 200;

/// A whole text over three rows of uf, name and total, as the tool shows it to the agent.
pub const EXAMPLE: &str = include_str!("example.psefo");

pub struct Server<'a> {
    api: &'a dyn Api,
    limits: Limits,
    kept: HashMap<String, Vec<Row>>,
    order: VecDeque<String>,
}

fn tools() -> Value {
    json!([
        {
            "name": "query",
            "description": "Run one read-only SELECT in BigQuery, under a cost limit. Returns the rows, how many they are and their rows_sha256. Give every column the name and the type a claim needs; convert timestamps to DATE or STRING. To state something of the result, write a .psefo text whose dataset has these rows and rows_sha256, and call check.",
            "inputSchema": { "type": "object", "required": ["sql"], "properties": { "sql": { "type": "string", "description": "A GoogleSQL SELECT." } } }
        },
        {
            "name": "check",
            "description": format!(
                "Verify .psefo claims over the rows of a previous query, found by the rows_sha256 of the dataset, or over the source \
                 the dataset declares. Returns true, false or unproven for each claim, with the exact result. State in an answer only \
                 what is true. A claim names an entity by the `label` column of its universe; the query gives one row for each entity \
                 compared, not only the first; a `period` covers a year, a month or a day. For rows of uf, name and total:\n\n{EXAMPLE}"
            ),
            "inputSchema": {
                "type": "object",
                "required": ["files"],
                "properties": { "files": { "type": "object", "description": "File name to .psefo text.", "additionalProperties": { "type": "string" } } }
            }
        }
    ])
}

impl<'a> Server<'a> {
    pub fn new(api: &'a dyn Api, limits: Limits) -> Self {
        Self { api, limits, kept: HashMap::new(), order: VecDeque::new() }
    }
    fn call(&mut self, name: &str, args: &Value) -> Result<Value, String> {
        match name {
            "query" => {
                let sql = args["sql"].as_str().ok_or("query needs \"sql\"")?;
                let a = query(self.api, &self.limits, sql)?;
                let shown: Vec<&Row> = a.rows.iter().take(SHOWN).collect();
                let out = json!({
                    "rows": a.rows.len(), "rows_sha256": a.print, "bytes": a.bytes,
                    "shown": shown.len(), "data": shown
                });
                if self.kept.insert(a.print.clone(), a.rows).is_none() {
                    self.order.push_back(a.print);
                    if self.order.len() > KEPT
                        && let Some(old) = self.order.pop_front()
                    {
                        self.kept.remove(&old);
                    }
                }
                Ok(out)
            }
            "check" => {
                let files = args["files"].as_object().ok_or("check needs \"files\"")?;
                let files = files
                    .iter()
                    .map(|(f, t)| Ok((f.clone(), t.as_str().ok_or_else(|| format!("{f} is not a text"))?.to_owned())))
                    .collect::<Result<Vec<_>, String>>()?;
                check(self.api, &self.limits, files, &self.kept)
            }
            other => Err(format!("no tool \"{other}\"")),
        }
    }
    /// The answer to one message; none to a notification.
    pub fn answer(&mut self, m: &Value) -> Option<Value> {
        let id = m.get("id").filter(|i| !i.is_null())?;
        let result = match m["method"].as_str().unwrap_or_default() {
            "initialize" => json!({
                "protocolVersion": m["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "psefo-bigquery", "version": env!("CARGO_PKG_VERSION") }
            }),
            "ping" => json!({}),
            "tools/list" => json!({ "tools": tools() }),
            "tools/call" => {
                let p = &m["params"];
                let (payload, failed) = match self.call(p["name"].as_str().unwrap_or_default(), &p["arguments"]) {
                    Ok(v) => (v, false),
                    Err(why) => (json!({ "error": why }), true),
                };
                json!({ "content": [{ "type": "text", "text": payload.to_string() }], "structuredContent": payload, "isError": failed })
            }
            other => {
                let error = json!({ "code": -32601, "message": format!("no method \"{other}\"") });
                return Some(json!({ "jsonrpc": "2.0", "id": id, "error": error }));
            }
        };
        Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
    }
    pub fn serve(&mut self, input: impl BufRead, mut output: impl Write) -> std::io::Result<()> {
        for line in input.lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            let reply = match serde_json::from_str(&line) {
                Ok(m) => self.answer(&m),
                Err(e) => Some(json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": e.to_string() } })),
            };
            if let Some(r) = reply {
                writeln!(output, "{r}")?;
                output.flush()?
            }
        }
        Ok(())
    }
}
