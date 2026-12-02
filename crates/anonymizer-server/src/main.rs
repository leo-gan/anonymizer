//! Standalone zero-Python `axum` HTTP sidecar matching `pdf-anonymizer-api`'s JSON contract
//! for regex-only high-throughput PII anonymization, deanonymization, verification, and risk scoring.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::SocketAddr;
use std::sync::Arc;

use anonymizer_core_rs::risk::{assess_linkage_risk, looks_like_placeholder};
use anonymizer_core_rs::spans::{
    find_deny_list_hits, replace_entities, restore_placeholders_in_text,
};
use anonymizer_vault::{encrypt_value, restore_encrypt_tokens};
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use clap::Parser;
use id_extract_core::{extract, parent_type, type_matches_filter, Entity, OptInSelection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Parser)]
#[command(
    name = "anonymizer-server",
    version,
    about = "Zero-Python regex-only HTTP sidecar matching pdf-anonymizer-api (no built-in auth; bind localhost)"
)]
struct Args {
    #[arg(long, default_value = "127.0.0.1")]
    host: String,
    #[arg(long, default_value_t = 8000)]
    port: u16,
    #[arg(long, default_value_t = 5_000_000)]
    max_text_chars: usize,
}

#[derive(Clone)]
struct AppState {
    max_text_chars: usize,
}

struct ApiError(StatusCode, String);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "detail": self.1 }))).into_response()
    }
}

fn bad_request(msg: impl Into<String>) -> ApiError {
    ApiError(StatusCode::BAD_REQUEST, msg.into())
}

#[derive(Deserialize)]
struct AnonymizeBody {
    text: String,
    #[serde(default)]
    use_llm: bool,
    #[serde(default)]
    use_ner: bool,
    #[serde(default)]
    min_confidence: f64,
    keep_list: Option<Vec<String>>,
    deny_list: Option<Vec<String>>,
    operators: Option<HashMap<String, String>>,
    seed_mapping: Option<HashMap<String, String>>,
    encrypt_secret: Option<String>,
    anonymized_entities: Option<Vec<String>>,
    countries: Option<Vec<String>>,
    opt_in: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct DeanonymizeBody {
    text: String,
    mapping: HashMap<String, String>,
    encrypt_secret: Option<String>,
}

#[derive(Deserialize)]
struct TextBody {
    text: String,
    countries: Option<Vec<String>>,
    opt_in: Option<Vec<String>>,
}

#[derive(Serialize)]
struct PublicEntity {
    text: String,
    #[serde(rename = "type")]
    entity_type: String,
    base_form: String,
    score: f64,
    source: String,
}

fn parse_opt_in(opt_in: Option<&[String]>) -> OptInSelection {
    let Some(items) = opt_in else {
        return OptInSelection::None;
    };
    let clean: Vec<String> = items
        .iter()
        .map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| !s.is_empty())
        .collect();
    if clean.is_empty() {
        OptInSelection::None
    } else if clean.iter().any(|s| s == "ALL") {
        OptInSelection::AllSelective
    } else {
        OptInSelection::Named(clean)
    }
}

fn check_length(text: &str, max_chars: usize) -> Result<(), ApiError> {
    let len = text.chars().count();
    if len > max_chars {
        return Err(bad_request(format!(
            "text is {len} characters; the HTTP limit is {max_chars}."
        )));
    }
    Ok(())
}

fn type_priority(ent_type: &str) -> i32 {
    let upper = ent_type.to_ascii_uppercase();
    let is_like = upper.ends_with("_LIKE");
    let base = if is_like { parent_type(&upper) } else { upper };
    let prio = match base.as_str() {
        "CREDIT_CARD" => 15,
        "IBAN" => 14,
        "CRYPTO_BTC" | "CRYPTO_ETH" => 13,
        "EMAIL" => 12,
        "SSN" | "SSN_US" | "SIN_CA" | "NINO_GB" | "INSEE_FR" | "AADHAAR_IN" | "RESIDENT_ID_CN" => {
            11
        }
        "EIN_US"
        | "VAT_GB"
        | "VAT_FR"
        | "VAT_ES"
        | "VAT_IT"
        | "VAT_DE"
        | "PAN_IN"
        | "GSTIN_IN"
        | "UNIFIED_SOCIAL_CREDIT_CODE_CN" => 10,
        "IPV4_ADDRESS" | "IP_ADDRESS" | "IPV6_ADDRESS" => 9,
        "MAC_ADDRESS" | "VIN" | "MEDICAL_NPI_US" => 8,
        "PASSPORT" | "US_PASSPORT" | "GB_PASSPORT" => 7,
        "DRIVERS_LICENSE_US" | "DRIVERS_LICENSE_GB" | "DRIVERS_LICENSE_FR"
        | "DRIVERS_LICENSE_CA" => 6,
        "DATE_ISO" | "CURRENCY_AMOUNT" | "BIC_SWIFT" => 5,
        "PHONE" | "URL" | "INDIRECT" => 4,
        "PERSON" | "CUSTOM" => 3,
        "ORGANIZATION" => 2,
        "LOCATION" | "ADDRESS" => 1,
        _ => 0,
    };
    if is_like {
        prio - 1
    } else {
        prio
    }
}

