//! Standalone zero-Python CLI for structured PII scanning, reversible scrubbing,
//! deanonymization, and locked-memory mapping vaults.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anonymizer_core_rs::spans::{replace_entities, restore_placeholders_in_text};
use anonymizer_vault::{
    decrypt_mapping_from_file, encrypt_mapping_to_file, encrypt_value, is_encrypted_mapping,
    looks_like_encrypt_token, restore_encrypt_tokens, sha256_file, validate_envelope,
    write_private_bytes, MAPPING_KEY_ENV,
};
use clap::{Parser, Subcommand, ValueEnum};
use id_extract_core::{extract, parent_type, Entity, OptInSelection};

#[derive(Parser)]
#[command(
    name = "id-extract",
    version,
    about = "Zero-Python structured PII scanner, reversible scrubber, and encrypted mapping vault"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Scan a file or stdin for structured identifiers (38 countries, 26 check-digit validators).
    Scan {
        /// Input file path, or '-' / omitted for stdin.
        #[arg(default_value = "-")]
        input: String,
        /// Comma-separated ISO-2 country codes (e.g. US,GB). Omit for all bundled countries.
        #[arg(long)]
        countries: Option<String>,
        /// Opt-in patterns: 'all' (selective) or comma-separated keys (e.g. RTN_US,DL_FL_US).
        #[arg(long)]
        opt_in: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
        /// Stream input line-by-line (ideal for large logs or NDJSON).
        #[arg(long)]
        line_by_line: bool,
    },
    /// Scrub structured identifiers from a file or stdin using deterministic placeholders or operators.
    Scrub {
        /// Input file path, or '-' / omitted for stdin.
        #[arg(default_value = "-")]
        input: String,
        /// Output file path (defaults to stdout).
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Optional path to write the placeholder -> original mapping JSON (or .enc with passphrase).
        #[arg(short, long)]
        mapping_out: Option<PathBuf>,
        /// Comma-separated ISO-2 country codes.
        #[arg(long)]
        countries: Option<String>,
        /// Opt-in patterns ('all' or comma-separated keys).
        #[arg(long)]
        opt_in: Option<String>,
        /// Drop detections below this score (0.0-1.0).
        #[arg(long, default_value_t = 0.0)]
        min_confidence: f64,
        /// Per-type operator (repeatable): TYPE=replace|mask|encrypt.
        #[arg(long = "operator")]
        operators: Vec<String>,
        /// Secret for TYPE=encrypt deterministic AES-256-GCM tokens.
        #[arg(long)]
        encrypt_secret: Option<String>,
        /// Passphrase to encrypt --mapping-out as an Argon2id + AES-256-GCM v2 envelope.
        #[arg(long)]
        mapping_passphrase: Option<String>,
        /// Read mapping passphrase from this environment variable (default ANONYMIZER_MAPPING_KEY when flag is passed with no value).
        #[arg(long)]
        passphrase_env: Option<String>,
    },
    /// Restore placeholders and ENC1_ tokens in an anonymized file.
    Deanonymize {
        /// Anonymized input file (or '-' for stdin).
        input: String,
        /// Plaintext or encrypted (.enc) mapping JSON file.
        mapping: PathBuf,
        /// Output file path (defaults to stdout).
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Passphrase for an encrypted mapping file.
        #[arg(long)]
        mapping_passphrase: Option<String>,
        /// Environment variable containing the mapping passphrase.
        #[arg(long)]
        passphrase_env: Option<String>,
        /// Expected SHA-256 of the original source file (verifies AAD binding).
        #[arg(long)]
        source_sha256: Option<String>,
        /// Secret used by TYPE=encrypt tokens.
        #[arg(long)]
        encrypt_secret: Option<String>,
    },
    /// Lock, unlock, or inspect encrypted mapping envelopes directly.
    Vault {
        #[command(subcommand)]
        action: VaultAction,
    },
}

