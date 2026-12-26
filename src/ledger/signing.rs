//! Ed25519 and hybrid post-quantum (`ML-DSA-65` FIPS 204 / `SLH-DSA-SHA2-128s` FIPS 205)
//! key management, checkpoint signing, and complete offline receipt verification.
use crate::ledger::{
    encoding::{decode_hex, decode_hex_32, decode_hex_64, encode_hex},
    merkle::{Hash32, inclusion_proof, merkle_root, verify_inclusion},
    schema::{
        CHECKPOINT_SCHEMA, ClaimReceipt, HYBRID_CHECKPOINT_SCHEMA, LEDGER_SCHEMA, LedgerEntry, RECEIPT_SCHEMA, SignedCheckpoint,
        VerifyReport,
    },
};
use crate::prints;
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use fips204::{
    ml_dsa_65,
    traits::{KeyGen as Fips204KeyGen, SerDes as Fips204SerDes, Signer as Fips204Signer, Verifier as Fips204Verifier},
};
use fips205::{
    slh_dsa_sha2_128s,
    traits::{KeyGen as Fips205KeyGen, SerDes as Fips205SerDes, Signer as Fips205Signer, Verifier as Fips205Verifier},
};
use rand_core::{CryptoRng, RngCore};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fmt, fs, io::Write, path::Path};

const PQ_CONTEXT: &[u8] = b"psefo-checkpoint/1";

/// Supported NIST post-quantum co-signature algorithms for hybrid checkpoints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PqAlgorithm {
    /// Option A: NIST FIPS 204 ML-DSA-65 (Module-Lattice, fast ~3.3 KB signatures).
    MlDsa65,
    /// Option B: NIST FIPS 205 SLH-DSA-SHA2-128s (Stateless Hash-Based, ~7.8 KB signatures).
    SlhDsaSha2_128s,
}

impl PqAlgorithm {
    /// Parse algorithm selector (`ml-dsa-65`, `slh-dsa-sha2-128s`, `none`).
    pub fn parse(raw: &str) -> Result<Option<Self>, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "none" | "ed25519" => Ok(None),
            "ml-dsa-65" | "mldsa65" | "fips204" | "ed25519+ml-dsa-65" => Ok(Some(Self::MlDsa65)),
            "slh-dsa-sha2-128s" | "slh-dsa" | "slhdsa" | "fips205" | "ed25519+slh-dsa-sha2-128s" => {
                Ok(Some(Self::SlhDsaSha2_128s))
            }
            other => Err(format!("unsupported PQC algorithm {other:?} (expected ml-dsa-65, slh-dsa-sha2-128s, or none)")),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::MlDsa65 => "ml-dsa-65",
            Self::SlhDsaSha2_128s => "slh-dsa-sha2-128s",
        }
    }

    pub fn keyfile_algorithm(self) -> &'static str {
        match self {
            Self::MlDsa65 => "ed25519+ml-dsa-65",
            Self::SlhDsaSha2_128s => "ed25519+slh-dsa-sha2-128s",
        }
    }
}

/// Deterministic domain-separated CSPRNG adapter over SHA-256 so both FIPS 204 and FIPS 205
/// sign deterministically without OS RNG in `wasm32`/`no_std` contexts.
struct Sha256Rng {
    state: [u8; 32],
    counter: u64,
}

impl Sha256Rng {
    fn from_seed(domain: &[u8], seed: &[u8; 32], msg: &[u8]) -> Self {
        let mut h = Sha256::new();
        h.update(domain);
        h.update(seed);
        h.update(msg);
        Self { state: h.finalize().into(), counter: 0 }
    }
}

impl RngCore for Sha256Rng {
    fn next_u32(&mut self) -> u32 {
        let mut b = [0u8; 4];
        self.fill_bytes(&mut b);
        u32::from_le_bytes(b)
    }

    fn next_u64(&mut self) -> u64 {
        let mut b = [0u8; 8];
        self.fill_bytes(&mut b);
        u64::from_le_bytes(b)
    }

