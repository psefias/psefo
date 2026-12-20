//! Ed25519 key management, checkpoint signing, and complete offline receipt verification.
use crate::{
    encoding::{decode_hex_32, decode_hex_64, encode_hex},
    merkle::{Hash32, inclusion_proof, merkle_root, verify_inclusion},
    schema::{CHECKPOINT_SCHEMA, ClaimReceipt, LEDGER_SCHEMA, LedgerEntry, RECEIPT_SCHEMA, SignedCheckpoint, VerifyReport},
};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use psefo::prints;
use serde::{Deserialize, Serialize};
use std::{fmt, fs, io::Write, path::Path};

/// JSON-serializable Ed25519 publisher keypair.
#[derive(Clone, Serialize, Deserialize)]
pub struct KeyFile {
    pub algorithm: String,
    pub public_key: String,
    pub secret_key: String,
}

impl fmt::Debug for KeyFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KeyFile")
            .field("algorithm", &self.algorithm)
            .field("public_key", &self.public_key)
            .field("secret_key", &"<redacted>")
            .finish()
    }
}

/// In-memory Ed25519 signing keypair.
pub struct KeyPair {
    signing: SigningKey,
}

impl KeyPair {
    /// Generate a fresh Ed25519 keypair from OS cryptographic randomness (native targets).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn generate() -> Result<Self, String> {
        let mut seed = [0u8; 32];
        getrandom::getrandom(&mut seed).map_err(|e| format!("CSPRNG failed: {e}"))?;
        Ok(Self { signing: SigningKey::from_bytes(&seed) })
    }

    /// Construct a deterministic keypair from a 32-byte seed (useful for tests or HSM derivation).
    pub fn from_seed(seed: [u8; 32]) -> Self {
        Self { signing: SigningKey::from_bytes(&seed) }
    }

    /// Load a keypair from hex-encoded 32-byte secret key.
    pub fn from_secret_hex(hex: &str) -> Result<Self, String> {
        Ok(Self::from_seed(decode_hex_32(hex)?))
    }

    /// Load a `KeyFile` JSON from disk.
    pub fn load(path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let kf: KeyFile = serde_json::from_str(&raw).map_err(|e| format!("{}: {e}", path.display()))?;
        if kf.algorithm != "ed25519" {
            return Err(format!("{}: unsupported key algorithm {:?} (expected \"ed25519\")", path.display(), kf.algorithm));
        }
        let kp = Self::from_secret_hex(&kf.secret_key)?;
        if kp.public_hex() != kf.public_key.to_lowercase() {
            return Err(format!("{}: public_key does not match secret_key", path.display()));
        }
        Ok(kp)
    }

    /// Save this keypair as a `KeyFile` JSON on disk (with `0600` permissions on Unix).
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let kf = KeyFile { algorithm: "ed25519".to_owned(), public_key: self.public_hex(), secret_key: self.secret_hex() };
        let body = serde_json::to_string_pretty(&kf).map_err(|e| e.to_string())?;
        let payload = format!("{body}\n");
        #[cfg(unix)]
        {
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            let mut f = fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(path)
                .map_err(|e| format!("{}: {e}", path.display()))?;
            f.write_all(payload.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))?;
            fs::set_permissions(path, fs::Permissions::from_mode(0o600)).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        #[cfg(not(unix))]
        {
            let mut f = fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
            f.write_all(payload.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        Ok(())
    }

    pub fn public_hex(&self) -> String {
        encode_hex(self.signing.verifying_key().as_bytes())
    }

    pub fn secret_hex(&self) -> String {
        encode_hex(&self.signing.to_bytes())
    }

    /// Sign a Merkle root checkpoint and return a `SignedCheckpoint`.
    pub fn sign_checkpoint(
        &self,
        origin: impl Into<String>,
        tree_size: u64,
        root: &Hash32,
        timestamp: impl Into<String>,
    ) -> SignedCheckpoint {
        let mut cp = SignedCheckpoint {
            schema: CHECKPOINT_SCHEMA.to_owned(),
            origin: origin.into(),
            tree_size,
            root_hash: encode_hex(root),
            timestamp: timestamp.into(),
            public_key: self.public_hex(),
            signature: String::new(),
        };
        let sig = self.signing.sign(cp.signing_payload().as_bytes());
        cp.signature = encode_hex(&sig.to_bytes());
        cp
    }
}