fn mask_value(original: &str) -> String {
    let chars: Vec<char> = original.chars().collect();
    let digit_pos: Vec<usize> = chars
        .iter()
        .enumerate()
        .filter_map(|(i, c)| c.is_ascii_digit().then_some(i))
        .collect();
    let hide_digits: HashSet<usize> = if digit_pos.len() > 4 {
        digit_pos[..digit_pos.len() - 4].iter().copied().collect()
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

fn to_placeholder_to_original(raw: &HashMap<String, String>) -> HashMap<String, String> {
    let keys_ph = raw.keys().filter(|k| looks_like_placeholder(k)).count();
    let vals_ph = raw.values().filter(|v| looks_like_placeholder(v)).count();
    if keys_ph >= vals_ph {
        raw.clone()
    } else {
        let mut out = HashMap::with_capacity(raw.len());
        for (orig, ph) in raw {
            out.entry(ph.clone()).or_insert_with(|| orig.clone());
        }
        out
    }
}

async fn health() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "version": SERVER_VERSION,
        "engine": "rust",
    }))
}

async fn anonymize(
    State(state): State<Arc<AppState>>,
    Json(body): Json<AnonymizeBody>,
) -> Result<Json<Value>, ApiError> {
    check_length(&body.text, state.max_text_chars)?;
    if body.use_llm || body.use_ner {
        return Err(bad_request(
            "anonymizer-server is a zero-Python regex-only sidecar; use_llm and use_ner are not supported.",
        ));
    }
    if !(0.0..=1.0).contains(&body.min_confidence) {
        return Err(bad_request("min_confidence must be between 0 and 1."));
    }

    let country_refs: Option<Vec<&str>> = body
        .countries
        .as_ref()
        .map(|c| c.iter().map(String::as_str).collect());
    let opt_in = parse_opt_in(body.opt_in.as_deref());

    let collected = extract(&body.text, country_refs.as_deref(), &opt_in)
        .map_err(|e| bad_request(e.to_string()))?;

    // Type-priority dedup matching pdf_anonymizer_core.core.finalize_entities.
    let mut best: BTreeMap<String, Entity> = BTreeMap::new();
    for ent in collected {
        best.entry(ent.text.clone())
            .and_modify(|existing| {
                let p_new = type_priority(&ent.entity_type);
                let p_old = type_priority(&existing.entity_type);
                if p_new > p_old || (p_new == p_old && ent.score > existing.score) {
                    *existing = ent.clone();
                }
            })
            .or_insert(ent);
    }

    let mut entities: Vec<Entity> = best.into_values().collect();

    if let Some(ref allowed) = body.anonymized_entities {
        let allowed_refs: Vec<&str> = allowed.iter().map(String::as_str).collect();
        entities.retain(|e| type_matches_filter(&e.entity_type, &allowed_refs));
    }

    if body.min_confidence > 0.0 {
        entities.retain(|e| e.score >= body.min_confidence);
    }

    if let Some(ref deny) = body.deny_list {
        let existing_lower: HashSet<String> =
            entities.iter().map(|e| e.text.to_lowercase()).collect();
        let deny_refs: Vec<&str> = deny.iter().map(String::as_str).collect();
        for found in find_deny_list_hits(&body.text, &existing_lower, &deny_refs) {
            entities.push(Entity {
                base_form: found.clone(),
                text: found,
                entity_type: "CUSTOM".to_string(),
                start: 0,
                end: 0,
                score: 1.0,
                source: "deny-list".to_string(),
            });
        }
    }

    if let Some(ref keep) = body.keep_list {
        let skip: HashSet<String> = keep
            .iter()
            .filter(|s| !s.is_empty())
            .map(|s| s.to_lowercase())
            .collect();
        entities.retain(|e| {
            !skip.contains(&e.text.to_lowercase()) && !skip.contains(&e.base_form.to_lowercase())
        });
    }

    // Build mapping (original -> written) honoring seed_mapping and operators.
    let mut mapping: BTreeMap<String, String> = BTreeMap::new();
    let mut counts: HashMap<String, usize> = HashMap::new();
    if let Some(ref seed) = body.seed_mapping {
        for (orig, written) in seed {
            mapping.insert(orig.clone(), written.clone());
            if let Some((prefix, num_str)) = written.rsplit_once('_') {
                if let Ok(n) = num_str.parse::<usize>() {
                    let entry = counts.entry(prefix.to_string()).or_insert(0);
                    if n > *entry {
                        *entry = n;
                    }
                }
            }
        }
    }

    let ops_upper: HashMap<String, String> = body
        .operators
        .as_ref()
        .map(|m| {
            m.iter()
                .map(|(k, v)| (k.trim().to_ascii_uppercase(), v.trim().to_ascii_lowercase()))
                .collect()
        })
        .unwrap_or_default();

    for ent in &entities {
        if mapping.contains_key(&ent.text) {
            continue;
        }
        let c = counts.entry(ent.entity_type.clone()).or_insert(0);
        *c += 1;
        let placeholder = format!("{}_{}", ent.entity_type, *c);

        let op = ops_upper
            .get(&ent.entity_type)
            .or_else(|| ops_upper.get(&parent_type(&ent.entity_type)))
            .map(String::as_str)
            .unwrap_or("replace");

        let written = match op {
            "replace" => placeholder,
            "mask" => mask_value(&ent.text),
            "encrypt" => {
                let secret = body.encrypt_secret.as_deref().unwrap_or("");
                encrypt_value(&ent.text, secret.as_bytes())
                    .map_err(|e| bad_request(e.to_string()))?
            }
            other => {
                return Err(bad_request(format!(
                    "Unsupported operator {other:?} in regex-only sidecar (use replace, mask, or encrypt)."
                )));
            }
        };
        mapping.insert(ent.text.clone(), written);
    }

    let anonymized_text = if entities.is_empty() {
        body.text.clone()
    } else {
        let ent_refs: Vec<&str> = entities.iter().map(|e| e.text.as_str()).collect();
        let map_refs: HashMap<&str, &str> = mapping
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        replace_entities(&body.text, &ent_refs, &map_refs)
    };

    let public_entities: Vec<PublicEntity> = entities
        .into_iter()
        .map(|e| PublicEntity {
            text: e.text,
            entity_type: e.entity_type,
            base_form: e.base_form,
            score: e.score,
            source: e.source,
        })
        .collect();

    Ok(Json(json!({
        "anonymized_text": anonymized_text,
        "mapping": mapping,
        "entities": public_entities,
    })))
}

