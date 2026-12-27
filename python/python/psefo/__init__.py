"""Native Rust bindings for Psefo: exact-rational verification, RLVR oracle, and cryptographic receipts."""

from __future__ import annotations

import json
from typing import Any, Mapping, Sequence

from . import _psefo

__version__: str = _psefo.__version__
__all__ = [
    "__version__",
    "PsefoError",
    "check",
    "check_multi_source",
    "diagnose",
    "format",
    "tree",
    "ask",
    "read_tables",
    "read_figures",
    "read_dossiers",
    "recheck",
    "recheck_diff",
    "seal",
    "build_receipts",
    "sign_receipt",
    "derive_pubkey",
    "verify_receipt",
    "score_rlvr",
    "score_rlvr_batch",
    "detect_claims",
    "audit_prose",
    "check_alignment",
    "extract_block",
    "day_in_full",
    "format_day",
    "print_slot",
    "codes",
    "schema",
    "check_schema",
]


class PsefoError(ValueError):
    """Raised when Psefo parsing, static rules, or receipt verification fails."""


def _normalize_texts(source: str | Mapping[str, str], vocab: str | None = None) -> dict[str, str]:
    texts: dict[str, str] = {}
    if vocab is not None:
        texts["vocab.psefo"] = vocab
    if isinstance(source, str):
        texts["claim.psefo"] = source
    elif isinstance(source, Mapping):
        for k, v in source.items():
            texts[str(k)] = str(v)
    else:
        raise TypeError(f"source must be str or Mapping[str, str], got {type(source).__name__}")
    return texts


def _serialize_table(value: Any) -> str:
    if isinstance(value, str):
        return value
    # Duck-type pandas DataFrame
    if hasattr(value, "to_dict") and callable(value.to_dict):
        try:
            rows = value.to_dict(orient="records")
        except TypeError:
            rows = value.to_dict()
        return "\n".join(json.dumps(r, ensure_ascii=False) for r in rows)
    # Duck-type polars DataFrame
    if hasattr(value, "to_dicts") and callable(value.to_dicts):
        rows = value.to_dicts()
        return "\n".join(json.dumps(r, ensure_ascii=False) for r in rows)
    if isinstance(value, Sequence) and not isinstance(value, (bytes, bytearray)):
        return "\n".join(json.dumps(r, ensure_ascii=False) for r in value)
    raise TypeError(
        f"table value must be JSONL str, sequence of row dicts, or pandas/polars DataFrame; got {type(value).__name__}"
    )


def _normalize_tables(tables: Mapping[str, Any]) -> str:
    if not isinstance(tables, Mapping):
        raise TypeError(f"tables must be Mapping[str, str | list[dict] | DataFrame], got {type(tables).__name__}")
    encoded = {str(name): _serialize_table(val) for name, val in tables.items()}
    return json.dumps(encoded, ensure_ascii=False)


def _call(fn: Any, *args: Any) -> Any:
    try:
        return fn(*args)
    except ValueError as exc:
        raise PsefoError(str(exc)) from exc


def _normalize_documents(documents: Mapping[str, str] | None) -> str | None:
    if documents is None:
        return None
    if not isinstance(documents, Mapping):
        raise TypeError(f"documents must be Mapping[str, str], got {type(documents).__name__}")
    return json.dumps({str(k): str(v) for k, v in documents.items()}, ensure_ascii=False)


def check(
    source: str | Mapping[str, str],
    tables: Mapping[str, Any] | None = None,
    *,
    vocab: str | None = None,
    documents: Mapping[str, str] | None = None,
) -> dict[str, Any]:
    """Verify `.psefo` claims against frozen tables and optional archived documents with strict `E402` SHA-256 checks."""
    texts_json = json.dumps(_normalize_texts(source, vocab=vocab), ensure_ascii=False)
    tables_json = _normalize_tables(tables or {})
    docs_json = _normalize_documents(documents)
    return json.loads(_call(_psefo.check_json, texts_json, tables_json, docs_json))


