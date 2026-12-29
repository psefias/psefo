#![no_main]
use libfuzzer_sys::fuzz_target;
use psefo::{Vocabulary, format, lexer, parse_without_rows, rules};

fuzz_target!(|data: &[u8]| {
    let Ok(src) = std::str::from_utf8(data) else { return };
    let _ = lexer::tokens(src);
    let parsed = parse_without_rows(src, &Vocabulary::default());
    let _ = rules::check_document(&parsed.document, &Vocabulary::default());
    if parsed.problems.is_empty() && !parsed.document.blocks.is_empty() {
        let vocab = parsed.document.vocabulary();
        let fmt1 = format(&parsed.document, &vocab, None);
        let reparsed = parse_without_rows(&fmt1, &Vocabulary::default());
        assert!(reparsed.problems.is_empty(), "format produced unparseable text:\n{fmt1}\n{:?}", reparsed.problems);
        assert_eq!(reparsed.document.entries(), parsed.document.entries(), "round-trip AST drift:\n{fmt1}");
        let fmt2 = format(&reparsed.document, &reparsed.document.vocabulary(), None);
        assert_eq!(fmt1, fmt2);
    }
});
