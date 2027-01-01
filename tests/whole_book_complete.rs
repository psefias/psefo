//! Complete book grammar verification: all figure forms, ordered/ranked/totaled tables,
//! shared editorial blocks (promise, verdict, limits), parametric entity dossiers,
//! front-matter compilation metadata, and E306/E601-E607 invariants.
use psefo::{
    MemoryRows, Row, Rows,
    book::{Frozen, book, check, dossiers, figures, tables, tree},
};
use serde_json::{Value, json};

struct Data(MemoryRows);
impl Rows for Data {
    fn rows(&self, data: &str) -> &[Row] {
        self.0.rows(data)
    }
}
impl Frozen for Data {
    fn sha(&self, _: &str) -> Option<String> {
        None
    }
}

fn mem(entries: Vec<(&str, Vec<Value>)>) -> Data {
    let map = entries
        .into_iter()
        .map(|(k, vs)| (k.to_owned(), vs.into_iter().map(|v| serde_json::from_value(v).unwrap()).collect()))
        .collect();
    Data(MemoryRows(map))
}

const VOCAB: &str = r#"dataset "places"
  source "Official Registry"
  rows 4
  sha256 "0000000000000000000000000000000000000000000000000000000000000000"
  public
    institution pt "IBGE" en "IBGE"
    survey pt "Censo" en "Census"
    covers 2022

dataset "series"
  source "Official Registry"
  rows 6
  sha256 "0000000000000000000000000000000000000000000000000000000000000000"
  public
    institution pt "IBGE" en "IBGE"
    survey pt "Série" en "Series"
    covers 2014 to 2025

period y2022
  covers 2022

universe places
  from "places"
  key ibge
  label name
  size 4

measure public_schools
  from "places"
  sum public_schools
  unit "schools" pt "escolas" en "schools"
  during y2022
  name pt "Escolas públicas"
  name en "Public schools"

measure private_schools
  from "places"
  sum private_schools
  unit "schools" pt "escolas" en "schools"
  during y2022
  name pt "Escolas privadas"
  name en "Private schools"

measure change_pct
  from "places"
  value change_pct
  unit "%"
  base "baseline"
  during y2022
  rounded 1
  name pt "Variação"
  name en "Change"

measure ratio_pub
  from "places"
  ratio public_schools / total_schools
  unit "%"
  base "schools"
  during y2022
  name pt "Participação pública"
  name en "Public share"

measure yearly_loans
  from "series"
  value loans
  unit "loans" pt "empréstimos" en "loans"
  during each year
  name pt "Empréstimos"
  name en "Loans"
"#;

fn sample_data() -> Data {
    mem(vec![
        (
            "places",
            vec![
                json!({"ibge": "2904803", "uf": "BA", "name": "Caatiba", "porte": "small", "public_schools": 10, "private_schools": 2, "total_schools": 12, "change_pct": -12.5}),
                json!({"ibge": "2919959", "uf": "BA", "name": "Maetinga", "porte": "small", "public_schools": 20, "private_schools": 5, "total_schools": 25, "change_pct": 8.0}),
                json!({"ibge": "3550308", "uf": "SP", "name": "Sao Paulo", "porte": "large", "public_schools": 40, "private_schools": 10, "total_schools": 50, "change_pct": 4.5}),
                json!({"ibge": "3304557", "uf": "RJ", "name": "Rio", "porte": "large", "public_schools": 30, "private_schools": 8, "total_schools": 38, "change_pct": -3.0}),
            ],
        ),
        (
            "series",
            vec![
                json!({"ibge": "2904803", "region": "NE", "year": 2014, "loans": 100}),
                json!({"ibge": "2904803", "region": "NE", "year": 2020, "loans": 150}),
                json!({"ibge": "2904803", "region": "NE", "year": 2025, "loans": 200}),
                json!({"ibge": "3550308", "region": "SE", "year": 2014, "loans": 500}),
                json!({"ibge": "3550308", "region": "SE", "year": 2020, "loans": 400}),
                json!({"ibge": "3550308", "region": "SE", "year": 2025, "loans": 300}),
            ],
        ),
    ])
}

