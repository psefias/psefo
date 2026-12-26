//! Normative JSON data structures for the Psefo Claim Transparency Ledger:
//! - `psefo-ledger/1` (`LedgerEntry`)
//! - `psefo-checkpoint/1` and, with a post-quantum signature, `psefo-checkpoint/2` (`SignedCheckpoint`)
//! - `psefo-receipt/1` (`ClaimReceipt`)
use crate::ledger::{encoding::encode_hex, merkle::hash_leaf};
use crate::{Verdict, prints};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::fmt::Write;

pub const LEDGER_SCHEMA: &str = "psefo-ledger/1";
pub const CHECKPOINT_SCHEMA: &str = "psefo-checkpoint/1";
/// A checkpoint of two signatures: each covers the algorithm and the key of the second, so taking it out breaks the first.
pub const HYBRID_CHECKPOINT_SCHEMA: &str = "psefo-checkpoint/2";
pub const RECEIPT_SCHEMA: &str = "psefo-receipt/1";

/// Canonical cryptographic prints bound into every ledger leaf.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntryPrints {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub written: Option<String>,
    pub claim: String,
    pub measures: String,
    pub data: String,
    /// Combined proof print: `prints::proof(claim, measures, data, engine)`.
    pub proof: String,
}

/// One immutable append-only ledger leaf (`psefo-ledger/1`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerEntry {
    pub schema: String,
    pub index: u64,
    pub claim_id: String,
    pub verdict: Verdict,
    pub result: String,
    pub recorded_at: String,
    pub engine: String,
    pub prints: EntryPrints,
    /// RFC 6962 leaf hash: `SHA-256(0x00 || canonical_json(entry_core))`.
    pub leaf_hash: String,
}

impl LedgerEntry {
    /// Build a new `LedgerEntry` with deterministically computed `proof` print and RFC 6962 `leaf_hash`.
    #[allow(clippy::too_many_arguments)]
    pub fn build(
        index: u64,
        claim_id: impl Into<String>,
        verdict: Verdict,
        result: impl Into<String>,
        recorded_at: impl Into<String>,
        engine: impl Into<String>,
        written: Option<String>,
        claim_print: impl Into<String>,
        measures_print: impl Into<String>,
        data_print: impl Into<String>,
    ) -> Self {
        let claim_id = claim_id.into();
        let result = result.into();
        let recorded_at = recorded_at.into();
        let engine = engine.into();
        let claim = claim_print.into();
        let measures = measures_print.into();
        let data = data_print.into();
        let proof = prints::proof(&claim, &measures, &data, &engine);
        let prints = EntryPrints { written, claim, measures, data, proof };
        let mut entry = Self {
            schema: LEDGER_SCHEMA.to_owned(),
            index,
            claim_id,
            verdict,
            result,
            recorded_at,
            engine,
            prints,
            leaf_hash: String::new(),
        };
        entry.leaf_hash = encode_hex(&entry.compute_leaf_hash());
        entry
    }

    /// Canonical pre-image hashed into the RFC 6962 leaf (excludes `leaf_hash` itself).
    pub fn canonical_payload(&self) -> String {
        let mut prints_map: IndexMap<&str, serde_json::Value> = IndexMap::new();
        if let Some(w) = &self.prints.written {
            prints_map.insert("written", json!(w));
        }
        prints_map.insert("claim", json!(self.prints.claim));
        prints_map.insert("measures", json!(self.prints.measures));
        prints_map.insert("data", json!(self.prints.data));
        prints_map.insert("proof", json!(self.prints.proof));
        prints::canonical_json(&json!({
            "schema": self.schema,
            "index": self.index,
            "claim_id": self.claim_id,
            "verdict": self.verdict,
            "result": self.result,
            "recorded_at": self.recorded_at,
            "engine": self.engine,
            "prints": prints_map,
        }))
    }

    /// Recompute the RFC 6962 leaf hash `SHA-256(0x00 || canonical_payload)`.
    pub fn compute_leaf_hash(&self) -> [u8; 32] {
        hash_leaf(self.canonical_payload().as_bytes())
    }
}

/// Ed25519-signed (and optionally hybrid post-quantum ML-DSA-65 / SLH-DSA) Merkle Tree Head (`psefo-checkpoint/1`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedCheckpoint {
    pub schema: String,
    pub origin: String,
    pub tree_size: u64,
    pub root_hash: String,
    pub timestamp: String,
    /// Lowercase hex-encoded 32-byte Ed25519 verifying key.
    pub public_key: String,
    /// Lowercase hex-encoded 64-byte Ed25519 signature over `signing_payload()`.
    pub signature: String,
    /// Optional NIST post-quantum co-signature algorithm (`"ml-dsa-65"` or `"slh-dsa-sha2-128s"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pq_algorithm: Option<String>,
    /// Optional lowercase hex-encoded PQC verifying key (`ml-dsa-65` = 1952 B, `slh-dsa-sha2-128s` = 32 B).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pq_public_key: Option<String>,
    /// Optional lowercase hex-encoded PQC signature over `signing_payload()` (`ctx = b"psefo-checkpoint/1"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pq_signature: Option<String>,
}

impl SignedCheckpoint {
    /// Deterministic C2SP-style note payload signed by the publisher's Ed25519 key.
    pub fn signing_payload(&self) -> String {
        let mut out = format!("{}\n{}\n{}\n{}\n{}\n", self.schema, self.origin, self.tree_size, self.root_hash, self.timestamp);
        if self.schema == HYBRID_CHECKPOINT_SCHEMA {
            let said = |x: &Option<String>| x.clone().unwrap_or_default();
            let _ = write!(out, "{}\n{}\n", said(&self.pq_algorithm), said(&self.pq_public_key));
        }
        out
    }
}

/// Self-contained offline claim receipt (`psefo-receipt/1`) verifiable without any network or server.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClaimReceipt {
    pub schema: String,
    pub entry: LedgerEntry,
    pub checkpoint: SignedCheckpoint,
    /// Lowercase hex-encoded RFC 6962 inclusion proof hashes (leaf-to-root).
    pub inclusion_proof: Vec<String>,
}

/// Structured output returned when verifying a `ClaimReceipt` offline.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerifyReport {
    pub valid: bool,
    pub claim_id: String,
    pub verdict: Verdict,
    pub index: u64,
    pub tree_size: u64,
    pub origin: String,
    pub root_hash: String,
    pub public_key: String,
    pub proof_print_valid: bool,
    pub leaf_hash_valid: bool,
    pub inclusion_valid: bool,
    pub signature_valid: bool,
    pub pubkey_pinned: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pq_algorithm: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pq_signature_valid: Option<bool>,
    #[serde(default)]
    pub pq_pubkey_pinned: bool,
    /// What a valid receipt still does not prove.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}
