<div align="center">

<pre>
█▀▀ █▀█ █▀▀ █▀▀ ░ █▀▀ █▀█ █░█ █▄░█ █▀▀ ▀█▀ █ █░░
█░░ █▀▄ ██▄ ██▄ ░ █▄▄ █▄█ █▄█ █░▀█ █▄▄ ░█░ █ █▄▄
</pre>

**Today's free LLMs, on your phone, and a council over every free seat.**

[![Rust](https://img.shields.io/badge/rust-2021-orange?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org)
[![CI](https://img.shields.io/github/actions/workflow/status/hunterlaidlawwork/free-council-rs/ci.yml?branch=main&style=flat-square&label=CI)](https://github.com/hunterlaidlawwork/free-council-rs/actions/workflows/ci.yml)
[![license](https://img.shields.io/badge/license-MIT-blue?style=flat-square)](LICENSE)
[![platform](https://img.shields.io/badge/platform-Linux%20x86__64-9aa7b4?style=flat-square&logo=linux&logoColor=white)](#requirements)
[![Hermes](https://img.shields.io/badge/seats-Hermes%20profiles-8a5cf6?style=flat-square)](https://hermes-agent.nousresearch.com/docs)
[![free models](https://img.shields.io/badge/models-free%20tier-2ea043?style=flat-square)](https://openrouter.ai)
[![version](https://img.shields.io/badge/version-0.1.0-informational?style=flat-square)](https://github.com/hunterlaidlawwork/free-council-rs/releases/latest)

<img src="docs/img/header.png" alt="free-council: today's free LLMs, on your phone, straight into your council" width="760">

</div>

---

## What this part is

**What:** One Rust binary that refreshes free LLM providers and models daily, serves a token-gated phone page that pastes keys into ~/.hermes/.env, pins ready seats as Hermes profiles and runs parallel councils across free seats with receipts.
**Why:** Free tiers change every week; this keeps current free models, keys and parallel second opinions up to date without paid APIs or fake consensus.
**Interfaces:** CLI `free-council refresh`, `free-council daily`, `free-council serve [--port 8787 --bind 127.0.0.1] [--token TOKEN]`, `free-council seats list|sync` ...; HTTP `http://127.0.0.1:8787/t/<token> (token-gated page)`, `POST http://127.0.0.1:8787/t/<token>/key (save a key)`, `host unit example: free-council serve --port 37905 --bind 0.0.0.0`; plugins agent skill free-council
**Health:** `free-council seats list`
**Depends on:** none · **Used by:** researcher-loop-rs, powerkit-android, hermes-tui-rs, audit-agent-rs · self-description: `stack-part.json`

## About

Free LLM tiers change every week. One provider retires its free plan, another resets its
daily limit, and a new `:free` model shows up on OpenRouter. Checking all of that by hand,
then getting the key onto whichever machine runs your agent, is the boring part.

`free-council` is one Rust binary that does it.

### What you get

- **Daily free-model refresh** — `refresh` reads OpenRouter `:free` models and 13 curated free-tier providers, diffs against state, and writes `today.md` with `NEW` markers.
- **Phone page that accepts keys** — `serve` prints a token URL. Paste a key: it lands in `~/.hermes/.env` (mode 0600), replies `saved PROVIDER_API_KEY ending ...abcd`, never logs the value.
- **Ready seats** — `seats list` shows providers you can call now (env key present, or keyless OVHcloud answering); `seats sync` pins each ready seat as a Hermes profile.
- **Parallel council with receipts** — every ready seat is asked on its own thread; 429/404/500/empty falls to the next free model id; every attempt is written to a timestamped receipt.
- **No fake consensus** — fewer than two answers prints `SINGLE-MODEL`; two or more print a deterministic synthesis (opening sentence per seat + literal-match check), never a model-judged summary.

## Quick start

```sh
git clone https://github.com/hunterlaidlawwork/free-council-rs.git
cd free-council-rs
./install.sh                  # build, install ~/.local/bin/free-council, copy the skill

free-council refresh          # OpenRouter :free models + 13 verified free-tier providers -> today.md
free-council serve            # token-gated mobile page: sign-up links + API-key paste form
free-council seats list       # which providers you can call right now, with their free model ids
free-council council "Say hi in five words" --max-seats 3
```

The page saves a pasted key straight into `~/.hermes/.env` with mode 0600, shows only
`saved GOOGLE_API_KEY ending ...abcd`, and never logs or echoes the value. The council asks
every ready seat in parallel, stores a timestamped receipt, and prints `SINGLE-MODEL` whenever
fewer than two seats answer — a lone answer is never dressed up as a consensus.

## Get the whole stack

Four core Rust repos work together; each covers a different job. Optional add-ons plug into the
same profiles, keys and receipts.

| Repo | Why it matters |
|---|---|
| **[hermes-powerkit](https://github.com/hunterlaidlawwork/hermes-powerkit)** | Setup and orchestration: `setup` writes the merged SOUL and working rules, consolidates skills, builds focused profiles (`new-profile`, `build-agents`), flips the token ON/OFF switch, runs the hub on **:8788** and the egui app. |
| **[littlebit-hermes-rs](https://github.com/hunterlaidlawwork/littlebit-hermes-rs)** | Per-profile tiny local models: builds and verifies a pack from each Powerkit profile, compounds packs, distills a dataset and serves tiny models multi-seat (`littlebit multi`). |
| **[lobby-multiplayer-rs](https://github.com/hunterlaidlawwork/lobby-multiplayer-rs)** | Multi-agent build board: atomic claims, fenced worktrees, one gate to `main`, and `lobby group ask` with auto effort, peer asks and a chaired synthesis. |
| **[free-council-rs](https://github.com/hunterlaidlawwork/free-council-rs)** | Tracks free LLM providers and models daily, serves a phone page that pastes keys into `~/.hermes/.env`, pins seats as Hermes profiles and runs parallel councils across free seats. |

Add-ons:

| Repo | Why it matters |
|---|---|
| **[lobby-hub-rs](https://github.com/hunterlaidlawwork/lobby-hub-rs)** | In-app group hub on **:8790**: Lobby Group page plus Hermes Desktop and dashboard plugins that call `lobby group ask`. |
| [hermes-tui-rs](https://github.com/hunterlaidlawwork/hermes-tui-rs) | Terminal front-end for the Hermes stack — clean-room Rust ratatui TUI: streaming Hermes chat, tool cards, @file mentions, stack panel. |
| [researcher-loop-rs](https://github.com/hunterlaidlawwork/researcher-loop-rs) | Free research cron (BluePages skills, arXiv, OpenAlex, Crossref, PubMed, HF, GitHub, Wikipedia) feeding LittleBit datasets. |

One command installs the three core tools that ship together (powerkit, lobby, littlebit):

```sh
git clone https://github.com/hunterlaidlawwork/hermes-powerkit ~/projects/hermes-powerkit
cd ~/projects/hermes-powerkit
./install-stack.sh          # builds powerkit, then setup builds lobby + littlebit and wires skills
hermes-powerkit setup       # SOUL, rules, skills, config, plugins, LSP — asks where files go
```

Or install each repo by hand, then wire them with `hermes-powerkit setup`:

```sh
# 1. hermes-powerkit — setup, orchestration, hub :8788, egui app, token switch
git clone https://github.com/hunterlaidlawwork/hermes-powerkit ~/projects/hermes-powerkit
cd ~/projects/hermes-powerkit && cargo build --release
install -m755 target/release/hermes-powerkit ~/.local/bin/hermes-powerkit

# 2. littlebit-hermes-rs — packs, distillation, multi-seat tiny models
git clone https://github.com/hunterlaidlawwork/littlebit-hermes-rs ~/projects/littlebit-hermes-rs
cd ~/projects/littlebit-hermes-rs && ./install.sh

# 3. lobby-multiplayer-rs — multi-agent board + lobby group ask
git clone https://github.com/hunterlaidlawwork/lobby-multiplayer-rs ~/projects/lobby-multiplayer-rs
cd ~/projects/lobby-multiplayer-rs && ./install.sh

# 4. free-council-rs — free LLM tracker, phone key page, councils
git clone https://github.com/hunterlaidlawwork/free-council-rs ~/projects/free-council-rs
cd ~/projects/free-council-rs && ./install.sh

# 5. lobby-hub-rs (add-on) — in-app group hub on :8790
git clone https://github.com/hunterlaidlawwork/lobby-hub-rs ~/projects/lobby-hub-rs
cd ~/projects/lobby-hub-rs && ./install.sh

hermes-powerkit setup       # wire Hermes: SOUL, rules, skills, profiles, config
```

Checks: `littlebit --root ~/.local/share/littlebit packs verify` and
`curl -sS http://127.0.0.1:8790/health`.

<p align="center">
  <img src="docs/img/page-top.png" alt="Free Council mobile page: today's suggestions with NEW badges" width="300">
  <img src="docs/img/page.png" alt="Free Council provider card: sign-up link, free model ids and API-key paste form" width="300">
</p>

## What one refresh found (2026-12-18)

<p align="center"><img src="docs/img/refresh.png" alt="free-council refresh output: 14 free OpenRouter models, 13 providers" width="720"></p>

- **14 free OpenRouter models** that produce text and cost `$0` per prompt, completion and
  request (the `:free` set plus `openrouter/free`). Per-request-billed entries such as
  `google/lyria-*` are excluded.
- **13 curated providers** with a real free path and verified URLs: OpenRouter, Google AI
  Studio, Groq, NVIDIA NIM, Cloudflare Workers AI, SambaNova, Z.ai, Requesty, Vercel AI
  Gateway, OVHcloud AI Endpoints (keyless), Cohere, Scaleway and Cerebras.
- **No dead free tiers.** GitHub Models, Mistral, Hugging Face router credits, Together,
  DeepInfra and OpenCode Zen are left out because their free tiers had ended.

State is diffed on every run, so `today.md` tells you what is new today:

```
OpenRouter free models: 14 (14 new today)
Providers tracked: 13 (13 new today)
  + liquid/lfm-3-1.7b:free — LiquidAI: LFM3-1.7B (free) (context 262k)
  ...
```

## Seats and the council

A **seat** is a provider the binary can call right now: its env var is present in
`~/.hermes/.env` (or a fallback profile's `.env`) and it has a free model id, or
it is keyless (OVHcloud) and its `/models` endpoint answers.

<p align="center"><img src="docs/img/seats.png" alt="free-council seats list: 3 ready seats of 13 providers" width="720"></p>

```sh
free-council council "Say hi in five words" --max-seats 3 --timeout 90
free-council council "Why are free seats cheap?" --done "names one provider cost detail" --max-rounds 4 --budget-tokens 20000 --json
```

Each seat is asked on its own thread. If a free model answers 429, 404, 500 or an empty
body, the seat moves on to its next free model id (three tries, bounded by `--timeout`);
401/402/403 stop at once. Every attempt is recorded in
`~/.hermes/free-council/receipts/<UTC timestamp>.json`; a new file is created each run, never
an overwrite.

**Until done (loop), budgeted.** `--until-done` or `--done "<criteria>"` adds a chair pass (the
first successful seat of each round) that synthesises the answers and ends with
`VERDICT: DONE|CONTINUE`, `GAPS:` and `NEXT:`. Prompts carry only a compact shared brief (goal,
criteria, seat list, capped prior-findings digest ≤ `--digest-chars` = 1200 chars, and the context
file clipped into the brief on round 1) plus gaps/task on later rounds — never full transcripts.
On CONTINUE only the seats named in `NEXT` (matched by provider id or name; otherwise the
previous ok seats) run again. Stops on DONE or a cap: `--max-rounds` (4), `--budget-tokens`
(estimated chars/4 across all prompts+answers), `--max-seconds` (600); `stopped_reason` is
`done|max_rounds|budget|timeout|no_answer`. `--json` prints the receipt JSON with per-round
metrics (`rounds[].selected[].est_tokens_in/out`, `ms`, `chair.verdict/gaps/next/stopped_reason`,
`totals`) and a `metrics` object; receipts gain `until_done`, `stopped_reason`, `final_answer`,
`rounds[]` and `totals` while keeping the legacy `results` fields. Non-loop runs still make one
call per seat (no chair call) and print the deterministic synthesis.

<p align="center"><img src="docs/img/council.png" alt="free-council council: 3 seats, 2 answered, deterministic synthesis" width="720"></p>

With two or more answers the council prints a deterministic synthesis: the opening sentence
of each answer, attributed to its seat, plus a literal-match check. No model is asked to
summarise the others and agreement is never inferred. With fewer than two answers:

<p align="center"><img src="docs/img/single.png" alt="free-council council: SINGLE-MODEL banner when only one seat answered" width="720"></p>

That is a real run from this machine on 2026-12-18: OpenRouter answered HTTP 200 (after
falling back from two rate-limited Gemma models to `liquid/lfm-3-1.7b:free`); the Google AI
Studio key in this environment returns HTTP 402 "prepayment credits are depleted"; OVHcloud's
keyless endpoint answered HTTP 200. Two of three seats answered, so the synthesis ran for
three seats and the two-seat run correctly printed `SINGLE-MODEL`.

## Today's suggestions on your phone

`free-council serve` prints a URL with a token:

```sh
free-council serve --port 8787 --bind 127.0.0.1
# free-council page: http://127.0.0.1:8787/t/<token>
```

Every route requires that token; anything else returns 404. The page is one self-contained
HTML document (inline CSS, no scripts, no external fonts or images):

- today's new free providers to sign up for, and today's new free models, with `NEW` badges;
- a card per provider: sign-up link, API-key page link, free notes, free model ids, sign-up
  steps, key status;
- a password-style paste form per provider. `POST /t/<token>/key` validates the provider and
  key, writes or replaces `<ENV_VAR>=<key>` in `~/.hermes/.env` (created if missing, mode
  0600, other lines untouched), and answers `saved GROQ_API_KEY ending ...9876`.

Every response carries `Cache-Control: no-store`, `Referrer-Policy: no-referrer`,
`Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; form-action 'self'; base-uri 'none'`,
`X-Frame-Options: DENY` and `X-Content-Type-Options: nosniff`.

No Signal push is needed for a daily nudge if the box has Hermes Signal credentials in the
default profile: `hermes send --to signal "..."` or
`hermes cron create '0 9 * * *' "Run free-council daily" --deliver signal`. On the LAN, bind
`--bind 0.0.0.0` and open the token URL on the phone instead (plain HTTP, trusted LAN only).

## Seats as Hermes profiles

`free-council seats sync` pins one Hermes profile per ready seat:

```sh
hermes profile create free-openrouter --no-skills --no-alias --no-credentials
hermes -p free-openrouter config set model.provider custom
hermes -p free-openrouter config set model.base_url https://openrouter.ai/api/v1
hermes -p free-openrouter config set model.default liquid/lfm-3-1.7b:free
hermes -p free-openrouter config set model.api_mode chat_completions
hermes -p free-openrouter config set model.key_env OPENROUTER_API_KEY
# plus OPENROUTER_API_KEY=<key> in ~/.hermes/profiles/free-openrouter/.env (0600)
```

That is exactly what the command runs for each ready seat (skipping `profile create` when
the profile directory already exists). Named Hermes profiles do not read the default
profile's `.env`, so the key is copied into the profile's own `.env`; receipts and
`seats.json` never contain key values.

## Install

```sh
./install.sh
```

Builds the release binary with cargo, installs `~/.local/bin/free-council`, and copies
`skills/autonomous-ai-agents/free-council/SKILL.md` to
`~/.agents/skills/autonomous-ai-agents/free-council`. Without cargo (or if the build fails)
it downloads the Linux x86_64 binary for this version from the GitHub release and checks it
against `SHA256SUMS.txt`. `PREFIX` and `SKILLS_DIR` override the destinations.

From a checkout:

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo fmt --all --check
cargo build --release --locked
```

## Schedule

```cron
0 9 * * * free-council daily >> ~/.hermes/free-council/daily.log 2>&1
```

`free-council daily` refreshes and prints what to sign up for today:

<p align="center"><img src="docs/img/daily.png" alt="free-council daily output with today's suggestions" width="720"></p>

## Files it owns

| Path | What it is |
| --- | --- |
| `~/.hermes/free-council/state.json` | seen models/providers, last refresh, cached OpenRouter free list |
| `~/.hermes/free-council/today.md` | daily digest: new models, new providers, all links |
| `~/.hermes/free-council/seats.json` | last seat list and synced profile names (no keys) |
| `~/.hermes/free-council/receipts/<timestamp>.json` | one council receipt per run |
| `~/.hermes/.env` | keys pasted through the page; only the matching line is changed |

## Limitations

- The page is HTTP, not HTTPS. Keep it on `127.0.0.1` or a trusted LAN and treat the token
  in the URL as a password.
- Google AI Studio models are free only while the key's project has free-tier quota; a key
  whose prepayment credits are depleted returns 402 and the council records that failure.
- OpenRouter free models are frequently rate-limited upstream; the seat fallback retries up
  to three free model ids, and `tried` in the receipt shows what was attempted.
- Reasoning models can spend all 400 `max_tokens` thinking. Their reasoning trace is stored
  and labelled `[reasoning trace: no final content within max_tokens 400]` instead of being
  presented as an answer.
- Providers with no public free model ids (Cohere, Scaleway, Cerebras, Vercel AI Gateway)
  appear on the page and in `seats list` with their key status, but are not callable seats
  until a model id is added to the catalog.
- The page does not create Hermes profiles; run `free-council seats sync`.

## Requirements

- **Linux x86_64** for the prebuilt binary; source builds need Rust stable on a Unix OS (the key
  writer uses `std::os::unix` file modes).
- **Rust stable** with `clippy` and `rustfmt` for source builds; `sh` and `curl` for `install.sh`.
- **`hermes`** on `PATH` only for `seats sync` and `daily` Signal delivery; `refresh`, `seats list`,
  `serve` and `council` work without it.
- Network access to OpenRouter and the curated provider endpoints for `refresh`, `seats` and
  `council`; a token URL for `serve` (HTTP, keep it on `127.0.0.1` or a trusted LAN).
- `~/.hermes/.env` is created on first paste if missing.

## Tests

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo fmt --all --check
sh -n install.sh
sh -n examples/demo.sh
```

CI ([`.github/workflows/ci.yml`](.github/workflows/ci.yml)) runs those gates, builds the release
binary and smoke-checks `--help` for `free-council`, `serve` and `council`;
[`.github/workflows/audit.yml`](.github/workflows/audit.yml) runs `cargo audit` weekly;
[`.github/workflows/release.yml`](.github/workflows/release.yml) publishes the Linux x86_64 binary
and `SHA256SUMS.txt` on `v*` tags.

## Docs

- [User manual](docs/MANUAL.md)
- [Architecture](ARCHITECTURE.md)
- [Contributing](CONTRIBUTING.md)
- [Security](SECURITY.md)
- [Changelog](CHANGELOG.md) · [Release notes](RELEASE_NOTES.md)

## License

MIT — see [LICENSE](LICENSE).

README presentation inspired by [@noname-tools/noname](https://github.com/noname-tools/noname). Not affiliated.