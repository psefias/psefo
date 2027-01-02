# Psefo/1 Standard

**Version:** `psefo/1` (`v0.17.0`)
**Status:** Open Specification  
**License:** Apache-2.0

This document defines the normative standard for **Psefo**, a total, domain-neutral declarative language and deterministic verification model for checking factual claims against frozen tabular data.

The key words **MUST**, **MUST NOT**, **REQUIRED**, **SHALL**, **SHALL NOT**, **SHOULD**, **SHOULD NOT**, **RECOMMENDED**, **MAY**, and **OPTIONAL** in this document are to be interpreted as described in RFC 2119 and RFC 8179.

---

## 1. Normative Artifacts

A `psefo/1` specification release consists of five normative artifacts plus optional companion protocols:

| Artifact | Path | Role |
|---|---|---|
| Language Semantics | `spec/language.md` | Statement definitions, type rules, three-valued evaluation, and prints |
| Formal Grammar | `spec/grammar.ebnf` | ISO/IEC 14977 concrete syntax of `.psefo` source files |
| Tree Schema | `spec/psefo-1.schema.json` | JSON Schema (Draft 2020-12) for the canonical `psefo/1` AST and record tree |
| Check Schema | `spec/psefo-check-1.schema.json` | JSON Schema (Draft 2020-12) for evaluation output (`psefo check --json`) |
| Conformance Suite | `conformance/cases.json`, `conformance/recheck.json` | Machine-verifiable test vectors (`189 + 42` cases) for any conforming engine |

---

## 2. Source Encoding and Canonical Form

1. Source files MUST be encoded in UTF-8.
2. String values participating in canonical prints MUST be normalized to Unicode NFC before sorting and hashing.
3. Indentation in canonical form MUST be two ASCII spaces (`0x20 0x20`) per nesting level, with Unix line endings (`\n`).
4. Round-trip invariant: for every valid `.psefo` document `D`, parsing `format(parse(D))` MUST produce an identical `psefo/1` tree to `parse(D)`.

---

## 3. Determinism and Isolation

A conforming evaluator:

1. MUST NOT open network connections, execute SQL, read the system clock during evaluation, or use randomness.
2. MUST terminate on every finite input (the language has no loops, recursion, or user-defined functions; cyclic derived measures are rejected statically with `E209`).
3. MUST produce the exact same verdict and result string given the same `.psefo` source and the same frozen rows, wherever they were kept, across platforms and runs.

4. MAY receive rows from a program outside it that reads a declared `source`. The evaluator MUST NOT interpret the `kind` or the `address`, and MUST refuse (`E402`) rows whose `rows_sha256` is not the declared one, rows brought for a dataset that declares none, and a dataset of a `source` for which no rows came.
5. `rows_sha256` is the SHA-256 of the lines, sorted and joined by a line feed, of the digest of each row. The digest of a row is the SHA-256 of its canonical JSON (§6), without the cells that are `null`, and with each JSON number written as `{"n":"p/q"}`, its exact reduced fraction. A repeated row counts each time.

---

## 4. Type Checking and Diagnostic Codes (`E001`–`E701`)

1. Static validation MUST run before any data row is read.
2. A conforming checker MUST reject any claim that omits required context (comparison universe, ranking tie policy, change unit basis, mean weighting, or series point).
3. The 46 diagnostic codes (`E001`–`E701`) are stable identifiers whose meanings MUST NOT change within `psefo/1`:
   - **Lexical & Syntax (`E001`–`E003`):** off-side indentation, malformed literals, missing/invalid imports, invalid Gregorian calendar dates (`E003`).
   - **Statement Completeness (`E101`–`E105`):** missing universe (`E101`), undeclared tie policy (`E102`), missing claim assertion (`E103`), missing change unit basis (`E104`), unweighted/ambiguous mean (`E105`).
   - **Static Type, Domain & Rounding (`E201`–`E213`):** unit/base mismatch (`E201`), period mismatch (`E202`), undefined identifier (`E203`), duplicate definition (`E204`), vacuous bound (`E205`), invalid `share_of` containment (`E206`), percent-on-percentage change (`E207`), grain mismatch (`E208`), a name, a date or an amount used as another of them, invalid arithmetic/zero divisor/derived-measure cycle (`E209`), unsupported formula shape or undecided `{slot}` precision/scale (`E210`), invalid scope/selector (`E211`), duplicate/self tie entity (`E212`), undeclared pre-rounded comparison (`E213`).
   - **Multilingual Passage Integrity (`E301`–`E309`):** missing translation/span (`E301`), paragraph parity mismatch (`E302`), unknown `{slot}` or reference (`E303`), unused statement (`E304`), unbacked prose number outside verified slots (`E305`), table/figure reference pointing outside chapters (`E306`), a declared thing typed by hand (`E307`), and words bound to a claim that does not prove them (`E308`).
   - **Numeric Bounds & Integrity (`E401`–`E404`):** unsupported numeric range/exponent overflow (`E401`); frozen dataset or documentary SHA-256 mismatch (`E402`); a table, figure or dossier that cannot be read from the frozen rows (`E403`); frozen rows that are not what a control of their dataset says, a total or a limit of every row (`E404`).
   - **Engine Drift (`E501`):** Level-3 regression alarm when all recorded prints and engine version match yet the fresh verdict diverges.
   - **Book Compilation Invariants (`E601`–`E607`):** invalid/incomplete book compilation metadata (`E601`), compiled slug collision after `_` to `-` normalization (`E602`), figure visual invariant violation (`E604`), invalid geographic map key for `br-uf`/`br-municipality` (`E606`), and editorial `verdict` state contradicting its backing claim (`E607`).
   - **Video Compilation Invariants (`E610`–`E613`):** missing required video/scene property (`E610`), scene semantic invariant failure (`E611`), missing caption cue phrase (`E612`), and uncredited data-bearing scene or invalid Brazilian UF (`E613`).

