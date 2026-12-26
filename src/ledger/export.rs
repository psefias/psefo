//! Interoperable provenance exporters from `ClaimReceipt` (`psefo-receipt/1`)
//! to W3C PROV-DM (`PROV-JSON`), C2PA Content Credentials assertions, and Sigstore Rekor `hashedrekord`.
use crate::ledger::{
    encoding::{decode_hex_32, decode_hex_64, encode_base64, encode_hex},
    schema::ClaimReceipt,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// Export format supported by `psefo ledger export`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    ProvDm,
    C2pa,
    Sigstore,
}

impl ExportFormat {
    /// Parse CLI format flag (`prov-dm`, `c2pa`, `sigstore`).
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "prov" | "prov-dm" | "prov-json" => Ok(Self::ProvDm),
            "c2pa" => Ok(Self::C2pa),
            "sigstore" | "rekor" | "hashedrekord" => Ok(Self::Sigstore),
            other => Err(format!("unsupported export format \"{other}\" (expected prov-dm, c2pa, or sigstore)")),
        }
    }
}

/// Export a `ClaimReceipt` as a normative W3C PROV-DM `PROV-JSON` lineage graph.
pub fn to_prov_dm(receipt: &ClaimReceipt) -> Value {
    let cid = &receipt.entry.claim_id;
    let idx = receipt.entry.index;
    let data_id = format!("psefo:data:{cid}#{idx}");
    let claim_id = format!("psefo:claim:{cid}#{idx}");
    let verdict_id = format!("psefo:verdict:{cid}#{idx}");
    let check_id = format!("psefo:check:{cid}#{idx}");
    let agent_id = format!("psefo:publisher:{}", receipt.checkpoint.origin);

    let mut entity = serde_json::Map::new();
    entity.insert(
        data_id.clone(),
        json!({
            "prov:type": "psefo:FrozenDatasetSnapshot",
            "psefo:dataPrint": receipt.entry.prints.data,
        }),
    );
    entity.insert(
        claim_id.clone(),
        json!({
            "prov:type": "psefo:FormalClaim",
            "psefo:claimId": cid,
            "psefo:claimPrint": receipt.entry.prints.claim,
            "psefo:measuresPrint": receipt.entry.prints.measures,
        }),
    );
    entity.insert(
        verdict_id.clone(),
        json!({
            "prov:type": "psefo:VerificationReceipt",
            "psefo:schema": receipt.schema,
            "psefo:verdict": receipt.entry.verdict,
            "psefo:result": receipt.entry.result,
            "psefo:proofPrint": receipt.entry.prints.proof,
            "psefo:leafHash": receipt.entry.leaf_hash,
            "psefo:merkleRoot": receipt.checkpoint.root_hash,
            "psefo:treeSize": receipt.checkpoint.tree_size,
        }),
    );

    let mut was_derived_from = serde_json::Map::new();
    was_derived_from.insert(
        format!("psefo:deriv:claim:{cid}#{idx}"),
        json!({ "prov:generatedEntity": verdict_id, "prov:usedEntity": claim_id }),
    );
    was_derived_from.insert(
        format!("psefo:deriv:data:{cid}#{idx}"),
        json!({ "prov:generatedEntity": verdict_id, "prov:usedEntity": data_id }),
    );

    if let Some(written_print) = &receipt.entry.prints.written {
        let written_id = format!("psefo:written:{cid}#{idx}");
        entity.insert(
            written_id.clone(),
            json!({
                "prov:type": "psefo:PsefoPassage",
                "psefo:writtenPrint": written_print,
            }),
        );
        was_derived_from.insert(
            format!("psefo:deriv:written:{cid}#{idx}"),
            json!({ "prov:generatedEntity": verdict_id, "prov:usedEntity": written_id }),
        );
    }

    let mut activity = serde_json::Map::new();
    activity.insert(
        check_id.clone(),
        json!({
            "prov:type": "psefo:DeterministicCheck",
            "prov:startTime": receipt.entry.recorded_at,
            "prov:endTime": receipt.checkpoint.timestamp,
            "psefo:engine": receipt.entry.engine,
        }),
    );

    let mut agent = serde_json::Map::new();
    agent.insert(
        agent_id.clone(),
        json!({
            "prov:type": "prov:Organization",
            "psefo:origin": receipt.checkpoint.origin,
            "psefo:ed25519PublicKey": receipt.checkpoint.public_key,
        }),
    );

    let mut was_generated_by = serde_json::Map::new();
    was_generated_by.insert(format!("psefo:gen:{cid}#{idx}"), json!({ "prov:entity": verdict_id, "prov:activity": check_id }));

    let mut was_attributed_to = serde_json::Map::new();
    was_attributed_to.insert(format!("psefo:attr:{cid}#{idx}"), json!({ "prov:entity": verdict_id, "prov:agent": agent_id }));

    let mut was_associated_with = serde_json::Map::new();
    was_associated_with.insert(format!("psefo:assoc:{cid}#{idx}"), json!({ "prov:activity": check_id, "prov:agent": agent_id }));

    json!({
        "prefix": {
            "psefo": "https://psefo.psefia.com/ns#",
            "prov": "http://www.w3.org/ns/prov#"
        },
        "entity": Value::Object(entity),
        "activity": Value::Object(activity),
        "agent": Value::Object(agent),
        "wasGeneratedBy": Value::Object(was_generated_by),
        "wasDerivedFrom": Value::Object(was_derived_from),
        "wasAttributedTo": Value::Object(was_attributed_to),
        "wasAssociatedWith": Value::Object(was_associated_with)
    })
}

