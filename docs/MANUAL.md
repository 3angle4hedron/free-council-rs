# free-council manual

`free-council` tracks free LLM models and providers, serves a token-gated mobile page that
saves pasted API keys into `~/.hermes/.env`, lists callable seats, and runs a parallel
council over those seats with receipts.

```
free-council <command>

Commands:
  refresh    Fetch OpenRouter free models, merge curated providers, write state.json and today.md
  serve      Serve the token-gated mobile page with sign-up links and API-key forms
  seats      List seats or pin one Hermes profile per seat (list | sync)
  council    Ask every ready seat in parallel, save receipts, report SINGLE-MODEL if < 2 answer
  daily      refresh plus today's new free suggestions
```

Run `free-council <command> --help` for flags. The binary has no runtime other than itself.

## 1. refresh

```sh
free-council refresh
```

- Fetches `https://openrouter.ai/api/v1/models` (no auth). Override with
  `FREE_COUNCIL_OPENROUTER_MODELS_URL` for a mirror or a test server.
- Keeps entries whose `pricing.prompt` and `pricing.completion` are zero, whose
  `pricing.request` (if present) is zero, and whose `architecture.output_modalities`
  contains `text`. This yields the `:free` models plus `openrouter/free` and excludes
  per-request-billed entries such as `google/lyria-4`.
- Merges the curated catalog (13 providers, `src/catalog.rs`) with OpenRouter's live free
  ids.
- Diffs against the previous state: model ids never seen before are "new today"; provider
  ids never seen before are "new today".
- Writes `~/.hermes/free-council/state.json` and `~/.hermes/free-council/today.md`.
- Prints a summary. Exits 1 when the OpenRouter fetch fails, after still writing state and
  `today.md` with a warning line (the last cached OpenRouter list is kept).

`today.md` contains: refresh counts, new free models, new free providers with sign-up links,
all free OpenRouter models with context lengths, a table of every provider with sign-up and
API-key links, and unauthenticated discovery sources (models.dev, providers.dev, Requesty,
OVHcloud).

## 2. serve

```sh
free-council serve [--port 8787] [--bind 127.0.0.1] [--token TOKEN]
```

- Default bind `127.0.0.1`. `--bind 0.0.0.0` exposes the page on the LAN: plain HTTP, so use
  it only on a trusted network and treat the token as a password.
- `--token` must be 8-128 characters of ASCII letters, digits, `-`, `_`, `.`. Without it a
  random 32-hex token is read from `/dev/urandom`.
- Startup prints `free-council page: http://<bind>:<port>/t/<token>`. With `--port 0` the
  kernel picks a free port and the printed URL has the actual one.
- Request log lines redact the token (`GET /t/*** -> 200`). Request bodies, form values and
  keys are never logged.

Routes (every other path returns 404):

| Method | Path | Result |
| --- | --- | --- |
| GET | `/t/<token>` or `/t/<token>/` | 200 HTML page |
| POST | `/t/<token>/key` | form save; 200 HTML page with masked flash, or 400 / 413 / 500 text |
| other methods on those paths | | 405 |
| anything else | | 404 `Not found` |

### The page

One self-contained HTML document: inline `<style>` only, no scripts, no external styles or
fonts. Sections:

1. Header: date, free OpenRouter model count, new count, provider count, keyed count.
2. **Today's suggestions**: new providers to sign up for (links jump to their card) and new
   free model ids.
3. **Providers**: one card each with `NEW` badge when new, key status pill, free notes,
   `Sign up` and `API key page` links, env var and base URL, free model ids (with `NEW`
   badges), collapsible sign-up steps, and for keyed providers a form posting to
   `/t/<token>/key`.
4. **All free OpenRouter models**: chips with context length and `NEW` badges.
5. Footer: version and the no-external-assets note.

If no refresh has run, the page shows a warning and the cards still render so a key can be
saved before the first refresh.

### POST /t/<token>/key

`Content-Type: application/x-www-form-urlencoded` body, at most 16 KiB:

