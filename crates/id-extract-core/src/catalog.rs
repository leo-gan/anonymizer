//! Bundled identifier pattern catalog across 38 countries plus universal and opt-in rules.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OptInDef {
    pub key: &'static str,
    pub pattern: &'static str,
    pub countries: &'static [&'static str],
    pub selective: bool,
}

pub const COUNTRY_CODES: &[&str] = &[
    "AR", "AT", "AU", "BE", "BR", "CA", "CH", "CN", "DE", "DK", "ES", "FI", "FR", "GB", "GR", "HK",
    "ID", "IE", "IL", "IN", "IT", "JP", "KR", "MX", "MY", "NL", "NO", "NZ", "PL", "PT", "RU", "SE",
    "SG", "TH", "TR", "TW", "US", "ZA",
];

pub const COUNTRY_ALIASES: &[(&str, &str)] = &[("UK", "GB")];

pub const PATTERN_COUNTRY_ALIASES: &[(&str, &str)] = &[("SSN", "US")];

/// Same span: drop the broader label when the specific one also matched.
pub const PREFERRED_OVER: &[(&str, &[&str])] = &[
    ("ITIN_US", &["SSN_US", "SSN"]),
    ("ATIN_US", &["SSN_US", "SSN"]),
    ("DEA_US", &["MEDICAL_LICENSE_US"]),
    ("PTIN_US", &["MEDICAL_LICENSE_US"]),
    ("A_NUMBER_US", &["MEDICAL_LICENSE_US"]),
    ("DL_FL_US", &["DRIVERS_LICENSE_US"]),
    ("DL_ON_CA", &["DRIVERS_LICENSE_CA"]),
    ("USCIS_RECEIPT_US", &["DOS_CASE_US"]),
    ("PHN_BC_CA", &["MEDICAL_NPI_US", "MEDICAL_NPI_US_LIKE"]),
    ("CLABE_MX", &["CREDIT_CARD", "CREDIT_CARD_LIKE"]),
];

