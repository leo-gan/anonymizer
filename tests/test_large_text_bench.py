"""The large-text harness runs. The 100 MB numbers live in the docs, not in CI."""

import json
import subprocess
import sys
from pathlib import Path


def test_large_text_harness_runs_on_a_small_file() -> None:
    root = Path(__file__).resolve().parents[1]
    completed = subprocess.run(
        [
            sys.executable,
            str(root / "scripts" / "bench_large_text.py"),
            "--bytes",
            "20000",
        ],
        cwd=root,
        check=True,
        capture_output=True,
        text=True,
    )
    result = json.loads(completed.stdout)
    assert result["bytes"] == 20000
    assert result["seconds"] >= 0
    assert result["max_rss_kib"] > 0


def test_split_text_safe_handles_large_spaceless_text_in_linear_time() -> None:
    import time

    from pdf_anonymizer_core.load_and_extract import split_text_safe

    payload = "Contact ada@example.com.\n" + ("a" * 500_000)
    started = time.perf_counter()
    chunks = split_text_safe(payload, chunk_size=100_000, chunk_overlap=1000)
    elapsed = time.perf_counter() - started
    assert elapsed < 1.0
    assert chunks[0].startswith("Contact ada@example.com.")
    assert all(len(chunk) <= 100_000 for chunk in chunks)
    assert len(chunks) >= 6


def test_split_text_safe_preserves_markdown_heading_boundaries() -> None:
    from pdf_anonymizer_core.load_and_extract import split_text_safe

    doc = "# Section One\n\nAlpha paragraph.\n\n# Section Two\n\nBeta paragraph."
    chunks = split_text_safe(doc, chunk_size=40, chunk_overlap=0, markdown=True)
    assert len(chunks) == 2
    assert "Section One" in chunks[0]
    assert "Section Two" in chunks[1]
