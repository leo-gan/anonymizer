"""Compatibility wrapper around ``id_extract.extract``.

The hybrid pipeline still calls this name. Detection lives in the
``id-extract`` package. This module does not replace text.
"""

from __future__ import annotations

from typing import Dict, Iterable, List

from id_extract import extract, extract_many
from id_extract.types import Entity as EntityDict


def extract_entities_via_regex(text: str, patterns: Dict[str, str]) -> List[EntityDict]:
    """Scan ``text`` with the given pattern map. See ``id_extract.extract``."""
    return extract(text, patterns=patterns)


def extract_entities_many_via_regex(
    texts: Iterable[str], patterns: Dict[str, str]
) -> List[List[EntityDict]]:
    """Batch-scan ``texts`` with the given pattern map in a single native call."""
    return extract_many(texts, patterns=patterns)