    fn fill_bytes(&mut self, dest: &mut [u8]) {
        for chunk in dest.chunks_mut(32) {
            let mut h = Sha256::new();
            h.update(self.state);
            h.update(self.counter.to_le_bytes());
            self.counter = self.counter.wrapping_add(1);
            let block: [u8; 32] = h.finalize().into();
            chunk.copy_from_slice(&block[..chunk.len()]);
        }
    }

    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), rand_core::Error> {
        self.fill_bytes(dest);
        Ok(())
    }
}

impl CryptoRng for Sha256Rng {}

fn derive_seed_32(domain: &[u8], seed: &[u8; 32]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(domain);
    h.update(seed);
    h.finalize().into()
}

fn derive_seed_16(domain: &[u8], seed: &[u8; 32]) -> [u8; 16] {
    let full = derive_seed_32(domain, seed);
    let mut out = [0u8; 16];
    out.copy_from_slice(&full[..16]);
    out
}

enum PqSigningKey {
    MlDsa65 { pk: Vec<u8>, sk: Box<ml_dsa_65::PrivateKey>, seed: [u8; 32] },
    SlhDsaSha2_128s { pk: Vec<u8>, sk: Box<slh_dsa_sha2_128s::PrivateKey>, seed: [u8; 32] },
}

impl PqSigningKey {
    fn from_seed(algo: PqAlgorithm, seed: [u8; 32]) -> Self {
        match algo {
            PqAlgorithm::MlDsa65 => {
                let xi = derive_seed_32(b"psefo-mldsa65-keygen-v1", &seed);
                let (pk, sk) = ml_dsa_65::KG::keygen_from_seed(&xi);
                Self::MlDsa65 { pk: pk.into_bytes().to_vec(), sk: Box::new(sk), seed }
            }
            PqAlgorithm::SlhDsaSha2_128s => {
                let sk_seed = derive_seed_16(b"psefo-slhdsa-sk-seed-v1", &seed);
                let sk_prf = derive_seed_16(b"psefo-slhdsa-sk-prf-v1", &seed);
                let pk_seed = derive_seed_16(b"psefo-slhdsa-pk-seed-v1", &seed);
                let (pk, sk) = slh_dsa_sha2_128s::KG::keygen_from_seed(&sk_seed, &sk_prf, &pk_seed);
                Self::SlhDsaSha2_128s { pk: pk.into_bytes().to_vec(), sk: Box::new(sk), seed }
            }
        }
    }

    fn algorithm(&self) -> PqAlgorithm {
        match self {
            Self::MlDsa65 { .. } => PqAlgorithm::MlDsa65,
            Self::SlhDsaSha2_128s { .. } => PqAlgorithm::SlhDsaSha2_128s,
        }
    }

    fn public_hex(&self) -> String {
        match self {
            Self::MlDsa65 { pk, .. } | Self::SlhDsaSha2_128s { pk, .. } => encode_hex(pk),
        }
    }

    fn seed_hex(&self) -> String {
        match self {
            Self::MlDsa65 { seed, .. } | Self::SlhDsaSha2_128s { seed, .. } => encode_hex(seed),
        }
    }

    fn sign(&self, msg: &[u8]) -> Result<String, String> {
        match self {
            Self::MlDsa65 { sk, seed, .. } => {
                let mut h = Sha256::new();
                h.update(b"psefo-mldsa65-sign-v1");
                h.update(seed);
                h.update(msg);
                let rnd: [u8; 32] = h.finalize().into();
                let sig = sk.try_sign_with_seed(&rnd, msg, PQ_CONTEXT).map_err(|e| format!("ML-DSA-65 sign failed: {e}"))?;
                Ok(encode_hex(&sig))
            }
            Self::SlhDsaSha2_128s { sk, seed, .. } => {
                let mut rng = Sha256Rng::from_seed(b"psefo-slhdsa-sign-v1", seed, msg);
                let sig =
                    sk.try_sign_with_rng(&mut rng, msg, PQ_CONTEXT, true).map_err(|e| format!("SLH-DSA sign failed: {e}"))?;
                Ok(encode_hex(&sig))
            }
        }
    }
}

/// JSON-serializable Ed25519 (and optional hybrid PQC) publisher keypair.
#[derive(Clone, Serialize, Deserialize)]
pub struct KeyFile {
    pub algorithm: String,
    pub public_key: String,
    pub secret_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pq_public_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pq_secret_seed: Option<String>,
}

