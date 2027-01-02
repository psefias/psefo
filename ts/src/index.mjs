/**
 * TypeScript / JavaScript bindings for Psefo (`psefo/1`), backed by the exact-rational Rust kernel in WebAssembly.
 * Works in Node.js 18+, Deno, Bun, browsers, Next.js, and Edge runtimes with zero runtime dependencies.
 */
import initWasm, {
  initSync,
  check_full as wasmCheckFull,
  check_multi_source as wasmCheckMultiSource,
  diagnose as wasmDiagnose,
  fmt as wasmFmt,
  tree as wasmTree,
  ask as wasmAsk,
  read_tables as wasmReadTables,
  read_figures as wasmReadFigures,
  read_dossiers as wasmReadDossiers,
  recheck as wasmRecheck,
  recheck_diff as wasmRecheckDiff,
  seal as wasmSeal,
  build_receipts as wasmBuildReceipts,
  build_receipts_hybrid as wasmBuildReceiptsHybrid,
  sign_receipt as wasmSignReceipt,
  sign_receipt_hybrid as wasmSignReceiptHybrid,
  derive_pubkey as wasmDerivePubkey,
  verify_receipt as wasmVerifyReceipt,
  export_receipt as wasmExportReceipt,
  day as wasmDay,
  print_slot as wasmPrintSlot,
  schema as wasmSchema,
  codes as wasmCodes,
} from '../wasm/psefo_wasm.js';

export const VERSION = '0.22.0';

export class PsefoError extends Error {
  constructor(message) {
    super(String(message));
    this.name = 'PsefoError';
  }
}

let initialized = false;
let initPromise = null;

/**
 * Initialize the Psefo WebAssembly module.
 * Automatically called on first use of any async API (`check`, `diagnose`, `recheck`, `verifyReceipt`, etc.).
 * Pass explicit WASM bytes (`Uint8Array` / `ArrayBuffer` / `WebAssembly.Module`) for custom bundlers or Edge runtimes.
 */
export async function init(wasmSource) {
  if (initialized) return;
  if (wasmSource !== undefined) {
    if (wasmSource instanceof Uint8Array || wasmSource instanceof ArrayBuffer || wasmSource instanceof WebAssembly.Module) {
      initSync({ module: wasmSource });
    } else {
      await initWasm({ module_or_path: wasmSource });
    }
    initialized = true;
    return;
  }
  if (!initPromise) {
    initPromise = (async () => {
      const wasmUrl = new URL('../wasm/psefo_wasm_bg.wasm', import.meta.url);
      if (typeof process !== 'undefined' && process.versions && process.versions.node) {
        const { readFile } = await import('node:fs/promises');
        const bytes = await readFile(wasmUrl);
        initSync({ module: bytes });
      } else {
        await initWasm({ module_or_path: wasmUrl });
      }
      initialized = true;
    })().catch((err) => {
      initPromise = null;
      throw err;
    });
  }
  await initPromise;
}

function normalizeTexts(source, vocab) {
  const texts = {};
  if (typeof vocab === 'string') {
    texts['vocab.psefo'] = vocab;
  }
  if (typeof source === 'string') {
    texts['claim.psefo'] = source;
  } else if (source && typeof source === 'object') {
    for (const [k, v] of Object.entries(source)) {
      texts[String(k)] = String(v);
    }
  } else {
    throw new TypeError('source must be a .psefo string or Record<string, string>');
  }
  return JSON.stringify(texts);
}

function normalizeTables(tables) {
  if (tables === undefined || tables === null) {
    return JSON.stringify({});
  }
  if (typeof tables !== 'object') {
    throw new TypeError('tables must be Record<string, string | Record<string, unknown>[]>');
  }
  const encoded = {};
  for (const [name, val] of Object.entries(tables)) {
    if (typeof val === 'string') {
      encoded[name] = val;
    } else if (Array.isArray(val)) {
      encoded[name] = val.map((row) => JSON.stringify(row)).join('\n');
    } else {
      throw new TypeError(`table "${name}" must be a JSONL string or an array of row objects`);
    }
  }
  return JSON.stringify(encoded);
}

function normalizeDocuments(documents) {
  if (documents === undefined || documents === null) {
    return undefined;
  }
  if (typeof documents !== 'object') {
    throw new TypeError('documents must be Record<string, string>');
  }
  const encoded = {};
  for (const [id, text] of Object.entries(documents)) {
    encoded[String(id)] = String(text);
  }
  return JSON.stringify(encoded);
}

function wrapWasm(fn) {
  try {
    return fn();
  } catch (err) {
    throw new PsefoError(err instanceof Error ? err.message : String(err));
  }
}

/**
 * Verify `.psefo` claims against frozen tables (and optional archived `options.documents`) with exact
 * `BigUint/Rat` arithmetic, pre-rounded intervals, Strong Kleene K3 logic, strict `dataset.sha256` validation (`E402`),
 * documentary claim checking, and SHA-256 provenance prints.
 */
