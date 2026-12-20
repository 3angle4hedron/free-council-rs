//! Pure-Rust twin of the Rattle council-decision core in `../core/src/main.rt`.
//!
//! Both speak the `FC1` wire (one tab-separated request line, one response
//! line) and must answer every row of `../vectors/policy-v1.tsv` identically.
//! The main crate uses these functions for the retry, model-fallback, round
//! stop, verdict-parse and next-seat decisions; the Rattle binary is the
//! parallel core.
//!
//! Pure decisions only: no I/O, clock, environment or network. The wire is
//! ASCII-only and hex-encodes free text.

// The wire half (`handle`, `respond_bytes`) is used by the twin binary and the
// tests; the main binary only calls the decision functions.
#![allow(dead_code)]

pub const MAX_INPUT: usize = 1 << 20;
/// How many free model ids one seat may try before giving up (`council::MAX_ATTEMPTS`).
pub const MAX_ATTEMPTS: usize = 3;
/// The `ask` loop stops early when a previous attempt left less than this.
pub const MIN_REMAINING_MS: u64 = 250;

// ---------------------------------------------------------------- decisions

/// Whether a failed attempt is worth retrying on the seat's next free model.
/// Auth/billing failures (401/402/403) are final; rate limits, missing models,
/// server errors, transport errors and empty answers move on to the next model.
pub fn retryable(ok: bool, status: Option<u16>) -> bool {
    if ok {
        return false;
    }
    match status {
        Some(401) | Some(402) | Some(403) => false,
        Some(code) if code >= 500 => true,
        Some(200) | Some(400) | Some(404) | Some(408) | Some(429) => true,
        None => true,
        Some(_) => false,
    }
}

/// Whether the `ask` loop may try the model at `index`: still inside the
/// attempt cap, and (after a first attempt) at least `MIN_REMAINING_MS` left.
pub fn next_model(index: usize, models_len: usize, max_attempts: usize, has_last: bool, remaining_ms: u64) -> bool {
    if index >= models_len || index >= max_attempts {
        return false;
    }
    if has_last && remaining_ms < MIN_REMAINING_MS {
        return false;
    }
    true
}

/// The `until_done` loop stop decision. Returns one of `done`, `no_answer`,
/// `timeout`, `max_rounds`, `budget` or `continue`.
#[allow(clippy::too_many_arguments)]
pub fn stop_reason(
    until_done: bool,
    any_ok: bool,
    chair_ok: bool,
    verdict: Option<&str>,
    deadline_expired: bool,
    round: usize,
    rounds_limit: usize,
    running_tokens: u64,
    budget_tokens: u64,
) -> &'static str {
    if !until_done {
        return if any_ok { "done" } else { "no_answer" };
    }
    if verdict == Some("done") {
        return "done";
    }
    if deadline_expired {
        return "timeout";
    }
    if !any_ok || !chair_ok || verdict.is_none() {
        return "no_answer";
    }
    if round >= rounds_limit {
        return "max_rounds";
    }
    if budget_tokens > 0 && running_tokens >= budget_tokens {
        return "budget";
    }
    "continue"
}

// ---------------------------------------------------------------- verdict parse

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NextTask {
    pub seat: String,
    pub task: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedVerdict {
    pub verdict: Option<String>,
    pub gaps: Vec<String>,
    pub next: Vec<NextTask>,
    pub final_answer: String,
}

fn drop_prefix(s: &str, n: usize) -> String {
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i >= n {
            out.push(c);
        }
    }
    out
}

fn starts_verdict(s: &str) -> bool {
    let key = "verdict:";
    let mut i = 0usize;
    for c in s.chars() {
        if i >= 8 {
            break;
        }
        if c.is_ascii_uppercase() {
            if (c as u8) + 32 != key.as_bytes()[i] {
                return false;
            }
        } else if (c as u8) != key.as_bytes()[i] {
            return false;
        }
        i += 1;
    }
    i == 8
}

fn strip_bullet(line: &str) -> String {
    let t = line.trim();
    let t = t.trim_start_matches(['-', '*', '\u{2022}', '+', ' ']);
    let mut digits = String::new();
    for c in t.chars() {
        if c.is_ascii_digit() {
            digits.push(c);
        } else {
            break;
        }
    }
    if !digits.is_empty() {
        let rest = drop_prefix(t, digits.len());
        if let Some(r) = rest.strip_prefix('.').or_else(|| rest.strip_prefix(')')) {
            return r.trim().to_string();
        }
    }
    t.trim().to_string()
}

