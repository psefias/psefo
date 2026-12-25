//! End-to-end tests for Psefo video grammar (`video`, all 18 `scene` kinds,
//! numeric slot modifiers, video chart presets, round-trip formatting, `tree`,
//! `figures`, `check`, and compile-time checks `E610`–`E613`).
use psefo::{
    MemoryRows, Row, Verdict,
    book::{self, Frozen},
    format, parse, prints,
};
use serde_json::json;
use std::collections::HashMap;

struct Folder {
    rows: MemoryRows,
    shas: HashMap<String, String>,
}
impl psefo::Rows for Folder {
    fn rows(&self, table: &str) -> &[Row] {
        self.rows.rows(table)
    }
}
impl Frozen for Folder {
    fn sha(&self, data: &str) -> Option<String> {
        self.shas.get(data).cloned()
    }
}

fn make_folder() -> (Folder, String) {
    let raw = [
        json!({"code": "3550308", "uf": "SP", "city": "Sao Paulo", "year": 2022, "voters": 9300000, "absent": 1800000, "delta": 1.2}),
        json!({"code": "3550308", "uf": "SP", "city": "Sao Paulo", "year": 2026, "voters": 9500000, "absent": 1900000, "delta": 1.5}),
        json!({"code": "2904803", "uf": "BA", "city": "Caatiba", "year": 2022, "voters": 8000, "absent": 1600, "delta": -0.4}),
        json!({"code": "2904803", "uf": "BA", "city": "Caatiba", "year": 2026, "voters": 8500, "absent": 1700, "delta": 0.5}),
    ];
    let text = raw.iter().map(|r| r.to_string()).collect::<Vec<_>>().join("\n") + "\n";
    let sha = prints::sha256(text.as_bytes());
    let rows_vec: Vec<Row> =
        raw.iter().map(|v| v.as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.clone())).collect()).collect();
    let mut map = HashMap::new();
    map.insert("tse".into(), rows_vec);
    let mut shas = HashMap::new();
    shas.insert("tse".into(), sha.clone());
    (Folder { rows: MemoryRows(map), shas }, sha)
}

fn base_vocab(sha: &str) -> String {
    format!(
        r#"dataset "tse"
  source "TSE"
  rows 4
  sha256 "{sha}"
  public
    institution pt "TSE" en "TSE"
    survey pt "Eleitorado" en "Electorate"
    covers 2022 to 2026

universe places
  from "tse"
  key code
  label city
  size 2

measure voters
  from "tse"
  sum voters
  unit "eleitores" pt "eleitores" en "voters"
  during each year
  name pt "Eleitores"
  name en "Voters"

measure absent
  from "tse"
  sum absent
  unit "eleitores" pt "eleitores" en "voters"
  during each year
  name pt "Ausentes"
  name en "Absent"

measure delta_m
  from "tse"
  sum delta
  unit "pp" pt "p.p." en "pp"
  during each year
  name pt "Variação"
  name en "Change"
"#
    )
}

