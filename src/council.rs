//! Parallel council over every ready seat, with receipts that never overwrite.

use crate::catalog;
use crate::date;
use crate::envfile;
use crate::seats::{self, Seat};
use crate::state;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

/// Token cap per seat answer.
pub const MAX_TOKENS: u32 = 400;
/// How many free model ids one seat may try before giving up.
pub const MAX_ATTEMPTS: usize = 3;
const MAX_ANSWER_CHARS: usize = 8_000;
const MAX_CONTEXT_CHARS: usize = 120_000;

/// One seat's outcome.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReceiptItem {
    pub seat: String,
    pub provider: String,
    pub model: String,
    pub ok: bool,
    pub status: Option<u16>,
    pub ms: u64,
    pub answer: Option<String>,
    pub error: Option<String>,
    /// Free model ids tried for this seat, in order (fallback on rate limits / missing models).
    #[serde(default)]
    pub tried: Vec<String>,
}

/// The saved record of one council run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Receipt {
    pub schema: u32,
    pub timestamp_utc: String,
    pub unix: u64,
    pub question: String,
    pub context_chars: usize,
    pub seats_total: usize,
    pub answered: usize,
    pub single_model: bool,
    pub results: Vec<ReceiptItem>,
}

fn clip_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(max).collect::<String>())
    }
}

/// Remove a key value from any text before it is stored or printed.
pub fn redact(text: &str, key: Option<&str>) -> String {
    match key {
        Some(k) if !k.is_empty() => text.replace(k, "[redacted]"),
        _ => text.to_string(),
    }
}

fn content_text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !s.trim().is_empty() => Some(s.clone()),
        Value::Array(parts) => {
            let joined: String =
                parts.iter().filter_map(|p| p.get("text").and_then(|t| t.as_str())).collect::<Vec<_>>().join("");
            if joined.trim().is_empty() {
                None
            } else {
                Some(joined)
            }
        }
        _ => None,
    }
}

/// Extract the answer text from an OpenAI-compatible chat completion body.
/// Falls back to a reasoning trace when the model spent the whole token budget thinking.
pub fn extract_answer(body: &str) -> Result<String, String> {
    let root: Value = serde_json::from_str(body).map_err(|_| "response was not JSON".to_string())?;
    if let Some(err) = root.get("error").and_then(|e| e.get("message")).and_then(|m| m.as_str()) {
        return Err(format!("provider error: {}", clip_chars(err, 300)));
    }
    let msg = root
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("message"))
        .ok_or_else(|| "response has no choices[0].message".to_string())?;
    if let Some(text) = msg.get("content").and_then(content_text) {
        return Ok(clip_chars(&text, MAX_ANSWER_CHARS));
    }
    let reasoning = msg
        .get("reasoning_content")
        .and_then(|v| v.as_str())
        .or_else(|| msg.get("reasoning").and_then(|v| v.as_str()))
        .filter(|s| !s.trim().is_empty());
    match reasoning {
        Some(r) => Ok(format!(
            "[reasoning trace: no final content within max_tokens {MAX_TOKENS}] {}",
            clip_chars(r, MAX_ANSWER_CHARS)
        )),
        None => Err("empty response (no content)".to_string()),
    }
}

fn error_excerpt(body: &str) -> String {
    if let Ok(v) = serde_json::from_str::<Value>(body) {
        for path in [["error", "message"], ["message", ""]] {
            let mut cur = &v;
            for p in path {
                if p.is_empty() {
                    continue;
                }
                match cur.get(p) {
                    Some(next) => cur = next,
                    None => {
                        cur = &Value::Null;
                        break;
                    }
                }
            }
            if let Some(s) = cur.as_str() {
                return clip_chars(s, 300);
            }
        }
    }
    let flat: String = body.split_whitespace().take(40).collect::<Vec<_>>().join(" ");
    if flat.is_empty() {
        "empty error body".to_string()
    } else {
        clip_chars(&flat, 300)
    }
}

fn failed(seat: &Seat, model: &str, ms: u64, status: Option<u16>, error: String) -> ReceiptItem {
    ReceiptItem {
        seat: seat.provider.clone(),
        provider: seat.name.clone(),
        model: model.to_string(),
        ok: false,
        status,
        ms,
        answer: None,
        error: Some(error),
        tried: Vec::new(),
    }
}

