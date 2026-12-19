//! Exhaustive RFC 6962 Merkle proofs, Ed25519 signing, offline receipt verification,
//! tamper rejection, and end-to-end `psefo-ledger` CLI tests.
use psefo_ledger::{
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

    let bin = || Command::new(env!("CARGO_BIN_EXE_psefo-ledger"));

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
    let kf: psefo_ledger::signing::KeyFile = serde_json::from_str(&fs::read_to_string(&key_path).unwrap()).unwrap();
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
    assert!(psefo_ledger::signing::verify_checkpoint(&bad_cp, None).is_err());
    let mut upper_cp = kp.sign_checkpoint("psefia.com/sec", 1, &[0xABu8; 32], "2026-12-18T00:00:00Z");
    upper_cp.root_hash = upper_cp.root_hash.to_uppercase();
    assert!(psefo_ledger::signing::verify_checkpoint(&upper_cp, None).is_err());

    let _ = fs::remove_dir_all(&dir);
}