| Field | Required | Meaning |
| --- | --- | --- |
| `provider` | yes | provider id from the catalog (e.g. `groq`) |
| `api_key` | yes | the key; trimmed, max 4096 bytes, ASCII, no whitespace/control/quote/backslash |

Behaviour:

1. Unknown provider → 400 `unknown provider id`.
2. Keyless provider (OVHcloud) → 400 `... needs no key; nothing to save`.
3. Invalid key → 400 `invalid api_key: <reason>`; the value is never echoed.
4. Writes `~/.hermes/.env` with `upsert_var`: the matching `KEY=...` line is replaced in
   place (including `export KEY=...` form), all other lines are preserved byte for byte, and
   the file ends up mode 0600 (created with 0600 if missing). The write goes through a temp
   file and rename.
5. Answers 200 with the page and a flash: `saved <ENV_VAR> ending ...abcd` (or `updated ...`
   when a line was replaced). Only the last four characters appear; keys of four characters
   or fewer show `...` only.
6. Header/token scope: the flashed key is never stored anywhere except the `.env` line.
   `receipts/`, `seats.json`, `state.json`, `today.md` and stdout never contain key values.

Example with curl (the response contains only the masked suffix):

```sh
curl -sS -X POST "http://127.0.0.1:8787/t/$TOKEN/key" \
  -H 'Content-Type: application/x-www-form-urlencoded' \
  --data-urlencode 'provider=groq' --data-urlencode "api_key=$GROQ_API_KEY" | grep -o 'saved [A-Z_]* ending \.\.\.[a-z0-9]*'
```

### Headers on every response (including 404 and errors)

```
Cache-Control: no-store
Referrer-Policy: no-referrer
Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; form-action 'self'; base-uri 'none'
X-Frame-Options: DENY
X-Content-Type-Options: nosniff
```

Redirects are never issued, so a key-bearing POST never leaves a Referer; the HTML also sets
`<meta name="referrer" content="no-referrer">`. The token check compares bytes in constant
time, and a wrong token is a 404, indistinguishable from an unknown path.

## 3. seats

```sh
free-council seats list
free-council seats sync
```

A seat is a provider that can be called now. Resolution order for keyed providers:

1. `~/.hermes/.env` — the provider's env var, then its alternates
   (Google AI Studio: `GOOGLE_API_KEY`, then `GEMINI_API_KEY`).
2. `~/.hermes/profiles/default/.env` — same order (fallback; lets a key stored by the `default`
   profile count).

A keyed provider is **READY** when the key exists, every extra env var exists (Cloudflare
needs `CLOUDFLARE_ACCOUNT_ID`; its base URL substitutes `{account_id}` from that value),
the base URL has no unresolved `{account_id}`, and at least one free model id is listed.
Otherwise the reason is shown: `no key (GROQ_API_KEY)`, `key present, no free model id
listed`, `key present, missing CLOUDFLARE_ACCOUNT_ID`.

A keyless provider (OVHcloud AI Endpoints) is **READY** when `GET <base>/models` answers
within 3 seconds (`no key needed`). It gets `Authorization` only when a key exists; the
public endpoint needs none.

`seats list` prints the table and writes `~/.hermes/free-council/seats.json`. Key values are
never written to `seats.json`; only the env var name, its source label (`.hermes/.env` or
`.hermes/profiles/default/.env`) and readiness are recorded.

### seats sync

For each ready seat (catalog order), with `HERMES_BIN` = `hermes` or
`FREE_COUNCIL_HERMES_BIN`:

1. If `~/.hermes/profiles/free-<provider>` does not exist:
   `hermes profile create free-<provider> --no-skills --no-alias --no-credentials`.
2. `hermes -p free-<provider> config set model.provider custom`
3. `hermes -p free-<provider> config set model.base_url <seat base URL>`
4. `hermes -p free-<provider> config set model.default <first free model id>`
5. `hermes -p free-<provider> config set model.api_mode chat_completions`
6. Keyed seats: `config set model.key_env <ENV_VAR>`, then upsert `<ENV_VAR>=<key>` into
   `~/.hermes/profiles/free-<provider>/.env` with mode 0600.

