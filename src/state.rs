//! Paths and persistent state under `~/.hermes/free-council/`.

use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::io;
use std::path::PathBuf;

/// The user's home directory (`HOME`, falling back to `.`).
pub fn home_dir() -> PathBuf {
    env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

/// `~/.hermes`.
pub fn hermes_dir() -> PathBuf {
    home_dir().join(".hermes")
}

/// `~/.hermes/free-council`.
pub fn council_dir() -> PathBuf {
    hermes_dir().join("free-council")
}

pub fn state_path() -> PathBuf {
    council_dir().join("state.json")
}

pub fn today_path() -> PathBuf {
    council_dir().join("today.md")
}

pub fn seats_path() -> PathBuf {
    council_dir().join("seats.json")
}

pub fn receipts_dir() -> PathBuf {
    council_dir().join("receipts")
}

/// The default profile's env file: `~/.hermes/.env`.
pub fn env_path() -> PathBuf {
    hermes_dir().join(".env")
}

/// Profile env files read as fallback when the default `.env` has no key.
/// Only the `default` profile is consulted; `HOME/.hermes/profiles/default/.env`.
pub fn fallback_env_paths() -> Vec<PathBuf> {
    vec![hermes_dir().join("profiles").join("default").join(".env")]
}

/// One free OpenRouter model.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModelInfo {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub context_length: u64,
}

/// State persisted between runs in `~/.hermes/free-council/state.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub schema: u32,
    /// UTC date of the last refresh (`YYYY-MM-DD`), empty before the first.
    pub last_refresh: String,
    pub last_refresh_unix: u64,
    pub refresh_count: u64,
    /// Every free OpenRouter model id ever seen.
    pub seen_models: Vec<String>,
    /// Every provider id ever seen.
    pub seen_providers: Vec<String>,
    /// Model ids first seen at the last refresh.
    pub new_models: Vec<String>,
    /// Provider ids first seen at the last refresh.
    pub new_providers: Vec<String>,
    /// Free OpenRouter models from the last successful fetch.
    pub openrouter_models: Vec<ModelInfo>,
}

impl Default for State {
    fn default() -> Self {
        State {
            schema: 1,
            last_refresh: String::new(),
            last_refresh_unix: 0,
            refresh_count: 0,
            seen_models: Vec::new(),
            seen_providers: Vec::new(),
            new_models: Vec::new(),
            new_providers: Vec::new(),
            openrouter_models: Vec::new(),
        }
    }
}

/// Load state; a missing or unreadable file yields empty state.
pub fn load_state() -> State {
    let path = state_path();
    match fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
        Err(_) => State::default(),
    }
}

/// Write state atomically under the council directory.
pub fn save_state(state: &State) -> io::Result<()> {
    let dir = council_dir();
    fs::create_dir_all(&dir)?;
    let json = serde_json::to_string_pretty(state).map_err(io::Error::other)?;
    let tmp = dir.join(format!("state.json.tmp.{}", std::process::id()));
    fs::write(&tmp, format!("{json}\n"))?;
    fs::rename(&tmp, state_path())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_state_is_empty() {
        let s = State::default();
        assert!(s.seen_models.is_empty());
        assert_eq!(s.refresh_count, 0);
        assert_eq!(s.schema, 1);
    }

    #[test]
    fn state_roundtrips_through_json() {
        let s = State {
            last_refresh: "2026-12-18".into(),
            seen_models: vec!["liquid/lfm-3-1.7b:free".into()],
            openrouter_models: vec![ModelInfo {
                id: "liquid/lfm-3-1.7b:free".into(),
                name: "Liquid: LFM3-1.7B (free)".into(),
                context_length: 262_144,
            }],
            ..State::default()
        };
        let text = serde_json::to_string(&s).unwrap();
        let back: State = serde_json::from_str(&text).unwrap();
        assert_eq!(back.seen_models, s.seen_models);
        assert_eq!(back.openrouter_models, s.openrouter_models);
    }

    #[test]
    fn partial_json_fills_defaults() {
        let s: State = serde_json::from_str(r#"{"refresh_count": 2}"#).unwrap();
        assert_eq!(s.refresh_count, 2);
        assert_eq!(s.schema, 1);
        assert!(s.openrouter_models.is_empty());
    }
}
