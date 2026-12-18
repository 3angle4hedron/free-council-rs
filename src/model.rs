//! Refresh: fetch OpenRouter's free models, merge the curated catalog, write state and today.md.

use crate::catalog::{self, Provider};
use crate::date;
use crate::state::{self, ModelInfo, State};
use serde_json::Value;
use std::collections::HashSet;
use std::env;
use std::fs;
use std::time::Duration;

pub const USER_AGENT: &str = concat!("free-council/", env!("CARGO_PKG_VERSION"));
pub const DEFAULT_MODELS_URL: &str = "https://openrouter.ai/api/v1/models";

/// OpenRouter models endpoint; `FREE_COUNCIL_OPENROUTER_MODELS_URL` overrides it for tests.
pub fn models_url() -> String {
    env::var("FREE_COUNCIL_OPENROUTER_MODELS_URL").unwrap_or_else(|_| DEFAULT_MODELS_URL.to_string())
}

fn price_is_zero(v: Option<&Value>, missing_is_zero: bool) -> bool {
    match v {
        None | Some(Value::Null) => missing_is_zero,
        Some(Value::Number(n)) => n.as_f64() == Some(0.0),
        Some(Value::String(s)) => s.trim().parse::<f64>().map(|f| f == 0.0).unwrap_or(false),
        _ => false,
    }
}

fn writes_text(m: &Value) -> bool {
    match m.get("architecture").and_then(|a| a.get("output_modalities")).and_then(|o| o.as_array()) {
        Some(modalities) => modalities.iter().any(|v| v.as_str() == Some("text")),
        None => true,
    }
}