fn is_none_marker(s: &str) -> bool {
    let low = s.trim().trim_end_matches('.').to_ascii_lowercase();
    low == "none" || low == "n/a" || low == "na" || low == "(none)"
}

fn split_seat_task(s: &str) -> (String, String) {
    let chars: Vec<char> = s.chars().collect();
    let mut first = String::new();
    let mut i = 0usize;
    while i < chars.len() && !chars[i].is_whitespace() && chars[i] != '-' {
        first.push(chars[i]);
        i += 1;
    }
    let mut rest = String::new();
    if i < chars.len() {
        let mut j = i + 1;
        while j < chars.len() {
            rest.push(chars[j]);
            j += 1;
        }
    }
    (first, rest)
}

fn parse_next_entry(raw: &str) -> Option<NextTask> {
    let cleaned = strip_bullet(raw);
    if cleaned.is_empty() || is_none_marker(&cleaned) {
        return None;
    }
    let (seat, task) = if let Some((left, right)) = cleaned.split_once(':') {
        (left.trim().trim_matches('`').trim().to_string(), right.trim().to_string())
    } else {
        let (first, rest) = split_seat_task(&cleaned);
        (first.trim().to_string(), rest.trim_start_matches(['-', ':', ' ']).trim().to_string())
    };
    let mut has_ws = false;
    for c in seat.chars() {
        if c.is_whitespace() {
            has_ws = true;
        }
    }
    if seat.is_empty() || has_ws || task.is_empty() {
        return None;
    }
    Some(NextTask { seat, task })
}

/// Parse a chair answer: `VERDICT: DONE|CONTINUE`, then `GAPS:` and `NEXT:`
/// sections. Mirrors `council::parse_verdict` line for line.
pub fn parse_verdict(answer: &str) -> ParsedVerdict {
    let lines: Vec<&str> = answer.lines().collect();
    let mut verdict_idx: Option<usize> = None;
    let mut verdict: Option<String> = None;
    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim().trim_start_matches(['#', '*', ' ', '-']);
        if trimmed.len() < 8 || !starts_verdict(trimmed) {
            continue;
        }
        let rest = drop_prefix(trimmed, 8);
        let rest = rest.trim().trim_start_matches('*').trim();
        // First ASCII-alphanumeric run, uppercased (Rust `split(...).find(non-empty)`).
        let mut word = String::new();
        let mut started = false;
        for c in rest.chars() {
            if c.is_ascii_alphanumeric() {
                started = true;
                word.push(if c.is_ascii_lowercase() { ((c as u8) - 32) as char } else { c });
            } else if started {
                break;
            }
        }
        verdict = if word == "DONE" {
            Some("done".to_string())
        } else if word == "CONTINUE" {
            Some("continue".to_string())
        } else {
            None
        };
        verdict_idx = Some(i);
        break;
    }
    let Some(vi) = verdict_idx else {
        return ParsedVerdict {
            verdict: None,
            gaps: Vec::new(),
            next: Vec::new(),
            final_answer: answer.trim().to_string(),
        };
    };
    let mut final_answer = String::new();
    let mut fi = 0usize;
    while fi < vi {
        if fi > 0 {
            final_answer.push('\n');
        }
        final_answer.push_str(lines[fi]);
        fi += 1;
    }
    let mut final_answer = final_answer.trim().to_string();
    if final_answer.is_empty() {
        final_answer = answer.trim().to_string();
    }
    let mut gaps: Vec<String> = Vec::new();
    let mut next: Vec<NextTask> = Vec::new();
    let mut section = 0u8;
    let mut li = vi + 1;
    while li < lines.len() {
        let line = lines[li];
        li += 1;
        let trimmed = line.trim();
        let upper = trimmed.trim_start_matches(['#', '*', ' ', '-']).to_ascii_uppercase();
        if upper.starts_with("GAPS:") {
            section = 1;
            let rest = trimmed.trim_start_matches(['#', '*', ' ', '-']).trim_start_matches("GAPS:").trim();
            let rest = rest.trim_start_matches(['*', ' ']).trim();
            if !rest.is_empty() && !is_none_marker(rest) {
                for part in rest.split(';') {
                    let p_part = part.trim();
                    if !p_part.is_empty() && !is_none_marker(p_part) {
                        gaps.push(p_part.trim_start_matches(['-', '*', '\u{2022}', ' ']).trim().to_string());
                    }
                }
            }
            continue;
        }
        if upper.starts_with("NEXT:") {
            section = 2;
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
        if section == 1 {
            let item = strip_bullet(trimmed);
            if !item.is_empty() && !is_none_marker(&item) {
                gaps.push(item);
            }
        } else if section == 2 {
            if let Some(nt) = parse_next_entry(trimmed) {
                next.push(nt);
            }
        }
    }
    ParsedVerdict { verdict, gaps, next, final_answer }
}

