// <psefo-architecture> — Self-contained Shadow DOM Web Component for Psefo's
// interactive Level-3 compiler & neuro-symbolic architecture walkthrough.
// Zero <iframe>, zero postMessage, zero font duplication, native page scroll,
// native Fullscreen API, and instant 7-language + dark/light sync via PsefoState.
(function (global) {
  'use strict';

  var DEFAULT_FLOW = {"type":"dataflow","title":"Psefo — Level-3 Compiler & Neuro-Symbolic Architecture","subtitle":"Deterministic exact-rational claim verification · 191/191 + 42/42 conformance · 100% Rust · CLI / MCP / LSP","direction":"TB","nodes":[{"id":"neural","label":"psefo neural (Rust)","sub":"L1 Detect · L2 RLVR · L3 Align","kind":"process","tone":"info"},{"id":"prose","label":"Prose & Books","sub":"en · pt · es · fr · de","kind":"external","tone":"neutral"},{"id":"source","label":".psefo Source","sub":"Vocab · Claims · Questions","kind":"external","tone":"accent"},{"id":"outside","label":"Outside Sources","sub":"BigQuery · PostgreSQL · Web","kind":"external","tone":"neutral"},{"id":"jsonl","label":"Frozen JSONL","sub":"Tabular Snapshots · Zero SQL","kind":"datastore","tone":"neutral"},{"id":"parser","label":"Parser & psefo/1 AST","sub":"Off-Side · Round-Trip · Schema","kind":"process","tone":"info"},{"id":"decimals","label":"SHA-256 Pin & Intervals","sub":"Data Print · Exact ±1/(2·10^N)","kind":"process","tone":"neutral"},{"id":"typecheck","label":"Type Checker","sub":"E001–E701 (41)","kind":"decision","tone":"warn"},{"id":"evaluator","label":"Exact Rational Engine","sub":"BigUint/Rat · Kleene 3-Valued","kind":"process","tone":"success"},{"id":"verdict","label":"4 Prints · Recheck · Verdict","sub":"SHA-256 · E501 · true / false / unproven","kind":"datastore","tone":"success"},{"id":"interfaces","label":"CLI · MCP · LSP","sub":"One Rust Program: psefo","kind":"end","tone":"accent"},{"id":"ledger","label":"Signed Ledger","sub":"Merkle · Ed25519 + ML-DSA · Receipts","kind":"datastore","tone":"success"}],"edges":[{"id":"e_src_jsonl","from":"source","to":"jsonl","label":"from \"table\"","kind":"flow","tone":"neutral"},{"id":"e_src_parse","from":"source","to":"parser","label":".psefo text","kind":"flow","tone":"accent"},{"id":"e_prose_neural","from":"prose","to":"neural","label":"raw prose","kind":"flow","tone":"info"},{"id":"e_jsonl_dec","from":"jsonl","to":"decimals","label":"frozen rows","kind":"flow","tone":"neutral"},{"id":"e_parse_type","from":"parser","to":"typecheck","label":"canonical AST","kind":"flow","tone":"warn"},{"id":"e_neural_type","from":"neural","to":"typecheck","label":"parsed candidate","kind":"branch","tone":"info"},{"id":"e_dec_eval","from":"decimals","to":"evaluator","label":"exact values","kind":"flow","tone":"neutral"},{"id":"e_type_eval","from":"typecheck","to":"evaluator","label":"[valid] AST","kind":"branch","tone":"success"},{"id":"e_eval_verdict","from":"evaluator","to":"verdict","label":"exact rational","kind":"flow","tone":"success"},{"id":"e_verdict_iface","from":"verdict","to":"interfaces","label":"JSON / stdio","kind":"async","tone":"accent"},{"id":"e_rlvr_back","from":"verdict","to":"neural","label":"RLVR reward (+0.2/+0.3/+0.5)","kind":"back","tone":"warn"},{"id":"e_out_jsonl","from":"outside","to":"jsonl","label":"rows, if you allow it","kind":"async","tone":"neutral"},{"id":"e_verdict_ledger","from":"verdict","to":"ledger","label":"what was checked","kind":"flow","tone":"success"}],"steps":[{"id":"s0","nodes":["neural","source","prose","jsonl","parser","decimals","typecheck","evaluator","verdict","interfaces","outside","ledger"],"edges":["e_src_jsonl","e_src_parse","e_prose_neural","e_jsonl_dec","e_parse_type","e_neural_type","e_dec_eval","e_type_eval","e_eval_verdict","e_verdict_iface","e_rlvr_back","e_out_jsonl","e_verdict_ledger"],"title":"Overview: Symbolic Verification + RLVR","flow":"Level-3 Compiler & Pure-Rust Neuro-Symbolic Pipeline","desc":"Psefo compiles declarative claims (`.psefo`) against **frozen JSONL snapshots** through an **exact rational kernel** (`BigUint`/`Rat`) with **zero `f64` drift**, **46 static diagnostic codes (`E001`–`E701`)**, **4 SHA-256 prints**, and a **pure-Rust `psefo neural` RLVR loop**. Press **Next** (`→`) to walk through each stage.","proof":{"repo":"https://github.com/psefias/psefo","path":"spec/STANDARD.md","ref":"main","lines":"1-45","text":"spec/STANDARD.md"},"code":"psefo check   book.psefo --data data/\npsefo ask     questions.psefo --data data/\npsefo recheck book.psefo --data data/\npsefo mcp | psefo lsp","codeLabel":"psefo (100% Rust · Apache-2.0)","tone":"accent","badge":"start"},{"id":"s1","nodes":["source","jsonl","parser"],"edges":["e_src_jsonl","e_src_parse"],"title":"1. Declarative Claims & Frozen Data","flow":".psefo Source → Parser + Frozen JSONL","desc":"Psefo separates **what a sentence states** (`.psefo`) from **frozen tabular snapshots** (`*.jsonl` pinned by SHA-256). The engine opens no database, executes no SQL, and never reads wall-clock time during evaluation.","proof":{"repo":"https://github.com/psefias/psefo","path":"spec/STANDARD.md","ref":"main","lines":"1-45","text":"spec/STANDARD.md:1-45"},"code":"claim beta.first\n  \"Beta\" is 1st highest\n  of 4 cities\n  by reading\n  without_ties","codeLabel":"chapter.psefo","tone":"accent","badge":"phase"},{"id":"s2","nodes":["source","parser","typecheck"],"edges":["e_src_parse","e_parse_type"],"title":"2. Off-Side Parser & Canonical AST","flow":".psefo Source → Parser & psefo/1 AST → Type Checker","desc":"Parses indentation-delimited blocks, derived measures (`share_of`, `/`, `+`, `-`, rolling `over N`), bounded `join`s, series movements (`rise`/`fall`/`change`), Kleene `or`, `except`/`where`, and multilingual `psefo` passages (`E301`–`E305`). Guarantees **lossless round-trip**: `parse(format(parse(D))) == parse(D)`.","proof":{"repo":"https://github.com/psefias/psefo","path":"src/parse.rs","ref":"main","lines":"1-60","text":"src/parse.rs"},"code":"psefo plateau\n  claim drop\n    fall in population\n      from year 2024 to year 2025\n      is 5045\n  en\n    In 2025, {drop} fewer.","codeLabel":"passage.psefo","tone":"info","badge":"phase"},{"id":"s3","nodes":["parser","typecheck","evaluator"],"edges":["e_parse_type","e_type_eval"],"title":"3. Static Type Checker (E001–E701)","flow":"Parser & AST → Type Checker → [valid] AST","desc":"Before touching any row, **46 stable diagnostic codes** reject missing universes (`E101`), undeclared ties (`E102`), unit/base/period mismatches (`E201`–`E202`), vacuous limits (`E205`), undeclared pre-rounding (`E213`), and unbacked prose numbers (`E305`).","proof":{"repo":"https://github.com/psefias/psefo","path":"src/rules.rs","ref":"main","lines":"1-45","text":"src/rules.rs + src/codes.rs"},"code":"north.psefo:3 E101:\n  \"lowest\" of which set?\n  Write: of 40 districts\n         in region \"North\"","codeLabel":"diagnostic","tone":"warn","badge":"gate"},{"id":"s4","nodes":["jsonl","decimals","evaluator"],"edges":["e_jsonl_dec","e_dec_eval"],"title":"4. Exact Rational & Kleene Engine","flow":"Frozen JSONL → SHA-256 Pin & Intervals → Exact Engine","desc":"Zero IEEE-754 `f64` drift. Every aggregation, ratio, percentage, and movement uses **reduced arbitrary-precision rationals (`BigUint`/`Rat`)**, exact half-away-from-zero decimal rounding, exact pre-rounded intervals `± 1/(2·10^N)` with **AffineRat correlation cancellation**, and **Kleene / Belnap $\\mathcal{FOUR}$ logic** (`true`, `false`, `unproven`, `both`).","proof":{"repo":"https://github.com/psefias/psefo","path":"src/value.rs","ref":"main","lines":"1-35","text":"src/value.rs (BigUint + Rat)"},"code":"// Exact at 17-digit trillion cents:\n999_999_999_999_999.01 + 0.02\n  == 999_999_999_999_999.03 // true\n499_999_999_999 / 1e12 < 50% // true","codeLabel":"tests/exact_arithmetic.rs","tone":"success","badge":"sync"},{"id":"s5","nodes":["evaluator","verdict"],"edges":["e_eval_verdict"],"title":"5. 4 SHA-256 Prints & Level-3 Recheck","flow":"Exact Rational Engine → 4 Prints · Recheck · Verdict","desc":"Four canonical SHA-256 prints (`claim`, `measures`, `data`, `written`) drive **Level-3 incremental `recheck`** (42/42 conformance): classifies `same`, `moved`, `broken`, `unsettled`, detects engine drift (`E501`), and flags which multilingual passages require revision.","proof":{"repo":"https://github.com/psefias/psefo","path":"src/recheck.rs","ref":"main","lines":"1-70","text":"src/recheck.rs (42/42)"},"code":"record beta.first\n  true at 2026-12-17T00:00:00Z\n  engine \"psefo 0.5.0\"\n  result \"position 1 of 4\"\n  print claim \"a1b2...\"","codeLabel":"record block","tone":"success","badge":"phase"},{"id":"s6","nodes":["verdict","interfaces"],"edges":["e_verdict_iface"],"title":"6. Single Native Binary: CLI, MCP & LSP","flow":"4 Prints · Verdict → CLI · MCP · LSP","desc":"One Rust program, `psefo`, powers CI (`psefo check [--data | --source]`, `ask`, `record`, `recheck`, `fmt`, `tree`, `schema`), coding agents via **Model Context Protocol** (`psefo mcp`), and IDEs via **Language Server Protocol** (`psefo lsp`).","proof":{"repo":"https://github.com/psefias/psefo","path":"src/lsp.rs","ref":"main","lines":"1-45","text":"src/mcp.rs + src/lsp.rs"},"code":"psefo check   book.psefo --data data/\npsefo ask     questions.psefo --data data/\npsefo recheck book.psefo --data data/\npsefo mcp  # stdio JSON-RPC 2.0\npsefo lsp  # diagnostics, hover, fmt","codeLabel":"cli","tone":"accent","badge":"async"},{"id":"s7","nodes":["prose","neural","typecheck","verdict"],"edges":["e_prose_neural","e_neural_type","e_rlvr_back"],"title":"7. Pure-Rust Neuro-Symbolic RLVR","flow":"Prose → psefo neural → Kernel → RLVR Reward","desc":"The verification kernel stays 100% symbolic, while **`psefo neural`** (100% pure Rust) adds 3 layers: **L1** multilingual claim-span detector, **L2** microsecond in-process RLVR oracle (`parse +0.2`, `type +0.3`, `eval +0.5`, `canonical +0.1`), and **L3** prose↔claim alignment verifier.","proof":{"repo":"https://github.com/psefias/psefo","path":"src/neural/reward.rs","ref":"main","lines":"1-50","text":"src/neural/reward.rs"},"code":"psefo neural detect prose.txt\npsefo neural reward cand.psefo\npsefo neural align --claim c.psefo","codeLabel":"psefo neural","tone":"warn","badge":"phase"},{"id":"s8","nodes":["outside","jsonl","decimals"],"edges":["e_out_jsonl","e_jsonl_dec"],"title":"8. Rows Kept Outside","flow":"Outside Sources → rows_sha256 → Frozen Rows","desc":"The verifier opens no connection. The part **`source`** brings rows from **BigQuery**, **PostgreSQL** or a **CSV or JSON file of the web**, only from the hosts you name. Rows whose print is not the declared `rows_sha256` are refused (`E402`). `psefo draft` writes a first `.psefo` from an address, with a `?` where a person decides.","proof":{"repo":"https://github.com/psefias/psefo","path":"src/source/mod.rs","ref":"main","lines":"1-40","text":"src/source/mod.rs"},"code":"psefo draft   ADDRESS --host NAME\npsefo compare book.psefo --host NAME\npsefo check   book.psefo --host NAME","codeLabel":"psefo source kinds: web, bigquery, postgres","tone":"accent","badge":"phase"},{"id":"s9","nodes":["verdict","ledger"],"edges":["e_verdict_ledger"],"title":"9. Signed Ledger & Receipts","flow":"4 Prints · Verdict → Signed Ledger","desc":"**`psefo ledger`** keeps what was checked in an append-only **RFC 6962 Merkle tree**, signed with **Ed25519** and a post-quantum signature, and gives receipts that anyone verifies offline with the key of the publisher. It proves what was checked and when it was signed; it does not prove that the rows are right.","proof":{"repo":"https://github.com/psefias/psefo","path":"src/ledger/mod.rs","ref":"main","lines":"1-40","text":"src/ledger/mod.rs"},"code":"psefo ledger commit book.psefo ...\npsefo ledger prove  --claim beta.first\npsefo ledger verify receipt.json ...","codeLabel":"psefo ledger","tone":"success","badge":"end"}],"autoplay":false,"stepMs":2600};

  var STYLES = `/* Shared chrome with the sequence player (StandaloneApp tokens): one dark/light
     switch driving --card-bg / --txt / --txt-muted / --border, plus the SVG
     palette (--navy/--orange/--msg/…). This player renders a LAYERED directed
     graph (workflow / data-flow / lifecycle) instead of lifelines. */
  :host,:host([data-theme="light"]){--bg:#f7f4ee;--grid:rgba(28,26,23,.045);--txt:#1c1a17;--txt-muted:#5d574f;--border:rgba(28,26,23,.16);--card-bg:rgba(251,250,246,.96);--pill-bg:#fbfaf6;--chrome-bg:#fbfaf6;--dot:rgba(28,26,23,.12);--chip-bg:rgba(93,87,79,.12);--navy:#1f3f8f;--orange:#c98a1e;--msg:#2f4a63;--ret:#7a746a;--accent:#c98a1e;--info:#1f3f8f;--success:#155e38;--warn:#985a0b;--danger:#9c2b21;--neutral:#5d574f;--nodebg:#ffffff;--codebg:#f1ede4;--syn-kw:#1f3f8f;--syn-str:#15623b;--syn-num:#985a0b;--syn-key:#3a2373;--syn-slot:#9c3318;--syn-cmd:#1f3f8f;--syn-sub:#0f626a;--syn-cmt:#6c655b;--syn-op:#5a5248}
:host([data-theme="dark"]){--bg:#111111;--grid:rgba(247,244,238,.04);--txt:#f7f4ee;--txt-muted:#aaa49a;--border:rgba(247,244,238,.14);--card-bg:rgba(26,26,26,.94);--pill-bg:#1a1a1a;--chrome-bg:#1a1a1a;--dot:rgba(247,244,238,.14);--chip-bg:rgba(170,164,154,.14);--navy:#2b3a4d;--orange:#d9a74e;--msg:#8fb2da;--ret:#8a857c;--accent:#d9a74e;--info:#9fb6ea;--success:#6dd39b;--warn:#e5b967;--danger:#f08b82;--neutral:#9c968c;--nodebg:#1a1a1a;--codebg:#141414;--syn-kw:#9fb6ea;--syn-str:#74d69f;--syn-num:#e6b863;--syn-key:#c9b8f5;--syn-slot:#f2998e;--syn-cmd:#9fb6ea;--syn-sub:#6fd2d6;--syn-cmt:#8b857b;--syn-op:#9c958b}
  *{box-sizing:border-box}
  /* Accessibility: honor the OS "reduce motion" setting (JS transforms check
     PREFERS_REDUCED too). */
  @media (prefers-reduced-motion: reduce){
    *,*::before,*::after{animation-duration:.001ms!important;animation-iteration-count:1!important;transition-duration:.001ms!important}
  }
  :host{display:block;position:relative;width:100%;height:100%;overflow:hidden;background:var(--bg);color:var(--txt);font-family:'Psefia Sans',system-ui,-apple-system,sans-serif;outline:none}
  :host(:fullscreen){width:100vw;height:100vh}
  .arch-root{position:relative;width:100%;height:100%;overflow:hidden;background:var(--bg);color:var(--txt)}
  .stage{position:absolute;inset:0;overflow:hidden;cursor:grab;user-select:none;touch-action:pan-y pinch-zoom;background:
    linear-gradient(90deg,var(--grid) 1px,transparent 1px) 0 0/40px 40px,
    linear-gradient(0deg,var(--grid) 1px,transparent 1px) 0 0/40px 40px}
  .stage.grabbing{cursor:grabbing}
  .stage svg{transform-origin:0 0;font-family:'Psefia Sans',system-ui,-apple-system,sans-serif}
  .stage svg text{font-family:'Psefia Sans',system-ui,-apple-system,sans-serif}

  /* ── floating narration card ── */
  .card{position:absolute;top:56px;left:20px;z-index:20;width:360px;max-width:calc(100% - 40px);
    max-height:calc(100% - 124px);overflow:auto;border:1px solid var(--border);border-radius:16px;
    background:var(--card-bg);backdrop-filter:blur(12px);box-shadow:0 12px 34px rgba(0,0,0,.20),0 2px 10px rgba(0,0,0,.14);
    padding:18px 22px;color:var(--txt)}
  @media (max-width: 959px){ .card{top:16px;max-height:calc(100% - 96px)} }
  .rail{display:flex;gap:5px;margin-bottom:14px}
  .rail i{height:5px;flex:1;border-radius:4px;background:var(--dot);transition:background .3s}
  .rail i.on{background:var(--orange)}
  .cardhead{display:flex;align-items:center;gap:8px;margin-bottom:11px;min-height:22px}
  .counter{margin-left:auto;font-size:11px;font-family:'Psefia Mono',ui-monospace,Menlo,Consolas,monospace;color:var(--txt-muted)}
  .card .title{font-size:19px;font-weight:700;line-height:1.25;margin-bottom:6px}
  .card .flow{font-size:12.5px;color:var(--txt-muted);margin-bottom:11px}
  .card .parties{display:flex;flex-wrap:wrap;align-items:center;gap:5px;margin-bottom:11px}
  .card .parties .pchip{display:inline-flex;align-items:center;gap:5px;font-size:11px;font-weight:600;padding:2px 8px 2px 5px;border-radius:11px;background:color-mix(in srgb,var(--txt) 7%,transparent);border:1px solid var(--border);color:var(--txt-muted)}
  .card .parties .pchip .pico{width:15px;height:15px;flex:none;object-fit:contain;border-radius:3px}
  .card .parties .pchip .pdot{width:9px;height:9px;flex:none;border-radius:50%}
  .card .parties .pchip.on{background:var(--orange);border-color:var(--orange);color:#16191f}
  .card .parties .pchip.on .pico{background:#fff}
  .card .parties .parr{color:var(--txt-muted);font-size:12px;font-weight:700}
  .card .desc{font-size:13.5px;line-height:1.6;color:var(--txt-muted);margin-bottom:11px}
  .card .proof{background:color-mix(in srgb,var(--txt) 6%,transparent);border:1px solid var(--border);border-radius:8px;padding:10px 12px;font-size:12px;line-height:1.5;color:var(--txt)}
  .card .proof a{color:var(--info);text-decoration:none}
  .card .proof a:hover{text-decoration:underline}
  .card .codeblk{margin-top:10px;border:1px solid var(--border);border-radius:8px;overflow:hidden;background:var(--codebg)}
  .card .codeblk .hd{background:color-mix(in srgb,var(--txt) 6%,transparent);color:var(--txt-muted);font-size:10.5px;letter-spacing:.05em;text-transform:uppercase;padding:5px 10px;border-bottom:1px solid var(--border)}
  .card .codeblk pre{margin:0;padding:10px 12px;font-family:'Psefia Mono',ui-monospace,Menlo,Consolas,monospace;font-size:11.5px;line-height:1.55;overflow:auto;white-space:pre;color:var(--txt)}
  .tok-kw{color:var(--syn-kw);font-weight:600}
  .tok-str{color:var(--syn-str)}
  .tok-num{color:var(--syn-num);font-weight:500}
  .tok-key{color:var(--syn-key);font-weight:500}
  .tok-slot{color:var(--syn-slot);font-weight:600}
  .tok-cmd{color:var(--syn-cmd);font-weight:700}
  .tok-sub{color:var(--syn-sub);font-weight:600}
  .tok-cmt{color:var(--syn-cmt);font-style:italic}
  .tok-op{color:var(--syn-op)}
  .tok-prompt{color:var(--syn-cmt);user-select:none}
  code{background:color-mix(in srgb,var(--txt) 8%,transparent);border:1px solid var(--border);border-radius:4px;padding:1px 5px;font-family:'Psefia Mono',ui-monospace,Menlo,Consolas,monospace;font-size:11.5px}
  .badge{display:inline-flex;align-items:center;gap:5px;font-size:11px;font-weight:700;padding:3px 10px;border-radius:20px}
  .b-gate{color:var(--warn);background:color-mix(in srgb,var(--warn) 15%,transparent)}
  .b-async,.b-sync,.b-phase{color:var(--info);background:color-mix(in srgb,var(--info) 15%,transparent)}
  .b-fail{color:var(--danger);background:color-mix(in srgb,var(--danger) 15%,transparent)}
  .b-start{color:var(--success);background:color-mix(in srgb,var(--success) 15%,transparent)}
  .b-end{color:var(--neutral);background:color-mix(in srgb,var(--neutral) 18%,transparent)}
  .legend{margin-top:14px;padding-top:12px;border-top:1px solid var(--border);font-size:11px;color:var(--txt-muted);display:flex;gap:10px 14px;flex-wrap:wrap}
  .legend span{display:inline-flex;align-items:center;gap:5px}
  .legend svg{display:block}

  /* ── full-width docked bottom chrome bar matching outer title bar ── */
  .pill{position:absolute;bottom:0;left:0;right:0;z-index:30;display:flex;align-items:center;gap:6px;
    width:100%;padding:8px 16px;border:0;border-top:1px solid var(--border);border-radius:0;
    background:var(--chrome-bg);box-shadow:none;flex-wrap:nowrap;white-space:nowrap;justify-content:center;overflow:visible}
  @media (max-width: 780px){
    .pill{flex-wrap:wrap;padding:8px 10px;gap:5px}
  }
  /* ── full-width docked 4-pillar stage bar directly below outer title bar ── */
  .stagebar{position:absolute;top:0;left:0;right:0;z-index:25;display:flex;align-items:center;justify-content:center;gap:6px;
    width:100%;padding:6px 16px;border:0;border-bottom:1px solid var(--border);border-radius:0;
    background:var(--chrome-bg);box-shadow:none;overflow-x:auto;scrollbar-width:none}
  .stagebar::-webkit-scrollbar{display:none}
  @media (max-width: 959px){ .stagebar{display:none} }
  .sbtn{height:28px;padding:0 10px;border:1px solid transparent;border-radius:8px;background:transparent;color:var(--txt-muted);
    font-family:'Psefia Sans',system-ui,sans-serif;font-size:12px;font-weight:600;cursor:pointer;display:inline-flex;align-items:center;gap:6px;white-space:nowrap;transition:all .15s}
  .sbtn:hover{color:var(--txt);background:color-mix(in srgb,var(--txt) 6%,transparent)}
  .sbtn.on{color:var(--txt);background:color-mix(in srgb,var(--txt) 9%,transparent);border-color:var(--border)}
  .sbtn .sdot{width:7px;height:7px;border-radius:50%;flex:none}
  .pill .sep{width:1px;height:18px;background:var(--border);margin:0 3px;flex:none}
  .pilltitle{display:none}
  .pbtn{height:32px;padding:0 9px;border:1px solid var(--border);border-radius:8px;background:transparent;color:var(--txt);
    font-family:'Psefia Sans',system-ui,sans-serif;font-size:12.5px;font-weight:600;cursor:pointer;display:inline-flex;align-items:center;justify-content:center;gap:5px;transition:background .15s,border-color .15s}
  .pbtn:hover:not(:disabled){background:color-mix(in srgb,var(--txt) 8%,transparent);border-color:color-mix(in srgb,var(--txt) 32%,transparent)}
  .pbtn:disabled{opacity:.35;cursor:default}
  .pbtn.play.on{border-color:var(--orange);color:var(--orange);background:color-mix(in srgb,var(--orange) 12%,transparent)}
  .pbtn.theme-btn{width:32px;height:32px;padding:0;border-radius:9999px;border-color:color-mix(in srgb,var(--txt) 34%,transparent)}
  .pbtn.theme-btn:hover{border-color:var(--txt)}
  .pbtn.lang-btn{height:32px;padding:0 9px;border-radius:9999px;font-family:'Psefia Mono',ui-monospace,monospace;font-size:11.5px;border-color:color-mix(in srgb,var(--txt) 34%,transparent)}
  .langwrap{position:relative;display:inline-flex;align-items:center}
  .langpop{position:absolute;bottom:42px;right:0;z-index:50;width:250px;padding:8px;border:1px solid var(--border);border-radius:12px;background:var(--pill-bg);backdrop-filter:blur(12px);box-shadow:0 12px 30px rgba(0,0,0,.24);display:grid;grid-template-columns:1fr 1fr;gap:4px}
  .langpop[hidden]{display:none}
  .langopt{border:1px solid transparent;border-radius:8px;background:transparent;color:var(--txt);padding:6px 8px;text-align:left;cursor:pointer;font-family:'Psefia Sans',system-ui,sans-serif;display:flex;flex-direction:column;gap:1px}
  .langopt:hover{background:color-mix(in srgb,var(--txt) 8%,transparent)}
  .langopt[aria-pressed="true"]{border-color:var(--orange);background:color-mix(in srgb,var(--orange) 14%,transparent)}
  .langopt strong{font-size:12px;font-weight:700}
  .langopt span{font-size:10px;color:var(--txt-muted);font-family:'Psefia Mono',ui-monospace,monospace}
  .pill svg{width:15px;height:15px;fill:none;stroke:currentColor;stroke-width:1.9}
  .spdwrap{display:flex;align-items:center;gap:5px;font-family:'Psefia Mono',ui-monospace,monospace;font-size:11px;color:var(--txt-muted)}
  .spdwrap input[type=range]{width:62px;accent-color:var(--orange)}
  .expandbtn{position:absolute;bottom:12px;right:16px;left:auto;transform:none;z-index:30;width:36px;height:36px;border-radius:9999px;
    border:1px solid var(--border);background:var(--chrome-bg);color:var(--txt);font-size:13px;cursor:pointer;
    box-shadow:0 4px 14px rgba(0,0,0,.16)}

  /* ── nodes ── */
  .node{transition:opacity .35s ease}
  .node .box{fill:var(--nodebg);stroke:var(--accent);stroke-width:2;transition:stroke .25s,stroke-width .25s}
  .node.k-start .box,.node.k-initial .box{stroke:var(--success)}
  .node.k-initial .box{fill:var(--success)}
  .node.k-final .fillinner{fill:var(--neutral)}
  .node.k-final .box,.node.k-end .box{stroke:var(--neutral)}
  .node.k-decision .box,.node.k-choice .box{stroke:var(--warn)}
  .node.k-datastore .box,.node.k-wait .box{stroke:var(--info)}
  .node.k-external .box{stroke:var(--neutral)}
  .node .subbar{stroke:var(--accent);stroke-width:2}
  .node .boxlip{stroke:var(--info);stroke-width:2;fill:none}
  .node .nlabel{fill:var(--txt);font-size:13px;font-weight:700}
  .node .nsub{fill:var(--txt-muted);font-size:11px}
  .node .mk{fill:var(--txt);font-size:12px;font-weight:700}
  .node.dim{opacity:.2}
  .node.active .box{stroke:var(--active,#ff9900);stroke-width:3.4;filter:drop-shadow(0 0 6px color-mix(in srgb,var(--active,#ff9900) 55%,transparent))}
  .node.searchhit .box{stroke:var(--info);stroke-width:3}
  .node.searchhit .nlabel{font-weight:800}

  /* ── edges ── */
  .edge path.line{fill:none;stroke:var(--msg);stroke-width:2;transition:stroke .25s,stroke-width .25s,opacity .3s}
  .edge.k-back path.line,.edge.dashed path.line{stroke:var(--ret);stroke-dasharray:6 5}
  .edge.k-async path.line{stroke:var(--info)}
  .edge .elbl{font-size:11px;fill:var(--txt)}
  .edge .elblbg{fill:var(--card-bg);opacity:.92}
  .edge.dim{opacity:.14}
  .edge.active path.line{stroke:var(--active,#ff9900);stroke-width:3.4;filter:drop-shadow(0 0 4px color-mix(in srgb,var(--active,#ff9900) 55%,transparent))}
  .edge.active .elbl{font-weight:700}

  /* search overlay ('/') */
  .seqsearch{position:absolute;top:14px;left:50%;transform:translateX(-50%);z-index:40;display:none;
    align-items:center;gap:8px;padding:7px 10px;border:1px solid var(--border);border-radius:11px;
    background:var(--pill-bg);backdrop-filter:blur(12px);box-shadow:0 8px 24px rgba(0,0,0,.28)}
  .seqsearch.on{display:flex}
  .seqsearch input{background:transparent;border:none;outline:none;color:var(--txt);font:inherit;font-size:13px;width:190px}
  .seqsearch .cnt{font-size:11px;color:var(--txt-muted);min-width:34px;text-align:right}`;

  var TEMPLATE = `<div class="arch-root" id="archRoot">
<div class="stage" id="stage"><svg id="svg" xmlns="http://www.w3.org/2000/svg"></svg></div>

<!-- top 4-pillar interactive stage bar -->
<div class="stagebar" id="stagebar" role="tablist" aria-label="Architecture stages">
  <button type="button" class="sbtn" data-pillar="frontend" data-step="2"><span class="sdot" style="background:var(--accent)"></span><span class="slbl">Declarative front-end</span></button>
  <button type="button" class="sbtn" data-pillar="static" data-step="3"><span class="sdot" style="background:var(--warn)"></span><span class="slbl">Static gate</span></button>
  <button type="button" class="sbtn" data-pillar="kernel" data-step="4"><span class="sdot" style="background:var(--success)"></span><span class="slbl">Exact kernel</span></button>
  <button type="button" class="sbtn" data-pillar="rlvr" data-step="7"><span class="sdot" style="background:var(--info)"></span><span class="slbl">Pure-Rust RLVR</span></button>
</div>

<!-- floating narration card -->
<div class="card" id="card">
  <div class="rail" id="rail"></div>
  <div class="cardhead"><span id="badge"></span><span class="counter" id="stepno">1 / 1</span></div>
  <div class="title" id="ptitle">Press Play to walk through the flow.</div>
  <div class="parties" id="pparties" style="display:none"></div>
  <div class="flow" id="pflow" style="display:none"></div>
  <div class="desc" id="pdesc" style="display:none"></div>
  <div class="proof" id="pproof" style="display:none"></div>
  <div class="codeblk" id="pcode" style="display:none"><div class="hd" id="pcodehd"></div><pre id="pcodepre"></pre></div>
  <div class="legend" id="legend"></div>
</div>

<!-- floating pill toolbar -->
<div class="pill" id="pill">
  <div class="pilltitle"><div class="t" id="h-title"></div><div class="s" id="h-sub"></div></div>
  <button class="pbtn" id="zout" title="Zoom out"><svg viewBox="0 0 24 24"><circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3M8 11h6"/></svg></button>
  <button class="pbtn" id="zfit" title="Fit to view"><svg viewBox="0 0 24 24"><path d="M3.75 3.75v4.5m0-4.5h4.5m-4.5 0L9 9m11.25-5.25v4.5m0-4.5h-4.5m4.5 0L15 9m-11.25 11.25v-4.5m0 4.5h4.5m-4.5 0L9 15m11.25 5.25v-4.5m0 4.5h-4.5m4.5 0L15 15"/></svg></button>
  <button class="pbtn" id="zin" title="Zoom in"><svg viewBox="0 0 24 24"><circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3M11 8v6m-3-3h6"/></svg></button>
  <span class="sep"></span>
  <button class="pbtn" id="prev" title="Previous"><svg viewBox="0 0 24 24" stroke-linecap="round" stroke-linejoin="round"><path d="m15 18-6-6 6-6"/></svg></button>
  <button class="pbtn play" id="play" title="Play"><svg viewBox="0 0 24 24" fill="currentColor" stroke="none"><path d="M8 5v14l11-7z"/></svg></button>
  <button class="pbtn" id="next" title="Next"><svg viewBox="0 0 24 24" stroke-linecap="round" stroke-linejoin="round"><path d="m9 18 6-6-6-6"/></svg></button>
  <button class="pbtn" id="restart" title="Restart"><svg viewBox="0 0 24 24" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12a9 9 0 1 0 3-6.7L3 8"/><path d="M3 3v5h5"/></svg></button>
  <span class="sep"></span>
  <span class="spdwrap"><input type="range" id="speed" min="400" max="2600" value="1500" step="100"><span id="spd">1.5s</span></span>
  <span class="sep"></span>
  <span class="langwrap">
    <button class="pbtn lang-btn" id="langbtn" title="Language" aria-haspopup="true" aria-expanded="false"><span id="langcode">en</span></button>
    <div class="langpop" id="langpop" hidden>
      <button type="button" class="langopt" data-lang="en"><strong>English</strong><span>en</span></button>
      <button type="button" class="langopt" data-lang="pt"><strong>Português</strong><span>pt-BR</span></button>
      <button type="button" class="langopt" data-lang="es"><strong>Español</strong><span>es</span></button>
      <button type="button" class="langopt" data-lang="fr"><strong>Français</strong><span>fr</span></button>
      <button type="button" class="langopt" data-lang="de"><strong>Deutsch</strong><span>de</span></button>
      <button type="button" class="langopt" data-lang="ja"><strong>日本語</strong><span>ja</span></button>
      <button type="button" class="langopt" data-lang="zh"><strong>简体中文</strong><span>zh-CN</span></button>
    </div>
  </span>
  <button class="pbtn theme-btn" id="theme" title="Toggle theme" aria-label="Toggle theme"><svg viewBox="0 0 24 24" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/></svg></button>
  <button class="pbtn" id="fs" title="Fullscreen"><svg viewBox="0 0 24 24" stroke-linecap="round" stroke-linejoin="round"><path d="M8 3H5a2 2 0 0 0-2 2v3m18 0V5a2 2 0 0 0-2-2h-3M3 16v3a2 2 0 0 0 2 2h3m13-5v3a2 2 0 0 1-2 2h-3"/></svg></button>
  <button class="pbtn" id="dlsvg" title="Download SVG">SVG</button>
  <button class="pbtn" id="dlpng" title="Download PNG">PNG</button>
  <span class="sep"></span>
  <button class="pbtn" id="collapse" title="Hide controls"><svg viewBox="0 0 24 24" stroke-linecap="round" stroke-linejoin="round"><path d="m6 9 6 6 6-6"/></svg></button>
</div>
<button class="expandbtn" id="expand" style="display:none" title="Show controls">&#9650;</button>
<div class="seqsearch" id="seqsearch"><span style="opacity:.6">&#128269;</span><input type="text" id="searchInput" placeholder="search nodes…" aria-label="search nodes"><span class="cnt" id="searchCnt"></span></div>
</div>`;

  // ── layered layout engine ──────────────────────────────────────────────────
const flowDict = () => /* @__PURE__ */ Object.create(null);
const flowDictOf = (entries) => Object.assign(flowDict(), Object.fromEntries(entries));
function bezierAt(p0, c1, c2, p1, t) {
  const u = 1 - t, a = u * u * u, b = 3 * u * u * t, c = 3 * u * t * t, d = t * t * t;
  return { x: a * p0.x + b * c1.x + c * c2.x + d * p1.x, y: a * p0.y + b * c1.y + c * c2.y + d * p1.y };
}
function cubicMid(p0, c1, c2, p1) {
  const N = 512, pts = [p0], len = [0];
  for (let i2 = 1; i2 <= N; i2++) {
    const q = bezierAt(p0, c1, c2, p1, i2 / N), r = pts[i2 - 1];
    pts.push(q);
    len.push(len[i2 - 1] + Math.hypot(q.x - r.x, q.y - r.y));
  }
  const half = len[N] / 2;
  let i = 1;
  while (i < N && len[i] < half) i++;
  const seg = len[i] - len[i - 1], f = seg ? (half - len[i - 1]) / seg : 0;
  return { x: pts[i - 1].x + (pts[i].x - pts[i - 1].x) * f, y: pts[i - 1].y + (pts[i].y - pts[i - 1].y) * f };
}
function layoutFlow(flow, opts) {
  const hasIconOf = opts && opts.hasIcon || (() => false);
  const NODES = flow && flow.nodes || [];
  const nodeById = flowDictOf(NODES.map((n) => [n.id, n]));
  const EDGES = (flow && flow.edges || []).filter((e) => !!e && e.from != null && e.to != null);
  const DIR = flow && flow.direction === "LR" ? "LR" : "TB";
  const succEdges = flowDictOf(NODES.map((n) => [n.id, []]));
  EDGES.forEach((e) => {
    if (succEdges[e.from]) succEdges[e.from].push(e);
  });
  const color = flowDict();
  const backSet = /* @__PURE__ */ new Set();
  (function detectBackEdges() {
    function visit(u) {
      color[u] = 1;
      for (const e of succEdges[u]) {
        if (e.to === u) continue;
        if (color[e.to] === 1) backSet.add(e);
        else if (!color[e.to] && succEdges[e.to]) visit(e.to);
      }
      color[u] = 2;
    }
    NODES.forEach((n) => {
      if (!color[n.id]) visit(n.id);
    });
  })();
  const fpred = flowDictOf(NODES.map((n) => [n.id, []]));
  const fsucc = flowDictOf(NODES.map((n) => [n.id, []]));
  EDGES.forEach((e) => {
    if (e.from === e.to || backSet.has(e) || !fsucc[e.from] || !fpred[e.to]) return;
    fsucc[e.from].push(e.to);
    fpred[e.to].push(e.from);
  });
  const layer = flowDict();
  (function assignLayers() {
    const seen = flowDict();
    function lp(u) {
      if (layer[u] != null) return layer[u];
      if (seen[u]) return 0;
      seen[u] = 1;
      let L = 0;
      for (const p of fpred[u]) L = Math.max(L, lp(p) + 1);
      return layer[u] = L;
    }
    NODES.forEach((n) => lp(n.id));
  })();
  const layers = [];
  NODES.forEach((n) => {
    const L = layer[n.id] || 0;
    (layers[L] = layers[L] || []).push(n.id);
  });
  for (let i = 0; i < layers.length; i++) layers[i] = layers[i] || [];
  const pos = flowDict();
  layers.forEach((arr) => arr.forEach((id, i) => pos[id] = i));
  (function reduceCrossings() {
    const bary = (id, usePred) => {
      const neigh = usePred ? fpred[id] : fsucc[id];
      if (!neigh.length) return pos[id];
      let s = 0, c = 0;
      neigh.forEach((v) => {
        if (pos[v] != null) {
          s += pos[v];
          c++;
        }
      });
      return c ? s / c : pos[id];
    };
    for (let sweep = 0; sweep < 6; sweep++) {
      const down = sweep % 2 === 0;
      const order = down ? layers.map((_, i) => i) : layers.map((_, i) => i).reverse();
      for (const li of order) {
        if (down && li === 0 || !down && li === layers.length - 1) continue;
        layers[li].sort((a, b) => bary(a, down) - bary(b, down));
        layers[li].forEach((id, i) => pos[id] = i);
      }
    }
  })();
  const M = flowDict();
  NODES.forEach((n) => {
    const k = n.kind, label = n.label || "", sub = n.sub || "";
    const textLen = Math.max(label.length, sub.length);
    const hasIcon = !!hasIconOf(n);
    let m;
    if (k === "initial") m = { w: 30, h: 30, shape: "dot" };
    else if (k === "final") m = { w: 34, h: 34, shape: "ring" };
    else if (k === "decision" || k === "choice") m = { w: Math.max(118, textLen * 7 + 56), h: 72, shape: "diamond" };
    else if (k === "datastore") m = { w: Math.max(112, textLen * 7 + 40), h: 70, shape: "cylinder" };
    else {
      const w = Math.min(250, Math.max(96, textLen * 7.4 + (hasIcon ? 48 : 29)));
      const h = sub ? 62 : 48;
      let shape = "round";
      if (k === "external") shape = "rect";
      else if (k === "start" || k === "end") shape = "stadium";
      else if (k === "subprocess") shape = "subroutine";
      m = { w, h, shape };
    }
    m.hasIcon = hasIcon;
    M[n.id] = m;
  });
  const flowExt = (id) => DIR === "TB" ? M[id].h : M[id].w;
  const crossExt = (id) => DIR === "TB" ? M[id].w : M[id].h;
  const LAYER_GAP = DIR === "TB" ? 78 : 150;
  const CROSS_GAP = 44;
  const X = flowDict(), Y = flowDict();
  let acc = 0;
  const layerCenter = [];
  layers.forEach((arr) => {
    const maxF = Math.max(1, ...arr.map(flowExt));
    layerCenter.push(acc + maxF / 2);
    acc += maxF + LAYER_GAP;
  });
  layers.forEach((arr, li) => {
    const ordered = [...arr].sort((a, b) => pos[a] - pos[b]);
    const total = ordered.reduce((s, id) => s + crossExt(id), 0) + CROSS_GAP * Math.max(0, ordered.length - 1);
    let c = -total / 2;
    ordered.forEach((id) => {
      const ce = crossExt(id), cc = c + ce / 2;
      if (DIR === "TB") {
        X[id] = cc;
        Y[id] = layerCenter[li];
      } else {
        Y[id] = cc;
        X[id] = layerCenter[li];
      }
      c += ce + CROSS_GAP;
    });
  });
  let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
  NODES.forEach((n) => {
    const m = M[n.id];
    minX = Math.min(minX, X[n.id] - m.w / 2);
    maxX = Math.max(maxX, X[n.id] + m.w / 2);
    minY = Math.min(minY, Y[n.id] - m.h / 2);
    maxY = Math.max(maxY, Y[n.id] + m.h / 2);
  });
  if (!NODES.length) {
    minX = minY = 0;
    maxX = maxY = 100;
  }
  const PAD = 60, SIDE = 90;
  const offX = PAD - minX, offY = PAD - minY;
  NODES.forEach((n) => {
    X[n.id] += offX;
    Y[n.id] += offY;
  });
  const W = maxX - minX + PAD * 2 + SIDE, H = maxY - minY + PAD * 2 + SIDE;
  function border(id, tx, ty) {
    const m = M[id], cx = X[id], cy = Y[id], dx = tx - cx, dy = ty - cy;
    if (dx === 0 && dy === 0) return { x: cx, y: cy };
    const hw = m.w / 2, hh = m.h / 2;
    if (m.shape === "dot" || m.shape === "ring") {
      const r = m.w / 2, len = Math.hypot(dx, dy);
      return { x: cx + dx / len * r, y: cy + dy / len * r };
    }
    if (m.shape === "diamond") {
      const s2 = 1 / (Math.abs(dx) / hw + Math.abs(dy) / hh);
      return { x: cx + dx * s2, y: cy + dy * s2 };
    }
    const s = 1 / Math.max(Math.abs(dx) / hw, Math.abs(dy) / hh);
    return { x: cx + dx * s, y: cy + dy * s };
  }
  const edges = [];
  EDGES.forEach((e) => {
    if (!nodeById[e.from] || !nodeById[e.to]) return;
    const isBack = e.kind === "back" || backSet.has(e) || layer[e.to] < layer[e.from];
    let p0, c1, c2, p1;
    if (e.from === e.to) {
      const m = M[e.from], cx = X[e.from], cy = Y[e.from], hw = m.w / 2, hh = m.h / 2;
      if (DIR === "TB") {
        const rx = cx + hw;
        p0 = { x: rx, y: cy - 8 };
        c1 = { x: rx + 50, y: cy - 34 };
        c2 = { x: rx + 50, y: cy + 34 };
        p1 = { x: rx, y: cy + 8 };
      } else {
        const by = cy + hh;
        p0 = { x: cx - 8, y: by };
        c1 = { x: cx - 34, y: by + 50 };
        c2 = { x: cx + 34, y: by + 50 };
        p1 = { x: cx + 8, y: by };
      }
    } else {
      p0 = border(e.from, X[e.to], Y[e.to]);
      p1 = border(e.to, X[e.from], Y[e.from]);
      if (isBack) {
        if (DIR === "TB") {
          const K = 54 + Math.abs(p1.y - p0.y) * 0.16;
          c1 = { x: p0.x + K, y: p0.y };
          c2 = { x: p1.x + K, y: p1.y };
        } else {
          const K = 54 + Math.abs(p1.x - p0.x) * 0.16;
          c1 = { x: p0.x, y: p0.y + K };
          c2 = { x: p1.x, y: p1.y + K };
        }
      } else if (DIR === "TB") {
        const my = (p0.y + p1.y) / 2;
        c1 = { x: p0.x, y: my };
        c2 = { x: p1.x, y: my };
      } else {
        const mx = (p0.x + p1.x) / 2;
        c1 = { x: mx, y: p0.y };
        c2 = { x: mx, y: p1.y };
      }
    }
    const d = "M " + p0.x + "," + p0.y + " C " + c1.x + "," + c1.y + " " + c2.x + "," + c2.y + " " + p1.x + "," + p1.y;
    const mid = cubicMid(p0, c1, c2, p1);
    const label = e.label ? { x: mid.x, y: mid.y, w: String(e.label).length * 6.2 + 10 } : null;
    edges.push({ edge: e, id: e.id, isBack, d, label });
  });
  function bboxOf(ids) {
    if (!ids || !ids.size) return { x0: 0, y0: 0, x1: W, y1: H };
    let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
    ids.forEach((id) => {
      const m = M[id];
      if (!m) return;
      x0 = Math.min(x0, X[id] - m.w / 2);
      y0 = Math.min(y0, Y[id] - m.h / 2);
      x1 = Math.max(x1, X[id] + m.w / 2);
      y1 = Math.max(y1, Y[id] + m.h / 2);
    });
    if (x0 === Infinity) return { x0: 0, y0: 0, x1: W, y1: H };
    return { x0, y0, x1, y1 };
  }
  return { dir: DIR, nodes: NODES, nodeById, edges, M, X, Y, W, H, layer, backSet, bboxOf };
}
function flowActiveSet(flow, step) {
  if (!step) return null;
  const edgeById = flowDictOf((flow && flow.edges || []).filter((e) => !!e && e.id != null).map((e) => [e.id, e]));
  const s = new Set(step.nodes || []);
  (step.edges || []).forEach((id) => {
    const e = edgeById[id];
    if (e) {
      s.add(e.from);
      s.add(e.to);
    }
  });
  return s;
}
function flowFrame(layout, set, availW, availH, gx, gy) {
  const { W, H } = layout;
  if (!set || !set.size) {
    const zoom2 = Math.max(0.25, Math.min(1, Math.min(availW / W, availH / H)));
    return { zoom: zoom2, tx: gx + (availW - W * zoom2) / 2, ty: gy };
  }
  const b = layout.bboxOf(set), P2 = 46;
  const bw = Math.max(1, b.x1 - b.x0 + P2 * 2), bh = Math.max(1, b.y1 - b.y0 + P2 * 2);
  const zoom = Math.max(0.25, Math.min(3, Math.min(1.7, Math.min(availW / bw, availH / bh))));
  return { zoom, tx: gx + (availW - bw * zoom) / 2 - (b.x0 - P2) * zoom, ty: gy + 8 + (availH - bh * zoom) / 2 - (b.y0 - P2) * zoom };
}
{
  flowActiveSet,
  flowFrame,
  layoutFlow
};

  var TONE = {
    accent: '#FF9900',
    info: '#2f6fed',
    success: '#1a7f37',
    warn: '#b7791f',
    danger: '#d13212',
    neutral: '#5f6b7a'
  };
  var NS = 'http://www.w3.org/2000/svg';
  var SVG_MOON = '<svg viewBox="0 0 24 24" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/></svg>';
  var SVG_SUN = '<svg viewBox="0 0 24 24" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/></svg>';
  var LG_ARROW = '<svg width="30" height="10"><line x1="0" y1="5" x2="22" y2="5" stroke="currentColor" stroke-width="2"/><path d="M22,1 L30,5 L22,9 z" fill="currentColor"/></svg>';
  var sw = function (c) { return '<svg width="14" height="14"><rect x="1" y="2" width="12" height="10" rx="2" fill="none" stroke="' + c + '" stroke-width="2"/></svg>'; };
  var cyl = function (c) { return '<svg width="14" height="14"><path d="M2,4 A5 2 0 0 1 12,4 L12,10 A5 2 0 0 1 2,10 Z" fill="none" stroke="' + c + '" stroke-width="1.6"/></svg>'; };

  var esc = function (s) {
    return String(s == null ? '' : s)
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&#39;');
  };
  var safeUrl = function (u) {
    return /^(https?:|mailto:)/i.test(String(u || '').trim()) ? String(u).trim() : '';
  };
  function md(s) {
    return esc(s)
      .replace(/\*\*([^*]+)\*\*/g, '<b>$1</b>')
      .replace(/`([^`]+)`/g, '<code>$1</code>')
      .replace(/\*([^*]+)\*/g, '<i>$1</i>');
  }
  function lineFrag(lines) {
    if (lines == null) return '';
    if (Array.isArray(lines)) return lines.length > 1 ? '#L' + lines[0] + '-L' + lines[1] : '#L' + lines[0];
    var m = String(lines).match(/(\d+)\s*[-–]\s*(\d+)/);
    if (m) return '#L' + m[1] + '-L' + m[2];
    var one = String(lines).match(/\d+/);
    return one ? '#L' + one[0] : '';
  }
  function proofHtml(p) {
    if (p == null) return '';
    if (typeof p === 'string') return md(p);
    var path = p.path || '', frag = lineFrag(p.lines);
    var url = p.url || '';
    if (!url && p.repo && path) {
      url = String(p.repo).replace(/\/+$/, '') + '/blob/' + (p.ref || 'main') + '/' + String(path).replace(/^\/+/, '') + frag;
    }
    var label = p.text || (path ? (path + (frag ? frag.replace('#L', ':').replace('-L', '-') : '')) : url);
    url = safeUrl(url);
    if (!url) return md(label || '');
    return '<a href="' + esc(url) + '" target="_blank" rel="noopener"><code>' + esc(label) + '</code></a>';
  }

  function highlightCode(src, label) {
    var lbl = String(label || '').toLowerCase();
    var isCli = lbl.includes('cli') || lbl.includes('psefo 0.3') || lbl === 'psefo neural';
    var isDiag = lbl.includes('diagnostic');
    var isRust = lbl.endsWith('.rs');
    return String(src || '').split('\n').map(function (line) {
      if (!line.trim()) return '';
      if (/^\s*(\/\/|#)/.test(line)) return '<span class="tok-cmt">' + esc(line) + '</span>';
      if (isCli) {
        var hi = line.indexOf(' #');
        var cp = hi >= 0 ? line.slice(0, hi) : line;
        var cm = hi >= 0 ? line.slice(hi) : '';
        var rx = /("(?:[^"\\]|\\.)*")|(--[a-zA-Z0-9_-]+)|(\b(?:cargo|psefo neural|psefo)\b)|(\b(?:install|check|ask|record|recheck|fmt|tree|sql|schema|mcp|lsp|detect|reward|align)\b)|(\b[a-zA-Z0-9_./-]+\.(?:psefo|txt|jsonl)\b|\bdata\/)|(\|)/g;
        var out = '<span class="tok-prompt">$ </span>', last = 0, m;
        while ((m = rx.exec(cp)) !== null) {
          if (m.index > last) out += esc(cp.slice(last, m.index));
          if (m[1]) out += '<span class="tok-str">' + esc(m[1]) + '</span>';
          else if (m[2]) out += '<span class="tok-key">' + esc(m[2]) + '</span>';
          else if (m[3]) out += '<span class="tok-cmd">' + esc(m[3]) + '</span>';
          else if (m[4]) out += '<span class="tok-sub">' + esc(m[4]) + '</span>';
          else if (m[5]) out += '<span class="tok-num">' + esc(m[5]) + '</span>';
          else if (m[6]) out += '<span class="tok-op">' + esc(m[6]) + '</span>';
          last = rx.lastIndex;
        }
        if (last < cp.length) out += esc(cp.slice(last));
        if (cm) out += '<span class="tok-cmt">' + esc(cm) + '</span>';
        return out;
      }
      if (isRust) {
        var ci = line.indexOf('//');
        var cp2 = ci >= 0 ? line.slice(0, ci) : line;
        var cm2 = ci >= 0 ? line.slice(ci) : '';
        var rx2 = /(\b\d[\d_]*(?:\.\d+)?(?:e\d+)?%?\b)|(==|<=|>=|[+\-/<>])/g;
        var out2 = '', last2 = 0, m2;
        while ((m2 = rx2.exec(cp2)) !== null) {
          if (m2.index > last2) out2 += esc(cp2.slice(last2, m2.index));
          if (m2[1]) out2 += '<span class="tok-num">' + esc(m2[1]) + '</span>';
          else if (m2[2]) out2 += '<span class="tok-op">' + esc(m2[2]) + '</span>';
          last2 = rx2.lastIndex;
        }
        if (last2 < cp2.length) out2 += esc(cp2.slice(last2));
        if (cm2) out2 += '<span class="tok-cmt">' + esc(cm2) + '</span>';
        return out2;
      }
      if (isDiag) {
        var rx3 = /(\b[a-zA-Z0-9_./-]+\.psefo:\d+\b)|(\bE\d{3}\b)|("(?:[^"\\]|\\.)*")|(\b(?:Write|of|in)\b)|(\b\d+\b)/g;
        var out3 = '', last3 = 0, m3;
        while ((m3 = rx3.exec(line)) !== null) {
          if (m3.index > last3) out3 += esc(line.slice(last3, m3.index));
          if (m3[1]) out3 += '<span class="tok-key">' + esc(m3[1]) + '</span>';
          else if (m3[2]) out3 += '<span class="tok-slot">' + esc(m3[2]) + '</span>';
          else if (m3[3]) out3 += '<span class="tok-str">' + esc(m3[3]) + '</span>';
          else if (m3[4]) out3 += '<span class="tok-kw">' + esc(m3[4]) + '</span>';
          else if (m3[5]) out3 += '<span class="tok-num">' + esc(m3[5]) + '</span>';
          last3 = rx3.lastIndex;
        }
        if (last3 < line.length) out3 += esc(line.slice(last3));
        return out3;
      }
      var rx4 = /("(?:[^"\\]|\\.)*")|(\{[a-zA-Z0-9_.-]+\})|(\b\d{4}-\d{2}-\d{2}T[\d:]+Z\b|\b\d+(?:\.\d+)?(?:st|nd|rd|th|%)?\b)|(\b(?:psefo|claim|measure|record|from|to|is|of|by|fall|rise|in|year|without_ties|highest|lowest|en|pt|at|engine|result|print|true|false|unproven)\b)/g;
      var out4 = '', last4 = 0, m4;
      while ((m4 = rx4.exec(line)) !== null) {
        if (m4.index > last4) out4 += esc(line.slice(last4, m4.index));
        if (m4[1]) out4 += '<span class="tok-str">' + esc(m4[1]) + '</span>';
        else if (m4[2]) out4 += '<span class="tok-slot">' + esc(m4[2]) + '</span>';
        else if (m4[3]) out4 += '<span class="tok-num">' + esc(m4[3]) + '</span>';
        else if (m4[4]) out4 += '<span class="tok-kw">' + esc(m4[4]) + '</span>';
        last4 = rx4.lastIndex;
      }
      if (last4 < line.length) out4 += esc(line.slice(last4));
      return out4.replace(/(<span class="tok-kw">(?:claim|measure|psefo|record)<\/span>\s+)([a-zA-Z_][a-zA-Z0-9_.-]*)/g, '$1<span class="tok-key">$2</span>');
    }).join('\n');
  }

  class PsefoArchitectureElement extends HTMLElement {
    constructor() {
      super();
      this._mounted = false;
      this._ro = null;
      this._timer = null;
      this._onDocClick = null;
      this._onFullscreenChange = null;
    }

    enterFullscreen() {
      if (document.fullscreenElement === this) {
        if (document.exitFullscreen) document.exitFullscreen();
      } else if (this.requestFullscreen) {
        this.requestFullscreen().catch(function () {});
      }
    }

    connectedCallback() {
      if (this._mounted) return;
      this._mounted = true;
      if (!this.hasAttribute('tabindex')) this.setAttribute('tabindex', '0');

      var self = this;
      var shadow = this.attachShadow({ mode: 'open' });
      shadow.innerHTML = '<style>' + STYLES + '</style>' + TEMPLATE;

      var $ = function (id) { return shadow.getElementById(id); };
      var $$ = function (sel) { return shadow.querySelectorAll(sel); };

      var FLOW = JSON.parse(JSON.stringify(DEFAULT_FLOW));
      var ICONS = {};
      var NODES = FLOW.nodes || [];
      var EDGES = (FLOW.edges || []).filter(function (e) { return e && e.from != null && e.to != null; });
      var STEPS = FLOW.steps || [];
      var nodeById = Object.fromEntries(NODES.map(function (n) { return [n.id, n]; }));

      var svg = $('svg');
      var el = function (n, a) {
        var node = document.createElementNS(NS, n);
        if (a) { for (var k in a) node.setAttribute(k, a[k]); }
        return node;
      };

      var LAYOUT = layoutFlow(FLOW, { hasIcon: function (n) { return !!(n.icon && ICONS[n.icon]); } });
      var M = LAYOUT.M, X = LAYOUT.X, Y = LAYOUT.Y, W = LAYOUT.W, H = LAYOUT.H;
      svg.setAttribute('viewBox', '0 0 ' + W + ' ' + H);
      svg.setAttribute('width', W);
      svg.setAttribute('height', H);

      var defs = el('defs');
      var mf = el('marker', { id: 'ah', markerWidth: 11, markerHeight: 11, refX: 8.5, refY: 4, orient: 'auto', markerUnits: 'userSpaceOnUse' });
      mf.appendChild(el('path', { d: 'M0,0 L10,4 L0,8 z', fill: 'context-stroke' }));
      defs.appendChild(mf);
      var mo = el('marker', { id: 'ao', markerWidth: 13, markerHeight: 11, refX: 8.5, refY: 4, orient: 'auto', markerUnits: 'userSpaceOnUse' });
      mo.appendChild(el('path', { d: 'M0,0 L10,4 L0,8', fill: 'none', stroke: 'context-stroke', 'stroke-width': 1.6 }));
      defs.appendChild(mo);
      svg.appendChild(defs);

      var edgeEls = {};
      LAYOUT.edges.forEach(function (item) {
        var e = item.edge, isBack = item.isBack, d = item.d, label = item.label;
        var cls = 'edge k-' + (e.kind || (isBack ? 'back' : 'flow')) + (e.dashed ? ' dashed' : '') + (isBack ? ' k-back' : '');
        var g = el('g', { class: cls, 'data-id': e.id });
        var open = e.kind === 'async';
        var path = el('path', { class: 'line', d: d, 'marker-end': 'url(#' + (open ? 'ao' : 'ah') + ')' });
        if (e.tone && TONE[e.tone]) path.style.stroke = TONE[e.tone];
        g.appendChild(path);
        svg.appendChild(g);
        if (label) {
          g.appendChild(el('rect', { class: 'elblbg', x: label.x - label.w / 2, y: label.y - 9, width: label.w, height: 16, rx: 4 }));
          var t = el('text', { class: 'elbl', x: label.x, y: label.y + 3, 'text-anchor': 'middle' });
          t.textContent = e.label;
          g.appendChild(t);
        }
        edgeEls[e.id] = g;
      });

      var nodeEls = {};
      NODES.forEach(function (n) {
        var m = M[n.id], x = X[n.id], y = Y[n.id], hw = m.w / 2, hh = m.h / 2;
        var g = el('g', { class: 'node k-' + (n.kind || 'box'), 'data-id': n.id });
        var toneStroke = n.tone && TONE[n.tone] ? TONE[n.tone] : null;
        if (m.shape === 'dot') {
          g.appendChild(el('circle', { class: 'box', cx: x, cy: y, r: hw }));
        } else if (m.shape === 'ring') {
          g.appendChild(el('circle', { class: 'box', cx: x, cy: y, r: hw }));
          g.appendChild(el('circle', { class: 'fillinner', cx: x, cy: y, r: hw - 5, stroke: 'none' }));
        } else if (m.shape === 'diamond') {
          var pts = [[x, y - hh], [x + hw, y], [x, y + hh], [x - hw, y]].map(function (p) { return p.join(','); }).join(' ');
          g.appendChild(el('polygon', { class: 'box', points: pts }));
        } else if (m.shape === 'cylinder') {
          var ry = 8;
          g.appendChild(el('path', { class: 'box', d: 'M ' + (x - hw) + ',' + (y - hh + ry) + ' A ' + hw + ' ' + ry + ' 0 0 1 ' + (x + hw) + ',' + (y - hh + ry) + ' L ' + (x + hw) + ',' + (y + hh - ry) + ' A ' + hw + ' ' + ry + ' 0 0 1 ' + (x - hw) + ',' + (y + hh - ry) + ' Z' }));
          g.appendChild(el('path', { class: 'boxlip', d: 'M ' + (x - hw) + ',' + (y - hh + ry) + ' A ' + hw + ' ' + ry + ' 0 0 0 ' + (x + hw) + ',' + (y - hh + ry) }));
        } else {
          var rx = m.shape === 'stadium' ? hh : (m.shape === 'rect' ? 2 : 12);
          g.appendChild(el('rect', { class: 'box', x: x - hw, y: y - hh, width: m.w, height: m.h, rx: rx }));
          if (m.shape === 'subroutine') {
            g.appendChild(el('line', { class: 'subbar', x1: x - hw + 7, y1: y - hh, x2: x - hw + 7, y2: y + hh }));
            g.appendChild(el('line', { class: 'subbar', x1: x + hw - 7, y1: y - hh, x2: x + hw - 7, y2: y + hh }));
          }
        }
        if (toneStroke) {
          var box = g.querySelector('.box');
          if (box) box.style.stroke = toneStroke;
        }
        if (m.shape === 'dot' || m.shape === 'ring') {
          if (n.label) {
            var t0 = el('text', { class: 'mk', x: x, y: y + hh + 14, 'text-anchor': 'middle' });
            t0.textContent = n.label;
            g.appendChild(t0);
          }
        } else {
          var lx = x, la = 'middle';
          if (n.sub) {
            var t1 = el('text', { class: 'nlabel', x: lx, y: y - 1, 'text-anchor': la });
            t1.textContent = n.label;
            g.appendChild(t1);
            var s1 = el('text', { class: 'nsub', x: lx, y: y + 14, 'text-anchor': la });
            s1.textContent = n.sub;
            g.appendChild(s1);
          } else {
            var t2 = el('text', { class: 'nlabel', x: lx, y: y + 5, 'text-anchor': la });
            t2.textContent = n.label;
            g.appendChild(t2);
          }
        }
        svg.appendChild(g);
        nodeEls[n.id] = g;
      });

      var HAS_STEPS = STEPS.length > 0;
      var cur = 0, playing = false, speed = FLOW.stepMs || 1500;
      var stage = $('stage'), stepno = $('stepno'), rail = $('rail');
      rail.innerHTML = STEPS.map(function () { return '<i></i>'; }).join('');
      var railSegs = Array.prototype.slice.call(rail.children);
      var ptitle = $('ptitle'), pflow = $('pflow'), pdesc = $('pdesc'), pparties = $('pparties');
      var pproof = $('pproof'), pcode = $('pcode'), pcodehd = $('pcodehd'), pcodepre = $('pcodepre'), badge = $('badge');
      var BADGE_TXT = { gate: '◆ GATE', async: 'async', sync: 'sync', phase: 'PHASE', fail: '✕ fail', start: '▶ start', end: '■ end' };

      var GUTTER = 396;
      var PREFERS_REDUCED = global.matchMedia && global.matchMedia('(prefers-reduced-motion: reduce)').matches;
      var zoom = 1, tx = GUTTER, ty = 12;

      function clampZoom(z) { return Math.max(0.25, Math.min(3, z)); }
      function applyZoom(animate) {
        svg.style.transition = (animate && !PREFERS_REDUCED) ? 'transform .45s cubic-bezier(.4,0,.2,1)' : 'none';
        svg.style.transform = 'translate(' + tx + 'px,' + ty + 'px) scale(' + zoom + ')';
      }
      function gutter() { return stage.clientWidth > 760 ? GUTTER : 24; }
      function topPad() { return stage.clientWidth >= 960 ? 54 : 16; }
      function activeSet(st) { return flowActiveSet(FLOW, st); }

      function frameStep(animate) {
        if (!stage.clientWidth || !stage.clientHeight) return;
        var g = gutter(), tp = topPad();
        var availW = Math.max(120, stage.clientWidth - g - 30);
        var availH = Math.max(120, stage.clientHeight - tp - 66);
        var st = HAS_STEPS ? STEPS[cur] : null;
        var set = activeSet(st);
        var f = flowFrame(LAYOUT, st && set && set.size ? set : null, availW, availH, g, tp);
        zoom = f.zoom; tx = f.tx; ty = f.ty;
        applyZoom(animate);
      }
      function fit() {
        if (!stage.clientWidth || !stage.clientHeight) return;
        var g = gutter(), tp = topPad();
        var availW = Math.max(120, stage.clientWidth - g - 30), availH = Math.max(120, stage.clientHeight - tp - 66);
        zoom = Math.max(0.25, Math.min(1, Math.min(availW / W, availH / H)));
        tx = g + (availW - W * zoom) / 2; ty = tp;
        applyZoom(true);
      }
      function frameNode(id) {
        var g = gutter();
        var availW = Math.max(120, stage.clientWidth - g - 30);
        var bandW = Math.max(M[id].w * 3, 320);
        zoom = clampZoom(Math.min(1.6, availW / bandW));
        tx = g + availW / 2 - X[id] * zoom;
        ty = Math.max(12, stage.clientHeight / 2 - Y[id] * zoom);
        applyZoom(true);
      }
      function zoomAtPoint(nz, px, py) {
        nz = clampZoom(nz);
        var sx = (px - tx) / zoom, sy = (py - ty) / zoom;
        zoom = nz; tx = px - sx * zoom; ty = py - sy * zoom;
        applyZoom(false);
      }
      function zoomCentre(f) { zoomAtPoint(zoom * f, stage.clientWidth / 2, stage.clientHeight / 2); }

      function partiesHtml(st, set) {
        if (!st) return '';
        var ids = Array.from(set || []).filter(function (id) { return !!nodeById[id]; });
        if (!ids.length) return '';
        return ids.slice(0, 8).map(function (id) {
          var n = nodeById[id];
          var dot = '<span class="pdot" style="background:' + (n.tone && TONE[n.tone] || 'var(--orange)') + '"></span>';
          return '<span class="pchip on">' + dot + esc(n.label || id) + '</span>';
        }).join('');
      }

      function render() {
        var st = HAS_STEPS ? STEPS[cur] : null;
        var set = activeSet(st);
        var activeE = st ? new Set(st.edges || []) : null;
        NODES.forEach(function (n) {
          var g = nodeEls[n.id]; if (!g) return;
          var on = set ? set.has(n.id) : false;
          g.classList.toggle('active', on);
          g.classList.toggle('dim', HAS_STEPS && set ? !on : false);
        });
        EDGES.forEach(function (e) {
          var g = edgeEls[e.id]; if (!g) return;
          var on = activeE ? activeE.has(e.id) : false;
          g.classList.toggle('active', on);
          g.classList.toggle('dim', HAS_STEPS && activeE ? !on : false);
        });
        self.style.setProperty('--active', (st && st.tone && TONE[st.tone]) || '#ff9900');
        railSegs.forEach(function (s, i) { s.classList.toggle('on', i <= cur); });
        pparties.style.display = 'none';
        if (st) {
          stepno.style.display = '';
          stepno.textContent = (cur + 1) + ' / ' + STEPS.length;
          badge.innerHTML = st.badge ? ('<span class="badge b-' + st.badge + '">' + esc(BADGE_TXT[st.badge] || st.badge) + '</span>') : '';
          ptitle.textContent = st.title || '';
          pparties.innerHTML = partiesHtml(st, set);
          pparties.style.display = pparties.innerHTML ? '' : 'none';
          pflow.textContent = st.flow || ''; pflow.style.display = st.flow ? '' : 'none';
          pdesc.innerHTML = st.desc ? md(st.desc) : ''; pdesc.style.display = st.desc ? '' : 'none';
          if (st.proof) { pproof.innerHTML = proofHtml(st.proof); pproof.style.display = ''; } else pproof.style.display = 'none';
          if (st.code) { pcodepre.innerHTML = highlightCode(st.code, st.codeLabel); pcodehd.textContent = st.codeLabel || 'code'; pcode.style.display = ''; } else pcode.style.display = 'none';
        }
        frameStep(true);
        $('prev').disabled = !HAS_STEPS || cur <= 0;
        $('next').disabled = !HAS_STEPS || cur >= STEPS.length - 1;
        $('play').disabled = !HAS_STEPS;
        var activePillar = cur === 1 || cur === 2 ? 'frontend' : cur === 3 ? 'static' : cur === 4 || cur === 5 || cur === 6 ? 'kernel' : cur === 7 ? 'rlvr' : '';
        $$('#stagebar .sbtn').forEach(function (b) {
          var on = b.getAttribute('data-pillar') === activePillar;
          b.classList.toggle('on', on);
          b.setAttribute('aria-selected', on ? 'true' : 'false');
        });
      }

      function step(d) { if (!HAS_STEPS) return; cur = Math.max(0, Math.min(STEPS.length - 1, cur + d)); render(); }
      function setPlaying(v) {
        playing = v;
        var b = $('play');
        b.classList.toggle('on', playing);
        b.innerHTML = playing
          ? '<svg viewBox="0 0 24 24" fill="currentColor" stroke="none"><rect x="6" y="5" width="4" height="14"/><rect x="14" y="5" width="4" height="14"/></svg>'
          : '<svg viewBox="0 0 24 24" fill="currentColor" stroke="none"><path d="M8 5v14l11-7z"/></svg>';
      }
      function tick() {
        if (!playing) return;
        if (cur >= STEPS.length - 1) { setPlaying(false); return; }
        step(1);
        self._timer = setTimeout(tick, speed);
      }
      function playToggle() {
        if (!HAS_STEPS) return;
        setPlaying(!playing);
        if (playing) { if (cur >= STEPS.length - 1) cur = -1; tick(); }
        else clearTimeout(self._timer);
      }

      $('play').onclick = playToggle;
      $('next').onclick = function () { if (playing) playToggle(); step(1); };
      $('prev').onclick = function () { if (playing) playToggle(); step(-1); };
      $('restart').onclick = function () { if (playing) playToggle(); cur = 0; render(); };
      var spd = $('speed'); spd.value = speed; $('spd').textContent = (speed / 1000).toFixed(1) + 's';
      spd.oninput = function () { speed = +spd.value; $('spd').textContent = (speed / 1000).toFixed(1) + 's'; };

      var searchBox = $('seqsearch'), searchInput = $('searchInput'), searchCnt = $('searchCnt');
      var searchMatches = [];
      function searchOpen() { return searchBox.classList.contains('on'); }
      function clearSearchHits() { NODES.forEach(function (n) { if (nodeEls[n.id]) nodeEls[n.id].classList.remove('searchhit'); }); searchMatches = []; searchCnt.textContent = ''; }
      function applySearch() {
        var q = searchInput.value.trim().toLowerCase();
        clearSearchHits();
        if (!q) return;
        NODES.forEach(function (n) {
          var hay = ((n.label || '') + ' ' + (n.sub || '')).toLowerCase();
          if (hay.includes(q)) { searchMatches.push(n.id); if (nodeEls[n.id]) nodeEls[n.id].classList.add('searchhit'); }
        });
        searchCnt.textContent = searchMatches.length ? ('1/' + searchMatches.length) : '0';
      }
      function openSearch() { searchBox.classList.add('on'); searchInput.focus(); searchInput.select(); applySearch(); }
      function closeSearch() { searchBox.classList.remove('on'); searchInput.value = ''; clearSearchHits(); }
      searchInput.addEventListener('input', applySearch);
      searchInput.addEventListener('keydown', function (e) {
        if (e.key === 'Enter') { e.preventDefault(); if (searchMatches.length) frameNode(searchMatches[0]); }
        else if (e.key === 'Escape') { e.preventDefault(); closeSearch(); }
      });

      this.addEventListener('keydown', function (e) {
        var target = e.composedPath ? e.composedPath()[0] : e.target;
        if (e.key === 'Escape' && searchOpen()) { e.preventDefault(); closeSearch(); return; }
        if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA')) return;
        if (e.key === '/') { e.preventDefault(); openSearch(); }
        else if (e.key === 'ArrowRight') { e.preventDefault(); $('next').click(); }
        else if (e.key === 'ArrowLeft') { e.preventDefault(); $('prev').click(); }
        else if (e.key === ' ') { e.preventDefault(); playToggle(); }
      });

      var State = global.PsefoState;
      var ARCH_I18N = global.PSEFO_ARCH_I18N || {};
      var themeBtn = $('theme'), langBtn = $('langbtn'), langCodeEl = $('langcode'), langPop = $('langpop');
      var curLang = State ? State.getLang() : 'en';

      function normLang(raw) {
        if (!raw) return null;
        var s = String(raw).toLowerCase();
        if (ARCH_I18N[s]) return s;
        var p = s.split('-')[0];
        return ARCH_I18N[p] ? p : null;
      }

      function applyTheme(t, propagate) {
        var m = t === 'dark' ? 'dark' : 'light';
        self.setAttribute('data-theme', m);
        themeBtn.innerHTML = m === 'dark' ? SVG_SUN : SVG_MOON;
        var dict = ARCH_I18N[curLang];
        var tip = dict && dict.ui ? (m === 'dark' ? dict.ui.themeLight : dict.ui.themeDark) : (m === 'dark' ? 'Switch to light mode' : 'Switch to dark mode');
        themeBtn.setAttribute('title', tip);
        themeBtn.setAttribute('aria-label', tip);
        if (propagate && State) State.setTheme(m);
      }

      function applyLang(raw, propagate) {
        var l = normLang(raw) || 'en';
        var dict = ARCH_I18N[l];
        curLang = l;
        if (dict) {
          langCodeEl.textContent = dict.tag || l;
          langPop.querySelectorAll('[data-lang]').forEach(function (b) {
            b.setAttribute('aria-pressed', b.getAttribute('data-lang') === l ? 'true' : 'false');
          });
          FLOW.title = dict.title;
          FLOW.subtitle = dict.subtitle;
          $('h-title').textContent = dict.title;
          $('h-sub').textContent = dict.subtitle;

          NODES.forEach(function (n) {
            var tr = dict.nodes && dict.nodes[n.id];
            if (!tr) return;
            n.label = tr[0]; n.sub = tr[1];
            var g = nodeEls[n.id]; if (!g) return;
            var nl = g.querySelector('.nlabel'); if (nl) nl.textContent = tr[0];
            var ns = g.querySelector('.nsub'); if (ns) ns.textContent = tr[1];
          });

          EDGES.forEach(function (e) {
            var tr = dict.edges && dict.edges[e.id];
            if (!tr) return;
            e.label = tr;
            var g = edgeEls[e.id]; if (!g) return;
            var txt = g.querySelector('.elbl'), bg = g.querySelector('.elblbg');
            if (txt) {
              txt.textContent = tr;
              if (bg) {
                try {
                  var bb = txt.getBBox();
                  var cx = parseFloat(txt.getAttribute('x')) || (bb.x + bb.width / 2);
                  var w = Math.max(44, bb.width + 12);
                  bg.setAttribute('x', (cx - w / 2).toFixed(1));
                  bg.setAttribute('width', w.toFixed(1));
                } catch (_) {}
              }
            }
          });

          STEPS.forEach(function (s) {
            var tr = dict.steps && dict.steps[s.id];
            if (!tr) return;
            s.title = tr[0]; s.flow = tr[1]; s.desc = tr[2];
          });

          if (dict.badges) {
            Object.keys(dict.badges).forEach(function (k) { BADGE_TXT[k] = dict.badges[k]; });
          }
          if (dict.legend) {
            var lg = [
              sw('var(--neutral)') + ' ' + dict.legend.external,
              sw('var(--accent)') + ' ' + dict.legend.process,
              cyl('var(--info)') + ' ' + dict.legend.datastore,
              LG_ARROW + ' ' + dict.legend.dataflow
            ];
            $('legend').innerHTML = lg.map(function (s) { return '<span>' + s + '</span>'; }).join('');
          }
          if (dict.ui) {
            var map = { zout: 'zout', zfit: 'zfit', zin: 'zin', prev: 'prev', play: 'play', next: 'next', restart: 'restart', fs: 'fs', dlsvg: 'dlsvg', dlpng: 'dlpng', collapse: 'collapse', expand: 'expand', langbtn: 'lang' };
            Object.keys(map).forEach(function (id) {
              var btn = $(id);
              if (btn && dict.ui[map[id]]) btn.setAttribute('title', dict.ui[map[id]]);
            });
            var isDark = self.getAttribute('data-theme') === 'dark';
            themeBtn.setAttribute('title', isDark ? dict.ui.themeLight : dict.ui.themeDark);
            themeBtn.setAttribute('aria-label', isDark ? dict.ui.themeLight : dict.ui.themeDark);
            searchInput.setAttribute('placeholder', dict.ui.search || 'search nodes…');
          }
          if (dict.pillars) {
            dict.pillars.forEach(function (p) {
              var b = shadow.querySelector('#stagebar .sbtn[data-pillar="' + p.id + '"]');
              if (!b) return;
              var lbl = b.querySelector('.slbl'); if (lbl) lbl.textContent = p.label;
              b.setAttribute('title', p.tip || p.label);
            });
          }
        }
        if (propagate && State) State.setLang(l);
        render();
      }

      themeBtn.onclick = function () {
        applyTheme(self.getAttribute('data-theme') === 'dark' ? 'light' : 'dark', true);
      };
      langBtn.onclick = function (e) {
        e.stopPropagation();
        var open = langPop.hidden;
        langPop.hidden = !open;
        langBtn.setAttribute('aria-expanded', open ? 'true' : 'false');
      };
      langPop.querySelectorAll('[data-lang]').forEach(function (b) {
        b.onclick = function () {
          applyLang(b.getAttribute('data-lang'), true);
          langPop.hidden = true;
          langBtn.setAttribute('aria-expanded', 'false');
        };
      });
      this._onDocClick = function (e) {
        if (langPop.hidden) return;
        var path = e.composedPath ? e.composedPath() : [];
        if (path.indexOf(langPop) === -1 && path.indexOf(langBtn) === -1) {
          langPop.hidden = true;
          langBtn.setAttribute('aria-expanded', 'false');
        }
      };
      document.addEventListener('click', this._onDocClick);

      if (State) {
        State.subscribe({
          onTheme: function (m) { if (self.getAttribute('data-theme') !== m) applyTheme(m, false); },
          onLang: function (l) { if (l !== curLang) applyLang(l, false); }
        });
      }

      $$('#stagebar .sbtn').forEach(function (b) {
        b.onclick = function () {
          if (playing) playToggle();
          var target = parseInt(b.getAttribute('data-step'), 10);
          if (!isNaN(target)) { cur = Math.max(0, Math.min(STEPS.length - 1, target)); render(); }
        };
      });

      $('zin').onclick = function () { zoomCentre(1.15); };
      $('zout').onclick = function () { zoomCentre(1 / 1.15); };
      $('zfit').onclick = fit;

      // Native page scroll! Only zoom SVG on pinch (ctrl/meta+wheel) or while in fullscreen.
      stage.addEventListener('wheel', function (e) {
        var isFs = document.fullscreenElement === self;
        if (e.ctrlKey || e.metaKey || isFs) {
          e.preventDefault();
          var r = stage.getBoundingClientRect();
          var f = e.deltaY < 0 ? 1.12 : 1 / 1.12;
          zoomAtPoint(zoom * f, e.clientX - r.left, e.clientY - r.top);
        }
      }, { passive: false });

      var dragging = false, dsx = 0, dsy = 0, dtx = 0, dty = 0;
      stage.addEventListener('pointerdown', function (e) {
        if (e.button !== 0) return;
        dragging = true; dsx = e.clientX; dsy = e.clientY; dtx = tx; dty = ty;
        stage.classList.add('grabbing');
        try { stage.setPointerCapture(e.pointerId); } catch (_) {}
      });
      stage.addEventListener('pointermove', function (e) {
        if (!dragging) return;
        tx = dtx + (e.clientX - dsx); ty = dty + (e.clientY - dsy);
        applyZoom(false);
      });
      function endDrag(e) {
        if (!dragging) return;
        dragging = false;
        stage.classList.remove('grabbing');
        try { stage.releasePointerCapture(e.pointerId); } catch (_) {}
      }
      stage.addEventListener('pointerup', endDrag);
      stage.addEventListener('pointercancel', endDrag);

      $('fs').onclick = function () { self.enterFullscreen(); };
      var pill = $('pill'), expand = $('expand');
      $('collapse').onclick = function () { pill.style.display = 'none'; expand.style.display = 'block'; };
      expand.onclick = function () { pill.style.display = 'flex'; expand.style.display = 'none'; };

      function serializeSvg() {
        var clone = svg.cloneNode(true);
        clone.setAttribute('xmlns', NS);
        clone.setAttribute('xmlns:xlink', 'http://www.w3.org/1999/xlink');
        clone.style.transform = '';
        var cs = getComputedStyle(self);
        var vars = ['--navy', '--orange', '--txt', '--txt-muted', '--border', '--bg', '--card-bg', '--nodebg', '--msg', '--ret', '--accent', '--info', '--success', '--warn', '--danger', '--neutral', '--active'];
        var styleEl = document.createElementNS(NS, 'style');
        styleEl.textContent = ':root{' + vars.map(function (v) { return v + ':' + cs.getPropertyValue(v).trim() + ';'; }).join('') + '}' + STYLES;
        clone.insertBefore(styleEl, clone.firstChild);
        return '<?xml version="1.0" encoding="UTF-8"?>\n' + new XMLSerializer().serializeToString(clone);
      }
      function download(name, blob) {
        var u = URL.createObjectURL(blob), a = document.createElement('a');
        a.href = u; a.download = name; a.click();
        setTimeout(function () { URL.revokeObjectURL(u); }, 1000);
      }
      var FNAME = (FLOW.type || 'flow') + '-diagram';
      $('dlsvg').onclick = function () { download(FNAME + '.svg', new Blob([serializeSvg()], { type: 'image/svg+xml' })); };
      $('dlpng').onclick = function () {
        var scale = 2, img = new Image();
        img.onload = function () {
          var c = document.createElement('canvas'); c.width = W * scale; c.height = H * scale;
          var ctx = c.getContext('2d');
          ctx.fillStyle = getComputedStyle(self).getPropertyValue('--bg').trim() || '#f7f4ee';
          ctx.fillRect(0, 0, c.width, c.height);
          ctx.scale(scale, scale);
          ctx.drawImage(img, 0, 0);
          c.toBlob(function (b) { if (b) download(FNAME + '.png', b); }, 'image/png');
        };
        img.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(serializeSvg());
      };

      if ('ResizeObserver' in global) {
        this._ro = new ResizeObserver(function () { frameStep(false); });
        this._ro.observe(stage);
      }
      this._onFullscreenChange = function () { setTimeout(function () { frameStep(false); }, 40); };
      document.addEventListener('fullscreenchange', this._onFullscreenChange);

      applyTheme(State ? State.getTheme() : 'light', false);
      applyLang(State ? State.getLang() : 'en', false);
    }

    disconnectedCallback() {
      clearTimeout(this._timer);
      if (this._ro) this._ro.disconnect();
      if (this._onDocClick) document.removeEventListener('click', this._onDocClick);
      if (this._onFullscreenChange) document.removeEventListener('fullscreenchange', this._onFullscreenChange);
    }
  }

  if (global.customElements && !global.customElements.get('psefo-architecture')) {
    global.customElements.define('psefo-architecture', PsefoArchitectureElement);
  }
})(window);
