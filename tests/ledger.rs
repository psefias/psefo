//! Exhaustive RFC 6962 Merkle proofs, Ed25519 signing, offline receipt verification,
//! tamper rejection, and end-to-end `psefo-ledger` CLI tests.
#![cfg(feature = "ledger")]
use psefo::ledger::{
    merkle::{consistency_proof, hash_leaf, inclusion_proof, merkle_root, verify_consistency, verify_inclusion},
    schema::ClaimReceipt,
    signing::{KeyPair, verify_receipt},
    store::{DirData, LedgerStore},
};
use serde_json::Value;
use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn tmp_dir(tag: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("psefo-ledger-test-{tag}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

const BOOK_PSEFO: &str = r#"book library
  written_in en

period y2026
  covers 2026
  name en "2026"

universe cities
  from "loans"
  key id
  label city
  size 2
  name en "cities"

measure reading
  from "loans"
  ratio readers / people
  unit "%"
  base "people of the city"
  during y2026
  name en "people who borrowed a book"
"#;

const CHAPTER_1: &str = r#"claim beta.share
  reading of "Beta" in cities
  is 62.0%

claim beta.first
  "Beta" is 1st highest
  of 2 cities
  by reading
  without_ties
"#;

const CHAPTER_2: &str = r#"claim alfa.share
  reading of "Alfa" in cities
  is 50.0%
"#;

const LOANS_JSONL: &str = "{\"id\":1,\"city\":\"Alfa\",\"people\":1000,\"readers\":500}\n{\"id\":2,\"city\":\"Beta\",\"people\":1000,\"readers\":620}\n";

#[test]
fn rfc6962_merkle_inclusion_and_consistency_exhaustive() {
    // Verify inclusion proofs for every index across tree sizes 1..=33
    for n in 1..=33usize {
        let leaves: Vec<[u8; 32]> = (0..n).map(|i| hash_leaf(format!("leaf-{i}").as_bytes())).collect();
        let root = merkle_root(&leaves);
        for idx in 0..n {
            let proof = inclusion_proof(&leaves, idx).unwrap();
            assert!(verify_inclusion(&leaves[idx], idx, n, &proof, &root), "inclusion failed for n={n}, idx={idx}");
            // Mutated leaf must fail
            let bad_leaf = hash_leaf(b"tampered");
            assert!(!verify_inclusion(&bad_leaf, idx, n, &proof, &root));
            // Wrong index must fail when n > 1
            if n > 1 {
                assert!(!verify_inclusion(&leaves[idx], (idx + 1) % n, n, &proof, &root));
            }
        }
    }

    // Verify consistency proofs for every pair 1 <= m <= n <= 20
    let all_leaves: Vec<[u8; 32]> = (0..20usize).map(|i| hash_leaf(format!("entry-{i}").as_bytes())).collect();
    for n in 1..=20usize {
        let new_root = merkle_root(&all_leaves[..n]);
        for m in 1..=n {
            let old_root = merkle_root(&all_leaves[..m]);
            let proof = consistency_proof(&all_leaves[..n], m).unwrap();
            assert!(verify_consistency(m, n, &old_root, &new_root, &proof), "consistency failed for m={m}, n={n}");
            // Mutating old_root must fail consistency
            let mut bad_old = old_root;
            bad_old[0] ^= 0xff;
            assert!(!verify_consistency(m, n, &bad_old, &new_root, &proof));
        }
    }
}

#[test]
fn ledger_commit_prove_verify_and_tamper_detection() {
    let dir = tmp_dir("lib");
    let data_dir = dir.join("data");
    let ledger_dir = dir.join("ledger");
    fs::create_dir_all(&data_dir).unwrap();
    fs::write(data_dir.join("loans.jsonl"), LOANS_JSONL).unwrap();

    let data = DirData::from_dir(&data_dir).unwrap();
    let kp = KeyPair::from_seed([7u8; 32]);
    let store = LedgerStore::open(&ledger_dir);
    store.init("psefia.com/test-log").unwrap();

    // Commit 1 (2 claims)
    let c1 = store
        .commit_book(
            vec![("book.psefo".into(), BOOK_PSEFO.into()), ("ch1.psefo".into(), CHAPTER_1.into())],
            &data,
            &kp,
            "2026-12-18T00:00:00Z",
        )
        .unwrap();
    assert_eq!(c1.appended, 2);
    assert_eq!(c1.new_size, 2);

    // Commit 2 (1 more claim -> tree_size = 3, non-empty consistency proof)
    let c2 = store
        .commit_book(
            vec![("book.psefo".into(), BOOK_PSEFO.into()), ("ch2.psefo".into(), CHAPTER_2.into())],
            &data,
            &kp,
            "2026-12-18T01:00:00Z",
        )
        .unwrap();
    assert_eq!(c2.appended, 1);
    assert_eq!(c2.old_size, 2);
    assert_eq!(c2.new_size, 3);
    assert!(!c2.consistency_proof.is_empty());

    // Prove + offline verify with pinned pubkey
    let receipt = store.prove("beta.first").unwrap();
    let report = verify_receipt(&receipt, Some(&kp.public_hex())).unwrap();
    assert!(report.valid && report.pubkey_pinned);
    assert_eq!(report.tree_size, 3);

    // Tamper 1: wrong pinned pubkey
    let other_kp = KeyPair::from_seed([99u8; 32]);
    assert!(verify_receipt(&receipt, Some(&other_kp.public_hex())).is_err());

    // Tamper 2: mutate result text in receipt -> leaf hash + inclusion fail
    let mut bad_res = receipt.clone();
    bad_res.entry.result = "forged".into();
    assert!(verify_receipt(&bad_res, Some(&kp.public_hex())).is_err());

    // Tamper 3: mutate proof print -> proof print check fails
    let mut bad_proof = receipt.clone();
    bad_proof.entry.prints.proof = "0".repeat(64);
    assert!(verify_receipt(&bad_proof, Some(&kp.public_hex())).is_err());

    // Inspect whole store
    let insp = store.inspect().unwrap();
    assert!(insp.entries_valid && insp.checkpoint_valid);
    assert_eq!(insp.tree_size, 3);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cli_all_six_ledger_subcommands() {
    let dir = tmp_dir("cli");
    let data_dir = dir.join("data");
    let ledger_dir = dir.join("ledger");
    let key_path = dir.join("pub.key.json");
    let receipt_path = dir.join("beta.receipt.json");
    let book_path = dir.join("book.psefo");
    let ch_path = dir.join("ch1.psefo");

    fs::create_dir_all(&data_dir).unwrap();
    fs::write(data_dir.join("loans.jsonl"), LOANS_JSONL).unwrap();
    fs::write(&book_path, BOOK_PSEFO).unwrap();
    fs::write(&ch_path, CHAPTER_1).unwrap();

    let bin = || {
        let mut c = Command::new(env!("CARGO_BIN_EXE_psefo"));
        c.arg("ledger");
        c
    };

    // 1. keygen
    let kg = bin().args(["keygen", "--out", key_path.to_str().unwrap()]).output().unwrap();
    assert!(kg.status.success(), "stderr={}", String::from_utf8_lossy(&kg.stderr));
    let kg_v: Value = serde_json::from_slice(&kg.stdout).unwrap();
    let pubkey = kg_v["public_key"].as_str().unwrap().to_owned();

    // 2. init
    let init = bin().args(["init", "--dir", ledger_dir.to_str().unwrap(), "--origin", "psefia.com/cli-test"]).output().unwrap();
    assert!(init.status.success(), "stderr={}", String::from_utf8_lossy(&init.stderr));

    // 3. commit
    let commit = bin()
        .args([
            "commit",
            book_path.to_str().unwrap(),
            ch_path.to_str().unwrap(),
            "--data",
            data_dir.to_str().unwrap(),
            "--ledger",
            ledger_dir.to_str().unwrap(),
            "--key",
            key_path.to_str().unwrap(),
            "--timestamp",
            "2026-12-18T08:00:00Z",
        ])
        .output()
        .unwrap();
    assert!(commit.status.success(), "stderr={}", String::from_utf8_lossy(&commit.stderr));

    // 4. prove
    let prove = bin()
        .args([
            "prove",
            "--ledger",
            ledger_dir.to_str().unwrap(),
            "--claim",
            "beta.share",
            "--out",
            receipt_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(prove.status.success(), "stderr={}", String::from_utf8_lossy(&prove.stderr));
    let _: ClaimReceipt = serde_json::from_str(&fs::read_to_string(&receipt_path).unwrap()).unwrap();

    // 5. verify (with pinned --pubkey)
    let ver = bin().args(["verify", receipt_path.to_str().unwrap(), "--pubkey", &pubkey]).output().unwrap();
    assert!(ver.status.success(), "stderr={}", String::from_utf8_lossy(&ver.stderr));
    let ver_v: Value = serde_json::from_slice(&ver.stdout).unwrap();
    assert_eq!(ver_v["valid"], true);

    // 6. inspect
    let insp = bin().args(["inspect", "--ledger", ledger_dir.to_str().unwrap()]).output().unwrap();
    assert!(insp.status.success(), "stderr={}", String::from_utf8_lossy(&insp.stderr));
    let insp_v: Value = serde_json::from_slice(&insp.stdout).unwrap();
    assert_eq!(insp_v["entries_valid"], true);
    assert_eq!(insp_v["checkpoint_valid"], true);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn security_hardening_checkpoint_keyfile_and_reinit_guards() {
    let dir = tmp_dir("sec");
    let ledger_dir = dir.join("ledger");
    let key_path = dir.join("secret.key.json");

    let kp = KeyPair::from_seed([42u8; 32]);
    kp.save(&key_path).unwrap();

    // KeyFile Debug must redact secret_key
    let kf: psefo::ledger::signing::KeyFile = serde_json::from_str(&fs::read_to_string(&key_path).unwrap()).unwrap();
    assert!(!format!("{kf:?}").contains(&kf.secret_key));
    assert!(format!("{kf:?}").contains("<redacted>"));

    // Unix permissions must be 0600
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&key_path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }

    // Wrong algorithm rejected on load
    let bad_key = dir.join("bad.key.json");
    let mut bad_kf = kf;
    bad_kf.algorithm = "rsa".into();
    fs::write(&bad_key, serde_json::to_string(&bad_kf).unwrap()).unwrap();
    assert!(KeyPair::load(&bad_key).is_err());

    // Origin with newline or re-init rejected
    let store = LedgerStore::open(&ledger_dir);
    assert!(store.init("bad\norigin").is_err());
    store.init("psefia.com/sec").unwrap();
    assert!(store.init("psefia.com/overwrite").is_err());

    // Checkpoint with injected newline in origin/timestamp or non-canonical uppercase root_hash rejected
    let bad_cp = kp.sign_checkpoint("bad\norigin", 1, &[0u8; 32], "2026-12-18T00:00:00Z");
    assert!(psefo::ledger::signing::verify_checkpoint(&bad_cp, None).is_err());
    let mut upper_cp = kp.sign_checkpoint("psefia.com/sec", 1, &[0xABu8; 32], "2026-12-18T00:00:00Z");
    upper_cp.root_hash = upper_cp.root_hash.to_uppercase();
    assert!(psefo::ledger::signing::verify_checkpoint(&upper_cp, None).is_err());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn interoperable_prov_c2pa_and_sigstore_exports() {
    let dir = tmp_dir("export");
    let data_dir = dir.join("data");
    let ledger_dir = dir.join("ledger");
    let book_file = dir.join("book.psefo");
    let ch1_file = dir.join("ch1.psefo");
    let receipt_path = dir.join("receipt.json");
    fs::create_dir_all(&data_dir).unwrap();
    fs::write(data_dir.join("loans.jsonl"), LOANS_JSONL).unwrap();
    fs::write(&book_file, BOOK_PSEFO).unwrap();
    fs::write(&ch1_file, CHAPTER_1).unwrap();

    let kp = KeyPair::from_seed([9u8; 32]);
    let data = DirData::from_dir(&data_dir).unwrap();
    let store = LedgerStore::open(&ledger_dir);
    store.init("psefia.com/export-test").unwrap();
    store
        .commit_book(
            vec![(book_file.display().to_string(), BOOK_PSEFO.into()), (ch1_file.display().to_string(), CHAPTER_1.into())],
            &data,
            &kp,
            "2026-12-21T00:00:00Z",
        )
        .unwrap();

    let receipt = store.prove("beta.share").unwrap();
    fs::write(&receipt_path, serde_json::to_string_pretty(&receipt).unwrap()).unwrap();

    // 1. W3C PROV-DM (PROV-JSON)
    let prov = psefo::ledger::export::to_prov_dm(&receipt);
    assert_eq!(prov["prefix"]["prov"], "http://www.w3.org/ns/prov#");
    assert!(prov["entity"].as_object().unwrap().keys().any(|k| k.starts_with("psefo:verdict:beta.share")));
    assert!(prov["wasDerivedFrom"].as_object().unwrap().len() >= 2);
    assert_eq!(prov["wasAttributedTo"].as_object().unwrap().len(), 1);

    // 2. C2PA Content Credentials custom assertion with SHA-256 asset binding
    let asset_hex = "a".repeat(64);
    let c2pa = psefo::ledger::export::to_c2pa_assertion(&receipt, Some(&asset_hex)).unwrap();
    assert_eq!(c2pa["label"], "com.psefia.psefo.receipt.v1");
    assert_eq!(c2pa["data"]["asset_binding"]["alg"], "sha256");
    assert_eq!(c2pa["data"]["asset_binding"]["hash"], asset_hex);
    assert_eq!(c2pa["data"]["claim_id"], "beta.share");
    assert!(psefo::ledger::export::to_c2pa_assertion(&receipt, Some("bad")).is_err());

    // 3. Sigstore Rekor hashedrekord v0.0.1
    let sigstore = psefo::ledger::export::to_sigstore_hashedrekord(&receipt).unwrap();
    assert_eq!(sigstore["kind"], "hashedrekord");
    assert_eq!(sigstore["apiVersion"], "0.0.1");
    assert_eq!(sigstore["spec"]["data"]["hash"]["algorithm"], "sha256");
    assert_eq!(sigstore["spec"]["data"]["hash"]["value"].as_str().unwrap().len(), 64);
    assert!(!sigstore["spec"]["signature"]["content"].as_str().unwrap().is_empty());
    assert!(!sigstore["spec"]["signature"]["publicKey"]["content"].as_str().unwrap().is_empty());

    // 4. CLI `psefo-ledger export` end-to-end
    let out_prov = dir.join("prov.json");
    let exp = Command::new(env!("CARGO_BIN_EXE_psefo"))
        .arg("ledger")
        .args(["export", receipt_path.to_str().unwrap(), "--format", "prov-dm", "--out", out_prov.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(exp.status.success(), "stderr={}", String::from_utf8_lossy(&exp.stderr));
    let parsed_out: Value = serde_json::from_str(&fs::read_to_string(&out_prov).unwrap()).unwrap();
    assert_eq!(parsed_out["prefix"]["psefo"], "https://psefo.psefia.com/ns#");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn post_quantum_hybrid_ml_dsa_65_and_slh_dsa_signatures() {
    use psefo::ledger::signing::PqAlgorithm;

    for (tag, algo, expected_alg_str) in
        [("mldsa65", PqAlgorithm::MlDsa65, "ml-dsa-65"), ("slhdsa", PqAlgorithm::SlhDsaSha2_128s, "slh-dsa-sha2-128s")]
    {
        let dir = tmp_dir(&format!("pqc-{tag}"));
        let data_dir = dir.join("data");
        let ledger_dir = dir.join("ledger");
        let key_path = dir.join("hybrid.key.json");
        fs::create_dir_all(&data_dir).unwrap();
        fs::write(data_dir.join("loans.jsonl"), LOANS_JSONL).unwrap();

        let kp = KeyPair::from_hybrid_seeds([7u8; 32], algo, [13u8; 32]);
        kp.save(&key_path).unwrap();
        let loaded = KeyPair::load(&key_path).unwrap();
        assert_eq!(loaded.pq_algorithm(), Some(algo));

        // Redacts both classical and PQC secrets in Debug
        let kf: psefo::ledger::signing::KeyFile = serde_json::from_str(&fs::read_to_string(&key_path).unwrap()).unwrap();
        let dbg = format!("{kf:?}");
        assert!(!dbg.contains(&kf.secret_key));
        assert!(!dbg.contains(kf.pq_secret_seed.as_ref().unwrap()));

        let data = DirData::from_dir(&data_dir).unwrap();
        let store = LedgerStore::open(&ledger_dir);
        store.init(&format!("psefia.com/pqc-{tag}")).unwrap();
        store
            .commit_book(
                vec![("book.psefo".into(), BOOK_PSEFO.into()), ("ch1.psefo".into(), CHAPTER_1.into())],
                &data,
                &loaded,
                "2026-12-21T08:00:00Z",
            )
            .unwrap();

        let receipt = store.prove("beta.first").unwrap();
        assert_eq!(receipt.checkpoint.pq_algorithm.as_deref(), Some(expected_alg_str));
        let rep = verify_receipt(&receipt, Some(&loaded.public_hex())).unwrap();
        assert!(rep.valid && rep.signature_valid && rep.pq_signature_valid == Some(true));

        // Tampering ONLY the PQC signature must fail verification even when Ed25519 is intact!
        let mut tampered_sig = receipt.clone();
        let mut bytes = tampered_sig.checkpoint.pq_signature.clone().unwrap();
        bytes.replace_range(0..2, if bytes.starts_with("ff") { "00" } else { "ff" });
        tampered_sig.checkpoint.pq_signature = Some(bytes);
        assert!(verify_receipt(&tampered_sig, None).is_err());

        // Partial PQC downgrade stripping (algorithm without signature) must fail verification!
        let mut stripped = receipt.clone();
        stripped.checkpoint.pq_signature = None;
        assert!(verify_receipt(&stripped, None).is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    // CLI `keygen` supports `--pq slh-dsa-sha2-128s` and defaults to `ml-dsa-65`
    let dir = tmp_dir("pqc-cli");
    let k1 = dir.join("default.key.json");
    let k2 = dir.join("slh.key.json");
    let out1 =
        Command::new(env!("CARGO_BIN_EXE_psefo")).arg("ledger").args(["keygen", "--out", k1.to_str().unwrap()]).output().unwrap();
    assert!(out1.status.success());
    let v1: Value = serde_json::from_slice(&out1.stdout).unwrap();
    assert_eq!(v1["algorithm"], "ed25519+ml-dsa-65");
    assert!(!v1["pq_public_key"].as_str().unwrap().is_empty());

    let out2 = Command::new(env!("CARGO_BIN_EXE_psefo"))
        .arg("ledger")
        .args(["keygen", "--out", k2.to_str().unwrap(), "--pq", "slh-dsa-sha2-128s"])
        .output()
        .unwrap();
    assert!(out2.status.success());
    let v2: Value = serde_json::from_slice(&out2.stdout).unwrap();
    assert_eq!(v2["algorithm"], "ed25519+slh-dsa-sha2-128s");
    assert_eq!(v2["pq_public_key"].as_str().unwrap().len(), 64);

    let _ = fs::remove_dir_all(&dir);
}