pub const UNIVERSAL_PATTERNS: &[(&str, &str)] = &[
    ("EMAIL", "\\b[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\\.[a-zA-Z]{2,}\\b"),
    ("PHONE", "\\+?\\b(?:\\d{1,4}[- \\s]?)?\\(?\\d{2,4}\\)?[- \\s]?\\d{3,4}(?:[- \\s]?\\d{3,9})?\\b"),
    ("URL", "\\bhttps?://[a-zA-Z0-9.-]+(?:/[^\\s<>\\\"']*)?\\b"),
    ("IP_ADDRESS", "\\b(?:(?:25[0-5]|2[0-4][0-9]|[01]?[0-9][0-9]?)\\.){3}(?:25[0-5]|2[0-4][0-9]|[01]?[0-9][0-9]?)\\b"),
    ("IPV4_ADDRESS", "\\b(?:(?:25[0-5]|2[0-4][0-9]|[01]?[0-9][0-9]?)\\.){3}(?:25[0-5]|2[0-4][0-9]|[01]?[0-9][0-9]?)\\b"),
    ("IPV6_ADDRESS", "\\b(?:[0-9a-fA-F]{1,4}:){7}[0-9a-fA-F]{1,4}\\b|\\b(?:[0-9a-fA-F]{1,4}:){1,7}:\\b|\\b(?:[0-9a-fA-F]{1,4}:){1,6}:[0-9a-fA-F]{1,4}\\b"),
    ("MAC_ADDRESS", "\\b(?:[0-9A-Fa-f]{2}[:-]){5}[0-9A-Fa-f]{2}\\b"),
    ("CREDIT_CARD", "\\b\\d{4}[-\\s]?\\d{4}[-\\s]?\\d{4}[-\\s]?\\d{1,7}\\b|\\b\\d{4}[-\\s]?\\d{6}[-\\s]?\\d{5}\\b"),
    ("CURRENCY_AMOUNT", "\\b(?:USD|EUR|GBP|JPY|CNY|INR|CAD|AUD|CHF|SEK|NOK|DKK|ZAR)\\s+\\d{1,3}(?:[,\\s]\\d{3})*(?:\\.\\d{2})?\\b|\\b(?:USD|EUR|GBP|JPY|CNY|INR|CAD|AUD|CHF|SEK|NOK|DKK|ZAR)?\\s?[\\$€£¥₹₩₽]\\s?\\d{1,3}(?:[,\\s]\\d{3})*(?:\\.\\d{2})?\\b|\\b\\d{1,3}(?:[,\\s]\\d{3})*(?:\\.\\d{2})?\\s?(?:USD|EUR|GBP|JPY|CNY|INR|CAD)\\b"),
    ("CRYPTO_BTC", "\\b(?:[13][a-km-zA-HJ-NP-Z1-9]{25,34}|bc1[a-zA-HJ-NP-Z0-9]{39,59})\\b"),
    ("CRYPTO_ETH", "\\b0x[a-fA-F0-9]{40}\\b"),
    ("IBAN", "\\b[A-Z]{2}\\d{2}[A-Z0-9]{11,30}\\b"),
    ("BIC_SWIFT", "\\b[A-Z]{4}(?:AD|AE|AF|AG|AI|AL|AM|AO|AQ|AR|AS|AT|AU|AW|AX|AZ|BA|BB|BD|BE|BF|BG|BH|BI|BJ|BL|BM|BN|BO|BQ|BR|BS|BT|BV|BW|BY|BZ|CA|CC|CD|CF|CG|CH|CI|CK|CL|CM|CN|CO|CR|CU|CV|CW|CX|CY|CZ|DE|DJ|DK|DM|DO|DZ|EC|EE|EG|EH|ER|ES|ET|FI|FJ|FK|FM|FO|FR|GA|GB|GD|GE|GF|GG|GH|GI|GL|GM|GN|GP|GQ|GR|GS|GT|GU|GW|GY|HK|HM|HN|HR|HT|HU|ID|IE|IL|IM|IN|IO|IQ|IR|IS|IT|JE|JM|JO|JP|KE|KG|KH|KI|KM|KN|KP|KR|KW|KY|KZ|LA|LB|LC|LI|LK|LR|LS|LT|LU|LV|LY|MA|MC|MD|ME|MF|MG|MH|MK|ML|MM|MN|MO|MP|MQ|MR|MS|MT|MU|MV|MW|MX|MY|MZ|NA|NC|NE|NF|NG|NI|NL|NO|NP|NR|NU|NZ|OM|PA|PE|PF|PG|PH|PK|PL|PM|PN|PR|PS|PT|PW|PY|QA|RE|RO|RS|RU|RW|SA|SB|SC|SD|SE|SG|SH|SI|SJ|SK|SL|SM|SN|SO|SR|SS|ST|SV|SX|SY|SZ|TC|TD|TF|TG|TH|TJ|TK|TL|TM|TN|TO|TR|TT|TV|TW|TZ|UA|UG|UM|US|UY|UZ|VA|VC|VE|VG|VI|VN|VU|WF|WS|XK|YE|YT|ZA|ZM|ZW)[A-Z2-9][A-NP-Z0-9](?:[A-Z0-9]{3})?\\b"),
    ("VIN", "\\b[A-HJ-NPR-Z0-9]{17}\\b"),
    ("DATE_ISO", "\\b\\d{4}-\\d{2}-\\d{2}(?:[T ]\\d{2}:\\d{2}:\\d{2}(?:\\.\\d{1,6})?(?:Z|[+-]\\d{2}:\\d{2})?)?\\b"),
    ("US_PASSPORT", "\\b[A-Z][0-9]{8}\\b|\\b[0-9]{9}\\b"),
    ("CA_PASSPORT", "\\b[A-Z]{2}\\d{6}\\b"),
    ("GB_PASSPORT", "\\b[0-9]{9}\\b"),
];

