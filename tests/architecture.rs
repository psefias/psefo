//! What decides is apart from what reads and writes: the core takes rows by two traits, `Rows` and `Frozen`, and only the
//! modules around it touch a file, the network, the environment or another program.
use std::{fs, path::Path};

/// The program, what it shows in a terminal, the readers of sources and of Parquet, and the folder of the ledger.
const AROUND: [&str; 11] =
    ["add.rs", "main.rs", "lsp.rs", "mcp.rs", "package.rs", "world.rs", "term.rs", "parquet.rs", "source/", "ledger/", "neural/"];
const OUTSIDE: [&str; 9] =
    ["fs::", "{fs", "fs}", " fs,", "std::net", "std::env", "process::Command", "File::open", "crate::source"];

fn files(dir: &Path, out: &mut Vec<String>) {
    for e in fs::read_dir(dir).unwrap().flatten() {
        if e.path().is_dir() { files(&e.path(), out) } else { out.push(e.path().display().to_string()) }
    }
}

#[test]
fn the_core_reads_no_file_and_no_network() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut all = vec![];
    files(&root, &mut all);
    let (mut core, mut wrong) = (0, vec![]);
    for path in all.iter().filter(|p| p.ends_with(".rs")) {
        let name = path.strip_prefix(&format!("{}/", root.display())).unwrap();
        if AROUND.iter().any(|a| name.starts_with(a)) {
            continue;
        }
        core += 1;
        let text = fs::read_to_string(path).unwrap();
        for (i, line) in text.lines().enumerate().filter(|(_, l)| !l.trim_start().starts_with("//")) {
            if let Some(w) = OUTSIDE.iter().find(|w| line.contains(**w)) {
                wrong.push(format!("{name}:{}: {w}", i + 1))
            }
        }
    }
    assert!(core > 20 && wrong.is_empty(), "{core} files of the core: {wrong:?}");
}

/// The crate that decides has no door to the outside, and knows no block of a book: the compiler refuses a name of `psefo` in
/// it, and this refuses one written again there.
#[test]
fn what_decides_knows_no_file_and_no_book() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("core/src");
    let mut all = vec![];
    files(&root, &mut all);
    let blocks = ["Table", "Dossier", "Figure", "Video", "Scene", "Passage", "Section", "Front", "Desk", "Document"];
    let mut wrong = vec![];
    for path in &all {
        let text = fs::read_to_string(path).unwrap();
        for (i, line) in text.lines().enumerate().filter(|(_, l)| !l.trim_start().starts_with("//")) {
            let block = |b: &&&str| line.contains(&format!("struct {b} ")) || line.contains(&format!("enum {b} "));
            if let Some(w) = OUTSIDE.iter().find(|w| line.contains(**w)).or(blocks.iter().find(block)) {
                wrong.push(format!("{path}:{}: {w}", i + 1))
            }
        }
    }
    assert!(all.len() > 10 && wrong.is_empty(), "{wrong:?}");
}

/// A human language is one file in `src/language`: a list of them written again elsewhere is a language that is half there.
#[test]
fn a_language_is_named_in_one_place() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut all = vec![];
    files(&root.join("src"), &mut all);
    files(&root.join("core/src"), &mut all);
    let codes = psefo::language::CODES;
    let mut wrong = vec![];
    for path in all.iter().filter(|p| !p.contains("/language/")) {
        let text = fs::read_to_string(path).unwrap();
        for (i, line) in text.lines().enumerate() {
            let arm = |c: &&&str| line.contains(&format!("\"{c}\" |")) || line.contains(&format!("\"{c}\" =>"));
            if let Some(c) = codes.iter().find(arm) {
                wrong.push(format!("{path}:{}: {c}", i + 1))
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
    let grammar = codes.map(|c| format!("\"{c}\"")).join(" | ");
    assert!(psefo::GRAMMAR.contains(&format!("LANGUAGE    = {grammar} ;")), "{grammar}");
}