def check_multi_source(
    source: str | Mapping[str, str],
    sources: Mapping[str, Mapping[str, Any]],
    *,
    vocab: str | None = None,
) -> dict[str, Any]:
    """Adjudicate `.psefo` claims across multiple authoritative or conflicting data sources under Belnap FOUR logic."""
    texts_json = json.dumps(_normalize_texts(source, vocab=vocab), ensure_ascii=False)
    encoded_sources = json.dumps(
        {str(name): _normalize_tables(tables) for name, tables in sources.items()},
        ensure_ascii=False,
    )
    return json.loads(_call(_psefo.check_multi_source_json, texts_json, encoded_sources))


def diagnose(
    source: str | Mapping[str, str],
    *,
    vocab: str | None = None,
) -> dict[str, Any]:
    """Parse and run all static E001-E501 checks without reading table rows."""
    texts_json = json.dumps(_normalize_texts(source, vocab=vocab), ensure_ascii=False)
    return json.loads(_call(_psefo.diagnose_json, texts_json))


def format(
    source: str | Mapping[str, str],
    *,
    vocab: str | None = None,
) -> str | dict[str, str]:
    """Format `.psefo` source into lossless canonical Psefo/1 text."""
    single = isinstance(source, str) and vocab is None
    texts_json = json.dumps(_normalize_texts(source, vocab=vocab), ensure_ascii=False)
    formatted: dict[str, str] = json.loads(_call(_psefo.format_json, texts_json))
    if single:
        return formatted["claim.psefo"]
    return formatted


def tree(
    source: str | Mapping[str, str],
    *,
    published: bool = False,
    vocab: str | None = None,
) -> dict[str, Any]:
    """Build the canonical `psefo/1` JSON AST."""
    texts_json = json.dumps(_normalize_texts(source, vocab=vocab), ensure_ascii=False)
    return json.loads(_call(_psefo.tree_json, texts_json, published))


def ask(
    source: str | Mapping[str, str],
    tables: Mapping[str, Any] | None = None,
    *,
    vocab: str | None = None,
) -> dict[str, Any]:
    """Answer every `ask` over frozen tables; each answer comes with the claims that state it, already proved."""
    texts_json = json.dumps(_normalize_texts(source, vocab=vocab), ensure_ascii=False)
    tables_json = _normalize_tables(tables or {})
    return json.loads(_call(_psefo.ask_json, texts_json, tables_json))


def read_tables(
    source: str | Mapping[str, str],
    tables: Mapping[str, Any] | None = None,
    *,
    vocab: str | None = None,
) -> dict[str, Any]:
    """Read the rows of every table in every `psefo` block from frozen tables."""
    texts_json = json.dumps(_normalize_texts(source, vocab=vocab), ensure_ascii=False)
    tables_json = _normalize_tables(tables or {})
    return json.loads(_call(_psefo.read_tables_json, texts_json, tables_json))


def read_figures(
    source: str | Mapping[str, str],
    tables: Mapping[str, Any] | None = None,
    *,
    vocab: str | None = None,
) -> dict[str, Any]:
    """Read the points (or box statistics) of every figure in every `psefo` block from frozen tables."""
    texts_json = json.dumps(_normalize_texts(source, vocab=vocab), ensure_ascii=False)
    tables_json = _normalize_tables(tables or {})
    return json.loads(_call(_psefo.read_figures_json, texts_json, tables_json))


def read_dossiers(
    source: str | Mapping[str, str],
    tables: Mapping[str, Any] | None = None,
    *,
    vocab: str | None = None,
) -> dict[str, Any]:
    """Read the instantiated entity profiles of every `dossier` block from frozen tables."""
    texts_json = json.dumps(_normalize_texts(source, vocab=vocab), ensure_ascii=False)
    tables_json = _normalize_tables(tables or {})
    return json.loads(_call(_psefo.read_dossiers_json, texts_json, tables_json))


def recheck(
    source: str | Mapping[str, str],
    tables: Mapping[str, Any] | None = None,
    *,
    vocab: str | None = None,
    documents: Mapping[str, str] | None = None,
) -> dict[str, Any]:
    """Run Level-3 causal recheck comparing archived `record` blocks against fresh verdicts."""
    texts_json = json.dumps(_normalize_texts(source, vocab=vocab), ensure_ascii=False)
    tables_json = _normalize_tables(tables or {})
    docs_json = _normalize_documents(documents)
    return json.loads(_call(_psefo.recheck_json, texts_json, tables_json, docs_json))