/// Export a `ClaimReceipt` as a C2PA Content Credentials custom assertion (`com.psefia.psefo.receipt.v1`),
/// optionally binding a target asset SHA-256 digest (e.g. a compiled PDF, EPUB, or HTML artifact).
pub fn to_c2pa_assertion(receipt: &ClaimReceipt, asset_sha256: Option<&str>) -> Result<Value, String> {
    let hard_binding = match asset_sha256 {
        Some(hex) => {
            let digest = decode_hex_32(hex)?;
            Some(json!({
                "label": "c2pa.hash.data",
                "alg": "sha256",
                "hash": encode_hex(&digest),
            }))
        }
        None => None,
    };

    let mut data = serde_json::Map::new();
    data.insert("schema".into(), json!("psefo-c2pa-assertion/1"));
    data.insert("claim_id".into(), json!(receipt.entry.claim_id));
    data.insert("verdict".into(), json!(receipt.entry.verdict));
    data.insert("result".into(), json!(receipt.entry.result));
    data.insert("proof_print".into(), json!(receipt.entry.prints.proof));
    data.insert("leaf_hash".into(), json!(receipt.entry.leaf_hash));
    if let Some(binding) = hard_binding {
        data.insert("asset_binding".into(), binding);
    }
    data.insert("receipt".into(), serde_json::to_value(receipt).map_err(|e| e.to_string())?);

    Ok(json!({
        "label": "com.psefia.psefo.receipt.v1",
        "data": Value::Object(data)
    }))
}

/// Export a `ClaimReceipt`'s signed checkpoint as a Sigstore Rekor `hashedrekord` (v0.0.1) entry payload
/// using an RFC 8410 Ed25519 SubjectPublicKeyInfo PEM public key.
pub fn to_sigstore_hashedrekord(receipt: &ClaimReceipt) -> Result<Value, String> {
    let pub_bytes = decode_hex_32(&receipt.checkpoint.public_key)?;
    let sig_bytes = decode_hex_64(&receipt.checkpoint.signature)?;

    // RFC 8410 Ed25519 SubjectPublicKeyInfo prefix: SEQUENCE (42) -> AlgorithmIdentifier (OID 1.3.101.112) -> BIT STRING (33 bytes, 0 unused)
    const ED25519_SPKI_PREFIX: [u8; 12] = [0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00];
    let mut spki_der = Vec::with_capacity(44);
    spki_der.extend_from_slice(&ED25519_SPKI_PREFIX);
    spki_der.extend_from_slice(&pub_bytes);

    let pem = format!("-----BEGIN PUBLIC KEY-----\n{}\n-----END PUBLIC KEY-----\n", encode_base64(&spki_der));
    let payload_digest = Sha256::digest(receipt.checkpoint.signing_payload().as_bytes());

    Ok(json!({
        "apiVersion": "0.0.1",
        "kind": "hashedrekord",
        "spec": {
            "data": {
                "hash": {
                    "algorithm": "sha256",
                    "value": encode_hex(&payload_digest)
                }
            },
            "signature": {
                "content": encode_base64(&sig_bytes),
                "publicKey": {
                    "content": encode_base64(pem.as_bytes())
                }
            }
        }
    }))
}

/// Dispatch receipt export across all supported external provenance formats.
pub fn export_receipt(receipt: &ClaimReceipt, format: ExportFormat, asset_sha256: Option<&str>) -> Result<Value, String> {
    match format {
        ExportFormat::ProvDm => Ok(to_prov_dm(receipt)),
        ExportFormat::C2pa => to_c2pa_assertion(receipt, asset_sha256),
        ExportFormat::Sigstore => to_sigstore_hashedrekord(receipt),
    }
}
