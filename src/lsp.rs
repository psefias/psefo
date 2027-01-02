//! Built-in zero-dependency Language Server Protocol (LSP) server over stdio (`psefo lsp`).
//!
//! Provides multi-file workspace & `import "..."` resolution, UTF-16 offset handling,
//! live lexical/syntactic + static type-checking diagnostics (`E001`–`E501`),
//! mechanical quick-fix `codeAction`s, `documentSymbol` outline, `semanticTokens`,
//! canonical formatting, hover documentation, cross-file go-to-definition, and completion.
use crate::mcp::suggested_fix;
use psefo::{
    Problem, Vocabulary, format,
    model::{Body, Document},
    parse_without_rows, rules,
};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
};

const MAX_LSP_BYTES: usize = 16 * 1024 * 1024;

const COMPLETION_KEYWORDS: &[&str] = &[
    "book",
    "video",
    "scene",
    "caption",
    "narration",
    "fps",
    "duration",
    "kicker",
    "lead",
    "in_full",
    "in_thousands",
    "in_millions",
    "in_billions",
    "in_trillions",
    "compact",
    "as_percent",
    "signed",
    "abs",
    "place",
    "feminine",
    "in_words",
    "lower_limit",
    "upper_limit",
    "race",
    "beeswarm",
    "histogram",
    "dot_plot",
    "donut",
    "pie",
    "marimekko",
    "sankey",
    "bubble_map",
    "spike_map",
    "horizon",
    "calendar_heatmap",
    "scatter",
    "difference",
    "ridgeline",
    "pyramid",
    "pack",
    "partition",
    "parallel_sets",
    "cartogram",
    "hexbin",
    "choropleth",
    "classes",
    "claim",
    "ask",
    "cited",
    "unchecked",
    "gap",
    "concluded",
    "unless",
    "said_by",
    "translated",
    "issue",
    "defaults",
    "named",
    "import",
    "part",
    "section",
    "contains",
    "question",
    "line",
    "area",
    "stacked_bars",
    "normalized",
    "diverging",
    "slope",
    "box",
    "waffle",
    "treemap",
    "map",
    "symbol_map",
    "title",
    "subtitle",
    "author",
    "publisher",
    "series",
    "volume",
    "edition",
    "published",
    "isbn",
    "license",
    "credit",
    "names",
    "colophon",
    "hook",
    "blurb",
    "highlight",
    "cover",
    "cover_art",
    "cover_alt",
    "fact",
    "audience",
    "kind",
    "outputs",
    "format",
    "style",
    "accent",
    "psefo",
    "figure",
    "table",
    "order",
    "asc",
    "desc",
    "lookup",
    "ranking",
    "with",
    "column",
    "columns",
    "labels",
    "row",
    "words",
    "says",
    "panel",
    "promise",
    "norm",
    "scope",
    "urn",
    "verdict",
    "statement",
    "state",
    "proved",
    "refuted",
    "pending",
    "not_disclosed",
    "detail",
    "rule",
    "delta",
    "limits",
    "steps",
    "badge",
    "item",
    "cue",
    "dossier",
    "beside",
    "field",
    "first",
    "shows",
    "over",
    "period",
    "universe",
    "measure",
    "term",
    "kind",
    "relation",
    "pronunciation",
    "say",
    "proposed",
    "rule",
    "thing",
    "series",
    "database",
    "frozen_on",
    "snapshot",
    "dataset",
    "storage",
    "rows",
    "sha256",
    "rows_sha256",
    "sql",
    "query",
    "collection",
    "source",
    "address",
    "link",
    "accessed",
    "deprecated",
    "image",
    "until",
    "symmetric",
    "one_at_a_time",
    "no_cycle",
    "full",
    "proved_in",
    "note",
    "control",
    "every",
    "within",
    "because",
    "public",
    "institution",
    "survey",
    "covers",
    "data_as_of",
    "name",
    "total",
    "record",
    "at",
    "engine",
    "result",
    "print",
    "pair",
    "unproven",
    "true",
    "false",
    "entity",
    "queried",
    "ran_at",
    "fills",
    "after",
    "editorial",
    "prelude",
    "written_in",
    "written_by",
    "from",
    "join",
    "on",
    "prefix",
    "only",
    "key",
    "key_in",
    "lacks",
    "label",
    "size",
    "sizes",
    "value",
    "ratio",
    "sum",
    "count_rows",
    "count_distinct",
    "leader_of",
    "by",
    "unit",
    "base",
    "during",
    "each",
    "rounded",
    "absent",
    "partial",
    "top_by",
    "means",
    "wording",
    "computed_in",
    "of",
    "in",
    "for",
    "is",
    "to",
    "as",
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
    "number",
    "points",
    "percent",
    "times",
    "more_than",
    "less_than",
    "share_of",
    "higher_than",
    "lower_than",
    "equal_to",
    "different_from",
    "without_ties",
    "tied_with",
    "tied",
    "among",
    "one_of",
    "decimals",
    "exact",
    "printed",
    "prints",
    "value_of",
    "the",
    "and",
    "or",
    "not",
    "meets",
    "previous",
    "quote",
    "text_sha256",
    "normalize",
    "offset",
    "absence",
    "not_informed",
    "searched",
    "url",
    "reason",
    "reference",
    "doi",
    "snapshot_sha256",
    "adjudication",
    "coders",
    "verdicts",
    "decision",
    "agreed",
    "min_agreement",
];

