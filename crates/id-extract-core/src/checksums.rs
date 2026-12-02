//! Check-digit validators for structured identifiers.
//!
//! Pure, allocation-minimal implementations mirroring `id_extract.checksums`.

use chrono::{Datelike, Local, NaiveDate};

pub const STRICT_CHECKSUMS: &[&str] = &[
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
];

pub const ALL_CHECKSUM_TYPES: &[&str] = &[
    "CREDIT_CARD",
    "MEDICAL_NPI_US",
    "SIN_CA",
    "IBAN",
    "VIN",
    "DNI_ES",
    "NIE_ES",
    "RESIDENT_ID_CN",
    "AADHAAR_IN",
    "CPF_BR",
    "CODICE_FISCALE_IT",
    "PESEL_PL",
    "RTN_US",
    "CUSIP_NNA",
    "PHN_BC_CA",
    "CLABE_MX",
    "DEA_US",
    "PERSONALAUSWEIS_DE",
    "ACN_AU",
    "MEDICARE_AU",
    "NHS_GB",
    "UEN_SG",
    "HETU_FI",
    "NATIONAL_ID_TH",
    "NATIONAL_ID_TR",
    "STEUER_ID_DE",
];

const VERHOEFF_D: [[u8; 10]; 10] = [
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
    [1, 2, 3, 4, 0, 6, 7, 8, 9, 5],
    [2, 3, 4, 0, 1, 7, 8, 9, 5, 6],
    [3, 4, 0, 1, 2, 8, 9, 5, 6, 7],
    [4, 0, 1, 2, 3, 9, 5, 6, 7, 8],
    [5, 9, 8, 7, 6, 0, 4, 3, 2, 1],
    [6, 5, 9, 8, 7, 1, 0, 4, 3, 2],
    [7, 6, 5, 9, 8, 2, 1, 0, 4, 3],
    [8, 7, 6, 5, 9, 3, 2, 1, 0, 4],
    [9, 8, 7, 6, 5, 4, 3, 2, 1, 0],
];

const VERHOEFF_P: [[u8; 10]; 8] = [
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
    [1, 5, 7, 6, 2, 8, 3, 0, 9, 4],
    [5, 8, 0, 3, 7, 9, 6, 1, 4, 2],
    [8, 9, 1, 6, 0, 4, 3, 5, 2, 7],
    [9, 4, 5, 3, 1, 2, 6, 8, 7, 0],
    [4, 2, 8, 6, 5, 7, 3, 9, 0, 1],
    [2, 7, 9, 3, 8, 0, 6, 4, 1, 5],
    [7, 0, 4, 6, 9, 1, 3, 2, 5, 8],
];

