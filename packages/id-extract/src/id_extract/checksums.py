"""Cheap, unambiguous checksums for structured regex hits.

Check-digit logic lives in the Rust ``id-extract-core`` crate and is exposed
here through ``id_extract._native`` for single-source-of-truth parity.
"""

from __future__ import annotations

from typing import Callable, Dict

from id_extract import _native


def luhn_ok(digits: str) -> bool:
    """Return True if ``digits`` (0-9 only) passes the Luhn check."""
    return bool(_native.luhn_ok(digits))


def verhoeff_ok(digits: str) -> bool:
    """Return True if ``digits`` (0-9 only) passes the Verhoeff check."""
    return bool(_native.verhoeff_ok(digits))


def validate_credit_card(text: str) -> bool:
    return bool(_native.passes_checksum("CREDIT_CARD", text))


def validate_npi(text: str) -> bool:
    return bool(_native.passes_checksum("MEDICAL_NPI_US", text))


def validate_sin_ca(text: str) -> bool:
    return bool(_native.passes_checksum("SIN_CA", text))


def validate_iban(text: str) -> bool:
    return bool(_native.passes_checksum("IBAN", text))


def validate_vin(text: str) -> bool:
    return bool(_native.passes_checksum("VIN", text))


def validate_dni_es(text: str) -> bool:
    return bool(_native.passes_checksum("DNI_ES", text))


def validate_nie_es(text: str) -> bool:
    return bool(_native.passes_checksum("NIE_ES", text))


def validate_resident_id_cn(text: str) -> bool:
    return bool(_native.passes_checksum("RESIDENT_ID_CN", text))


def validate_aadhaar_in(text: str) -> bool:
    return bool(_native.passes_checksum("AADHAAR_IN", text))


def validate_cpf_br(text: str) -> bool:
    return bool(_native.passes_checksum("CPF_BR", text))


def validate_codice_fiscale_it(text: str) -> bool:
    return bool(_native.passes_checksum("CODICE_FISCALE_IT", text))


def validate_pesel_pl(text: str) -> bool:
    return bool(_native.passes_checksum("PESEL_PL", text))


def validate_rtn_us(text: str) -> bool:
    return bool(_native.passes_checksum("RTN_US", text))


def validate_cusip(text: str) -> bool:
    return bool(_native.passes_checksum("CUSIP_NNA", text))


def validate_phn_bc(text: str) -> bool:
    return bool(_native.passes_checksum("PHN_BC_CA", text))


def validate_dea_us(text: str) -> bool:
    return bool(_native.passes_checksum("DEA_US", text))


def validate_personalausweis_de(text: str) -> bool:
    return bool(_native.passes_checksum("PERSONALAUSWEIS_DE", text))


def validate_acn_au(text: str) -> bool:
    return bool(_native.passes_checksum("ACN_AU", text))


def validate_medicare_au(text: str) -> bool:
    return bool(_native.passes_checksum("MEDICARE_AU", text))


def validate_nhs_gb(text: str) -> bool:
    return bool(_native.passes_checksum("NHS_GB", text))


def validate_uen_sg(text: str) -> bool:
    return bool(_native.passes_checksum("UEN_SG", text))


def validate_hetu_fi(text: str) -> bool:
    return bool(_native.passes_checksum("HETU_FI", text))


def validate_national_id_th(text: str) -> bool:
    return bool(_native.passes_checksum("NATIONAL_ID_TH", text))


def validate_national_id_tr(text: str) -> bool:
    return bool(_native.passes_checksum("NATIONAL_ID_TR", text))


def validate_steuer_id_de(text: str) -> bool:
    return bool(_native.passes_checksum("STEUER_ID_DE", text))


def validate_clabe_mx(text: str) -> bool:
    return bool(_native.passes_checksum("CLABE_MX", text))


ValidatorFn = Callable[[str], bool]

# Keys must match entity TYPEs emitted by the regex stage (upper-case).
CHECKSUM_VALIDATORS: Dict[str, ValidatorFn] = {
    "CREDIT_CARD": validate_credit_card,
    "MEDICAL_NPI_US": validate_npi,
    "SIN_CA": validate_sin_ca,
    "IBAN": validate_iban,
    "VIN": validate_vin,
    "DNI_ES": validate_dni_es,
    "NIE_ES": validate_nie_es,
    "RESIDENT_ID_CN": validate_resident_id_cn,
    "AADHAAR_IN": validate_aadhaar_in,
    "CPF_BR": validate_cpf_br,
    "CODICE_FISCALE_IT": validate_codice_fiscale_it,
    "PESEL_PL": validate_pesel_pl,
    "RTN_US": validate_rtn_us,
    "CUSIP_NNA": validate_cusip,
    "PHN_BC_CA": validate_phn_bc,
    "CLABE_MX": validate_clabe_mx,
    "DEA_US": validate_dea_us,
    "PERSONALAUSWEIS_DE": validate_personalausweis_de,
    "ACN_AU": validate_acn_au,
    "MEDICARE_AU": validate_medicare_au,
    "NHS_GB": validate_nhs_gb,
    "UEN_SG": validate_uen_sg,
    "HETU_FI": validate_hetu_fi,
    "NATIONAL_ID_TH": validate_national_id_th,
    "NATIONAL_ID_TR": validate_national_id_tr,
    "STEUER_ID_DE": validate_steuer_id_de,
}

STRICT_CHECKSUMS = frozenset(
    {
        "RTN_US",
        "CUSIP_NNA",
        "PHN_BC_CA",
        "CLABE_MX",
        "ACN_AU",
        "MEDICARE_AU",
        "NHS_GB",
        "UEN_SG",
        "NATIONAL_ID_TH",
        "NATIONAL_ID_TR",
        "STEUER_ID_DE",
    }
)


def has_checksum(entity_type: str) -> bool:
    """Return True if this type has a registered extra-digit check."""
    return bool(_native.has_checksum(entity_type))


def strict_checksum(entity_type: str) -> bool:
    """Return True when a failed check should drop the hit."""
    return bool(_native.strict_checksum(entity_type))


def passes_checksum(entity_type: str, text: str) -> bool:
    """Return True if ``text`` has no check, or if its check succeeds."""
    return bool(_native.passes_checksum(entity_type, text))