// Semantic token types legend:
// 0: keyword, 1: string, 2: number, 3: comment, 4: type (block id)
const SEMANTIC_TOKEN_TYPES: &[&str] = &["keyword", "string", "number", "comment", "type"];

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
    if len > MAX_LSP_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("LSP Content-Length {len} exceeds maximum limit of {MAX_LSP_BYTES} bytes"),
        ));
    }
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

/// Convert a 0-based UTF-16 code unit offset into a 0-based Unicode scalar index on `line`.
fn utf16_to_char_index(line: &str, utf16_col: usize) -> usize {
    let mut u16_pos = 0usize;
    for (ci, ch) in line.chars().enumerate() {
        let w = ch.len_utf16();
        if u16_pos + w > utf16_col {
            return ci;
        }
        u16_pos += w;
    }
    line.chars().count()
}

/// Convert a 1-based Unicode scalar column into a 0-based UTF-16 code unit offset on `line`.
fn char_col_1based_to_utf16(line: &str, col_1based: usize) -> usize {
    line.chars().take(col_1based.saturating_sub(1)).map(char::len_utf16).sum()
}

/// UTF-16 length of a line.
fn utf16_len(line: &str) -> usize {
    line.chars().map(char::len_utf16).sum()
}

fn uri_to_path(uri: &str) -> Option<PathBuf> {
    let stripped = uri.strip_prefix("file://")?;
    // Minimal percent-decoding for spaces (%20)
    let decoded = stripped.replace("%20", " ");
    Some(PathBuf::from(decoded))
}

fn path_to_uri(path: &Path) -> String {
    let s = path.display().to_string().replace(' ', "%20");
    if s.starts_with('/') { format!("file://{s}") } else { format!("file:///{s}") }
}

fn scan_workspace_psefo(dir: &Path, out: &mut HashMap<String, String>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if p.file_name().and_then(|n| n.to_str()).is_some_and(|n| !n.starts_with('.') && n != "target") {
                scan_workspace_psefo(&p, out);
            }
        } else if p.extension().and_then(|e| e.to_str()) == Some("psefo")
            && let Ok(text) = fs::read_to_string(&p)
        {
            let canon = fs::canonicalize(&p).unwrap_or(p);
            out.insert(path_to_uri(&canon), text);
        }
    }
}

fn merge_vocab(dst: &mut Vocabulary, src: Vocabulary) {
    dst.extend(&src)
}

struct Workspace {
    open_docs: HashMap<String, String>,
    disk_docs: HashMap<String, String>,
}

impl Workspace {
    fn new() -> Self {
        Self { open_docs: HashMap::new(), disk_docs: HashMap::new() }
    }

    fn all_docs(&self) -> HashMap<String, String> {
        let mut all = self.disk_docs.clone();
        for (u, t) in &self.open_docs {
            all.insert(u.clone(), t.clone());
        }
        all
    }

    fn get(&self, uri: &str) -> Option<&str> {
        self.open_docs.get(uri).or_else(|| self.disk_docs.get(uri)).map(String::as_str)
    }