fn iban_length(cc: &[u8]) -> Option<usize> {
    if cc.len() != 2 {
        return None;
    }
    Some(match [cc[0], cc[1]] {
        [b'A', b'D'] => 24,
        [b'A', b'E'] => 23,
        [b'A', b'L'] => 28,
        [b'A', b'T'] => 20,
        [b'A', b'Z'] => 28,
        [b'B', b'A'] => 20,
        [b'B', b'E'] => 16,
        [b'B', b'G'] => 22,
        [b'B', b'H'] => 22,
        [b'B', b'R'] => 29,
        [b'B', b'Y'] => 28,
        [b'C', b'H'] => 21,
        [b'C', b'R'] => 22,
        [b'C', b'Y'] => 28,
        [b'C', b'Z'] => 24,
        [b'D', b'E'] => 22,
        [b'D', b'K'] => 18,
        [b'D', b'O'] => 28,
        [b'E', b'E'] => 20,
        [b'E', b'G'] => 29,
        [b'E', b'S'] => 24,
        [b'F', b'I'] => 18,
        [b'F', b'O'] => 18,
        [b'F', b'R'] => 27,
        [b'G', b'B'] => 22,
        [b'G', b'E'] => 22,
        [b'G', b'I'] => 23,
        [b'G', b'L'] => 18,
        [b'G', b'R'] => 27,
        [b'G', b'T'] => 28,
        [b'H', b'R'] => 21,
        [b'H', b'U'] => 28,
        [b'I', b'E'] => 22,
        [b'I', b'L'] => 23,
        [b'I', b'Q'] => 23,
        [b'I', b'S'] => 26,
        [b'I', b'T'] => 27,
        [b'J', b'O'] => 30,
        [b'K', b'W'] => 30,
        [b'K', b'Z'] => 20,
        [b'L', b'B'] => 28,
        [b'L', b'C'] => 32,
        [b'L', b'I'] => 21,
        [b'L', b'T'] => 20,
        [b'L', b'U'] => 20,
        [b'L', b'V'] => 21,
        [b'L', b'Y'] => 25,
        [b'M', b'C'] => 27,
        [b'M', b'D'] => 24,
        [b'M', b'E'] => 22,
        [b'M', b'K'] => 19,
        [b'M', b'R'] => 27,
        [b'M', b'T'] => 31,
        [b'M', b'U'] => 30,
        [b'N', b'L'] => 18,
        [b'N', b'O'] => 15,
        [b'P', b'K'] => 24,
        [b'P', b'L'] => 28,
        [b'P', b'S'] => 29,
        [b'P', b'T'] => 25,
        [b'Q', b'A'] => 29,
        [b'R', b'O'] => 24,
        [b'R', b'S'] => 22,
        [b'S', b'A'] => 24,
        [b'S', b'E'] => 24,
        [b'S', b'I'] => 19,
        [b'S', b'K'] => 24,
        [b'S', b'M'] => 27,
        [b'T', b'N'] => 24,
        [b'T', b'R'] => 26,
        [b'U', b'A'] => 29,
        [b'V', b'A'] => 22,
        [b'V', b'G'] => 24,
        [b'X', b'K'] => 20,
        _ => return None,
    })
}

fn digits_only(text: &str) -> Vec<u8> {
    text.bytes()
        .filter(|b| b.is_ascii_digit())
        .map(|b| b - b'0')
        .collect()
}

fn alnum_upper(text: &str) -> Vec<u8> {
    text.bytes()
        .filter(|b| b.is_ascii_alphanumeric())
        .map(|b| b.to_ascii_uppercase())
        .collect()
}

pub fn luhn_ok(digits: &str) -> bool {
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let mut total: u32 = 0;
    for (i, b) in digits.bytes().rev().enumerate() {
        let mut n = (b - b'0') as u32;
        if i % 2 == 1 {
            n *= 2;
            if n > 9 {
                n -= 9;
            }
        }
        total += n;
    }
    total.is_multiple_of(10)
}

fn luhn_ok_bytes(digits: &[u8]) -> bool {
    if digits.is_empty() {
        return false;
    }
    let mut total: u32 = 0;
    for (i, &d) in digits.iter().rev().enumerate() {
        let mut n = d as u32;
        if i % 2 == 1 {
            n *= 2;
            if n > 9 {
                n -= 9;
            }
        }
        total += n;
    }
    total.is_multiple_of(10)
}

pub fn verhoeff_ok(digits: &str) -> bool {
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let mut checksum: usize = 0;
    for (i, b) in digits.bytes().rev().enumerate() {
        let d = (b - b'0') as usize;
        checksum = VERHOEFF_D[checksum][VERHOEFF_P[i % 8][d] as usize] as usize;
    }
    checksum == 0
}

fn verhoeff_ok_bytes(digits: &[u8]) -> bool {
    if digits.is_empty() {
        return false;
    }
    let mut checksum: usize = 0;
    for (i, &d) in digits.iter().rev().enumerate() {
        checksum = VERHOEFF_D[checksum][VERHOEFF_P[i % 8][d as usize] as usize] as usize;
    }
    checksum == 0
}

pub fn validate_credit_card(text: &str) -> bool {
    let digits = digits_only(text);
    (13..=19).contains(&digits.len()) && luhn_ok_bytes(&digits)
}

pub fn validate_npi(text: &str) -> bool {
    let digits = digits_only(text);
    if digits.len() != 10 {
        return false;
    }
    let mut buf = [0u8; 15];
    buf[..5].copy_from_slice(&[8, 0, 8, 4, 0]);
    buf[5..].copy_from_slice(&digits);
    luhn_ok_bytes(&buf)
}

