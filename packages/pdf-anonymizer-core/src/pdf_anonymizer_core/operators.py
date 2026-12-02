"""Per-type operators for how a found value is written into the masked file.

Default is ``replace`` (typed stand-ins such as PERSON_1). Other operators
change what the reader sees; the mapping still records original → written form
so deanonymize can reverse when the written form is unique.
"""

from __future__ import annotations

import base64
import hashlib
import hmac
import logging
import re
from datetime import date, datetime, timedelta
from typing import Dict, Iterable, Optional

from cryptography.hazmat.primitives.ciphers.aead import AESGCM

from pdf_anonymizer_core._native_loader import get_native
from pdf_anonymizer_core.validators import parent_type

logger = logging.getLogger(__name__)

OPERATOR_REPLACE = "replace"
OPERATOR_MASK = "mask"
OPERATOR_HASH = "hash"
OPERATOR_GENERALIZE = "generalize"
OPERATOR_SHIFT = "shift"
OPERATOR_FAKE = "fake"
OPERATOR_ENCRYPT = "encrypt"

OPERATORS = frozenset(
    {
        OPERATOR_REPLACE,
        OPERATOR_MASK,
        OPERATOR_HASH,
        OPERATOR_GENERALIZE,
        OPERATOR_SHIFT,
        OPERATOR_FAKE,
        OPERATOR_ENCRYPT,
    }
)

ENCRYPT_PREFIX = "ENC1_"
ENCRYPT_AAD = b"pdf-anonymizer-encrypt-v1"
ENCRYPT_SECRET_MESSAGE = (
    "The encrypt operator needs --encrypt-secret or ANONYMIZER_ENCRYPT_SECRET."
)
FAKE_SECRET_MESSAGE = (
    "The fake operator needs --fake-secret or ANONYMIZER_FAKE_SECRET."
)
_ENCRYPT_TOKEN = re.compile(rf"{re.escape(ENCRYPT_PREFIX)}[A-Za-z0-9_-]+")
_hash_low_entropy_warned = False

_ISO_DATE = re.compile(r"^(\d{4})-(\d{2})-(\d{2})")
_US_ZIP = re.compile(r"^(\d{5})(?:-\d{4})?$")
_ZIP_IN_TEXT = re.compile(r"\b(\d{5})(-\d{4})?\b")
_DIGITS = re.compile(r"\d")


def parse_operator_specs(specs: Optional[Iterable[str]]) -> Dict[str, str]:
    """Parse ``TYPE=operator`` strings. Unknown operators raise ValueError."""
    result: Dict[str, str] = {}
    if not specs:
        return result
    for raw in specs:
        if not raw or "=" not in raw:
            raise ValueError(
                f"Invalid --operator {raw!r}. Use TYPE=operator, e.g. CREDIT_CARD=mask."
            )
        type_name, operator = raw.split("=", 1)
        type_name = type_name.strip().upper()
        operator = operator.strip().lower()
        if not type_name:
            raise ValueError(f"Invalid --operator {raw!r}. Missing type name.")
        if operator not in OPERATORS:
            raise ValueError(
                f"Unknown operator {operator!r} for {type_name}. "
                f"Use one of: {', '.join(sorted(OPERATORS))}."
            )
        result[type_name] = operator
    return result


def operator_for_type(entity_type: str, operators: Optional[Dict[str, str]]) -> str:
    """Resolve the operator for a type. ``CREDIT_CARD_LIKE`` follows ``CREDIT_CARD``."""
    if not operators:
        return OPERATOR_REPLACE
    upper = entity_type.upper()
    if upper in operators:
        return operators[upper]
    parent = parent_type(upper)
    if parent in operators:
        return operators[parent]
    if upper.startswith("DATE") and "DATE" in operators:
        return operators["DATE"]
    return OPERATOR_REPLACE