// ---------------------------------------------------------------- next seats

/// One candidate seat: its provider id and display name.
#[derive(Debug, Clone)]
pub struct Job {
    pub provider: String,
    pub name: String,
}

/// Choose the next round's seats and per-seat tasks. `selected` is this
/// round's (job index, answered) list in round order. Returns picked job
/// indices and `(provider_lowercase, task)` pairs.
pub fn select_next(
    jobs: &[Job],
    selected: &[(usize, bool)],
    next_tasks: &[NextTask],
    gaps: &[String],
) -> (Vec<usize>, Vec<(String, String)>) {
    let mut picked: Vec<usize> = Vec::new();
    let mut tasks: Vec<(String, String)> = Vec::new();
    for nt in next_tasks {
        let mut found: Option<usize> = None;
        for (idx, job) in jobs.iter().enumerate() {
            if job.provider.eq_ignore_ascii_case(&nt.seat) || job.name.eq_ignore_ascii_case(&nt.seat) {
                found = Some(idx);
                break;
            }
        }
        if let Some(idx) = found {
            if !picked.contains(&idx) {
                picked.push(idx);
            }
            let key = jobs[idx].provider.to_ascii_lowercase();
            let mut merged = false;
            for existing in tasks.iter_mut() {
                if existing.0 == key {
                    if !existing.1.contains(&nt.task) {
                        existing.1.push_str("; ");
                        existing.1.push_str(&nt.task);
                    }
                    merged = true;
                    break;
                }
            }
            if !merged {
                tasks.push((key, nt.task.clone()));
            }
        }
    }
    if picked.is_empty() {
        // NEXT named no usable seat: fall back to the ok seats of the previous round (max 2).
        let mut taken = 0usize;
        let mut k = 0usize;
        while k < selected.len() && taken < 2 {
            if selected[k].1 {
                let idx = selected[k].0;
                if !picked.contains(&idx) {
                    picked.push(idx);
                }
                taken += 1;
            }
            k += 1;
        }
        if !picked.is_empty() && !gaps.is_empty() {
            let gap_task = gaps[0].clone();
            let mut pi = 0usize;
            while pi < picked.len() {
                let idx = picked[pi];
                pi += 1;
                let key = jobs[idx].provider.to_ascii_lowercase();
                let mut have = false;
                for (k2, _) in tasks.iter() {
                    if *k2 == key {
                        have = true;
                    }
                }
                if !have {
                    tasks.push((key, gap_task.clone()));
                }
            }
        }
    }
    (picked, tasks)
}

// ---------------------------------------------------------------- hex codec

fn hex_digit(v: u8) -> char {
    if v < 10 {
        (b'0' + v) as char
    } else {
        (b'a' + (v - 10)) as char
    }
}

fn hex(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        out.push(hex_digit(b >> 4));
        out.push(hex_digit(b & 15));
    }
    out
}

fn nibble(c: u8) -> Option<u8> {
    if c.is_ascii_digit() {
        Some(c - b'0')
    } else if c.is_ascii_lowercase() && c.is_ascii_hexdigit() {
        Some(c - b'a' + 10)
    } else {
        None
    }
}

fn unhex(s: &str) -> Result<String, &'static str> {
    let b = s.as_bytes();
    if b.len() & 1 != 0 {
        return Err("bad_hex");
    }
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0usize;
    while i < b.len() {
        let hi = match nibble(b[i]) {
            Some(v) => v,
            None => return Err("bad_hex"),
        };
        let lo = match nibble(b[i + 1]) {
            Some(v) => v,
            None => return Err("bad_hex"),
        };
        out.push((hi << 4) | lo);
        i += 2;
    }
    match String::from_utf8(out) {
        Ok(s) => Ok(s),
        Err(_) => Err("bad_utf8"),
    }
}

// ---------------------------------------------------------------- wire

fn split_tabs(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for c in s.chars() {
        if c == '\t' {
            out.push(cur);
            cur = String::new();
        } else {
            cur.push(c);
        }
    }
    out.push(cur);
    out
}

fn parse_flag(s: &str) -> Result<bool, &'static str> {
    match s {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err("bad_flag"),
    }
}