/// Verify an Ed25519 signature over a `SignedCheckpoint` (optionally pinning an expected hex public key).
pub fn verify_checkpoint(cp: &SignedCheckpoint, pinned_pubkey: Option<&str>) -> Result<(), String> {
    if cp.schema != CHECKPOINT_SCHEMA {
        return Err(format!("unexpected checkpoint schema: {:?} (expected {:?})", cp.schema, CHECKPOINT_SCHEMA));
    }
    if cp.origin.trim().is_empty() || cp.origin.contains('\n') || cp.origin.contains('\r') {
        return Err("invalid checkpoint origin: must be non-empty single-line text".into());
    }
    if cp.timestamp.trim().is_empty() || cp.timestamp.contains('\n') || cp.timestamp.contains('\r') {
        return Err("invalid checkpoint timestamp: must be non-empty single-line text".into());
    }
    let root_bytes = decode_hex_32(&cp.root_hash)?;
    if cp.root_hash != encode_hex(&root_bytes) {
        return Err("invalid checkpoint root_hash: must be canonical 64-char lowercase hex".into());
    }
    if let Some(expected) = pinned_pubkey
        && expected.trim().to_lowercase() != cp.public_key.trim().to_lowercase()
    {
        return Err(format!("checkpoint public_key {} does not match pinned key {}", cp.public_key, expected.trim()));
    }
    let pk_bytes = decode_hex_32(&cp.public_key)?;
    let vk = VerifyingKey::from_bytes(&pk_bytes).map_err(|e| format!("invalid Ed25519 public key: {e}"))?;
    if vk.is_weak() {
        return Err("weak Ed25519 public key rejected".into());
    }
    let sig_bytes = decode_hex_64(&cp.signature)?;
    let sig = Signature::from_bytes(&sig_bytes);
    vk.verify_strict(cp.signing_payload().as_bytes(), &sig).map_err(|_| "invalid Ed25519 checkpoint signature".to_owned())
}