pub fn validate_sin_ca(text: &str) -> bool {
    let digits = digits_only(text);
    digits.len() == 9 && luhn_ok_bytes(&digits)
}

pub fn validate_iban(text: &str) -> bool {
    let compact = alnum_upper(text);
    if compact.len() < 5
        || !compact[0].is_ascii_uppercase()
        || !compact[1].is_ascii_uppercase()
        || !compact[2].is_ascii_digit()
        || !compact[3].is_ascii_digit()
    {
        return false;
    }
    let Some(expected) = iban_length(&compact[..2]) else {
        return false;
    };
    if compact.len() != expected {
        return false;
    }
    let mut rem: u32 = 0;
    for &b in compact[4..].iter().chain(compact[..4].iter()) {
        if b.is_ascii_digit() {
            rem = (rem * 10 + (b - b'0') as u32) % 97;
        } else if b.is_ascii_uppercase() {
            let val = (b - b'A' + 10) as u32;
            rem = (rem * 100 + val) % 97;
        } else {
            return false;
        }
    }
    rem == 1
}

pub fn validate_vin(text: &str) -> bool {
    const WEIGHTS: [u32; 17] = [8, 7, 6, 5, 4, 3, 2, 10, 0, 9, 8, 7, 6, 5, 4, 3, 2];
    let vin = alnum_upper(text);
    if vin.len() != 17 {
        return false;
    }
    let mut total: u32 = 0;
    for (i, &b) in vin.iter().enumerate() {
        let value = match b {
            b'0'..=b'9' => (b - b'0') as u32,
            b'A' | b'J' => 1,
            b'B' | b'K' | b'S' => 2,
            b'C' | b'L' | b'T' => 3,
            b'D' | b'M' | b'U' => 4,
            b'E' | b'N' | b'V' => 5,
            b'F' | b'W' => 6,
            b'G' | b'P' | b'X' => 7,
            b'H' | b'Y' => 8,
            b'R' | b'Z' => 9,
            _ => return false,
        };
        total += value * WEIGHTS[i];
    }
    let rem = (total % 11) as u8;
    let expected = if rem == 10 { b'X' } else { b'0' + rem };
    vin[8] == expected
}

pub fn validate_dni_es(text: &str) -> bool {
    const LETTERS: &[u8; 23] = b"TRWAGMYFPDXBNJZSQVHLCKE";
    let compact = alnum_upper(text);
    if compact.len() != 9
        || !compact[..8].iter().all(|b| b.is_ascii_digit())
        || !compact[8].is_ascii_uppercase()
    {
        return false;
    }
    let mut num: u32 = 0;
    for &b in &compact[..8] {
        num = num * 10 + (b - b'0') as u32;
    }
    compact[8] == LETTERS[(num % 23) as usize]
}

pub fn validate_nie_es(text: &str) -> bool {
    let mut compact = alnum_upper(text);
    if compact.len() != 9 {
        return false;
    }
    compact[0] = match compact[0] {
        b'X' => b'0',
        b'Y' => b'1',
        b'Z' => b'2',
        _ => return false,
    };
    if let Ok(s) = std::str::from_utf8(&compact) {
        validate_dni_es(s)
    } else {
        false
    }
}

pub fn validate_resident_id_cn(text: &str) -> bool {
    const WEIGHTS: [u32; 17] = [7, 9, 10, 5, 8, 4, 2, 1, 6, 3, 7, 9, 10, 5, 8, 4, 2];
    const CHECK: &[u8; 11] = b"10X98765432";
    let compact = alnum_upper(text);
    if compact.len() != 18 || !compact[..17].iter().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let total: u32 = compact[..17]
        .iter()
        .enumerate()
        .map(|(i, &b)| (b - b'0') as u32 * WEIGHTS[i])
        .sum();
    compact[17] == CHECK[(total % 11) as usize]
}

