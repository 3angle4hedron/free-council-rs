---
name: free-council
description: Track free LLM APIs, paste keys on the phone page, run a free-model council.
---

# free-council

Use when you want today's free LLM models and providers, when a key needs to be saved
without pasting it into chat, or when a question should be asked across several free
seats with receipts.

## Commands

```sh
free-council refresh          # OpenRouter :free models + curated providers -> state.json, today.md
free-council daily            # refresh + print what to sign up for today
free-council serve            # mobile page at http://127.0.0.1:8787/t/<token>
free-council seats list       # providers with a key in ~/.hermes/.env (eni profile as fallback), plus keyless endpoints
free-council seats sync       # one Hermes profile `free-<provider>` per ready seat
free-council council "<q>" --context FILE --max-seats N --timeout SECS
```

State lives in `~/.hermes/free-council/` (`state.json`, `today.md`, `seats.json`,
`receipts/<UTC timestamp>.json`). Never edit these by hand.

## Rules

- Never print, log or commit a key. The page echoes only `saved ENV ending ...last4`.
- `serve` binds `127.0.0.1` by default and every route needs `/t/<token>`; anything else is 404.
  Use `--bind 0.0.0.0` only on a trusted LAN and keep the token private.
- A council prints `SINGLE-MODEL` whenever fewer than two seats answer. That is not a consensus;
  never reword it as one. Receipts are append-only timestamped files.
- `seats sync` writes `model.provider=custom`, `model.base_url`, `model.default` and
  `model.key_env` into the profile and copies the provider key into that profile's own `.env`
  (0600), because named Hermes profiles do not read the default profile's `.env`.
- Keyless seats (OVHcloud AI Endpoints) are ready when their `/models` endpoint answers.
- Providers whose free tiers ended are not listed: GitHub Models, Mistral, Hugging Face router
  credits, Together, DeepInfra, OpenCode Zen.

## Schedule and phone delivery

```cron
0 9 * * * free-council daily >> ~/.hermes/free-council/daily.log 2>&1
```

From the default profile, Signal delivery works with
`hermes send --to signal "free-council: refresh done"` or
`hermes cron create '0 9 * * *' "Run free-council daily and summarize new free models" --deliver signal`.
Fallback: `free-council serve --bind 0.0.0.0 --port 8787` and open the printed URL on the phone.

## Debug hooks

`FREE_COUNCIL_OPENROUTER_MODELS_URL` overrides the OpenRouter models URL.
`FREE_COUNCIL_BASE_URL_<PROVIDER_ID>` overrides a provider base URL (tests use local mocks).
`FREE_COUNCIL_HERMES_BIN` chooses the hermes binary used by `seats sync`.