/// Fully verify a self-contained offline `ClaimReceipt` (`psefo-receipt/1`).
///
/// Checks five cryptographic invariants:
/// 1. Schema tags (`psefo-receipt/1`, `psefo-ledger/1`, `psefo-checkpoint/1`).
/// 2. Combined `proof` print recomputes identically from `(claim, measures, data, engine)`.
/// 3. RFC 6962 `leaf_hash` recomputes identically from `SHA-256(0x00 || canonical_payload)`.
/// 4. RFC 6962 Merkle inclusion proof links `leaf_hash` at `entry.index` to `checkpoint.root_hash`.
/// 5. Ed25519 signature on `checkpoint` verifies (and matches `pinned_pubkey` if provided).
pub fn verify_receipt(receipt: &ClaimReceipt, pinned_pubkey: Option<&str>) -> Result<VerifyReport, String> {
    if receipt.schema != RECEIPT_SCHEMA {
        return Err(format!("unexpected receipt schema: {:?} (expected {:?})", receipt.schema, RECEIPT_SCHEMA));
    }
    if receipt.entry.schema != LEDGER_SCHEMA {
        return Err(format!("unexpected entry schema: {:?} (expected {:?})", receipt.entry.schema, LEDGER_SCHEMA));
    }

    // 1. Combined proof print check
    let expected_proof = prints::proof(
        &receipt.entry.prints.claim,
        &receipt.entry.prints.measures,
        &receipt.entry.prints.data,
        &receipt.entry.engine,
    );
    let proof_print_valid = expected_proof == receipt.entry.prints.proof;

    // 2. Leaf hash check
    let computed_leaf = receipt.entry.compute_leaf_hash();
    let stored_leaf = decode_hex_32(&receipt.entry.leaf_hash)?;
    let leaf_hash_valid = computed_leaf == stored_leaf;

    // 3. RFC 6962 Merkle inclusion proof check
    let expected_root = decode_hex_32(&receipt.checkpoint.root_hash)?;
    let proof_nodes: Vec<Hash32> = receipt.inclusion_proof.iter().map(|h| decode_hex_32(h)).collect::<Result<Vec<_>, _>>()?;
    let inclusion_valid = match (usize::try_from(receipt.entry.index), usize::try_from(receipt.checkpoint.tree_size)) {
        (Ok(idx), Ok(size)) => verify_inclusion(&computed_leaf, idx, size, &proof_nodes, &expected_root),
        _ => false,
    };

    // 4. Ed25519 checkpoint signature + optional pubkey pin
    let sig_res = verify_checkpoint(&receipt.checkpoint, pinned_pubkey);
    let signature_valid = sig_res.is_ok();
    let pubkey_pinned = pinned_pubkey.is_some();

    let valid = proof_print_valid && leaf_hash_valid && inclusion_valid && signature_valid;
    let report = VerifyReport {
        valid,
        claim_id: receipt.entry.claim_id.clone(),
        verdict: receipt.entry.verdict,
        index: receipt.entry.index,
        tree_size: receipt.checkpoint.tree_size,
        origin: receipt.checkpoint.origin.clone(),
        root_hash: receipt.checkpoint.root_hash.clone(),
        public_key: receipt.checkpoint.public_key.clone(),
        proof_print_valid,
        leaf_hash_valid,
        inclusion_valid,
        signature_valid,
        pubkey_pinned,
    };

    if !valid {
        let mut errs = Vec::new();
        if !proof_print_valid {
            errs.push("proof print mismatch");
        }
        if !leaf_hash_valid {
            errs.push("RFC 6962 leaf_hash mismatch");
        }
        if !inclusion_valid {
            errs.push("Merkle inclusion proof failed");
        }
        if let Err(e) = sig_res {
            return Err(format!("{}; {}", errs.join(", "), e).trim_start_matches("; ").to_owned());
        }
        return Err(errs.join(", "));
    }

    Ok(report)
}

/// Derive the canonical lowercase-hex Ed25519 public key from a 32-byte hex secret key.
pub fn derive_pubkey(secret_key_hex: &str) -> Result<String, String> {
    Ok(KeyPair::from_secret_hex(secret_key_hex)?.public_hex())
}

/// Build canonical RFC 6962 `psefo-receipt/1` receipts from a batch of `LedgerEntry` leaves.
///
/// When `secret_key_hex` is `Some`, the Merkle root checkpoint is signed with Ed25519 and every
/// returned receipt verifies offline via `verify_receipt`. When `None`, returns canonical unsigned
/// receipts (`public_key: ""`, `signature: ""`) ready for external/HSM signing via `sign_receipt`.
pub fn build_receipts(
    entries: Vec<LedgerEntry>,
    origin: &str,
    timestamp: &str,
    secret_key_hex: Option<&str>,
) -> Result<(SignedCheckpoint, Vec<ClaimReceipt>), String> {
    if entries.is_empty() {
        return Err("cannot build receipts for an empty entry list".into());
    }
    if origin.trim().is_empty() || origin.contains('\n') || origin.contains('\r') {
        return Err("invalid origin: must be non-empty single-line text".into());
    }
    if timestamp.trim().is_empty() || timestamp.contains('\n') || timestamp.contains('\r') {
        return Err("invalid timestamp: must be non-empty single-line text".into());
    }
    let leaves: Vec<Hash32> = entries.iter().map(LedgerEntry::compute_leaf_hash).collect();
    let root = merkle_root(&leaves);
    let tree_size = entries.len() as u64;
    let checkpoint = match secret_key_hex.map(str::trim).filter(|s| !s.is_empty()) {
        Some(sk) => KeyPair::from_secret_hex(sk)?.sign_checkpoint(origin, tree_size, &root, timestamp),
        None => SignedCheckpoint {
            schema: CHECKPOINT_SCHEMA.to_owned(),
            origin: origin.to_owned(),
            tree_size,
            root_hash: encode_hex(&root),
            timestamp: timestamp.to_owned(),
            public_key: String::new(),
            signature: String::new(),
        },
    };
    let mut receipts = Vec::with_capacity(entries.len());
    for (i, entry) in entries.into_iter().enumerate() {
        let proof = inclusion_proof(&leaves, i)?;
        receipts.push(ClaimReceipt {
            schema: RECEIPT_SCHEMA.to_owned(),
            entry,
            checkpoint: checkpoint.clone(),
            inclusion_proof: proof.iter().map(|h| encode_hex(h)).collect(),
        });
    }
    Ok((checkpoint, receipts))
}