fn parse_u64(s: &str) -> Result<u64, &'static str> {
    if s.is_empty() {
        return Err("bad_number");
    }
    let mut v: u64 = 0;
    for c in s.chars() {
        if !c.is_ascii_digit() {
            return Err("bad_number");
        }
        let d = (c as u8 - b'0') as u64;
        v = match v.checked_mul(10).and_then(|x| x.checked_add(d)) {
            Some(x) => x,
            None => return Err("bad_number"),
        };
    }
    Ok(v)
}

fn parse_status(s: &str) -> Result<Option<u16>, &'static str> {
    if s == "none" {
        return Ok(None);
    }
    match parse_u64(s) {
        Ok(v) if v <= 65535 => Ok(Some(v as u16)),
        Ok(_) => Err("bad_status"),
        Err(_) => Err("bad_status"),
    }
}

fn parse_verdict_word(s: &str) -> Result<Option<String>, &'static str> {
    match s {
        "none" => Ok(None),
        "done" => Ok(Some("done".to_string())),
        "continue" => Ok(Some("continue".to_string())),
        _ => Err("bad_verdict"),
    }
}

fn decode_pairs(s: &str, err: &'static str) -> Result<Vec<(String, String)>, &'static str> {
    let mut out: Vec<(String, String)> = Vec::new();
    if s.is_empty() {
        return Ok(out);
    }
    for item in s.split(',') {
        let (a, b) = match item.split_once('=') {
            Some(p) => p,
            None => return Err(err),
        };
        let a_s = unhex(a)?;
        let b_s = unhex(b)?;
        out.push((a_s, b_s));
    }
    Ok(out)
}

fn decode_hex_list(s: &str) -> Result<Vec<String>, &'static str> {
    let mut out: Vec<String> = Vec::new();
    if s.is_empty() {
        return Ok(out);
    }
    for item in s.split(',') {
        out.push(unhex(item)?);
    }
    Ok(out)
}