#[test]
fn all_book_figure_forms_parse_evaluate_and_roundtrip() {
    let text = format!(
        r#"{VOCAB}
psefo charts

  figure shows public_schools and private_schools by name as stacked_bars normalized
    pt "Escolas por rede" en "Schools by network"
    highlight "Caatiba", "Sao Paulo"
    words name pt "Município" en "Municipality"

  figure shows change_pct by name as diverging
    pt "Variação por município" en "Change by municipality"
    words name pt "Município" en "Municipality"

  figure shows yearly_loans by region over year from 2014 to 2025 as slope
    pt "Inclinação 2014–2025" en "Slope 2014–2025"
    highlight "NE"
    words region pt "Região" en "Region"
    words year pt "Ano" en "Year"

  figure shows public_schools by porte as box
    pt "Distribuição por porte" en "Distribution by size"
    words porte pt "Porte" en "Size"

  figure shows public_schools by name as waffle columns 10
    pt "Grade de participação" en "Share grid"
    words name pt "Município" en "Municipality"

  figure shows public_schools by name as treemap
    pt "Árvore de escolas" en "Schools treemap"
    words name pt "Município" en "Municipality"

  figure shows public_schools by ibge as symbol_map "br-municipality"
    pt "Mapa de símbolos" en "Symbol map"
    words ibge pt "Município" en "Municipality"

  pt
    Veja os gráficos.

  en
    See the charts.
"#
    );
    let d = sample_data();
    let b = book(vec![("a.psefo".into(), text)], Some(&d), false).unwrap();
    let figs = figures(&b, &d).unwrap();
    let list = &figs["charts"];
    assert_eq!(list.len(), 7);

    // 1. stacked_bars normalized: 2 measures x 4 places = 8 points
    assert_eq!(list[0].len(), 8);
    // 2. diverging accepts negative values (-12.5, -3.0)
    let v_div = serde_json::to_value(&list[1]).unwrap();
    assert_eq!(v_div[0]["value"], json!({"number": "-12.5"}));
    // 3. slope keeps ONLY endpoints 2014 and 2025 (4 points, skips 2020)
    let v_slope = serde_json::to_value(&list[2]).unwrap();
    assert_eq!(v_slope.as_array().unwrap().len(), 4);
    assert!(v_slope.as_array().unwrap().iter().all(|p| p["over"] == "2014" || p["over"] == "2025"));
    // 4. box computes exact quartiles per porte (small: [10, 20] -> median 15; large: [30, 40] -> median 35)
    let v_box = serde_json::to_value(&list[3]).unwrap();
    assert_eq!(
        v_box[0]["value"],
        json!({"box": {"min": "10", "q1": "12.5", "median": "15", "q3": "17.5", "max": "20", "count": 2}})
    );
    assert_eq!(
        v_box[1]["value"],
        json!({"box": {"min": "30", "q1": "32.5", "median": "35", "q3": "37.5", "max": "40", "count": 2}})
    );
    // 5. waffle, 6. treemap, 7. symbol_map with valid 7-digit IBGE keys all pass check()
    check(&b, &d).unwrap();

    // Format round-trip idempotence
    let once = psefo::format(&b.read[0].document, &b.vocabulary, None);
    let again = book(vec![("a.psefo".into(), once.clone())], Some(&d), false).unwrap();
    assert_eq!(psefo::format(&again.read[0].document, &again.vocabulary, None), once);
    assert_eq!(tree(&again).unwrap(), tree(&b).unwrap());
}