export async function check(source, tables = {}, options = {}) {
  await init();
  const textsJson = normalizeTexts(source, options.vocab);
  const tablesJson = normalizeTables(tables);
  const docsJson = normalizeDocuments(options.documents);
  return JSON.parse(wrapWasm(() => wasmCheckFull(textsJson, tablesJson, docsJson)));
}

/**
 * Adjudicate `.psefo` claims across multiple conflicting or corroborating data sources under Belnap FOUR logic (`true`, `false`, `unproven`, `both`).
 */
export async function checkMultiSource(source, sources = {}, options = {}) {
  await init();
  const textsJson = normalizeTexts(source, options.vocab);
  const encoded = {};
  for (const [srcName, tables] of Object.entries(sources)) {
    encoded[String(srcName)] = normalizeTables(tables);
  }
  return JSON.parse(wrapWasm(() => wasmCheckMultiSource(textsJson, JSON.stringify(encoded))));
}

/**
 * Parse and statically type-check `.psefo` source without row data, returning structured E001-E613 diagnostics.
 */
export async function diagnose(source, options = {}) {
  await init();
  const textsJson = normalizeTexts(source, options.vocab);
  return JSON.parse(wrapWasm(() => wasmDiagnose(textsJson)));
}

/**
 * Format `.psefo` source into lossless canonical `psefo/1` text.
 */
export async function format(source, options = {}) {
  await init();
  const single = typeof source === 'string' && options.vocab === undefined;
  const textsJson = normalizeTexts(source, options.vocab);
  const formatted = JSON.parse(wrapWasm(() => wasmFmt(textsJson)));
  return single ? formatted['claim.psefo'] : formatted;
}

/**
 * Build the canonical `psefo/1` JSON AST.
 */
export async function tree(source, options = {}) {
  await init();
  const textsJson = normalizeTexts(source, options.vocab);
  return JSON.parse(wrapWasm(() => wasmTree(textsJson, Boolean(options.published))));
}

/**
 * Answer every `ask` over frozen tables. Each answer comes with the claims that state it, already proved.
 */
export async function ask(source, tables = {}, options = {}) {
  await init();
  const textsJson = normalizeTexts(source, options.vocab);
  const tablesJson = normalizeTables(tables);
  return JSON.parse(wrapWasm(() => wasmAsk(textsJson, tablesJson)));
}

/**
 * Read the rows of every table in every `psefo` block from frozen tables.
 */
export async function readTables(source, tables = {}, options = {}) {
  await init();
  const textsJson = normalizeTexts(source, options.vocab);
  const tablesJson = normalizeTables(tables);
  return JSON.parse(wrapWasm(() => wasmReadTables(textsJson, tablesJson)));
}

/**
 * Read the points (or box statistics) of every figure in every `psefo` block from frozen tables.
 */
export async function readFigures(source, tables = {}, options = {}) {
  await init();
  const textsJson = normalizeTexts(source, options.vocab);
  const tablesJson = normalizeTables(tables);
  return JSON.parse(wrapWasm(() => wasmReadFigures(textsJson, tablesJson)));
}

/**
 * Read the instantiated entity profiles of every `dossier` block from frozen tables.
 */
export async function readDossiers(source, tables = {}, options = {}) {
  await init();
  const textsJson = normalizeTexts(source, options.vocab);
  const tablesJson = normalizeTables(tables);
  return JSON.parse(wrapWasm(() => wasmReadDossiers(textsJson, tablesJson)));
}

/**
 * Run Level-3 causal recheck comparing archived `record` blocks against fresh verdicts (enforces strict `E402` sha256).
 */
export async function recheck(source, tables = {}, options = {}) {
  await init();
  const textsJson = normalizeTexts(source, options.vocab);
  const tablesJson = normalizeTables(tables);
  const docsJson = normalizeDocuments(options.documents);
  return JSON.parse(wrapWasm(() => wasmRecheck(textsJson, tablesJson, docsJson)));
}

/**
 * Structured edition-to-edition diff between two snapshots without requiring embedded `record` blocks.
 */
export async function recheckDiff(oldSource, oldTables, newSource, newTables, options = {}) {
  await init();
  const oldTextsJson = normalizeTexts(oldSource, options.oldVocab ?? options.vocab);
  const oldTablesJson = oldTables == null ? undefined : normalizeTables(oldTables);
  const newTextsJson = normalizeTexts(newSource, options.newVocab ?? options.vocab);
  const newTablesJson = normalizeTables(newTables);
  const oldDocsJson = normalizeDocuments(options.oldDocuments);
  const newDocsJson = normalizeDocuments(options.newDocuments ?? options.documents);
  return JSON.parse(
    wrapWasm(() => wasmRecheckDiff(oldTextsJson, oldTablesJson, newTextsJson, newTablesJson, oldDocsJson, newDocsJson))
  );
}

/**
 * Evaluate every claim and automatically seal canonical `record` blocks (with all 4 SHA-256 prints) into `.psefo` texts.
 */
