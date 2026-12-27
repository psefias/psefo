export const VERSION: string;

export class PsefoError extends Error {
  constructor(message: string);
}

export type VerdictKind = 'true' | 'false' | 'unproven';
export type Verdict4Kind = 'true' | 'false' | 'unproven' | 'both';

export interface MultiSourceVerdict {
  verdict4: Verdict4Kind;
  contradictory: boolean;
  by_source: Record<string, VerdictKind>;
}

export interface MultiSourceResult {
  ok: boolean;
  summary: { total: number; true: number; false: number; unproven: number; both: number };
  verdicts: Record<string, MultiSourceVerdict>;
}

export interface CheckOptions {
  vocab?: string;
  documents?: Record<string, string>;
}

export interface TreeOptions {
  vocab?: string;
  published?: boolean;
}

export interface SealOptions extends CheckOptions {
  at?: string;
}

export interface RecheckDiffOptions {
  vocab?: string;
  oldVocab?: string;
  newVocab?: string;
  documents?: Record<string, string>;
  oldDocuments?: Record<string, string>;
  newDocuments?: Record<string, string>;
}

export type PqAlgorithm = 'ml-dsa-65' | 'slh-dsa-sha2-128s' | 'none';

export interface BuildReceiptsOptions extends CheckOptions {
  origin?: string;
  timestamp?: string;
  secretKeyHex?: string;
  pqAlgorithm?: PqAlgorithm;
  pqSeedHex?: string;
}

export interface Diagnostic {
  file: string;
  code: string;
  line: number;
  column: number;
  message: string;
}

export interface DiagnoseResult {
  ok: boolean;
  count: number;
  diagnostics: Diagnostic[];
}

export interface ClaimPrints {
  claim: string;
  measures: string;
  data: string;
  proof: string;
}

export interface ClaimEvaluation {
  verdict: VerdictKind;
  result: string;
  evidence: unknown[];
  reasons: string[];
}

export interface CheckResult {
  ok: boolean;
  engine: string;
  verdicts: Record<string, ClaimEvaluation>;
  prints: Record<string, ClaimPrints>;
  warnings: string[];
}

export interface RecheckResult {
  clean: boolean;
  recheck: Record<string, { status: string; causes: string[]; signature?: string; error?: string }>;
}

export interface SealResult {
  files: Record<string, string>;
  changed: Record<string, string>;
  summary: string;
  warnings: string[];
}

export interface BuildReceiptsResult {
  origin: string;
  tree_size: number;
  root_hash: string;
  signed: boolean;
  checkpoint: Record<string, unknown>;
  receipts: Record<string, Record<string, unknown>>;
  warnings: string[];
}

export type PsefoSource = string | Record<string, string>;
export type TableInput = Record<string, string | Record<string, unknown>[]>;

export function init(
  wasmSource?: Uint8Array | ArrayBuffer | WebAssembly.Module | URL | string
): Promise<void>;

export function check(
  source: PsefoSource,
  tables?: TableInput,
  options?: CheckOptions
): Promise<CheckResult>;

export function checkMultiSource(
  source: PsefoSource,
  sources: Record<string, TableInput>,
  options?: { vocab?: string }
): Promise<MultiSourceResult>;

export function diagnose(
  source: PsefoSource,
  options?: { vocab?: string }
): Promise<DiagnoseResult>;

export function format(source: string): Promise<string>;
export function format(
  source: PsefoSource,
  options: { vocab?: string }
): Promise<Record<string, string>>;

export function tree(
  source: PsefoSource,
  options?: TreeOptions
): Promise<Record<string, unknown>>;

export function recheck(
  source: PsefoSource,
  tables?: TableInput,
  options?: CheckOptions
): Promise<RecheckResult>;

export function recheckDiff(
  oldSource: PsefoSource,
  oldTables: TableInput | null | undefined,
  newSource: PsefoSource,
  newTables: TableInput,
  options?: RecheckDiffOptions
): Promise<RecheckResult>;

export function seal(
  source: PsefoSource,
  tables?: TableInput,
  options?: SealOptions
): Promise<SealResult>;

export function buildReceipts(
  source: PsefoSource,
  tables?: TableInput,
  options?: BuildReceiptsOptions
): Promise<BuildReceiptsResult>;

export function signReceipt(
  receipt: string | Record<string, unknown>,
  secretKeyHex: string,
  options?: { pqAlgorithm?: PqAlgorithm; pqSeedHex?: string }
): Promise<Record<string, unknown>>;

export function derivePubkey(secretKeyHex: string): Promise<string>;

export function verifyReceipt(
  receipt: string | Record<string, unknown>,
  pinnedPubkey?: string
): Promise<Record<string, unknown>>;

export function exportReceipt(
  receipt: string | Record<string, unknown>,
  format?: 'prov-dm' | 'c2pa' | 'sigstore',
  assetSha256?: string
): Promise<Record<string, unknown>>;

export function formatDay(day: string, language?: string): Promise<string>;

export function printSlot(entry: Record<string, unknown>, modifiers?: string, language?: string): Promise<string>;

export interface AnswerLine {
  place?: number;
  who: string;
  value?: string | string[];
  unit?: string;
  why?: string;
}

export interface Answer {
  /** Absent when there is none: `verdict` and `reasons` say why. */
  answer?: string | boolean | string[] | AnswerLine[];
  unit?: string;
  verdict: 'true' | 'false' | 'unproven';
  /** The answer as claims, already proved. */
  claim?: string;
  result: string;
  evidence: string[];
  reasons: string[];
}

export function ask(source: PsefoSource, tables?: TableInput, options?: { vocab?: string }): Promise<Record<string, Answer>>;

export function readTables(
  source: PsefoSource,
  tables?: TableInput,
  options?: { vocab?: string }
): Promise<Record<string, unknown[][]>>;

export function readFigures(
  source: PsefoSource,
  tables?: TableInput,
  options?: { vocab?: string }
): Promise<Record<string, unknown[][]>>;

export function readDossiers(
  source: PsefoSource,
  tables?: TableInput,
  options?: { vocab?: string }
): Promise<Record<string, unknown[][]>>;

export function codes(): Promise<Record<string, string>>;

export function schema(): Promise<Record<string, unknown>>;