pub fn validate_aadhaar_in(text: &str) -> bool {
    let digits = digits_only(text);
    if digits.len() != 12 || digits[0] == 0 || digits[0] == 1 {
        return false;
    }
    verhoeff_ok_bytes(&digits)
}

pub fn validate_cpf_br(text: &str) -> bool {
    let digits = digits_only(text);
    if digits.len() != 11 || digits.iter().all(|&d| d == digits[0]) {
        return false;
    }
    let cpf_digit = |body: &[u8], start_weight: u32| -> u8 {
        let total: u32 = body
            .iter()
            .enumerate()
            .map(|(i, &d)| d as u32 * (start_weight - i as u32))
            .sum();
        let rem = total % 11;
        if rem < 2 {
            0
        } else {
            (11 - rem) as u8
        }
    };
    digits[9] == cpf_digit(&digits[..9], 10) && digits[10] == cpf_digit(&digits[..10], 11)
}

pub fn validate_codice_fiscale_it(text: &str) -> bool {
    let compact = alnum_upper(text);
    if compact.len() != 16 {
        return false;
    }
    let mut total: u32 = 0;
    for (i, &b) in compact[..15].iter().enumerate() {
        let value = if i % 2 == 0 {
            match b {
                b'0' | b'A' => 1,
                b'1' | b'B' => 0,
                b'2' | b'C' => 5,
                b'3' | b'D' => 7,
                b'4' | b'E' => 9,
                b'5' | b'F' => 13,
                b'6' | b'G' => 15,
                b'7' | b'H' => 17,
                b'8' | b'I' => 19,
                b'9' | b'J' => 21,
                b'K' => 2,
                b'L' => 4,
                b'M' => 18,
                b'N' => 20,
                b'O' => 11,
                b'P' => 3,
                b'Q' => 6,
                b'R' => 8,
                b'S' => 12,
                b'T' => 14,
                b'U' => 16,
                b'V' => 10,
                b'W' => 22,
                b'X' => 25,
                b'Y' => 24,
                b'Z' => 23,
                _ => return false,
            }
        } else {
            match b {
                b'0'..=b'9' => (b - b'0') as u32,
                b'A'..=b'Z' => (b - b'A') as u32,
                _ => return false,
            }
        };
        total += value;
    }
    compact[15] == b'A' + (total % 26) as u8
}

pub fn validate_pesel_pl(text: &str) -> bool {
    const WEIGHTS: [u32; 10] = [1, 3, 7, 9, 1, 3, 7, 9, 1, 3];
    let digits = digits_only(text);
    if digits.len() != 11 {
        return false;
    }
    let total: u32 = digits[..10]
        .iter()
        .enumerate()
        .map(|(i, &d)| d as u32 * WEIGHTS[i])
        .sum();
    let check = ((10 - (total % 10)) % 10) as u8;
    digits[10] == check
}

pub fn validate_rtn_us(text: &str) -> bool {
    const WEIGHTS: [u32; 9] = [3, 7, 1, 3, 7, 1, 3, 7, 1];
    let digits = digits_only(text);
    if digits.len() != 9 {
        return false;
    }
    let prefix = digits[0] * 10 + digits[1];
    if !(prefix <= 12 || (21..=32).contains(&prefix) || (61..=72).contains(&prefix) || prefix == 80)
    {
        return false;
    }
    let total: u32 = digits
        .iter()
        .enumerate()
        .map(|(i, &d)| d as u32 * WEIGHTS[i])
        .sum();
    total.is_multiple_of(10)
}

pub fn validate_cusip(text: &str) -> bool {
    let compact = alnum_upper(text);
    if compact.len() != 9 || !compact[8].is_ascii_digit() {
        return false;
    }
    let mut total: u32 = 0;
    for (i, &b) in compact[..8].iter().enumerate() {
        let mut value = match b {
            b'0'..=b'9' => (b - b'0') as u32,
            b'A'..=b'Z' => (b - b'A' + 10) as u32,
            _ => return false,
        };
        if i % 2 == 1 {
            value *= 2;
        }
        total += value / 10 + value % 10;
    }
    let check = ((10 - (total % 10)) % 10) as u8;
    compact[8] == b'0' + check
}

