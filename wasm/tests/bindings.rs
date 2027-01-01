//! Unit & integration tests for all 13 `psefo-wasm` bindings (`tree`, `fmt`, `diagnose`, `check`,
//! `check_full`, `recheck`, `verify_receipt`, `put`, `day`, `schema`, `codes`, `read_tables`, `read_figures`, `day_in_full`,
//! `print_slot`).
use psefo::Verdict;
use psefo::ledger::{
    encoding::encode_hex,
    merkle::{inclusion_proof, merkle_root},
    schema::{ClaimReceipt, LedgerEntry, RECEIPT_SCHEMA},
    signing::KeyPair,
};
use serde_json::{Value, json};

const BOOK: &str = r#"book library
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

const CHAPTER: &str = r#"claim beta.share
  reading of "Beta" in cities
  is 62.0%
"#;

const LOANS_JSONL: &str = "{\"id\":1,\"city\":\"Alfa\",\"people\":1000,\"readers\":500}\n{\"id\":2,\"city\":\"Beta\",\"people\":1000,\"readers\":620}\n";

#[test]
fn wasm_all_thirteen_bindings_work() {
    let texts = json!({ "book.psefo": BOOK, "chapter.psefo": CHAPTER }).to_string();
    let tables = json!({ "loans": LOANS_JSONL }).to_string();

    // 1. tree (full & published)
    let tree_str = psefo_wasm::tree(&texts, false).unwrap();
    let tree_val: Value = serde_json::from_str(&tree_str).unwrap();
    assert_eq!(tree_val["numbers"]["beta.share"]["value"], json!(62));
    assert!(serde_json::from_str::<Value>(&psefo_wasm::tree(&texts, true).unwrap()).is_ok());

    // 2. fmt
    let fmt_val: Value = serde_json::from_str(&psefo_wasm::fmt(&texts).unwrap()).unwrap();
    let fmt_ch = fmt_val["chapter.psefo"].as_str().unwrap();
    assert!(fmt_ch.contains("claim beta.share") && fmt_ch.contains("62.0%"), "fmt_ch={fmt_ch}");

    // 3. diagnose (clean & E102 error)
    let diag_ok: Value = serde_json::from_str(&psefo_wasm::diagnose(&texts).unwrap()).unwrap();
    assert_eq!(diag_ok["ok"], true);
    let bad_texts = json!({
        "book.psefo": BOOK,
        "bad.psefo": "claim bad\n  \"Beta\" is 1st highest\n  of 2 cities\n  by reading\n"
    })
    .to_string();
    let diag_err: Value = serde_json::from_str(&psefo_wasm::diagnose(&bad_texts).unwrap()).unwrap();
    assert_eq!(diag_err["ok"], false);
    assert_eq!(diag_err["diagnostics"][0]["code"], "E102");

    // 4. check & 5. check_full
    let check_val: Value = serde_json::from_str(&psefo_wasm::check(&texts, &tables, None).unwrap()).unwrap();
    assert_eq!(check_val["beta.share"]["verdict"], "true");
    let full_val: Value = serde_json::from_str(&psefo_wasm::check_full(&texts, &tables, None).unwrap()).unwrap();
    assert_eq!(full_val["ok"], true);
    assert_eq!(full_val["prints"]["beta.share"]["claim"].as_str().unwrap().len(), 64);
    assert_eq!(full_val["prints"]["beta.share"]["proof"].as_str().unwrap().len(), 64);

    // 6. recheck
    let rec_val: Value = serde_json::from_str(&psefo_wasm::recheck(&texts, &tables, None).unwrap()).unwrap();
    assert_eq!(rec_val["clean"], true);
    assert_eq!(rec_val["recheck"]["beta.share"]["status"], "new");

    // 6b. seal + recheck -> same, and recheck_diff between two snapshots
    let sealed_val: Value =
        serde_json::from_str(&psefo_wasm::seal(&texts, &tables, "2026-12-18T00:00:00Z", None).unwrap()).unwrap();
    let sealed_texts = serde_json::to_string(&sealed_val["files"]).unwrap();
    let rec_same: Value = serde_json::from_str(&psefo_wasm::recheck(&sealed_texts, &tables, None).unwrap()).unwrap();
    assert_eq!(rec_same["recheck"]["beta.share"]["status"], "same");

    let tables_v2 =
        json!({ "loans": "{\"id\":1,\"city\":\"Alfa\",\"people\":1000,\"readers\":500}\n{\"id\":2,\"city\":\"Beta\",\"people\":1000,\"readers\":400}\n" })
            .to_string();
    let diff_val: Value =
        serde_json::from_str(&psefo_wasm::recheck_diff(&texts, Some(tables.clone()), &texts, &tables_v2, None, None).unwrap())
            .unwrap();
    assert_eq!(diff_val["clean"], false);
    assert_eq!(diff_val["recheck"]["beta.share"]["status"], "broken");

    // 6c. build_receipts (signed & unsigned), sign_receipt, derive_pubkey
    let sk = "11".repeat(32);
    let pk = psefo_wasm::derive_pubkey(&sk).unwrap();
    let built: Value = serde_json::from_str(
        &psefo_wasm::build_receipts(&texts, &tables, "baufaker.dev", "2026-12-18T00:00:00Z", Some(sk.clone()), None).unwrap(),
    )
    .unwrap();
    assert_eq!(built["signed"], true);
    let r_built = serde_json::to_string(&built["receipts"]["beta.share"]).unwrap();
    let ver_built: Value = serde_json::from_str(&psefo_wasm::verify_receipt(&r_built, Some(pk.clone())).unwrap()).unwrap();
    assert_eq!(ver_built["valid"], true);

    let unsigned: Value = serde_json::from_str(
        &psefo_wasm::build_receipts(&texts, &tables, "baufaker.dev", "2026-12-18T00:00:00Z", None, None).unwrap(),
    )
    .unwrap();
    assert_eq!(unsigned["signed"], false);
    let signed_after =
        psefo_wasm::sign_receipt(&serde_json::to_string(&unsigned["receipts"]["beta.share"]).unwrap(), &sk).unwrap();
    let ver_after: Value = serde_json::from_str(&psefo_wasm::verify_receipt(&signed_after, Some(pk)).unwrap()).unwrap();
    assert_eq!(ver_after["valid"], true);

    // 7. verify_receipt (offline RFC 6962 + Ed25519)
    let kp = KeyPair::from_seed([11u8; 32]);
    let entry = LedgerEntry::build(
        0,
        "beta.share",
        Verdict::True,
        "62%",
        "2026-12-18T00:00:00Z",
        "psefo 0.1.0",
        None,
        full_val["prints"]["beta.share"]["claim"].as_str().unwrap(),
        full_val["prints"]["beta.share"]["measures"].as_str().unwrap(),
        full_val["prints"]["beta.share"]["data"].as_str().unwrap(),
    );
    let leaves = vec![entry.compute_leaf_hash()];
    let root = merkle_root(&leaves);
    let cp = kp.sign_checkpoint("psefo.psefia.com/log", 1, &root, "2026-12-18T00:00:00Z");
    let proof = inclusion_proof(&leaves, 0).unwrap();
    let receipt = ClaimReceipt {
        schema: RECEIPT_SCHEMA.to_owned(),
        entry,
        checkpoint: cp,
        inclusion_proof: proof.iter().map(|h| encode_hex(h)).collect(),
    };
    let r_json = serde_json::to_string(&receipt).unwrap();
    let ver_val: Value = serde_json::from_str(&psefo_wasm::verify_receipt(&r_json, Some(kp.public_hex())).unwrap()).unwrap();
    assert_eq!(ver_val["valid"], true);
    // Tampered receipt fails
    let mut tampered = receipt;
    tampered.entry.result = "forged".into();
    assert!(psefo_wasm::verify_receipt(&serde_json::to_string(&tampered).unwrap(), None).is_err());

    // 8. put
    let put_val: Value =
        serde_json::from_str(&psefo_wasm::put(&texts, &json!({ "beta.share": null }).to_string()).unwrap()).unwrap();
    assert!(put_val.is_object());

    // 9. day
    assert_eq!(psefo_wasm::day("2026-11-18", "en").unwrap(), "Nov. 18, 2026");
    assert_eq!(psefo_wasm::day("2026-11-18", "pt").unwrap(), "18/11/2026");
    assert!(psefo_wasm::day("2026-02-30", "en").is_err());

    // 10. schema & 11. codes
    assert!(serde_json::from_str::<Value>(&psefo_wasm::schema()).unwrap().get("$schema").is_some());
    assert_eq!(serde_json::from_str::<Value>(&psefo_wasm::codes()).unwrap().as_object().unwrap().len(), 44);

    // print_slot
    let entry = r#"{"kind":"number","value":1200000000,"decimals":0}"#;
    assert_eq!(psefo_wasm::print_slot(entry, "in_billions", "es").unwrap(), "1.2 mil millones");
    assert!(psefo_wasm::print_slot(entry, "abs", "es").unwrap_err().starts_with("E210"));

    // 13. day_in_full
    assert_eq!(psefo_wasm::day_in_full("2026-11-18", "pt").unwrap(), "18 de novembro de 2026");

    // 12. read_tables
    let table = "psefo loans\n\n  table of all cities\n    en \"Readers\"\n    words city en \"City\"\n    column reading decimals 1 en \"Share\"\n";
    let with_table = json!({ "book.psefo": BOOK, "table.psefo": table }).to_string();
    let read: Value = serde_json::from_str(&psefo_wasm::read_tables(&with_table, &tables).unwrap()).unwrap();
    assert_eq!(read["loans"][0][1]["cells"], json!([{ "words": "Beta" }, { "number": "62.0" }]));

    // 14. read_figures
    let figure = "psefo loans\n\n  figure shows reading by city\n    en \"Readers\"\n    words city en \"City\"\n";
    let with_figure = json!({ "book.psefo": BOOK, "figure.psefo": figure }).to_string();
    let read: Value = serde_json::from_str(&psefo_wasm::read_figures(&with_figure, &tables).unwrap()).unwrap();
    assert_eq!(read["loans"][0][1], json!({ "by": "Beta", "value": { "number": "62" } }));

    // 15. read_dossiers
    let dossier = "psefo profiles\n\n  dossier of all cities order by reading desc\n    en \"City profiles\"\n    words city en \"City\"\n    field reading decimals 1 en \"Share\"\n";
    let with_dossier = json!({ "book.psefo": BOOK, "dossier.psefo": dossier }).to_string();
    let read: Value = serde_json::from_str(&psefo_wasm::read_dossiers(&with_dossier, &tables).unwrap()).unwrap();
    assert_eq!(read["profiles"][0][0]["key"], "2");
    assert_eq!(read["profiles"][0][0]["name"], "Beta");
    assert_eq!(read["profiles"][0][0]["fields"], json!([{ "words": "Beta" }, { "number": "62.0" }]));

    // Error paths
    assert!(psefo_wasm::tree("not-json", false).is_err());
    assert!(psefo_wasm::check(&texts, "{bad", None).is_err());

    // 2-pass diagnose works even when chapter precedes vocabulary file
    let reversed = json!({ "chapter.psefo": CHAPTER, "book.psefo": BOOK }).to_string();
    let rev_diag: Value = serde_json::from_str(&psefo_wasm::diagnose(&reversed).unwrap()).unwrap();
    assert_eq!(rev_diag["ok"], true, "rev_diag={rev_diag}");
}