impl fmt::Debug for KeyFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KeyFile")
            .field("algorithm", &self.algorithm)
            .field("public_key", &self.public_key)
            .field("secret_key", &"<redacted>")
            .field("pq_public_key", &self.pq_public_key)
            .field("pq_secret_seed", &self.pq_secret_seed.as_ref().map(|_| "<redacted>"))
            .finish()
    }
}

/// In-memory Ed25519 (and optional post-quantum FIPS 204/205) signing keypair.
pub struct KeyPair {
    signing: SigningKey,
    pq: Option<PqSigningKey>,
}

impl KeyPair {
    /// Generate a fresh classical Ed25519 keypair from OS cryptographic randomness (native targets).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn generate() -> Result<Self, String> {
        let mut seed = [0u8; 32];
        getrandom::getrandom(&mut seed).map_err(|e| format!("CSPRNG failed: {e}"))?;
        Ok(Self { signing: SigningKey::from_bytes(&seed), pq: None })
    }

    /// Generate a fresh hybrid Ed25519 + NIST PQC keypair (`ML-DSA-65` or `SLH-DSA-SHA2-128s`).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn generate_hybrid(algo: PqAlgorithm) -> Result<Self, String> {
        let mut ed_seed = [0u8; 32];
        let mut pq_seed = [0u8; 32];
        getrandom::getrandom(&mut ed_seed).map_err(|e| format!("CSPRNG failed: {e}"))?;
        getrandom::getrandom(&mut pq_seed).map_err(|e| format!("CSPRNG failed: {e}"))?;
        Ok(Self::from_hybrid_seeds(ed_seed, algo, pq_seed))
    }

    /// Construct a deterministic classical Ed25519 keypair from a 32-byte seed.
    pub fn from_seed(seed: [u8; 32]) -> Self {
        Self { signing: SigningKey::from_bytes(&seed), pq: None }
    }

    /// Construct a deterministic hybrid Ed25519 + PQC keypair from explicit 32-byte seeds.
    pub fn from_hybrid_seeds(ed_seed: [u8; 32], algo: PqAlgorithm, pq_seed: [u8; 32]) -> Self {
        Self { signing: SigningKey::from_bytes(&ed_seed), pq: Some(PqSigningKey::from_seed(algo, pq_seed)) }
    }

    /// Load a keypair from hex-encoded 32-byte Ed25519 secret key.
    pub fn from_secret_hex(hex: &str) -> Result<Self, String> {
        Ok(Self::from_seed(decode_hex_32(hex)?))
    }

    pub fn pq_algorithm(&self) -> Option<PqAlgorithm> {
        self.pq.as_ref().map(PqSigningKey::algorithm)
    }

    pub fn pq_public_hex(&self) -> Option<String> {
        self.pq.as_ref().map(PqSigningKey::public_hex)
    }

    /// Load a `KeyFile` JSON from disk (supports `"ed25519"`, `"ed25519+ml-dsa-65"`, `"ed25519+slh-dsa-sha2-128s"`).
    pub fn load(path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let kf: KeyFile = serde_json::from_str(&raw).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut kp = Self::from_secret_hex(&kf.secret_key)?;
        if kp.public_hex() != kf.public_key.to_lowercase() {
            return Err(format!("{}: public_key does not match secret_key", path.display()));
        }
        match PqAlgorithm::parse(&kf.algorithm)? {
            None => {}
            Some(algo) => {
                let seed_hex = kf.pq_secret_seed.as_deref().ok_or_else(|| {
                    format!("{}: hybrid key algorithm {:?} requires pq_secret_seed", path.display(), kf.algorithm)
                })?;
                let pq_seed = decode_hex_32(seed_hex)?;
                let pq = PqSigningKey::from_seed(algo, pq_seed);
                if let Some(expected_pq_pk) = &kf.pq_public_key
                    && pq.public_hex() != expected_pq_pk.to_lowercase()
                {
                    return Err(format!("{}: pq_public_key does not match pq_secret_seed", path.display()));
                }
                kp.pq = Some(pq);
            }
        }
        Ok(kp)
    }

    /// Save this keypair as a `KeyFile` JSON on disk (with `0600` permissions on Unix).
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let kf = KeyFile {
            algorithm: self.pq.as_ref().map_or_else(|| "ed25519".to_owned(), |p| p.algorithm().keyfile_algorithm().to_owned()),
            public_key: self.public_hex(),
            secret_key: self.secret_hex(),
            pq_public_key: self.pq.as_ref().map(PqSigningKey::public_hex),
            pq_secret_seed: self.pq.as_ref().map(PqSigningKey::seed_hex),
        };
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

    /// Sign a Merkle root checkpoint and return a `SignedCheckpoint` (plus PQC co-signature when hybrid).
    pub fn sign_checkpoint(
        &self,
        origin: impl Into<String>,
        tree_size: u64,
        root: &Hash32,
        timestamp: impl Into<String>,
    ) -> SignedCheckpoint {
        let mut cp = SignedCheckpoint {
            schema: if self.pq.is_some() { HYBRID_CHECKPOINT_SCHEMA } else { CHECKPOINT_SCHEMA }.to_owned(),
            origin: origin.into(),
            tree_size,
            root_hash: encode_hex(root),
            timestamp: timestamp.into(),
            public_key: self.public_hex(),
            signature: String::new(),
            pq_algorithm: self.pq.as_ref().map(|pq| pq.algorithm().as_str().to_owned()),
            pq_public_key: self.pq_public_hex(),
            pq_signature: None,
        };
        let payload = cp.signing_payload();
        let sig = self.signing.sign(payload.as_bytes());
        cp.signature = encode_hex(&sig.to_bytes());
        if let Some(pq) = &self.pq {
            cp.pq_signature = pq.sign(payload.as_bytes()).ok();
        }
        cp
    }
}