#[test]
fn complete_video_all_18_scene_kinds_roundtrip_and_verify() {
    let (folder, sha) = make_folder();
    let vocab_src = base_vocab(&sha);
    let video_src = r##"video abstencao_2026
  written_in pt
  format "9:16"
  fps 30
  title pt "A abstenção ficou parada?" en "Did abstention stall?"
  style "lakebrasil-cream"
  accent "#2f4a6b"
  book atlas_2026 cover "capa.png" ratio 0.7083
  narration none wpm 160 min 2.5
  contains s_hook, s_promise, s_headline, s_number, s_map, s_mun, s_city, s_rank, s_method, s_verdict, s_limits, s_chart, s_trace, s_win, s_chat, s_term, s_cta, s_close

scene s_hook as hook
  duration 3
  kicker pt "Eleições 2026" en "2026 Elections"
  title pt "A abstenção ficou parada?" en "Did abstention stall?"
  lead pt "{total_v in_millions} de eleitores." en "{total_v in_millions} voters."
  claim total_v
    voters for year 2026 of all places is 9508500
    source "TSE"
  caption
    pt
      Em 2026, o total chegou a {total_v in_millions} de eleitores.
    en
      In 2026, the total reached {total_v in_millions} voters.

scene s_promise as promise
  duration 4
  cited art_14 "art. 14"
    source "Constituição Federal"
  norm pt "Constituição Federal, {art_14}" en "Federal Constitution, {art_14}"
  promise pt "O voto é obrigatório." en "Voting is mandatory."
  scope pt "todo o país" en "nationwide"
  urn "urn:lex:br:federal:constituicao:1988"
  caption
    pt
      A Constituição diz no {art_14} que votar é obrigatório.
    en
      The Constitution states in {art_14} that voting is mandatory.

scene s_headline as headline
  duration 3
  claim h_val
    absent for year 2026 of all places is 1901700
    source "TSE"
  claim h_cmp
    absent for year 2022 of all places is 1801600
    source "TSE"
  claim h_delta
    rise in absent from year 2022 to year 2026 is 100100
    source "TSE"
  value h_val
  label pt "ausentes em 2026" en "absent in 2026"
  comparison h_cmp
  comparison_label pt "em 2022" en "in 2022"
  delta h_delta
  caption
    pt
      Foram {h_val compact} ausentes, com variação de {h_delta signed}.
    en
      There were {h_val compact} absent, changing by {h_delta signed}.

scene s_number as number
  duration 3
  claim n_sp
    voters of code "3550308", year 2026 is 9500000
    source "TSE"
  highlight pt "{n_sp in_millions}" en "{n_sp in_millions}"
  label pt "eleitores em São Paulo" en "voters in Sao Paulo"
  caption
    pt
      São Paulo reúne {n_sp in_millions} eleitores.
    en
      Sao Paulo has {n_sp in_millions} voters.

scene s_map as map
  duration 4
  figure shows voters for year 2026 by uf as map "br-uf"
    pt "Eleitores por estado" en "Voters by state"
    words uf pt "UF" en "State"
  threshold 0
  zoom 1.2
  marks 2
  caption
    pt
      O mapa mostra a distribuição por estado.
    en
      The map shows the distribution by state.

scene s_mun as municipal_map
  duration 4
  uf "BA"
  map_style "dots"
  figure shows voters for year 2026 by code as bubble_map "br-municipality"
    pt "Eleitores por município" en "Voters by municipality"
    words code pt "Código" en "Code"
  mark "2904803" pt "Caatiba" en "Caatiba" emphasis offset 2 3
  caption
    pt
      Na Bahia, Caatiba aparece em destaque.
    en
      In Bahia, Caatiba is highlighted.

scene s_city as city
  duration 4
  claim c_bef
    voters of code "2904803", year 2022 is 8000
    source "TSE"
  claim c_aft
    voters of code "2904803", year 2026 is 8500
    source "TSE"
  claim c_chg
    rise in voters for code "2904803" from year 2022 to year 2026 is 500
    source "TSE"
  entity key "2904803" in places
  example pt "Caatiba cresceu" en "Caatiba grew"
  before c_bef
  before_label pt "2022" en "2022"
  after c_aft
  after_label pt "2026" en "2026"
  change c_chg
  caption
    pt
      Em Caatiba, o eleitorado passou de {c_bef} para {c_aft}, alta de {c_chg abs}.
    en
      In Caatiba, voters went from {c_bef} to {c_aft}, up {c_chg abs}.

scene s_rank as ranking
  duration 4
  count 2
  figure shows voters by city over year as race
    pt "Corrida das cidades" en "City race"
    words city pt "Cidade" en "City"
    words year pt "Ano" en "Year"
  caption
    pt
      A corrida acompanha a evolução entre cidades.
    en
      The race tracks evolution across cities.

scene s_method as method
  duration 4
  claim m_part
    absent for year 2026 of all places is 1901700
    source "TSE"
  claim m_whole
    voters for year 2026 of all places is 9508500
    source "TSE"
  part m_part
  whole m_whole
  names part pt "Ausentes" en "Absent" rest pt "Compareceram" en "Voted"
  label pt "Fatia de ausentes" en "Absent share"
  form "waffle"
  callout pt "Parcela sem voto" en "Non-voting share" cue pt "ausentes" en "absent"
  caption
    pt
      Os ausentes são uma fatia do total de eleitores.
    en
      The absent are a slice of total voters.

scene s_verdict as verdict
  duration 3
  claim v_big
    absent for year 2026 of all places is >= 2000000
    source "TSE"
  claim v_diff
    delta_m for year 2026 of all places is 2
    source "TSE"
  statement pt "Ausências passaram de dois milhões." en "Absences exceeded two million."
  of v_big
  state refuted
  delta v_diff
  caption
    pt
      A afirmação foi refutada, com variação de {v_diff signed}.
    en
      The claim was refuted, with a change of {v_diff signed}.

scene s_limits as limits
  duration 5
  badge pt "não dá para afirmar" en "cannot claim"
  form "claims"
  item pt "Que o frio afastou o eleitor" en "That cold kept voters away" because pt "o dado mede volume, não causa" en "data measures volume, not cause" cue pt "frio" en "cold"
  caption
    pt
      Não dá para afirmar que foi o frio.
    en
      We cannot claim it was the cold.

scene s_chart as chart
  duration 4
  label pt "Composição" en "Composition"
  option layout "horizontal"
  figure shows voters for year 2026 by city as donut
    pt "Participação" en "Share"
    words city pt "Cidade" en "City"
  caption
    pt
      O gráfico de rosca resume as fatias.
    en
      The donut chart summarizes the shares.

scene s_trace as trace
  duration 4
  step "number" pt "Total" en "Total" from total_v
  step "source" pt "Base" en "Dataset" from_dataset "tse" note pt "Dados oficiais" en "Official data"
  step "version" pt "Motor" en "Engine" text pt "psefo" en "psefo"
  caption
    pt
      Cada número tem rastro auditável.
    en
      Every number has an auditable trace.

scene s_win as windows
  duration 3
  window pt "Base congelada" en "Frozen base"
  caption
    pt
      Abrimos os dados originais.
    en
      We open the original data.

scene s_chat as chat
  duration 3
  header pt "Pergunta do leitor" en "Reader question"
  question pt "Por que a abstenção mudou?" en "Why did abstention change?"
  caption
    pt
      Respondemos a pergunta com dados públicos.
    en
      We answer the question with public data.

scene s_term as terminal
  duration 3
  header pt "Verificação" en "Verification"
  line "psefo check video.psefo --data data/"
  caption
    pt
      O compilador verifica todas as afirmações.
    en
      The compiler verifies every claim.

scene s_cta as cta
  duration 3
  from_book
  offer pt "Leia o volume completo" en "Read the complete volume"
  button pt "Abrir livro" en "Open book"
  hint pt "No clube Psefia" en "In the Psefia club"
  caption
    pt
      Leia o volume completo no clube.
    en
      Read the complete volume in the club.

scene s_close as closing
  duration 2
  cta pt "Siga a Psefia" en "Follow Psefia"
  prompt pt "Qual tema você quer ver?" en "Which topic next?"
  signature pt "psefia.com" en "psefia.com"
  caption
    pt
      Siga a Psefia para mais dados verificados.
    en
      Follow Psefia for more verified data.
"##;

    let files = vec![("vocab.psefo".into(), vocab_src.clone()), ("video.psefo".into(), video_src.into())];
    let b = book::book(files, Some(&folder), false).expect("valid 18-scene video must parse and pass whole checks");

    // 1. Round-trip format invariant on video.psefo
    let formatted = format(&b.read[1].document, &b.vocabulary, Some(&folder));
    let reparsed = parse(&formatted, &b.vocabulary, Some(&folder));
    assert!(reparsed.problems.is_empty(), "reparsed problems: {:?}", reparsed.problems);
    assert_eq!(reparsed.document.videos(), b.read[1].document.videos());
    assert_eq!(reparsed.document.scenes(), b.read[1].document.scenes());

    // 2. Tree exposes `videos` and all 18 `scenes` with auto-credited sources
    let tree = book::tree(&b).expect("tree");
    assert_eq!(tree["videos"]["abstencao_2026"]["format"], "9:16");
    assert_eq!(tree["scenes"].as_object().unwrap().len(), 18);
    assert_eq!(tree["scenes"]["s_map"]["source"]["pt"], "TSE, Eleitorado, 2022–2026");

    // 3. Figures evaluates scene figures (map, bubble_map, race, donut)
    let figs = book::figures(&b, &folder).expect("scene figures");
    assert!(figs.contains_key("s_map"));
    assert!(figs.contains_key("s_mun"));
    assert!(figs.contains_key("s_rank"));
    assert!(figs.contains_key("s_chart"));

    // 4. Full check passes including E611 (verdict refuted==False, method part<=whole, city key in universe)
    let (answers, _warnings) = book::check(&b, &folder).expect("full video check passes");
    assert_eq!(answers["total_v"].verdict, Verdict::True);
    assert_eq!(answers["v_big"].verdict, Verdict::False);
    assert_eq!(answers["h_delta"].verdict, Verdict::True, "h_delta={:?}", answers["h_delta"]);
}

