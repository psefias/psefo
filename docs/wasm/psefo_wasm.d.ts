/* tslint:disable */
/* eslint-disable */
/**
 * `texts` is {"file": "text"}. The tree of a book, with the answers its records hold; no rows are needed.
 */
export function tree(texts: string, published: boolean): string;
/**
 * A day as a language prints it: "2026-11-18" is 18/11/2026 in pt, es and fr, 18.11.2026 in de and Nov. 18, 2026 in en.
 */
export function day(day: string, language: string): string;
/**
 * A day, a month or a year in full, as `{id in_full}` prints it: "18 de novembro de 2026", "November 2026".
 */
export function day_in_full(date: string, language: string): string;
/**
 * What `{id modifiers}` prints in a language, from the entry `tree` gives under `numbers`: "1,2 bilhão", "2ª", "3,85".
 * A slot the claim does not decide is refused with its code.
 */
export function print_slot(entry: string, modifiers: string, language: string): string;
/**
 * The JSON Schema of what `tree` returns.
 */
export function schema(): string;
/**
 * Every code a problem may have: {"E101": "what it means"}.
 */
export function codes(): string;
/**
 * Format `{"file": "text"}` into canonical Psefo/1 text `{"file": "formatted"}`.
 */
export function fmt(texts: string): string;
/**
 * Parse and statically type-check `{"file": "text"}` without row data, returning structured E001-E613 diagnostics.
 */
export function diagnose(texts: string): string;
/**
 * `tables` is {"name": "one JSON row a line"}; optional `documents` is {"doc_id": "raw archived text"}.
 * The verdict of every claim: {"id": {"verdict", "result", …}}. Enforces strict dataset `sha256` (`E402`).
 */
export function check(texts: string, tables: string, documents?: string | null): string;
/**
 * Evaluate every claim and automatically seal canonical `record` blocks (with all 4 SHA-256 prints) into the `.psefo` texts.
 */
export function seal(texts: string, tables: string, at: string, documents?: string | null): string;
/**
 * Build canonical RFC 6962 `psefo-receipt/1` receipts directly in WebAssembly (signed with Ed25519 when `secret_key_hex`
 * is supplied, or canonical unsigned receipts when omitted/empty).
 */
export function build_receipts(texts: string, tables: string, origin: string, timestamp: string, secret_key_hex?: string | null, documents?: string | null): string;
/**
 * Build canonical RFC 6962 `psefo-receipt/1` receipts with optional hybrid post-quantum co-signatures
 * (`pq_algorithm`: `"ml-dsa-65"` | `"slh-dsa-sha2-128s"` | `"none"`).
 */
export function build_receipts_hybrid(texts: string, tables: string, origin: string, timestamp: string, secret_key_hex?: string | null, pq_algorithm?: string | null, pq_seed_hex?: string | null, documents?: string | null): string;
/**
 * Sign (or re-sign) a canonical `psefo-receipt/1` receipt JSON with a 32-byte hex Ed25519 secret key.
 */
export function sign_receipt(receipt_json: string, secret_key_hex: string): string;
/**
 * Sign (or re-sign) a canonical `psefo-receipt/1` receipt JSON with hybrid Ed25519 + NIST PQC (`ML-DSA-65` / `SLH-DSA`).
 */
export function sign_receipt_hybrid(receipt_json: string, secret_key_hex: string, pq_algorithm?: string | null, pq_seed_hex?: string | null): string;
/**
 * Export a `psefo-receipt/1` receipt as W3C PROV-DM (`"prov-dm"`), C2PA assertion (`"c2pa"`), or Sigstore `"sigstore"`.
 */
export function export_receipt(receipt_json: string, format: string, asset_sha256?: string | null): string;
/**
 * Derive the lowercase-hex Ed25519 public key from a 32-byte hex secret key.
 */
export function derive_pubkey(secret_key_hex: string): string;
/**
 * Verify an offline `psefo-receipt/1` cryptographic claim receipt (RFC 6962 Merkle + Ed25519) in the browser.
 */
export function verify_receipt(receipt_json: string, pinned_pubkey?: string | null): string;
/**
 * `changes` is {"id": {"entry", "check"} or null}: the entry as the tree has it, the checker's answer; null takes it out.
 * The files that change: {"file": "text"}.
 */
export function put(texts: string, changes: string): string;
/**
 * The answer of every `ask`: {"id": {"answer", "verdict", "claim", …}}. An answer comes with the claims that state it, proved.
 */