#[derive(Subcommand)]
enum VaultAction {
    /// Encrypt a plaintext mapping JSON file to an atomic 0600 v2 envelope.
    Encrypt {
        input: PathBuf,
        output: PathBuf,
        #[arg(long)]
        passphrase: Option<String>,
        #[arg(long)]
        passphrase_env: Option<String>,
        /// Optional original document whose SHA-256 will be bound into GCM AAD.
        #[arg(long)]
        source_file: Option<PathBuf>,
        /// Explicit 64-char hex SHA-256 to bind into GCM AAD.
        #[arg(long)]
        source_sha256: Option<String>,
    },
    /// Decrypt a v1 or v2 mapping envelope to stdout or a 0600 JSON file.
    Decrypt {
        input: PathBuf,
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(long)]
        passphrase: Option<String>,
        #[arg(long)]
        passphrase_env: Option<String>,
        #[arg(long)]
        source_sha256: Option<String>,
    },
    /// Validate and inspect envelope metadata without decrypting.
    Inspect { input: PathBuf },
}

#[derive(Clone, Copy, ValueEnum)]
enum OutputFormat {
    Json,
    Jsonl,
    Table,
}

fn parse_countries(raw: Option<&str>) -> Option<Vec<String>> {
    let text = raw?;
    let list: Vec<String> = text
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if list.is_empty() {
        None
    } else {
        Some(list)
    }
}

fn parse_opt_in(raw: Option<&str>) -> OptInSelection {
    let Some(text) = raw else {
        return OptInSelection::None;
    };
    let parts: Vec<String> = text
        .split(',')
        .map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| !s.is_empty())
        .collect();
    if parts.is_empty() || parts.iter().any(|p| p == "ALL") {
        OptInSelection::AllSelective
    } else {
        OptInSelection::Named(parts)
    }
}

fn read_input_text(input: &str) -> Result<String, String> {
    if input == "-" {
        let mut buf = String::new();
        io::stdin()
            .read_to_string(&mut buf)
            .map_err(|e| format!("Failed to read stdin: {e}"))?;
        Ok(buf)
    } else {
        fs::read_to_string(input).map_err(|e| format!("Failed to read {input}: {e}"))
    }
}

fn resolve_secret(
    explicit: Option<&str>,
    env_var: Option<&str>,
    default_env: &str,
) -> Option<String> {
    if let Some(s) = explicit {
        if !s.is_empty() {
            return Some(s.to_string());
        }
    }
    let var = env_var.unwrap_or(default_env);
    std::env::var(var).ok().filter(|v| !v.is_empty())
}

fn parse_operators(specs: &[String]) -> Result<HashMap<String, String>, String> {
    let mut map = HashMap::new();
    for raw in specs {
        let Some((k, v)) = raw.split_once('=') else {
            return Err(format!(
                "Invalid --operator {raw:?}. Use TYPE=replace|mask|encrypt."
            ));
        };
        let key = k.trim().to_ascii_uppercase();
        let op = v.trim().to_ascii_lowercase();
        if !matches!(op.as_str(), "replace" | "mask" | "encrypt") {
            return Err(format!(
                "Unsupported operator {op:?} for {key}. Use replace, mask, or encrypt."
            ));
        }
        map.insert(key, op);
    }
    Ok(map)
}

fn mask_value(original: &str) -> String {
    let chars: Vec<char> = original.chars().collect();
    let digit_pos: Vec<usize> = chars
        .iter()
        .enumerate()
        .filter_map(|(i, c)| c.is_ascii_digit().then_some(i))
        .collect();
    let keep = 4usize;
    let hide_digits: HashSet<usize> = if digit_pos.len() > keep {
        digit_pos[..digit_pos.len() - keep]
            .iter()
            .copied()
            .collect()
    } else {
        digit_pos.iter().copied().collect()
    };
    chars
        .into_iter()
        .enumerate()
        .map(|(i, c)| {
            if hide_digits.contains(&i) || c.is_alphabetic() {
                '*'
            } else {
                c
            }
        })
        .collect()
}

type ScrubOutput = (String, BTreeMap<String, String>, Vec<Entity>);

