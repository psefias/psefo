//! Dataset flywheel: export JSONL training sets for all 3 neuro-symbolic layers directly from `.psefo` books.
use crate::book;
use crate::neural::{
    alignment::{canonical_reading, generate_hard_negatives},
    detector::{ClaimDetector, split_sentences},
};
use indexmap::IndexMap;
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

fn dedent_two(lines: &[&str]) -> String {
    lines.iter().map(|l| l.strip_prefix("  ").unwrap_or(l)).collect::<Vec<_>>().join("\n").trim_end().to_owned()
}

fn extract_blocks(text: &str) -> (Vec<String>, IndexMap<String, String>, Vec<String>) {
    let mut vocab = Vec::new();
    let mut claims = IndexMap::new();
    let mut prose_lines = Vec::new();

    // Split top-level blocks cleanly by non-indented header lines.
    let lines: Vec<&str> = text.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        while i < lines.len() {
            let l = lines[i];
            if !l.is_empty() && !l.starts_with(' ') && !l.starts_with('\t') {
                break;
            }
            i += 1;
        }
        let block_lines = &lines[start..i];
        let block = block_lines.join("\n").trim_end().to_owned();
        let mut parts = trimmed.split_whitespace();
        let kw = parts.next().unwrap_or("");
        match kw {
            "book" | "database" | "dataset" | "period" | "universe" | "measure" | "term" => {
                vocab.push(block);
            }
            "claim" => {
                if let Some(id) = parts.next() {
                    claims.insert(id.to_owned(), block);
                }
            }
            "psefo" => {
                // Extract nested `claim` blocks and prose paragraphs from language subsections.
                let mut j = 1;
                while j < block_lines.len() {
                    let sub = block_lines[j];
                    if let Some(rest) = sub.strip_prefix("  ")
                        && !rest.starts_with(' ')
                        && !rest.trim().is_empty()
                    {
                        let sub_start = j;
                        j += 1;
                        while j < block_lines.len() {
                            let sl = block_lines[j];
                            if let Some(r) = sl.strip_prefix("  ")
                                && !r.starts_with(' ')
                                && !r.trim().is_empty()
                            {
                                break;
                            }
                            j += 1;
                        }
                        let mut sp = rest.split_whitespace();
                        let skw = sp.next().unwrap_or("");
                        if skw == "claim" {
                            if let Some(id) = sp.next() {
                                claims.insert(id.to_owned(), dedent_two(&block_lines[sub_start..j]));
                            }
                        } else if matches!(skw, "en" | "pt" | "es" | "fr" | "de" | "ja" | "zh") {
                            for pl in &block_lines[sub_start + 1..j] {
                                let t = pl.trim();
                                if !t.is_empty() && !t.starts_with('#') {
                                    prose_lines.push(t.to_owned());
                                }
                            }
                        }
                    } else {
                        j += 1;
                    }
                }
            }
            _ => {}
        }
    }
    (vocab, claims, prose_lines)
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
        let mut prose_lines = Vec::new();
        for p in &pfiles {
            let src = fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
            let (v, c, pl) = extract_blocks(&src);
            vocab_parts.extend(v);
            claim_blocks.extend(c);
            prose_lines.extend(pl);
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

        // Emit negative (non-claim prose) samples from prose lines lacking claim spans and structural triggers.
        let det = ClaimDetector::baseline();
        for line in prose_lines {
            for (sent, _, _) in split_sentences(&line) {
                if !sent.contains('{') && det.detect(&sent).is_empty() {
                    detect_lines.push(json!({ "text": sent, "label": 0, "source": format!("{book_name}:prose") }).to_string());
                }
            }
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
