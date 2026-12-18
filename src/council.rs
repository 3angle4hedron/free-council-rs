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
const CHAIR_ANSWER_CAP: usize = 4_000;
const CHAIR_TOTAL_CAP: usize = 12_000;

fn est_tokens(chars: usize) -> u64 {
    (chars as u64).div_ceil(4)
}

fn cap_chars(s: &str, max: usize) -> String {
    let n = s.chars().count();
    if n <= max {
        s.to_string()
    } else if max <= 3 {
        s.chars().take(max).collect()
    } else {
        format!("{}...", s.chars().take(max - 3).collect::<String>())
    }
}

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
    #[serde(default)]
    pub until_done: bool,
    #[serde(default)]
    pub stopped_reason: String,
    #[serde(default)]
    pub final_answer: Option<String>,
    #[serde(default)]
    pub rounds: Vec<RoundRecord>,
    #[serde(default)]
    pub totals: Option<Totals>,
}

/// Per-round metrics (ms + estimated tokens chars/4).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Totals {
    pub ms: u64,
    pub est_tokens: u64,
    pub est_tokens_in: u64,
    pub est_tokens_out: u64,
    pub calls: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoundSelected {
    pub seat: String,
    pub provider: String,
    pub model: String,
    pub ok: bool,
    pub ms: u64,
    pub est_tokens_in: u64,
    pub est_tokens_out: u64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct NextTask {
    pub seat: String,
    pub task: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ChairRecord {
    pub seat: String,
    pub provider: String,
    pub model: String,
    pub ok: bool,
    pub ms: u64,
    pub verdict: Option<String>,
    pub gaps: Vec<String>,
    pub next: Vec<NextTask>,
    pub stopped_reason: Option<String>,
    pub est_tokens_in: u64,
    pub est_tokens_out: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RoundRecord {
    pub round: usize,
    pub selected: Vec<RoundSelected>,
    #[serde(default)]
    pub peer_asks: Vec<Value>,
    pub chair: ChairRecord,
    pub totals: Totals,
}

/// Options for one council run.
#[derive(Debug, Clone)]
pub struct CouncilOpts {
    pub question: String,
    pub context_file: Option<String>,
    pub max_seats: Option<usize>,
    pub timeout_secs: u64,
    pub json: bool,
    pub until_done: bool,
    pub done: String,
    pub max_rounds: usize,
    pub budget_tokens: u64,
    pub digest_chars: usize,
    pub max_seconds: u64,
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

// ------------------------------------------------------------------ verdict parsing and brief

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedVerdict {
    pub verdict: Option<String>,
    pub gaps: Vec<String>,
    pub next: Vec<NextTask>,
    pub final_answer: String,
}

fn strip_bullet(line: &str) -> String {
    let t = line.trim();
    let t = t.trim_start_matches(['-', '*', '•', '+', ' ']);
    let digits: String = t.chars().take_while(|c| c.is_ascii_digit()).collect();
    if !digits.is_empty() {
        let rest = &t[digits.len()..];
        if let Some(r) = rest.strip_prefix('.').or_else(|| rest.strip_prefix(')')) {
            return r.trim().to_string();
        }
    }
    t.trim().to_string()
}

fn is_none_marker(s: &str) -> bool {
    matches!(s.trim().trim_end_matches('.').to_ascii_lowercase().as_str(), "none" | "n/a" | "na" | "(none)")
}

fn parse_next_entry(raw: &str) -> Option<NextTask> {
    let cleaned = strip_bullet(raw);
    if cleaned.is_empty() || is_none_marker(&cleaned) {
        return None;
    }
    let (seat, task) = if let Some((left, right)) = cleaned.split_once(':') {
        (left.trim().trim_matches('`').trim(), right.trim().to_string())
    } else {
        let mut parts = cleaned.splitn(2, |c: char| c.is_whitespace() || c == '-');
        let first = parts.next().unwrap_or("").trim();
        (first, parts.next().unwrap_or("").trim_start_matches(['-', ':', ' ']).trim().to_string())
    };
    if seat.is_empty() || seat.chars().any(char::is_whitespace) || task.is_empty() {
        return None;
    }
    Some(NextTask { seat: seat.to_string(), task })
}

pub fn parse_verdict(answer: &str) -> ParsedVerdict {
    let lines: Vec<&str> = answer.lines().collect();
    let mut verdict_idx = None;
    let mut verdict = None;
    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim().trim_start_matches(['#', '*', ' ', '-']);
        if trimmed.len() < 8 || !trimmed[..8].eq_ignore_ascii_case("VERDICT:") {
            continue;
        }
        let rest = trimmed[8..].trim().trim_start_matches('*').trim();
        let word =
            rest.split(|c: char| !c.is_ascii_alphanumeric()).find(|w| !w.is_empty()).unwrap_or("").to_ascii_uppercase();
        verdict = match word.as_str() {
            "DONE" => Some("done".to_string()),
            "CONTINUE" => Some("continue".to_string()),
            _ => None,
        };
        verdict_idx = Some(i);
        break;
    }
    let Some(vi) = verdict_idx else {
        return ParsedVerdict { final_answer: answer.trim().to_string(), ..Default::default() };
    };
    let final_answer = lines[..vi].join("\n").trim().to_string();
    let final_answer = if final_answer.is_empty() { answer.trim().to_string() } else { final_answer };
    let mut gaps: Vec<String> = Vec::new();
    let mut next: Vec<NextTask> = Vec::new();
    let mut section: Option<&str> = None;
    for line in lines.iter().skip(vi + 1) {
        let trimmed = line.trim();
        let upper = trimmed.trim_start_matches(['#', '*', ' ', '-']).to_ascii_uppercase();
        if upper.starts_with("GAPS:") {
            section = Some("gaps");
            let rest = trimmed.trim_start_matches(['#', '*', ' ', '-']).trim_start_matches("GAPS:").trim();
            let rest = rest.trim_start_matches(['*', ' ']).trim();
            if !rest.is_empty() && !is_none_marker(rest) {
                for part in rest.split(';') {
                    let p_part = part.trim();
                    if !p_part.is_empty() && !is_none_marker(p_part) {
                        gaps.push(p_part.trim_start_matches(['-', '*', '•', ' ']).trim().to_string());
                    }
                }
            }
            continue;
        }
        if upper.starts_with("NEXT:") {
            section = Some("next");
            let rest = trimmed.trim_start_matches(['#', '*', ' ', '-']).trim_start_matches("NEXT:").trim();
            let rest = rest.trim_start_matches(['*', ' ']).trim();
            if !rest.is_empty() && !is_none_marker(rest) {
                for part in rest.split(';') {
                    if let Some(nt) = parse_next_entry(part) {
                        next.push(nt);
                    }
                }
            }
            continue;
        }
        if trimmed.is_empty() {
            continue;
        }
        match section {
            Some("gaps") => {
                let item = strip_bullet(trimmed);
                if !item.is_empty() && !is_none_marker(&item) {
                    gaps.push(item);
                }
            }
            Some("next") => {
                if let Some(nt) = parse_next_entry(trimmed) {
                    next.push(nt);
                }
            }
            _ => {}
        }
    }
    ParsedVerdict { verdict, gaps, next, final_answer }
}

fn build_brief(
    question: &str,
    criteria: &str,
    context: &str,
    digest: &str,
    seats: &[String],
    max_chars: usize,
) -> String {
    let max_chars = max_chars.max(32);
    let criteria_text = if criteria.trim().is_empty() {
        "(not specified; the chair decides DONE or CONTINUE)".to_string()
    } else {
        criteria.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let seat_text = if seats.is_empty() { "(none)".to_string() } else { seats.join(", ") };
    let head = format!(
        "GOAL: {}\nACCEPTANCE: {}\nSEATS: {}\nPRIOR FINDINGS: ",
        question.split_whitespace().collect::<Vec<_>>().join(" "),
        criteria_text,
        seat_text
    );
    let mut body = if digest.trim().is_empty() { "(none yet)".to_string() } else { digest.trim().to_string() };
    if !context.trim().is_empty() {
        body.push_str("\nCONTEXT: ");
        body.push_str(context.trim());
    }
    let head_chars = head.chars().count();
    if head_chars >= max_chars {
        return cap_chars(&format!("{head}{body}"), max_chars);
    }
    let remaining = max_chars - head_chars;
    cap_chars(&format!("{head}{}", cap_chars(&body, remaining)), max_chars)
}

fn build_chair_prompt(
    question: &str,
    criteria: &str,
    selected: &[ReceiptItem],
    round: usize,
    rounds_limit: usize,
) -> String {
    let mut s = String::new();
    s.push_str(&format!(
        "You are the chair of a free-model council. ROUND {round}/{rounds_limit}.\nSynthesize the answers into the single best answer. Credit the seat that supplied each key point. If answers disagree, say so plainly and do NOT claim consensus. Do not invent facts no answer supports. Answers are capped digests.\n\n"
    ));
    let crit =
        if criteria.trim().is_empty() { "(not specified; judge completeness yourself)" } else { criteria.trim() };
    s.push_str(&format!("GOAL: {question}\nACCEPTANCE CRITERIA: {crit}\nROUND: {round}\n\n"));
    let mut sent = 0usize;
    for r in selected.iter().filter(|r| r.ok) {
        let remaining = CHAIR_TOTAL_CAP.saturating_sub(sent);
        let body = if remaining == 0 {
            "(omitted: chair answer cap reached)".to_string()
        } else {
            let clipped = clip_chars(r.answer.as_deref().unwrap_or(""), CHAIR_ANSWER_CAP.min(remaining));
            sent += clipped.chars().count();
            clipped
        };
        s.push_str(&format!("=== SEAT {} (model {}) ===\n{}\n\n", r.seat, r.model, body));
    }
    s.push_str("Reply with the final answer, then EXACTLY this strict final section and nothing after it:\nVERDICT: DONE|CONTINUE\nGAPS:\n- <missing point, or none>\nNEXT:\n- <seat>: <what that seat must answer>\n");
    s.push_str("Say VERDICT: DONE only when the final answer fully meets the acceptance criteria; otherwise VERDICT: CONTINUE. Use only seat provider names from SEATS in NEXT. If DONE, write GAPS: none and NEXT: none.\n");
    s
}

fn deadline_secs(deadline: Instant) -> Option<u64> {
    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining < Duration::from_secs(1) {
        None
    } else {
        Some(remaining.as_secs())
    }
}

fn run_round(
    jobs: &[(Seat, Option<String>)],
    indices: &[usize],
    prompts: &[String],
    timeout_secs: u64,
    deadline: Instant,
) -> Vec<ReceiptItem> {
    let Some(rem) = deadline_secs(deadline) else {
        return indices
            .iter()
            .map(|&i| {
                let seat = &jobs[i].0;
                failed(
                    seat,
                    seat.models.first().map(String::as_str).unwrap_or(""),
                    0,
                    None,
                    "overall time cap reached".into(),
                )
            })
            .collect();
    };
    let t = timeout_secs.min(rem);
    thread::scope(|scope| {
        let handles: Vec<_> = indices
            .iter()
            .enumerate()
            .map(|(k, &i)| {
                let seat = &jobs[i].0;
                let key = jobs[i].1.as_deref();
                let models = seat.models.clone();
                let prompt = &prompts[k];
                scope.spawn(move || ask(seat, &models, prompt, key, t))
            })
            .collect();
        handles
            .into_iter()
            .zip(indices.iter())
            .map(|(h, &i)| match h.join() {
                Ok(item) => item,
                Err(_) => {
                    let seat = &jobs[i].0;
                    failed(
                        seat,
                        seat.models.first().map(String::as_str).unwrap_or(""),
                        0,
                        None,
                        "seat thread panicked".into(),
                    )
                }
            })
            .collect()
    })
}

fn select_next(
    jobs: &[(Seat, Option<String>)],
    selected_indices: &[usize],
    selected: &[ReceiptItem],
    next_tasks: &[NextTask],
    gaps: &[String],
) -> (Vec<usize>, Vec<(String, String)>) {
    let mut picked: Vec<usize> = Vec::new();
    let mut tasks: Vec<(String, String)> = Vec::new();
    for nt in next_tasks {
        if let Some((idx, _)) = jobs
            .iter()
            .enumerate()
            .find(|(_, (s, _))| s.provider.eq_ignore_ascii_case(&nt.seat) || s.name.eq_ignore_ascii_case(&nt.seat))
        {
            if !picked.contains(&idx) {
                picked.push(idx);
            }
            let key = jobs[idx].0.provider.to_ascii_lowercase();
            if let Some(existing) = tasks.iter_mut().find(|(k, _)| *k == key) {
                if !existing.1.contains(&nt.task) {
                    existing.1.push_str("; ");
                    existing.1.push_str(&nt.task);
                }
            } else {
                tasks.push((key, nt.task.clone()));
            }
        }
    }
    if picked.is_empty() {
        // NEXT named no usable seat: fall back to the ok seats of the previous round (max 2).
        for k in selected.iter().enumerate().filter(|(_, it)| it.ok).take(2).map(|(k, _)| k) {
            let idx = selected_indices[k];
            if !picked.contains(&idx) {
                picked.push(idx);
            }
        }
        if !picked.is_empty() && !gaps.is_empty() {
            let gap_task = gaps[0].clone();
            for idx in &picked {
                let key = jobs[*idx].0.provider.to_ascii_lowercase();
                if !tasks.iter().any(|(k, _)| *k == key) {
                    tasks.push((key, gap_task.clone()));
                }
            }
        }
    }
    (picked, tasks)
}

/// Run the council and print answers + receipt summary. Returns the process exit code.
pub fn run(opts: &CouncilOpts) -> i32 {
    let run_start = Instant::now();
    let question = opts.question.trim();
    let context = match opts.context_file.as_deref() {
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
    let plain_prompt =
        if context.is_empty() { question.to_string() } else { format!("{question}\n\nContext:\n{context}") };
    let criteria = opts.done.trim().to_string();
    let until_done = opts.until_done || !criteria.is_empty();
    let rounds_limit = if until_done { opts.max_rounds.max(1) } else { 1 };
    let digest_chars = opts.digest_chars;
    let max_seconds = opts.max_seconds.max(1);

    let st = state::load_state();
    let providers = catalog::providers(&st.openrouter_models);
    let all_seats = seats::resolve(&providers);
    let mut picked: Vec<Seat> = all_seats.into_iter().filter(|s| s.ready && !s.models.is_empty()).collect();
    if let Some(n) = opts.max_seats {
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
    let seat_names: Vec<String> = jobs.iter().map(|(s, _)| s.provider.clone()).collect();
    let deadline = run_start + Duration::from_secs(max_seconds);

    let mut rounds: Vec<RoundRecord> = Vec::new();
    let mut digest = String::new();
    let mut gaps_round = String::new();
    let mut round_tasks: Vec<(String, String)> = Vec::new();
    let mut selection: Vec<usize> = (0..jobs.len()).collect();
    let first_seats_total = selection.len();
    let mut last_items: Vec<ReceiptItem>;
    let mut running_tokens = 0u64;
    let mut final_answer_str = String::new();
    let mut round_no = 0usize;

    let stopped_reason: String = loop {
        round_no += 1;
        let round_start = Instant::now();
        let brief = if until_done {
            build_brief(
                question,
                &criteria,
                if round_no == 1 { &context } else { "" },
                &digest,
                &seat_names,
                digest_chars,
            )
        } else {
            String::new()
        };
        let prompts: Vec<String> = selection
            .iter()
            .map(|&idx| {
                if !until_done {
                    return plain_prompt.clone();
                }
                let seat = &jobs[idx].0;
                let task = round_tasks
                    .iter()
                    .find(|(k, _)| *k == seat.provider.to_ascii_lowercase())
                    .map(|(_, t)| t.as_str())
                    .unwrap_or("");
                let mut p = format!("COUNCIL ROUND {round_no}/{rounds_limit}\nSHARED BRIEF:\n{brief}\n");
                if round_no > 1 && !gaps_round.trim().is_empty() {
                    p.push_str(&format!("\nGAPS TO CLOSE:\n{}\n", cap_chars(&gaps_round, digest_chars)));
                }
                if round_no > 1 && !task.is_empty() {
                    p.push_str(&format!("\nYOUR TASK: {task}\n"));
                }
                p
            })
            .collect();
        let items = run_round(&jobs, &selection, &prompts, opts.timeout_secs, deadline);
        let mut round_selected: Vec<RoundSelected> = Vec::new();
        let mut est_in_sel = 0u64;
        let mut est_out_sel = 0u64;
        for (k, item) in items.iter().enumerate() {
            let est_in = est_tokens(prompts[k].chars().count());
            let est_out = if item.ok { est_tokens(item.answer.as_deref().unwrap_or("").chars().count()) } else { 0 };
            est_in_sel += est_in;
            est_out_sel += est_out;
            round_selected.push(RoundSelected {
                seat: item.seat.clone(),
                provider: item.provider.clone(),
                model: item.model.clone(),
                ok: item.ok,
                ms: item.ms,
                est_tokens_in: est_in,
                est_tokens_out: est_out,
                error: item.error.clone(),
            });
        }
        last_items = items;

        // Chair: first successful seat of this round, asked for synthesis + strict verdict.
        let mut chair = ChairRecord::default();
        let mut chair_attempted = false;
        let mut chair_est_in = 0u64;
        let mut chair_est_out = 0u64;
        let mut parsed = ParsedVerdict::default();
        if until_done {
            if let Some((k, _)) = last_items.iter().enumerate().find(|(_, it)| it.ok) {
                let idx = selection[k];
                let seat = &jobs[idx].0;
                let prompt = build_chair_prompt(question, &criteria, &last_items, round_no, rounds_limit);
                let est_in = est_tokens(prompt.chars().count());
                let item = match deadline_secs(deadline) {
                    None => failed(
                        seat,
                        seat.models.first().map(String::as_str).unwrap_or(""),
                        0,
                        None,
                        "overall time cap reached".into(),
                    ),
                    Some(rem) => {
                        chair_attempted = true;
                        ask(seat, &seat.models, &prompt, jobs[idx].1.as_deref(), opts.timeout_secs.min(rem))
                    }
                };
                if chair_attempted {
                    chair_est_in = est_in;
                }
                chair_est_out =
                    if item.ok { est_tokens(item.answer.as_deref().unwrap_or("").chars().count()) } else { 0 };
                if item.ok {
                    parsed = parse_verdict(item.answer.as_deref().unwrap_or(""));
                }
                chair = ChairRecord {
                    seat: seat.provider.clone(),
                    provider: seat.name.clone(),
                    model: item.model.clone(),
                    ok: item.ok,
                    ms: item.ms,
                    verdict: parsed.verdict.clone(),
                    gaps: parsed.gaps.clone(),
                    next: parsed.next.clone(),
                    stopped_reason: None,
                    est_tokens_in: chair_est_in,
                    est_tokens_out: chair_est_out,
                };
            }
        }

        let est_tokens_in = est_in_sel + chair_est_in;
        let est_tokens_out = est_out_sel + chair_est_out;
        let calls = selection.len() + usize::from(chair_attempted);
        let totals = Totals { ms: 0, est_tokens: est_tokens_in + est_tokens_out, est_tokens_in, est_tokens_out, calls };
        running_tokens += totals.est_tokens;

        let any_ok = last_items.iter().any(|r| r.ok);
        let mut next_indices: Vec<usize> = Vec::new();
        let mut next_tasks: Vec<(String, String)> = Vec::new();
        let mut this_stop: Option<&'static str> = None;
        if !until_done {
            this_stop = Some(if any_ok { "done" } else { "no_answer" });
        } else if chair.verdict.as_deref() == Some("done") {
            this_stop = Some("done");
        } else if deadline_secs(deadline).is_none() {
            this_stop = Some("timeout");
        } else if !any_ok || !chair.ok || chair.verdict.is_none() {
            this_stop = Some("no_answer");
        } else if round_no >= rounds_limit {
            this_stop = Some("max_rounds");
        } else if opts.budget_tokens > 0 && running_tokens >= opts.budget_tokens {
            this_stop = Some("budget");
        } else {
            let (picked, tasks) = select_next(&jobs, &selection, &last_items, &chair.next, &chair.gaps);
            if picked.is_empty() {
                this_stop = Some("no_answer");
            } else {
                next_indices = picked;
                next_tasks = tasks;
            }
        }
        chair.stopped_reason = this_stop.map(String::from);
        if until_done {
            final_answer_str = if !parsed.final_answer.is_empty() {
                parsed.final_answer.clone()
            } else {
                last_items.iter().find(|r| r.ok).and_then(|r| r.answer.clone()).unwrap_or_default()
            };
        }
        let round_wall = round_start.elapsed().as_millis() as u64;
        let round_totals = Totals { ms: round_wall, ..totals };
        let next_gaps = chair.gaps.iter().map(|g| format!("- {g}")).collect::<Vec<_>>().join("\n");
        rounds.push(RoundRecord {
            round: round_no,
            selected: round_selected,
            peer_asks: Vec::new(),
            chair,
            totals: round_totals,
        });
        if let Some(reason) = this_stop {
            break reason.to_string();
        }
        if let Some(last) = rounds.last() {
            let mut block = String::new();
            for r in last.selected.iter().filter(|r| r.ok) {
                let answer =
                    last_items.iter().find(|it| it.seat == r.seat).and_then(|it| it.answer.as_deref()).unwrap_or("");
                let flat = answer.split_whitespace().collect::<Vec<_>>().join(" ");
                block.push_str(&format!("\nR{} {}: {}", round_no, r.seat, clip_chars(&flat, 160)));
            }
            if !block.is_empty() {
                digest = cap_chars(format!("{}{}", digest.trim_end(), block).trim(), digest_chars);
            }
        }
        gaps_round = next_gaps;
        round_tasks = next_tasks;
        selection = next_indices;
    };

    let total_ms = run_start.elapsed().as_millis() as u64;
    let mut est_total = 0u64;
    let mut est_in = 0u64;
    let mut est_out = 0u64;
    let mut calls = 0usize;
    for r in &rounds {
        est_total += r.totals.est_tokens;
        est_in += r.totals.est_tokens_in;
        est_out += r.totals.est_tokens_out;
        calls += r.totals.calls;
    }
    let total_totals =
        Totals { ms: total_ms, est_tokens: est_total, est_tokens_in: est_in, est_tokens_out: est_out, calls };
    let unix = date::now_unix();
    let answered = last_items.iter().filter(|r| r.ok).count();
    let single_model = answered < 2;
    let receipt = Receipt {
        schema: 1,
        timestamp_utc: date::utc_stamp(unix),
        unix,
        question: question.to_string(),
        context_chars,
        seats_total: first_seats_total,
        answered,
        single_model,
        results: last_items.clone(),
        until_done,
        stopped_reason: stopped_reason.clone(),
        final_answer: if until_done && !final_answer_str.is_empty() { Some(final_answer_str.clone()) } else { None },
        rounds: rounds.clone(),
        totals: Some(total_totals.clone()),
    };

    let receipt_path = match save_receipt(&receipt) {
        Ok(path) => path,
        Err(e) => {
            eprintln!("error: could not save receipt: {e}");
            return 1;
        }
    };

    if opts.json {
        let mut value = serde_json::to_value(&receipt).unwrap_or_else(|_| json!({}));
        value["receipt_path"] = json!(receipt_path.display().to_string());
        value["metrics"] = json!({
            "rounds": rounds.len(),
            "ms": total_totals.ms,
            "est_tokens": total_totals.est_tokens,
            "est_tokens_in": total_totals.est_tokens_in,
            "est_tokens_out": total_totals.est_tokens_out,
            "calls": total_totals.calls,
            "stopped_reason": stopped_reason,
            "budget_tokens": opts.budget_tokens,
            "digest_chars": digest_chars,
        });
        println!("{}", serde_json::to_string_pretty(&value).unwrap_or_else(|_| "{}".to_string()));
        return 0;
    }

    if !until_done {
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
        println!(
            "metrics: rounds={} stopped={} wall_ms={} est_tokens={} (in={} out={}) calls={}",
            rounds.len(),
            stopped_reason,
            total_ms,
            est_total,
            est_in,
            est_out,
            calls
        );
        println!("Receipt: {}", receipt_path.display());
    } else {
        println!(
            "Free Council — {} — rounds {} (max {}), stopped={}, {} est tokens, {} ms",
            receipt.timestamp_utc,
            rounds.len(),
            rounds_limit,
            stopped_reason,
            est_total,
            total_ms
        );
        for rnd in &rounds {
            println!("\n--- ROUND {} of {} ---", rnd.round, rounds_limit);
            for r in &rnd.selected {
                let status = if r.ok { format!("ok {}ms", r.ms) } else { "failed".to_string() };
                println!("  {} · {} · {} · est_tokens={}", r.seat, r.model, status, r.est_tokens_in + r.est_tokens_out);
                if let Some(err) = &r.error {
                    println!("    ERROR: {err}");
                }
            }
            if rnd.chair.ok {
                let verdict = rnd.chair.verdict.as_deref().unwrap_or("none");
                println!(
                    "  CHAIR {} · {} · verdict={} gaps={} next={}",
                    rnd.chair.seat,
                    rnd.chair.model,
                    verdict,
                    rnd.chair.gaps.len(),
                    rnd.chair.next.len()
                );
            }
        }
        if let Some(ans) = &receipt.final_answer {
            println!("\nFINAL ANSWER (stopped={stopped_reason})\n{}", clip_chars(ans, 8000));
        }
        println!(
            "savings: {}",
            if until_done && stopped_reason == "done" { "short-circuited (verdict DONE)" } else { "stopped by cap" }
        );
        println!("Receipt: {}", receipt_path.display());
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

    #[test]
    fn verdict_gaps_and_next_are_parsed() {
        let p = parse_verdict(
            "Final synthesis.\n\nVERDICT: CONTINUE\nGAPS:\n- missing cost detail\nNEXT:\n- google-ai-studio: answer the cost detail\n",
        );
        assert_eq!(p.verdict.as_deref(), Some("continue"));
        assert_eq!(p.final_answer, "Final synthesis.");
        assert_eq!(p.gaps, vec!["missing cost detail"]);
        assert_eq!(p.next.len(), 1);
        assert_eq!(p.next[0].seat, "google-ai-studio");
        assert_eq!(p.next[0].task, "answer the cost detail");

        let done = parse_verdict("Answer.\nVERDICT: DONE\nGAPS: none\nNEXT: none\n");
        assert_eq!(done.verdict.as_deref(), Some("done"));
        assert_eq!(done.final_answer, "Answer.");
        assert!(done.gaps.is_empty() && done.next.is_empty());

        let none = parse_verdict("plain answer");
        assert_eq!(none.verdict, None);
        assert_eq!(none.final_answer, "plain answer");
    }

    #[test]
    fn brief_is_capped_and_carries_goal_criteria_seats_digest() {
        let seats = vec!["openrouter".to_string(), "google-ai-studio".to_string()];
        let brief = build_brief("Why free?", "short answer", "ctx note", "R1 openrouter: cheap", &seats, 1200);
        assert!(brief.contains("GOAL: Why free?"), "{brief}");
        assert!(brief.contains("ACCEPTANCE: short answer"), "{brief}");
        assert!(brief.contains("SEATS: openrouter, google-ai-studio"), "{brief}");
        assert!(brief.contains("R1 openrouter: cheap"), "{brief}");
        assert!(brief.contains("CONTEXT: ctx note"), "{brief}");
        for max in [32usize, 90, 220] {
            let capped =
                build_brief(&"goal ".repeat(80), "crit", &"ctx ".repeat(80), &"digest ".repeat(80), &seats, max);
            assert!(capped.chars().count() <= max, "max={max} got={}", capped.chars().count());
        }
    }
}