export function ask(texts: string, tables: string): string;
/**
 * The points of the figures of each psefo, read from the frozen rows: {"psefo": [[{"by", "over", "value": {"number": "24"}}]]}.
 */
export function read_figures(texts: string, tables: string): string;
/**
 * The rows of the tables of each psefo, read from the frozen rows: {"psefo": [[{"key", "name", "cells": [{"number": "6.85"}]}]]}.
 */
export function read_tables(texts: string, tables: string): string;
/**
 * The entity profiles of the dossiers of each psefo, read from the frozen rows.
 */
export function read_dossiers(texts: string, tables: string): string;
/**
 * Full verification returning verdicts, real SHA-256 prints (`claim`, `measures`, `data`, `proof`), and warnings.
 * Enforces strict `dataset.sha256` validation (`E402`) and supports optional archived `documents` for documentary claims.
 */
export function check_full(texts: string, tables: string, documents?: string | null): string;
/**
 * Multi-source Belnap FOUR adjudication: `sources` is {"source_name": {"table": "jsonl..."}}.
 */
export function check_multi_source(texts: string, sources: string): string;
/**
 * Level-3 causal recheck in WebAssembly comparing archived `record` blocks against fresh verdicts.
 * Enforces strict `dataset.sha256` validation (`E402`) and supports optional archived `documents`.
 */
export function recheck(texts: string, tables: string, documents?: string | null): string;
/**
 * Structured edition-to-edition diff between two snapshots without requiring embedded `record` blocks.
 * If `old_tables` is provided, `old_texts` is evaluated directly against `old_tables` (and optional `old_documents`);
 * if `old_tables` is `None`/empty, embedded `record` blocks in `old_texts` are used as the baseline.
 */
export function recheck_diff(old_texts: string, old_tables: string | null | undefined, new_texts: string, new_tables: string, old_documents?: string | null, new_documents?: string | null): string;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
  readonly memory: WebAssembly.Memory;
  readonly ask: (a: number, b: number, c: number, d: number) => [number, number, number, number];
  readonly build_receipts: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number) => [number, number, number, number];
  readonly build_receipts_hybrid: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number, m: number, n: number, o: number, p: number) => [number, number, number, number];
  readonly check: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number, number, number];
  readonly check_full: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number, number, number];
  readonly check_multi_source: (a: number, b: number, c: number, d: number) => [number, number, number, number];
  readonly codes: () => [number, number];
  readonly day: (a: number, b: number, c: number, d: number) => [number, number, number, number];
  readonly day_in_full: (a: number, b: number, c: number, d: number) => [number, number, number, number];
  readonly derive_pubkey: (a: number, b: number) => [number, number, number, number];
  readonly diagnose: (a: number, b: number) => [number, number, number, number];
  readonly export_receipt: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number, number, number];
  readonly fmt: (a: number, b: number) => [number, number, number, number];
  readonly print_slot: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number, number, number];
  readonly put: (a: number, b: number, c: number, d: number) => [number, number, number, number];
  readonly read_dossiers: (a: number, b: number, c: number, d: number) => [number, number, number, number];
  readonly read_figures: (a: number, b: number, c: number, d: number) => [number, number, number, number];
  readonly read_tables: (a: number, b: number, c: number, d: number) => [number, number, number, number];
  readonly recheck: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number, number, number];
  readonly recheck_diff: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number) => [number, number, number, number];
  readonly schema: () => [number, number];
  readonly seal: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => [number, number, number, number];
  readonly sign_receipt: (a: number, b: number, c: number, d: number) => [number, number, number, number];
  readonly sign_receipt_hybrid: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => [number, number, number, number];
  readonly tree: (a: number, b: number, c: number) => [number, number, number, number];
  readonly verify_receipt: (a: number, b: number, c: number, d: number) => [number, number, number, number];
  readonly __wbindgen_export_0: WebAssembly.Table;
  readonly __wbindgen_malloc: (a: number, b: number) => number;
  readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
  readonly __externref_table_dealloc: (a: number) => void;
  readonly __wbindgen_free: (a: number, b: number, c: number) => void;
  readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;
/**
* Instantiates the given `module`, which can either be bytes or
* a precompiled `WebAssembly.Module`.
*
* @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
*
* @returns {InitOutput}
*/
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
* If `module_or_path` is {RequestInfo} or {URL}, makes a request and
* for everything else, calls `WebAssembly.instantiate` directly.
*
* @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
*
* @returns {Promise<InitOutput>}
*/
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