def recheck_diff(
    old_source: str | Mapping[str, str],
    old_tables: Mapping[str, Any] | None,
    new_source: str | Mapping[str, str],
    new_tables: Mapping[str, Any],
    *,
    vocab: str | None = None,
    old_vocab: str | None = None,
    new_vocab: str | None = None,
    old_documents: Mapping[str, str] | None = None,
    new_documents: Mapping[str, str] | None = None,
) -> dict[str, Any]:
    """Structured edition-to-edition diff between two snapshots without requiring embedded `record` blocks."""
    old_texts_json = json.dumps(_normalize_texts(old_source, vocab=old_vocab or vocab), ensure_ascii=False)
    old_tables_json = _normalize_tables(old_tables) if old_tables is not None else None
    new_texts_json = json.dumps(_normalize_texts(new_source, vocab=new_vocab or vocab), ensure_ascii=False)
    new_tables_json = _normalize_tables(new_tables)
    return json.loads(
        _call(
            _psefo.recheck_diff_json,
            old_texts_json,
            old_tables_json,
            new_texts_json,
            new_tables_json,
            _normalize_documents(old_documents),
            _normalize_documents(new_documents),
        )
    )


def seal(
    source: str | Mapping[str, str],
    tables: Mapping[str, Any] | None = None,
    *,
    at: str,
    vocab: str | None = None,
    documents: Mapping[str, str] | None = None,
) -> dict[str, Any]:
    """Evaluate every claim and seal canonical `record` blocks (with all 4 SHA-256 prints) into `.psefo` texts."""
    texts_json = json.dumps(_normalize_texts(source, vocab=vocab), ensure_ascii=False)
    tables_json = _normalize_tables(tables or {})
    docs_json = _normalize_documents(documents)
    return json.loads(_call(_psefo.seal_json, texts_json, tables_json, at, docs_json))


def build_receipts(
    source: str | Mapping[str, str],
    tables: Mapping[str, Any] | None = None,
    *,
    origin: str = "psefo.local",
    timestamp: str,
    secret_key_hex: str | None = None,
    vocab: str | None = None,
    documents: Mapping[str, str] | None = None,
    pq_algorithm: str | None = None,
    pq_seed_hex: str | None = None,
) -> dict[str, Any]:
    """Build canonical RFC 6962 `psefo-receipt/1` receipts (Ed25519 + optional hybrid FIPS 204/205 PQC)."""
    texts_json = json.dumps(_normalize_texts(source, vocab=vocab), ensure_ascii=False)
    tables_json = _normalize_tables(tables or {})
    docs_json = _normalize_documents(documents)
    return json.loads(
        _call(
            _psefo.build_receipts_json,
            texts_json,
            tables_json,
            origin,
            timestamp,
            secret_key_hex,
            docs_json,
            pq_algorithm,
            pq_seed_hex,
        )
    )


def sign_receipt(
    receipt: str | Mapping[str, Any],
    secret_key_hex: str,
    *,
    pq_algorithm: str | None = None,
    pq_seed_hex: str | None = None,
) -> dict[str, Any]:
    """Sign a canonical `psefo-receipt/1` receipt with an Ed25519 key (and optional hybrid PQC algorithm)."""
    raw = receipt if isinstance(receipt, str) else json.dumps(receipt, ensure_ascii=False)
    return json.loads(_call(_psefo.sign_receipt_json, raw, secret_key_hex, pq_algorithm, pq_seed_hex))


def export_receipt(
    receipt: str | Mapping[str, Any],
    fmt: str = "prov-dm",
    *,
    asset_sha256: str | None = None,
) -> dict[str, Any]:
    """Export a `psefo-receipt/1` receipt as W3C PROV-DM (`prov-dm`), C2PA (`c2pa`), or Sigstore (`sigstore`)."""
    raw = receipt if isinstance(receipt, str) else json.dumps(receipt, ensure_ascii=False)
    return json.loads(_call(_psefo.export_receipt_json, raw, fmt, asset_sha256))


def derive_pubkey(secret_key_hex: str) -> str:
    """Derive the lowercase-hex Ed25519 public key from a 32-byte hex secret key."""
    return str(_call(_psefo.derive_pubkey, secret_key_hex))