/// The keys a reader expects, learnt from the publisher and not from the receipt.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pins<'a> {
    pub public_key: Option<&'a str>,
    /// With it, a checkpoint without the post-quantum signature is refused, even one whose Ed25519 signature is right.
    pub pq_public_key: Option<&'a str>,
}
impl<'a> From<Option<&'a str>> for Pins<'a> {
    fn from(public_key: Option<&'a str>) -> Self {
        Self { public_key, pq_public_key: None }
    }
}

/// Verify an Ed25519 signature (and optional post-quantum FIPS 204/205 co-signature) over a `SignedCheckpoint`.
pub fn verify_checkpoint(cp: &SignedCheckpoint, pinned_pubkey: Option<&str>) -> Result<(), String> {
    verify_checkpoint_with(cp, pinned_pubkey.into())
}
/// As `verify_checkpoint`, with the post-quantum key pinned too.
pub fn verify_checkpoint_with(cp: &SignedCheckpoint, pins: Pins) -> Result<(), String> {
    if cp.schema != CHECKPOINT_SCHEMA && cp.schema != HYBRID_CHECKPOINT_SCHEMA {
        return Err(format!(
            "unexpected checkpoint schema: {:?} (expected {CHECKPOINT_SCHEMA:?} or {HYBRID_CHECKPOINT_SCHEMA:?})",
            cp.schema
        ));
    }
    if let Some(expected) = pins.pq_public_key
        && cp.pq_public_key.as_ref().is_none_or(|k| k.trim().to_lowercase() != expected.trim().to_lowercase())
    {
        return Err("the checkpoint has no signature of the pinned post-quantum key".into());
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
    if let Some(expected) = pins.public_key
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
    let payload = cp.signing_payload();
    vk.verify_strict(payload.as_bytes(), &sig).map_err(|_| "invalid Ed25519 checkpoint signature".to_owned())?;

    // Verify optional hybrid post-quantum signature; reject partial/half-stripped metadata.
    let any_pq = cp.schema == HYBRID_CHECKPOINT_SCHEMA
        || cp.pq_algorithm.is_some()
        || cp.pq_public_key.is_some()
        || cp.pq_signature.is_some();
    if any_pq {
        let algo_raw = cp.pq_algorithm.as_deref().ok_or("incomplete PQC metadata: missing pq_algorithm")?;
        let pk_hex = cp.pq_public_key.as_deref().ok_or("incomplete PQC metadata: missing pq_public_key")?;
        let sig_hex = cp.pq_signature.as_deref().ok_or("incomplete PQC metadata: missing pq_signature")?;
        let algo = PqAlgorithm::parse(algo_raw)?.ok_or("invalid pq_algorithm \"none\" in signed checkpoint")?;
        let pq_pk_raw = decode_hex(pk_hex)?;
        let pq_sig_raw = decode_hex(sig_hex)?;
        match algo {
            PqAlgorithm::MlDsa65 => {
                let pk_arr: [u8; ml_dsa_65::PK_LEN] = pq_pk_raw.try_into().map_err(|v: Vec<u8>| {
                    format!("expected {} bytes for ML-DSA-65 public key, got {}", ml_dsa_65::PK_LEN, v.len())
                })?;
                let sig_arr: [u8; ml_dsa_65::SIG_LEN] = pq_sig_raw.try_into().map_err(|v: Vec<u8>| {
                    format!("expected {} bytes for ML-DSA-65 signature, got {}", ml_dsa_65::SIG_LEN, v.len())
                })?;
                let pk = ml_dsa_65::PublicKey::try_from_bytes(pk_arr).map_err(|e| format!("invalid ML-DSA-65 key: {e}"))?;
                if !pk.verify(payload.as_bytes(), &sig_arr, PQ_CONTEXT) {
                    return Err("invalid ML-DSA-65 post-quantum checkpoint signature".into());
                }
            }
            PqAlgorithm::SlhDsaSha2_128s => {
                let pk_arr: [u8; slh_dsa_sha2_128s::PK_LEN] = pq_pk_raw.try_into().map_err(|v: Vec<u8>| {
                    format!("expected {} bytes for SLH-DSA public key, got {}", slh_dsa_sha2_128s::PK_LEN, v.len())
                })?;
                let sig_arr: [u8; slh_dsa_sha2_128s::SIG_LEN] = pq_sig_raw.try_into().map_err(|v: Vec<u8>| {
                    format!("expected {} bytes for SLH-DSA signature, got {}", slh_dsa_sha2_128s::SIG_LEN, v.len())
                })?;
                let pk = slh_dsa_sha2_128s::PublicKey::try_from_bytes(pk_arr).map_err(|e| format!("invalid SLH-DSA key: {e}"))?;
                if !pk.verify(payload.as_bytes(), &sig_arr, PQ_CONTEXT) {
                    return Err("invalid SLH-DSA post-quantum checkpoint signature".into());
                }
            }
        }
    }
    Ok(())
}

/// Fully verify a self-contained offline `ClaimReceipt` (`psefo-receipt/1`).
///
/// Checks five cryptographic invariants:
/// 1. Schema tags (`psefo-receipt/1`, `psefo-ledger/1`, `psefo-checkpoint/1` or `/2`).
/// 2. Combined `proof` print recomputes identically from `(claim, measures, data, engine)`.
/// 3. RFC 6962 `leaf_hash` recomputes identically from `SHA-256(0x00 || canonical_payload)`.
/// 4. RFC 6962 Merkle inclusion proof links `leaf_hash` at `entry.index` to `checkpoint.root_hash`.
/// 5. Ed25519 signature on `checkpoint` verifies (and matches `pinned_pubkey` if provided).
///
/// Without a pinned key a receipt is only whole: anyone can sign one with a key of their own, and `warnings` says so.
pub fn verify_receipt(receipt: &ClaimReceipt, pinned_pubkey: Option<&str>) -> Result<VerifyReport, String> {
    verify_receipt_with(receipt, pinned_pubkey.into())
}
/// As `verify_receipt`, with the post-quantum key pinned too.
pub fn verify_receipt_with(receipt: &ClaimReceipt, pins: Pins) -> Result<VerifyReport, String> {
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

    // 4. Ed25519 (+ optional PQC) checkpoint signature + optional pubkey pin
    let sig_res = verify_checkpoint_with(&receipt.checkpoint, pins);
    let signature_valid = sig_res.is_ok();
    let pubkey_pinned = pins.public_key.is_some();
    let pq_algorithm = receipt.checkpoint.pq_algorithm.clone();
    let pq_signature_valid = pq_algorithm.as_ref().map(|_| signature_valid);

    let mut warnings = vec![];
    if !pubkey_pinned {
        warnings.push("nobody checked whose key signed it: compare public_key with the one the publisher gives elsewhere".into())
    }
    if pq_algorithm.is_some() && receipt.checkpoint.schema == CHECKPOINT_SCHEMA && pins.pq_public_key.is_none() {
        warnings.push("a checkpoint of version 1: its post-quantum signature could be taken out and nothing would show it".into())
    }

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
        pq_algorithm,
        pq_signature_valid,
        pq_pubkey_pinned: pins.pq_public_key.is_some(),
        warnings,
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

/// Derive a classical or hybrid Ed25519 + NIST PQC `KeyPair` from a 32-byte Ed25519 secret key
/// and optional `pq_algorithm` (`"ml-dsa-65"` | `"slh-dsa-sha2-128s"`) + optional 32-byte `pq_seed_hex`.
pub fn resolve_signing_keypair(
    ed_secret_hex: &str,
    pq_algorithm: Option<&str>,
    pq_seed_hex: Option<&str>,
) -> Result<KeyPair, String> {
    let ed_seed = decode_hex_32(ed_secret_hex.trim())?;
    let algo_opt = match pq_algorithm.map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => PqAlgorithm::parse(raw)?,
        None => None,
    };
    match algo_opt {
        None => Ok(KeyPair::from_seed(ed_seed)),
        Some(algo) => {
            let pq_seed = match pq_seed_hex.map(str::trim).filter(|s| !s.is_empty()) {
                Some(h) => decode_hex_32(h)?,
                None => derive_seed_32(b"psefo-hybrid-pq-derived-v1", &ed_seed),
            };
            Ok(KeyPair::from_hybrid_seeds(ed_seed, algo, pq_seed))
        }
    }
}

/// Build canonical RFC 6962 `psefo-receipt/1` receipts from a batch of `LedgerEntry` leaves,
/// signed with an explicit `KeyPair` (classical Ed25519 or hybrid PQC) when supplied.
pub fn build_receipts_with_keypair(
    entries: Vec<LedgerEntry>,
    origin: &str,
    timestamp: &str,
    keypair: Option<&KeyPair>,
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
    let checkpoint = match keypair {
        Some(kp) => kp.sign_checkpoint(origin, tree_size, &root, timestamp),
        None => SignedCheckpoint {
            schema: CHECKPOINT_SCHEMA.to_owned(),
            origin: origin.to_owned(),
            tree_size,
            root_hash: encode_hex(&root),
            timestamp: timestamp.to_owned(),
            public_key: String::new(),
            signature: String::new(),
            pq_algorithm: None,
            pq_public_key: None,
            pq_signature: None,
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
    let kp = match secret_key_hex.map(str::trim).filter(|s| !s.is_empty()) {
        Some(sk) => Some(KeyPair::from_secret_hex(sk)?),
        None => None,
    };
    build_receipts_with_keypair(entries, origin, timestamp, kp.as_ref())
}

/// Sign (or re-sign) a `ClaimReceipt`'s checkpoint with a classical or hybrid PQC `KeyPair` and verify all invariants.
pub fn sign_receipt_with_keypair(mut receipt: ClaimReceipt, keypair: &KeyPair) -> Result<ClaimReceipt, String> {
    let root_bytes = decode_hex_32(&receipt.checkpoint.root_hash)?;
    receipt.checkpoint = keypair.sign_checkpoint(
        receipt.checkpoint.origin.clone(),
        receipt.checkpoint.tree_size,
        &root_bytes,
        receipt.checkpoint.timestamp.clone(),
    );
    let report = verify_receipt(&receipt, Some(&keypair.public_hex()))?;
    if !report.valid {
        return Err("signed receipt failed post-sign verification (check entry prints and inclusion proof)".into());
    }
    Ok(receipt)
}

/// Sign (or re-sign) a `ClaimReceipt`'s checkpoint with an Ed25519 secret key and verify all invariants.
pub fn sign_receipt(receipt: ClaimReceipt, secret_key_hex: &str) -> Result<ClaimReceipt, String> {
    let kp = KeyPair::from_secret_hex(secret_key_hex.trim())?;
    sign_receipt_with_keypair(receipt, &kp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Verdict;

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