pub const COUNTRY_PATTERNS: &[(&str, &[(&str, &str)])] = &[
    ("AR", &[
        ("DNI_AR", "\\b\\d{8}\\b"),
    ]),
    ("AT", &[
        ("SVNR_AT", "\\b\\d{10}\\b"),
    ]),
    ("AU", &[
        ("TFN_AU", "\\b\\d{3}\\s?\\d{3}\\s?\\d{3}\\b"),
        ("ABN_AU", "\\b\\d{2}\\s?\\d{3}\\s?\\d{3}\\s?\\d{3}\\b"),
        ("DRIVERS_LICENSE_AU", "\\b(?:\\d{8,10}|[A-Z]\\d{7,9})\\b"),
        ("ACN_AU", "\\b\\d{3} \\d{3} \\d{3}\\b|\\b\\d{9}\\b"),
        ("MEDICARE_AU", "\\b[2-6]\\d{3} \\d{5} \\d\\b|\\b[2-6]\\d{9}\\b"),
    ]),
    ("BE", &[
        ("NISS_BE", "\\b\\d{2}\\.\\d{2}\\.\\d{2}-\\d{3}\\.\\d{2}\\b|\\b\\d{11}\\b"),
    ]),
    ("BR", &[
        ("CPF_BR", "\\b\\d{3}\\.?\\d{3}\\.?\\d{3}-?\\d{2}\\b"),
        ("CNPJ_BR", "\\b\\d{2}\\.?\\d{3}\\.?\\d{3}/?\\d{4}-?\\d{2}\\b"),
        ("RG_BR", "\\b\\d{2}\\.?\\d{3}\\.?\\d{3}-?[0-9X]\\b"),
    ]),
    ("CA", &[
        ("SIN_CA", "\\b[1-79]\\d{2}-\\d{3}-\\d{3}\\b"),
        ("DRIVERS_LICENSE_CA", "\\b[A-Z]\\d{4,5}-\\d{5,6}-\\d{5}\\b"),
        ("PROGRAM_ACCOUNT_CA", "\\b\\d{9}\\s?(?:RT|RP|RC|RM|RZ|RR|RG)\\s?\\d{4}\\b"),
        ("DIN_CA", "\\bDIN\\s?\\d{8}\\b"),
        ("NPN_CA", "\\bNPN\\s?\\d{8}\\b"),
        ("DIN_HM_CA", "\\bDIN-HM\\s?\\d{8}\\b"),
        ("UCI_CA", "\\b\\d{2}-\\d{4}-\\d{4}\\b"),
    ]),
    ("CH", &[
        ("AHV_CH", "\\b756\\.\\d{4}\\.\\d{4}\\.\\d{2}\\b|\\b756\\d{10}\\b"),
        ("VAT_CH", "\\bCHE\\d{9}(?:MWST|TVA|IVA)?\\b"),
    ]),
    ("CN", &[
        ("RESIDENT_ID_CN", "\\b\\d{17}[\\dXx]\\b"),
        ("UNIFIED_SOCIAL_CREDIT_CODE_CN", "\\b[A-Z0-9]{18}\\b"),
        ("PASSPORT_CN", "\\bE\\d{8}\\b|\\bG\\d{8}\\b|\\bS\\d{8}\\b"),
    ]),
    ("DE", &[
        ("STEUER_ID_DE", "\\b[1-9]\\d{10}\\b"),
        ("VAT_DE", "\\bDE\\d{9}\\b"),
        ("PERSONALAUSWEIS_DE", "\\b(?:[CFGHJKLMNPRTVWXYZ][CFGHJKLMNPRTVWXYZ0-9]{7}\\d|T\\d{8})\\b"),
        ("HANDELSREGISTER_DE", "\\bHR[AB]\\s*\\d{1,6}\\b"),
        ("DRIVERS_LICENSE_DE", "\\b[A-Z0-9]\\d{3}[A-Z0-9]{5,7}\\d\\b"),
    ]),
    ("DK", &[
        ("CPR_DK", "\\b\\d{6}-\\d{4}\\b"),
    ]),
    ("ES", &[
        ("DNI_ES", "\\b\\d{8}[A-HJ-NP-TV-Z]\\b"),
        ("NIE_ES", "\\b[XYZ]\\d{7}[A-HJ-NP-TV-Z]\\b"),
        ("CIF_ES", "\\b[A-HJ-NP-S]\\d{7}[A-J0-9]\\b"),
        ("VAT_ES", "\\bES[A-Z0-9]\\d{7}[A-Z0-9]\\b"),
        ("DRIVERS_LICENSE_ES", "\\b(?:\\d{8}[A-Z]|[XYZ]\\d{7}[A-Z])\\b"),
    ]),
    ("FI", &[
        ("HETU_FI", "\\b\\d{6}[-+ABCDEFYXWVU]\\d{3}[0-9ABCDEFHJKLMNPRSTUVWXY]\\b"),
    ]),
    ("FR", &[
        ("INSEE_FR", "\\b[12]\\d{12,14}\\b"),
        ("VAT_FR", "\\bFR[A-HJ-NP-Z0-9]{2}\\d{9}\\b"),
        ("DRIVERS_LICENSE_FR", "\\b\\d{2}(?:\\d{10}|[A-Z]{2}\\d{5,8})\\b"),
        ("PASSPORT_FR", "\\b\\d{2}[A-Z]{2}\\d{5}\\b"),
    ]),
    ("GB", &[
        ("NINO_GB", "\\b[A-CEGHJ-PR-TW-Z]{1}[A-CEGHJ-NPR-TW-Z]{1}\\d{6}[A-DFM]?\\b"),
        ("DRIVERS_LICENSE_GB", "\\b[A-Z9]{5}\\d{6}[A-Z9]{2}\\d[A-Z]{2}\\b"),
        ("VAT_GB", "\\bGB\\d{9}\\b|\\bGB\\d{12}\\b|\\bGBGD\\d{3}\\b|\\bGBHA\\d{3}\\b"),
        ("COMPANIES_HOUSE_GB", "\\b(?:SC|NI|OC|SO)?\\d{6,8}\\b"),
        ("PASSPORT_GB", "\\b(?:[A-MP-RT-Z][A-Z]|S[A-BD-NP-Z]|N[A-HJ-Z]|O[A-BD-Z])\\d{7}\\b"),
        ("NHS_GB", "\\b\\d{3}[- ]?\\d{3}[- ]?\\d{4}\\b"),
    ]),
    ("GR", &[
        ("AMKA_GR", "\\b\\d{11}\\b"),
    ]),
    ("HK", &[
        ("HKID_HK", "\\b[A-Z]{1,2}\\d{6}[0-9A]\\b"),
    ]),
    ("ID", &[
        ("NIK_ID", "\\b\\d{16}\\b"),
    ]),
    ("IE", &[
        ("PPS_IE", "\\b\\d{7}[A-W]\\b"),
    ]),
    ("IL", &[
        ("ID_IL", "\\b\\d{9}\\b"),
    ]),
    ("IN", &[
        ("AADHAAR_IN", "\\b\\d{4}\\s?\\d{4}\\s?\\d{4}\\b"),
        ("PAN_IN", "\\b[A-Z]{5}\\d{4}[A-Z]\\b"),
        ("GSTIN_IN", "\\b\\d{2}[A-Z]{5}\\d{4}[A-Z]\\d[A-Z0-9]{2}\\b"),
        ("DRIVERS_LICENSE_IN", "\\b[A-Z]{2}\\d{2}\\s?\\d{11}\\b|\\b[A-Z]{2}-\\d{13}\\b"),
    ]),
    ("IT", &[
        ("CODICE_FISCALE_IT", "\\b[A-Z]{6}\\d{2}[A-Z]\\d{2}[A-Z]\\d{3}[A-Z]\\b"),
        ("VAT_IT", "\\bIT\\d{11}\\b"),
        ("DRIVERS_LICENSE_IT", "\\b(?:U1[A-Z0-9]{8}|[A-Z]{2}\\d{7}[A-Z])\\b"),
    ]),
    ("JP", &[
        ("MY_NUMBER_JP", "\\b\\d{4}\\s?\\d{4}\\s?\\d{4}\\b"),
        ("RESIDENT_CARD_JP", "\\b[A-Z]{2}\\d{8}\\b"),
        ("DRIVERS_LICENSE_JP", "\\b\\d{12}\\b"),
    ]),
    ("KR", &[
        ("RESIDENT_REGISTRATION_KR", "\\b\\d{6}-\\d{7}\\b"),
        ("BUSINESS_REG_KR", "\\b\\d{3}-\\d{2}-\\d{5}\\b"),
    ]),
    ("MX", &[
        ("CURP_MX", "\\b[A-Z]{4}\\d{6}[HM][A-Z]{5}[0-9A-Z]\\d\\b"),
        ("RFC_MX", "\\b[A-Z]{3,4}\\d{6}[A-Z0-9]{3}\\b"),
        ("CLABE_MX", "\\b\\d{18}\\b"),
        ("NSS_MX", "\\b\\d{11}\\b"),
        ("PEDIMENTO_MX", "\\b\\d{2}  \\d{2}  \\d{4}  \\d{7}\\b"),
    ]),
    ("MY", &[
        ("NRIC_MY", "\\b\\d{6}-\\d{2}-\\d{4}\\b"),
    ]),
    ("NL", &[
        ("BSN_NL", "\\b\\d{9}\\b"),
        ("VAT_NL", "\\bNL\\d{9}B\\d{2}\\b"),
    ]),
    ("NO", &[
        ("NATIONAL_ID_NO", "\\b\\d{11}\\b"),
    ]),
    ("NZ", &[
        ("IRD_NZ", "\\b\\d{2,3}-\\d{3,4}-\\d{3}\\b"),
    ]),
    ("PL", &[
        ("PESEL_PL", "\\b\\d{11}\\b"),
    ]),
    ("PT", &[
        ("NIF_PT", "\\b\\d{9}\\b"),
    ]),
    ("RU", &[
        ("PASSPORT_RU", "\\b\\d{2}\\s?\\d{2}\\s?\\d{6}\\b"),
    ]),
    ("SE", &[
        ("PERSONAL_ID_SE", "\\b\\d{6,8}-\\d{4}\\b"),
    ]),
    ("SG", &[
        ("NRIC_SG", "\\b[STFGM]\\d{7}[A-Z]\\b"),
        ("UEN_SG", "\\b\\d{8}[A-Z]\\b|\\b\\d{9}[A-Z]\\b|\\b[TSR]\\d{2}[A-Z]{2}\\d{4}[A-Z]\\b"),
    ]),
    ("TH", &[
        ("NATIONAL_ID_TH", "\\b[1-9]\\d{12}\\b"),
    ]),
    ("TR", &[
        ("NATIONAL_ID_TR", "\\b[1-9]\\d{10}\\b"),
    ]),
    ("TW", &[
        ("NATIONAL_ID_TW", "\\b[A-Z]\\d{9}\\b"),
    ]),
    ("US", &[
        ("SSN_US", "\\b(?:00[1-9]|0[1-9]\\d|[1-57-9]\\d{2}|6[0-57-9]\\d|66[0-57-9])-(?:0[1-9]|[1-9]\\d)-(?:000[1-9]|00[1-9]\\d|0[1-9]\\d{2}|[1-9]\\d{3})\\b"),
        ("EIN_US", "\\b\\d{2}-\\d{7}\\b"),
        ("DRIVERS_LICENSE_US", "\\b[A-Z]{1,2}\\d{6,8}\\b|\\b\\d{8,9}\\b|\\b[A-Z]\\d{7,8}\\b"),
        ("MEDICAL_NPI_US", "\\b[12]\\d{9}\\b"),
        ("MEDICAL_LICENSE_US", "\\b[A-Z]{1,2}\\d{6,9}\\b"),
        ("SSN", "\\b(?:00[1-9]|0[1-9]\\d|[1-57-9]\\d{2}|6[0-57-9]\\d|66[0-57-9])-(?:0[1-9]|[1-9]\\d)-(?:000[1-9]|00[1-9]\\d|0[1-9]\\d{2}|[1-9]\\d{3})\\b"),
        ("ITIN_US", "\\b9\\d{2}-(?:5\\d|6[0-5]|7\\d|8[0-8]|9[0-2]|9[4-9])-\\d{4}\\b"),
        ("ATIN_US", "\\b9\\d{2}-93-\\d{4}\\b"),
        ("PTIN_US", "\\bP\\d{8}\\b"),
        ("MBI_US", "\\b[1-9][AC-HJ-KMNP-RT-Y][AC-HJ-KMNP-RT-Y0-9][0-9]-?[AC-HJ-KMNP-RT-Y][AC-HJ-KMNP-RT-Y0-9][0-9]-?[AC-HJ-KMNP-RT-Y][AC-HJ-KMNP-RT-Y][0-9][0-9]\\b"),
        ("A_NUMBER_US", "\\bA-?\\d{7,9}\\b"),
        ("USCIS_RECEIPT_US", "\\b[A-Z]{3}\\d{10}\\b"),
        ("DOS_CASE_US", "\\b(?:[A-Z]{3}\\d{9,10}|\\d{4}[A-Z]{2}\\d{5})\\b"),
        ("DEA_US", "\\b[A-Z]{2}\\d{7}(?:-[A-Z0-9]{1,7})?\\b"),
    ]),
    ("ZA", &[
        ("ID_ZA", "\\b\\d{13}\\b"),
        ("TAX_ZA", "\\b\\d{10}\\b"),
    ]),
];

