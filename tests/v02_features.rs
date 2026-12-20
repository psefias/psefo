//! Integration tests for Psefo v0.2.0 capabilities:
//! 1. Strict `dataset.sha256` verification (`E402`) across `check`, `recheck`, `recheck_diff`, and `record`.
//! 2. Non-SQL `dataset` clauses (`collection`, `rule`, single-line and multiline `query`) with `database`.
//! 3. Documentary evidence claims (Rule 11a): `quote`, `absence` / `not_informed`, `reference`, `adjudication`.
//! 4. Structured snapshot diff (`recheck_diff`) and auto-sealing (`record` / `seal`) including documentary prints.
use psefo::{
    Row, Rows, Verdict,
    book::{self, Frozen},
    prints,
    recheck::{Cause, RecheckStatus},
};
use std::collections::HashMap;

struct TestStore {
    tables: HashMap<String, (Vec<Row>, String)>,
    documents: HashMap<String, String>,
}

impl TestStore {
    fn new() -> Self {
        Self { tables: HashMap::new(), documents: HashMap::new() }
    }
    fn with_table(mut self, name: &str, jsonl: &str) -> Self {
        let rows: Vec<Row> =
            jsonl.lines().filter(|l| !l.trim().is_empty()).map(|l| serde_json::from_str(l).unwrap()).collect();
        self.tables.insert(name.to_owned(), (rows, prints::sha256(jsonl.as_bytes())));
        self
    }
    fn with_doc(mut self, id: &str, text: &str) -> Self {
        self.documents.insert(id.to_owned(), text.to_owned());
        self
    }
}

impl Rows for TestStore {
    fn rows(&self, data: &str) -> &[Row] {
        self.tables.get(data).map_or(&[], |(r, _)| r.as_slice())
    }
    fn document(&self, id: &str) -> Option<&str> {
        self.documents.get(id).map(String::as_str)
    }
}

impl Frozen for TestStore {
    fn sha(&self, data: &str) -> Option<String> {
        self.tables.get(data).map(|(_, sha)| sha.clone())
    }
}

#[test]
fn strict_dataset_sha256_enforced_in_check_recheck_and_diff() {
    let jsonl = "{\"id\":1,\"name\":\"Alpha\",\"cases\":12}\n{\"id\":2,\"name\":\"Beta\",\"cases\":8}\n";
    let real_sha = prints::sha256(jsonl.as_bytes());
    let fake_sha = "a".repeat(64);

    let make_src = |sha: &str| {
        format!(
            r#"period y2025
  covers 2025
  name en "2025"

dataset "cases"
  source "Firestore census"
  rows 2
  sha256 "{sha}"

universe items
  from "cases"
  key id
  label name
  size 2
  name en "items"

measure cases
  from "cases"
  sum cases
  unit "cases"
  during y2025
  name en "cases"

claim total.cases
  cases of all items is 20
"#
        )
    };

    let store = TestStore::new().with_table("cases", jsonl);

    // Valid sha256 passes check and recheck.
    let ok_book = book::book(vec![("a.psefo".into(), make_src(&real_sha))], Some(&store), false).unwrap();
    let (answers, _) = book::check(&ok_book, &store).unwrap();
    assert_eq!(answers["total.cases"].verdict, Verdict::True);
    let rec = book::recheck(&ok_book, &store).unwrap();
    assert_eq!(rec["total.cases"].status, RecheckStatus::New);

    // Tampered sha256 fails check, recheck, record, and recheck_diff with E402.
    let bad_book = book::book(vec![("a.psefo".into(), make_src(&fake_sha))], Some(&store), false).unwrap();
    let err_check = book::check(&bad_book, &store).unwrap_err();
    assert!(err_check.contains("E402"), "expected E402 in check error: {err_check}");

    let err_recheck = book::recheck(&bad_book, &store).unwrap_err();
    assert!(err_recheck.contains("E402"), "expected E402 in recheck error: {err_recheck}");

    let err_record = book::record(&bad_book, &store, "2026-04-01T00:00:00Z").err().unwrap();
    assert!(err_record.contains("E402"), "expected E402 in record error: {err_record}");

    let err_diff = book::recheck_diff(&ok_book, Some(&store), &bad_book, &store).unwrap_err();
    assert!(err_diff.contains("E402"), "expected E402 in recheck_diff error: {err_diff}");
}

