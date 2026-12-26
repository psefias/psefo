//! `psefo-ledger`: CLI for Psefo's Cryptographic Claim Transparency Ledger.
use psefo_ledger::{
    export::{ExportFormat, export_receipt},
    schema::ClaimReceipt,
    signing::{KeyPair, Pins, PqAlgorithm, verify_receipt_with},
    store::{DirData, LedgerStore},
};
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
    time::{SystemTime, UNIX_EPOCH},
};

const HELP: &str = "psefo-ledger: cryptographic claim transparency ledger (RFC 6962 Merkle + Ed25519)

  psefo-ledger keygen --out KEY.json [--pq ml-dsa-65|slh-dsa-sha2-128s|none]
      Generate a new Ed25519 + hybrid post-quantum (FIPS 204 ML-DSA-65 by default, or FIPS 205 SLH-DSA) publisher keypair.
  psefo-ledger init --dir LEDGER_DIR --origin ORIGIN
      Initialize a new append-only ledger directory.
  psefo-ledger commit FILE.psefo... --data DATA_DIR --ledger LEDGER_DIR --key KEY.json [--timestamp UTC]
      Evaluate claims against frozen JSONL data, append entries, and sign a new Merkle checkpoint.
  psefo-ledger prove --ledger LEDGER_DIR --claim ID_OR_INDEX [--out RECEIPT.json]
      Generate a self-contained offline inclusion receipt (psefo-receipt/1).
  psefo-ledger verify RECEIPT.json --pubkey HEX [--pq-pubkey HEX]
      Verify a claim receipt offline (proof print + leaf hash + Merkle path + signatures) and that the publisher signed it.
      The keys come from the publisher, never from the receipt. --any-signer only checks that the receipt is whole.
  psefo-ledger inspect --ledger LEDGER_DIR
      Audit every entry, recompute the Merkle root, and verify the signed checkpoint.
  psefo-ledger export RECEIPT.json --format prov-dm|c2pa|sigstore [--asset-sha256 HEX] [--out FILE]
      Export an offline receipt to W3C PROV-DM (PROV-JSON), C2PA assertion, or Sigstore hashedrekord.";

fn flag_val(args: &[String], flag: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}

fn utc_now_iso() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    // Howard Hinnant civil_from_days
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let yr = if mo <= 2 { y + 1 } else { y };
    format!("{yr:04}-{mo:02}-{d:02}T{h:02}:{m:02}:{s:02}Z")
}