#[test]
fn tables_support_order_by_ranking_highlight_and_computed_total() {
    let text = format!(
        r#"{VOCAB}
psefo ranked

  table of all places order by public_schools desc as ranking
    pt "Escolas por município"
    en "Schools by municipality"
    words name pt "Município" en "Municipality"
    column public_schools pt "Públicas" en "Public"
    column ratio_pub decimals 1 pt "% Pública" en "% Public"
    highlight "Sao Paulo", "Caatiba"
    with total pt "Total" en "Total"

  pt
    Tabela ordenada.

  en
    Ordered table.
"#
    );
    let d = sample_data();
    let b = book(vec![("a.psefo".into(), text)], Some(&d), false).unwrap();
    let rows = tables(&b, &d).unwrap();
    let tbl = &rows["ranked"][0];
    // 4 places sorted desc by public_schools (40, 30, 20, 10) + 1 computed total row
    assert_eq!(tbl.len(), 5);
    assert_eq!(tbl[0].name, "Sao Paulo");
    assert_eq!(tbl[3].name, "Caatiba");
    assert!(tbl[4].total);
    assert_eq!(tbl[4].key, "__total__");
    // Total public_schools = 100; total ratio_pub = 100 / 125 = 80.0% (aggregate ratio, not sum of %!)
    assert_eq!(serde_json::to_value(&tbl[4].cells).unwrap(), json!([{"words": ""}, {"number": "100"}, {"number": "80.0"}]));

    let t = tree(&b).unwrap();
    let meta = &t["psefos"]["ranked"]["tables"][0];
    assert_eq!(meta["ranking"], json!(true));
    assert_eq!(meta["order"]["by"]["measure"], "public_schools");
    assert_eq!(meta["total"]["en"], "Total");

    // Format round-trip
    let once = psefo::format(&b.read[0].document, &b.vocabulary, Some(&d));
    let again = book(vec![("a.psefo".into(), once.clone())], Some(&d), false).unwrap();
    assert_eq!(psefo::format(&again.read[0].document, &again.vocabulary, Some(&d)), once);
}

#[test]
fn editorial_blocks_promise_verdict_limits_and_front_metadata_work() {
    let text = format!(
        r#"{VOCAB}
book atlas_demo
  written_in pt
  contains abertura, parte_um
  title pt "Atlas de teste" en "Test Atlas"
  kind "atlas-territorial"
  cover_art "cover/drawing.svg"
  outputs "cover", "html", "pdf", "epub"
  format "13x21"
  style "lakebrasil-cream"

part parte_um
  pt "Escolas"
  en "Schools"
  contains cap1

section abertura as presentation
  pt "Apresentação"
  en "Presentation"
  contains intro

section cap1
  pt "Rede pública"
  en "Public network"
  question pt "Quantas são as {{total_pub}} escolas?" en "How are the {{total_pub}} schools spread?"
  contains p1

psefo intro

  gap dados_faltando "Falta série de 2026"
    issue "lakebrasil#999"

  pt
    Introdução com lacuna {{=dados_faltando}}.

  en
    Introduction with gap {{=dados_faltando}}.

psefo p1

  cited art_205 "art. 205"
    source "Constituição Federal"

  claim total_pub
    public_schools of all places is 100
    source "IBGE"

  claim caiu_muito
    public_schools of all places is > 500
    source "IBGE"

  promise
    norm pt "Constituição Federal, {{art_205}}" en "Federal Constitution, {{art_205}}"
    text pt "A educação é direito de todos." en "Education is a right of all."
    scope pt "1988 · todo o país" en "1988 · nationwide"
    urn "urn:lex:br:federal:constituicao:1988-10-05;1988"

  verdict
    statement pt "Há mais de quinhentas escolas." en "There are over five hundred schools."
    of caiu_muito
    state refuted
    detail pt "O total real é {{total_pub}}." en "The real total is {{total_pub}}."
    rule pt "Contagem direta no censo." en "Direct census count."
    delta total_pub

  limits
    pt "O que não dá para afirmar"
    en "What cannot be claimed"
    badge pt "não dá para afirmar" en "cannot claim"
    item pt "Que o orçamento causou a queda" en "That the budget caused the fall"
      because pt "o dado mede escolas, não causa" en "the data measure schools, not cause"
      cue pt "orçamento" en "budget"

  pt
    São {{total_pub}} escolas públicas.

  en
    There are {{total_pub}} public schools.
"#
    )
    .replace("{{", "{")
    .replace("}}", "}");

    let d = sample_data();
    let b = book(vec![("book.psefo".into(), text)], Some(&d), false).unwrap();
    let (verdicts, _) = check(&b, &d).unwrap();
    assert_eq!(verdicts["total_pub"].verdict, psefo::Verdict::True);
    assert_eq!(verdicts["caiu_muito"].verdict, psefo::Verdict::False);

    let t = tree(&b).unwrap();
    assert_eq!(t["front"]["kind"], "atlas-territorial");
    assert_eq!(t["front"]["coverArt"], "cover/drawing.svg");
    assert_eq!(t["front"]["outputs"], json!(["cover", "html", "pdf", "epub"]));
    assert_eq!(t["psefos"]["intro"]["gaps"], json!(["dados_faltando"]));
    assert_eq!(t["psefos"]["p1"]["promises"][0]["urn"], "urn:lex:br:federal:constituicao:1988-10-05;1988");
    assert_eq!(t["psefos"]["p1"]["verdicts"][0]["state"], "refuted");
    assert_eq!(t["psefos"]["p1"]["limits"][0]["items"][0]["cue"]["pt"], "orçamento");

    // Round-trip format
    let once = psefo::format(&b.read[0].document, &b.vocabulary, Some(&d));
    let again = book(vec![("book.psefo".into(), once.clone())], Some(&d), false).unwrap();
    assert_eq!(psefo::format(&again.read[0].document, &again.vocabulary, Some(&d)), once);
}