#[test]
fn non_sql_dataset_clauses_parse_format_and_validate() {
    let jsonl = "{\"id\":1,\"stage\":2}\n";
    let sha = prints::sha256(jsonl.as_bytes());
    let src = format!(
        r#"database "firestore-prod"
  frozen_on 2026-04-01

dataset "cases"
  source "Census Firestore"
  database "firestore-prod"
  rows 1
  sha256 "{sha}"
  collection "census_cases"
  rule "stage-rule-v2"
  query "where status == 'verified' order by id"

dataset "api_cases"
  source "REST API"
  database "firestore-prod"
  rows 1
  sha256 "{sha}"
  query
    GET /v2/cases?status=verified
    Accept: application/json
"#
    );

    let b = book::book(vec![("ds.psefo".into(), src)], None, true).unwrap();
    let datasets = b.all.datasets();
    assert_eq!(datasets["cases"].collection.as_deref(), Some("census_cases"));
    assert_eq!(datasets["cases"].rule.as_deref(), Some("stage-rule-v2"));
    assert_eq!(datasets["cases"].query.as_deref(), Some("where status == 'verified' order by id"));
    assert!(datasets["api_cases"].query.as_deref().unwrap().contains("GET /v2/cases?status=verified"));

    // Lossless canonical formatting round-trip.
    let formatted = psefo::format(&b.read[0].document, &b.vocabulary, None);
    let b2 = book::book(vec![("ds.psefo".into(), formatted)], None, true).unwrap();
    assert_eq!(b.all.datasets()["cases"], b2.all.datasets()["cases"]);
    assert_eq!(b.all.datasets()["api_cases"], b2.all.datasets()["api_cases"]);

    // Database dataset without sql/query/collection/rule still triggers E103.
    let missing_query = format!(
        r#"dataset "broken"
  source "Firestore"
  database "firestore-prod"
  rows 1
  sha256 "{sha}"
"#
    );
    let err = book::book(vec![("bad.psefo".into(), missing_query)], None, true).err().unwrap();
    assert!(err.contains("E103"), "expected E103 when no extraction clause given: {err}");
}

#[test]
fn documentary_claims_quote_absence_reference_adjudication_roundtrip_and_eval() {
    // Decomposed Unicode 'e' + combining acute accent to test NFC normalization.
    let filing = "Relato\u{0301}rio oficial:\n  O censo   registrou   412 casos confirmados em 2025.";
    let filing_sha = prints::sha256(filing.as_bytes());
    let search_clean = "Resultados da busca: nenhum registro encontrado para a empresa.";
    let search_clean_sha = prints::sha256(search_clean.as_bytes());
    let search_hit = "Registro localizado: socio oculto fulano de tal listado no anexo.";
    let search_hit_sha = prints::sha256(search_hit.as_bytes());
    let snapshot = "IBGE Censo Demografico 2022 - Tabela 4714";
    let snapshot_sha = prints::sha256(snapshot.as_bytes());

    let src = format!(
        r#"claim doc.quote_ok
  quote "Relatório oficial: O censo registrou 412 casos confirmados em 2025."
  in "filing_2025"
  text_sha256 "{filing_sha}"
  normalize
  offset 0

claim doc.quote_bad_offset
  quote "412 casos"
  in "filing_2025"
  text_sha256 "{filing_sha}"
  normalize
  offset 0

claim doc.quote_bad_sha
  quote "412 casos"
  in "filing_2025"
  text_sha256 "{}"
  normalize

claim doc.absence_ok
  not_informed "socio oculto"
  searched "empresa socio oculto" url "https://registry.example/search?q=1" sha256 "{search_clean_sha}" at 2026-04-01 in "search_1"
  reason "nenhuma fonte publica listou o socio"

claim doc.absence_contradicted
  absence "socio oculto"
  searched "empresa socio oculto" url "https://registry.example/search?q=2" sha256 "{search_hit_sha}" at 2026-04-01 in "search_2"

claim doc.ref_ok
  reference "IBGE Censo 2022, Tabela 4714"
  doi "10.1234/ibge.2022"
  url "https://sidra.ibge.gov.br/tabela/4714"
  snapshot_sha256 "{snapshot_sha}"
  accessed 2026-04-01
  in "ibge_snap"

claim doc.adj_unanimous
  adjudication "stage-2-classification"
  coders "alice", "bob"
  verdicts "confirmed", "confirmed"
  decision "confirmed"
  at 2026-04-01
  min_agreement 100%

claim doc.adj_resolved
  adjudication "edge-case-coding"
  coders "alice", "bob"
  verdicts "confirmed", "excluded"
  decision "confirmed"
  by "carol"
  at 2026-04-01
  min_agreement 50%

claim doc.adj_unresolved
  adjudication "no-tiebreaker"
  coders "alice", "bob"
  verdicts "confirmed", "excluded"
  decision "confirmed"

claim doc.adj_below_min
  adjudication "low-kappa"
  coders "alice", "bob", "dave"
  verdicts "confirmed", "confirmed", "excluded"
  decision "confirmed"
  by "carol"
  min_agreement 80%
"#,
        "b".repeat(64)
    );

    let store = TestStore::new()
        .with_doc("filing_2025", filing)
        .with_doc("search_1", search_clean)
        .with_doc("search_2", search_hit)
        .with_doc("ibge_snap", snapshot);

    let b = book::book(vec![("docs.psefo".into(), src)], Some(&store), false).unwrap();

    // Lossless canonical formatting round-trip.
    let formatted = psefo::format(&b.read[0].document, &b.vocabulary, None);
    let b2 = book::book(vec![("docs.psefo".into(), formatted)], Some(&store), false).unwrap();
    assert_eq!(b.all.entries().len(), b2.all.entries().len());

    let (answers, _) = book::check(&b2, &store).unwrap();
    assert_eq!(answers["doc.quote_ok"].verdict, Verdict::True, "{:?}", answers["doc.quote_ok"]);
    assert_eq!(answers["doc.quote_bad_offset"].verdict, Verdict::False);
    assert_eq!(answers["doc.quote_bad_sha"].verdict, Verdict::False);
    assert!(answers["doc.quote_bad_sha"].reasons[0].contains("E402"));

    assert_eq!(answers["doc.absence_ok"].verdict, Verdict::True, "{:?}", answers["doc.absence_ok"]);
    assert_eq!(answers["doc.absence_contradicted"].verdict, Verdict::False);

    assert_eq!(answers["doc.ref_ok"].verdict, Verdict::True, "{:?}", answers["doc.ref_ok"]);

    assert_eq!(answers["doc.adj_unanimous"].verdict, Verdict::True);
    assert_eq!(answers["doc.adj_resolved"].verdict, Verdict::True);
    assert_eq!(answers["doc.adj_unresolved"].verdict, Verdict::False);
    assert_eq!(answers["doc.adj_below_min"].verdict, Verdict::False);
}