def verify_receipt(
    receipt: str | Mapping[str, Any],
    *,
    pinned_pubkey: str | None = None,
) -> dict[str, Any]:
    """Verify an offline `psefo-receipt/1` cryptographic claim receipt (RFC 6962 Merkle + Ed25519)."""
    raw = receipt if isinstance(receipt, str) else json.dumps(receipt, ensure_ascii=False)
    return json.loads(_call(_psefo.verify_receipt_json, raw, pinned_pubkey))


def score_rlvr(
    candidate: str,
    vocab: str,
    tables: Mapping[str, Any] | None = None,
    *,
    expected: str = "true",
) -> dict[str, Any]:
    """Evaluate a single candidate `.psefo` output with the microsecond in-process RLVR oracle."""
    tables_json = _normalize_tables(tables) if tables is not None else None
    return json.loads(_call(_psefo.score_rlvr_json, candidate, vocab, tables_json, expected))


def score_rlvr_aligned(
    candidate: str,
    vocab: str,
    prose: str,
    tables: Mapping[str, Any] | None = None,
    *,
    expected: str = "true",
) -> dict[str, Any]:
    """Evaluate a candidate `.psefo` output with Layer 3 alignment gating to prevent RLVR reward hacking."""
    tables_json = _normalize_tables(tables) if tables is not None else None
    return json.loads(_call(_psefo.score_rlvr_aligned_json, candidate, vocab, prose, tables_json, expected))


def score_rlvr_batch(
    candidates: Sequence[str],
    vocab: str,
    tables: Mapping[str, Any] | None = None,
    *,
    expected: str = "true",
) -> list[dict[str, Any]]:
    """Score a batch of candidate `.psefo` outputs with a single GIL release (ideal for GRPO rollouts)."""
    tables_json = _normalize_tables(tables) if tables is not None else None
    return json.loads(_call(_psefo.score_rlvr_batch_json, list(candidates), vocab, tables_json, expected))


def detect_claims(prose: str) -> list[dict[str, Any]]:
    """Detect quantitative claim spans in prose across en, pt, es, fr, and de."""
    return json.loads(_call(_psefo.detect_claims_json, prose))


def audit_prose(prose: str, *, known_ids: Sequence[str] | None = None) -> dict[str, Any]:
    """Audit prose claim coverage against optional known `.psefo` claim IDs."""
    ids = list(known_ids) if known_ids is not None else None
    return json.loads(_call(_psefo.audit_prose_json, prose, ids))


def check_alignment(prose: str, claim_psefo: str, vocab: str) -> dict[str, Any]:
    """Check structural semantic alignment between a prose sentence and a formal `.psefo` claim."""
    return json.loads(_call(_psefo.check_alignment_json, prose, claim_psefo, vocab))


def extract_block(text: str) -> str:
    """Extract a fenced `.psefo` code block from an LLM completion, or return trimmed text."""
    return str(_psefo.extract_block(text))


def format_day(day: str, language: str = "en") -> str:
    """Format an ISO date (`YYYY-MM-DD`) according to Psefo locale conventions."""
    return str(_call(_psefo.format_day, day, language))


def day_in_full(date: str, language: str = "en") -> str:
    """Write a day, a month or a year in full: `day_in_full("2026-11-18", "pt")` is `18 de novembro de 2026`."""
    return str(_call(_psefo.day_in_full, date, language))


def print_slot(entry: Mapping[str, Any], modifiers: str = "", language: str = "en") -> str:
    """Print a slot of a text from an entry of `tree(...)["numbers"]`: `print_slot(entry, "in_billions 1", "pt")` is `1,2 bilhão`."""
    return str(_call(_psefo.print_slot, json.dumps(entry), modifiers, language))


def codes() -> dict[str, str]:
    """Return all 31 stable Psefo diagnostic codes (`E001`-`E501`) and their descriptions."""
    return json.loads(_psefo.codes_json())


def schema() -> dict[str, Any]:
    """Return the normative Draft 2020-12 JSON Schema for the `psefo/1` AST."""
    return json.loads(_psefo.schema_json())


def check_schema() -> dict[str, Any]:
    """Return the normative Draft 2020-12 JSON Schema for `psefo check --json` verdicts."""
    return json.loads(_psefo.check_schema_json())