export async function seal(source, tables = {}, options = {}) {
  await init();
  const textsJson = normalizeTexts(source, options.vocab);
  const tablesJson = normalizeTables(tables);
  const at = options.at ?? new Date().toISOString().replace(/\.\d{3}Z$/, 'Z');
  const docsJson = normalizeDocuments(options.documents);
  return JSON.parse(wrapWasm(() => wasmSeal(textsJson, tablesJson, at, docsJson)));
}

/**
 * Build canonical RFC 6962 `psefo-receipt/1` receipts in JS/WASM (Ed25519-signed when `options.secretKeyHex` is provided,
 * and hybrid NIST PQC when `options.pqAlgorithm` is `'ml-dsa-65'` or `'slh-dsa-sha2-128s'`).
 */
export async function buildReceipts(source, tables = {}, options = {}) {
  await init();
  const textsJson = normalizeTexts(source, options.vocab);
  const tablesJson = normalizeTables(tables);
  const origin = options.origin ?? 'psefo.local';
  const timestamp = options.timestamp ?? new Date().toISOString().replace(/\.\d{3}Z$/, 'Z');
  const secretKeyHex = options.secretKeyHex ?? undefined;
  const pqAlgorithm = options.pqAlgorithm ?? undefined;
  const pqSeedHex = options.pqSeedHex ?? undefined;
  const docsJson = normalizeDocuments(options.documents);
  if (pqAlgorithm || pqSeedHex) {
    return JSON.parse(
      wrapWasm(() =>
        wasmBuildReceiptsHybrid(textsJson, tablesJson, origin, timestamp, secretKeyHex, pqAlgorithm, pqSeedHex, docsJson)
      )
    );
  }
  return JSON.parse(wrapWasm(() => wasmBuildReceipts(textsJson, tablesJson, origin, timestamp, secretKeyHex, docsJson)));
}

/**
 * Sign (or re-sign) a canonical `psefo-receipt/1` receipt with an Ed25519 key (and optional hybrid NIST PQC algorithm).
 */
export async function signReceipt(receipt, secretKeyHex, options = {}) {
  await init();
  const raw = typeof receipt === 'string' ? receipt : JSON.stringify(receipt);
  const pqAlgorithm = typeof options === 'string' ? options : options?.pqAlgorithm;
  const pqSeedHex = typeof options === 'object' ? options?.pqSeedHex : undefined;
  if (pqAlgorithm || pqSeedHex) {
    return JSON.parse(wrapWasm(() => wasmSignReceiptHybrid(raw, secretKeyHex, pqAlgorithm, pqSeedHex)));
  }
  return JSON.parse(wrapWasm(() => wasmSignReceipt(raw, secretKeyHex)));
}

/**
 * Derive the lowercase-hex Ed25519 public key from a 32-byte hex secret key.
 */
export async function derivePubkey(secretKeyHex) {
  await init();
  return wrapWasm(() => wasmDerivePubkey(secretKeyHex));
}

/**
 * Offline verification of a `psefo-receipt/1` cryptographic claim receipt (RFC 6962 Merkle + Ed25519 + optional PQC).
 */
export async function verifyReceipt(receipt, pinnedPubkey) {
  await init();
  const raw = typeof receipt === 'string' ? receipt : JSON.stringify(receipt);
  return JSON.parse(wrapWasm(() => wasmVerifyReceipt(raw, pinnedPubkey ?? undefined)));
}

/**
 * Export a `psefo-receipt/1` receipt as W3C PROV-DM (`'prov-dm'`), C2PA assertion (`'c2pa'`), or Sigstore Rekor (`'sigstore'`).
 */
export async function exportReceipt(receipt, format = 'prov-dm', assetSha256) {
  await init();
  const raw = typeof receipt === 'string' ? receipt : JSON.stringify(receipt);
  return JSON.parse(wrapWasm(() => wasmExportReceipt(raw, format, assetSha256 ?? undefined)));
}

/**
 * Format an ISO date (`YYYY-MM-DD`) in a Psefo locale (`en`, `pt`, `es`, `fr`, `de`).
 */
export async function formatDay(day, language = 'en') {
  await init();
  return wrapWasm(() => wasmDay(day, language));
}

/**
 * Print a slot of a text, `{id modifiers}`, from the entry `tree` gives under `numbers`:
 * `printSlot(entry, 'in_billions 1', 'pt')` is `1,2 bilhão`. A slot the claim does not decide is refused.
 */
export async function printSlot(entry, modifiers = '', language = 'en') {
  await init();
  return wrapWasm(() => wasmPrintSlot(JSON.stringify(entry), modifiers, language));
}

/**
 * Return all 29 stable Psefo diagnostic codes (`E001`-`E501`).
 */
export async function codes() {
  await init();
  return JSON.parse(wasmCodes());
}

/**
 * Return the normative Draft 2020-12 JSON Schema for the `psefo/1` AST.
 */
export async function schema() {
  await init();
  return JSON.parse(wasmSchema());
}