async fn deanonymize(
    State(state): State<Arc<AppState>>,
    Json(body): Json<DeanonymizeBody>,
) -> Result<Json<Value>, ApiError> {
    check_length(&body.text, state.max_text_chars)?;
    let ph_to_orig = to_placeholder_to_original(&body.mapping);
    let map_refs: HashMap<&str, &str> = ph_to_orig
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let (mut restored, used) = restore_placeholders_in_text(&body.text, &map_refs);
    if let Some(ref secret) = body.encrypt_secret {
        restored = restore_encrypt_tokens(&restored, secret.as_bytes());
    }
    Ok(Json(json!({
        "text": restored,
        "restored_count": used.len(),
    })))
}

async fn verify(
    State(state): State<Arc<AppState>>,
    Json(body): Json<TextBody>,
) -> Result<Json<Value>, ApiError> {
    check_length(&body.text, state.max_text_chars)?;
    let country_refs: Option<Vec<&str>> = body
        .countries
        .as_ref()
        .map(|c| c.iter().map(String::as_str).collect());
    let opt_in = parse_opt_in(body.opt_in.as_deref());
    let raw_hits = extract(&body.text, country_refs.as_deref(), &opt_in)
        .map_err(|e| bad_request(e.to_string()))?;

    let mut seen: HashSet<(String, String)> = HashSet::new();
    let mut regex_hits: Vec<Value> = Vec::new();
    for hit in raw_hits {
        let trimmed = hit.text.trim();
        if trimmed.is_empty() || looks_like_placeholder(trimmed) {
            continue;
        }
        let key = (trimmed.to_string(), hit.entity_type.clone());
        if seen.insert(key) {
            regex_hits.push(json!({
                "text": hit.text,
                "type": hit.entity_type,
                "base_form": hit.base_form,
            }));
        }
    }
    let residual_count = regex_hits.len();
    Ok(Json(json!({
        "anonymized_file": Value::Null,
        "regex_hits": regex_hits,
        "llm_hits": [],
        "residual_count": residual_count,
        "rewritten": false,
    })))
}

