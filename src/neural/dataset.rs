//! Dataset flywheel: export JSONL training sets for all 3 neuro-symbolic layers directly from `.psefo` books.
//! What a model learns from is what the book says: the sentence with its numbers, the blocks that its claim reads, and the
//! verdict that the data give. What is not known is null, and never true.
use crate::book::{self, Book};
use crate::neural::{
    alignment::{HardNegative, canonical_reading, generate_hard_negatives, swap_measure},
    detector::{ClaimDetector, split_sentences},
    reward::FrozenData,
};
use crate::{Verdict, pack, speech, thing};
use indexmap::{IndexMap, IndexSet};
use serde::Serialize;
use serde_json::json;
use std::{
    collections::HashMap,
    fs,
    io::{BufWriter, Write},
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ExportStats {
    pub autoformalization: usize,
    pub alignment: usize,
    pub detection: usize,
    /// Claims that no sentence says, or whose sentence does not print: they have a reading made by the program.
    pub without_sentence: usize,
    /// Lines with no verdict, neither of the data nor recorded.
    pub without_verdict: usize,
    /// Books that gave nothing, and why.
    pub skipped: Vec<Problem>,
    /// Books whose data were not read, and why: their verdicts are the recorded ones.
    pub unchecked: Vec<Problem>,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Problem {
    pub book: String,
    pub why: String,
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
            // where the rows come from is long, and says nothing of what a claim may say
            "period" | "universe" | "measure" | "term" | "kind" | "relation" | "thing" | "series" | "import" => {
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
                        } else if crate::language::is(skw) || matches!(skw, "ja" | "zh") {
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

/// The names in a block: words out of the texts for people, and the names of data, which are written as texts.
fn names(block: &str) -> impl Iterator<Item = &str> {
    block.split('"').enumerate().flat_map(|(i, part)| {
        let whole = i % 2 == 1;
        part.split(move |c: char| !whole && !(c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))).filter(|w| !w.is_empty())
    })
}
/// The blocks that a claim needs to be read, in the order of the book.
struct Words<'a> {
    blocks: &'a [String],
    by_name: HashMap<&'a str, Vec<usize>>,
    imports: Vec<usize>,
}
impl<'a> Words<'a> {
    fn of(blocks: &'a [String]) -> Self {
        let (mut by_name, mut imports): (HashMap<&str, Vec<usize>>, _) = (HashMap::new(), vec![]);
        for (i, b) in blocks.iter().enumerate() {
            match b.split_whitespace().nth(1) {
                Some(name) if b.starts_with("import ") => {
                    if !imports.iter().any(|x: &usize| blocks[*x] == *b) && !name.starts_with('"') {
                        imports.push(i)
                    }
                }
                Some(_) => {
                    let id = names(b).nth(1).unwrap_or_default();
                    by_name.entry(id).or_default().push(i)
                }
                None => {}
            }
        }
        Self { blocks, by_name, imports }
    }
    fn needed(&self, claim: &str) -> String {
        let mut taken: IndexSet<usize> = self.imports.iter().copied().collect();
        let mut next: Vec<&str> = vec![claim];
        while let Some(block) = next.pop() {
            for i in names(block).filter_map(|n| self.by_name.get(n)).flatten() {
                if taken.insert(*i) {
                    next.push(&self.blocks[*i])
                }
            }
        }
        taken.sort_unstable();
        taken.iter().map(|i| self.blocks[*i].as_str()).collect::<Vec<_>>().join("\n\n")
    }
}

/// A sentence of the book as its reader sees it, with what its slots print.
struct Said {
    language: String,
    sentence: String,
    /// The words of the slot of the claim: a sentence may say many.
    says: String,
}
/// The sentences that say each claim.
fn sentences(b: &Book) -> HashMap<String, Vec<Said>> {
    let things = thing::Index::of_book(&b.vocabulary, &b.all);
    let mut out: HashMap<String, Vec<Said>> = HashMap::new();
    let (psefos, scenes, entries) = (b.all.psefos(), b.all.scenes(), b.all.entries());
    for (language, text) in psefos.values().flat_map(|p| &p.texts).chain(scenes.values().flat_map(|s| &s.captions)) {
        for (raw, ..) in split_sentences(text) {
            let Ok(sentence) = speech::shown(&entries, &things, &raw, language) else { continue };
            for slot in raw.split('{').skip(1).filter_map(|x| x.split('}').next()) {
                let id = slot.trim().trim_start_matches('=').split_whitespace().next().unwrap_or_default();
                let all = out.entry(id.to_owned()).or_default();
                if all.iter().any(|s| s.language == *language && s.sentence == sentence) {
                    continue;
                }
                let says = speech::shown(&entries, &things, &format!("{{{slot}}}"), language).unwrap_or_default();
                all.push(Said { language: language.clone(), sentence: sentence.clone(), says })
            }
        }
    }
    out
}

/// One book is whole in one part, so that no model is tried on a book it has read.
fn part(book: &str) -> &'static str {
    match crate::prints::sha256(book.as_bytes()).bytes().next() {
        Some(b'0' | b'1') => "test",
        Some(b'2') => "validation",
        _ => "train",
    }
}

struct Lines(BufWriter<fs::File>, PathBuf, usize);
impl Lines {
    fn new(path: PathBuf) -> Result<Self, String> {
        let file = fs::File::create(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Self(BufWriter::new(file), path, 0))
    }
    fn push(&mut self, line: &serde_json::Value) -> Result<(), String> {
        self.2 += 1;
        writeln!(self.0, "{line}").map_err(|e| format!("{}: {e}", self.1.display()))
    }
    fn end(mut self) -> Result<usize, String> {
        self.0.flush().map_err(|e| format!("{}: {e}", self.1.display()))?;
        Ok(self.2)
    }
}

/// The verdict of each claim by the data. None: there are none.
fn verdicts(texts: &[(String, String)], dir: &Path) -> Option<Result<HashMap<String, Verdict>, String>> {
    dir.is_dir().then(|| {
        let data = FrozenData::from_dir(dir)?;
        let b = book::book(texts.to_vec(), Some(&data), false)?;
        book::verify_datasets(&b, &data)?;
        Ok(book::check(&b, &data)?.0.into_iter().map(|(id, e)| (id, e.verdict)).collect())
    })
}

pub fn export_corpus(book_dirs: &[PathBuf], out_dir: &Path) -> Result<ExportStats, String> {
    fs::create_dir_all(out_dir).map_err(|e| format!("{}: {e}", out_dir.display()))?;
    let mut auto = Lines::new(out_dir.join("autoformalization.jsonl"))?;
    let mut align = Lines::new(out_dir.join("alignment.jsonl"))?;
    let mut detect = Lines::new(out_dir.join("detection.jsonl"))?;
    let (mut without_sentence, mut without_verdict, mut skipped, mut unchecked) = (0, 0, vec![], vec![]);
    let detector = ClaimDetector::baseline();

    for bdir in book_dirs {
        let name = bdir.file_name().and_then(|n| n.to_str()).unwrap_or("book").to_owned();
        let split = part(&name);
        let mut skip = |why: String| skipped.push(Problem { book: name.clone(), why });
        let own = bdir.join("psefo").is_dir();
        let mut files = Vec::new();
        collect_psefo_files(&if own { bdir.join("psefo") } else { bdir.clone() }, &mut files);
        if own {
            collect_psefo_files(&bdir.join("packages"), &mut files)
        }
        if files.is_empty() {
            skip("it has no .psefo file".into());
            continue;
        }
        let (mut texts, mut blocks, mut claims, mut prose) = (vec![], vec![], IndexMap::new(), vec![]);
        for p in &files {
            let src = fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
            if pack::named(&src).is_none() {
                let (v, c, pl) = extract_blocks(&src);
                blocks.extend(v);
                claims.extend(c);
                prose.extend(pl)
            }
            texts.push((p.display().to_string(), src));
        }
        let b = match book::book(texts.clone(), None, true) {
            Ok(b) => b,
            Err(why) => {
                skip(why);
                continue;
            }
        };
        let tree = match book::tree(&b) {
            Ok(t) => t,
            Err(why) => {
                skip(why);
                continue;
            }
        };
        let Some(numbers) = tree["numbers"].as_object() else { continue };
        let data_dir = bdir.join("data");
        let by_data = match verdicts(&texts, &data_dir) {
            Some(Err(why)) => {
                unchecked.push(Problem { book: name.clone(), why });
                None
            }
            x => x.and_then(Result::ok),
        };
        let (words, said) = (Words::of(&blocks), sentences(&b));
        let ids: Vec<&String> = numbers.iter().filter(|(_, e)| e.get("claim").is_some()).map(|(id, _)| id).collect();

        for (at, id) in ids.iter().enumerate() {
            let (id, entry) = (id.as_str(), &numbers[id.as_str()]);
            let Some(block) = claims.get(id) else { continue };
            let reading = canonical_reading(entry);
            let of_data = by_data.as_ref().and_then(|v| v.get(id)).map(|v| json!(v));
            let recorded = entry["evaluation"].get("verdict").filter(|v| v.is_string()).cloned();
            let from = if of_data.is_some() { Some("data") } else { recorded.as_ref().map(|_| "record") };
            let verdict = of_data.or(recorded);
            let made = [Said { language: "en".into(), sentence: reading.clone(), says: String::new() }];
            let (all, sentence_from) = match said.get(id) {
                Some(all) => (&all[..], "book"),
                None => {
                    without_sentence += 1;
                    (&made[..], "reading")
                }
            };
            let vocabulary = words.needed(block);
            let mut negatives = generate_hard_negatives(block);
            negatives.extend(swap_measure(block, &b.vocabulary));
            // another claim of the book, true or not, is not what the sentence says
            let other = (1..ids.len()).map(|n| ids[(at + n) % ids.len()]);
            let other =
                other.filter_map(|o| Some((o, claims.get(o)?))).find(|(o, _)| canonical_reading(&numbers[o.as_str()]) != reading);
            negatives.extend(other.map(|(o, psefo)| HardNegative {
                mutation: "other_claim".into(),
                psefo: psefo.clone(),
                reason: format!("It is the claim {o}"),
            }));
            for s in all {
                without_verdict += usize::from(verdict.is_none());
                auto.push(&json!({
                    "book": name, "split": split, "claim_id": id, "language": s.language,
                    "prompt": format!("Formalize as claim `{id}`:\n\"{}\"", s.sentence),
                    "sentence": s.sentence, "sentence_from": sentence_from, "says": s.says, "reading": reading,
                    "vocabulary": vocabulary,
                    "completion": block,
                    "expected_verdict": verdict, "verdict_from": from,
                    "data_dir": data_dir.is_dir().then(|| data_dir.display().to_string()),
                }))?;
                let mut pair = |psefo: &str, label: u8, mutation: &str, reason: Option<&str>| {
                    align.push(&json!({
                        "book": name, "split": split, "claim_id": id, "language": s.language, "sentence": s.sentence,
                        "sentence_from": sentence_from, "claim_psefo": psefo, "label": label, "mutation": mutation, "reason": reason,
                    }))
                };
                pair(block, 1, "positive", None)?;
                for n in &negatives {
                    pair(&n.psefo, 0, &n.mutation, Some(&n.reason))?
                }
                if sentence_from == "book" {
                    detect.push(&json!({
                        "text": s.sentence, "label": 1, "split": split, "language": s.language, "source": format!("{name}:{id}"),
                    }))?
                }
            }
        }
        // prose with no claim, and with nothing that looks like one
        for line in prose {
            for (text, _, _) in split_sentences(&line) {
                if !text.contains('{') && detector.detect(&text).is_empty() {
                    detect.push(&json!({ "text": text, "label": 0, "split": split, "source": format!("{name}:prose") }))?
                }
            }
        }
    }
    Ok(ExportStats {
        autoformalization: auto.end()?,
        alignment: align.end()?,
        detection: detect.end()?,
        without_sentence,
        without_verdict,
        skipped,
        unchecked,
    })
}
