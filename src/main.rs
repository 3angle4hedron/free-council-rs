//! free-council: daily free LLM tracker, key-paste page and parallel free-model council.

mod catalog;
mod council;
mod date;
mod envfile;
mod model;
#[path = "../rattle/twin/src/policy.rs"]
mod policy;
mod seats;
mod server;
mod state;

use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "free-council",
    version,
    about = "Track free LLM models and providers, paste keys on your phone, and council across free seats"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Fetch OpenRouter free models, merge the curated free providers, write state.json and today.md
    Refresh,
    /// Serve the token-gated mobile page with today's suggestions, sign-up links and API-key forms
    Serve {
        /// Port to listen on
        #[arg(long, default_value_t = 8787)]
        port: u16,
        /// Bind address (127.0.0.1 is local-only; 0.0.0.0 exposes the token URL on your LAN)
        #[arg(long, default_value = "127.0.0.1")]
        bind: String,
        /// Page token (8-128 chars of letters, digits, '-', '_', '.'). Generated when omitted.
        #[arg(long)]
        token: Option<String>,
    },
    /// List seats (providers with a key or a keyless endpoint) or pin a Hermes profile per seat
    Seats {
        #[command(subcommand)]
        action: SeatsAction,
    },
    /// Ask every ready seat in parallel, save receipts, and report SINGLE-MODEL unless 2+ seats answer
    Council {
        /// Question sent to every seat
        question: String,
        /// Optional file whose text is appended to the question as context
        #[arg(long)]
        context: Option<PathBuf>,
        /// Use at most N seats (catalog order)
        #[arg(long)]
        max_seats: Option<usize>,
        /// Per-seat timeout in seconds
        #[arg(long, default_value_t = 45)]
        timeout: u64,
        /// print the receipt JSON (with metrics) instead of the human summary
        #[arg(long)]
        json: bool,
        /// loop rounds until the chair verdict is DONE or a cap is hit
        #[arg(long)]
        until_done: bool,
        /// acceptance criteria for the until-done loop; implies --until-done
        #[arg(long, default_value = "")]
        done: String,
        /// maximum rounds when --until-done is on
        #[arg(long, default_value_t = 4)]
        max_rounds: usize,
        /// estimated token cap across all prompts and answers (0 = no cap)
        #[arg(long, default_value_t = 0)]
        budget_tokens: u64,
        /// cap the compact shared brief in characters
        #[arg(long, default_value_t = 1200)]
        digest_chars: usize,
        /// overall time cap for the whole council run, in seconds
        #[arg(long, default_value_t = 600)]
        max_seconds: u64,
    },
    /// Refresh and print today's new free suggestions
    Daily,
}

#[derive(Subcommand)]
enum SeatsAction {
    /// Show ready and missing seats with their free model ids
    List,
    /// Create and configure one Hermes profile (`free-<provider>`) per ready seat
    Sync,
}

fn main() {
    let cli = Cli::parse();
    let code = match cli.command {
        Command::Refresh => cmd_refresh(false),
        Command::Daily => cmd_refresh(true),
        Command::Serve { port, bind, token } => server::run(port, &bind, token),
        Command::Seats { action: SeatsAction::List } => cmd_seats_list(),
        Command::Seats { action: SeatsAction::Sync } => cmd_seats_sync(),
        Command::Council {
            question,
            context,
            max_seats,
            timeout,
            json,
            until_done,
            done,
            max_rounds,
            budget_tokens,
            digest_chars,
            max_seconds,
        } => council::run(&council::CouncilOpts {
            question,
            context_file: context.as_deref().and_then(|p| p.to_str()).map(String::from),
            max_seats,
            timeout_secs: timeout,
            json,
            until_done,
            done,
            max_rounds,
            budget_tokens,
            digest_chars,
            max_seconds,
        }),
    };
    std::process::exit(code);
}

fn cmd_refresh(daily: bool) -> i32 {
    let outcome = model::refresh();
    model::print_summary(&outcome);
    if daily {
        model::print_daily_suggestions(&outcome);
    }
    if !state::state_path().exists() || !state::today_path().exists() {
        eprintln!("error: could not write state files under {}", state::council_dir().display());
        return 1;
    }
    if outcome.fetched_ok {
        0
    } else {
        1
    }
}

fn cmd_seats_list() -> i32 {
    let st = state::load_state();
    let providers = catalog::providers(&st.openrouter_models);
    let resolved = seats::resolve(&providers);
    seats::print_seats(&resolved);
    if let Err(e) = seats::save_seats(&resolved) {
        eprintln!("warning: could not write {}: {e}", state::seats_path().display());
        return 1;
    }
    0
}

fn cmd_seats_sync() -> i32 {
    let st = state::load_state();
    let providers = catalog::providers(&st.openrouter_models);
    let mut resolved = seats::resolve(&providers);
    let failures = seats::sync(&mut resolved);
    if failures > 0 {
        1
    } else {
        0
    }
}
