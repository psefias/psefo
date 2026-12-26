use psefo::neural::reward::{FrozenData, PsefoOracle};
use psefo::{Evaluator, MemoryRows, Row, Verdict, book, parse, rules};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::Instant;

fn stats(mut us: Vec<f64>) -> (f64, f64, f64, f64) {
    us.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = us.len();
    let p50 = us[n / 2];
    let p95 = us[(n * 95) / 100];
    let p99 = us[(n * 99) / 100];
    let mean = us.iter().sum::<f64>() / (n as f64);
    (p50, p95, p99, mean)
}

fn bench<F: FnMut()>(iters: usize, mut f: F) -> (f64, f64, f64, f64) {
    for _ in 0..50 {
        f();
    }
    let mut samples = Vec::with_capacity(iters);
    for _ in 0..iters {
        let t0 = Instant::now();
        f();
        samples.push(t0.elapsed().as_secs_f64() * 1_000_000.0);
    }
    stats(samples)
}

fn main() {
    let vocab = fs::read_to_string("examples/library/book.psefo").expect("read book.psefo");
    let chap = fs::read_to_string("examples/library/chapter.psefo").expect("read chapter.psefo");
    let frozen = FrozenData::from_dir(Path::new("examples/library/data")).expect("load data");

    let candidate = "claim beta.first\n  \"Beta\" is 1st highest\n  of 4 cities\n  by reading\n  without_ties\n";
    let oracle = PsefoOracle;

    // 1. Parse + static type checking on 5-claim book (with vocab)
    let files_book = vec![("book.psefo".into(), vocab.clone()), ("chapter.psefo".into(), chap.clone())];
    let (p50, p95, p99, mean) = bench(2000, || {
        let b = book::book(files_book.clone(), Some(&frozen), false).unwrap();
        let mut probs = 0usize;
        for r in &b.read {
            probs += rules::check_document(&r.document, &b.vocabulary).len();
        }
        assert_eq!(probs, 0);
        std::hint::black_box((b, probs));
    });
    println!("parse+type (5 claims):        p50={p50:.1}us p95={p95:.1}us p99={p99:.1}us mean={mean:.1}us");

    // 2. Full check (parse + static + exact BigUint/Rat eval, 5 claims)
    let (p50, p95, p99, mean) = bench(2000, || {
        let b = book::book(files_book.clone(), Some(&frozen), false).unwrap();
        let res = book::check(&b, &frozen).unwrap();
        std::hint::black_box(res);
    });
    println!(
        "full check (5 claims):        p50={p50:.1}us p95={p95:.1}us p99={p99:.1}us mean={mean:.1}us ({:.0} claims/s)",
        5.0 * 1_000_000.0 / mean
    );

    // 3. In-process RLVR oracle PsefoOracle::score (1 candidate: parse + type + canonical + eval)
    let (p50, p95, p99, mean) = bench(2000, || {
        let r = oracle.score(candidate, &vocab, Some(&frozen), Verdict::True);
        assert!(r.total > 0.9);
        std::hint::black_box(r);
    });
    println!(
        "RLVR oracle score (1 cand):   p50={p50:.1}us p95={p95:.1}us p99={p99:.1}us mean={mean:.1}us ({:.0} evals/s)",
        1_000_000.0 / mean
    );

    // 4. Parse+format round-trip on chapter.psefo
    let parsed_book = book::book(files_book.clone(), Some(&frozen), false).unwrap();
    let (p50, p95, p99, mean) = bench(2000, || {
        let d = parse(&chap, &parsed_book.vocabulary, Some(&frozen));
        assert!(d.problems.is_empty());
        let txt = psefo::format(&d.document, &parsed_book.vocabulary, Some(&frozen));
        std::hint::black_box(txt);
    });
    println!("parse+format round-trip:      p50={p50:.1}us p95={p95:.1}us p99={p99:.1}us mean={mean:.1}us");

    // 5. All 156 core conformance cases (parse + type + exact eval)
    #[derive(serde::Deserialize)]
    struct Suite {
        vocabulary: String,
        data: HashMap<String, Vec<Row>>,
        cases: Vec<Case>,
    }
    #[derive(serde::Deserialize)]
    struct Case {
        #[serde(default)]
        claim: String,
    }
    let suite: Suite = serde_json::from_str(&fs::read_to_string("conformance/cases.json").unwrap()).unwrap();
    let rows = MemoryRows(suite.data);
    let base_v = parse(&suite.vocabulary, &Default::default(), Some(&rows)).document.vocabulary();
    let (p50, p95, p99, mean) = bench(200, || {
        for c in &suite.cases {
            let p = parse(&c.claim, &base_v, Some(&rows));
            if p.problems.is_empty() {
                let mut v = base_v.clone();
                v.extend(&p.document.vocabulary());
                let entries = p.document.entries();
                let ev = Evaluator::new(&v, &entries, &rows);
                for entry in entries.values().filter(|e| e.claim.is_some()) {
                    std::hint::black_box(ev.evaluate(entry));
                }
            }
            std::hint::black_box(p);
        }
    });
    println!(
        "conformance 156 full eval:    p50={:.2}ms p95={:.2}ms p99={:.2}ms mean={:.2}ms ({:.1}us/case)",
        p50 / 1000.0,
        p95 / 1000.0,
        p99 / 1000.0,
        mean / 1000.0,
        mean / (suite.cases.len() as f64)
    );
}