/// One HTTP attempt against one model.
fn ask_once(seat: &Seat, model: &str, prompt: &str, key: Option<&str>, timeout: Duration) -> ReceiptItem {
    let start = Instant::now();
    let url = format!("{}/chat/completions", seat.base_url.trim_end_matches('/'));
    let body = json!({
        "model": model,
        "messages": [{"role": "user", "content": prompt}],
        "max_tokens": MAX_TOKENS
    });
    let mut req = ureq::post(&url)
        .set("Content-Type", "application/json")
        .set("User-Agent", crate::model::USER_AGENT)
        .timeout(timeout);
    if let Some(k) = key {
        req = req.set("Authorization", &format!("Bearer {k}"));
    }
    let result = req.send_json(body);
    let ms = start.elapsed().as_millis() as u64;
    match result {
        Ok(resp) => {
            let status = resp.status();
            match resp.into_string() {
                Ok(text) => match extract_answer(&text) {
                    Ok(answer) => ReceiptItem {
                        seat: seat.provider.clone(),
                        provider: seat.name.clone(),
                        model: model.to_string(),
                        ok: true,
                        status: Some(status),
                        ms,
                        answer: Some(redact(&answer, key)),
                        error: None,
                        tried: Vec::new(),
                    },
                    Err(e) => failed(seat, model, ms, Some(status), redact(&e, key)),
                },
                Err(e) => failed(seat, model, ms, Some(status), redact(&format!("reading response: {e}"), key)),
            }
        }
        Err(ureq::Error::Status(code, resp)) => {
            let text = resp.into_string().unwrap_or_default();
            let msg = format!("HTTP {code}: {}", error_excerpt(&text));
            failed(seat, model, ms, Some(code), redact(&msg, key))
        }
        Err(e) => failed(seat, model, ms, None, redact(&format!("request failed: {e}"), key)),
    }
}

/// Whether a failed attempt is worth retrying on the seat's next free model.
/// Auth/billing failures (401/402/403) are final; rate limits, missing models, server errors,
/// transport errors and empty answers move on to the next model.
fn retryable(item: &ReceiptItem) -> bool {
    if item.ok {
        return false;
    }
    match item.status {
        Some(401) | Some(402) | Some(403) => false,
        Some(code) if code >= 500 => true,
        Some(200) | Some(400) | Some(404) | Some(408) | Some(429) => true,
        None => true,
        Some(_) => false,
    }
}

/// Ask one seat, falling back to the next free model id on retryable failures.
/// The whole seat is bounded by `timeout_secs`.
fn ask(seat: &Seat, models: &[String], prompt: &str, key: Option<&str>, timeout_secs: u64) -> ReceiptItem {
    let start = Instant::now();
    let deadline = start + Duration::from_secs(timeout_secs.max(1));
    let mut tried: Vec<String> = Vec::new();
    let mut last: Option<ReceiptItem> = None;

    for model in models.iter().take(MAX_ATTEMPTS) {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if last.is_some() && remaining < Duration::from_millis(250) {
            break;
        }
        tried.push(model.clone());
        let item = ask_once(seat, model, prompt, key, remaining.max(Duration::from_millis(500)));
        let stop = !retryable(&item);
        last = Some(item);
        if stop {
            break;
        }
    }

    let mut item = last.unwrap_or_else(|| failed(seat, "", 0, None, "no model id to try".into()));
    item.ms = start.elapsed().as_millis() as u64;
    item.tried = tried;
    item
}

/// Save a receipt under a fresh timestamped file name. Never overwrites.
pub fn save_receipt(receipt: &Receipt) -> io::Result<PathBuf> {
    let dir = state::receipts_dir();
    fs::create_dir_all(&dir)?;
    let base = date::utc_stamp(receipt.unix);
    let json = serde_json::to_string_pretty(receipt).map_err(io::Error::other)?;
    for attempt in 0..1000u32 {
        let name = if attempt == 0 { format!("{base}.json") } else { format!("{base}-{attempt}.json") };
        let path = dir.join(name);
        match fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut f) => {
                f.write_all(format!("{json}\n").as_bytes())?;
                f.sync_all().ok();
                return Ok(path);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::other("could not find a free receipt file name"))
}

/// First sentence-ish of an answer, for the deterministic synthesis.
fn opening_sentence(answer: &str) -> String {
    let trimmed = answer.trim().trim_start_matches('[');
    let cut = trimmed.find(['\n', '.', '!', '?']).unwrap_or(trimmed.len());
    let mut s = trimmed[..cut].trim().to_string();
    if s.is_empty() {
        s = clip_chars(trimmed, 160);
    }
    clip_chars(&s, 160)
}

