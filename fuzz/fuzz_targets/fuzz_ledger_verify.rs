#![no_main]
use libfuzzer_sys::fuzz_target;
use psefo::ledger::{
    encoding::decode_hex,
    schema::{ClaimReceipt, SignedCheckpoint},
    signing::{verify_checkpoint, verify_receipt},
};

fuzz_target!(|data: &[u8]| {
    let Ok(s) = std::str::from_utf8(data) else { return };
    let _ = decode_hex(s);
    if let Ok(cp) = serde_json::from_str::<SignedCheckpoint>(s) {
        let _ = verify_checkpoint(&cp, None);
    }
    if let Ok(r) = serde_json::from_str::<ClaimReceipt>(s) {
        let _ = verify_receipt(&r, None);
    }
});