#[test]
fn seal_and_recheck_diff_between_two_unrecorded_snapshots() {
    let rows_v1 = "{\"id\":1,\"city\":\"Alfa\",\"cases\":10}\n{\"id\":2,\"city\":\"Beta\",\"cases\":20}\n";
    let rows_v2 = "{\"id\":1,\"city\":\"Alfa\",\"cases\":10}\n{\"id\":2,\"city\":\"Beta\",\"cases\":25}\n";
    let sha_v1 = prints::sha256(rows_v1.as_bytes());
    let sha_v2 = prints::sha256(rows_v2.as_bytes());

    let make_edition = |sha: &str, extra_claim: &str| {
        format!(
            r#"period y2025
  covers 2025
  name en "2025"

dataset "cases"
  source "Census"
  rows 2
  sha256 "{sha}"

universe cities
  from "cases"
  key id
  label city
  size 2
  name en "cities"

measure cases
  from "cases"
  sum cases
  unit "cases"
  during y2025
  name en "cases"

claim c.total
  cases of all cities is 30

claim c.at_least
  cases of all cities is >= 30
{extra_claim}"#
        )
    };

    let store_v1 = TestStore::new().with_table("cases", rows_v1);
    let store_v2 = TestStore::new().with_table("cases", rows_v2);

    let book_v1 = book::book(vec![("ed.psefo".into(), make_edition(&sha_v1, ""))], Some(&store_v1), false).unwrap();
    let book_v2 = book::book(
        vec![("ed.psefo".into(), make_edition(&sha_v2, "\nclaim c.added\n  cases of all cities is 35\n"))],
        Some(&store_v2),
        false,
    )
    .unwrap();

    // Direct diff between two unrecorded snapshots:
    let diff = book::recheck_diff(&book_v1, Some(&store_v1), &book_v2, &store_v2).unwrap();
    assert_eq!(diff["c.total"].status, RecheckStatus::Broken);
    assert_eq!(diff["c.total"].causes, vec![Cause::Data]);
    assert_eq!(diff["c.at_least"].status, RecheckStatus::Moved);
    assert_eq!(diff["c.at_least"].causes, vec![Cause::Data]);
    assert_eq!(diff["c.added"].status, RecheckStatus::New);

    // Auto-seal v1 via book::record and verify recheck returns Same (not New!).
    let sealed = book::record(&book_v1, &store_v1, "2026-04-01T12:00:00Z").unwrap();
    assert_eq!(sealed.changed.len(), 1);
    let sealed_book = book::book(sealed.changed.clone(), Some(&store_v1), false).unwrap();
    let rec_same = book::recheck(&sealed_book, &store_v1).unwrap();
    assert_eq!(rec_same["c.total"].status, RecheckStatus::Same);
    assert_eq!(rec_same["c.at_least"].status, RecheckStatus::Same);
}
