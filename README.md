# free-council

**Today's free LLMs, on your phone, and a council over every free seat.**

<br>

[![ci](https://img.shields.io/github/actions/workflow/status/hunterlaidlawwork/free-council-rs/ci.yml?branch=main&label=ci)](https://github.com/hunterlaidlawwork/free-council-rs/actions/workflows/ci.yml) [![license: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE) [![version 0.1.0](https://img.shields.io/badge/version-0.1.0-informational.svg)](https://github.com/hunterlaidlawwork/free-council-rs/releases/latest)

<p align="center"><img src="docs/img/header.png" alt="free-council: today's free LLMs, on your phone, straight into your council" width="720"></p>

Free LLM tiers change every week. One provider retires its free plan, another resets its
daily limit, and a new `:free` model shows up on OpenRouter. Checking all of that by hand,
then getting the key onto whichever machine runs your agent, is the boring part.

`free-council` is one Rust binary that does it:

```sh
free-council refresh          # OpenRouter :free models + 13 verified free-tier providers -> today.md
free-council serve            # token-gated mobile page: sign-up links + API-key paste form
free-council seats list       # which providers you can call right now, with their free model ids
free-council council "Say hi in five words" --max-seats 3
```

The page saves a pasted key straight into `~/.hermes/.env` with mode 0600, shows only
`saved GOOGLE_API_KEY ending ...abcd`, and never logs or echoes the value. The council asks
every ready seat in parallel, stores a timestamped receipt, and prints `SINGLE-MODEL` whenever
fewer than two seats answer — a lone answer is never dressed up as a consensus.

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
`~/.hermes/.env` (or the `eni` profile's `.env` as fallback) and it has a free model id, or
it is keyless (OVHcloud) and its `/models` endpoint answers.

<p align="center"><img src="docs/img/seats.png" alt="free-council seats list: 3 ready seats of 13 providers" width="720"></p>

```sh
free-council council "Say hi in five words" --max-seats 3 --timeout 90
```

Each seat is asked on its own thread. If a free model answers 429, 404, 500 or an empty
body, the seat moves on to its next free model id (three tries, bounded by `--timeout`);
401/402/403 stop at once. Every attempt is recorded in
`~/.hermes/free-council/receipts/<UTC timestamp>.json`; a new file is created each run, never
an overwrite.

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

## Docs

- [User manual](docs/MANUAL.md)
- [Architecture](ARCHITECTURE.md)
- [Contributing](CONTRIBUTING.md)
- [Security](SECURITY.md)
- [Changelog](CHANGELOG.md) · [Release notes](RELEASE_NOTES.md)

## License

MIT — see [LICENSE](LICENSE).
