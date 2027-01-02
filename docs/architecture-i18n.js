/* Multilingual dictionary for Psefo Interactive Architecture Diagram (7 languages) */
window.PSEFO_ARCH_I18N = {
  en: {
    tag: 'en',
    title: 'Psefo — Level-3 Compiler & Neuro-Symbolic Architecture',
    subtitle: 'Deterministic exact-rational claim verification · 189/189 + 42/42 conformance · 100% Rust · CLI / MCP / LSP',
    ui: {
      zout: 'Zoom out', zfit: 'Fit to view', zin: 'Zoom in',
      prev: 'Previous', play: 'Play', next: 'Next', restart: 'Restart',
      themeLight: 'Switch to light mode', themeDark: 'Switch to dark mode',
      fs: 'Fullscreen', dlsvg: 'Download SVG', dlpng: 'Download PNG',
      collapse: 'Hide controls', expand: 'Show controls', search: 'search nodes…',
      lang: 'Language'
    },
    legend: { external: 'external', process: 'process', datastore: 'data store', dataflow: 'data flow' },
    pillars: [
      { id: 'frontend', step: 2, label: 'Declarative front-end', tip: 'Off-side parser, lossless canonical formatter, and psefo/1 JSON AST schema.' },
      { id: 'static',   step: 3, label: 'Static gate',           tip: '46 stable codes E001–E701 block ambiguous rankings, units, and ties early.' },
      { id: 'kernel',   step: 4, label: 'Exact kernel',          tip: 'BigUint/Rat arithmetic, exact intervals, Kleene logic, and 4 SHA-256 prints.' },
      { id: 'rlvr',     step: 7, label: 'Pure-Rust RLVR',        tip: 'psefo neural detects claims, scores candidates in microseconds, and checks alignment.' }
    ],
    badges: { gate: '◆ GATE', async: 'async', sync: 'sync', phase: 'PHASE', fail: '✕ fail', start: '▶ start', end: '■ end' },
    nodes: {
      neural:     ['psefo neural (Rust)', 'L1 Detect · L2 RLVR · L3 Align'],
      source:     ['.psefo Source', 'Vocab · Claims · Questions'],
      prose:      ['Prose & Books', 'en · pt · es · fr · de · ja · zh'],
      jsonl:      ['Frozen JSONL', 'Tabular Snapshots · Zero SQL'],
      parser:     ['Parser & psefo/1 AST', 'Off-Side · Round-Trip · Schema'],
      decimals:   ['SHA-256 Pin & Intervals', 'Data Print · Exact ±1/(2·10^N)'],
      typecheck:  ['Type Checker', 'E001–E701 (41)'],
      evaluator:  ['Exact Rational Engine', 'BigUint/Rat · Kleene 3-Valued'],
      verdict:    ['4 Prints · Recheck · Verdict', 'SHA-256 · E501 · true / false / unproven'],
      interfaces: ['CLI · MCP · LSP', 'One Rust Program: psefo'],
      outside:    ['Outside Sources', 'BigQuery · PostgreSQL · Web'],
      ledger:     ['Signed Ledger', 'Merkle · Ed25519 + ML-DSA · Receipts']
    },
    edges: {
      e_src_jsonl: 'from "table"',
      e_src_parse: '.psefo text',
      e_prose_neural: 'raw prose',
      e_jsonl_dec: 'frozen rows',
      e_parse_type: 'canonical AST',
      e_neural_type: 'parsed candidate',
      e_dec_eval: 'exact values',
      e_type_eval: '[valid] AST',
      e_eval_verdict: 'exact rational',
      e_verdict_iface: 'JSON / stdio',
      e_rlvr_back: 'RLVR reward (+0.2/+0.3/+0.5)',
      e_out_jsonl: 'rows, if you allow it',
      e_verdict_ledger: 'what was checked'
    },
    steps: {
      s0: ['Overview: Symbolic Verification + RLVR', 'Level-3 Compiler & Pure-Rust Neuro-Symbolic Pipeline', 'Psefo compiles declarative claims (`.psefo`) against **frozen JSONL snapshots** through an **exact rational kernel** (`BigUint`/`Rat`) with **zero `f64` drift**, **46 static diagnostic codes (`E001`–`E701`)**, **4 SHA-256 prints**, and a **pure-Rust `psefo neural` RLVR loop**. Press **Next** (`→`) to walk through each stage.'],
      s1: ['1. Declarative Claims & Frozen Data', '.psefo Source → Parser + Frozen JSONL', 'Psefo separates **what a sentence states** (`.psefo`) from **frozen tabular snapshots** (`*.jsonl` pinned by SHA-256). The engine opens no database, executes no SQL, and never reads wall-clock time during evaluation.'],
      s2: ['2. Off-Side Parser & Canonical AST', '.psefo Source → Parser & psefo/1 AST → Type Checker', 'Parses indentation-delimited blocks, derived measures (`share_of`, `/`, `+`, `-`, rolling `over N`), bounded `join`s, series movements (`rise`/`fall`/`change`), Kleene `or`, `except`/`where`, and multilingual `psefo` passages (`E301`–`E305`). Guarantees **lossless round-trip**: `parse(format(parse(D))) == parse(D)`.'],
      s3: ['3. Static Type Checker (E001–E701)', 'Parser & AST → Type Checker → [valid] AST', 'Before touching any row, **46 stable diagnostic codes** reject missing universes (`E101`), undeclared ties (`E102`), unit/base/period mismatches (`E201`–`E202`), vacuous limits (`E205`), undeclared pre-rounding (`E213`), and unbacked prose numbers (`E305`).'],
      s4: ['4. Exact Rational & Kleene Engine', 'Frozen JSONL → SHA-256 Pin & Intervals → Exact Engine', 'Zero IEEE-754 `f64` drift. Every aggregation, ratio, percentage, and movement uses **reduced arbitrary-precision rationals (`BigUint`/`Rat`)**, exact half-away-from-zero decimal rounding, exact pre-rounded intervals `± 1/(2·10^N)` with `AffineRat` correlation cancellation, and **Kleene K3 / Belnap FOUR logic** (`true`, `false`, `unproven`, `both`).'],
      s5: ['5. 4 SHA-256 Prints & Level-3 Recheck', 'Exact Rational Engine → 4 Prints · Recheck · Verdict', 'Four canonical SHA-256 prints (`claim`, `measures`, `data`, `written`) drive **Level-3 incremental `recheck`** (42/42 conformance): classifies `same`, `moved`, `broken`, `unsettled`, detects engine drift (`E501`), and flags which multilingual passages require revision.'],
      s6: ['6. Single Native Binary: CLI, MCP & LSP', '4 Prints · Verdict → CLI · MCP · LSP', 'One Rust program, `psefo`, powers CI (`psefo check`, `ask`, `record`, `recheck`, `fmt`, `tree`, `schema`), coding agents via **Model Context Protocol** (`psefo mcp`), and IDEs via **Language Server Protocol** (`psefo lsp`).'],
      s7: ['7. Pure-Rust Neuro-Symbolic RLVR', 'Prose → psefo neural → Kernel → RLVR Reward', 'The verification kernel stays 100% symbolic, while **`psefo neural`** (100% Rust) adds 3 layers: **L1** multilingual claim-span detector, **L2** microsecond in-process RLVR oracle (`parse +0.2`, `type +0.3`, `eval +0.5`, `canonical +0.1`), and **L3** prose↔claim alignment verifier.'],
      s8: ['8. Rows Kept Outside', 'Outside Sources → rows_sha256 → Frozen Rows', 'The verifier opens no connection. The part **`source`** brings rows from **BigQuery**, **PostgreSQL** or a **CSV or JSON file of the web**, only from the hosts you name. Rows whose print is not the declared `rows_sha256` are refused (`E402`). `psefo draft` writes a first `.psefo` from an address, with a `?` where a person decides.'],
      s9: ['9. Signed Ledger & Receipts', '4 Prints · Verdict → Signed Ledger', '**`psefo ledger`** keeps what was checked in an append-only **RFC 6962 Merkle tree**, signed with **Ed25519** and a post-quantum signature, and gives receipts that anyone verifies offline with the key of the publisher. It proves what was checked and when it was signed; it does not prove that the rows are right.']
    }
  },
  pt: {
    tag: 'pt-BR',
    title: 'Psefo — Compilador Nível 3 & Arquitetura Neuro-Simbólica',
    subtitle: 'Verificação exata em racionais · conformidade 189/189 + 42/42 · 100% Rust · CLI / MCP / LSP',
    ui: {
      zout: 'Diminuir zoom', zfit: 'Ajustar à tela', zin: 'Aumentar zoom',
      prev: 'Anterior', play: 'Reproduzir', next: 'Próximo', restart: 'Reiniciar',
      themeLight: 'Mudar para tema claro', themeDark: 'Mudar para tema escuro',
      fs: 'Tela cheia', dlsvg: 'Baixar SVG', dlpng: 'Baixar PNG',
      collapse: 'Ocultar controles', expand: 'Mostrar controles', search: 'buscar nós…',
      lang: 'Idioma'
    },
    legend: { external: 'externo', process: 'processo', datastore: 'armazenamento', dataflow: 'fluxo de dados' },
    pillars: [
      { id: 'frontend', step: 2, label: 'Front-end declarativo', tip: 'Parser por indentação, formatador canônico sem perdas e schema JSON AST psefo/1.' },
      { id: 'static',   step: 3, label: 'Portão estático',       tip: '46 códigos estáveis E001–E701 bloqueiam rankings, unidades e empates ambíguos antes dos dados.' },
      { id: 'kernel',   step: 4, label: 'Núcleo exato',          tip: 'Aritmética BigUint/Rat, intervalos exatos, lógica de Kleene e 4 prints SHA-256.' },
      { id: 'rlvr',     step: 7, label: 'Loop RLVR (Rust)',      tip: 'psefo neural detecta claims, pontua candidatos em microssegundos e valida alinhamento.' }
    ],
    badges: { gate: '◆ PORTÃO', async: 'assíncrono', sync: 'síncrono', phase: 'ETAPA', fail: '✕ erro', start: '▶ início', end: '■ fim' },
    nodes: {
      neural:     ['psefo neural (Rust)', 'C1 Detectar · C2 RLVR · C3 Alinhar'],
      source:     ['Código .psefo', 'Vocabulário · Claims · Perguntas'],
      prose:      ['Prosa & Livros', 'en · pt · es · fr · de · ja · zh'],
      jsonl:      ['JSONL Congelado', 'Snapshots Tabulares · Sem SQL'],
      parser:     ['Parser & AST psefo/1', 'Indentação · Round-Trip · Schema'],
      decimals:   ['SHA-256 & Intervalos', 'Data Print · Exato ±1/(2·10^N)'],
      typecheck:  ['Verificador Estático', 'E001–E701 (41)'],
      evaluator:  ['Motor Racional Exato', 'BigUint/Rat · Lógica de Kleene'],
      verdict:    ['4 Prints · Recheck · Veredicto', 'SHA-256 · E501 · true / false / unproven'],
      interfaces: ['CLI · MCP · LSP', 'Um Programa em Rust: psefo'],
      outside:    ['Fontes Externas', 'BigQuery · PostgreSQL · Web'],
      ledger:     ['Ledger Assinado', 'Merkle · Ed25519 + ML-DSA · Recibos']
    },
    edges: {
      e_src_jsonl: 'from "tabela"',
      e_src_parse: 'texto .psefo',
      e_prose_neural: 'prosa bruta',
      e_jsonl_dec: 'linhas congeladas',
      e_parse_type: 'AST canônica',
      e_neural_type: 'candidato parseado',
      e_dec_eval: 'valores exatos',
      e_type_eval: 'AST [válida]',
      e_eval_verdict: 'racional exato',
      e_verdict_iface: 'JSON / stdio',
      e_rlvr_back: 'recompensa RLVR (+0.2/+0.3/+0.5)',
      e_out_jsonl: 'linhas, se você permitir',
      e_verdict_ledger: 'o que foi conferido'
    },
    steps: {
      s0: ['Visão Geral: Verificação Simbólica + RLVR', 'Compilador Nível 3 & Pipeline Neuro-Simbólico em Rust', 'O Psefo compila afirmações declarativas (`.psefo`) contra **snapshots JSONL congelados** em um **núcleo racional exato** (`BigUint`/`Rat`) sem desvio `f64`, com **46 códigos estáticos (`E001`–`E701`)**, **4 impressões SHA-256** e o loop RLVR em Rust puro (`psefo neural`). Clique em **Próximo** (`→`) para percorrer cada etapa.'],
      s1: ['1. Afirmações Declarativas & Dados Congelados', 'Código .psefo → Parser + JSONL Congelado', 'O Psefo separa **o que uma frase afirma** (`.psefo`) dos **snapshots tabulares congelados** (`*.jsonl` fixados por SHA-256). O motor não abre bancos, não executa SQL e nunca lê relógio durante a avaliação.'],
      s2: ['2. Parser por Indentação & AST Canônica', 'Código .psefo → Parser & AST psefo/1 → Verificador', 'Analisa blocos por indentação, medidas derivadas (`share_of`, `/`, `+`, `-`, média móvel `over N`), `join`s restritos, variações (`rise`/`fall`/`change`), `or` de Kleene, `except`/`where` e passagens multilíngues (`E301`–`E305`). Garante **round-trip sem perdas**: `parse(format(parse(D))) == parse(D)`.'],
      s3: ['3. Verificador Estático (E001–E701)', 'Parser & AST → Verificador → AST [válida]', 'Antes de ler uma única linha, **46 códigos estáveis** rejeitam universos ausentes (`E101`), empates não declarados (`E102`), choques de unidade/período (`E201`–`E202`), limites vazios (`E205`), pré-arredondamento omitido (`E213`) e números soltos na prosa (`E305`).'],
      s4: ['4. Motor Racional Exato & Lógica de Kleene', 'JSONL Congelado → SHA-256 & Intervalos → Motor Exato', 'Zero erro de ponto flutuante `f64`. Toda agregação, razão, percentual e variação usa **racionais reduzidos de precisão arbitrária (`BigUint`/`Rat`)**, arredondamento decimal exato, intervalos `± 1/(2·10^N)` com cancelamento afim `AffineRat`, e **lógica Kleene K3 / Belnap FOUR** (`true`, `false`, `unproven`, `both`).'],
      s5: ['5. 4 Prints SHA-256 & Recheck Nível 3', 'Motor Racional Exato → 4 Prints · Recheck · Veredicto', 'Quatro impressões SHA-256 (`claim`, `measures`, `data`, `written`) conduzem o **`recheck` incremental Nível 3** (42/42): classifica `same`, `moved`, `broken`, `unsettled`, detecta deriva do motor (`E501`) e aponta quais passagens precisam de revisão.'],
      s6: ['6. Binário Nativo Único: CLI, MCP & LSP', '4 Prints · Veredicto → CLI · MCP · LSP', 'Um único programa em Rust, o `psefo`, alimenta CI (`psefo check`, `ask`, `record`, `recheck`, `fmt`, `tree`, `schema`), agentes via **Model Context Protocol** (`psefo mcp`) e editores via **Language Server Protocol** (`psefo lsp`).'],
      s7: ['7. RLVR Neuro-Simbólico em Rust Puro', 'Prosa → psefo neural → Núcleo → Recompensa RLVR', 'O núcleo de verificação permanece 100% simbólico, enquanto **`psefo neural`** (100% Rust) adiciona 3 camadas: **C1** detector multilíngue de trechos factuais, **C2** oráculo RLVR em microssegundos (`parse +0.2`, `type +0.3`, `eval +0.5`, `canonical +0.1`) e **C3** alinhamento prosa↔afirmação.'],
      s8: ['8. Linhas Guardadas Fora', 'Fontes Externas → rows_sha256 → Linhas Congeladas', 'O verificador não abre conexão. A parte **`source`** traz linhas do **BigQuery**, do **PostgreSQL** ou de um **arquivo CSV ou JSON da web**, só dos endereços que você nomeia. Linhas cuja impressão não é o `rows_sha256` declarado são recusadas (`E402`). `psefo draft` escreve um primeiro `.psefo` a partir de um endereço, com `?` onde uma pessoa decide.'],
      s9: ['9. Ledger Assinado & Recibos', '4 Prints · Veredicto → Ledger Assinado', '**`psefo ledger`** guarda o que foi conferido em uma **árvore de Merkle RFC 6962** que só cresce, assinada com **Ed25519** e uma assinatura pós-quântica, e dá recibos que qualquer pessoa verifica offline com a chave de quem publicou. Prova o que foi conferido e assinado; não prova que as linhas estão certas.']
    }
  },
  es: {
    tag: 'es',
    title: 'Psefo — Compilador Nivel 3 y Arquitectura Neuro-Simbólica',
    subtitle: 'Verificación racional exacta · conformidad 189/189 + 42/42 · 100% Rust · CLI / MCP / LSP',
    ui: {
      zout: 'Alejar', zfit: 'Ajustar a vista', zin: 'Acercar',
      prev: 'Anterior', play: 'Reproducir', next: 'Siguiente', restart: 'Reiniciar',
      themeLight: 'Cambiar a tema claro', themeDark: 'Cambiar a tema oscuro',
      fs: 'Pantalla completa', dlsvg: 'Descargar SVG', dlpng: 'Descargar PNG',
      collapse: 'Ocultar controles', expand: 'Mostrar controles', search: 'buscar nodos…',
      lang: 'Idioma'
    },
    legend: { external: 'externo', process: 'proceso', datastore: 'almacén', dataflow: 'flujo de datos' },
    pillars: [
      { id: 'frontend', step: 2, label: 'Front-end declarativo', tip: 'Parser por sangría, formateador canónico sin pérdidas y schema JSON AST psefo/1.' },
      { id: 'static',   step: 3, label: 'Puerta estática',       tip: '46 códigos estables E001–E701 bloquean rankings, unidades y empates ambiguos.' },
      { id: 'kernel',   step: 4, label: 'Núcleo exacto',         tip: 'Aritmética BigUint/Rat, intervalos exactos, lógica de Kleene y 4 huellas SHA-256.' },
      { id: 'rlvr',     step: 7, label: 'Bucle RLVR (Rust)',     tip: 'psefo neural detecta afirmaciones, evalúa en microsegundos y verifica alineación.' }
    ],
    badges: { gate: '◆ PUERTA', async: 'asíncrono', sync: 'síncrono', phase: 'FASE', fail: '✕ fallo', start: '▶ inicio', end: '■ fin' },
    nodes: {
      neural:     ['psefo neural (Rust)', 'C1 Detectar · C2 RLVR · C3 Alinear'],
      source:     ['Fuente .psefo', 'Vocab · Afirmaciones · Preguntas'],
      prose:      ['Prosa y Libros', 'en · pt · es · fr · de · ja · zh'],
      jsonl:      ['JSONL Congelado', 'Tablas Inmutables · Sin SQL'],
      parser:     ['Parser y AST psefo/1', 'Indentación · Round-Trip · Schema'],
      decimals:   ['SHA-256 e Intervalos', 'Data Print · Exacto ±1/(2·10^N)'],
      typecheck:  ['Verificador de Tipos', 'E001–E701 (41)'],
      evaluator:  ['Motor Racional Exacto', 'BigUint/Rat · Lógica de Kleene'],
      verdict:    ['4 Prints · Recheck · Veredicto', 'SHA-256 · E501 · true / false / unproven'],
      interfaces: ['CLI · MCP · LSP', 'Un Programa en Rust: psefo'],
      outside:    ['Fuentes Externas', 'BigQuery · PostgreSQL · Web'],
      ledger:     ['Ledger Firmado', 'Merkle · Ed25519 + ML-DSA · Recibos']
    },
    edges: {
      e_src_jsonl: 'from "tabla"',
      e_src_parse: 'texto .psefo',
      e_prose_neural: 'prosa sin procesar',
      e_jsonl_dec: 'filas congeladas',
      e_parse_type: 'AST canónico',
      e_neural_type: 'candidato analizado',
      e_dec_eval: 'valores exactos',
      e_type_eval: 'AST [válido]',
      e_eval_verdict: 'racional exacto',
      e_verdict_iface: 'JSON / stdio',
      e_rlvr_back: 'recompensa RLVR (+0.2/+0.3/+0.5)',
      e_out_jsonl: 'filas, si lo permites',
      e_verdict_ledger: 'lo verificado'
    },
    steps: {
      s0: ['Resumen: Verificación Simbólica + RLVR', 'Compilador Nivel 3 y Pipeline Neuro-Simbólico en Rust', 'Psefo compila afirmaciones declarativas (`.psefo`) contra **instantáneas JSONL congeladas** en un **núcleo racional exacto** (`BigUint`/`Rat`) sin deriva `f64`, con **46 códigos estáticos (`E001`–`E701`)**, **4 huellas SHA-256** y el ciclo RLVR en Rust puro (`psefo neural`).'],
      s1: ['1. Afirmaciones Declarativas y Datos Congelados', 'Fuente .psefo → Parser + JSONL Congelado', 'Separa **lo que afirma una oración** (`.psefo`) de las **tablas congeladas** (`*.jsonl` fijadas con SHA-256). No abre bases de datos, no ejecuta SQL ni lee el reloj del sistema.'],
      s2: ['2. Parser por Indentación y AST Canónico', 'Fuente .psefo → Parser y AST → Verificador', 'Analiza medidas derivadas (`share_of`, `/`, `+`, `-`, `over N`), `join`s acotados, variaciones (`rise`/`fall`/`change`), `or` de Kleene, `except`/`where` y pasajes multilingües (`E301`–`E305`) con **ida y vuelta sin pérdida**.'],
      s3: ['3. Verificador Estático (E001–E701)', 'Parser y AST → Verificador → AST [válido]', 'Antes de leer una fila, **46 códigos estables** rechazan universos faltantes (`E101`), empates omitidos (`E102`), choques de unidad/periodo (`E201`–`E202`), prerredondeo no declarado (`E213`) y números sueltos (`E305`).'],
      s4: ['4. Motor Racional Exacto y Kleene', 'JSONL Congelado → Intervalos → Motor Exacto', 'Cero deriva IEEE-754 `f64`. Cada cálculo usa **racionales exactos (`BigUint`/`Rat`)**, intervalos `± 1/(2·10^N)` con cancelación afín `AffineRat`, y **lógica Kleene K3 / Belnap FOUR** (`true`, `false`, `unproven`, `both`).'],
      s5: ['5. 4 Huellas SHA-256 y Recheck Nivel 3', 'Motor Exacto → 4 Prints · Recheck · Veredicto', 'Cuatro huellas SHA-256 (`claim`, `measures`, `data`, `written`) impulsan el **`recheck` incremental Nivel 3** (42/42), clasificando `same`, `moved`, `broken`, `unsettled` y deriva del motor (`E501`).'],
      s6: ['6. Binario Nativo Único: CLI, MCP y LSP', '4 Prints · Veredicto → CLI · MCP · LSP', 'Un solo programa en Rust, `psefo`, impulsa CI (`psefo check`, `ask`, `recheck`, `fmt`, `tree`, `schema`), agentes via **MCP** (`psefo mcp`) e IDEs via **LSP** (`psefo lsp`).'],
      s7: ['7. RLVR Neuro-Simbólico en Rust Puro', 'Prosa → psefo neural → Núcleo → Recompensa RLVR', 'El núcleo permanece 100% simbólico mientras **`psefo neural`** aporta 3 capas en Rust: **C1** detector multilingüe, **C2** oráculo RLVR en microsegundos y **C3** verificación de alineación prosa↔afirmación.'],
      s8: ['8. Filas Guardadas Fuera', 'Fuentes Externas → rows_sha256 → Filas Congeladas', 'El verificador no abre conexiones. La parte **`source`** trae filas de **BigQuery**, **PostgreSQL** o un **archivo CSV o JSON de la web**, solo de los hosts que nombras. Se rechazan las filas cuya huella no es el `rows_sha256` declarado (`E402`). `psefo draft` escribe un primer `.psefo` desde una dirección, con `?` donde decide una persona.'],
      s9: ['9. Ledger Firmado y Recibos', '4 Prints · Veredicto → Ledger Firmado', '**`psefo ledger`** guarda lo verificado en un **árbol de Merkle RFC 6962** que solo crece, firmado con **Ed25519** y una firma poscuántica, y da recibos que cualquiera verifica sin conexión con la clave de quien publicó. Prueba lo que se verificó y firmó; no prueba que las filas sean correctas.']
    }
  },
  fr: {
    tag: 'fr',
    title: 'Psefo — Compilateur Niveau 3 & Architecture Neuro-Symbolique',
    subtitle: 'Vérification rationnelle exacte · conformité 189/189 + 42/42 · 100% Rust · CLI / MCP / LSP',
    ui: {
      zout: 'Dézoomer', zfit: 'Ajuster à la vue', zin: 'Zoomer',
      prev: 'Précédent', play: 'Lire', next: 'Suivant', restart: 'Recommencer',
      themeLight: 'Passer en mode clair', themeDark: 'Passer en mode sombre',
      fs: 'Plein écran', dlsvg: 'Télécharger SVG', dlpng: 'Télécharger PNG',
      collapse: 'Masquer contrôles', expand: 'Afficher contrôles', search: 'chercher des nœuds…',
      lang: 'Langue'
    },
    legend: { external: 'externe', process: 'processus', datastore: 'stockage', dataflow: 'flux de données' },
    pillars: [
      { id: 'frontend', step: 2, label: 'Frontal déclaratif',  tip: 'Analyseur off-side, formateur canonique sans perte et schéma JSON psefo/1.' },
      { id: 'static',   step: 3, label: 'Filtre statique',     tip: '46 codes stables E001–E701 rejettent classements, unités et égalités ambigus.' },
      { id: 'kernel',   step: 4, label: 'Noyau exact',         tip: 'Arithmétique BigUint/Rat, intervalles exacts, logique de Kleene et 4 empreintes SHA-256.' },
      { id: 'rlvr',     step: 7, label: 'Boucle RLVR (Rust)',  tip: 'psefo neural détecte les assertions, évalue en microsecondes et vérifie l’alignement.' }
    ],
    badges: { gate: '◆ PORTE', async: 'async', sync: 'sync', phase: 'PHASE', fail: '✕ échec', start: '▶ début', end: '■ fin' },
    nodes: {
      neural:     ['psefo neural (Rust)', 'C1 Détecter · C2 RLVR · C3 Aligner'],
      source:     ['Source .psefo', 'Vocab · Assertions · Questions'],
      prose:      ['Prose & Livres', 'en · pt · es · fr · de · ja · zh'],
      jsonl:      ['JSONL Figé', 'Instantanés Tabulaires · Zéro SQL'],
      parser:     ['Parseur & AST psefo/1', 'Indentation · Round-Trip · Schéma'],
      decimals:   ['Empreinte SHA-256 & Intervalles', 'Data Print · Exact ±1/(2·10^N)'],
      typecheck:  ['Vérificateur Statique', 'E001–E701 (41)'],
      evaluator:  ['Moteur Rationnel Exact', 'BigUint/Rat · Logique de Kleene'],
      verdict:    ['4 Empreintes · Recheck · Verdict', 'SHA-256 · E501 · true / false / unproven'],
      interfaces: ['CLI · MCP · LSP', 'Un Programme en Rust : psefo'],
      outside:    ['Sources Externes', 'BigQuery · PostgreSQL · Web'],
      ledger:     ['Registre Signé', 'Merkle · Ed25519 + ML-DSA · Reçus']
    },
    edges: {
      e_src_jsonl: 'from "table"',
      e_src_parse: 'texte .psefo',
      e_prose_neural: 'prose brute',
      e_jsonl_dec: 'lignes figées',
      e_parse_type: 'AST canonique',
      e_neural_type: 'candidat analysé',
      e_dec_eval: 'valeurs exactes',
      e_type_eval: 'AST [valide]',
      e_eval_verdict: 'rationnel exact',
      e_verdict_iface: 'JSON / stdio',
      e_rlvr_back: 'récompense RLVR (+0.2/+0.3/+0.5)',
      e_out_jsonl: 'lignes, si autorisé',
      e_verdict_ledger: 'ce qui a été vérifié'
    },
    steps: {
      s0: ['Vue d’ensemble : Vérification Symbolique + RLVR', 'Compilateur Niveau 3 & Pipeline Neuro-Symbolique Rust', 'Psefo compile des assertions déclaratives (`.psefo`) contre des **instantanés JSONL figés** via un **noyau rationnel exact** (`BigUint`/`Rat`), **46 codes statiques (`E001`–`E701`)**, **4 empreintes SHA-256** et une boucle RLVR pur Rust (`psefo neural`).'],
      s1: ['1. Assertions Déclaratives & Données Figées', 'Source .psefo → Parseur + JSONL Figé', 'Sépare **ce qu’affirme une phrase** (`.psefo`) des **tables figées** (`*.jsonl` scellées par SHA-256). Aucune base de données, aucun SQL, aucune lecture d’horloge.'],
      s2: ['2. Parseur par Indentation & AST Canonique', 'Source .psefo → Parseur & AST → Vérificateur', 'Analyse mesures dérivées (`share_of`, `/`, `+`, `-`, `over N`), jointures bornées `join`, variations (`rise`/`fall`/`change`), `or` de Kleene, `except`/`where` et passages multilingues (`E301`–`E305`) avec **aller-retour sans perte**.'],
      s3: ['3. Vérificateur Statique (E001–E701)', 'Parseur & AST → Vérificateur → AST [valide]', 'Avant de lire une ligne, **46 diagnostics stables** rejettent univers manquants (`E101`), égalités non déclarées (`E102`), incompatibilités d’unité/période (`E201`–`E202`), pré-arrondi omis (`E213`) et nombres isolés (`E305`).'],
      s4: ['4. Moteur Rationnel Exact & Kleene', 'JSONL Figé → Intervalles → Moteur Exact', 'Zéro dérive flottante `f64`. Chaque calcul utilise des **rationnels exacts (`BigUint`/`Rat`)**, des intervalles `± 1/(2·10^N)` avec annulation affine `AffineRat`, et la **logique Kleene K3 / Belnap FOUR** (`true`, `false`, `unproven`, `both`).'],
      s5: ['5. 4 Empreintes SHA-256 & Recheck Niveau 3', 'Moteur Exact → 4 Empreintes · Recheck · Verdict', 'Quatre empreintes SHA-256 (`claim`, `measures`, `data`, `written`) pilotent le **`recheck` incrémental Niveau 3** (42/42), classant `same`, `moved`, `broken`, `unsettled` et la dérive moteur (`E501`).'],
      s6: ['6. Binaire Natif Unique : CLI, MCP & LSP', '4 Empreintes · Verdict → CLI · MCP · LSP', 'Un seul programme en Rust, `psefo`, alimente la CI (`psefo check`, `ask`, `recheck`, `fmt`, `tree`, `schema`), les agents via **MCP** (`psefo mcp`) et les éditeurs via **LSP** (`psefo lsp`).'],
      s7: ['7. RLVR Neuro-Symbolique Pur Rust', 'Prose → psefo neural → Noyau → Récompense RLVR', 'Le noyau reste 100 % symbolique tandis que **`psefo neural`** ajoute 3 couches en Rust : **C1** détecteur multilingue, **C2** oracle RLVR en microsecondes et **C3** vérification d’alignement prose↔assertion.'],
      s8: ['8. Lignes Conservées Ailleurs', 'Sources Externes → rows_sha256 → Lignes Figées', 'Le vérificateur n’ouvre aucune connexion. La partie **`source`** apporte des lignes de **BigQuery**, de **PostgreSQL** ou d’un **fichier CSV ou JSON du web**, seulement depuis les hôtes que vous nommez. Les lignes dont l’empreinte n’est pas le `rows_sha256` déclaré sont refusées (`E402`). `psefo draft` écrit un premier `.psefo` à partir d’une adresse, avec un `?` là où une personne décide.'],
      s9: ['9. Registre Signé & Reçus', '4 Empreintes · Verdict → Registre Signé', '**`psefo ledger`** garde ce qui a été vérifié dans un **arbre de Merkle RFC 6962** en ajout seul, signé avec **Ed25519** et une signature post-quantique, et donne des reçus que chacun vérifie hors ligne avec la clé de l’éditeur. Il prouve ce qui a été vérifié et signé ; il ne prouve pas que les lignes sont justes.']
    }
  },
  de: {
    tag: 'de',
    title: 'Psefo — Level-3-Compiler & Neuro-Symbolische Architektur',
    subtitle: 'Exakte rationale Verifikation · 189/189 + 42/42 Konformität · 100% Rust · CLI / MCP / LSP',
    ui: {
      zout: 'Verkleinern', zfit: 'Einpassen', zin: 'Vergrößern',
      prev: 'Zurück', play: 'Abspielen', next: 'Weiter', restart: 'Neu starten',
      themeLight: 'Zum hellen Modus wechseln', themeDark: 'Zum dunklen Modus wechseln',
      fs: 'Vollbild', dlsvg: 'SVG herunterladen', dlpng: 'PNG herunterladen',
      collapse: 'Steuerung ausblenden', expand: 'Steuerung einblenden', search: 'Knoten suchen…',
      lang: 'Sprache'
    },
    legend: { external: 'extern', process: 'Prozess', datastore: 'Datenspeicher', dataflow: 'Datenfluss' },
    pillars: [
      { id: 'frontend', step: 2, label: 'Deklaratives Front-end', tip: 'Einrückungs-Parser, verlustfreier Formatierer und psefo/1-JSON-AST-Schema.' },
      { id: 'static',   step: 3, label: 'Statisches Gate',        tip: '46 stabile Codes E001–E701 blockieren mehrdeutige Rangfolgen, Einheiten und Gleichstände.' },
      { id: 'kernel',   step: 4, label: 'Exakter Kern',           tip: 'BigUint/Rat-Arithmetik, exakte Intervalle, Kleene-Logik und 4 SHA-256-Prints.' },
      { id: 'rlvr',     step: 7, label: 'Pure-Rust RLVR',         tip: 'psefo neural erkennt Aussagen, bewertet Kandidaten in Mikrosekunden und prüft Abgleich.' }
    ],
    badges: { gate: '◆ GATE', async: 'async', sync: 'sync', phase: 'PHASE', fail: '✕ Fehler', start: '▶ Start', end: '■ Ende' },
    nodes: {
      neural:     ['psefo neural (Rust)', 'S1 Erkennen · S2 RLVR · S3 Abgleich'],
      source:     ['.psefo-Quelltext', 'Vokabular · Aussagen · Fragen'],
      prose:      ['Prosa & Bücher', 'en · pt · es · fr · de · ja · zh'],
      jsonl:      ['Eingefrorenes JSONL', 'Tabellen-Snapshots · Kein SQL'],
      parser:     ['Parser & psefo/1 AST', 'Einrückung · Round-Trip · Schema'],
      decimals:   ['SHA-256 & Intervalle', 'Data Print · Exakt ±1/(2·10^N)'],
      typecheck:  ['Statischer Prüfer', 'E001–E701 (41)'],
      evaluator:  ['Exakte Rational-Engine', 'BigUint/Rat · Kleene-Logik'],
      verdict:    ['4 Prints · Recheck · Urteil', 'SHA-256 · E501 · true / false / unproven'],
      interfaces: ['CLI · MCP · LSP', 'Ein Rust-Programm: psefo'],
      outside:    ['Externe Quellen', 'BigQuery · PostgreSQL · Web'],
      ledger:     ['Signiertes Ledger', 'Merkle · Ed25519 + ML-DSA · Belege']
    },
    edges: {
      e_src_jsonl: 'from "Tabelle"',
      e_src_parse: '.psefo-Text',
      e_prose_neural: 'Rohprosa',
      e_jsonl_dec: 'eingefrorene Zeilen',
      e_parse_type: 'kanonischer AST',
      e_neural_type: 'geparster Kandidat',
      e_dec_eval: 'exakte Werte',
      e_type_eval: '[gültiger] AST',
      e_eval_verdict: 'exakte Rationale',
      e_verdict_iface: 'JSON / stdio',
      e_rlvr_back: 'RLVR-Reward (+0.2/+0.3/+0.5)',
      e_out_jsonl: 'Zeilen, wenn erlaubt',
      e_verdict_ledger: 'was geprüft wurde'
    },
    steps: {
      s0: ['Überblick: Symbolische Verifikation + RLVR', 'Level-3-Compiler & Pure-Rust Neuro-Symbolische Pipeline', 'Psefo kompiliert deklarative Aussagen (`.psefo`) gegen **eingefrorene JSONL-Snapshots** in einem **exakten rationalen Kern** (`BigUint`/`Rat`) ohne `f64`-Drift, mit **46 Diagnosecodes (`E001`–`E701`)**, **4 SHA-256-Prints** und der reinen Rust-RLVR-Schleife (`psefo neural`).'],
      s1: ['1. Deklarative Aussagen & Eingefrorene Daten', '.psefo-Quelltext → Parser + Eingefrorenes JSONL', 'Trennt **was ein Satz aussagt** (`.psefo`) von **eingefrorenen Tabellen** (`*.jsonl` per SHA-256 fixiert). Keine Datenbank, kein SQL, keine Systemuhr.'],
      s2: ['2. Einrückungs-Parser & Kanonischer AST', '.psefo-Quelltext → Parser & AST → Prüfer', 'Parst abgeleitete Kennzahlen (`share_of`, `/`, `+`, `-`, `over N`), beschränkte `join`s, Veränderungen (`rise`/`fall`/`change`), Kleene-`or`, `except`/`where` und mehrsprachige Passagen (`E301`–`E305`) mit **verlustfreiem Round-Trip**.'],
      s3: ['3. Statischer Typprüfer (E001–E701)', 'Parser & AST → Prüfer → [gültiger] AST', 'Bevor eine Zeile gelesen wird, weisen **46 stabile Codes** fehlende Grundgesamtheiten (`E101`), fehlende Gleichstandsregeln (`E102`), Einheiten-/Zeitraumfehler (`E201`–`E202`), nicht deklarierte Vorrundung (`E213`) und ungedeckte Zahlen (`E305`) zurück.'],
      s4: ['4. Exakte Rational- & Kleene-Engine', 'JSONL → SHA-256 & Intervalle → Exakte Engine', 'Kein IEEE-754-`f64`-Drift. Jede Berechnung nutzt **exakte Brüche (`BigUint`/`Rat`)**, exakte Intervalle `± 1/(2·10^N)` mit `AffineRat`-Korrelationskürzung und **Kleene-K3- / Belnap-FOUR-Logik** (`true`, `false`, `unproven`, `both`).'],
      s5: ['5. 4 SHA-256-Prints & Level-3-Recheck', 'Exakte Engine → 4 Prints · Recheck · Urteil', 'Vier SHA-256-Prints (`claim`, `measures`, `data`, `written`) steuern das **inkrementelle Level-3-`recheck`** (42/42), klassifizieren `same`, `moved`, `broken`, `unsettled` und erkennen Engine-Drift (`E501`).'],
      s6: ['6. Ein natives Binary: CLI, MCP & LSP', '4 Prints · Urteil → CLI · MCP · LSP', 'Ein einziges Rust-Programm, `psefo`, betreibt CI (`psefo check`, `ask`, `recheck`, `fmt`, `tree`, `schema`), Agenten via **MCP** (`psefo mcp`) und Editoren via **LSP** (`psefo lsp`).'],
      s7: ['7. Reines Rust Neuro-Symbolisches RLVR', 'Prosa → psefo neural → Kern → RLVR-Reward', 'Der Verifikationskern bleibt 100 % symbolisch, während **`psefo neural`** 3 Rust-Schichten bietet: **S1** mehrsprachige Erkennung, **S2** Mikrosekunden-RLVR-Orakel und **S3** Prosa↔Aussage-Abgleich.'],
      s8: ['8. Extern Gespeicherte Zeilen', 'Externe Quellen → rows_sha256 → Eingefrorene Zeilen', 'Der Prüfer öffnet keine Verbindung. Der Teil **`source`** holt Zeilen aus **BigQuery**, **PostgreSQL** oder einer **CSV- oder JSON-Datei im Web**, nur von den Hosts, die Sie nennen. Zeilen, deren Abdruck nicht dem deklarierten `rows_sha256` entspricht, werden abgelehnt (`E402`). `psefo draft` schreibt aus einer Adresse ein erstes `.psefo`, mit einem `?`, wo ein Mensch entscheidet.'],
      s9: ['9. Signiertes Ledger & Belege', '4 Prints · Urteil → Signiertes Ledger', '**`psefo ledger`** hält das Geprüfte in einem nur wachsenden **RFC-6962-Merkle-Baum** fest, signiert mit **Ed25519** und einer Post-Quanten-Signatur, und gibt Belege aus, die jeder offline mit dem Schlüssel des Herausgebers prüft. Es beweist, was geprüft und signiert wurde, nicht, dass die Zeilen stimmen.']
    }
  },
  ja: {
    tag: 'ja',
    title: 'Psefo — レベル3コンパイラ & ニューロシンボリック構成',
    subtitle: '厳密有理数検証 · 189/189 + 42/42 準拠 · 100% Rust · CLI / MCP / LSP',
    ui: {
      zout: '縮小', zfit: '全体表示', zin: '拡大',
      prev: '前へ', play: '再生', next: '次へ', restart: '最初から',
      themeLight: 'ライトテーマに切替', themeDark: 'ダークテーマに切替',
      fs: '全画面', dlsvg: 'SVG を保存', dlpng: 'PNG を保存',
      collapse: '操作を隠す', expand: '操作を表示', search: 'ノードを検索…',
      lang: '言語'
    },
    legend: { external: '外部', process: '処理', datastore: 'データストア', dataflow: 'データフロー' },
    pillars: [
      { id: 'frontend', step: 2, label: '宣言的フロントエンド', tip: 'インデント解析器、可逆正規フォーマッタ、psefo/1 JSON AST スキーマ。' },
      { id: 'static',   step: 3, label: '静的ゲート',           tip: '41種のコード E001–E701 が曖昧な順位・単位・同率規則を事前に拒否。' },
      { id: 'kernel',   step: 4, label: '厳密カーネル',         tip: 'BigUint/Rat 厳密計算、区間演算、Kleene 3値論理、4つの SHA-256 印。' },
      { id: 'rlvr',     step: 7, label: '純Rust RLVR',          tip: 'psefo neural が主張を検出し、マイクロ秒で評価・整合検証を実行。' }
    ],
    badges: { gate: '◆ ゲート', async: '非同期', sync: '同期', phase: 'フェーズ', fail: '✕ 失敗', start: '▶ 開始', end: '■ 終了' },
    nodes: {
      neural:     ['psefo neural (Rust)', 'L1 検出 · L2 RLVR · L3 整合'],
      source:     ['.psefo ソース', '語彙 · 主張 · 質問'],
      prose:      ['本文・書籍', 'en · pt · es · fr · de · ja · zh'],
      jsonl:      ['凍結 JSONL', '表スナップショット · SQL 不要'],
      parser:     ['パーサ & psefo/1 AST', 'インデント · 可逆変換 · スキーマ'],
      decimals:   ['SHA-256 固定 & 区間', 'データ印 · 厳密 ±1/(2·10^N)'],
      typecheck:  ['静的型検査器', 'E001–E701 (37種)'],
      evaluator:  ['厳密有理数エンジン', 'BigUint/Rat · Kleene 3値論理'],
      verdict:    ['4つの印 · Recheck · 判定', 'SHA-256 · E501 · true / false / unproven'],
      interfaces: ['CLI · MCP · LSP', '単一の Rust プログラム psefo'],
      outside:    ['外部ソース', 'BigQuery · PostgreSQL · Web'],
      ledger:     ['署名付き台帳', 'Merkle · Ed25519 + ML-DSA · 受領証']
    },
    edges: {
      e_src_jsonl: 'from "表"',
      e_src_parse: '.psefo テキスト',
      e_prose_neural: '生の本文',
      e_jsonl_dec: '凍結行データ',
      e_parse_type: '正規 AST',
      e_neural_type: '解析候補',
      e_dec_eval: '厳密値',
      e_type_eval: '[妥当] AST',
      e_eval_verdict: '厳密有理数',
      e_verdict_iface: 'JSON / stdio',
      e_rlvr_back: 'RLVR 報酬 (+0.2/+0.3/+0.5)',
      e_out_jsonl: '許可された行',
      e_verdict_ledger: '検証済みの内容'
    },
    steps: {
      s0: ['概要：シンボリック検証 + RLVR', 'レベル3コンパイラ & Pure-Rust ニューロシンボリック構成', 'Psefo は宣言的主張（`.psefo`）を**凍結 JSONL スナップショット**に対して**厳密有理数カーネル**（`BigUint`/`Rat`）で検証します。`f64` 誤差ゼロ、**41種の静的診断コード（`E001`–`E701`）**、**4つの SHA-256 印**、純 Rust の `psefo neural` RLVR ループを備えます。'],
      s1: ['1. 宣言的主張と凍結データ', '.psefo ソース → パーサ + 凍結 JSONL', '**文章の主張**（`.psefo`）と**凍結表データ**（SHA-256 で固定された `*.jsonl`）を分離します。DB 接続・SQL 実行・システム時刻参照は一切行いません。'],
      s2: ['2. インデントパーサと正規 AST', '.psefo ソース → パーサ & AST → 静的検査', '派生指標（`share_of`, `/`, `+`, `-`, `over N`）、有界 `join`、推移（`rise`/`fall`/`change`）、Kleene `or`、`except`/`where`、多言語本文（`E301`–`E305`）を解析し、**無損失ラウンドトリップ**を保証します。'],
      s3: ['3. 静的型検査器（E001–E701）', 'パーサ & AST → 静的検査 → [妥当] AST', '行データを1行も読む前に、**41種の安定コード**が母集団欠落（`E101`）、同率規則未指定（`E102`）、単位/期間不整合（`E201`–`E202`）、丸め未宣言（`E213`）、根拠なき数値（`E305`）を拒否します。'],
      s4: ['4. 厳密有理数 & Kleene 3値エンジン', '凍結 JSONL → 区間 → 厳密エンジン', 'IEEE-754 `f64` 誤差を排除。すべての集計・比率・変化を**任意精度既約有理数（`BigUint`/`Rat`）**、厳密区間 `± 1/(2·10^N)`・`AffineRat` 相関相殺、**Kleene K3 / Belnap FOUR 論理**（`true`, `false`, `unproven`, `both`）で評価します。'],
      s5: ['5. 4つの SHA-256 印 & レベル3 Recheck', '厳密エンジン → 4つの印 · Recheck · 判定', '4つの SHA-256 印（`claim`, `measures`, `data`, `written`）が**レベル3増分 `recheck`**（42/42）を駆動し、`same` / `moved` / `broken` / `unsettled` とエンジンドリフト（`E501`）を検出します。'],
      s6: ['6. 単一ネイティブバイナリ：CLI・MCP・LSP', '4つの印 · 判定 → CLI · MCP · LSP', '単一の Rust プログラム `psefo` が CI（`psefo check`, `ask`, `recheck`, `fmt`, `tree`, `schema`）、**MCP** サーバ（`psefo mcp`）、**LSP** サーバ（`psefo lsp`）を統合提供します。'],
      s7: ['7. 純 Rust ニューロシンボリック RLVR', '本文 → psefo neural → カーネル → RLVR 報酬', '検証カーネルは 100% シンボリックに保ちつつ、**`psefo neural`** が3層を追加：**L1** 多言語主張検出、**L2** マイクロ秒 RLVR オラクル、**L3** 本文↔主張の整合検証。'],
      s8: ['8. 外部に保管された行', '外部ソース → rows_sha256 → 凍結された行', '検証器は接続を開きません。**`source`** の部分が、指定したホストからのみ **BigQuery**、**PostgreSQL**、**Web 上の CSV・JSON ファイル**の行を読み取ります。宣言された `rows_sha256` と一致しない行は拒否されます（`E402`）。`psefo draft` はアドレスから最初の `.psefo` を書き、人が決める箇所に `?` を残します。'],
      s9: ['9. 署名付き台帳と受領証', '4つの印 · 判定 → 署名付き台帳', '**`psefo ledger`** は検証した内容を追記専用の **RFC 6962 Merkle 木**に記録し、**Ed25519** と耐量子署名で署名します。受領証は発行者の鍵があれば誰でもオフラインで検証できます。証明するのは検証と署名の事実であり、行の正しさではありません。']
    }
  },
  zh: {
    tag: 'zh-CN',
    title: 'Psefo — 三级编译器与神经符号架构',
    subtitle: '确定性精确有理数验证 · 189/189 + 42/42 合规 · 100% Rust · CLI / MCP / LSP',
    ui: {
      zout: '缩小', zfit: '适应视图', zin: '放大',
      prev: '上一步', play: '播放', next: '下一步', restart: '重新开始',
      themeLight: '切换为浅色主题', themeDark: '切换为深色主题',
      fs: '全屏', dlsvg: '下载 SVG', dlpng: '下载 PNG',
      collapse: '隐藏控制栏', expand: '显示控制栏', search: '搜索节点…',
      lang: '语言'
    },
    legend: { external: '外部', process: '处理', datastore: '数据存储', dataflow: '数据流' },
    pillars: [
      { id: 'frontend', step: 2, label: '声明式前端',   tip: '缩进解析器、无损规范格式化器与 psefo/1 JSON AST Schema。' },
      { id: 'static',   step: 3, label: '静态闸门',     tip: '41 个稳定诊断码 E001–E701 在读取数据前拦截歧义排名、单位与并列规则。' },
      { id: 'kernel',   step: 4, label: '精确符号内核', tip: 'BigUint/Rat 精确有理数、精确区间、Kleene 三值逻辑与 4 项 SHA-256 印记。' },
      { id: 'rlvr',     step: 7, label: '纯 Rust RLVR', tip: 'psefo neural 检测断言、微秒级评分候选并校验语义对齐。' }
    ],
    badges: { gate: '◆ 闸门', async: '异步', sync: '同步', phase: '阶段', fail: '✕ 失败', start: '▶ 开始', end: '■ 结束' },
    nodes: {
      neural:     ['psefo neural (Rust)', 'L1 检测 · L2 RLVR · L3 对齐'],
      source:     ['.psefo 源码', '词表 · 断言 · 提问'],
      prose:      ['正文与书籍', 'en · pt · es · fr · de · ja · zh'],
      jsonl:      ['冻结 JSONL', '表格快照 · 零 SQL'],
      parser:     ['解析器与 psefo/1 AST', '缩进语法 · 无损往返 · Schema'],
      decimals:   ['SHA-256 指纹与区间', '数据印记 · 精确 ±1/(2·10^N)'],
      typecheck:  ['静态类型检查器', 'E001–E701 (37项)'],
      evaluator:  ['精确有理数引擎', 'BigUint/Rat · Kleene 三值逻辑'],
      verdict:    ['4 项印记 · Recheck · 结论', 'SHA-256 · E501 · true / false / unproven'],
      interfaces: ['CLI · MCP · LSP', '单一 Rust 程序 psefo'],
      outside:    ['外部数据源', 'BigQuery · PostgreSQL · Web'],
      ledger:     ['签名账本', 'Merkle · Ed25519 + ML-DSA · 收据']
    },
    edges: {
      e_src_jsonl: 'from "数据表"',
      e_src_parse: '.psefo 文本',
      e_prose_neural: '原始正文',
      e_jsonl_dec: '冻结数据行',
      e_parse_type: '规范 AST',
      e_neural_type: '解析候选',
      e_dec_eval: '精确数值',
      e_type_eval: '[有效] AST',
      e_eval_verdict: '精确有理数',
      e_verdict_iface: 'JSON / stdio',
      e_rlvr_back: 'RLVR 奖励 (+0.2/+0.3/+0.5)',
      e_out_jsonl: '经允许的行',
      e_verdict_ledger: '已核验的内容'
    },
    steps: {
      s0: ['总览：符号验证 + RLVR', '三级编译器与纯 Rust 神经符号流水线', 'Psefo 将声明式断言（`.psefo`）对照**冻结的 JSONL 快照**在**精确有理数内核**（`BigUint`/`Rat`）中求值，彻底消除 `f64` 浮点漂移，提供 **41 个静态诊断码（`E001`–`E701`）**、**4 项 SHA-256 印记**及纯 Rust 的 `psefo neural` RLVR 闭环。'],
      s1: ['1. 声明式断言与冻结数据', '.psefo 源码 → 解析器 + 冻结 JSONL', '将**句子陈述的内容**（`.psefo`）与**冻结表格快照**（SHA-256 锁定的 `*.jsonl`）完全解耦。引擎不连接数据库、不执行 SQL，也不读取系统时钟。'],
      s2: ['2. 缩进解析器与规范 AST', '.psefo 源码 → 解析器与 AST → 静态检查器', '解析派生指标（`share_of`, `/`, `+`, `-`, `over N`）、有界 `join` 关联、时序变动（`rise`/`fall`/`change`）、Kleene `or`、`except`/`where` 与多语言段落（`E301`–`E305`），保证**无损往返**：`parse(format(parse(D))) == parse(D)`。'],
      s3: ['3. 静态类型检查器（E001–E701）', '解析器与 AST → 静态检查器 → [有效] AST', '在读取任何一行数据之前，**41 个稳定诊断码**会拦截缺失总体（`E101`）、未声明并列规则（`E102`）、单位/周期冲突（`E201`–`E202`）、未声明预舍入（`E213`）及无依据数字（`E305`）。'],
      s4: ['4. 精确有理数与 Kleene 三值引擎', '冻结 JSONL → 区间 → 精确引擎', '零 IEEE-754 `f64` 漂移。所有汇总、比率与变动均使用**任意精度约简有理数（`BigUint`/`Rat`）**、精确区间 `± 1/(2·10^N)` 与 `AffineRat` 相关相消，以及 **Kleene K3 / Belnap FOUR 逻辑**（`true`, `false`, `unproven`, `both`）。'],
      s5: ['5. 4 项 SHA-256 印记与三级 Recheck', '精确引擎 → 4 项印记 · Recheck · 结论', '四项规范 SHA-256 印记（`claim`, `measures`, `data`, `written`）驱动**三级增量 `recheck`**（42/42），精确区分 `same`、`moved`、`broken`、`unsettled` 与引擎漂移（`E501`）。'],
      s6: ['6. 单一原生二进制：CLI、MCP 与 LSP', '4 项印记 · 结论 → CLI · MCP · LSP', '单一 Rust 程序 `psefo` 同时提供 CI（`psefo check`, `ask`, `recheck`, `fmt`, `tree`, `schema`）、智能体 **MCP**（`psefo mcp`）与编辑器 **LSP**（`psefo lsp`）。'],
      s7: ['7. 纯 Rust 神经符号 RLVR', '正文 → psefo neural → 内核 → RLVR 奖励', '验证内核保持 100% 符号化，**`psefo neural`** 提供三层纯 Rust 能力：**L1** 多语言主张检测、**L2** 微秒级进程内 RLVR 奖励预言机，以及 **L3** 正文↔断言对齐校验。'],
      s8: ['8. 存放在外部的行', '外部数据源 → rows_sha256 → 冻结的行', '验证器不打开任何连接。**`source`** 部分只从您指定的主机读取 **BigQuery**、**PostgreSQL** 或**网络上的 CSV、JSON 文件**中的行。印记与声明的 `rows_sha256` 不符的行会被拒绝（`E402`）。`psefo draft` 可根据地址写出初稿 `.psefo`，在需要人决定之处留下 `?`。'],
      s9: ['9. 签名账本与收据', '4 项印记 · 结论 → 签名账本', '**`psefo ledger`** 将已核验的内容存入只增不改的 **RFC 6962 Merkle 树**，以 **Ed25519** 和后量子签名签署，并给出收据，任何人都可用发布者的密钥离线验证。它证明核验与签署的事实，不证明这些行本身正确。']
    }
  }
};
