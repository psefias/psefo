//! Append-only file-backed Psefo Claim Transparency Ledger store (`meta.json`, `ledger.jsonl`, `checkpoint.json`).
use crate::ledger::{
    encoding::{decode_hex_32, encode_hex},
    merkle::{Hash32, consistency_proof, inclusion_proof, merkle_root, verify_consistency},
    schema::{ClaimReceipt, LEDGER_SCHEMA, LedgerEntry, RECEIPT_SCHEMA, SignedCheckpoint},
    signing::{KeyPair, verify_checkpoint},
};
use crate::{
    MemoryStore, Row, Rows,
    book::{self, Frozen},
    prints,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LedgerMeta {
    pub schema: String,
    pub origin: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct CommitSummary {
    pub origin: String,
    pub appended: usize,
    pub old_size: u64,
    pub new_size: u64,
    pub root_hash: String,
    pub consistency_proof: Vec<String>,
    pub checkpoint: SignedCheckpoint,
}

#[derive(Clone, Debug, Serialize)]
pub struct InspectSummary {
    pub origin: String,
    pub tree_size: u64,
    pub root_hash: String,
    pub entries_valid: bool,
    pub checkpoint_valid: bool,
    pub latest_claims: Vec<String>,
}

/// Directory-backed frozen JSONL loader implementing `crate::Rows` and `book::Frozen`.
pub struct DirData {
    rows: MemoryStore,
    shas: HashMap<String, String>,
}

/// The archived texts of a folder, by the name of the file with its end and without it: what a quote is read in.
pub(crate) fn documents(dir: &Path) -> Result<HashMap<String, String>, String> {
    let mut out = HashMap::new();
    for path in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?.flatten().map(|e| e.path()) {
        let (Some(name), Some(stem)) = (path.file_name().and_then(|n| n.to_str()), path.file_stem().and_then(|n| n.to_str()))
        else {
            continue;
        };
        if ![".txt", ".md", ".html", ".json"].iter().any(|end| name.ends_with(end)) {
            continue;
        }
        let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        out.insert(stem.to_owned(), text.clone());
        out.insert(name.to_owned(), text);
    }
    Ok(out)
}

impl DirData {
    pub fn from_dir(dir: &Path) -> Result<Self, String> {
        let mut tables = HashMap::new();
        let mut shas = HashMap::new();
        let rd = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for entry in rd.flatten() {
            let path = entry.path();
            let ext = path.extension().and_then(|e| e.to_str());
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else { continue };
            if ext == Some("jsonl") {
                let raw = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                let sha = prints::sha256(&raw);
                let text = String::from_utf8(raw).map_err(|e| format!("{}: {e}", path.display()))?;
                let mut list = Vec::new();
                for (idx, line) in text.lines().enumerate() {
                    if line.trim().is_empty() {
                        continue;
                    }
                    let row: Row = serde_json::from_str(line).map_err(|e| format!("{}:{}: {e}", path.display(), idx + 1))?;
                    list.push(row);
                }
                tables.insert(stem.to_owned(), list);
                shas.insert(stem.to_owned(), sha);
            } else if ext == Some("parquet") && !tables.contains_key(stem) {
                #[cfg(all(feature = "parquet", not(target_arch = "wasm32")))]
                {
                    let raw = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                    let sha = prints::sha256(&raw);
                    let list = crate::parquet::read_file(&path, None)?;
                    tables.insert(stem.to_owned(), list);
                    shas.insert(stem.to_owned(), sha);
                }
            }
        }
        Ok(Self { rows: MemoryStore { tables, documents: documents(dir)? }, shas })
    }
}

impl Rows for DirData {
    fn rows(&self, data: &str) -> &[Row] {
        self.rows.rows(data)
    }
    fn document(&self, id: &str) -> Option<&str> {
        self.rows.document(id)
    }
}

impl Frozen for DirData {
    fn sha(&self, data: &str) -> Option<String> {
        self.shas.get(data).cloned()
    }
}

/// Whether an entry has the prints that its own content gives.
fn whole(e: &LedgerEntry) -> bool {
    e.schema == LEDGER_SCHEMA
        && e.prints.proof == prints::proof(&e.prints.claim, &e.prints.measures, &e.prints.data, &e.engine)
        && decode_hex_32(&e.leaf_hash).ok() == Some(e.compute_leaf_hash())
}

/// Append-only ledger directory controller.
pub struct LedgerStore {
    dir: PathBuf,
}

impl LedgerStore {
    pub fn open(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    fn meta_path(&self) -> PathBuf {
        self.dir.join("meta.json")
    }
    fn log_path(&self) -> PathBuf {
        self.dir.join("ledger.jsonl")
    }
    fn checkpoint_path(&self) -> PathBuf {
        self.dir.join("checkpoint.json")
    }

    /// Initialize an empty ledger directory with a declared origin identifier.
    pub fn init(&self, origin: &str) -> Result<(), String> {
        if origin.trim().is_empty() || origin.contains('\n') || origin.contains('\r') {
            return Err("ledger origin must be non-empty single-line text".into());
        }
        if self.meta_path().exists() {
            return Err(format!("{}: ledger already initialized", self.dir.display()));
        }
        fs::create_dir_all(&self.dir).map_err(|e| format!("{}: {e}", self.dir.display()))?;
        let meta = LedgerMeta { schema: "psefo-ledger-meta/1".to_owned(), origin: origin.to_owned() };
        let body = serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?;
        fs::write(self.meta_path(), format!("{body}\n")).map_err(|e| format!("{}: {e}", self.meta_path().display()))?;
        if !self.log_path().exists() {
            fs::write(self.log_path(), "").map_err(|e| format!("{}: {e}", self.log_path().display()))?;
        }
        Ok(())
    }

    pub fn load_meta(&self) -> Result<LedgerMeta, String> {
        let raw = fs::read_to_string(self.meta_path()).map_err(|e| format!("{}: {e}", self.meta_path().display()))?;
        serde_json::from_str(&raw).map_err(|e| format!("{}: {e}", self.meta_path().display()))
    }

    pub fn load_entries(&self) -> Result<Vec<LedgerEntry>, String> {
        if !self.log_path().exists() {
            return Ok(Vec::new());
        }
        let raw = fs::read_to_string(self.log_path()).map_err(|e| format!("{}: {e}", self.log_path().display()))?;
        let mut out = Vec::new();
        for (i, line) in raw.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let entry: LedgerEntry =
                serde_json::from_str(line).map_err(|e| format!("{}:{}: {e}", self.log_path().display(), i + 1))?;
            if entry.index != out.len() as u64 {
                return Err(format!("ledger index discontinuity at line {}: got {}, expected {}", i + 1, entry.index, out.len()));
            }
            out.push(entry);
        }
        Ok(out)
    }

    pub fn load_checkpoint(&self) -> Result<Option<SignedCheckpoint>, String> {
        if !self.checkpoint_path().exists() {
            return Ok(None);
        }
        let raw = fs::read_to_string(self.checkpoint_path()).map_err(|e| format!("{}: {e}", self.checkpoint_path().display()))?;
        let cp: SignedCheckpoint =
            serde_json::from_str(&raw).map_err(|e| format!("{}: {e}", self.checkpoint_path().display()))?;
        Ok(Some(cp))
    }

    /// That these entries are the ones that were signed, every one and no more: nothing is signed or proved over others.
    fn signed(&self, origin: &str, entries: &[LedgerEntry]) -> Result<Option<SignedCheckpoint>, String> {
        let Some(cp) = self.load_checkpoint()? else {
            return if entries.is_empty() {
                Ok(None)
            } else {
                Err(format!("the ledger has {} entries and no signature: checkpoint.json is missing", entries.len()))
            };
        };
        if cp.tree_size != entries.len() as u64 {
            return Err(format!(
                "the ledger has {} entries, and {} were signed: put back what was taken out, or take out what an interrupted commit left",
                entries.len(),
                cp.tree_size
            ));
        }
        let leaves: Vec<Hash32> = entries.iter().map(LedgerEntry::compute_leaf_hash).collect();
        if cp.root_hash != encode_hex(&merkle_root(&leaves)) || !entries.iter().all(whole) {
            return Err("the past of the ledger is not the one that was signed: an entry was altered".into());
        }
        if cp.origin != origin {
            return Err(format!("the ledger says it is {origin:?}, and {:?} was signed", cp.origin));
        }
        verify_checkpoint(&cp, None)?;
        Ok(Some(cp))
    }

    /// Evaluate a `.psefo` book against frozen data and append all verified claims to the ledger.
    pub fn commit_book(
        &self,
        texts: Vec<(String, String)>,
        data: &DirData,
        key: &KeyPair,
        timestamp: &str,
    ) -> Result<CommitSummary, String> {
        if timestamp.trim().is_empty() || timestamp.contains('\n') || timestamp.contains('\r') {
            return Err("checkpoint timestamp must be non-empty single-line text".into());
        }
        let meta = self.load_meta()?;
        if meta.origin.trim().is_empty() || meta.origin.contains('\n') || meta.origin.contains('\r') {
            return Err("ledger origin must be non-empty single-line text".into());
        }
        let mut entries = self.load_entries()?;
        if let Some(cp) = self.signed(&meta.origin, &entries)? {
            if cp.public_key != key.public_hex() {
                return Err(format!("the ledger was signed by another key, {}: a new key starts a new ledger", cp.public_key));
            }
            if cp.pq_public_key.is_some() && cp.pq_public_key != key.pq_public_hex() {
                return Err("the ledger was signed with another post-quantum key too, and this commit does not have it".into());
            }
        }
        let old_size = entries.len();
        let old_leaves: Vec<Hash32> = entries.iter().map(LedgerEntry::compute_leaf_hash).collect();
        let old_root = merkle_root(&old_leaves);

        let b = book::book(texts, Some(data), false)?;
        let (answers, _) = book::check(&b, data)?;
        let v = &b.vocabulary;
        let (all_entries, written) = (b.all.entries(), b.all.written());
        let engine = format!("psefo {}", env!("CARGO_PKG_VERSION"));

        let mut new_entries = Vec::new();
        for (cid, eval) in &answers {
            let Some(e) = all_entries.get(cid) else { continue };
            let Some(claim) = &e.claim else { continue };
            let claim_p = prints::claim(e);
            let measures_p = prints::measures(v, claim);
            // of a quote, the data are the archived text it was read in
            let data_p = prints::claim_data(v, claim, |t| book::table_sha(&b, data, t), |d| data.doc_sha(d))
                .unwrap_or_else(|| prints::sha256(b"{}"));
            let written_p = written.get(cid.as_str()).map(|w| w.to_string());
            let idx = (entries.len() + new_entries.len()) as u64;
            new_entries.push(LedgerEntry::build(
                idx,
                cid.clone(),
                eval.verdict,
                eval.result.clone(),
                timestamp,
                &engine,
                written_p,
                claim_p,
                measures_p,
                data_p,
            ));
        }

        if new_entries.is_empty() {
            return Err("no verifiable claims found to commit".into());
        }

        let mut f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.log_path())
            .map_err(|e| format!("{}: {e}", self.log_path().display()))?;
        for entry in &new_entries {
            let line = serde_json::to_string(entry).map_err(|e| e.to_string())?;
            writeln!(f, "{line}").map_err(|e| format!("{}: {e}", self.log_path().display()))?;
        }
        f.flush().map_err(|e| format!("{}: {e}", self.log_path().display()))?;

        let appended = new_entries.len();
        entries.extend(new_entries);
        let new_leaves: Vec<Hash32> = entries.iter().map(LedgerEntry::compute_leaf_hash).collect();
        let new_root = merkle_root(&new_leaves);

        let cons_hashes = if old_size > 0 { consistency_proof(&new_leaves, old_size)? } else { Vec::new() };
        if old_size > 0 && !verify_consistency(old_size, entries.len(), &old_root, &new_root, &cons_hashes) {
            return Err("internal error: generated consistency proof failed verification".into());
        }

        let checkpoint = key.sign_checkpoint(&meta.origin, entries.len() as u64, &new_root, timestamp);
        let cp_body = serde_json::to_string_pretty(&checkpoint).map_err(|e| e.to_string())?;
        let cp_tmp = self.dir.join(".checkpoint.json.tmp");
        {
            let mut tmp_f = fs::File::create(&cp_tmp).map_err(|e| format!("{}: {e}", cp_tmp.display()))?;
            tmp_f.write_all(format!("{cp_body}\n").as_bytes()).map_err(|e| format!("{}: {e}", cp_tmp.display()))?;
            tmp_f.sync_all().map_err(|e| format!("{}: {e}", cp_tmp.display()))?;
        }
        fs::rename(&cp_tmp, self.checkpoint_path()).map_err(|e| format!("{}: {e}", self.checkpoint_path().display()))?;

        Ok(CommitSummary {
            origin: meta.origin,
            appended,
            old_size: old_size as u64,
            new_size: entries.len() as u64,
            root_hash: encode_hex(&new_root),
            consistency_proof: cons_hashes.iter().map(|h| encode_hex(h)).collect(),
            checkpoint,
        })
    }

    /// Generate a self-contained offline `ClaimReceipt` for the latest entry matching `claim_id` (or exact numeric index).
    pub fn prove(&self, claim_id_or_index: &str) -> Result<ClaimReceipt, String> {
        let entries = self.load_entries()?;
        let checkpoint = self.signed(&self.load_meta()?.origin, &entries)?.ok_or("ledger has no signed checkpoint yet")?;
        let leaves: Vec<Hash32> = entries.iter().map(LedgerEntry::compute_leaf_hash).collect();

        let idx = if let Ok(i) = claim_id_or_index.parse::<usize>()
            && i < entries.len()
        {
            i
        } else {
            entries
                .iter()
                .rposition(|e| e.claim_id == claim_id_or_index)
                .ok_or_else(|| format!("claim \"{claim_id_or_index}\" not found in ledger"))?
        };

        let path = inclusion_proof(&leaves, idx)?;
        Ok(ClaimReceipt {
            schema: RECEIPT_SCHEMA.to_owned(),
            entry: entries[idx].clone(),
            checkpoint,
            inclusion_proof: path.iter().map(|h| encode_hex(h)).collect(),
        })
    }

    /// Audit the entire append-only log, recomputing every leaf hash, Merkle root, and checkpoint signature.
    pub fn inspect(&self) -> Result<InspectSummary, String> {
        let meta = self.load_meta()?;
        let entries = self.load_entries()?;
        let entries_valid = entries.iter().all(whole);
        let leaves: Vec<Hash32> = entries.iter().map(LedgerEntry::compute_leaf_hash).collect();
        let root = merkle_root(&leaves);
        let root_hex = encode_hex(&root);
        let checkpoint_valid = self.signed(&meta.origin, &entries).is_ok();
        let latest_claims =
            entries.iter().rev().take(10).map(|e| format!("#{} {} ({:?})", e.index, e.claim_id, e.verdict)).collect();
        Ok(InspectSummary {
            origin: meta.origin,
            tree_size: entries.len() as u64,
            root_hash: root_hex,
            entries_valid,
            checkpoint_valid,
            latest_claims,
        })
    }
}
