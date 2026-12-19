/**
 * TypeScript / JavaScript bindings for Psefo (`psefo/1`), backed by the exact-rational Rust kernel in WebAssembly.
 * Works in Node.js 18+, Deno, Bun, browsers, Next.js, and Edge runtimes with zero runtime dependencies.
 */
import initWasm, {
  initSync,
  check_full as wasmCheckFull,
  diagnose as wasmDiagnose,
  fmt as wasmFmt,
  tree as wasmTree,
  recheck as wasmRecheck,
  verify_receipt as wasmVerifyReceipt,
  day as wasmDay,
  schema as wasmSchema,
  codes as wasmCodes,
} from '../wasm/psefo_wasm.js';

export const VERSION = '0.1.0';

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
  if (!tables || typeof tables !== 'object') {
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

function wrapWasm(fn) {
  try {
    return fn();
  } catch (err) {
    throw new PsefoError(err instanceof Error ? err.message : String(err));
  }
}

/**
 * Verify `.psefo` claims against frozen tables with exact `BigUint/Rat` arithmetic,
 * pre-rounded intervals, Strong Kleene K3 logic, and SHA-256 provenance prints.
 */
export async function check(source, tables, options = {}) {
  await init();
  const textsJson = normalizeTexts(source, options.vocab);
  const tablesJson = normalizeTables(tables);
  return JSON.parse(wrapWasm(() => wasmCheckFull(textsJson, tablesJson)));
}

/**
 * Parse and statically type-check `.psefo` source without row data, returning structured E001-E501 diagnostics.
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
 * Run Level-3 causal recheck comparing archived `record` blocks against fresh verdicts.
 */
export async function recheck(source, tables, options = {}) {
  await init();
  const textsJson = normalizeTexts(source, options.vocab);
  const tablesJson = normalizeTables(tables);
  return JSON.parse(wrapWasm(() => wasmRecheck(textsJson, tablesJson)));
}

/**
 * Offline verification of a `psefo-receipt/1` cryptographic claim receipt (RFC 6962 Merkle + Ed25519).
 */
export async function verifyReceipt(receipt, pinnedPubkey) {
  await init();
  const raw = typeof receipt === 'string' ? receipt : JSON.stringify(receipt);
  return JSON.parse(wrapWasm(() => wasmVerifyReceipt(raw, pinnedPubkey ?? undefined)));
}

/**
 * Format an ISO date (`YYYY-MM-DD`) in a Psefo locale (`en`, `pt`, `es`, `fr`, `de`).
 */
export async function formatDay(day, language = 'en') {
  await init();
  return wrapWasm(() => wasmDay(day, language));
}

/**
 * Return all 28 stable Psefo diagnostic codes (`E001`-`E501`).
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