fn run(args: &[String]) -> Result<bool, String> {
    let cmd = args.first().map(String::as_str).unwrap_or_default();
    let rest = &args[1..];
    match cmd {
        "keygen" => {
            let out = flag_val(rest, "--out").ok_or("keygen requires --out KEY.json")?;
            let pq_raw = flag_val(rest, "--pq").unwrap_or_else(|| "ml-dsa-65".into());
            let kp = match PqAlgorithm::parse(&pq_raw)? {
                Some(algo) => KeyPair::generate_hybrid(algo)?,
                None => KeyPair::generate()?,
            };
            kp.save(Path::new(&out))?;
            println!(
                "{:#}",
                json!({
                    "saved": out,
                    "algorithm": kp.pq_algorithm().map_or("ed25519", PqAlgorithm::keyfile_algorithm),
                    "public_key": kp.public_hex(),
                    "pq_public_key": kp.pq_public_hex(),
                })
            );
            Ok(true)
        }
        "init" => {
            let dir = flag_val(rest, "--dir").ok_or("init requires --dir LEDGER_DIR")?;
            let origin = flag_val(rest, "--origin").ok_or("init requires --origin ORIGIN")?;
            LedgerStore::open(&dir).init(&origin)?;
            println!("{:#}", json!({ "initialized": dir, "origin": origin }));
            Ok(true)
        }
        "commit" => {
            let data_dir = flag_val(rest, "--data").ok_or("commit requires --data DATA_DIR")?;
            let ledger_dir = flag_val(rest, "--ledger").ok_or("commit requires --ledger LEDGER_DIR")?;
            let key_path = flag_val(rest, "--key").ok_or("commit requires --key KEY.json")?;
            let ts = flag_val(rest, "--timestamp").unwrap_or_else(utc_now_iso);

            let mut files = Vec::new();
            let mut skip = false;
            for a in rest {
                if skip {
                    skip = false;
                    continue;
                }
                if matches!(a.as_str(), "--data" | "--ledger" | "--key" | "--timestamp") {
                    skip = true;
                    continue;
                }
                files.push(PathBuf::from(a));
            }
            if files.is_empty() {
                return Err("commit requires at least one .psefo file".into());
            }
            let mut texts = Vec::new();
            for p in &files {
                let raw = fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
                texts.push((p.display().to_string(), raw));
            }
            let data = DirData::from_dir(Path::new(&data_dir))?;
            let key = KeyPair::load(Path::new(&key_path))?;
            let summary = LedgerStore::open(&ledger_dir).commit_book(texts, &data, &key, &ts)?;
            println!("{:#}", json!(summary));
            Ok(true)
        }
        "prove" => {
            let ledger_dir = flag_val(rest, "--ledger").ok_or("prove requires --ledger LEDGER_DIR")?;
            let claim = flag_val(rest, "--claim").ok_or("prove requires --claim ID_OR_INDEX")?;
            let receipt = LedgerStore::open(&ledger_dir).prove(&claim)?;
            let pretty = serde_json::to_string_pretty(&receipt).map_err(|e| e.to_string())?;
            if let Some(out) = flag_val(rest, "--out") {
                fs::write(&out, format!("{pretty}\n")).map_err(|e| format!("{out}: {e}"))?;
                println!("{:#}", json!({ "saved": out, "claim_id": receipt.entry.claim_id, "index": receipt.entry.index }));
            } else {
                println!("{pretty}");
            }
            Ok(true)
        }
        "verify" => {
            let receipt_path = rest.first().ok_or("verify requires RECEIPT.json")?;
            let (pubkey, pq) = (flag_val(rest, "--pubkey"), flag_val(rest, "--pq-pubkey"));
            if pubkey.is_none() && !rest.iter().any(|a| a == "--any-signer") {
                return Err("whose receipt is it? give --pubkey HEX, the key the publisher makes public; anyone can sign a receipt with a key of their own. --any-signer only checks that it is whole".into());
            }
            if pq.is_none() && rest.iter().any(|a| a == "--pq-pubkey") {
                return Err("--pq-pubkey needs its key".into());
            }
            let raw = fs::read_to_string(receipt_path).map_err(|e| format!("{receipt_path}: {e}"))?;
            let receipt: ClaimReceipt = serde_json::from_str(&raw).map_err(|e| format!("{receipt_path}: {e}"))?;
            let report = verify_receipt_with(&receipt, Pins { public_key: pubkey.as_deref(), pq_public_key: pq.as_deref() })?;
            println!("{:#}", json!(report));
            Ok(report.valid)
        }
        "inspect" => {
            let ledger_dir = flag_val(rest, "--ledger").ok_or("inspect requires --ledger LEDGER_DIR")?;
            let summary = LedgerStore::open(&ledger_dir).inspect()?;
            let ok = summary.entries_valid && summary.checkpoint_valid;
            println!("{:#}", json!(summary));
            Ok(ok)
        }
        "export" => {
            let receipt_path = rest.first().ok_or("export requires RECEIPT.json")?;
            let fmt_raw = flag_val(rest, "--format").ok_or("export requires --format prov-dm|c2pa|sigstore")?;
            let format = ExportFormat::parse(&fmt_raw)?;
            let asset_sha = flag_val(rest, "--asset-sha256");
            let raw = fs::read_to_string(receipt_path).map_err(|e| format!("{receipt_path}: {e}"))?;
            let receipt: ClaimReceipt = serde_json::from_str(&raw).map_err(|e| format!("{receipt_path}: {e}"))?;
            let exported = export_receipt(&receipt, format, asset_sha.as_deref())?;
            let pretty = serde_json::to_string_pretty(&exported).map_err(|e| e.to_string())?;
            if let Some(out) = flag_val(rest, "--out") {
                fs::write(&out, format!("{pretty}\n")).map_err(|e| format!("{out}: {e}"))?;
                println!("{:#}", json!({ "saved": out, "format": fmt_raw, "claim_id": receipt.entry.claim_id }));
            } else {
                println!("{pretty}");
            }
            Ok(true)
        }
        _ => Err(HELP.into()),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| matches!(a.as_str(), "--help" | "-h" | "help")) {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    match run(&args) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(why) => {
            eprintln!("{why}");
            ExitCode::from(2)
        }
    }
}