pub fn validate_phn_bc(text: &str) -> bool {
    const WEIGHTS: [u32; 8] = [2, 4, 8, 5, 10, 9, 7, 3];
    let digits = digits_only(text);
    if digits.len() != 10 || digits[0] != 9 {
        return false;
    }
    let total: u32 = (0..8).map(|i| digits[i + 1] as u32 * WEIGHTS[i]).sum();
    let rem = total % 11;
    let expected = if rem == 0 { 0 } else { 11 - rem };
    if expected == 10 {
        return false;
    }
    digits[9] == expected as u8
}

pub fn validate_clabe_mx(text: &str) -> bool {
    const WEIGHTS: [u32; 3] = [3, 7, 1];
    let digits = digits_only(text);
    if digits.len() != 18 {
        return false;
    }
    let total: u32 = digits[..17]
        .iter()
        .enumerate()
        .map(|(i, &d)| (d as u32 * WEIGHTS[i % 3]) % 10)
        .sum();
    let check = ((10 - (total % 10)) % 10) as u8;
    digits[17] == check
}

pub fn validate_dea_us(text: &str) -> bool {
    let head = text.split('-').next().unwrap_or("").trim();
    let b = head.as_bytes();
    if b.len() != 9
        || !b[0].is_ascii_alphabetic()
        || !b[1].is_ascii_alphabetic()
        || !b[2..].iter().all(|c| c.is_ascii_digit())
    {
        return false;
    }
    let d = |idx: usize| (b[2 + idx] - b'0') as u32;
    let total = d(0) + d(2) + d(4) + 2 * (d(1) + d(3) + d(5));
    d(6) == total % 10
}

pub fn validate_personalausweis_de(text: &str) -> bool {
    const WEIGHTS: [u32; 3] = [7, 3, 1];
    let value = alnum_upper(text);
    if value.len() != 9 {
        return false;
    }
    if value[0] == b'T' && value[1..].iter().all(|b| b.is_ascii_digit()) {
        return true;
    }
    let mut total: u32 = 0;
    for (i, &b) in value[..8].iter().enumerate() {
        let num = match b {
            b'0'..=b'9' => (b - b'0') as u32,
            b'A'..=b'Z' => (b - b'A' + 10) as u32,
            _ => return false,
        };
        total += num * WEIGHTS[i % 3];
    }
    value[8].is_ascii_digit() && (total % 10) as u8 == (value[8] - b'0')
}

pub fn validate_acn_au(text: &str) -> bool {
    const WEIGHTS: [u32; 8] = [8, 7, 6, 5, 4, 3, 2, 1];
    let digits = digits_only(text);
    if digits.len() != 9 {
        return false;
    }
    let total: u32 = digits[..8]
        .iter()
        .enumerate()
        .map(|(i, &d)| d as u32 * WEIGHTS[i])
        .sum();
    let check = ((10 - (total % 10)) % 10) as u8;
    digits[8] == check
}

pub fn validate_medicare_au(text: &str) -> bool {
    const WEIGHTS: [u32; 8] = [1, 3, 7, 9, 1, 3, 7, 9];
    let digits = digits_only(text);
    if digits.len() != 10 || !(2..=6).contains(&digits[0]) {
        return false;
    }
    let total: u32 = digits[..8]
        .iter()
        .enumerate()
        .map(|(i, &d)| d as u32 * WEIGHTS[i])
        .sum();
    digits[8] == (total % 10) as u8
}

pub fn validate_nhs_gb(text: &str) -> bool {
    const WEIGHTS: [u32; 9] = [10, 9, 8, 7, 6, 5, 4, 3, 2];
    let digits = digits_only(text);
    if digits.len() != 10 {
        return false;
    }
    let total: u32 = digits[..9]
        .iter()
        .enumerate()
        .map(|(i, &d)| d as u32 * WEIGHTS[i])
        .sum();
    let mut check = 11 - (total % 11);
    if check == 10 {
        return false;
    }
    if check == 11 {
        check = 0;
    }
    digits[9] == check as u8
}

