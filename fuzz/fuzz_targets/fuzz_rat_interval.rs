#![no_main]
use libfuzzer_sys::fuzz_target;
use psefo::value::{Exact, Interval, Rat};

fuzz_target!(|data: &[u8]| {
    let Ok(s) = std::str::from_utf8(data) else { return };
    if let Some((a_s, b_s)) = s.split_once('|') {
        if let (Some(a), Some(b)) = (Rat::parse_decimal(a_s), Rat::parse_decimal(b_s)) {
            assert_eq!(a.add(&b), b.add(&a));
            assert_eq!(a.mul(&b), b.mul(&a));
            assert_eq!(a.sub(&b).add(&b), a);
            if !b.is_zero() {
                assert_eq!(a.div(&b).unwrap().mul(&b), a);
            }
            let iv_a = Interval::point(a.clone());
            let iv_b = Interval::point(b.clone());
            let _ = iv_a.plus(&iv_b);
            let _ = iv_a.minus(&iv_b);
            let _ = iv_a.over(&iv_b);
            let _ = Exact::Fin(a).round(4);
        }
    } else if let Some(r) = Rat::parse_decimal(s) {
        let _ = r.format_short(4);
        let _ = r.format_fixed(2);
        let _ = r.to_exact_string();
    }
});
