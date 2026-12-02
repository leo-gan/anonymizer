"""Locate and apply non-overlapping replacement intervals.

Entity texts are found in the full document with the same word-boundary
rules as before. Longer intervals win when two hits overlap, so
``John Doe`` is replaced and the inner ``John`` is left alone.
"""

from __future__ import annotations

from bisect import bisect_right
import re
from typing import Dict, Iterable, List, Sequence, Tuple

from pdf_anonymizer_core._native_loader import get_native

Span = Tuple[int, int, str]


def _is_word_char(ch: str) -> bool:
    return ch.isalnum() or ch == "_"


def make_boundary_pattern(text: str) -> str:
    """Word-boundary wrap when the first/last character is alphanumeric."""
    prefix = r"\b" if _is_word_char(text[0]) else ""
    suffix = r"\b" if _is_word_char(text[-1]) else ""
    return f"{prefix}{re.escape(text)}{suffix}"


def locate_spans(full_text: str, entity_texts: Iterable[str]) -> List[Span]:
    """Find every bounded occurrence of each entity text in ``full_text``."""
    texts = [text for text in entity_texts if text]
    if not full_text or not texts:
        return []
    native = get_native()
    if native is not None:
        return list(native.locate_spans(full_text, texts))
    spans: List[Span] = []
    seen = set()
    full_len = len(full_text)
    for text in texts:
        if text in seen:
            continue
        seen.add(text)
        check_left = _is_word_char(text[0])
        check_right = _is_word_char(text[-1])
        text_len = len(text)
        pos = 0
        while True:
            idx = full_text.find(text, pos)
            if idx == -1:
                break
            end = idx + text_len
            left_ok = not check_left or idx == 0 or not _is_word_char(full_text[idx - 1])
            right_ok = (
                not check_right or end == full_len or not _is_word_char(full_text[end])
            )
            if left_ok and right_ok:
                spans.append((idx, end, text))
                pos = end
            else:
                pos = idx + 1
    return spans


def pick_non_overlapping(spans: Sequence[Span]) -> List[Span]:
    """Keep longest spans first; drop any that overlap an accepted span."""
    if len(spans) <= 1:
        return list(spans)
    native = get_native()
    if native is not None:
        return list(native.pick_non_overlapping(list(spans)))
    ordered = sorted(spans, key=lambda item: (item[1] - item[0], -item[0]), reverse=True)
    accepted: List[Span] = []
    taken_starts: List[int] = []
    taken_ends: List[int] = []
    for start, end, text in ordered:
        idx = bisect_right(taken_starts, start)
        if idx > 0 and taken_ends[idx - 1] > start:
            continue
        if idx < len(taken_starts) and taken_starts[idx] < end:
            continue
        taken_starts.insert(idx, start)
        taken_ends.insert(idx, end)
        accepted.append((start, end, text))
    return accepted


def apply_spans(full_text: str, spans: Sequence[Span], mapping: Dict[str, str]) -> str:
    """Write non-overlapping replacements in a single forward pass."""
    if not spans:
        return full_text
    out: List[str] = []
    cursor = 0
    for start, end, text in sorted(spans, key=lambda item: item[0]):
        replacement = mapping.get(text)
        if replacement is None or start < cursor:
            continue
        out.append(full_text[cursor:start])
        out.append(replacement)
        cursor = end
    if not out:
        return full_text
    out.append(full_text[cursor:])
    return "".join(out)


def replace_entities(full_text: str, entity_texts: Iterable[str], mapping: Dict[str, str]) -> str:
    """Locate, resolve overlaps, and replace. Empty entity list is a no-op."""
    texts = [text for text in entity_texts if text]
    if not texts or not full_text:
        return full_text
    native = get_native()
    if native is not None:
        return str(native.replace_entities(full_text, texts, mapping))
    spans = pick_non_overlapping(locate_spans(full_text, texts))
    return apply_spans(full_text, spans, mapping)


def replace_entities_file(
    in_path: str,
    out_path: str,
    entity_texts: Iterable[str],
    mapping: Dict[str, str],
    *,
    chunk_bytes: int = 4 * 1024 * 1024,
) -> int:
    """Stream-replace entities from ``in_path`` to ``out_path`` with bounded RAM."""
    texts = [text for text in entity_texts if text]
    native = get_native()
    if native is not None:
        return int(
            native.replace_entities_file(in_path, out_path, texts, mapping, chunk_bytes)
        )
    with open(in_path, "r", encoding="utf-8") as src:
        content = src.read()
    replaced = replace_entities(content, texts, mapping)
    with open(out_path, "w", encoding="utf-8") as dst:
        dst.write(replaced)
    return 0 if replaced == content else 1
