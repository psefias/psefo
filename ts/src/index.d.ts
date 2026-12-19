export const VERSION: string;

export class PsefoError extends Error {
  constructor(message: string);
}

export type VerdictKind = 'true' | 'false' | 'unproven';

export interface CheckOptions {
  vocab?: string;
}

export interface TreeOptions extends CheckOptions {
  published?: boolean;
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
  recheck: Record<string, { status: string; [key: string]: unknown }>;
}

export type PsefoSource = string | Record<string, string>;
export type TableInput = Record<string, string | Record<string, unknown>[]>;

export function init(
  wasmSource?: Uint8Array | ArrayBuffer | WebAssembly.Module | URL | string
): Promise<void>;

export function check(
  source: PsefoSource,
  tables: TableInput,
  options?: CheckOptions
): Promise<CheckResult>;

export function diagnose(
  source: PsefoSource,
  options?: CheckOptions
): Promise<DiagnoseResult>;

export function format(source: string): Promise<string>;
export function format(
  source: PsefoSource,
  options: CheckOptions
): Promise<Record<string, string>>;

export function tree(
  source: PsefoSource,
  options?: TreeOptions
): Promise<Record<string, unknown>>;

export function recheck(
  source: PsefoSource,
  tables: TableInput,
  options?: CheckOptions
): Promise<RecheckResult>;

export function verifyReceipt(
  receipt: string | Record<string, unknown>,
  pinnedPubkey?: string
): Promise<Record<string, unknown>>;

export function formatDay(day: string, language?: string): Promise<string>;

export function codes(): Promise<Record<string, string>>;

export function schema(): Promise<Record<string, unknown>>;