async fn report(
    State(state): State<Arc<AppState>>,
    Json(body): Json<TextBody>,
) -> Result<Json<Value>, ApiError> {
    check_length(&body.text, state.max_text_chars)?;
    let risk = assess_linkage_risk(&body.text);
    Ok(Json(
        serde_json::to_value(risk).unwrap_or_else(|_| json!({})),
    ))
}

fn build_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/anonymize", post(anonymize))
        .route("/deanonymize", post(deanonymize))
        .route("/verify", post(verify))
        .route("/report", post(report))
        .with_state(state)
}

#[tokio::main]
async fn main() {
    let args = Args::parse();
    let state = Arc::new(AppState {
        max_text_chars: args.max_text_chars,
    });
    let app = build_router(state);
    let addr: SocketAddr = format!("{}:{}", args.host, args.port)
        .parse()
        .expect("invalid --host / --port");
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("failed to bind TCP listener");
    eprintln!("anonymizer-server {SERVER_VERSION} listening on http://{addr}");
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .expect("server error");
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    async fn call_json(
        app: &Router,
        method: &str,
        uri: &str,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let req = match body {
            Some(v) => Request::builder()
                .method(method)
                .uri(uri)
                .header("content-type", "application/json")
                .body(Body::from(v.to_string()))
                .unwrap(),
            None => Request::builder()
                .method(method)
                .uri(uri)
                .body(Body::empty())
                .unwrap(),
        };
        let resp = app.clone().oneshot(req).await.unwrap();
        let status = resp.status();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let json: Value = serde_json::from_slice(&bytes).unwrap();
        (status, json)
    }

    #[tokio::test]
    async fn test_all_routes_match_api_contract() {
        let app = build_router(Arc::new(AppState {
            max_text_chars: 10_000,
        }));

        // GET /health
        let (st, body) = call_json(&app, "GET", "/health", None).await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(body["status"], "ok");

        // POST /anonymize (IBAN + IBAN_LIKE)
        let (st, masked) = call_json(
            &app,
            "POST",
            "/anonymize",
            Some(json!({
                "text": "Pay DE89370400440532013000 or GB00WEST12345698765432.",
                "use_llm": false
            })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(masked["mapping"]["DE89370400440532013000"], "IBAN_1");
        assert_eq!(masked["mapping"]["GB00WEST12345698765432"], "IBAN_LIKE_1");

        // POST /deanonymize round-trip
        let (st, restored) = call_json(
            &app,
            "POST",
            "/deanonymize",
            Some(json!({
                "text": masked["anonymized_text"],
                "mapping": masked["mapping"],
            })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(
            restored["text"],
            "Pay DE89370400440532013000 or GB00WEST12345698765432."
        );
        assert!(restored["restored_count"].as_u64().unwrap() >= 2);

        // POST /verify
        let (st, ver) = call_json(
            &app,
            "POST",
            "/verify",
            Some(json!({ "text": "still visible: ada@example.com and EMAIL_1" })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(ver["residual_count"], 1);
        assert_eq!(ver["rewritten"], false);

        // POST /report
        let (st, rep) = call_json(
            &app,
            "POST",
            "/report",
            Some(json!({ "text": "PERSON_1 met ORGANIZATION_1 in LOCATION_1." })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(rep["overall"], "high");

        // Oversized text -> 400
        let (st, _) = call_json(
            &app,
            "POST",
            "/anonymize",
            Some(json!({ "text": "x".repeat(10_001) })),
        )
        .await;
        assert_eq!(st, StatusCode::BAD_REQUEST);
    }
}