/// Sign (or re-sign) a `ClaimReceipt`'s checkpoint with an Ed25519 secret key and verify all invariants.
pub fn sign_receipt(mut receipt: ClaimReceipt, secret_key_hex: &str) -> Result<ClaimReceipt, String> {
    let kp = KeyPair::from_secret_hex(secret_key_hex.trim())?;
    let root_bytes = decode_hex_32(&receipt.checkpoint.root_hash)?;
    receipt.checkpoint = kp.sign_checkpoint(
        receipt.checkpoint.origin.clone(),
        receipt.checkpoint.tree_size,
        &root_bytes,
        receipt.checkpoint.timestamp.clone(),
    );
    let report = verify_receipt(&receipt, Some(&kp.public_hex()))?;
    if !report.valid {
        return Err("signed receipt failed post-sign verification (check entry prints and inclusion proof)".into());
    }
    Ok(receipt)
}

#[cfg(test)]
mod tests {
    use super::*;
    use psefo::Verdict;

    #[test]
    fn build_and_sign_receipts_roundtrip_without_os_rng() {
        let sk = "11".repeat(32);
        let pk = derive_pubkey(&sk).unwrap();
        assert_eq!(pk.len(), 64);

        let e0 = LedgerEntry::build(
            0,
            "c.alpha",
            Verdict::True,
            "20",
            "2026-04-01T12:00:00Z",
            "psefo 0.2.0",
            None,
            "a".repeat(64),
            "b".repeat(64),
            "c".repeat(64),
        );
        let e1 = LedgerEntry::build(
            1,
            "c.beta",
            Verdict::True,
            "matched at offset 0",
            "2026-04-01T12:00:00Z",
            "psefo 0.2.0",
            None,
            "d".repeat(64),
            "e".repeat(64),
            "f".repeat(64),
        );

        // Signed batch
        let (_cp, signed) =
            build_receipts(vec![e0.clone(), e1.clone()], "baufaker.dev", "2026-04-01T12:00:00Z", Some(&sk)).unwrap();
        assert_eq!(signed.len(), 2);
        for r in &signed {
            let rep = verify_receipt(r, Some(&pk)).unwrap();
            assert!(rep.valid && rep.signature_valid && rep.inclusion_valid && rep.pubkey_pinned);
        }

        // Unsigned canonical batch -> sign_receipt afterwards
        let (ucp, unsigned) = build_receipts(vec![e0, e1], "baufaker.dev", "2026-04-01T12:00:00Z", None).unwrap();
        assert!(ucp.signature.is_empty());
        assert!(verify_receipt(&unsigned[0], None).is_err());
        let now_signed = sign_receipt(unsigned[0].clone(), &sk).unwrap();
        let rep = verify_receipt(&now_signed, Some(&pk)).unwrap();
        assert!(rep.valid);
    }
}