#[test]
fn wasm_documentary_claims_and_recheck_diff_without_old_tables() {
    let doc_text = "Exact verified clause inside archived filing.";
    let doc_sha = psefo::prints::sha256(doc_text.as_bytes());
    let claim_src = format!("claim q.doc\n  quote \"Exact verified clause\" in \"filing\" text_sha256 \"{doc_sha}\"\n");
    let texts = json!({ "doc.psefo": claim_src }).to_string();
    let tables = json!({}).to_string();
    let docs = json!({ "filing": doc_text }).to_string();

    let full: Value = serde_json::from_str(&psefo_wasm::check_full(&texts, &tables, Some(docs.clone())).unwrap()).unwrap();
    assert_eq!(full["verdicts"]["q.doc"]["verdict"], "true");
    assert!(full["prints"]["q.doc"]["proof"].is_string());

    // recheck_diff with old_tables = None (uses old book's recorded state) and new documentary store.
    let diff: Value =
        serde_json::from_str(&psefo_wasm::recheck_diff(&texts, None, &texts, &tables, None, Some(docs)).unwrap()).unwrap();
    assert_eq!(diff["clean"], true);
    assert_eq!(diff["recheck"]["q.doc"]["status"], "new");
}

#[test]
fn wasm_hybrid_pqc_and_provenance_exporters() {
    let texts = json!({ "book.psefo": BOOK, "chapter.psefo": CHAPTER }).to_string();
    let tables = json!({ "loans": LOANS_JSONL }).to_string();
    let sk = "44".repeat(32);

    for (algo, expected_len) in [("ml-dsa-65", 3309 * 2), ("slh-dsa-sha2-128s", 7856 * 2)] {
        let built: Value = serde_json::from_str(
            &psefo_wasm::build_receipts_hybrid(
                &texts,
                &tables,
                "psefia.com/wasm-pqc",
                "2026-12-21T09:00:00Z",
                Some(sk.clone()),
                Some(algo.into()),
                None,
                None,
            )
            .unwrap(),
        )
        .unwrap();
        let receipt_str = serde_json::to_string(&built["receipts"]["beta.share"]).unwrap();
        let rep: Value = serde_json::from_str(&psefo_wasm::verify_receipt(&receipt_str, None).unwrap()).unwrap();
        assert_eq!(rep["valid"], true);
        assert_eq!(rep["pq_algorithm"], algo);
        assert_eq!(rep["pq_signature_valid"], true);
        assert_eq!(built["checkpoint"]["pq_signature"].as_str().unwrap().len(), expected_len);
    }

    // Build unsigned -> hybrid sign -> export PROV-DM, C2PA, Sigstore
    let unsigned: Value = serde_json::from_str(
        &psefo_wasm::build_receipts(&texts, &tables, "psefia.com/wasm-pqc", "2026-12-21T09:00:00Z", None, None).unwrap(),
    )
    .unwrap();
    let u_str = serde_json::to_string(&unsigned["receipts"]["beta.share"]).unwrap();
    let h_str = psefo_wasm::sign_receipt_hybrid(&u_str, &sk, Some("ml-dsa-65".into()), None).unwrap();
    let prov: Value = serde_json::from_str(&psefo_wasm::export_receipt(&h_str, "prov-dm", None).unwrap()).unwrap();
    assert_eq!(prov["prefix"]["prov"], "http://www.w3.org/ns/prov#");
    let c2pa: Value = serde_json::from_str(&psefo_wasm::export_receipt(&h_str, "c2pa", Some("b".repeat(64))).unwrap()).unwrap();
    assert_eq!(c2pa["label"], "com.psefia.psefo.receipt.v1");
    let sigstore: Value = serde_json::from_str(&psefo_wasm::export_receipt(&h_str, "sigstore", None).unwrap()).unwrap();
    assert_eq!(sigstore["kind"], "hashedrekord");
}