---

## 5. Exact Rational Arithmetic, Intervals, and Kleene Three-Valued Logic

Every claim evaluates to exactly one verdict in `{"true", "false", "unproven"}`:

1. **Exact rational arithmetic:** all totals, ratios, shares, rolling windows, and movements MUST be computed over exact reduced rationals (`BigUint`/`Rat`), never binary IEEE-754 floating point (`f64`). Decimal rounding (half away from zero) applies at most once, at the comparison boundary declared by the claim.
2. **Pre-rounded interval & affine correlation propagation:** a column declared `rounded` to `N` decimals MUST be represented as the closed rational interval `v ± 1 / (2 · 10^N)` across signed arithmetic (`+`, `-`, `*`, `/` over zero-free intervals). Correlated pre-rounded source cells tracked through linear derived combinations (`+`, `-`, rolling `over N`, means, differences, and comparisons) MUST preserve shared noise symbols via exact rational Affine Arithmetic (`AffineRat`) so identities such as `x - x = 0` hold without dependency widening. If the resulting interval straddles the claim boundary, the verdict MUST be `unproven`. One cell of a column declared `rounded N`, stated with the same `N` decimals, is the number already printed: it MUST be compared as it is stored, without its interval.
3. **Strong Kleene $\mathbb{K}_3$ & Belnap $\mathcal{FOUR}$ adjudication:** in single-source evaluation, `and` and `or` follow Strong Kleene three-valued logic. When evaluating the same book against multiple sources (`psefo check --source NAME=DIR...`, `evaluate_multi_source`, MCP `psefo_check_multi_source`), verdicts aggregate across sources under Belnap $\mathcal{FOUR}$ (`true`, `false`, `unproven`, `both` on contradiction).
4. **Bounded `N:1` / `1:1` joins & missing values:** optional `join "right" on left = right [prefix "p_"]` clauses on `universe` and `measure` MUST enforce unique right-table keys (rejecting Cartesian blow-up or unprefixed column collisions with `unproven`) and include all joined table digests inside `print data`. A missing row, `null` cell, or zero denominator MUST evaluate to `unproven`, never silently to zero, unless the measure explicitly declares `absent is 0 because "…"`.
5. **Declared universe size:** if the number of distinct keys in the frozen rows of a universe differs from its declared `size`, claims over that universe MUST evaluate to `unproven`.
6. **Dates:** calendar dates MUST use ISO 8601 extended form (`YYYY-MM-DD`). Non-existent dates MUST be refused (`E003`), and ambiguous formats in data cells (e.g. `04/10/2026`) MUST evaluate to `unproven`.

### 5.1 Speech and Conclusions

- **Quote:** a `quote` is `false` when the print of the archived text is not the declared one (`E402`) or the text does not have the words, and `unproven` when the text was not given or, with `said_by`, does not have the name. Words and text are compared in Unicode NFC, and with `normalize` any run of blanks is one space. The name is always read so, without regard to capitals.
- **Words of a quote:** `{ID: words}` over a `quote` MUST be refused (`E308`) unless the words are whole words of the quote, or of its translation in that language when it has one. `[…]` stands for what is left out, and the pieces MUST come in the order of the quote.
- **Conclusion:** a `concluded` block has no verdict, no record and no receipt. An engine MUST NOT call it `true` or proved. It *falls* when a statement after `from` is not `true`, is `unchecked` or a `gap`, or is a conclusion that falls, and when a statement after `unless` holds. A conclusion drawn from a name that is not defined, or from itself, is refused (`E203`).
- **Rule:** in `concluded ID by RULE from …`, an engine MUST refuse (`E309`) statements that are not, in order, claims of the forms after `when`, equal in every part but the cells `"?name"`, each of which MUST have one value in the whole rule. A value that the form states is a part of it. A form `by OTHER name "?x"` is met only by a conclusion by that rule, whose own step is valid and whose value of `name` is the one of `"?x"`. An engine MUST NOT call a rule proved, and `trust` MUST name it.