fn scrub_text(
    text: &str,
    countries: Option<&[&str]>,
    opt_in: &OptInSelection,
    min_confidence: f64,
    operators: &HashMap<String, String>,
    encrypt_secret: Option<&str>,
) -> Result<ScrubOutput, String> {
    let hits = extract(text, countries, opt_in).map_err(|e| e.to_string())?;
    let mut best_by_text: BTreeMap<String, Entity> = BTreeMap::new();
    for ent in hits {
        if ent.score < min_confidence {
            continue;
        }
        best_by_text
            .entry(ent.text.clone())
            .and_modify(|existing| {
                if ent.score > existing.score {
                    *existing = ent.clone();
                }
            })
            .or_insert(ent);
    }

    let entities: Vec<Entity> = best_by_text.into_values().collect();
    let mut type_counts: HashMap<String, usize> = HashMap::new();
    let mut orig_to_written: HashMap<String, String> = HashMap::new();
    let mut placeholder_to_orig: BTreeMap<String, String> = BTreeMap::new();

    for ent in &entities {
        let count = type_counts.entry(ent.entity_type.clone()).or_insert(0);
        *count += 1;
        let placeholder = format!("{}_{}", ent.entity_type, *count);

        let op = operators
            .get(&ent.entity_type)
            .or_else(|| operators.get(&parent_type(&ent.entity_type)))
            .map(String::as_str)
            .unwrap_or("replace");

        let written = match op {
            "mask" => mask_value(&ent.text),
            "encrypt" => {
                let sec = encrypt_secret.ok_or_else(|| {
                    "The encrypt operator needs --encrypt-secret or ANONYMIZER_ENCRYPT_SECRET."
                        .to_string()
                })?;
                encrypt_value(&ent.text, sec.as_bytes()).map_err(|e| e.to_string())?
            }
            _ => placeholder,
        };

        if !looks_like_encrypt_token(&written) {
            placeholder_to_orig.insert(written.clone(), ent.text.clone());
        }
        orig_to_written.insert(ent.text.clone(), written);
    }

    let entity_refs: Vec<&str> = entities.iter().map(|e| e.text.as_str()).collect();
    let map_refs: HashMap<&str, &str> = orig_to_written
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let scrubbed = replace_entities(text, &entity_refs, &map_refs);
    Ok((scrubbed, placeholder_to_orig, entities))
}

fn write_output(path: Option<&Path>, content: &str) -> Result<(), String> {
    if let Some(dest) = path {
        fs::write(dest, content).map_err(|e| format!("Failed to write {}: {e}", dest.display()))
    } else {
        io::stdout()
            .write_all(content.as_bytes())
            .map_err(|e| format!("Failed to write stdout: {e}"))
    }
}

