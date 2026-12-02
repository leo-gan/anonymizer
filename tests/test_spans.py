"""Span-based replacement: longest interval wins, no overlap."""

from pdf_anonymizer_core.core import anonymize_file
from pdf_anonymizer_core.spans import (
    apply_spans,
    locate_spans,
    pick_non_overlapping,
    replace_entities,
)


def test_longer_span_wins_over_inner_name() -> None:
    text = "John Doe met John."
    spans = locate_spans(text, ["John Doe", "John"])
    kept = pick_non_overlapping(spans)
    mapping = {"John Doe": "PERSON_1", "John": "PERSON_1.v_1"}
    out = apply_spans(text, kept, mapping)
    assert out == "PERSON_1 met PERSON_1.v_1."


def test_word_boundary_skips_partial() -> None:
    text = "Johnson saw John."
    out = replace_entities(text, ["John"], {"John": "PERSON_1"})
    assert out == "Johnson saw PERSON_1."


def test_anonymize_uses_spans(mocker) -> None:
    mocker.patch("os.path.getsize", return_value=0)
    text = "John Doe and John went to Johnson."
    mocker.patch(
        "pdf_anonymizer_core.core.load_and_extract_text_from_file",
        return_value=(text, [text]),
    )
    mocker.patch(
        "pdf_anonymizer_core.core.identify_entities_with_llm",
        return_value=[
            {"text": "John Doe", "type": "PERSON", "base_form": "John Doe"},
            {"text": "John", "type": "PERSON", "base_form": "John Doe"},
        ],
    )
    mocker.patch(
        "pdf_anonymizer_core.core.extract_entities_via_regex",
        return_value=[],
    )
    anonymized, _mapping = anonymize_file("dummy.pdf", 1000, "dummy", "dummy")
    assert "John Doe" not in anonymized
    assert "Johnson" in anonymized
    assert anonymized.startswith("PERSON_1")


def test_longer_later_starting_span_wins_over_shorter_earlier_overlap() -> None:
    text = "a bc defg"
    out = replace_entities(
        text,
        ["a bc", "bc defg"],
        {"a bc": "SHORT", "bc defg": "LONG"},
    )
    assert out == "a LONG"


def test_equal_length_overlap_prefers_earliest_start() -> None:
    text = "ab cd ef"
    out = replace_entities(
        text,
        ["cd ef", "ab cd"],
        {"ab cd": "FIRST", "cd ef": "SECOND"},
    )
    assert out == "FIRST ef"


def test_non_alnum_edges_and_unicode_spans() -> None:
    text = "Pay $100.00 to Müller (müller@example.de) or +1-555-0100."
    mapping = {
        "$100.00": "AMT_1",
        "Müller": "PERSON_1",
        "müller@example.de": "EMAIL_1",
        "+1-555-0100": "PHONE_1",
    }
    out = replace_entities(text, mapping.keys(), mapping)
    assert out == "Pay AMT_1 to PERSON_1 (EMAIL_1) or PHONE_1."


def test_apply_spans_ignores_missing_mapping_keys() -> None:
    text = "Alice met Bob."
    spans = locate_spans(text, ["Alice", "Bob"])
    assert apply_spans(text, spans, {"Bob": "PERSON_2"}) == "Alice met PERSON_2."
    assert apply_spans(text, spans, {}) == text


def test_replace_entities_scales_to_thousands_of_spans() -> None:
    import time

    mapping = {f"user_{i}@example.com": f"EMAIL_{i}" for i in range(50)}
    text = (" ".join(mapping.keys()) + "\n") * 100  # 5,000 spans
    started = time.perf_counter()
    out = replace_entities(text, mapping.keys(), mapping)
    elapsed = time.perf_counter() - started
    assert "user_0@example.com" not in out
    assert "EMAIL_0" in out
    assert elapsed < 1.0


def test_native_and_pure_python_spans_parity(monkeypatch, tmp_path) -> None:
    from pdf_anonymizer_core.spans import replace_entities_file

    text = "John Doe met John, Müller ($100.00), and a bc defg."
    mapping = {
        "John Doe": "PERSON_1",
        "John": "PERSON_1.v_1",
        "Müller": "PERSON_2",
        "$100.00": "AMT_1",
        "a bc": "SHORT",
        "bc defg": "LONG",
    }
    monkeypatch.delenv("ANONYMIZER_PURE_PYTHON", raising=False)
    native_out = replace_entities(text, mapping.keys(), mapping)
    native_spans = locate_spans(text, mapping.keys())

    monkeypatch.setenv("ANONYMIZER_PURE_PYTHON", "1")
    py_out = replace_entities(text, mapping.keys(), mapping)
    py_spans = locate_spans(text, mapping.keys())

    assert native_out == py_out
    assert sorted(native_spans) == sorted(py_spans)

    # Streaming file replacement parity
    monkeypatch.delenv("ANONYMIZER_PURE_PYTHON", raising=False)
    src = tmp_path / "big.txt"
    dst = tmp_path / "big.out.txt"
    src.write_text((text + "\n") * 500, encoding="utf-8")
    count = replace_entities_file(
        str(src), str(dst), mapping.keys(), mapping, chunk_bytes=1024
    )
    assert count > 0
    assert dst.read_text(encoding="utf-8") == (py_out + "\n") * 500
