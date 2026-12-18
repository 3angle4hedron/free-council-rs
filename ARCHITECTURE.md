# Architecture

One crate, one binary. `free-council` shells out to nothing at runtime (the only optional
subprocess is `hermes` during `seats sync`).

```
src/
  main.rs      clap CLI, dispatch, exit codes
  date.rs      UTC date / timestamp formatting (no time crate)
  catalog.rs   curated 13-provider catalog + discovery sources + base URL overrides
  envfile.rs   .env parsing, key lookup, masking, atomic mode-0600 upsert
  state.rs     paths under ~/.hermes/free-council, state.json, ModelInfo
  model.rs     OpenRouter fetch, free-model filter, diff vs state, today.md
  seats.rs     seat resolution (keys / keyless probe), seats.json, hermes profile sync
  server.rs    tiny_http server, token gate, HTML page, key-paste POST handler
  council.rs   parallel seats, model fallback, deterministic synthesis, receipts
```

## Data flow

```
OpenRouter /api/v1/models ──┐
                            ├─► model::refresh ─► state.json
src/catalog.rs (static)  ───┘                  ─► today.md
                                                   │
                                  ┌────────────────┴─────────────────┐
                                  ▼                                  ▼
                       server::render_page                 seats::resolve
                       (token-gated HTML)                  (key lookup + probe)
                                  │                                  │
                    POST /t/<token>/key                     seats list / sync
                                  ▼                                  ▼
                          ~/.hermes/.env                     council::run
                       (upsert, mode 0600)            (thread::scope, receipts/)
```

### refresh (`model.rs`)

1. Load `state.json` (missing/corrupt ⇒ defaults).
2. Fetch OpenRouter models with ureq (60 s timeout, no auth).
3. `parse_free_models`: keep prompt price 0, completion price 0, request price 0 (if present),
   text in `architecture.output_modalities`; collect id, name, context_length; sort by id,
   dedupe.
4. New models = fetched ids not in `seen_models`. New providers = catalog ids not in
   `seen_providers`. Both sets are stored in state so the page can badge them after the
   process exits.
5. Seen sets are unions; state is written atomically (`state.json.tmp.<pid>` then rename);
   `today.md` is regenerated.
6. On fetch failure: keep cached OpenRouter models, set `fetch_error`, still write state and
   `today.md` with a warning, print the warning, exit 1.

### env files (`envfile.rs`)

- `parse_line_key` accepts `KEY=value`, `export KEY=value`, leading spaces, and single or
  double quoted values; it ignores comments and invalid names.
- `lookup_any(primary, alternates)` checks `~/.hermes/.env` first (primary then alternates),
  then `~/.hermes/profiles/default/.env` (primary then alternates); empty values count as absent.
- `upsert_var` reads the file, replaces the first line matching the key (writing
  `KEY=value`), or appends one; joins lines and always ends with `\n`; writes a temp file in
  the same directory created with mode 0600, renames over the target, chmods 0600 again.
- Values are validated: non-empty, ≤ 4096 bytes, ASCII, no whitespace or control characters,
  no quotes or backslashes. Errors never contain the value.
- `mask_suffix` returns `...` + last 4 chars, or `...` for keys of 4 chars or fewer.
- `seats.json`, `state.json`, receipts and stdout only ever see `KeyHit.source` (a path
  label), `env_var` names and masked suffixes — never `KeyHit.value`, except the `.env`
  upsert and the Authorization header built for a council request.

### seats (`seats.rs`)

`resolve(providers)` builds `Seat` records in catalog order:

- Keyed: `lookup_any`; extra env vars (`CLOUDFLARE_ACCOUNT_ID`) must exist; base URL must not
  still contain `{account_id}`; ≥1 model id; else a human-readable `reason`.
- Keyless: `GET <base>/models` with a 3 s timeout; reachable ⇒ ready with `no key needed`.
- Saved `profile` / `configured` flags from the previous `seats.json` are carried over.

`sync` runs `hermes profile create free-<provider> --no-skills --no-alias --no-credentials`
when the profile directory is absent, four `config set` calls
(`model.provider=custom`, `model.base_url`, `model.default`, `model.api_mode=chat_completions`),
plus `model.key_env` for keyed seats, then writes the key into the profile's `.env` with
`upsert_var`. Hermes is located via `FREE_COUNCIL_HERMES_BIN` or `hermes` on `PATH`.
Subprocess stdout is discarded; only the last non-empty stderr line is quoted in errors.

