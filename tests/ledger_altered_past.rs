//! Someone with the folder of the ledger, or with a receipt, alters what was signed and does it carefully.
#![cfg(feature = "ledger")]
use psefo::ledger::{
    schema::{ClaimReceipt, LedgerEntry},
    signing::{KeyPair, Pins, PqAlgorithm, verify_receipt, verify_receipt_with},
    store::{DirData, LedgerStore},
};
use std::{fs, path::PathBuf, process::Command};

const BOOK: &str = "book library
  written_in en

period y2026
  covers 2026
  name en \"2026\"

universe cities
  from \"loans\"
  key id
  label city
  size 2
  name en \"cities\"

measure loans
  from \"loans\"
  value loans
  unit \"loans\"
  during y2026
  name en \"loans\"

psefo towns

  claim towns.alfa
    loans of \"Alfa\" in cities
    is 10

  en
    Alfa lent {towns.alfa} books.

claim beta
  loans of \"Beta\" in cities
  is 30
";

struct Ledger(PathBuf);
impl Ledger {
    fn new(tag: &str, key: &KeyPair) -> Self {
        let l = Self(std::env::temp_dir().join(format!("psefo-past-{tag}-{}", std::process::id())));
        let _ = fs::remove_dir_all(&l.0);
        fs::create_dir_all(&l.0).unwrap();
        fs::write(
            l.0.join("loans.jsonl"),
            "{\"id\":1,\"city\":\"Alfa\",\"loans\":10}\n{\"id\":2,\"city\":\"Beta\",\"loans\":30}\n",
        )
        .unwrap();
        l.store().init("example.org/log").unwrap();
        l.commit(key).unwrap();
        l
    }
    fn store(&self) -> LedgerStore {
        LedgerStore::open(self.0.join("ledger"))
    }
    fn log(&self) -> PathBuf {
        self.0.join("ledger/ledger.jsonl")
    }
    fn commit(&self, key: &KeyPair) -> Result<(), String> {
        let data = DirData::from_dir(&self.0).unwrap();
        self.store().commit_book(vec![("book.psefo".into(), BOOK.into())], &data, key, "2026-12-26T00:00:00Z").map(|_| ())
    }
    /// Another result in the first entry, with its prints made again: the line alone has nothing wrong.
    fn forge(&self) {
        let mut all = self.store().load_entries().unwrap();
        let e = all[0].clone();
        let p = e.prints;
        all[0] =
            LedgerEntry::build(0, e.claim_id, e.verdict, "999", e.recorded_at, e.engine, p.written, p.claim, p.measures, p.data);
        self.write(&all)
    }
    fn write(&self, all: &[LedgerEntry]) {
        fs::write(self.log(), all.iter().map(|e| serde_json::to_string(e).unwrap() + "\n").collect::<String>()).unwrap()
    }
}
impl Drop for Ledger {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn key(n: u8) -> KeyPair {
    KeyPair::from_seed([n; 32])
}

#[test]
fn an_altered_past_is_never_signed() {
    let l = Ledger::new("forged", &key(7));
    l.commit(&key(7)).unwrap();
    let honest = fs::read_to_string(l.log()).unwrap();
    l.forge();
    let forged = fs::read_to_string(l.log()).unwrap();
    assert!(l.commit(&key(7)).unwrap_err().contains("not the one that was signed"));
    assert_eq!(fs::read_to_string(l.log()).unwrap(), forged, "a refused commit writes nothing");
    assert!(l.store().prove("beta").is_err());
    fs::write(l.log(), &honest).unwrap();
    l.commit(&key(7)).unwrap();
}

#[test]
fn entries_taken_out_or_never_signed_stop_the_commit() {
    let l = Ledger::new("sizes", &key(7));
    let all = l.store().load_entries().unwrap();
    l.write(&all[..1]);
    assert!(l.commit(&key(7)).unwrap_err().contains("1 entries, and 2 were signed"));
    l.write(&[]);
    assert!(l.commit(&key(7)).unwrap_err().contains("0 entries, and 2 were signed"));
    let mut more = all.clone();
    more.push(LedgerEntry { index: 2, ..all[1].clone() });
    l.write(&more);
    assert!(l.commit(&key(7)).unwrap_err().contains("3 entries, and 2 were signed"));
    l.write(&all);
    fs::remove_file(l.0.join("ledger/checkpoint.json")).unwrap();
    assert!(l.commit(&key(7)).unwrap_err().contains("no signature"));
}

#[test]
fn a_past_signed_by_another_key_is_not_taken_over() {
    let l = Ledger::new("thief", &key(9));
    assert!(l.commit(&key(7)).unwrap_err().contains("another key"));
    let hybrid = KeyPair::from_hybrid_seeds([7; 32], PqAlgorithm::MlDsa65, [1; 32]);
    let l = Ledger::new("weaker", &hybrid);
    assert!(l.commit(&key(7)).unwrap_err().contains("post-quantum"), "a ledger does not lose its second signature");
    l.commit(&hybrid).unwrap();
}

#[test]
fn the_second_signature_cannot_be_taken_out() {
    let hybrid = KeyPair::from_hybrid_seeds([7; 32], PqAlgorithm::MlDsa65, [1; 32]);
    let l = Ledger::new("stripped", &hybrid);
    let r = l.store().prove("beta").unwrap();
    let (ed, pq) = (hybrid.public_hex(), hybrid.pq_public_hex().unwrap());
    let both = Pins { public_key: Some(&ed), pq_public_key: Some(&pq) };
    let report = verify_receipt_with(&r, both).unwrap();
    assert!(report.pubkey_pinned && report.pq_pubkey_pinned && report.warnings.is_empty(), "{:?}", report.warnings);
    let strip = |mut r: ClaimReceipt| {
        (r.checkpoint.pq_algorithm, r.checkpoint.pq_public_key, r.checkpoint.pq_signature) = (None, None, None);
        r
    };
    let mut bare = strip(r.clone());
    assert!(verify_receipt(&bare, Some(&ed)).is_err());
    bare.checkpoint.schema = "psefo-checkpoint/1".into();
    assert!(verify_receipt(&bare, Some(&ed)).is_err(), "what is signed says its own version");
    // another second key, with a signature of its own
    let other = KeyPair::from_hybrid_seeds([8; 32], PqAlgorithm::MlDsa65, [2; 32]);
    let mut swapped = r.clone();
    let c = other.sign_checkpoint(r.checkpoint.origin.clone(), r.checkpoint.tree_size, &[0; 32], r.checkpoint.timestamp.clone());
    (swapped.checkpoint.pq_public_key, swapped.checkpoint.pq_signature) = (c.pq_public_key, c.pq_signature);
    assert!(verify_receipt(&swapped, Some(&ed)).is_err());
    // who can forge the first signature still does not have the second
    let forged = key(7).sign_checkpoint(r.checkpoint.origin.clone(), 2, &[0; 32], "2026-12-26T00:00:00Z");
    let forged = ClaimReceipt {
        checkpoint: psefo::ledger::schema::SignedCheckpoint { root_hash: r.checkpoint.root_hash.clone(), ..forged },
        ..r
    };
    assert!(verify_receipt_with(&forged, both).unwrap_err().contains("post-quantum"));
}

#[test]
fn a_receipt_of_before_is_still_read_and_says_what_it_lacks() {
    let old: ClaimReceipt = serde_json::from_str(include_str!("receipt_v1_hybrid.json")).unwrap();
    assert_eq!(old.checkpoint.schema, "psefo-checkpoint/1");
    let report = verify_receipt(&old, Some(&old.checkpoint.public_key)).unwrap();
    assert!(report.valid && report.warnings.len() == 1 && report.warnings[0].contains("taken out"), "{:?}", report.warnings);
}

#[test]
fn a_receipt_says_when_nobody_checked_whose_it_is() {
    let l = Ledger::new("whose", &key(9));
    let r = l.store().prove("beta").unwrap();
    let report = verify_receipt(&r, None).unwrap();
    assert!(!report.pubkey_pinned && report.warnings[0].contains("whose key"));
    assert!(verify_receipt(&r, Some(&key(9).public_hex())).unwrap().warnings.is_empty());
    let file = l.0.join("r.json");
    fs::write(&file, serde_json::to_string(&r).unwrap()).unwrap();
    let run = |more: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_psefo")).arg("ledger").arg("verify").arg(&file).args(more).output().unwrap();
        (o.status.code(), String::from_utf8_lossy(&o.stderr).into_owned())
    };
    let (code, why) = run(&[]);
    assert!(code == Some(2) && why.contains("--pubkey") && why.contains("--any-signer"), "{why}");
    assert_eq!(run(&["--any-signer"]).0, Some(0));
    assert_eq!(run(&["--pubkey", &key(9).public_hex()]).0, Some(0));
    assert_eq!(run(&["--pubkey", &key(7).public_hex()]).0, Some(2));
    assert_eq!(run(&["--pubkey"]).0, Some(2), "a flag without its value is not a check");
}

#[test]
fn a_claim_inside_a_passage_has_its_words_in_the_ledger() {
    let l = Ledger::new("written", &key(7));
    let all = l.store().load_entries().unwrap();
    assert_eq!(all.iter().map(|e| e.claim_id.as_str()).collect::<Vec<_>>(), ["towns.alfa", "beta"]);
    assert!(all.iter().all(|e| e.prints.written.is_some()));
}