#[test]
fn wasm_multi_source_belnap_four_and_join_plus() {
    let vocab = r#"period p
  covers 2026
  name en "2026"

universe cities
  from "c"
  join "s" on st = code prefix "st_"
  key id
  label st_name
  size 1
  name en "cities"

measure base_v
  from "c"
  value v
  unit "pts"
  during p
  rounded 1
  name en "v"

measure double_v
  is base_v + base_v
  unit "pts"
  name en "double"
"#;
    let claims = "claim c1\n  double_v of \"Salvador\" in cities is equal_to double_v of \"Salvador\" in cities\n\nclaim c2\n  base_v of \"Salvador\" in cities is 10\n";
    let texts = json!({ "v.psefo": vocab, "c.psefo": claims }).to_string();
    let s1 = json!({
        "c": "{\"id\":1,\"st\":\"BA\",\"v\":10.0}\n",
        "s": "{\"code\":\"BA\",\"name\":\"Salvador\"}\n"
    })
    .to_string();
    let s2 = json!({
        "c": "{\"id\":1,\"st\":\"BA\",\"v\":25.0}\n",
        "s": "{\"code\":\"BA\",\"name\":\"Salvador\"}\n"
    })
    .to_string();
    let res: Value =
        serde_json::from_str(&psefo_wasm::check_multi_source(&texts, &json!({ "ibge": s1, "tse": s2 }).to_string()).unwrap())
            .unwrap();
    assert_eq!(res["ok"], false);
    assert_eq!(res["verdicts"]["c1"]["verdict4"], "true");
    assert_eq!(res["verdicts"]["c2"]["verdict4"], "both");
    assert_eq!(res["summary"]["both"], 1);
    assert!(psefo_wasm::check_multi_source(&texts, "{}").is_err());
}