### server (`server.rs`)

- Token: `--token` validated (8–128 chars `[A-Za-z0-9._-]`) or 16 bytes from `/dev/urandom`
  hex-encoded; hashed time fallback only if urandom is unreadable.
- Routing: path must match `/t/<token>`, `/t/<token>/` or `/t/<token>/key` using a
  constant-time byte compare on the token segment. Everything else is 404. Wrong method on
  those paths is 405.
- `handle_post` reads at most 16 KiB + 1 (413 beyond), parses urlencoded fields, takes the
  last occurrence of `provider` and `api_key`, validates provider/key, upserts
  `~/.hermes/.env`, and re-renders the page with the masked flash.
- `render_page` interpolates only escaped dynamic strings (`esc`) into a static HTML/CSS
  template; the token appears only in the form action. No scripts, no external assets.
- Every response is built by `respond`, which attaches the five security headers from
  `SECURITY_HEADERS` — including 400/404/405/413/500 responses.
- The request loop logs `METHOD redacted_path -> status`; tokens are replaced with `***`.

### council (`council.rs`)

- Seats: `resolve` filtered to `ready && !models.is_empty()`, then `--max-seats`.
- Keys are looked up before threads start (root `.env` first, then default fallback).
- `thread::scope` spawns one thread per seat; results are collected in seat order.
- `ask` = up to 3 calls to `ask_once` on successive model ids within the seat deadline.
  `retryable`: 401/402/403 no; 404/408/429/400/200-without-content/5xx/transport yes.
- `extract_answer`: prefers `choices[0].message.content` (string or array of text parts),
  then `reasoning_content` / `reasoning` with a reasoning-trace label; surfaces `error.message`.
- Answers and error excerpts are redacted against the seat key, clipped (answer 8000 chars,
  error 300 chars) before storage.
- Receipt is saved with `OpenOptions::create_new(true)` in `receipts/`; collisions add `-1`,
  `-2`, ... The timestamp is UTC `YYYYMMDDTHHMMSSZ` from `date::utc_stamp`.
- `synthesis` uses the first sentence-ish of each answer (`opening_sentence`), prints one
  attributed line per answered seat, and counts literal duplicate openings between seats.
  It never makes another model call and never claims agreement.

## Dependencies

| Crate | Why |
| --- | --- |
| `clap` (derive) | subcommands and flags |
| `serde`, `serde_json` | state, receipts, seats, OpenRouter JSON |
| `tiny_http` | blocking single-thread HTTP server with explicit headers |
| `ureq` (json, rustls) | HTTPS client for OpenRouter and provider chat completions |

Time handling is hand-rolled (`date.rs`, Howard Hinnant civil-from-days) so the dependency
tree stays small. `Cargo.lock` is committed; CI runs `--locked`.

## Tests

- 33 unit tests in `src/*` cover date formatting, env parsing/upsert semantics and modes,
  key masking/validation, catalog invariants, free-model filtering, context formatting,
  HTML escaping, form decoding, token checks, answer extraction, redaction, synthesis and
  the retry policy.
- 10 integration tests in `tests/cli.rs` run the real binary with `HOME` pointed at a temp
  directory and local `tiny_http` mock servers for OpenRouter, chat completions and a fake
  `hermes` script. They cover first/subsequent refresh diffs, fetch failure, the full
  serve flow (token gate, security headers, form save, masked response, 404/405/400 paths,
  body limits, `.env` preservation and 0600 mode), seats root + default fallback, seats sync
  commands/profile `.env`, parallel council with receipts (no overwrite, no key leakage),
  SINGLE-MODEL guard, 0/1-answer cases, key redaction in errors, context passing and model
  fallback on 429.
- No test needs the network. Everything external is replaced with env overrides:
  `FREE_COUNCIL_OPENROUTER_MODELS_URL`, `FREE_COUNCIL_BASE_URL_<ID>`,
  `FREE_COUNCIL_HERMES_BIN`.

## Threat notes

- The page has no authentication beyond the bearer token in the path; it is designed for
  localhost or a trusted LAN, not the public internet.
- `.env` is the single source of truth for keys; the server only writes the provider's own
  env var and only through validation + atomic 0600 writes.
- Receipts are plain JSON on disk: they hold answers, not keys.
- The binary runs `hermes` only for `seats sync`, with fixed argument arrays (no shell), and
  passes the key through the profile `.env` file, not through argv.