def apply_operator(
    original: str,
    entity_type: str,
    placeholder: str,
    operator: str,
    base_form: Optional[str] = None,
    secret: str = "",
    encrypt_secret: str = "",
) -> str:
    """Return the string to write in place of ``original``."""
    if operator == OPERATOR_REPLACE:
        return placeholder
    if operator == OPERATOR_MASK:
        return mask_value(original, entity_type)
    if operator == OPERATOR_HASH:
        return hash_value(original)
    if operator == OPERATOR_GENERALIZE:
        return generalize_value(original, entity_type)
    if operator == OPERATOR_SHIFT:
        return shift_date_value(original, base_form or original)
    if operator == OPERATOR_FAKE:
        return fake_value(original, entity_type, base_form or original, secret)
    if operator == OPERATOR_ENCRYPT:
        return encrypt_value(original, encrypt_secret)
    return placeholder


def _encrypt_key(secret: str) -> bytes:
    return hashlib.sha256(
        f"pdf-anonymizer-encrypt-v1:{secret}".encode("utf-8")
    ).digest()


def encrypt_value(original: str, secret: str) -> str:
    """AES-256-GCM token. Same secret + same text always yields the same token."""
    if not secret:
        raise ValueError(ENCRYPT_SECRET_MESSAGE)
    native = get_native()
    if native is not None:
        return str(native.vault_encrypt_value(original, secret))
    key = _encrypt_key(secret)
    nonce = hmac.new(key, original.encode("utf-8"), hashlib.sha256).digest()[:12]
    cipher = AESGCM(key).encrypt(nonce, original.encode("utf-8"), ENCRYPT_AAD)
    blob = nonce + cipher
    token = base64.urlsafe_b64encode(blob).decode("ascii").rstrip("=")
    return f"{ENCRYPT_PREFIX}{token}"


def looks_like_encrypt_token(text: str) -> bool:
    return bool(text) and bool(_ENCRYPT_TOKEN.fullmatch(text.strip()))


def decrypt_value(token: str, secret: str) -> str:
    """Reverse ``encrypt_value``. Raises ValueError on a bad token or secret."""
    if not secret:
        raise ValueError(ENCRYPT_SECRET_MESSAGE)
    native = get_native()
    if native is not None:
        return str(native.vault_decrypt_value(token, secret))
    raw = token.strip()
    if not looks_like_encrypt_token(raw):
        raise ValueError("Not an encrypt token.")
    payload = raw[len(ENCRYPT_PREFIX) :]
    pad = "=" * ((4 - len(payload) % 4) % 4)
    try:
        blob = base64.urlsafe_b64decode(payload + pad)
    except (ValueError, OSError) as exc:
        raise ValueError("encrypt token is not valid base64.") from exc
    if len(blob) < 12 + 16:
        raise ValueError("encrypt token is truncated.")
    key = _encrypt_key(secret)
    try:
        plain = AESGCM(key).decrypt(blob[:12], blob[12:], ENCRYPT_AAD)
    except Exception as exc:
        raise ValueError("Could not decrypt token. Check --encrypt-secret.") from exc
    return plain.decode("utf-8")


def find_encrypt_tokens(text: str) -> list[str]:
    return _ENCRYPT_TOKEN.findall(text or "")


def restore_encrypt_tokens(text: str, secret: str) -> str:
    """Replace every ``ENC1_`` token. Unknown or wrong-key tokens stay as-is."""
    if not secret or ENCRYPT_PREFIX not in text:
        return text
    native = get_native()
    if native is not None:
        return str(native.vault_restore_encrypt_tokens(text, secret))

    def _replace(match: re.Match[str]) -> str:
        try:
            return decrypt_value(match.group(0), secret)
        except ValueError:
            return match.group(0)

    return _ENCRYPT_TOKEN.sub(_replace, text)