    /// Resolve `import "..."` files and sibling workspace files to build the ambient `Vocabulary` for `uri`.
    fn ambient_vocabulary(&self, target_uri: &str) -> (Vocabulary, Vec<(String, Document)>) {
        let all = self.all_docs();
        let mut ordered_uris: Vec<String> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();

        // 1. Collect explicit `import "..."` paths recursively from `target_uri`
        let mut queue = Vec::new();
        if let Some(txt) = all.get(target_uri) {
            queue.push((target_uri.to_owned(), txt.clone()));
        }
        while let Some((cur_uri, txt)) = queue.pop() {
            if let Some(cur_path) = uri_to_path(&cur_uri)
                && let Some(parent) = cur_path.parent()
            {
                for line in txt.lines() {
                    if let Some(rest) = line.strip_prefix("import ")
                        && let Ok(rel) = serde_json::from_str::<String>(rest.trim())
                    {
                        let joined = parent.join(rel);
                        let canon = fs::canonicalize(&joined).unwrap_or(joined);
                        let imp_uri = path_to_uri(&canon);
                        if imp_uri != target_uri
                            && seen.insert(imp_uri.clone())
                            && let Some(imp_text) = all.get(&imp_uri).cloned().or_else(|| fs::read_to_string(&canon).ok())
                        {
                            ordered_uris.push(imp_uri.clone());
                            queue.push((imp_uri, imp_text));
                        }
                    }
                }
            }
        }

        // 2. Also include other workspace `.psefo` files (book.psefo / vocabulary files first)
        let mut rest: Vec<String> = all
            .iter()
            .filter(|(u, t)| u.as_str() != target_uri && !seen.contains(*u) && psefo::pack::named(t).is_none())
            .map(|(u, _)| u.clone())
            .collect();
        rest.sort();
        ordered_uris.extend(rest);

        let mut vocab = Vocabulary::default();
        let path = uri_to_path(target_uri).map(|p| p.display().to_string());
        if let (Some(path), Some(text)) = (path, all.get(target_uri)) {
            let mut texts = vec![(path, text.clone())];
            if let Ok(packages) = crate::add::beside(&texts) {
                texts[0].1.clear();
                texts.extend(packages);
                vocab.packages = psefo::pack::apart(texts).map(|(p, ..)| p).unwrap_or_default();
            }
        }
        let mut parsed_docs = Vec::new();
        for u in ordered_uris {
            let text = all.get(&u).cloned().or_else(|| uri_to_path(&u).and_then(|p| fs::read_to_string(p).ok()));
            if let Some(t) = text {
                let p = parse_without_rows(&t, &vocab);
                merge_vocab(&mut vocab, p.document.vocabulary());
                parsed_docs.push((u, p.document));
            }
        }
        (vocab, parsed_docs)
    }
}

