# Psefo/1 Standard

**Version:** `psefo/1` (Draft 0.1)  
**Status:** Open Specification  
**License:** Apache-2.0

This document defines the normative standard for **Psefo**, a domain-neutral language and deterministic verification model for checking factual claims against frozen tabular data.

The key words **MUST**, **MUST NOT**, **REQUIRED**, **SHALL**, **SHALL NOT**, **SHOULD**, **SHOULD NOT**, **RECOMMENDED**, **MAY**, and **OPTIONAL** in this document are to be interpreted as described in RFC 2119 and RFC 8179.

---

## 1. Normative Artifacts

A `psefo/1` specification release consists of five normative artifacts:

| Artifact | Path | Role |
|---|---|---|
| Language Semantics | `spec/language.md` | Meaning of definitions, claims, three-valued evaluation, and prints |
| Formal Grammar | `spec/grammar.ebnf` | Concrete syntax of `.psefo` source files |
| Tree Schema | `spec/psefo-1.schema.json` | JSON Schema (Draft 2020-12) for the canonical `psefo/1` AST and record tree |
| Check Schema | `spec/psefo-check-1.schema.json` | JSON Schema (Draft 2020-12) for evaluation output (`psefo check --json`) |
| Conformance Suite | `conformance/cases.json`, `conformance/recheck.json` | Machine-verifiable test vectors for any conforming engine |

---

## 2. Source Encoding and Canonical Form

1. Source files MUST be encoded in UTF-8.
2. String values participating in canonical prints MUST be normalized to Unicode NFC before hashing.
3. Indentation in canonical form MUST be two ASCII spaces (`0x20 0x20`) per nesting level, with Unix line endings (`\n`).
4. Round-trip invariant: for every valid `.psefo` document `D`, parsing `format(parse(D))` MUST produce an identical `psefo/1` tree to `parse(D)`.

---

## 3. Determinism and Isolation

A conforming evaluator:

1. MUST NOT open network connections, execute SQL, read the system clock during evaluation, or use randomness.
2. MUST terminate on every finite input (the language has no loops, recursion, or user-defined functions).
3. MUST produce the exact same verdict and result string given the same `.psefo` source and frozen JSONL rows, across platforms and runs.

---

## 4. Type Checking and Diagnostic Codes

1. Static validation MUST run before any row is read.
2. A conforming parser/checker MUST reject any claim that omits required context (universe, ranking tie policy, change unit basis, mean weighting, or series point).
3. Diagnostic codes (`E001`–`E501`) are stable identifiers covering lexical/syntax (`E001`–`E003`), statement completeness (`E101`–`E105`), static type/domain/rounding rules (`E201`–`E213`), multilingual passage prose integrity (`E301`–`E305`), numeric bounds (`E401`), and engine-drift detection (`E501`). Once assigned, a code's meaning MUST NOT change within `psefo/1`.

---

## 5. Three-Valued Evaluation Semantics

Every claim evaluates to exactly one verdict in `{"true", "false", "unproven"}`:

1. **Exact arithmetic:** calculations MUST be performed on exact (unrounded) row values; rounding (half away from zero) applies only when comparing against a printed number.
2. **Kleene three-valued logic:** in conjunction (`and`), `false` dominates `unproven`; in disjunction (`or`), `true` dominates `unproven`.
3. **Missing values:** a missing row, `null` cell, or zero denominator MUST evaluate to unknown (`unproven`), never silently to zero, unless the measure explicitly declares `absent is 0 because "…"`.
4. **Declared universe size:** if the number of frozen rows for a universe differs from its declared `size`, claims over that universe MUST evaluate to `unproven`.
5. **Dates:** calendar dates MUST be written in ISO 8601 extended form (`YYYY-MM-DD`). Non-existent calendar dates MUST be refused (`E003`), and ambiguous formats in data cells (e.g. `04/10/2026`) MUST evaluate to `unproven`.

---

## 6. Cryptographic Prints and Staleness

1. A **print** is the lowercase hexadecimal SHA-256 digest (64 characters) of canonical JSON (object keys sorted lexicographically, no insignificant whitespace, UTF-8 NFC).
2. Four independent prints track change provenance:
   - `claim`: canonical tree of the statement (excluding identifier and formatting).
   - `measures`: transitive closure of referenced definitions (excluding display labels).
   - `data`: SHA-256 digests of frozen datasets referenced by the claim.
   - `text`: language-specific sentence paired with the canonical reading.
3. When any recorded print no longer matches the current source or frozen dataset hash, the record state MUST be reported as `stale`, and its previous verdict/check/signatures MUST NOT be surfaced as current.

---

## 7. Interchange Schemas and Versioning

1. Every serialized tree MUST declare `"version": "psefo/1"` and validate against `spec/psefo-1.schema.json`.
2. Every JSON evaluation map (`psefo check --json`) MUST validate against `spec/psefo-check-1.schema.json`.
3. Breaking changes to the grammar, evaluation semantics, or tree structure MUST increment the major schema identifier (`psefo/2`). Additive backward-compatible extensions MAY be introduced within `psefo/1`.

---

## 8. Conformance Levels

An implementation may claim conformance at one of three levels:

- **Level 1 — Syntax & Tree:** passes all `format` and parser `refused` cases in `conformance/cases.json` and produces trees valid under `spec/psefo-1.schema.json`.
- **Level 2 — Verifier:** satisfies Level 1 and passes all `verdict` and type-rule `refused` cases in `conformance/cases.json` (156/156), matching `spec/psefo-check-1.schema.json`.
- **Level 3 — Full Engine:** satisfies Level 2, implements frozen-dataset SHA-256 verification, `record` generation, staleness detection, and all 42 `recheck`, `prints`, and `revise` cases in `conformance/recheck.json` (including `E501` drift detection). The reference Rust engine in this repository conforms at **Level 3**.
