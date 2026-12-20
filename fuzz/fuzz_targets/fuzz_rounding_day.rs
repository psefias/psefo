#![no_main]
use libfuzzer_sys::fuzz_target;
use psefo::{day, prints, rounding};

fuzz_target!(|data: &[u8]| {
    let Ok(s) = std::str::from_utf8(data) else { return };
    let _ = rounding::rounded_columns(s);
    if day::problem(s).is_none() {
        for lang in day::LANGUAGES {
            assert!(day::print(s, lang).is_ok());
        }
    }
    let _ = day::moment_problem(s);
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(s) {
        let _ = prints::canonical_json(&v);
    }
});