Why the copy: named Hermes profiles read their own `.env`, not the default profile's, so
the seat profile needs the provider key in its own file. Existing profile directories are
reused; commands are idempotent. Failures are reported per seat, `configured` is set false in
`seats.json`, and the command exits 1 if any seat failed.

Example: use the pinned profile directly with Hermes:

```sh
hermes -p free-openrouter -z "Say hi in five words"
```

`seats list` preserves `profile` and `configured` from `seats.json` for matching providers.

## 4. council

```sh
free-council council "<question>" [--context FILE] [--max-seats N] [--timeout SECS]
  [--json] [--until-done] [--done CRITERIA] [--max-rounds 4] [--budget-tokens 0]
  [--digest-chars 1200] [--max-seconds 600]
```

- Builds seats from the current state (run `refresh` first so OpenRouter has model ids).
- Picks ready seats that have at least one model id, in catalog order: openrouter,
  google-ai-studio, groq, nvidia-nim, cloudflare-workers-ai, sambanova, zai, requesty,
  vercel-ai-gateway, ovhcloud-ai-endpoints, cohere, scaleway, cerebras. `--max-seats N`
  truncates the list.
- `--context FILE` appends `\n\nContext:\n<file>` to the question (capped at 120,000
  characters, marked with `[context truncated ...]`). Unreadable file → exit 2.
- No ready seats → message on stderr, exit 2.
- `--json` prints the receipt JSON (with `rounds`, `totals`, `metrics`, `receipt_path`) instead
  of the human summary; keys stay redacted.
- `--until-done` (or `--done "<criteria>"`) loops rounds. Each prompt carries a compact shared
  brief (goal, acceptance criteria, seat names, capped prior-findings digest and round-1 context
  clipped to `--digest-chars`, default 1200) plus gaps and the seat's task on later rounds —
  never full transcripts. The first successful seat of each round is called again as chair and
  must end with `VERDICT: DONE|CONTINUE`, `GAPS:` and `NEXT:`. On CONTINUE only the seats named
  in `NEXT` (provider id or name; fallback: previous ok seats, max 2) run next. Stops on DONE or
  a cap: `--max-rounds` (4), `--budget-tokens` (estimated tokens = chars/4 across all prompts
  and answers; 0 = no cap), `--max-seconds` (overall wall cap, default 600). `stopped_reason` is
  `done|max_rounds|budget|timeout|no_answer`. Non-loop runs make exactly one call per seat and
  keep the deterministic synthesis (no chair call).

Each seat runs on its own thread (`std::thread::scope`). For a seat:

1. POST `<base_url>/chat/completions` with
   `{"model": ..., "messages": [{"role":"user","content": prompt}], "max_tokens": 400}` and
   `Authorization: Bearer <key>` for keyed seats.
2. Answer text is `choices[0].message.content`. If content is empty/null, `reasoning_content`
   or `reasoning` is stored and labelled
   `[reasoning trace: no final content within max_tokens 400] ...`. If both are empty the
   attempt counts as failed (`empty response`).
3. Retry policy: 401/402/403 stop immediately (auth/billing). 404, 408, 429, 400, 5xx,
   transport errors and empty 200 answers move on to the next free model id, up to 3 models
   total, all within the seat's `--timeout` (default 45 s).
4. Every answer and error is passed through `redact(key)` so a provider echoing the key in
   an error body cannot leak it into receipts or stdout.

### Receipt

Saved to `~/.hermes/free-council/receipts/<YYYYMMDDTHHMMSSZ>.json`, created with exclusive
`create_new`; if that name exists the tool adds `-1`, `-2`, ... and never overwrites a
receipt. Fields:

```json
{
  "schema": 1,
  "timestamp_utc": "20261218T074949Z",
  "unix": 1797580189,
  "question": "Say hi in five words",
  "context_chars": 0,
  "seats_total": 3,
  "answered": 2,
  "single_model": false,
  "results": [
    {
      "seat": "openrouter",
      "provider": "OpenRouter",
      "model": "liquid/lfm-3-1.7b:free",
      "ok": true,
      "status": 200,
      "ms": 2447,
      "answer": "Hi",
      "error": null,
      "tried": ["google/gemma-4-26b-a4b-it:free", "google/gemma-4-31b-it:free", "liquid/lfm-3-1.7b:free"]
    }
  ]
}
```