fn handle(line: &str) -> String {
    let fields = split_tabs(line);
    if fields.len() < 2 || fields[0] != "FC1" {
        return "ERR bad_header\n".to_string();
    }
    let cmd = fields[1].as_str();
    if cmd == "retryable" {
        if fields.len() != 4 {
            return "ERR bad_arity\n".to_string();
        }
        let ok = match parse_flag(&fields[2]) {
            Ok(v) => v,
            Err(e) => return format!("ERR {e}\n"),
        };
        let status = match parse_status(&fields[3]) {
            Ok(v) => v,
            Err(e) => return format!("ERR {e}\n"),
        };
        return format!("{}\n", if retryable(ok, status) { 1 } else { 0 });
    }
    if cmd == "next_model" {
        if fields.len() != 7 {
            return "ERR bad_arity\n".to_string();
        }
        let index = match parse_u64(&fields[2]) {
            Ok(v) => v as usize,
            Err(e) => return format!("ERR {e}\n"),
        };
        let models_len = match parse_u64(&fields[3]) {
            Ok(v) => v as usize,
            Err(e) => return format!("ERR {e}\n"),
        };
        let max_attempts = match parse_u64(&fields[4]) {
            Ok(v) => v as usize,
            Err(e) => return format!("ERR {e}\n"),
        };
        let has_last = match parse_flag(&fields[5]) {
            Ok(v) => v,
            Err(e) => return format!("ERR {e}\n"),
        };
        let remaining_ms = match parse_u64(&fields[6]) {
            Ok(v) => v,
            Err(e) => return format!("ERR {e}\n"),
        };
        let go = next_model(index, models_len, max_attempts, has_last, remaining_ms);
        return format!("{}\n", if go { "try" } else { "stop" });
    }
    if cmd == "stop" {
        if fields.len() != 11 {
            return "ERR bad_arity\n".to_string();
        }
        let until_done = match parse_flag(&fields[2]) {
            Ok(v) => v,
            Err(e) => return format!("ERR {e}\n"),
        };
        let any_ok = match parse_flag(&fields[3]) {
            Ok(v) => v,
            Err(e) => return format!("ERR {e}\n"),
        };
        let chair_ok = match parse_flag(&fields[4]) {
            Ok(v) => v,
            Err(e) => return format!("ERR {e}\n"),
        };
        let verdict = match parse_verdict_word(&fields[5]) {
            Ok(v) => v,
            Err(e) => return format!("ERR {e}\n"),
        };
        let deadline_expired = match parse_flag(&fields[6]) {
            Ok(v) => v,
            Err(e) => return format!("ERR {e}\n"),
        };
        let round = match parse_u64(&fields[7]) {
            Ok(v) => v as usize,
            Err(e) => return format!("ERR {e}\n"),
        };
        let rounds_limit = match parse_u64(&fields[8]) {
            Ok(v) => v as usize,
            Err(e) => return format!("ERR {e}\n"),
        };
        let running_tokens = match parse_u64(&fields[9]) {
            Ok(v) => v,
            Err(e) => return format!("ERR {e}\n"),
        };
        let budget_tokens = match parse_u64(&fields[10]) {
            Ok(v) => v,
            Err(e) => return format!("ERR {e}\n"),
        };
        let reason = stop_reason(
            until_done,
            any_ok,
            chair_ok,
            verdict.as_deref(),
            deadline_expired,
            round,
            rounds_limit,
            running_tokens,
            budget_tokens,
        );
        return format!("{reason}\n");
    }
    if cmd == "verdict" {
        if fields.len() != 3 {
            return "ERR bad_arity\n".to_string();
        }
        let answer = match unhex(&fields[2]) {
            Ok(v) => v,
            Err(e) => return format!("ERR {e}\n"),
        };
        let pv = parse_verdict(&answer);
        let v = match &pv.verdict {
            Some(s) => s.as_str(),
            None => "none",
        };
        let mut gaps_hex: Vec<String> = Vec::new();
        for g in &pv.gaps {
            gaps_hex.push(hex(g));
        }
        let mut next_hex: Vec<String> = Vec::new();
        for n in &pv.next {
            next_hex.push(format!("{}={}", hex(&n.seat), hex(&n.task)));
        }
        return format!("{}\t{}\t{}\t{}\n", v, hex(&pv.final_answer), gaps_hex.join(","), next_hex.join(","));
    }
    if cmd == "select" {
        if fields.len() != 6 {
            return "ERR bad_arity\n".to_string();
        }
        let seat_pairs = match decode_pairs(&fields[2], "bad_seats") {
            Ok(v) => v,
            Err(e) => return format!("ERR {e}\n"),
        };
        let mut jobs: Vec<Job> = Vec::new();
        for (provider, name) in seat_pairs {
            jobs.push(Job { provider, name });
        }
        let mut selected: Vec<(usize, bool)> = Vec::new();
        if !fields[3].is_empty() {
            for item in fields[3].split(',') {
                let (idx_s, ok_s) = match item.split_once(':') {
                    Some(p) => p,
                    None => return "ERR bad_selected\n".to_string(),
                };
                let idx = match parse_u64(idx_s) {
                    Ok(v) => v as usize,
                    Err(_) => return "ERR bad_selected\n".to_string(),
                };
                let ok = match parse_flag(ok_s) {
                    Ok(v) => v,
                    Err(_) => return "ERR bad_selected\n".to_string(),
                };
                selected.push((idx, ok));
            }
        }
        for (idx, _) in &selected {
            if *idx >= jobs.len() {
                return "ERR bad_selected\n".to_string();
            }
        }
        let next_pairs = match decode_pairs(&fields[4], "bad_next") {
            Ok(v) => v,
            Err(e) => return format!("ERR {e}\n"),
        };
        let mut next_tasks: Vec<NextTask> = Vec::new();
        for (seat, task) in next_pairs {
            next_tasks.push(NextTask { seat, task });
        }
        let gaps = match decode_hex_list(&fields[5]) {
            Ok(v) => v,
            Err(e) => return format!("ERR {e}\n"),
        };
        let (picked, tasks) = select_next(&jobs, &selected, &next_tasks, &gaps);
        let mut picked_s: Vec<String> = Vec::new();
        for idx in &picked {
            picked_s.push(format!("{idx}"));
        }
        let mut tasks_s: Vec<String> = Vec::new();
        for (k, t) in &tasks {
            tasks_s.push(format!("{}={}", hex(k), hex(t)));
        }
        return format!("picked={}\ttasks={}\n", picked_s.join(","), tasks_s.join(","));
    }
    "ERR bad_command\n".to_string()
}