#[test]
fn video_error_codes_e610_e611_e612_e613_and_slot_mod_e210() {
    let (folder, sha) = make_folder();
    let vocab_src = base_vocab(&sha);

    // E210: numeric slot modifier applied to a date
    let bad_mod = r#"psefo p
  cited d 2026-01-01
    source "TSE"
  pt
    Dia {d in_millions}.
"#;
    let err = book::book(vec![("v.psefo".into(), vocab_src.clone()), ("p.psefo".into(), bad_mod.into())], Some(&folder), false)
        .err()
        .unwrap();
    assert!(err.contains("E210"), "expected E210, got {err}");

    // E610: missing required property for scene kind (`hook` without `title`)
    let bad_e610 = r#"video v
  written_in pt
  format "9:16"
  narration none
  contains h

scene h as hook
  caption
    pt
      Sem título.
"#;
    let err =
        book::book(vec![("v.psefo".into(), vocab_src.clone()), ("vid.psefo".into(), bad_e610.into())], Some(&folder), false)
            .err()
            .unwrap();
    assert!(err.contains("E610"), "expected E610, got {err}");

    // E612: cue not found in scene caption
    let bad_e612 = r#"video v
  written_in pt
  format "9:16"
  narration none
  contains lim

scene lim as limits
  item pt "Sem causa" because pt "série observacional" cue pt "inexistente"
  caption
    pt
      Apenas números observados.
"#;
    let err =
        book::book(vec![("v.psefo".into(), vocab_src.clone()), ("vid.psefo".into(), bad_e612.into())], Some(&folder), false)
            .err()
            .unwrap();
    assert!(err.contains("E612"), "expected E612, got {err}");

    // E613: invalid UF on municipal_map
    let bad_e613_uf = r#"video v
  written_in pt
  format "9:16"
  narration none
  contains m

scene m as municipal_map
  uf "XX"
  figure shows voters for year 2026 by code as map "br-municipality"
    pt "Mapa"
    words code pt "Código"
  caption
    pt
      Mapa municipal.
"#;
    let err =
        book::book(vec![("v.psefo".into(), vocab_src.clone()), ("vid.psefo".into(), bad_e613_uf.into())], Some(&folder), false)
            .err()
            .unwrap();
    assert!(err.contains("E613"), "expected E613 for invalid UF, got {err}");

    // E613: data scene reading dataset without `public` source
    let vocab_no_pub = vocab_src.replace(
        "  public\n    institution pt \"TSE\" en \"TSE\"\n    survey pt \"Eleitorado\" en \"Electorate\"\n    covers 2022 to 2026\n",
        "",
    );
    let data_scene = r#"video v
  written_in pt
  format "9:16"
  narration none
  contains m

scene m as map
  figure shows voters for year 2026 by uf as map "br-uf"
    pt "Mapa"
    words uf pt "UF"
  caption
    pt
      Mapa estadual.
"#;
    let err = book::book(vec![("v.psefo".into(), vocab_no_pub), ("vid.psefo".into(), data_scene.into())], Some(&folder), false)
        .err()
        .unwrap();
    assert!(err.contains("E613"), "expected E613 for missing public source, got {err}");

    // E611: verdict state contradicts evaluated claim
    let bad_e611 = r#"video v
  written_in pt
  format "9:16"
  narration none
  contains vd

scene vd as verdict
  claim c_true
    voters for year 2026 of all places is 9508500
    source "TSE"
  statement pt "Total é {c_true}."
  of c_true
  state refuted
  caption
    pt
      O total foi {c_true}.
"#;
    let b = book::book(vec![("v.psefo".into(), vocab_src.clone()), ("vid.psefo".into(), bad_e611.into())], Some(&folder), false)
        .expect("parses");
    let err = book::check(&b, &folder).err().unwrap();
    assert!(err.contains("E611"), "expected E611 for contradicting verdict, got {err}");

    // E611: method scene with part > whole
    let bad_e611_method = r#"video v
  written_in pt
  format "9:16"
  narration none
  contains md

scene md as method
  claim big_part
    voters for year 2026 of all places is 9508500
    source "TSE"
  claim small_whole
    absent for year 2026 of all places is 1901700
    source "TSE"
  part big_part
  whole small_whole
  names part pt "A" rest pt "B"
  label pt "Proporção"
  caption
    pt
      A parte excede o todo.
"#;
    let b2 = book::book(vec![("v.psefo".into(), vocab_src), ("vid.psefo".into(), bad_e611_method.into())], Some(&folder), false)
        .expect("parses");
    let err2 = book::check(&b2, &folder).err().unwrap();
    assert!(err2.contains("E611"), "expected E611 for part > whole, got {err2}");
}