def mapping_without_encrypt_plaintexts(mapping: Dict[str, str]) -> Dict[str, str]:
    """Drop encrypt tokens so a leaked map does not hold those originals."""
    return {
        key: value
        for key, value in mapping.items()
        if not looks_like_encrypt_token(key) and not looks_like_encrypt_token(value)
    }


def _fake_seed(secret: str, entity_type: str, base_form: str) -> int:
    if not secret:
        raise ValueError(FAKE_SECRET_MESSAGE)
    material = f"{secret}:{entity_type.upper()}:{base_form}"
    return int(hashlib.sha256(material.encode("utf-8")).hexdigest()[:16], 16)


def fake_value(
    original: str,
    entity_type: str,
    base_form: str,
    secret: str = "",
) -> str:
    """Stable fake in the same shape family. Same base_form always matches."""
    from faker import Faker

    kind = parent_type(entity_type)
    fake = Faker("en_US")
    fake.seed_instance(_fake_seed(secret, kind, base_form))

    if kind == "PERSON":
        return fake.name()
    if kind == "EMAIL":
        return fake.safe_email()
    if kind == "PHONE" or kind == "FAX":
        return f"555-010{fake.random_int(0, 9)}"
    if kind == "LOCATION":
        return fake.city()
    if kind == "ADDRESS":
        return fake.street_address()
    if kind == "ORGANIZATION":
        return fake.company()
    if kind == "JOB_TITLE":
        return fake.job()
    if kind.startswith("DATE"):
        parsed = _parse_date(original)
        year = parsed.year if parsed else fake.random_int(1980, 2020)
        return fake.date_between(
            start_date=date(year, 1, 1), end_date=date(year, 12, 28)
        ).isoformat()
    if kind == "AGE":
        return str(fake.random_int(21, 80))
    if kind in {"CREDIT_CARD"} or kind.startswith("CREDIT_CARD"):
        body = f"{_fake_seed(secret, kind, base_form):016d}"[:12]
        return f"4111 {body[0:4]} {body[4:8]} {body[8:12]}"
    if kind.startswith("SSN") or kind == "SIN_CA":
        tail = f"{_fake_seed(secret, kind, base_form) % 10000:04d}"
        return f"000-00-{tail}"
    if kind == "IBAN" or kind.endswith("IBAN"):
        tail = f"{_fake_seed(secret, kind, base_form) % 10**10:010d}"
        return f"GB00FAKE{tail}"
    if kind in {"IPV4_ADDRESS", "IP_ADDRESS"}:
        return f"203.0.113.{_fake_seed(secret, kind, base_form) % 254 + 1}"
    if kind == "URL":
        return f"https://example.test/{fake.slug()}"
    if kind == "VIN":
        return f"1HGCM8263{fake.random_int(0, 9)}A{fake.random_int(100000, 999999)}"
    return fake.word().title()


def hash_value(original: str) -> str:
    """Unsalted SHA-256 prefix. Short values can be reversed by guessing."""
    _warn_low_entropy_hash(original)
    digest = hashlib.sha256(original.encode("utf-8")).hexdigest()[:16]
    return f"H_{digest}"


def _warn_low_entropy_hash(original: str) -> None:
    """Warn once when a short value is hashed.

    The digest is not a secret. A 9-digit identifier has few candidates, so a
    reader can try them all. The warning names the length and not the value.
    """
    global _hash_low_entropy_warned
    if _hash_low_entropy_warned:
        return
    compact = "".join(ch for ch in original if ch.isalnum())
    if len(compact) > 12 and not original.strip().isdigit():
        return
    _hash_low_entropy_warned = True
    logger.warning(
        "hash wrote an unsalted SHA-256 prefix for a short value (length %s). "
        "A reader who can guess the candidates can reverse it.",
        len(original),
    )


