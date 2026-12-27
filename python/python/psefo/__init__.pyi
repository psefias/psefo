from typing import Any, Literal, Mapping, Sequence, overload

__version__: str

class PsefoError(ValueError): ...

def ask(
    source: str | Mapping[str, str],
    tables: Mapping[str, Any] | None = ...,
    *,
    vocab: str | None = ...,
) -> dict[str, Any]: ...
def check(
    source: str | Mapping[str, str],
    tables: Mapping[str, Any],
    *,
    vocab: str | None = None,
) -> dict[str, Any]: ...

def diagnose(
    source: str | Mapping[str, str],
    *,
    vocab: str | None = None,
) -> dict[str, Any]: ...

@overload
def format(source: str, *, vocab: None = None) -> str: ...
@overload
def format(source: str | Mapping[str, str], *, vocab: str | None = None) -> str | dict[str, str]: ...

def tree(
    source: str | Mapping[str, str],
    *,
    published: bool = False,
    vocab: str | None = None,
) -> dict[str, Any]: ...

def recheck(
    source: str | Mapping[str, str],
    tables: Mapping[str, Any],
    *,
    vocab: str | None = None,
) -> dict[str, Any]: ...

def verify_receipt(
    receipt: str | Mapping[str, Any],
    *,
    pinned_pubkey: str | None = None,
) -> dict[str, Any]: ...

def score_rlvr(
    candidate: str,
    vocab: str,
    tables: Mapping[str, Any] | None = None,
    *,
    expected: Literal["true", "false", "unproven"] = "true",
) -> dict[str, Any]: ...

def score_rlvr_batch(
    candidates: Sequence[str],
    vocab: str,
    tables: Mapping[str, Any] | None = None,
    *,
    expected: Literal["true", "false", "unproven"] = "true",
) -> list[dict[str, Any]]: ...

def detect_claims(prose: str) -> list[dict[str, Any]]: ...

def audit_prose(prose: str, *, known_ids: Sequence[str] | None = None) -> dict[str, Any]: ...

def check_alignment(prose: str, claim_psefo: str, vocab: str) -> dict[str, Any]: ...

def extract_block(text: str) -> str: ...

def format_day(day: str, language: str = "en") -> str: ...

def day_in_full(date: str, language: str = "en") -> str: ...

def print_slot(entry: Mapping[str, Any], modifiers: str = "", language: str = "en") -> str: ...

def codes() -> dict[str, str]: ...

def schema() -> dict[str, Any]: ...

def check_schema() -> dict[str, Any]: ...
