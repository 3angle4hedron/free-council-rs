//! Seats: providers that can actually be called right now (key present, or keyless
//! endpoint reachable) plus their free model ids. `sync` pins one Hermes profile per seat.

use crate::catalog::{self, Provider};
use crate::envfile;
use crate::state;
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::process::Command;
use std::time::Duration;

/// One callable (or nearly callable) provider seat. Never holds a key value.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Seat {
    pub provider: String,
    pub name: String,
    pub env_var: String,
    pub key_source: String,
    pub needs_key: bool,
    /// True when the seat can be called: key present (or keyless), model id known.
    pub ready: bool,
    pub reason: String,
    pub base_url: String,
    pub models: Vec<String>,
    #[serde(default)]
    pub profile: Option<String>,
    #[serde(default)]
    pub configured: bool,
}

fn join_url(base: &str, path: &str) -> String {
    format!("{}/{}", base.trim_end_matches('/'), path.trim_start_matches('/'))
}

/// A keyless provider is ready when its `/models` endpoint answers within 3 seconds.
fn probe_keyless(base_url: &str) -> bool {
    let url = join_url(base_url, "models");
    ureq::get(&url).set("User-Agent", crate::model::USER_AGENT).timeout(Duration::from_secs(3)).call().is_ok()
}

/// Load seats.json from a previous run (for remembering synced profile names).
pub fn load_saved_seats() -> Vec<Seat> {
    fs::read_to_string(state::seats_path())
        .ok()
        .and_then(|t| serde_json::from_str::<Vec<Seat>>(&t).ok())
        .unwrap_or_default()
}

/// Resolve every provider into a seat. `providers` comes from [`catalog::providers`].
pub fn resolve(providers: &[Provider]) -> Vec<Seat> {
    let saved = load_saved_seats();
    let mut seats = Vec::new();
    for p in providers {
        let base_url = catalog::base_url_for(p);
        let mut seat = Seat {
            provider: p.id.clone(),
            name: p.name.clone(),
            env_var: p.env_var.clone(),
            key_source: String::new(),
            needs_key: p.needs_key,
            ready: false,
            reason: String::new(),
            base_url: base_url.clone(),
            models: p.models.clone(),
            profile: None,
            configured: false,
        };

        if p.needs_key {
            match envfile::lookup_any(&p.env_var, &p.alt_envs) {
                Some(hit) => {
                    seat.env_var = hit.env_var.clone();
                    seat.key_source = hit.source.clone();
                    let missing: Vec<&str> = p
                        .extra_envs
                        .iter()
                        .filter(|name| envfile::lookup_var(name).is_none())
                        .map(String::as_str)
                        .collect();
                    if !missing.is_empty() {
                        seat.reason = format!("key present, missing {}", missing.join(", "));
                    } else if base_url.contains("{account_id}") {
                        seat.reason = "account id is empty in base URL".into();
                    } else if seat.models.is_empty() {
                        seat.reason = "key present, no free model id listed".into();
                    } else {
                        seat.ready = true;
                        seat.reason = "ok".into();
                    }
                }
                None => {
                    seat.reason = format!("no key ({})", p.env_var);
                }
            }
        } else {
            seat.key_source = "no key needed".into();
            if seat.models.is_empty() {
                seat.reason = "no free model id listed".into();
            } else if probe_keyless(&base_url) {
                seat.ready = true;
                seat.reason = "ok (keyless)".into();
            } else {
                seat.reason = "keyless endpoint unreachable".into();
            }
        }

        if let Some(old) = saved.iter().find(|s| s.provider == seat.provider) {
            seat.profile = old.profile.clone();
            seat.configured = old.configured;
        }
        seats.push(seat);
    }
    seats
}

/// Save seats.json (no key values are stored).
pub fn save_seats(seats: &[Seat]) -> std::io::Result<()> {
    fs::create_dir_all(state::council_dir())?;
    let json = serde_json::to_string_pretty(seats).map_err(std::io::Error::other)?;
    let tmp = state::council_dir().join(format!("seats.json.tmp.{}", std::process::id()));
    fs::write(&tmp, format!("{json}\n"))?;
    fs::rename(&tmp, state::seats_path())
}

fn short_models(models: &[String], max: usize) -> String {
    if models.is_empty() {
        return "none listed".into();
    }
    let shown: Vec<&str> = models.iter().take(max).map(String::as_str).collect();
    let mut out = shown.join(", ");
    if models.len() > max {
        out.push_str(&format!(" (+{} more)", models.len() - max));
    }
    out
}