---

## 6. Cryptographic Prints, Proof Digest, and Level-3 Recheck

1. A **print** is the lowercase 64-character hexadecimal SHA-256 digest of canonical JSON (keys sorted lexicographically after Unicode NFC normalization, no insignificant whitespace).
2. Four independent provenance prints track exactly what changed:
   - `claim`: canonical AST of the statement (excluding identifier and source layout).
   - `measures`: transitive closure of referenced definitions (excluding display labels).
   - `data`: SHA-256 digests of the frozen tables read by the claim: `rows_sha256` of a dataset that declares it, else the digest of its frozen Parquet (or JSONL) file.
   - `written` (paired `text` print): language-specific prose sentence paired with its canonical reading.
3. The composite **`proof` print** (`SHA-256` of `claim`, `measures`, `data`, and `engine`) uniquely identifies a reproducible evaluation.
4. When any recorded print diverges from the current source or frozen table digest, the record MUST be classified as `stale` and its archived verdict MUST NOT be surfaced as current.
5. Level-3 `psefo recheck` classifies every archived record into the 10-status causal lattice (`same`, `moved`, `broken`, `unsettled`, `refused`, `repaired`, `still_failing`, `new`, `gone`, `drift`) and identifies which multilingual passage branches require editorial revision.

---

## 7. Interchange Schemas and Versioning

1. Every serialized tree MUST declare `"version": "psefo/1"` and validate against `spec/psefo-1.schema.json`.
2. Every JSON evaluation map (`psefo check --json`) MUST validate against `spec/psefo-check-1.schema.json`.
3. Breaking changes to the grammar, evaluation semantics, or tree structure MUST increment the major schema identifier (`psefo/2`). Additive backward-compatible extensions MAY be introduced within `psefo/1`.

---

## 8. Conformance Levels

An implementation may claim conformance at one of three levels:

- **Level 1 — Syntax & Tree:** passes all `format` and parser `refused` cases in `conformance/cases.json` and emits trees valid under `spec/psefo-1.schema.json`.
- **Level 2 — Verifier:** satisfies Level 1 and passes all `189/189` cases in `conformance/cases.json`, matching `spec/psefo-check-1.schema.json`.
- **Questions (optional):** an engine that answers `ask` passes `conformance/ask.json`. Every answer it gives is a claim that Level 2 finds `true`; without one it gives no answer, and says whether the question is `false` in what it supposes or `unproven`.
- **Level 3 — Full Engine:** satisfies Level 2, implements frozen-dataset SHA-256 pinning, `record` generation, staleness detection, and all `42/42` cases in `conformance/recheck.json` (including `E501` drift detection). The reference Rust compiler (`psefo 0.17.0`) conforms at **Level 3**.

---

## 9. Companion Protocols & Reference Implementation (`v0.17.0`)

Around the normative `psefo/1` core, the reference implementation is one program, `psefo`, whose parts are optional features of one Rust crate:

- **Agentic & Editor Protocols (`psefo mcp`, `psefo lsp`):** a 14-tool / 5-resource / 3-prompt Model Context Protocol server (`psefo_diagnose` with mechanical `suggested_fix`, `psefo_check`, `psefo_ask`, `psefo_check_multi_source`, `psefo_recheck`, `psefo_record`, `psefo_sql`, recursive `import`) and a multi-file UTF-16 Language Server (`codeAction`, `documentSymbol`, `semanticTokens/full`, cross-file hover/definition/completion).
- **Cryptographic Claim Ledger (`psefo ledger`, `psefo-receipt/1`):** append-only RFC 6962/9162 domain-separated Merkle tree with inclusion & consistency proofs and Ed25519 + NIST FIPS 204/205 hybrid PQC signed checkpoints, plus W3C PROV-DM, C2PA, and Sigstore Rekor exporters.
- **Sources (`source` blocks; `psefo compare`, `fetch`, `draft`, and `check --host`):** the only part that opens a connection. It brings the rows of BigQuery, PostgreSQL or a CSV or JSON file of the web from the hosts that whoever runs it names, and evaluation starts only over rows whose `rows_sha256` is the declared one.
- **WebAssembly Kernel (`psefo-wasm`):** 26 browser bindings compiling the identical Rust compiler, diagnostic engine, book readers (`read_tables`, `read_figures`, `read_dossiers`), Belnap multi-source adjudication (`check_multi_source`), `recheck`, hybrid PQC signing, and offline `verify_receipt` directly to `wasm32-unknown-unknown`.
- **Neuro-Symbolic Companion (`psefo neural`):** pure-Rust three-layer pipeline for multilingual claim-span detection (L1), microsecond in-process RLVR reward scoring (L2), and prose-to-claim alignment verification (L3).