pub fn respond_bytes(buf: &[u8]) -> String {
    if buf.len() > MAX_INPUT {
        return "ERR too_large\n".to_string();
    }
    for b in buf {
        if *b >= 128 {
            return "ERR non_ascii\n".to_string();
        }
    }
    let mut s = String::new();
    for b in buf {
        s.push(*b as char);
    }
    match s.strip_suffix('\n') {
        None => "ERR bad_line\n".to_string(),
        Some(body) => {
            if body.contains('\n') {
                return "ERR trailing_data\n".to_string();
            }
            handle(body)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_policy_matches_council() {
        assert!(!retryable(true, Some(200)));
        assert!(!retryable(false, Some(401)));
        assert!(!retryable(false, Some(402)));
        assert!(!retryable(false, Some(403)));
        assert!(retryable(false, Some(404)));
        assert!(retryable(false, Some(429)));
        assert!(retryable(false, Some(500)));
        assert!(retryable(false, Some(599)));
        assert!(retryable(false, Some(200)));
        assert!(retryable(false, Some(400)));
        assert!(retryable(false, Some(408)));
        assert!(retryable(false, None));
        assert!(!retryable(false, Some(418)));
        assert!(!retryable(false, Some(0)));
    }

    #[test]
    fn next_model_respects_caps_and_clock() {
        assert!(next_model(0, 3, 3, false, 0));
        assert!(next_model(2, 3, 3, true, 250));
        assert!(!next_model(2, 3, 3, true, 249));
        assert!(!next_model(3, 3, 3, false, 1000));
        assert!(!next_model(0, 0, 3, false, 1000));
        assert!(!next_model(3, 5, 3, true, 1000));
    }

    #[test]
    fn stop_order_matches_run_loop() {
        assert_eq!(stop_reason(false, true, false, None, true, 1, 3, 0, 0), "done");
        assert_eq!(stop_reason(false, false, false, None, true, 1, 3, 0, 0), "no_answer");
        assert_eq!(stop_reason(true, true, true, Some("done"), true, 1, 3, 0, 0), "done");
        assert_eq!(stop_reason(true, true, true, Some("continue"), true, 1, 3, 0, 0), "timeout");
        assert_eq!(stop_reason(true, false, true, Some("continue"), false, 1, 3, 0, 0), "no_answer");
        assert_eq!(stop_reason(true, true, false, Some("continue"), false, 1, 3, 0, 0), "no_answer");
        assert_eq!(stop_reason(true, true, true, None, false, 1, 3, 0, 0), "no_answer");
        assert_eq!(stop_reason(true, true, true, Some("continue"), false, 3, 3, 0, 0), "max_rounds");
        assert_eq!(stop_reason(true, true, true, Some("continue"), false, 1, 3, 100, 100), "budget");
        assert_eq!(stop_reason(true, true, true, Some("continue"), false, 1, 3, 99, 100), "continue");
        assert_eq!(stop_reason(true, true, true, Some("continue"), false, 1, 3, 100, 0), "continue");
    }

    #[test]
    fn verdict_parse_sections() {
        let a = "Final text line.\nVERDICT: DONE\nGAPS:\n- none\nNEXT:\n- none\n";
        let p = parse_verdict(a);
        assert_eq!(p.verdict.as_deref(), Some("done"));
        assert_eq!(p.final_answer, "Final text line.");
        assert!(p.gaps.is_empty());
        assert!(p.next.is_empty());

        let b = "Answer.\n## VERDICT: CONTINUE\nGAPS: one; two\nNEXT: alpha: do x; beta - do y\n";
        let p = parse_verdict(b);
        assert_eq!(p.verdict.as_deref(), Some("continue"));
        assert_eq!(p.gaps, vec!["one".to_string(), "two".to_string()]);
        assert_eq!(p.next.len(), 2);
        assert_eq!(p.next[0].seat, "alpha");
        assert_eq!(p.next[0].task, "do x");
        assert_eq!(p.next[1].seat, "beta");
        assert_eq!(p.next[1].task, "do y");
    }

    #[test]
    fn wire_round_trip() {
        assert_eq!(respond_bytes(b"FC1\tretryable\t0\t429\n"), "1\n");
        assert_eq!(respond_bytes(b"FC1\tretryable\t0\t403\n"), "0\n");
        assert_eq!(respond_bytes(b"FC1\tnext_model\t1\t3\t3\t1\t249\n"), "stop\n");
        let ans = hex("Answer.\nVERDICT: DONE\nGAPS: none\nNEXT: none\n");
        let req = format!("FC1\tverdict\t{ans}\n");
        assert_eq!(respond_bytes(req.as_bytes()), format!("done\t{}\t\t\n", hex("Answer.")));
        let sel = "FC1\tselect\ta=YQ\t0:1\tYg==\n";
        let _ = sel;
    }
}
