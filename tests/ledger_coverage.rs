//! Comprehensive coverage tests for `psefo-ledger`: hex decoding errors, Merkle boundary rejections,
//! Ed25519 checkpoint/receipt schema & weak-key rejections, store edge cases, and `psefo-ledger` CLI.
#![cfg(feature = "ledger")]
use psefo::Verdict;
use psefo::ledger::{
    encoding::{decode_hex, encode_hex},
    merkle::{consistency_proof, hash_leaf, inclusion_proof, merkle_root, verify_consistency, verify_inclusion},
    schema::{CHECKPOINT_SCHEMA, ClaimReceipt, LEDGER_SCHEMA, LedgerEntry, RECEIPT_SCHEMA, SignedCheckpoint},
    signing::{KeyPair, build_receipts, sign_receipt, verify_checkpoint, verify_receipt},
    store::{DirData, LedgerStore},
};
use serde_json::json;
use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn tmp_dir(tag: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("psefo-ledger-cov-{tag}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

const BOOK: &str = r#"book demo
  written_in en

period y2026
  covers 2026
  name en "2026"

universe items
  from "t"
  key id
  size 2
  name en "items"

measure pts
  from "t"
  value pts
  unit "points"
  during y2026
  name en "pts"

claim c.ok
  pts of id 1 is 10
"#;

#[test]
fn encoding_merkle_and_signing_error_paths() {
    // encoding.rs errors
    assert!(decode_hex("abc").is_err());
    assert!(decode_hex("zz").is_err());
    assert_eq!(decode_hex("0A1b").unwrap(), vec![0x0a, 0x1b]);

    // merkle.rs boundary rejections
    let l0 = hash_leaf(b"a");
    let l1 = hash_leaf(b"b");
    let root = merkle_root(&[l0, l1]);
    assert!(inclusion_proof(&[], 0).is_err());
    assert!(inclusion_proof(&[l0], 1).is_err());
    assert!(!verify_inclusion(&l0, 0, 0, &[], &root));
    assert!(!verify_inclusion(&l0, 2, 2, &[], &root));
    assert!(consistency_proof(&[l0, l1], 0).is_err());
    assert!(consistency_proof(&[l0, l1], 3).is_err());
    assert!(!verify_consistency(0, 2, &l0, &root, &[]));
    assert!(!verify_consistency(3, 2, &l0, &root, &[]));
    assert!(!verify_consistency(1, 2, &l0, &root, &[]));
    // Proof too long triggers sn == 0 guard in verify_consistency.
    assert!(!verify_consistency(1, 2, &l0, &root, &[l1, l0, l1]));

    // signing.rs: KeyPair mismatched public_key on disk.
    let dir = tmp_dir("bad_kp");
    let kp = KeyPair::generate().unwrap();
    let kp2 = KeyPair::generate().unwrap();
    let kp_path = dir.join("key.json");
    fs::write(&kp_path, json!({ "secret_key": kp.secret_hex(), "public_key": kp2.public_hex() }).to_string()).unwrap();
    assert!(KeyPair::load(&kp_path).is_err());

    // verify_checkpoint errors: wrong schema, bad timestamp, weak public key (all-zeros low-order point).
    let mut cp = kp.sign_checkpoint("origin", 1, &l0, "2026-01-01T00:00:00Z");
    let mut bad_schema_cp = cp.clone();
    bad_schema_cp.schema = "wrong/1".into();
    assert!(verify_checkpoint(&bad_schema_cp, None).is_err());
    let mut bad_ts_cp = cp.clone();
    bad_ts_cp.timestamp = "2026-01-01\nEvil".into();
    assert!(verify_checkpoint(&bad_ts_cp, None).is_err());
    cp.public_key = "00".repeat(32);
    assert!(verify_checkpoint(&cp, None).is_err());

    // build_receipts validation errors + verify_receipt schema errors + sign_receipt failure on tampered entry.
    assert!(build_receipts(vec![], "origin", "2026-01-01T00:00:00Z", None).is_err());
    let entry = LedgerEntry::build(
        0,
        "c.ok",
        Verdict::True,
        "10",
        "2026-01-01T00:00:00Z",
        "0.2.0",
        None,
        "a".repeat(64),
        "b".repeat(64),
        "c".repeat(64),
    );
    assert!(build_receipts(vec![entry.clone()], "bad\norigin", "2026-01-01T00:00:00Z", None).is_err());
    assert!(build_receipts(vec![entry.clone()], "origin", "   ", None).is_err());

    let (cp_ok, mut receipts) =
        build_receipts(vec![entry.clone()], "origin", "2026-01-01T00:00:00Z", Some(&kp.secret_hex())).unwrap();
    let mut r_bad_schema = receipts.pop().unwrap();
    r_bad_schema.schema = "wrong/1".into();
    assert!(verify_receipt(&r_bad_schema, None).is_err());
    r_bad_schema.schema = RECEIPT_SCHEMA.into();
    r_bad_schema.entry.schema = "wrong/1".into();
    assert!(verify_receipt(&r_bad_schema, None).is_err());
    r_bad_schema.entry.schema = LEDGER_SCHEMA.into();

    // Tampered entry prints passed into sign_receipt fails post-sign verification!
    let mut bad_entry = entry;
    bad_entry.prints.proof = "0".repeat(64);
    let unsigned = ClaimReceipt {
        schema: RECEIPT_SCHEMA.into(),
        entry: bad_entry,
        inclusion_proof: vec![],
        checkpoint: SignedCheckpoint {
            schema: CHECKPOINT_SCHEMA.into(),
            origin: "origin".into(),
            tree_size: 1,
            root_hash: encode_hex(&l0),
            timestamp: "2026-01-01T00:00:00Z".into(),
            public_key: String::new(),
            signature: String::new(),
            pq_algorithm: None,
            pq_public_key: None,
            pq_signature: None,
        },
    };
    assert!(sign_receipt(unsigned, &kp.secret_hex()).is_err());
    assert_eq!(cp_ok.tree_size, 1);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn store_and_cli_uncovered_paths() {
    let dir = tmp_dir("store_cli");
    let ledger_dir = dir.join("ledger");
    let data_dir = dir.join("data");
    fs::create_dir_all(&data_dir).unwrap();
    // Non-jsonl file + blank line in jsonl (covers DirData::load lines 62 & 71).
    fs::write(data_dir.join("notes.txt"), "ignored").unwrap();
    fs::write(data_dir.join("t.jsonl"), "{\"id\":1,\"pts\":10}\n\n{\"id\":2,\"pts\":20}\n").unwrap();
    let psefo_file = dir.join("book.psefo");
    fs::write(&psefo_file, BOOK).unwrap();
    let empty_psefo = dir.join("empty.psefo");
    fs::write(&empty_psefo, "period y2026\n  covers 2026\n  name en \"2026\"\n").unwrap();

    // Store before init: load_entries / load_checkpoint return empty / None.
    let store = LedgerStore::open(&ledger_dir);
    assert!(store.load_entries().unwrap().is_empty());
    assert!(store.load_checkpoint().unwrap().is_none());

    // Init + inspect on empty ledger (checkpoint is None -> entries.is_empty() == true).
    store.init("test-origin").unwrap();
    let v_empty = store.inspect().unwrap();
    assert!(v_empty.entries_valid && v_empty.checkpoint_valid);

    let dd = DirData::from_dir(&data_dir).unwrap();
    let kp = KeyPair::generate().unwrap();
    let book_texts = vec![("book.psefo".into(), BOOK.to_owned())];
    let empty_texts = vec![("empty.psefo".into(), "period y2026\n  covers 2026\n  name en \"2026\"\n".to_owned())];

    // Commit errors: bad timestamp, no claims.
    assert!(store.commit_book(book_texts.clone(), &dd, &kp, "bad\ntime").is_err());
    assert!(store.commit_book(empty_texts, &dd, &kp, "2026-01-01T00:00:00Z").is_err());

    // Commit valid claim, then fetch receipt by numeric index "0".
    let summary = store.commit_book(book_texts.clone(), &dd, &kp, "2026-01-01T00:00:00Z").unwrap();
    assert_eq!(summary.appended, 1);
    let rec_by_idx = store.prove("0").unwrap();
    assert_eq!(rec_by_idx.entry.claim_id, "c.ok");

    // Append blank line to log -> still reads cleanly; tamper entry -> inspect detects invalid entry.
    let log_path = ledger_dir.join("ledger.jsonl");
    let orig_log = fs::read_to_string(&log_path).unwrap();
    fs::write(&log_path, format!("{orig_log}\n\n")).unwrap();
    assert_eq!(store.load_entries().unwrap().len(), 1);

    // Corrupt entry proof -> inspect detects invalid entry.
    let tampered_log = orig_log.replace(&rec_by_idx.entry.prints.proof, &"0".repeat(64));
    fs::write(&log_path, &tampered_log).unwrap();
    let rep_bad = store.inspect().unwrap();
    assert!(!rep_bad.entries_valid);

    // CLI inspect/verify on tampered ledger returns exit code 1 (`Ok(false)`).
    let bin = env!("CARGO_BIN_EXE_psefo");
    let v_fail = Command::new(bin).arg("ledger").args(["inspect", "--ledger", ledger_dir.to_str().unwrap()]).output().unwrap();
    assert_eq!(v_fail.status.code(), Some(1));

    // Index discontinuity error on load_entries.
    let bad_idx_log = orig_log.replace("\"index\":0", "\"index\":5");
    fs::write(&log_path, bad_idx_log).unwrap();
    assert!(store.load_entries().is_err());

    // Restore log, corrupt checkpoint root -> prove rejects mismatch.
    fs::write(&log_path, &orig_log).unwrap();
    let cp_path = ledger_dir.join("checkpoint.json");
    let orig_cp = fs::read_to_string(&cp_path).unwrap();
    let bad_cp = orig_cp.replace(&rec_by_idx.checkpoint.root_hash, &"f".repeat(64));
    fs::write(&cp_path, bad_cp).unwrap();
    assert!(store.prove("0").is_err());

    // Corrupt meta origin with newline -> commit_book rejects bad origin.
    let meta_path = ledger_dir.join("meta.json");
    let orig_meta = fs::read_to_string(&meta_path).unwrap();
    fs::write(&meta_path, orig_meta.replace("test-origin", "bad\\norigin")).unwrap();
    assert!(store.commit_book(book_texts, &dd, &kp, "2026-01-02T00:00:00Z").is_err());

    // CLI paths: --help, unknown command (exit 2), commit without files (exit 2),
    // commit WITHOUT --at (exercises utc_now_iso), prove WITHOUT --out (prints JSON to stdout).
    let cli_help = Command::new(bin).arg("ledger").arg("--help").output().unwrap();
    assert!(cli_help.status.success());
    let cli_unk = Command::new(bin).arg("ledger").arg("bogus").output().unwrap();
    assert_eq!(cli_unk.status.code(), Some(2));
    let key_path = dir.join("cli_key.json");
    kp.save(&key_path).unwrap();
    let cli_nofiles = Command::new(bin)
        .arg("ledger")
        .args([
            "commit",
            "--ledger",
            ledger_dir.to_str().unwrap(),
            "--data",
            data_dir.to_str().unwrap(),
            "--key",
            key_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(cli_nofiles.status.code(), Some(2));

    let cli_ledger = dir.join("cli_ledger");
    assert!(
        Command::new(bin)
            .arg("ledger")
            .args(["init", "--dir", cli_ledger.to_str().unwrap(), "--origin", "cli-test"])
            .output()
            .unwrap()
            .status
            .success()
    );
    // Commit without --timestamp hits utc_now_iso!
    let c_now = Command::new(bin)
        .arg("ledger")
        .args([
            "commit",
            "--ledger",
            cli_ledger.to_str().unwrap(),
            "--data",
            data_dir.to_str().unwrap(),
            "--key",
            key_path.to_str().unwrap(),
            psefo_file.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(c_now.status.success(), "stderr: {}", String::from_utf8_lossy(&c_now.stderr));
    // Prove without --out prints pretty JSON to stdout!
    let r_stdout = Command::new(bin)
        .arg("ledger")
        .args(["prove", "--ledger", cli_ledger.to_str().unwrap(), "--claim", "c.ok"])
        .output()
        .unwrap();
    assert!(r_stdout.status.success(), "stderr: {}", String::from_utf8_lossy(&r_stdout.stderr));
    assert!(String::from_utf8_lossy(&r_stdout.stdout).contains("psefo-receipt/1"));

    let _ = fs::remove_dir_all(&dir);
}
