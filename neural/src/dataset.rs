//! Dataset flywheel: export JSONL training sets for all 3 neuro-symbolic layers directly from `.psefo` books.
use crate::alignment::{canonical_reading, generate_hard_negatives};
use indexmap::IndexMap;
use psefo::book;
use serde::Serialize;
use serde_json::json;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ExportStats {
    pub autoformalization: usize,
    pub alignment: usize,
    pub detection: usize,
}

fn collect_psefo_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut items: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    items.sort();
    for p in items {
        if p.is_dir() {
            if p.file_name().and_then(|n| n.to_str()).is_some_and(|n| !n.starts_with('.')) {
                collect_psefo_files(&p, out);
            }
        } else if p.extension().and_then(|e| e.to_str()) == Some("psefo") {
            out.push(p);
        }
    }
}

fn extract_blocks(text: &str) -> (Vec<String>, IndexMap<String, String>) {
    let mut vocab = Vec::new();
    let mut claims = IndexMap::new();
    for chunk in text.split("\n\n") {
        let trimmed = chunk.trim();
        if trimmed.is_empty() {
            continue;
        }
        let first_line = trimmed.lines().find(|l| !l.trim_start().starts_with('#')).unwrap_or("");
        let mut parts = first_line.split_whitespace();
        let kw = parts.next().unwrap_or("");
        match kw {
            "book" | "database" | "dataset" | "period" | "universe" | "measure" | "term" => {
                vocab.push(trimmed.to_owned());
            }
            "claim" => {
                if let Some(id) = parts.next() {
                    claims.insert(id.to_owned(), trimmed.to_owned());
                }
            }
            _ => {}
        }
    }
    (vocab, claims)
}

pub fn export_corpus(book_dirs: &[PathBuf], out_dir: &Path) -> Result<ExportStats, String> {
    fs::create_dir_all(out_dir).map_err(|e| format!("{}: {e}", out_dir.display()))?;
    let mut auto_lines = Vec::new();
    let mut align_lines = Vec::new();
    let mut detect_lines = Vec::new();

    for bdir in book_dirs {
        let psefo_root = if bdir.join("psefo").is_dir() { bdir.join("psefo") } else { bdir.clone() };
        let mut pfiles = Vec::new();
        collect_psefo_files(&psefo_root, &mut pfiles);
        if pfiles.is_empty() {
            continue;
        }
        let mut texts = Vec::new();
        let mut vocab_parts = Vec::new();
        let mut claim_blocks = IndexMap::new();
        for p in &pfiles {
            let src = fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
            let (v, c) = extract_blocks(&src);
            vocab_parts.extend(v);
            claim_blocks.extend(c);
            texts.push((p.display().to_string(), src));
        }
        let Ok(parsed) = book::book(texts, None, true) else { continue };
        let Ok(tree) = book::tree(&parsed) else { continue };
        let Some(numbers) = tree["numbers"].as_object() else { continue };

        let vocab_text = vocab_parts.join("\n\n");
        let book_name = bdir.file_name().and_then(|n| n.to_str()).unwrap_or("book");
        let data_dir = bdir.join("data").is_dir().then(|| bdir.join("data").display().to_string());

        for (cid, entry) in numbers {
            if entry.get("claim").is_none() {
                continue;
            }
            let Some(block) = claim_blocks.get(cid) else { continue };
            let reading = canonical_reading(entry);
            let verdict = entry["evaluation"]["verdict"].as_str().unwrap_or("true");

            auto_lines.push(
                json!({
                    "book": book_name,
                    "claim_id": cid,
                    "prompt": format!("Vocabulary:\n```psefo\n{vocab_text}\n```\n\nFormalize as claim `{cid}`:\n\"{reading}\""),
                    "vocabulary": vocab_text,
                    "completion": block,
                    "expected_verdict": verdict,
                    "data_dir": data_dir,
                })
                .to_string(),
            );

            align_lines.push(
                json!({
                    "book": book_name,
                    "claim_id": cid,
                    "sentence": reading,
                    "claim_psefo": block,
                    "label": 1,
                    "mutation": "positive",
                })
                .to_string(),
            );
            for neg in generate_hard_negatives(block) {
                align_lines.push(
                    json!({
                        "book": book_name,
                        "claim_id": cid,
                        "sentence": reading,
                        "claim_psefo": neg.psefo,
                        "label": 0,
                        "mutation": neg.mutation,
                        "reason": neg.reason,
                    })
                    .to_string(),
                );
            }

            detect_lines.push(json!({ "text": reading, "label": 1, "source": format!("{book_name}:{cid}") }).to_string());
        }
    }

    write_lines(&out_dir.join("autoformalization.jsonl"), &auto_lines)?;
    write_lines(&out_dir.join("alignment.jsonl"), &align_lines)?;
    write_lines(&out_dir.join("detection.jsonl"), &detect_lines)?;

    Ok(ExportStats { autoformalization: auto_lines.len(), alignment: align_lines.len(), detection: detect_lines.len() })
}

fn write_lines(path: &Path, lines: &[String]) -> Result<(), String> {
    let mut f = fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    for line in lines {
        writeln!(f, "{line}").map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}