/// Build the deterministic synthesis lines (no model call, no invented agreement).
pub fn synthesis(results: &[ReceiptItem]) -> Vec<String> {
    let answered: Vec<&ReceiptItem> = results.iter().filter(|r| r.ok).collect();
    let mut lines = vec![format!(
        "SYNTHESIS (deterministic — opening sentence of each answer, not a model judgement): {} of {} seats answered",
        answered.len(),
        results.len()
    )];
    let mut openings: Vec<(String, String)> = Vec::new();
    for r in &answered {
        let op = opening_sentence(r.answer.as_deref().unwrap_or(""));
        lines.push(format!("- {} ({}): \"{}\"", r.seat, r.model, op));
        openings.push((r.seat.clone(), op.to_lowercase()));
    }
    let mut duplicate_pairs = 0;
    for i in 0..openings.len() {
        for j in (i + 1)..openings.len() {
            if !openings[i].1.is_empty() && openings[i].1 == openings[j].1 {
                duplicate_pairs += 1;
                lines.push(format!(
                    "- literal match: {} and {} opened with the same sentence",
                    openings[i].0, openings[j].0
                ));
            }
        }
    }
    if duplicate_pairs == 0 {
        lines.push(
            "- No two seats opened with the same sentence. Agreement is not asserted; read the answers above."
                .to_string(),
        );
    }
    lines
}