### Output and the SINGLE-MODEL guard

Terminal output: a header, one block per seat (`[i/n] seat · model · HTTP status · ms`, then
the answer excerpt or `ERROR: ...`), then either:

- `answered < 2`: a banner `SINGLE-MODEL` with `Only 1 seat answered — this is ONE model's
  answer, not a consensus.` or `0 seats answered — there is no model answer, and nothing
  here is a consensus.`
- `answered >= 2`: `SYNTHESIS (deterministic — opening sentence of each answer, not a model
  judgement): X of Y seats answered`, one line per answered seat, and either
  `literal match: <a> and <b> opened with the same sentence` for each literal duplicate or
  `No two seats opened with the same sentence. Agreement is not asserted; read the answers
  above.`

No chairman model is called and no agreement is invented. Exit code is 0 once the receipt is
saved (even when seats failed or `SINGLE-MODEL` was printed); exit 1 if the receipt cannot be
written; exit 2 for bad context file or no seats.

## 5. daily

```sh
free-council daily
```

Runs `refresh`, prints the same summary, then prints today's suggestions: new providers with
sign-up links and env vars, new free model ids, and where `today.md` lives. Exit code is that
of `refresh`.

Cron line:

```cron
0 9 * * * free-council daily >> ~/.hermes/free-council/daily.log 2>&1
```

### Phone delivery options

- **Signal through Hermes** (when the default profile has Signal credentials in
  `~/.hermes/.env`):
  `hermes send --to signal "<message>"` sends a message, and
  `hermes cron create '0 9 * * *' "Run free-council daily and summarize new free models" --deliver signal`
  delivers the run to Signal. Messages must not contain key values.
- **LAN page fallback**: `free-council serve --bind 0.0.0.0 --port 8787` and open the printed
  token URL on the phone's browser; plain HTTP, trusted LAN only.

## Environment overrides

| Variable | Effect |
| --- | --- |
| `HOME` | Base for every path (`$HOME/.hermes/...`) |
| `FREE_COUNCIL_OPENROUTER_MODELS_URL` | Override the OpenRouter models endpoint |
| `FREE_COUNCIL_BASE_URL_<PROVIDER_ID>` | Override one provider base URL; id uppercased with `-` → `_` (e.g. `FREE_COUNCIL_BASE_URL_GOOGLE_AI_STUDIO`) |
| `FREE_COUNCIL_HERMES_BIN` | Hermes binary used by `seats sync` |

## Files

| Path | Written by | Mode |
| --- | --- | --- |
| `~/.hermes/free-council/state.json` | refresh | default |
| `~/.hermes/free-council/today.md` | refresh | default |
| `~/.hermes/free-council/seats.json` | seats list / sync | default |
| `~/.hermes/free-council/receipts/*.json` | council | default |
| `~/.hermes/.env` | serve POST | 0600 |
| `~/.hermes/profiles/free-*/.env` | seats sync | 0600 |

Receipts contain model answers to your questions; treat them as private as the questions.

## Troubleshooting

- **`No ready seats with a free model id`** — run `refresh`, check `seats list`; for OpenRouter
  the model list comes from the last refresh; for Cohere/Scaleway/Cerebras/Vercel there is
  no curated free model id, so those providers are not callable seats yet.
- **Google returns 402** — the key's project has depleted prepayment credits or no free
  quota; create a fresh AI Studio key or use another seat. The receipt records HTTP 402.
- **OpenRouter 429 on every free model** — upstream rate limits; the receipt's `tried` lists
  each model attempted. Retry later or add more seats.
- **`saved ... ending ...`** — the key is in `~/.hermes/.env`; confirm with
  `grep -c '^GROQ_API_KEY=' ~/.hermes/.env` (never print the value).
- **Page 404** — the token in the URL must match exactly (constant-time compare); `/`, `/t/`
  and wrong tokens are all 404 by design.
- **Port in use** — pass `--port 0` to let the kernel pick one; the printed URL shows it.
