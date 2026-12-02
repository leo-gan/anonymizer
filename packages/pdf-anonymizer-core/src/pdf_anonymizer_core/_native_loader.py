"""Optional native Rust accelerator loader with transparent pure-Python fallback.

Set ``ANONYMIZER_PURE_PYTHON=1`` to force pure-Python execution (useful for
differential testing and benchmarking).
"""

from __future__ import annotations

import os
from typing import Any, Optional

try:
    from pdf_anonymizer_core import _native as _NATIVE_MODULE
except ImportError:
    _NATIVE_MODULE = None


def get_native() -> Optional[Any]:
    """Return the compiled ``pdf_anonymizer_core._native`` module, or ``None``."""
    if os.getenv("ANONYMIZER_PURE_PYTHON") == "1":
        return None
    return _NATIVE_MODULE