fn run(cli: Cli) -> Result<(), String> {
    match cli.command {
        Command::Scan {
            input,
            countries,
            opt_in,
            format,
            line_by_line,
        } => {
            let country_vec = parse_countries(countries.as_deref());
            let country_refs: Option<Vec<&str>> = country_vec
                .as_ref()
                .map(|c| c.iter().map(String::as_str).collect());
            let opt = parse_opt_in(opt_in.as_deref());
            let mut stdout = io::stdout().lock();

            if line_by_line {
                let reader: Box<dyn BufRead> = if input == "-" {
                    Box::new(BufReader::new(io::stdin()))
                } else {
                    let f = fs::File::open(&input)
                        .map_err(|e| format!("Failed to open {input}: {e}"))?;
                    Box::new(BufReader::new(f))
                };
                for (line_no, line_res) in reader.lines().enumerate() {
                    let line = line_res.map_err(|e| e.to_string())?;
                    let hits =
                        extract(&line, country_refs.as_deref(), &opt).map_err(|e| e.to_string())?;
                    if hits.is_empty() {
                        continue;
                    }
                    let row = serde_json::json!({ "line": line_no + 1, "entities": hits });
                    writeln!(stdout, "{row}").map_err(|e| e.to_string())?;
                }
                return Ok(());
            }

            let text = read_input_text(&input)?;
            let hits = extract(&text, country_refs.as_deref(), &opt).map_err(|e| e.to_string())?;
            match format {
                OutputFormat::Json => {
                    let out = serde_json::to_string_pretty(&hits).map_err(|e| e.to_string())?;
                    writeln!(stdout, "{out}").map_err(|e| e.to_string())?;
                }
                OutputFormat::Jsonl => {
                    for hit in hits {
                        let out = serde_json::to_string(&hit).map_err(|e| e.to_string())?;
                        writeln!(stdout, "{out}").map_err(|e| e.to_string())?;
                    }
                }
                OutputFormat::Table => {
                    writeln!(stdout, "{:<24} {:<10} {:<6} TEXT", "TYPE", "SPAN", "SCORE")
                        .map_err(|e| e.to_string())?;
                    for hit in hits {
                        writeln!(
                            stdout,
                            "{:<24} {:<10} {:<6.2} {}",
                            hit.entity_type,
                            format!("{}..{}", hit.start, hit.end),
                            hit.score,
                            hit.text
                        )
                        .map_err(|e| e.to_string())?;
                    }
                }
            }
            Ok(())
        }
        Command::Scrub {
            input,
            output,
            mapping_out,
            countries,
            opt_in,
            min_confidence,
            operators,
            encrypt_secret,
            mapping_passphrase,
            passphrase_env,
        } => {
            let country_vec = parse_countries(countries.as_deref());
            let country_refs: Option<Vec<&str>> = country_vec
                .as_ref()
                .map(|c| c.iter().map(String::as_str).collect());
            let opt = parse_opt_in(opt_in.as_deref());
            let op_map = parse_operators(&operators)?;
            let enc_sec =
                resolve_secret(encrypt_secret.as_deref(), None, "ANONYMIZER_ENCRYPT_SECRET");

            let text = read_input_text(&input)?;
            let (scrubbed, placeholder_to_orig, _) = scrub_text(
                &text,
                country_refs.as_deref(),
                &opt,
                min_confidence,
                &op_map,
                enc_sec.as_deref(),
            )?;

            write_output(output.as_deref(), &scrubbed)?;

            if let Some(map_path) = mapping_out {
                let passphrase = if mapping_passphrase.is_some() || passphrase_env.is_some() {
                    resolve_secret(
                        mapping_passphrase.as_deref(),
                        passphrase_env.as_deref(),
                        MAPPING_KEY_ENV,
                    )
                } else {
                    None
                };

                if let Some(pw) = passphrase {
                    let src_hash = if input != "-" {
                        sha256_file(Path::new(&input)).ok()
                    } else {
                        None
                    };
                    encrypt_mapping_to_file(
                        &map_path,
                        &placeholder_to_orig,
                        Some(pw.as_bytes()),
                        src_hash.as_deref(),
                    )
                    .map_err(|e| e.to_string())?;
                } else {
                    let mut bytes = serde_json::to_vec_pretty(&placeholder_to_orig)
                        .map_err(|e| e.to_string())?;
                    bytes.push(b'\n');
                    write_private_bytes(&map_path, &bytes).map_err(|e| e.to_string())?;
                }
            }
            Ok(())
        }
        Command::Deanonymize {
            input,
            mapping,
            output,
            mapping_passphrase,
            passphrase_env,
            source_sha256,
            encrypt_secret,
        } => {
            let pw = resolve_secret(
                mapping_passphrase.as_deref(),
                passphrase_env.as_deref(),
                MAPPING_KEY_ENV,
            );
            let loaded = decrypt_mapping_from_file(
                &mapping,
                pw.as_deref().map(str::as_bytes),
                source_sha256.as_deref(),
                None,
            )
            .map_err(|e| e.to_string())?;

            let text = read_input_text(&input)?;
            let map_refs: HashMap<&str, &str> = loaded
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect();
            let (mut restored, _) = restore_placeholders_in_text(&text, &map_refs);
            if let Some(sec) =
                resolve_secret(encrypt_secret.as_deref(), None, "ANONYMIZER_ENCRYPT_SECRET")
            {
                restored = restore_encrypt_tokens(&restored, sec.as_bytes());
            }
            write_output(output.as_deref(), &restored)
        }
        Command::Vault { action } => match action {
            VaultAction::Encrypt {
                input,
                output,
                passphrase,
                passphrase_env,
                source_file,
                source_sha256,
            } => {
                let raw = fs::read(&input).map_err(|e| e.to_string())?;
                let mapping: BTreeMap<String, String> =
                    serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
                let pw = resolve_secret(
                    passphrase.as_deref(),
                    passphrase_env.as_deref(),
                    MAPPING_KEY_ENV,
                );
                let hash = match (source_sha256, source_file) {
                    (Some(h), _) => Some(h),
                    (None, Some(path)) => Some(sha256_file(&path).map_err(|e| e.to_string())?),
                    (None, None) => None,
                };
                encrypt_mapping_to_file(
                    &output,
                    &mapping,
                    pw.as_deref().map(str::as_bytes),
                    hash.as_deref(),
                )
                .map_err(|e| e.to_string())
            }
            VaultAction::Decrypt {
                input,
                output,
                passphrase,
                passphrase_env,
                source_sha256,
            } => {
                let pw = resolve_secret(
                    passphrase.as_deref(),
                    passphrase_env.as_deref(),
                    MAPPING_KEY_ENV,
                );
                let mapping = decrypt_mapping_from_file(
                    &input,
                    pw.as_deref().map(str::as_bytes),
                    source_sha256.as_deref(),
                    None,
                )
                .map_err(|e| e.to_string())?;
                let mut json = serde_json::to_string_pretty(&mapping).map_err(|e| e.to_string())?;
                json.push('\n');
                if let Some(dest) = output {
                    write_private_bytes(&dest, json.as_bytes()).map_err(|e| e.to_string())
                } else {
                    write_output(None, &json)
                }
            }
            VaultAction::Inspect { input } => {
                let raw = fs::read(&input).map_err(|e| e.to_string())?;
                let val: serde_json::Value =
                    serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
                if !is_encrypted_mapping(&val) {
                    return Err("Input file is not an encrypted mapping envelope.".to_string());
                }
                let meta = validate_envelope(&val).map_err(|e| e.to_string())?;
                let summary = serde_json::json!({
                    "valid": true,
                    "version": meta.version,
                    "kdf": meta.kdf,
                    "cipher": meta.cipher,
                    "schema_version": meta.schema_version,
                    "source_sha256": meta.source_sha256,
                    "ciphertext_bytes": meta.ciphertext.len(),
                });
                println!(
                    "{}",
                    serde_json::to_string_pretty(&summary).map_err(|e| e.to_string())?
                );
                Ok(())
            }
        },
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("error: {msg}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scrub_and_restore_round_trip() {
        let original = "Write ada@example.com about SSN 123-45-6789.";
        let ops = HashMap::new();
        let (scrubbed, map, hits) = scrub_text(
            original,
            Some(&["US"]),
            &OptInSelection::None,
            0.0,
            &ops,
            None,
        )
        .unwrap();
        assert!(!scrubbed.contains("ada@example.com"));
        assert!(!scrubbed.contains("123-45-6789"));
        assert!(hits.len() >= 2);

        let refs: HashMap<&str, &str> = map.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        let (restored, _) = restore_placeholders_in_text(&scrubbed, &refs);
        assert_eq!(restored, original);
    }

    #[test]
    fn test_scrub_encrypt_operator_omits_plaintext_from_mapping() {
        let original = "Email ada@example.com now.";
        let ops = HashMap::from([("EMAIL".to_string(), "encrypt".to_string())]);
        let (scrubbed, map, _) = scrub_text(
            original,
            Some(&["US"]),
            &OptInSelection::None,
            0.0,
            &ops,
            Some("top-secret"),
        )
        .unwrap();
        assert!(scrubbed.contains("ENC1_"));
        assert!(map.is_empty());
        assert_eq!(restore_encrypt_tokens(&scrubbed, b"top-secret"), original);
    }
}