def mask_value(original: str, entity_type: str) -> str:
    """Keep a little shape; hide the rest."""
    kind = parent_type(entity_type)
    digits = _DIGITS.findall(original)
    if kind in {"CREDIT_CARD", "SSN", "SSN_US", "SIN_CA", "MEDICAL_NPI_US"} or (
        kind.startswith("SSN")
    ):
        return _mask_keep_last(original, 4)
    if kind == "IBAN" or kind.endswith("IBAN"):
        return _mask_keep_last(original, 4)
    if kind == "PHONE":
        return _mask_keep_last(original, 4)
    if kind == "EMAIL":
        return _mask_email(original)
    if digits and len(digits) >= 4:
        return _mask_keep_last(original, 4)
    return "".join("*" if ch.isalnum() else ch for ch in original) or "****"


def _mask_keep_last(original: str, keep: int) -> str:
    chars = list(original)
    digit_positions = [i for i, ch in enumerate(chars) if ch.isdigit()]
    hide = (
        set(digit_positions[:-keep])
        if len(digit_positions) > keep
        else set(digit_positions)
    )
    for i in hide:
        chars[i] = "*"
    letter_positions = [i for i, ch in enumerate(chars) if ch.isalpha()]
    for i in letter_positions:
        chars[i] = "*"
    return "".join(chars)


def _mask_email(original: str) -> str:
    if "@" not in original:
        return "*" * max(len(original), 4)
    local, _, domain = original.partition("@")
    local_out = (local[0] + "***") if local else "***"
    if "." in domain:
        name, _, tld = domain.rpartition(".")
        domain_out = (name[0] + "***." + tld) if name else "***." + tld
    else:
        domain_out = (domain[0] + "***") if domain else "***"
    return f"{local_out}@{domain_out}"


def generalize_value(original: str, entity_type: str) -> str:
    """Coarser value: year, ZIP3, or age band.

    A shape this function does not know how to coarsen is masked. The original
    is not returned, because a silent pass-through would leave that value visible.
    """
    kind = parent_type(entity_type)
    parsed = _parse_date(original)
    if parsed is not None and (
        kind.startswith("DATE") or kind == "DATE" or _ISO_DATE.match(original.strip())
    ):
        return str(parsed.year)

    zip_match = _US_ZIP.match(original.strip())
    if zip_match:
        return zip_match.group(1)[:3] + "**"

    if kind == "ADDRESS":
        coarsened = _ZIP_IN_TEXT.sub(lambda m: m.group(1)[:3] + "**", original)
        if coarsened != original:
            return coarsened
        return mask_value(original, entity_type)

    if kind == "AGE" or (
        kind in {"", "ID"}
        and original.strip().isdigit()
        and 1 <= int(original.strip()) <= 120
    ):
        return _age_band(int(original.strip()))

    if original.strip().isdigit() and kind.startswith("DATE"):
        # year-only already
        return original.strip()

    if parsed is not None:
        return str(parsed.year)
    return mask_value(original, entity_type)


def _age_band(age: int) -> str:
    if age > 89:
        return "90+"
    low = (age // 10) * 10
    return f"{low}-{low + 9}"


def _parse_date(text: str) -> Optional[date]:
    stripped = text.strip()
    match = _ISO_DATE.match(stripped)
    if match:
        try:
            return date(int(match.group(1)), int(match.group(2)), int(match.group(3)))
        except ValueError:
            return None
    try:
        return datetime.fromisoformat(stripped.replace("Z", "+00:00")).date()
    except ValueError:
        return None


def shift_date_value(original: str, base_form: str) -> str:
    """Shift a date by a stable offset derived from ``base_form``."""
    parsed = _parse_date(original)
    if parsed is None:
        return original
    digest = hashlib.sha256(f"pdf-anonymizer-date-shift:{base_form}".encode()).digest()
    offset = int.from_bytes(digest[:2], "big") % 365 - 182
    shifted = parsed + timedelta(days=offset)
    # Preserve a trailing time suffix if the original had ISO time.
    rest = original.strip()[10:] if len(original.strip()) > 10 else ""
    return shifted.isoformat() + rest