/// Run the council and print answers + receipt summary. Returns the process exit code.
pub fn run(question: &str, context_file: Option<&str>, max_seats: Option<usize>, timeout_secs: u64) -> i32 {
    let context = match context_file {
        Some(path) => match fs::read_to_string(path) {
            Ok(text) => {
                if text.chars().count() > MAX_CONTEXT_CHARS {
                    format!(
                        "{}\n[context truncated to {MAX_CONTEXT_CHARS} characters]",
                        text.chars().take(MAX_CONTEXT_CHARS).collect::<String>()
                    )
                } else {
                    text
                }
            }
            Err(e) => {
                eprintln!("cannot read context file {path}: {e}");
                return 2;
            }
        },
        None => String::new(),
    };
    let context_chars = context.chars().count();
    let prompt = if context.is_empty() { question.to_string() } else { format!("{question}\n\nContext:\n{context}") };

    let st = state::load_state();
    let providers = catalog::providers(&st.openrouter_models);
    let all_seats = seats::resolve(&providers);
    let mut picked: Vec<Seat> = all_seats.into_iter().filter(|s| s.ready && !s.models.is_empty()).collect();
    if let Some(n) = max_seats {
        picked.truncate(n);
    }
    if picked.is_empty() {
        eprintln!(
            "No ready seats with a free model id. Run `free-council refresh`, add a key with `free-council serve` or ~/.hermes/.env, then `free-council seats list`."
        );
        return 2;
    }

    let jobs: Vec<(Seat, Option<String>)> = picked
        .into_iter()
        .map(|seat| {
            let key = if seat.needs_key { envfile::lookup_var(&seat.env_var).map(|h| h.value) } else { None };
            (seat, key)
        })
        .collect();

    let results: Vec<ReceiptItem> = thread::scope(|scope| {
        let handles: Vec<(usize, thread::ScopedJoinHandle<'_, ReceiptItem>)> = jobs
            .iter()
            .enumerate()
            .map(|(i, (seat, key))| {
                let models = seat.models.clone();
                let prompt = &prompt;
                let handle = scope.spawn(move || ask(seat, &models, prompt, key.as_deref(), timeout_secs));
                (i, handle)
            })
            .collect();
        handles
            .into_iter()
            .map(|(i, handle)| match handle.join() {
                Ok(item) => item,
                Err(_) => failed(
                    &jobs[i].0,
                    jobs[i].0.models.first().map(String::as_str).unwrap_or(""),
                    0,
                    None,
                    "seat thread panicked".into(),
                ),
            })
            .collect()
    });

    let unix = date::now_unix();
    let answered = results.iter().filter(|r| r.ok).count();
    let single_model = answered < 2;
    let receipt = Receipt {
        schema: 1,
        timestamp_utc: date::utc_stamp(unix),
        unix,
        question: question.to_string(),
        context_chars,
        seats_total: results.len(),
        answered,
        single_model,
        results,
    };

    println!("Free Council — {} — {} seats, {} answered", receipt.timestamp_utc, receipt.seats_total, answered);
    for (i, r) in receipt.results.iter().enumerate() {
        let status = r.status.map(|c| format!("HTTP {c}")).unwrap_or_else(|| "no status".to_string());
        println!("\n[{}/{}] {} · {} · {} · {} ms", i + 1, receipt.seats_total, r.seat, r.model, status, r.ms);
        match (&r.answer, &r.error) {
            (Some(a), _) => println!("  {}", clip_chars(&a.replace('\n', " "), 600)),
            (None, Some(e)) => println!("  ERROR: {e}"),
            (None, None) => println!("  ERROR: no answer and no error recorded"),
        }
    }

    println!();
    if single_model {
        let why = if answered == 0 {
            "0 seats answered — there is no model answer, and nothing here is a consensus."
        } else {
            "Only 1 seat answered — this is ONE model's answer, not a consensus."
        };
        println!("============================================================");
        println!("SINGLE-MODEL");
        println!("{why}");
        println!("============================================================");
    } else {
        for line in synthesis(&receipt.results) {
            println!("{line}");
        }
        println!("Full answers: receipt below. Agreement is not implied.");
    }

    match save_receipt(&receipt) {
        Ok(path) => println!("Receipt: {}", path.display()),
        Err(e) => {
            eprintln!("error: could not save receipt: {e}");
            return 1;
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_content_and_reasoning_fallback() {
        let body = r#"{"choices":[{"message":{"role":"assistant","content":"Hello there"}}]}"#;
        assert_eq!(extract_answer(body).unwrap(), "Hello there");

        let reasoning =
            r#"{"choices":[{"message":{"role":"assistant","content":null,"reasoning":"Thinking about hi"}}]}"#;
        let out = extract_answer(reasoning).unwrap();
        assert!(out.starts_with("[reasoning trace"));
        assert!(out.contains("Thinking about hi"));

        let empty = r#"{"choices":[{"message":{"role":"assistant","content":null}}]}"#;
        assert!(extract_answer(empty).is_err());
        let error = r#"{"error":{"message":"model not found"}}"#;
        assert!(extract_answer(error).unwrap_err().contains("model not found"));
        assert!(extract_answer("not json").is_err());
    }

    #[test]
    fn extracts_array_content_parts() {
        let body = r#"{"choices":[{"message":{"content":[{"type":"text","text":"A"},{"type":"text","text":"B"}]}}]}"#;
        assert_eq!(extract_answer(body).unwrap(), "AB");
    }

    #[test]
    fn redacts_keys_in_text() {
        let text = "auth failed for sk-secret-123456";
        assert_eq!(redact(text, Some("sk-secret-123456")), "auth failed for [redacted]");
        assert_eq!(redact(text, None), text);
    }

    #[test]
    fn error_excerpt_reads_nested_message() {
        let body = r#"{"error":{"message":"temporarily rate-limited upstream","code":429}}"#;
        let out = error_excerpt(body);
        assert!(out.contains("temporarily rate-limited"));
        assert!(out.contains("temporarily rate-limited"));
    }

    #[test]
    fn synthesis_reports_literal_matches_only() {
        let mk = |seat: &str, ans: &str| ReceiptItem {
            seat: seat.into(),
            provider: seat.into(),
            model: "m".into(),
            ok: true,
            status: Some(200),
            ms: 1,
            answer: Some(ans.into()),
            error: None,
            tried: vec![],
        };
        let results =
            vec![mk("a", "Hello there. More text."), mk("b", "Hello there! Different."), mk("c", "Something else.")];
        let lines = synthesis(&results);
        assert!(lines[0].contains("3 of 3 seats answered"));
        assert!(lines.iter().any(|l| l.contains("literal match: a and b")));
        let unique = vec![mk("a", "Alpha."), mk("b", "Beta.")];
        assert!(synthesis(&unique).iter().any(|l| l.contains("No two seats opened with the same sentence")));
    }

    #[test]
    fn retry_policy_skips_only_transient_failures() {
        let mk = |status: Option<u16>, ok: bool| ReceiptItem {
            seat: "s".into(),
            provider: "p".into(),
            model: "m".into(),
            ok,
            status,
            ms: 0,
            answer: None,
            error: None,
            tried: vec![],
        };
        assert!(retryable(&mk(Some(429), false)));
        assert!(retryable(&mk(Some(500), false)));
        assert!(retryable(&mk(Some(404), false)));
        assert!(retryable(&mk(Some(200), false)));
        assert!(retryable(&mk(None, false)));
        assert!(!retryable(&mk(Some(402), false)));
        assert!(!retryable(&mk(Some(401), false)));
        assert!(!retryable(&mk(Some(403), false)));
        assert!(!retryable(&mk(Some(200), true)));
    }

    #[test]
    fn opening_sentence_is_deterministic() {
        assert_eq!(opening_sentence("Hi all. Second sentence."), "Hi all");
        assert_eq!(opening_sentence("  First line\nsecond line"), "First line");
        assert_eq!(opening_sentence("[reasoning trace] we need five words. ok"), "reasoning trace] we need five words");
    }
}
