# Changelog

## Unreleased

- `council` gains an optional **until-done loop** and budget controls: `--until-done` (implied by
  `--done "<criteria>"`), `--max-rounds 4`, `--budget-tokens 0` (estimated tokens = chars/4 across
  prompts+answers), `--digest-chars 1200`, `--max-seconds 600`. Each round asks its seats in
  parallel; the first successful seat chairs a synthesis ending in `VERDICT: DONE|CONTINUE`,
  `GAPS:` and `NEXT:`; CONTINUE asks only the NEXT-named seats (fallback: previous ok seats) with
  a compact shared brief + gaps, never full transcripts. Stop reasons: `done|max_rounds|budget|
  timeout|no_answer`. `--json` prints the receipt with `metrics`, `rounds[]` (seat, model, ok, ms,
  est_tokens_in/out, chair verdict/gaps/next/stopped_reason, per-round totals), `totals` and
  `receipt_path`; receipts add `until_done`, `stopped_reason`, `final_answer`, `rounds`, `totals`
  and per-run `metrics` while non-loop runs keep one call per seat and deterministic synthesis.
- Tests: 35 unit (verdict parsing, brief cap) + 13 integration (json metrics, until-done loop with
  chair on first successful seat, max_rounds/budget caps) = 48 tests.
- Docs: until-done, budget, json/metrics in README, MANUAL, CHANGELOG and the repo skill.
- Catalog: model ids filled in for the four seats that shipped with an empty list (read live from
  each provider's `GET /v1/models` on 2026-12-19): Vercel AI Gateway (6 models priced at $0),
  Cohere (8 chat ids), Scaleway (6 chat ids), Cerebras (3 ids). `seats list` now reports all 13
  providers ready once their key sits in `~/.hermes/.env`.

## 0.1.0 (18 Dec 2026)

First release. One Rust binary: `free-council`.

- **`refresh`** — fetches OpenRouter `/api/v1/models` (no auth), keeps models whose prompt,
  completion and per-request prices are zero and that emit text (14 on 2026-12-18, including
  `:free` and `openrouter/free`; excludes per-request `google/lyria-*`), merges the curated
  13-provider catalog verified on 2026-12-18 (OpenRouter, Google AI Studio, Groq, NVIDIA NIM,
  Cloudflare Workers AI, SambaNova, Z.ai, Requesty, Vercel AI Gateway, OVHcloud AI Endpoints
  keyless, Cohere, Scaleway, Cerebras), diffs against previously seen ids and writes
  `~/.hermes/free-council/state.json` and `today.md`. Exits 1 with a warning when the fetch
  fails while keeping the cached list.
- **`serve`** — tiny token-gated HTTP server (default `127.0.0.1:8787`), token in the URL
  `/t/<token>`, 404 on anything else, random 32-hex token from `/dev/urandom`, constant-time
  token compare. Mobile-first single-document HTML with inline CSS only (no JS, no external
  assets): today's suggestions with NEW badges, provider cards with sign-up/API-key links,
  free notes, free model ids, sign-up steps, key status, and a password-style key form.
  `POST /t/<token>/key` validates the provider and value, writes or replaces
  `<ENV_VAR>=<key>` in `~/.hermes/.env` (0600, other lines preserved, atomic rename), and
  responds with `saved <ENV> ending ...last4` only. Security headers on every response:
  `Cache-Control: no-store`, `Referrer-Policy: no-referrer`,
  `Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; form-action 'self'; base-uri 'none'`,
  `X-Frame-Options: DENY`, `X-Content-Type-Options: nosniff`. Request log redacts the token.
- **`seats list|sync`** — seats are providers with a key in `~/.hermes/.env` (fallback
  `~/.hermes/profiles/default/.env`, `GOOGLE_API_KEY`/`GEMINI_API_KEY` alternates) plus keyless
  OVHcloud (probed via `/models`). `seats.json` stores status without keys. `sync` creates
  `free-<provider>` Hermes profiles with `--no-skills --no-alias --no-credentials`, sets
  `model.provider=custom`, `model.base_url`, `model.default`, `model.api_mode` and
  `model.key_env`, and copies the key into the profile's own `.env` (0600).
- **`council`** — asks every ready seat in parallel (`std::thread::scope`), OpenAI-compatible
  `/chat/completions`, `max_tokens: 400`, `--context FILE`, `--max-seats N`, `--timeout SECS`.
  Per-seat fallback across up to 3 free model ids on 400/404/408/429/5xx/transport/empty
  answers; 401/402/403 stop immediately. Reasoning-only replies are labelled. Receipts are
  unique timestamped files in `~/.hermes/free-council/receipts/` (exclusive create, never
  overwritten) with seat, provider, model, ok, status, ms, answer/error and `tried`. Prints
  answers and either a deterministic opening-sentence synthesis (no model call, literal
  match check, no invented agreement) or a prominent `SINGLE-MODEL` banner when fewer than
  two seats answered. Keys are redacted from answers and errors.
- **`daily`** — refresh plus today's sign-up suggestions; cron line documented.
- **Repository** — README with badges, hero image and real screenshots from CLI output and
  the live page; `docs/MANUAL.md`; `ARCHITECTURE.md`; `CONTRIBUTING.md`; `SECURITY.md`;
  `RELEASE_NOTES.md`; MIT `LICENSE`; `install.sh` (cargo build or checksum-verified prebuilt
  fallback; installs the binary to `~/.local/bin` and the skill to
  `~/.agents/skills/autonomous-ai-agents/free-council`); `skills/autonomous-ai-agents/free-council/SKILL.md`;
  CI (fmt, clippy `-D warnings`, 43 tests, rustdoc `-D warnings`, release build, shell
  syntax, cargo-deny), weekly `cargo audit`, tag-gated release workflow with `SHA256SUMS.txt`,
  issue/PR templates and Dependabot.
- **Tests** — 33 unit + 10 integration = 43, all offline: mock OpenRouter/chat servers, fake
  `hermes`, isolated temp `HOME`.