pub fn validate_uen_sg(text: &str) -> bool {
    const A_WEIGHT: [u32; 8] = [10, 4, 9, 3, 8, 2, 7, 1];
    const A_ALPHA: &[u8; 11] = b"XMKECAWLJDB";
    const B_WEIGHT: [u32; 9] = [10, 8, 6, 4, 9, 7, 5, 3, 1];
    const B_ALPHA: &[u8; 11] = b"ZKCMDNERGWH";
    const C_WEIGHT: [u32; 9] = [4, 3, 5, 3, 10, 2, 2, 5, 7];
    const C_ALPHA: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWX0123456789";
    const C_ENTITIES: &[[u8; 2]] = &[
        *b"LP", *b"LL", *b"FC", *b"PF", *b"RF", *b"MQ", *b"MM", *b"NB", *b"CC", *b"CS", *b"MB",
        *b"FM", *b"GS", *b"DP", *b"CP", *b"NR", *b"CM", *b"CD", *b"MD", *b"HS", *b"VH", *b"CH",
        *b"MH", *b"CL", *b"XL", *b"CX", *b"HC", *b"RP", *b"TU", *b"TC", *b"FB", *b"FN", *b"PA",
        *b"PB", *b"SS", *b"MC", *b"SM", *b"GA", *b"GB",
    ];

    let value = alnum_upper(text);
    if value.len() == 9 && value[..8].iter().all(|b| b.is_ascii_digit()) {
        let total: u32 = value[..8]
            .iter()
            .enumerate()
            .map(|(i, &b)| (b - b'0') as u32 * A_WEIGHT[i])
            .sum();
        return value[8] == A_ALPHA[(total % 11) as usize];
    }
    if value.len() == 10 && value[..9].iter().all(|b| b.is_ascii_digit()) {
        let year = (value[0] - b'0') as i32 * 1000
            + (value[1] - b'0') as i32 * 100
            + (value[2] - b'0') as i32 * 10
            + (value[3] - b'0') as i32;
        if year > Local::now().year() {
            return false;
        }
        let total: u32 = value[..9]
            .iter()
            .enumerate()
            .map(|(i, &b)| (b - b'0') as u32 * B_WEIGHT[i])
            .sum();
        return value[9] == B_ALPHA[(total % 11) as usize];
    }
    if value.len() == 10
        && matches!(value[0], b'T' | b'S' | b'R')
        && value[1..3].iter().all(|b| b.is_ascii_digit())
        && value[3..5].iter().all(|b| b.is_ascii_uppercase())
        && value[5..9].iter().all(|b| b.is_ascii_digit())
    {
        if !C_ENTITIES.contains(&[value[3], value[4]]) {
            return false;
        }
        let mut total: i32 = 0;
        for (i, &b) in value[..9].iter().enumerate() {
            let Some(pos) = C_ALPHA.iter().position(|&c| c == b) else {
                return false;
            };
            total += pos as i32 * C_WEIGHT[i] as i32;
        }
        let idx = (total - 5).rem_euclid(11) as usize;
        return value[9] == C_ALPHA[idx];
    }
    false
}

pub fn validate_hetu_fi(text: &str) -> bool {
    const CHECK: &[u8; 31] = b"0123456789ABCDEFHJKLMNPRSTUVWXY";
    let trimmed = text.trim();
    let b = trimmed.as_bytes();
    if b.len() != 11 {
        return false;
    }
    let sep = b[6].to_ascii_uppercase();
    let century: i32 = match sep {
        b'+' => 1800,
        b'-' | b'Y' | b'X' | b'W' | b'V' | b'U' => 1900,
        b'A' | b'B' | b'C' | b'D' | b'E' | b'F' => 2000,
        _ => return false,
    };
    let check_ch = b[10].to_ascii_uppercase();
    if !CHECK.contains(&check_ch) {
        return false;
    }
    if !b[..6].iter().all(|c| c.is_ascii_digit()) || !b[7..10].iter().all(|c| c.is_ascii_digit()) {
        return false;
    }
    let dd = ((b[0] - b'0') * 10 + (b[1] - b'0')) as u32;
    let mm = ((b[2] - b'0') * 10 + (b[3] - b'0')) as u32;
    let yy = ((b[4] - b'0') * 10 + (b[5] - b'0')) as i32;
    if NaiveDate::from_ymd_opt(century + yy, mm, dd).is_none() {
        return false;
    }
    let mut num: u64 = 0;
    for &c in b[..6].iter().chain(b[7..10].iter()) {
        num = num * 10 + (c - b'0') as u64;
    }
    CHECK[(num % 31) as usize] == check_ch
}