/// Print the seat table.
pub fn print_seats(seats: &[Seat]) {
    let ready = seats.iter().filter(|s| s.ready).count();
    println!("Seats: {ready} ready of {} providers", seats.len());
    for s in seats {
        let mark = if s.ready { "READY" } else { "  -  " };
        if s.ready {
            let profile = match (&s.profile, s.configured) {
                (Some(p), true) => format!("  profile: {p}"),
                (Some(p), false) => format!("  profile: {p} (not configured)"),
                _ => String::new(),
            };
            if s.needs_key {
                println!(
                    "{mark} {:<24} key {} via {}  model: {}{profile}",
                    s.provider,
                    s.env_var,
                    s.key_source,
                    short_models(&s.models, 1)
                );
            } else {
                println!("{mark} {:<24} no key needed  model: {}{profile}", s.provider, short_models(&s.models, 1));
            }
            if s.models.len() > 1 {
                println!("      {:<24} free models: {}", "", short_models(&s.models, 4));
            }
        } else {
            println!("{mark} {:<24} {}  model: {}", s.provider, s.reason, short_models(&s.models, 1));
        }
    }
    println!("Saved: {}", state::seats_path().display());
}

fn hermes_bin() -> String {
    env::var("FREE_COUNCIL_HERMES_BIN").unwrap_or_else(|_| "hermes".to_string())
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max).collect();
        out.push('…');
        out
    }
}

fn run_hermes(bin: &str, args: &[&str]) -> Result<(), String> {
    let out = Command::new(bin).args(args).output().map_err(|e| format!("cannot run {bin}: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    let last = stderr.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("no error output").trim();
    Err(format!("`{bin} {}` failed: {}", args.join(" "), truncate(last, 220)))
}

/// Pin one Hermes profile per ready seat.
///
/// For each ready seat: `hermes profile create free-<id> --no-skills --no-alias
/// --no-credentials` (skipped when the profile directory exists), then
/// `model.provider=custom`, `model.base_url`, `model.default` (first free model id),
/// `model.api_mode=chat_completions` and `model.key_env`. The provider key is copied
/// into the profile's own `.env` (mode 0600) because named profiles do not read the
/// default profile's `.env`.
///
/// Returns the number of seats that failed (0 means every ready seat is configured).
pub fn sync(seats: &mut [Seat]) -> i32 {
    let bin = hermes_bin();
    let mut failures = 0;
    let mut synced = 0;
    for seat in seats.iter_mut() {
        if !seat.ready {
            continue;
        }
        let Some(model) = seat.models.first().cloned() else {
            continue;
        };
        let profile = format!("free-{}", seat.provider);
        let profile_dir = state::hermes_dir().join("profiles").join(&profile);
        let mut errors: Vec<String> = Vec::new();

        if !profile_dir.exists() {
            if let Err(e) =
                run_hermes(&bin, &["profile", "create", &profile, "--no-skills", "--no-alias", "--no-credentials"])
            {
                errors.push(e);
            }
        }
        if errors.is_empty() {
            let steps: Vec<(String, String)> = vec![
                ("model.provider".into(), "custom".into()),
                ("model.base_url".into(), seat.base_url.clone()),
                ("model.default".into(), model.clone()),
                ("model.api_mode".into(), "chat_completions".into()),
            ];
            for (key, value) in steps {
                let args = ["-p", profile.as_str(), "config", "set", key.as_str(), value.as_str()];
                if let Err(e) = run_hermes(&bin, &args) {
                    errors.push(e);
                }
            }
            if seat.needs_key {
                if let Err(e) = run_hermes(&bin, &["-p", &profile, "config", "set", "model.key_env", &seat.env_var]) {
                    errors.push(e);
                }
                match envfile::lookup_var(&seat.env_var) {
                    Some(hit) => {
                        let dest = profile_dir.join(".env");
                        if let Err(e) = envfile::upsert_var(&dest, &seat.env_var, &hit.value) {
                            errors.push(format!("writing profile .env: {e}"));
                        }
                    }
                    None => errors.push(format!("key {} vanished from ~/.hermes/.env", seat.env_var)),
                }
            }
        }

        seat.profile = Some(profile.clone());
        seat.configured = errors.is_empty();
        if errors.is_empty() {
            synced += 1;
            println!("synced {profile}: model {model} via {} (key env {})", seat.base_url, seat.env_var);
        } else {
            failures += 1;
            println!("FAILED {profile}: {}", errors.join("; "));
        }
    }
    if let Err(e) = save_seats(seats) {
        println!("warning: could not write {}: {e}", state::seats_path().display());
        failures += 1;
    }
    println!("Sync done: {synced} seats configured, {failures} failed.");
    failures
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_models_truncates() {
        let m: Vec<String> = (0..6).map(|i| format!("m{i}")).collect();
        assert_eq!(short_models(&[], 4), "none listed");
        assert_eq!(short_models(&m, 2), "m0, m1 (+4 more)");
        assert_eq!(short_models(&m[..2], 4), "m0, m1");
    }

    #[test]
    fn join_url_handles_slashes() {
        assert_eq!(join_url("https://api.example/v1/", "/models"), "https://api.example/v1/models");
        assert_eq!(join_url("https://api.example/v1", "models"), "https://api.example/v1/models");
    }

    #[test]
    fn truncate_counts_chars() {
        assert_eq!(truncate("hello", 10), "hello");
        assert_eq!(truncate("hello", 3), "hel…");
    }
}