/// Extract chat-capable free models from an OpenRouter `/models` response.
///
/// A model qualifies when prompt and completion prices are zero, the per-request price
/// (if present) is zero, and it produces text. That last two checks drop music/image
/// entries such as `google/lyria-4` that charge per request.
pub fn parse_free_models(body: &str) -> Result<Vec<ModelInfo>, String> {
    let root: Value = serde_json::from_str(body).map_err(|e| format!("invalid JSON from models endpoint: {e}"))?;
    let data =
        root.get("data").and_then(|d| d.as_array()).ok_or_else(|| "models response has no data array".to_string())?;
    let mut out: Vec<ModelInfo> = Vec::new();
    for m in data {
        let Some(id) = m.get("id").and_then(|v| v.as_str()) else {
            continue;
        };
        let pricing = m.get("pricing");
        let prompt_zero = price_is_zero(pricing.and_then(|p| p.get("prompt")), false);
        let completion_zero = price_is_zero(pricing.and_then(|p| p.get("completion")), false);
        let request_zero = price_is_zero(pricing.and_then(|p| p.get("request")), true);
        if !(prompt_zero && completion_zero && request_zero && writes_text(m)) {
            continue;
        }
        let name = m.get("name").and_then(|v| v.as_str()).unwrap_or(id).to_string();
        let context_length = m.get("context_length").and_then(|v| v.as_u64()).unwrap_or(0);
        out.push(ModelInfo { id: id.to_string(), name, context_length });
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out.dedup_by(|a, b| a.id == b.id);
    Ok(out)
}

/// Fetch and filter OpenRouter's free models.
pub fn fetch_openrouter_free() -> Result<Vec<ModelInfo>, String> {
    let url = models_url();
    let resp = ureq::get(&url)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/json")
        .timeout(Duration::from_secs(60))
        .call()
        .map_err(|e| format!("GET {url}: {e}"))?;
    let body = resp.into_string().map_err(|e| format!("reading {url}: {e}"))?;
    parse_free_models(&body)
}

/// Everything one refresh learned.
#[derive(Debug, Clone)]
pub struct RefreshOutcome {
    pub date: String,
    pub first_run: bool,
    pub fetched_ok: bool,
    pub fetch_error: Option<String>,
    pub openrouter_total: usize,
    pub new_models: Vec<ModelInfo>,
    pub new_providers: Vec<String>,
    pub providers: Vec<Provider>,
    pub state: State,
}

/// Format a context length for humans: `262k`, `1.0M`, or `?`.
pub fn fmt_context(n: u64) -> String {
    if n == 0 {
        "?".to_string()
    } else if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1000 {
        format!("{}k", n / 1000)
    } else {
        n.to_string()
    }
}

/// Fetch, merge, save state.json and today.md.
pub fn refresh() -> RefreshOutcome {
    let unix = date::now_unix();
    let today = date::utc_date(unix);
    let old = state::load_state();
    let first_run = old.refresh_count == 0;

    let (live, fetched_ok, fetch_error) = match fetch_openrouter_free() {
        Ok(models) => (models, true, None),
        Err(e) => (old.openrouter_models.clone(), false, Some(e)),
    };

    let seen_before: HashSet<&str> = old.seen_models.iter().map(String::as_str).collect();
    let new_models: Vec<ModelInfo> = live.iter().filter(|m| !seen_before.contains(m.id.as_str())).cloned().collect();

    let providers = catalog::providers(&live);
    let new_providers: Vec<String> = providers
        .iter()
        .filter(|p| !old.seen_providers.iter().any(|seen| seen == &p.id))
        .map(|p| p.id.clone())
        .collect();

    let mut seen_models: Vec<String> = old.seen_models.clone();
    for m in &live {
        if !seen_models.iter().any(|s| s == &m.id) {
            seen_models.push(m.id.clone());
        }
    }
    seen_models.sort();
    let mut seen_providers: Vec<String> = old.seen_providers.clone();
    for p in &providers {
        if !seen_providers.iter().any(|s| s == &p.id) {
            seen_providers.push(p.id.clone());
        }
    }
    seen_providers.sort();

    let new_state = State {
        schema: 1,
        last_refresh: today.clone(),
        last_refresh_unix: unix,
        refresh_count: old.refresh_count + 1,
        seen_models,
        seen_providers,
        new_models: new_models.iter().map(|m| m.id.clone()).collect(),
        new_providers: new_providers.clone(),
        openrouter_models: live.clone(),
    };

    let outcome = RefreshOutcome {
        date: today,
        first_run,
        fetched_ok,
        fetch_error,
        openrouter_total: live.len(),
        new_models,
        new_providers,
        providers,
        state: new_state,
    };

    // Persisting is best effort here; the caller reports failures.
    let _ = state::save_state(&outcome.state);
    let _ = fs::create_dir_all(state::council_dir());
    let _ = fs::write(state::today_path(), today_markdown(&outcome));
    outcome
}

/// Render `~/.hermes/free-council/today.md`.
pub fn today_markdown(o: &RefreshOutcome) -> String {
    let mut s = String::new();
    s.push_str(&format!("# Free models — {}\n\n", o.date));
    s.push_str(&format!(
        "Refreshed {} (UTC) · refresh #{} · OpenRouter free models: {} · new today: {} · providers tracked: {} · new today: {}\n\n",
        o.date,
        o.state.refresh_count,
        o.openrouter_total,
        o.new_models.len(),
        o.providers.len(),
        o.new_providers.len()
    ));
    if let Some(err) = &o.fetch_error {
        s.push_str(&format!("> Warning: OpenRouter fetch failed, showing the last known list. `{err}`\n\n"));
    }
    if o.first_run {
        s.push_str("First refresh: every free model and provider below is new.\n\n");
    }

    s.push_str(&format!("## New free models today ({})\n\n", o.new_models.len()));
    if o.new_models.is_empty() {
        s.push_str("None — no new free OpenRouter models since the last refresh.\n\n");
    } else {
        for m in &o.new_models {
            s.push_str(&format!("- `{}` — {} (context {})\n", m.id, m.name, fmt_context(m.context_length)));
        }
        s.push('\n');
    }

    s.push_str(&format!("## New free providers today ({})\n\n", o.new_providers.len()));
    if o.new_providers.is_empty() {
        s.push_str("None — no new providers since the last refresh.\n\n");
    } else {
        for id in &o.new_providers {
            if let Some(p) = o.providers.iter().find(|p| &p.id == id) {
                s.push_str(&format!("- **{}** (`{}`) — [sign up]({})\n", p.name, p.id, p.signup_url));
            }
        }
        s.push('\n');
    }

    s.push_str("## Paste a key and pick today's seats\n\n");
    s.push_str(
        "Run `free-council serve` and open the printed URL on your phone: sign-up links, API-key forms and today's suggestions are on that page.\n\n",
    );

    s.push_str(&format!("## All free OpenRouter models ({})\n\n", o.state.openrouter_models.len()));
    if o.state.openrouter_models.is_empty() {
        s.push_str("None yet — run `free-council refresh` with network access.\n\n");
    } else {
        s.push_str("| Model | Context | Name |\n| --- | --- | --- |\n");
        for m in &o.state.openrouter_models {
            s.push_str(&format!("| `{}` | {} | {} |\n", m.id, fmt_context(m.context_length), m.name));
        }
        s.push('\n');
    }

    s.push_str("## Free provider links\n\n");
    s.push_str("| Provider | Sign up | API key | Env var | Free notes |\n| --- | --- | --- | --- | --- |\n");
    for p in &o.providers {
        let env = if p.needs_key {
            if p.alt_envs.is_empty() {
                format!("`{}`", p.env_var)
            } else {
                format!("`{}` / `{}`", p.env_var, p.alt_envs.join("` / `"))
            }
        } else {
            "no key".to_string()
        };
        s.push_str(&format!(
            "| {} | [sign up]({}) | [keys]({}) | {} | {} |\n",
            p.name, p.signup_url, p.keys_url, env, p.free_notes
        ));
    }
    s.push('\n');

    s.push_str("## More discovery sources\n\n");
    for (name, url) in catalog::DISCOVERY_SOURCES {
        s.push_str(&format!("- {}: {}\n", name, url));
    }
    s
}

/// Concise terminal summary of one refresh.
pub fn print_summary(o: &RefreshOutcome) {
    println!("Free Council refresh — {} (UTC)", o.date);
    if let Some(err) = &o.fetch_error {
        println!("warning: OpenRouter fetch failed ({err}); kept {} cached free models", o.openrouter_total);
    }
    println!("OpenRouter free models: {} ({} new today)", o.openrouter_total, o.new_models.len());
    println!("Providers tracked: {} ({} new today)", o.providers.len(), o.new_providers.len());
    if o.new_models.is_empty() {
        println!("New models today: none");
    } else {
        println!("New models today:");
        for m in &o.new_models {
            println!("  + {} — {} (context {})", m.id, m.name, fmt_context(m.context_length));
        }
    }
    if o.new_providers.is_empty() {
        println!("New providers today: none");
    } else {
        let names: Vec<&str> =
            o.providers.iter().filter(|p| o.new_providers.contains(&p.id)).map(|p| p.name.as_str()).collect();
        println!("New providers today: {}", names.join(", "));
    }
    println!("State: {}", state::state_path().display());
    println!("Today: {}", state::today_path().display());
}

/// What to sign up for today: new providers first, then new models.
pub fn print_daily_suggestions(o: &RefreshOutcome) {
    println!("\nToday's free suggestions ({}):", o.date);
    let mut any = false;
    for id in &o.new_providers {
        if let Some(p) = o.providers.iter().find(|p| &p.id == id) {
            any = true;
            println!(
                "  SIGN UP  {} — {} (env {})",
                p.name,
                p.signup_url,
                if p.needs_key { p.env_var.as_str() } else { "no key needed" }
            );
        }
    }
    if o.new_models.is_empty() {
        println!("  New free models today: none");
    } else {
        println!(
            "  New free models today: {}",
            o.new_models.iter().map(|m| m.id.as_str()).collect::<Vec<_>>().join(", ")
        );
    }
    if !any {
        println!("  No new providers today. Existing free seats are listed by `free-council seats list`.");
    }
    println!("  Paste keys on your phone: free-council serve   (full digest: {})", state::today_path().display());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> &'static str {
        r#"{
          "data": [
            {"id":"z/model-free:free","name":"Z Free","context_length":131072,
             "architecture":{"output_modalities":["text"]},
             "pricing":{"prompt":"0","completion":"0"}},
            {"id":"a/model-free:free","name":"A Free","context_length":262144,
             "architecture":{"output_modalities":["text"]},
             "pricing":{"prompt":"0.0","completion":"0.0","request":"0"}},
            {"id":"google/lyria-4","name":"Lyria","context_length":1048576,
             "architecture":{"output_modalities":["text","audio"]},
             "pricing":{"prompt":"0","completion":"0","request":"0.1"}},
            {"id":"paid/model","name":"Paid","context_length":1000,
             "architecture":{"output_modalities":["text"]},
             "pricing":{"prompt":"0.000001","completion":"0.000002"}},
            {"id":"image/model","name":"Image","context_length":1000,
             "architecture":{"output_modalities":["image"]},
             "pricing":{"prompt":"0","completion":"0"}}
          ]
        }"#
    }

    #[test]
    fn filters_to_chat_capable_free_models_sorted() {
        let models = parse_free_models(sample()).unwrap();
        let ids: Vec<&str> = models.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, vec!["a/model-free:free", "z/model-free:free"]);
        assert_eq!(models[0].context_length, 262_144);
    }

    #[test]
    fn rejects_bad_payloads() {
        assert!(parse_free_models("not json").is_err());
        assert!(parse_free_models("{\"data\": 5}").is_err());
    }

    #[test]
    fn context_formatting() {
        assert_eq!(fmt_context(0), "?");
        assert_eq!(fmt_context(512), "512");
        assert_eq!(fmt_context(262_144), "262k");
        assert_eq!(fmt_context(1_048_576), "1.0M");
    }
}