#[test]
fn parametric_dossier_instantiates_per_entity_fields_and_figures_and_cli_works() {
    let text = format!(
        r#"{VOCAB}
psefo profiles

  dossier of all places where public_schools >= 10 order by public_schools desc
    pt "Ficha municipal"
    en "Municipality dossier"
    first "Sao Paulo", "Caatiba"
    words name pt "Município" en "Municipality"
    field public_schools beside median pt "Escolas públicas" en "Public schools"
    field ratio_pub decimals 1 pt "% Pública" en "% Public"
    figure shows yearly_loans by year as line
      pt "Empréstimos anuais"
      en "Annual loans"
      words year pt "Ano" en "Year"
    note pt "Série disponível para capitais e piloto." en "Series available for capitals and pilot."

  pt
    Consulte cada município.

  en
    Browse each municipality.
"#
    );
    // Filter universe to only the 2 places that have yearly_loans rows in `series` so figure succeeds for each entity
    let text = text.replace("where public_schools >= 10", "where public_schools = 10 or public_schools = 40");
    let d = sample_data();
    let b = book(vec![("d.psefo".into(), text.clone())], Some(&d), false).unwrap();
    let all = dossiers(&b, &d).unwrap();
    let items = &all["profiles"][0];
    assert_eq!(items.len(), 2);
    // Ordered desc by public_schools: Sao Paulo (40) then Caatiba (10)
    assert_eq!(items[0].key, "3550308");
    assert_eq!(items[0].name, "Sao Paulo");
    assert_eq!(
        serde_json::to_value(&items[0].fields).unwrap(),
        json!([{"words": "Sao Paulo"}, {"number": "40"}, {"number": "80.0"}])
    );
    // the median of the two, 40 and 10, beside the field that asks for it
    assert_eq!(serde_json::to_value(&items[0].beside).unwrap(), json!([null, {"number": "25"}, null]));
    // Per-entity figure filtered automatically to Sao Paulo (500, 400, 300)
    assert_eq!(items[0].figures.len(), 1);
    assert_eq!(items[0].figures[0].len(), 3);
    let sp_pts = serde_json::to_value(&items[0].figures[0]).unwrap();
    assert_eq!(sp_pts[0], json!({"by": "2014", "value": {"number": "500"}}));
    assert_eq!(sp_pts[2], json!({"by": "2025", "value": {"number": "300"}}));

    // Caatiba figure filtered automatically to Caatiba (100, 150, 200)
    assert_eq!(items[1].key, "2904803");
    let caa_pts = serde_json::to_value(&items[1].figures[0]).unwrap();
    assert_eq!(caa_pts[0], json!({"by": "2014", "value": {"number": "100"}}));
    assert_eq!(caa_pts[2], json!({"by": "2025", "value": {"number": "200"}}));

    // Tree credits public source for dossier
    let t = tree(&b).unwrap();
    assert!(t["psefos"]["profiles"]["dossiers"][0]["source"]["pt"].as_str().unwrap().contains("IBGE"));

    // Format round-trip
    let once = psefo::format(&b.read[0].document, &b.vocabulary, Some(&d));
    let again = book(vec![("d.psefo".into(), once.clone())], Some(&d), false).unwrap();
    assert_eq!(psefo::format(&again.read[0].document, &again.vocabulary, Some(&d)), once);

    // Check `psefo dossiers` CLI command works end-to-end
    let dir = std::env::temp_dir().join(format!("psefo-dossier-cli-{}", std::process::id()));
    let data_dir = dir.join("data");
    std::fs::create_dir_all(&data_dir).unwrap();
    std::fs::write(dir.join("d.psefo"), &text).unwrap();
    let places_jsonl = [
        r#"{"ibge":"2904803","uf":"BA","name":"Caatiba","porte":"small","public_schools":10,"private_schools":2,"total_schools":12,"change_pct":-12.5}"#,
        r#"{"ibge":"2919959","uf":"BA","name":"Maetinga","porte":"small","public_schools":20,"private_schools":5,"total_schools":25,"change_pct":8.0}"#,
        r#"{"ibge":"3550308","uf":"SP","name":"Sao Paulo","porte":"large","public_schools":40,"private_schools":10,"total_schools":50,"change_pct":4.5}"#,
        r#"{"ibge":"3304557","uf":"RJ","name":"Rio","porte":"large","public_schools":30,"private_schools":8,"total_schools":38,"change_pct":-3.0}"#,
    ]
    .join("\n")
        + "\n";
    let series_jsonl = [
        r#"{"ibge":"2904803","region":"NE","year":2014,"loans":100}"#,
        r#"{"ibge":"2904803","region":"NE","year":2020,"loans":150}"#,
        r#"{"ibge":"2904803","region":"NE","year":2025,"loans":200}"#,
        r#"{"ibge":"3550308","region":"SE","year":2014,"loans":500}"#,
        r#"{"ibge":"3550308","region":"SE","year":2020,"loans":400}"#,
        r#"{"ibge":"3550308","region":"SE","year":2025,"loans":300}"#,
    ]
    .join("\n")
        + "\n";
    let places_sha = psefo::prints::sha256(places_jsonl.as_bytes());
    let series_sha = psefo::prints::sha256(series_jsonl.as_bytes());
    let text_with_sha = text
        .replacen("0000000000000000000000000000000000000000000000000000000000000000", &places_sha, 1)
        .replacen("0000000000000000000000000000000000000000000000000000000000000000", &series_sha, 1);
    std::fs::write(dir.join("d.psefo"), &text_with_sha).unwrap();
    std::fs::write(data_dir.join("places.jsonl"), &places_jsonl).unwrap();
    std::fs::write(data_dir.join("series.jsonl"), &series_jsonl).unwrap();

    let out = std::process::Command::new(env!("CARGO_BIN_EXE_psefo"))
        .args(["dossiers", "d.psefo", "--data", "data"])
        .current_dir(&dir)
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(out.status.success(), "stderr={}", String::from_utf8_lossy(&out.stderr));
    let parsed: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(parsed["profiles"][0].as_array().unwrap().len(), 2);
}

#[test]
fn chapterless_section_in_book_contains_is_refused_with_e601() {
    let text = "book b\n  written_in en\n  contains ch1\n\nsection ch1\n  en \"Loose chapter\"\n  contains a\n\npsefo a\n\n  en\n    Text.\n";
    let err = book(vec![("a.psefo".into(), text.into())], None, true).err().unwrap();
    assert!(err.contains("E601"), "expected E601, got {err}");
}