fn word_at(text: &str, line: usize, utf16_character: usize) -> Option<String> {
    let l = text.lines().nth(line)?;
    let chars: Vec<char> = l.chars().collect();
    if chars.is_empty() {
        return None;
    }
    let idx = utf16_to_char_index(l, utf16_character).min(chars.len().saturating_sub(1));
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

fn collect_problems(text: &str, ambient: &Vocabulary) -> (Document, Vec<Problem>) {
    let parsed = parse_without_rows(text, ambient);
    let mut problems = parsed.problems;
    problems.extend(rules::check_document(&parsed.document, ambient));
    (parsed.document, problems)
}

fn diagnostics_for(text: &str, ambient: &Vocabulary) -> Vec<Value> {
    let (_, problems) = collect_problems(text, ambient);
    let lines: Vec<&str> = text.lines().collect();
    problems
        .into_iter()
        .map(|p| {
            let line = p.line.saturating_sub(1);
            let line_str = lines.get(line).copied().unwrap_or("");
            let start_u16 = char_col_1based_to_utf16(line_str, p.column);
            let end_u16 = (start_u16 + 1).min(utf16_len(line_str).max(start_u16 + 1));
            json!({
                "range": {
                    "start": { "line": line, "character": start_u16 },
                    "end": { "line": line, "character": end_u16 }
                },
                "severity": 1,
                "code": p.code,
                "source": "psefo",
                "message": p.message
            })
        })
        .collect()
}

fn code_actions_for(uri: &str, text: &str, ambient: &Vocabulary, req_start_line: usize, req_end_line: usize) -> Vec<Value> {
    let (_, problems) = collect_problems(text, ambient);
    let lines: Vec<&str> = text.lines().collect();
    let mut actions = Vec::new();
    for p in problems {
        let line0 = p.line.saturating_sub(1);
        if line0 < req_start_line.saturating_sub(1) || line0 > req_end_line.saturating_add(1) {
            continue;
        }
        let Some(fix) = suggested_fix(&p, text) else { continue };
        let title = fix["title"].as_str().unwrap_or("Apply Psefo quick fix").to_owned();
        let line_str = lines.get(line0).copied().unwrap_or("");
        let line_u16 = utf16_len(line_str);
        if let Some(rep) = fix.get("replacement").and_then(Value::as_str) {
            actions.push(json!({
                "title": title,
                "kind": "quickfix",
                "edit": {
                    "changes": {
                        uri: [{
                            "range": {
                                "start": { "line": line0, "character": 0 },
                                "end": { "line": line0, "character": line_u16 }
                            },
                            "newText": rep
                        }]
                    }
                }
            }));
        } else if let Some(cand) = fix.get("candidate").and_then(Value::as_str) {
            let start_u16 = char_col_1based_to_utf16(line_str, p.column);
            let rest_chars = line_str.chars().skip(p.column.saturating_sub(1));
            let tok_u16: usize =
                rest_chars.take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.')).map(char::len_utf16).sum();
            actions.push(json!({
                "title": title,
                "kind": "quickfix",
                "edit": {
                    "changes": {
                        uri: [{
                            "range": {
                                "start": { "line": line0, "character": start_u16 },
                                "end": { "line": line0, "character": start_u16 + tok_u16.max(1) }
                            },
                            "newText": cand
                        }]
                    }
                }
            }));
        }
    }
    actions
}

fn document_symbols_for(doc: &Document, text: &str) -> Vec<Value> {
    let lines: Vec<&str> = text.lines().collect();
    doc.blocks
        .iter()
        .map(|b| {
            let (kind, detail) = match &b.body {
                Body::Book { .. } => (2, "book"),
                Body::Video(_) => (2, "video"),
                Body::Scene(s) => (3, s.kind.word()),
                Body::Period(p) => (14, p.covers.as_str()),
                Body::Universe(_) => (5, "universe"),
                Body::Measure(m) => (7, m.unit.as_str()),
                Body::Term(_) => (13, "term"),
                Body::Kind(_) => (5, "kind"),
                Body::Relation(_) => (11, "relation"),
                Body::Pronunciation(_) => (14, "pronunciation"),
                Body::Rule(_) => (12, "rule"),
                Body::Thing(t) => (13, t.kind.as_str()),
                Body::Series(s) => (7, s.unit.as_str()),
                Body::Entry(_) => (12, "claim"),
                Body::Ask(_) => (12, "ask"),
                Body::Psefo(_) => (2, "psefo"),
                Body::Record(_) => (14, "record"),
                Body::Dataset(_) => (6, "dataset"),
                Body::Database(_) => (6, "database"),
                Body::Source(_) => (6, "source"),
                Body::Section(_) => (3, "section"),
                Body::Part(_) => (3, "part"),
                Body::Import { .. } | Body::Package(_) => (2, "import"),
                Body::Manifest(_) => (4, "package"),
                Body::Index(_) => (4, "index"),
                Body::Prelude { .. } => (12, "prelude"),
                Body::Defaults { .. } => (13, "defaults"),
                Body::Named(_) => (13, "named"),
                Body::Desk(d) => (13, d.kind),
            };
            let line0 = b.line.saturating_sub(1);
            let end_u16 = lines.get(line0).map_or(0, |l| utf16_len(l));
            let name = if b.id.is_empty() { detail.to_owned() } else { b.id.clone() };
            let range = json!({
                "start": { "line": line0, "character": 0 },
                "end": { "line": line0, "character": end_u16 }
            });
            json!({
                "name": name,
                "detail": detail,
                "kind": kind,
                "range": range,
                "selectionRange": range
            })
        })
        .collect()
}

pub(crate) fn semantic_tokens_for(text: &str) -> Vec<u32> {
    let kw_set: HashSet<&str> = COMPLETION_KEYWORDS.iter().copied().chain(psefo::desk::words()).collect();
    let mut data: Vec<u32> = Vec::new();
    let mut prev_line = 0u32;
    let mut prev_start = 0u32;

    let mut push_tok = |line: u32, start: u32, len: u32, tok_type: u32| {
        if len == 0 {
            return;
        }
        let d_line = line - prev_line;
        let d_start = if d_line == 0 { start - prev_start } else { start };
        data.extend_from_slice(&[d_line, d_start, len, tok_type, 0]);
        prev_line = line;
        prev_start = start;
    };

    let mut raw_indent: Option<usize> = None;
    for (line_idx, line) in text.lines().enumerate() {
        if let Some(pad) = raw_indent {
            if !line.trim().is_empty() && !line.starts_with(&" ".repeat(pad)) {
                raw_indent = None;
            } else {
                continue;
            }
        }
        let trimmed = line.trim();
        let leading_spaces = line.len() - line.trim_start_matches(' ').len();
        let is_raw_opener = (leading_spaces == 2
            && (matches!(trimmed, "sql" | "query" | "rows") || psefo::language::is(trimmed)))
            || (leading_spaces == 4 && psefo::language::is(trimmed));
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0usize;
        let mut u16_pos = 0u32;
        while i < chars.len() {
            let c = chars[i];
            if c == '#' {
                let rem_u16: u32 = chars[i..].iter().map(|ch| ch.len_utf16() as u32).sum();
                push_tok(line_idx as u32, u16_pos, rem_u16, 3);
                break;
            }
            if c == '"' {
                let start_u16 = u16_pos;
                let mut len_u16 = c.len_utf16() as u32;
                i += 1;
                while i < chars.len() {
                    let ch = chars[i];
                    len_u16 += ch.len_utf16() as u32;
                    i += 1;
                    if ch == '\\' && i < chars.len() {
                        len_u16 += chars[i].len_utf16() as u32;
                        i += 1;
                        continue;
                    }
                    if ch == '"' {
                        break;
                    }
                }
                push_tok(line_idx as u32, start_u16, len_u16, 1);
                u16_pos = start_u16 + len_u16;
                continue;
            }
            if c.is_ascii_digit() {
                let start_u16 = u16_pos;
                let mut len_u16 = 0u32;
                while i < chars.len() && (chars[i].is_ascii_alphanumeric() || matches!(chars[i], '.' | '_' | '-' | '%')) {
                    len_u16 += chars[i].len_utf16() as u32;
                    i += 1;
                }
                push_tok(line_idx as u32, start_u16, len_u16, 2);
                u16_pos = start_u16 + len_u16;
                continue;
            }
            if c.is_alphabetic() || c == '_' {
                let start_u16 = u16_pos;
                let start_i = i;
                let mut len_u16 = 0u32;
                while i < chars.len() && (chars[i].is_alphanumeric() || matches!(chars[i], '_' | '-' | '.')) {
                    len_u16 += chars[i].len_utf16() as u32;
                    i += 1;
                }
                let word: String = chars[start_i..i].iter().collect();
                if kw_set.contains(word.as_str()) {
                    push_tok(line_idx as u32, start_u16, len_u16, 0);
                }
                u16_pos = start_u16 + len_u16;
                continue;
            }
            u16_pos += c.len_utf16() as u32;
            i += 1;
        }
        if is_raw_opener {
            raw_indent = Some(leading_spaces + 2);
        }
    }
    data
}

/// What a statement says, what was recorded of it, and what it rests on, for who reads the sentence it is in.
fn hover_statement(docs: &[&Document], symbol: &str, v: &Vocabulary) -> Option<String> {
    let e = docs.iter().find_map(|d| d.entries().shift_remove(symbol))?;
    let id = symbol;
    let recorded = docs.iter().find_map(|d| d.records().get(id).map(|r| (*r).clone()));
    let answer = recorded.map(|r| {
        format!("{}{}", format!("{:?}", r.verdict).to_lowercase(), r.result.map(|r| format!(", {r}")).unwrap_or_default())
    });
    let what =
        e.claim.as_ref().map(|c| format!("**claim** `{id}` (`{}`)", c.op())).unwrap_or_else(|| format!("**statement** `{id}`"));
    let mut out = format!("{what}\n\n```psefo\n{}\n```", psefo::trust::statement(id, &e, v).trim_end());
    match (&e.claim, answer) {
        (Some(_), Some(a)) => out += &format!("\n\nrecorded: {a}"),
        (Some(_), None) => out += "\n\nno answer is recorded: run `psefo check`",
        (None, _) => {
            let why = e.reason.as_ref().or(e.origin.source.as_ref()).map(|w| format!(": {w}")).unwrap_or_default();
            out += &format!("\n\nnobody computed it{why}")
        }
    }
    Some(out)
}
/// The name of the claim of a slot, when the place is inside its braces: on any of its words.
fn slot_at(text: &str, line: usize, utf16_character: usize) -> Option<String> {
    let l = text.lines().nth(line)?;
    let c: Vec<char> = l.chars().collect();
    let at = utf16_to_char_index(l, utf16_character).min(c.len());
    let from = (0..at).rev().find(|i| matches!(c[*i], '{' | '}')).filter(|i| c[*i] == '{')?;
    let inside: String = c[from + 1..].iter().take_while(|x| **x != '}').collect();
    let id = inside.split([':', ' ']).next()?;
    (!id.is_empty() && !id.starts_with('=')).then(|| id.to_owned())
}
/// What each slot of the lines prints, written after it: the writer reads the sentence and not only the names.
fn hints_for(text: &str, docs: &[&Document], from: usize, to: usize) -> Vec<Value> {
    let known: HashMap<String, psefo::Entry> = docs.iter().flat_map(|d| d.entries()).collect();
    let (mut out, mut language) = (vec![], String::new());
    for (n, l) in text.lines().enumerate().take(to.saturating_add(1)) {
        let word = l.trim();
        let first = word.split(' ').next().unwrap_or_default();
        if psefo::day::LANGUAGES.contains(&first) {
            language = first.to_owned()
        }
        if n < from || language.is_empty() || l.trim_start().starts_with('#') {
            continue;
        }
        for (i, _) in l.match_indices('{') {
            let Some(end) = l[i..].find('}').map(|e| i + e) else { continue };
            let inside = &l[i + 1..end];
            let (id, modifiers) = inside.split_once(' ').unwrap_or((inside, ""));
            let Some(Ok(said)) = known.get(id).map(|e| psefo::slot::print(e, modifiers.trim(), &language)) else { continue };
            out.push(json!({
                "position": { "line": n, "character": utf16_len(&l[..=end]) },
                "label": said, "paddingLeft": true
            }))
        }
    }
    out
}

fn hover_for(doc: &Document, symbol: &str) -> Option<String> {
    for b in &doc.blocks {
        if b.id != symbol {
            continue;
        }
        let info = match &b.body {
            Body::Period(p) => format!("**period** `{symbol}` — covers `{}`", p.covers),
            Body::Universe(u) => {
                let joins = if u.joins.is_empty() {
                    String::new()
                } else {
                    format!(
                        ", joined with {}",
                        u.joins.iter().map(|j| format!("`\"{}\"`", j.table)).collect::<Vec<_>>().join(", ")
                    )
                };
                format!("**universe** `{symbol}` — from `\"{}\"` (key `{}`, size `{}`{joins})", u.data, u.key, u.size)
            }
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
                } else if m.distinct.is_some() {
                    "count_distinct"
                } else {
                    "value"
                };
                let base = m.base.as_ref().map(|b| format!(", base `\"{b}\"`")).unwrap_or_default();
                let joins = if m.joins.is_empty() {
                    String::new()
                } else {
                    format!(
                        ", joined with {}",
                        m.joins.iter().map(|j| format!("`\"{}\"`", j.table)).collect::<Vec<_>>().join(", ")
                    )
                };
                format!("**measure** `{symbol}` ({kind}) — unit `\"{}\"`{base}{joins}", m.unit)
            }
            Body::Thing(t) => format!("**thing** `{symbol}` — {} `\"{}\"`", t.kind, t.is),
            Body::Series(s) => {
                format!("**series** `{symbol}` of {} each {} — unit `\"{}\"`, {} of them", s.of, s.each, s.unit, s.points.len())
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

fn completions_for(docs: &[&Document]) -> Vec<Value> {
    let mut items = vec![];
    let mut seen = HashSet::new();
    for doc in docs {
        for b in &doc.blocks {
            if b.id.is_empty() || !seen.insert(b.id.clone()) {
                continue;
            }
            let (kind, detail) = match &b.body {
                Body::Period(p) => (14, format!("period ({})", p.covers)),
                Body::Universe(u) => (7, format!("universe (size {})", u.size)),
                Body::Measure(m) => (6, format!("measure (unit \"{}\")", m.unit)),
                Body::Term(_) => (12, "term".into()),
                Body::Kind(_) => (7, "kind".into()),
                Body::Relation(_) => (18, "relation".into()),
                Body::Pronunciation(_) => (21, "pronunciation".into()),
                Body::Rule(_) => (12, "rule".into()),
                Body::Series(s) => (6, format!("series of {} (unit \"{}\")", s.of, s.unit)),
                Body::Thing(t) => (21, format!("{} {}", t.kind, t.is)),
                Body::Entry(_) => (21, "claim".into()),
                _ => continue,
            };
            items.push(json!({ "label": b.id, "kind": kind, "detail": detail }));
        }
    }
    let own: Vec<&str> = COMPLETION_KEYWORDS.to_vec();
    let desk: std::collections::BTreeSet<&str> = psefo::desk::words().filter(|w| !own.contains(w)).collect();
    for kw in own.into_iter().chain(desk) {
        items.push(json!({ "label": kw, "kind": 14, "detail": "keyword" }));
    }
    items
}

pub fn serve() -> Result<(), String> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = BufReader::new(stdin.lock());
    let mut out = stdout.lock();
    let mut ws = Workspace::new();

    while let Some(msg) = read_message(&mut reader).map_err(|e| e.to_string())? {
        let method = msg.get("method").and_then(Value::as_str).unwrap_or_default();
        let id = msg.get("id").cloned();
        let params = msg.get("params").cloned().unwrap_or(Value::Null);

        match method {
            "initialize" => {
                // Index any workspace folders or rootUri on initialization
                if let Some(folders) = params.get("workspaceFolders").and_then(Value::as_array) {
                    for f in folders {
                        if let Some(u) = f.get("uri").and_then(Value::as_str)
                            && let Some(p) = uri_to_path(u)
                        {
                            scan_workspace_psefo(&p, &mut ws.disk_docs);
                        }
                    }
                }
                if let Some(u) = params.get("rootUri").and_then(Value::as_str)
                    && let Some(p) = uri_to_path(u)
                {
                    scan_workspace_psefo(&p, &mut ws.disk_docs);
                }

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
                                    "inlayHintProvider": true,
                                    "definitionProvider": true,
                                    "codeActionProvider": true,
                                    "documentSymbolProvider": true,
                                    "semanticTokensProvider": {
                                        "legend": {
                                            "tokenTypes": SEMANTIC_TOKEN_TYPES,
                                            "tokenModifiers": []
                                        },
                                        "full": true
                                    },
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
                    ws.open_docs.insert(uri.to_owned(), text.to_owned());
                    let (ambient, _) = ws.ambient_vocabulary(uri);
                    let diags = diagnostics_for(text, &ambient);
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
                    ws.open_docs.insert(uri.to_owned(), text.to_owned());
                    let (ambient, _) = ws.ambient_vocabulary(uri);
                    let diags = diagnostics_for(text, &ambient);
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
                    ws.open_docs.remove(uri);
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
                        .and_then(|uri| {
                            let text = ws.get(uri)?.to_owned();
                            let (ambient, _) = ws.ambient_vocabulary(uri);
                            let parsed = parse_without_rows(&text, &ambient);
                            if !parsed.problems.is_empty() {
                                return Some(json!([]));
                            }
                            let mut merged = ambient;
                            merge_vocab(&mut merged, parsed.document.vocabulary());
                            let formatted = format(&parsed.document, &merged, None);
                            let lines = text.lines().count();
                            Some(json!([{
                                "range": {
                                    "start": { "line": 0, "character": 0 },
                                    "end": { "line": lines + 1, "character": 0 }
                                },
                                "newText": formatted
                            }]))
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
                        let text = ws.get(uri)?;
                        let sym = slot_at(text, line, ch).or_else(|| word_at(text, line, ch))?;
                        let (mut all, other_docs) = ws.ambient_vocabulary(uri);
                        let parsed = parse_without_rows(text, &all);
                        merge_vocab(&mut all, parsed.document.vocabulary());
                        let docs: Vec<&Document> =
                            std::iter::once(&parsed.document).chain(other_docs.iter().map(|(_, d)| d)).collect();
                        let md = hover_statement(&docs, &sym, &all)
                            .or_else(|| hover_for(&parsed.document, &sym))
                            .or_else(|| other_docs.iter().find_map(|(_, d)| hover_for(d, &sym)))?;
                        Some(json!({ "contents": { "kind": "markdown", "value": md } }))
                    })()
                    .unwrap_or(Value::Null);
                    write_message(&mut out, &json!({ "jsonrpc": "2.0", "id": id, "result": result }))
                        .map_err(|e| e.to_string())?;
                }
            }
            "textDocument/inlayHint" => {
                if let Some(id) = id {
                    let hints = (|| {
                        let text = ws.get(params.pointer("/textDocument/uri").and_then(Value::as_str)?)?;
                        let (ambient, others) = ws.ambient_vocabulary(params.pointer("/textDocument/uri")?.as_str()?);
                        let parsed = parse_without_rows(text, &ambient);
                        let docs: Vec<&Document> =
                            std::iter::once(&parsed.document).chain(others.iter().map(|(_, d)| d)).collect();
                        let line = |at: &str, or: u64| params.pointer(at).and_then(Value::as_u64).unwrap_or(or) as usize;
                        Some(hints_for(text, &docs, line("/range/start/line", 0), line("/range/end/line", u32::MAX.into())))
                    })()
                    .unwrap_or_default();
                    write_message(&mut out, &json!({ "jsonrpc": "2.0", "id": id, "result": hints }))
                        .map_err(|e| e.to_string())?;
                }
            }
            "textDocument/definition" => {
                if let Some(id) = id {
                    let result = (|| {
                        let uri = params.pointer("/textDocument/uri").and_then(Value::as_str)?;
                        let line = params.pointer("/position/line").and_then(Value::as_u64)? as usize;
                        let ch = params.pointer("/position/character").and_then(Value::as_u64)? as usize;
                        let text = ws.get(uri)?;
                        let sym = word_at(text, line, ch)?;
                        let (ambient, other_docs) = ws.ambient_vocabulary(uri);
                        let parsed = parse_without_rows(text, &ambient);
                        let sym_u16 = utf16_len(&sym);
                        if let Some(blk) = parsed.document.blocks.iter().find(|b| b.id == sym) {
                            let target_line = blk.line.saturating_sub(1);
                            return Some(json!({
                                "uri": uri,
                                "range": {
                                    "start": { "line": target_line, "character": 0 },
                                    "end": { "line": target_line, "character": sym_u16 }
                                }
                            }));
                        }
                        for (other_uri, doc) in &other_docs {
                            if let Some(blk) = doc.blocks.iter().find(|b| b.id == sym) {
                                let target_line = blk.line.saturating_sub(1);
                                return Some(json!({
                                    "uri": other_uri,
                                    "range": {
                                        "start": { "line": target_line, "character": 0 },
                                        "end": { "line": target_line, "character": sym_u16 }
                                    }
                                }));
                            }
                        }
                        None
                    })()
                    .unwrap_or(Value::Null);
                    write_message(&mut out, &json!({ "jsonrpc": "2.0", "id": id, "result": result }))
                        .map_err(|e| e.to_string())?;
                }
            }
            "textDocument/codeAction" => {
                if let Some(id) = id {
                    let actions = (|| {
                        let uri = params.pointer("/textDocument/uri").and_then(Value::as_str)?;
                        let text = ws.get(uri)?;
                        let start_line = params.pointer("/range/start/line").and_then(Value::as_u64).unwrap_or(0) as usize;
                        let end_line = params.pointer("/range/end/line").and_then(Value::as_u64).unwrap_or(u64::MAX) as usize;
                        let (ambient, _) = ws.ambient_vocabulary(uri);
                        Some(code_actions_for(uri, text, &ambient, start_line, end_line))
                    })()
                    .unwrap_or_default();
                    write_message(&mut out, &json!({ "jsonrpc": "2.0", "id": id, "result": actions }))
                        .map_err(|e| e.to_string())?;
                }
            }
            "textDocument/documentSymbol" => {
                if let Some(id) = id {
                    let syms = params
                        .pointer("/textDocument/uri")
                        .and_then(Value::as_str)
                        .and_then(|uri| {
                            let text = ws.get(uri)?;
                            let (ambient, _) = ws.ambient_vocabulary(uri);
                            let parsed = parse_without_rows(text, &ambient);
                            Some(document_symbols_for(&parsed.document, text))
                        })
                        .unwrap_or_default();
                    write_message(&mut out, &json!({ "jsonrpc": "2.0", "id": id, "result": syms })).map_err(|e| e.to_string())?;
                }
            }
            "textDocument/semanticTokens/full" => {
                if let Some(id) = id {
                    let data = params
                        .pointer("/textDocument/uri")
                        .and_then(Value::as_str)
                        .and_then(|uri| ws.get(uri))
                        .map(semantic_tokens_for)
                        .unwrap_or_default();
                    write_message(&mut out, &json!({ "jsonrpc": "2.0", "id": id, "result": { "data": data } }))
                        .map_err(|e| e.to_string())?;
                }
            }
            "textDocument/completion" => {
                if let Some(id) = id {
                    let items = params
                        .pointer("/textDocument/uri")
                        .and_then(Value::as_str)
                        .and_then(|uri| {
                            let text = ws.get(uri)?;
                            let (ambient, other_docs) = ws.ambient_vocabulary(uri);
                            let parsed = parse_without_rows(text, &ambient);
                            let mut refs: Vec<&Document> = vec![&parsed.document];
                            for (_, d) in &other_docs {
                                refs.push(d);
                            }
                            Some(completions_for(&refs))
                        })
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
