"""Linear-time Rust regex-automata scan plus checksum relabel.

Returns placements, never replacements.
"""

from __future__ import annotations

from typing import Dict, Iterable, List, Optional, Tuple, Union

from id_extract import _native
from id_extract.types import Entity

OptInArg = Optional[Union[bool, str, Iterable[str]]]


def _normalize_countries_arg(
    countries: Optional[Iterable[str] | str],
) -> Optional[List[str]]:
    if countries is None:
        return None
    if isinstance(countries, str):
        stripped = countries.strip()
        if not stripped or stripped.lower() == "all":
            return None
        return [stripped]
    items = [str(code).strip() for code in countries if str(code).strip()]
    if not items or any(code.upper() == "ALL" for code in items):
        return None
    return items


def _normalize_opt_in_arg(
    opt_in: OptInArg,
) -> Tuple[Optional[str], Optional[List[str]]]:
    if opt_in is None or opt_in is False:
        return None, None
    if opt_in is True:
        return "all", None
    if isinstance(opt_in, str):
        parts = [part.strip().upper() for part in opt_in.split(",") if part.strip()]
        if not parts or "ALL" in parts:
            return "all", None
        return "named", parts
    parts = [str(key).strip().upper() for key in opt_in if str(key).strip()]
    if not parts:
        return None, None
    if "ALL" in parts:
        return "all", None
    return "named", parts


def extract(
    text: str,
    patterns: Optional[Dict[str, str]] = None,
    *,
    countries: Optional[Iterable[str] | str] = "all",
    opt_in: OptInArg = None,
) -> List[Entity]:
    """Scan ``text`` for structured identifiers.

    ``patterns``, when given, is used as-is and ``countries`` / ``opt_in``
    are ignored. Otherwise the bundled map for ``countries`` is loaded.
    The default is every bundled country plus the universal patterns, and
    no state, provincial, or industry pattern.

    Matches that fail a registered checksum are kept and labeled
    ``<TYPE>_LIKE`` (for example ``IBAN_LIKE``), unless the type is strict.
    A strict failure is dropped. Offsets are character indexes in ``text``.
    """
    if patterns is not None:
        return _native.extract_custom(text, list(patterns.items()))
    norm_countries = _normalize_countries_arg(countries)
    opt_mode, opt_keys = _normalize_opt_in_arg(opt_in)
    return _native.extract(
        text,
        countries=norm_countries,
        opt_in_mode=opt_mode,
        opt_in_keys=opt_keys,
    )


def extract_many(
    texts: Iterable[str],
    patterns: Optional[Dict[str, str]] = None,
    *,
    countries: Optional[Iterable[str] | str] = "all",
    opt_in: OptInArg = None,
) -> List[List[Entity]]:
    """Batch-scan ``texts`` for structured identifiers in a single native call."""
    text_list = list(texts)
    if not text_list:
        return []
    if patterns is not None:
        return _native.extract_many_custom(text_list, list(patterns.items()))
    norm_countries = _normalize_countries_arg(countries)
    opt_mode, opt_keys = _normalize_opt_in_arg(opt_in)
    return _native.extract_many(
        text_list,
        countries=norm_countries,
        opt_in_mode=opt_mode,
        opt_in_keys=opt_keys,
    )