pub fn validate_national_id_th(text: &str) -> bool {
    let digits = digits_only(text);
    if digits.len() != 13 || digits[0] == 0 {
        return false;
    }
    let total: u32 = (0..12).map(|i| digits[i] as u32 * (13 - i as u32)).sum();
    let check = ((11 - (total % 11)) % 10) as u8;
    digits[12] == check
}

pub fn validate_national_id_tr(text: &str) -> bool {
    let digits = digits_only(text);
    if digits.len() != 11 || digits[0] == 0 {
        return false;
    }
    let odd: i32 = (0..9).step_by(2).map(|i| digits[i] as i32).sum();
    let even: i32 = (1..8).step_by(2).map(|i| digits[i] as i32).sum();
    if digits[9] as i32 != (odd * 7 - even).rem_euclid(10) {
        return false;
    }
    let sum10: u32 = digits[..10].iter().map(|&d| d as u32).sum();
    digits[10] == (sum10 % 10) as u8
}

pub fn validate_steuer_id_de(text: &str) -> bool {
    let digits = digits_only(text);
    if digits.len() != 11 || digits[0] == 0 {
        return false;
    }
    let mut product: u32 = 10;
    for &d in &digits[..10] {
        let mut total = (d as u32 + product) % 10;
        if total == 0 {
            total = 10;
        }
        product = (total * 2) % 11;
    }
    let mut check = 11 - product;
    if check == 10 {
        check = 0;
    }
    digits[10] == check as u8
}

pub fn has_checksum(entity_type: &str) -> bool {
    let upper = entity_type.to_ascii_uppercase();
    ALL_CHECKSUM_TYPES.contains(&upper.as_str())
}

pub fn strict_checksum(entity_type: &str) -> bool {
    let upper = entity_type.to_ascii_uppercase();
    STRICT_CHECKSUMS.contains(&upper.as_str())
}

pub fn passes_checksum(entity_type: &str, text: &str) -> bool {
    let upper = entity_type.to_ascii_uppercase();
    match upper.as_str() {
        "CREDIT_CARD" => validate_credit_card(text),
        "MEDICAL_NPI_US" => validate_npi(text),
        "SIN_CA" => validate_sin_ca(text),
        "IBAN" => validate_iban(text),
        "VIN" => validate_vin(text),
        "DNI_ES" => validate_dni_es(text),
        "NIE_ES" => validate_nie_es(text),
        "RESIDENT_ID_CN" => validate_resident_id_cn(text),
        "AADHAAR_IN" => validate_aadhaar_in(text),
        "CPF_BR" => validate_cpf_br(text),
        "CODICE_FISCALE_IT" => validate_codice_fiscale_it(text),
        "PESEL_PL" => validate_pesel_pl(text),
        "RTN_US" => validate_rtn_us(text),
        "CUSIP_NNA" => validate_cusip(text),
        "PHN_BC_CA" => validate_phn_bc(text),
        "CLABE_MX" => validate_clabe_mx(text),
        "DEA_US" => validate_dea_us(text),
        "PERSONALAUSWEIS_DE" => validate_personalausweis_de(text),
        "ACN_AU" => validate_acn_au(text),
        "MEDICARE_AU" => validate_medicare_au(text),
        "NHS_GB" => validate_nhs_gb(text),
        "UEN_SG" => validate_uen_sg(text),
        "HETU_FI" => validate_hetu_fi(text),
        "NATIONAL_ID_TH" => validate_national_id_th(text),
        "NATIONAL_ID_TR" => validate_national_id_tr(text),
        "STEUER_ID_DE" => validate_steuer_id_de(text),
        _ => true,
    }
}