pub const OPT_IN_PATTERNS: &[OptInDef] = &[
    OptInDef {
        key: "RTN_US",
        pattern: "\\b(?:0\\d|1[0-2]|2[1-9]|3[0-2]|6[1-9]|7[0-2]|80)\\d{7}\\b",
        countries: &["US"],
        selective: true,
    },
    OptInDef {
        key: "CUSIP_NNA",
        pattern: "\\b[0-9A-Z]{8}[0-9]\\b",
        countries: &["CA", "US"],
        selective: true,
    },
    OptInDef {
        key: "FFL_US",
        pattern: "\\b\\d-\\d{2}-\\d{3}-\\d{2}-[A-Z0-9]{2}-\\d{5}\\b",
        countries: &["US"],
        selective: true,
    },
    OptInDef {
        key: "N_NUMBER_US",
        pattern: "\\b(?:N[1-9]\\d{0,4}|N[1-9]\\d{0,3}[A-HJ-NP-Z]|N[1-9]\\d{0,2}[A-HJ-NP-Z]{2})\\b",
        countries: &["US"],
        selective: true,
    },
    OptInDef {
        key: "HIN_US",
        pattern: "\\b[A-Z0-9]{3}[A-HJ-NPR-Z0-9]{5}[A-L][0-9]{3}\\b",
        countries: &["US"],
        selective: true,
    },
    OptInDef {
        key: "DL_FL_US",
        pattern: "\\b[A-Z](?:\\d{12}|\\d{3}-\\d{3}-\\d{2}-\\d{3}-\\d)\\b",
        countries: &["US"],
        selective: true,
    },
    OptInDef {
        key: "EDD_PAYROLL_US",
        pattern: "\\b\\d{3}-\\d{4}-\\d\\b",
        countries: &["US"],
        selective: true,
    },
    OptInDef {
        key: "LICENSE_IL_US",
        pattern: "\\b\\d{9}\\b",
        countries: &["US"],
        selective: false,
    },
    OptInDef {
        key: "UEI_US",
        pattern: "\\b[A-Z0-9]{12}\\b",
        countries: &["US"],
        selective: false,
    },
    OptInDef {
        key: "TAXONOMY_US",
        pattern: "\\b[A-Z0-9]{10}\\b",
        countries: &["US"],
        selective: false,
    },
    OptInDef {
        key: "I94_US",
        pattern: "\\b\\d{11}\\b",
        countries: &["US"],
        selective: false,
    },
    OptInDef {
        key: "NAM_QC_CA",
        pattern: "\\b[A-Z]{4}\\d{8}\\b",
        countries: &["CA"],
        selective: true,
    },
    OptInDef {
        key: "TVQ_QC_CA",
        pattern: "\\b\\d{10}\\s?(?:TQ|NR)\\s?\\d{4}\\b",
        countries: &["CA"],
        selective: true,
    },
    OptInDef {
        key: "DL_ON_CA",
        pattern: "\\b[A-Z]\\d{4}-?\\d{5}-?\\d{3}(?:0[1-9]|[12]\\d|3[01])\\b",
        countries: &["CA"],
        selective: true,
    },
    OptInDef {
        key: "HEALTH_ON_CA",
        pattern: "\\b[1-9]\\d{9}[A-Z]{2}\\b",
        countries: &["CA"],
        selective: true,
    },
    OptInDef {
        key: "PHN_BC_CA",
        pattern: "\\b9\\d{9}\\b",
        countries: &["CA"],
        selective: true,
    },
    OptInDef {
        key: "NEQ_QC_CA",
        pattern: "\\b(?:11|22|33|88)\\d{8}\\b",
        countries: &["CA"],
        selective: true,
    },
    OptInDef {
        key: "HEALTH_NT_CA",
        pattern: "\\b[A-Z]\\d{7}\\b",
        countries: &["CA"],
        selective: true,
    },
    OptInDef {
        key: "HEALTH_CF_CA",
        pattern: "\\b[A-Z]\\d{8}\\b",
        countries: &["CA"],
        selective: true,
    },
    OptInDef {
        key: "HEALTH_AB_CA",
        pattern: "\\b\\d{9}\\b",
        countries: &["CA"],
        selective: false,
    },
    OptInDef {
        key: "HEALTH_MB_CA",
        pattern: "\\b\\d{9}\\b",
        countries: &["CA"],
        selective: false,
    },
    OptInDef {
        key: "HEALTH_NB_CA",
        pattern: "\\b\\d{9}\\b",
        countries: &["CA"],
        selective: false,
    },
    OptInDef {
        key: "HEALTH_NU_CA",
        pattern: "\\b\\d{9}\\b",
        countries: &["CA"],
        selective: false,
    },
    OptInDef {
        key: "HEALTH_SK_CA",
        pattern: "\\b\\d{9}\\b",
        countries: &["CA"],
        selective: false,
    },
    OptInDef {
        key: "HEALTH_YT_CA",
        pattern: "\\b\\d{9}\\b",
        countries: &["CA"],
        selective: false,
    },
    OptInDef {
        key: "HEALTH_NL_CA",
        pattern: "\\b\\d{12}\\b",
        countries: &["CA"],
        selective: false,
    },
    OptInDef {
        key: "HEALTH_NS_CA",
        pattern: "\\b\\d{10}\\b",
        countries: &["CA"],
        selective: false,
    },
    OptInDef {
        key: "HEALTH_PE_CA",
        pattern: "\\b\\d{8,9}\\b",
        countries: &["CA"],
        selective: false,
    },
    OptInDef {
        key: "FOLIO_FISCAL_MX",
        pattern: "\\b[0-9A-F]{8}-[0-9A-F]{4}-[0-9A-F]{4}-[0-9A-F]{4}-[0-9A-F]{12}\\b",
        countries: &["MX"],
        selective: true,
    },
    OptInDef {
        key: "OCR_INE_MX",
        pattern: "\\b\\d{12,13}\\b",
        countries: &["MX"],
        selective: false,
    },
    OptInDef {
        key: "REGISTRO_PATRONAL_MX",
        pattern: "\\b[A-Z0-9]{11}\\b",
        countries: &["MX"],
        selective: false,
    },
];
