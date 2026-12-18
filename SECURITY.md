# Security

## What free-council touches

| Asset | Access |
| --- | --- |
| `~/.hermes/.env` | read for key lookups; written only by the page's POST handler (one line, mode 0600, atomic rename) |
| `~/.hermes/profiles/default/.env` | read-only fallback for key lookups |
| `~/.hermes/free-council/*` | state, today.md, seats.json, receipts |
| `https://openrouter.ai/api/v1/models` | unauthenticated GET during refresh |
| Provider inference endpoints | POST `/chat/completions` with `Authorization: Bearer <key>` during council |

No telemetry, no analytics, no external assets in the served page, no shell execution of
user input. `seats sync` runs the `hermes` binary with fixed argument arrays.

## Key handling

- **Never logged.** The server's request log prints `METHOD /t/*** -> status`; request bodies
  are not logged. `refresh`, `seats` and `council` print env var **names**, source file
  labels and masked suffixes only.
- **Never echoed.** The POST response shows `saved <ENV_VAR> ending ...abcd` (or `updated
  ...`); keys of ≤ 4 characters show `...`. Validation errors describe the rule, not the
  value.
- **Never stored outside `.env`.** `state.json`, `today.md`, `seats.json`, `receipts/*.json`
  contain no key values. The council redacts each seat's key from answers and error bodies
  before storing or printing them.
- **Written safely.** `upsert_var` validates the env name (`[A-Za-z_][A-Za-z0-9_]*`) and the
  value (ASCII, ≤ 4096 bytes, no whitespace/control/quotes/backslash), writes a temp file in
  the same directory with mode 0600, renames, and chmods the result 0600. Other lines in
  `.env` are preserved byte for byte.
- **Profile copies.** `seats sync` copies the provider key into
  `~/.hermes/profiles/free-<provider>/.env` (0600) because named Hermes profiles do not read
  the default `.env`. No key is passed on a command line.

## The HTTP page

- **Token gate.** Every route requires `/t/<token>`. Wrong token, missing token, `/` and
  every other path return the same 404 `Not found`. Token comparison is constant time and
  length-checked. Tokens must be 8–128 chars of `[A-Za-z0-9._-]`; generated tokens are 16
  bytes from `/dev/urandom` (32 hex chars).
- **Headers on every response** (including 400, 404, 405, 413 and 500):
  - `Cache-Control: no-store`
  - `Referrer-Policy: no-referrer`
  - `Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; form-action 'self'; base-uri 'none'`
  - `X-Frame-Options: DENY`
  - `X-Content-Type-Options: nosniff`
- **HTML safety.** All dynamic strings (provider data, model ids, notes, env names, source
  labels, flash message) are HTML-escaped. There is no JavaScript and no external resource.
  Links open with `rel="noopener noreferrer"`. The page sets `<meta name="referrer"
  content="no-referrer">`.
- **Body limits.** POST bodies are capped at 16 KiB (413 beyond) and must be UTF-8. Only
  `provider` and `api_key` fields are read; the last occurrence wins. The keyless provider is
  refused.
- **Bind default.** `127.0.0.1:8787`. `--bind 0.0.0.0` is an explicit opt-in to LAN exposure.

## Threat model and limits

- The page is **plain HTTP**. On localhost that is fine; on a LAN the token, and any key
  typed into the form, travel in cleartext. Do not expose the port to the public internet;
  put it behind a TLS tunnel or an SSH port-forward if needed.
- Anyone holding the URL token can save keys (overwriting existing ones for that provider)
  and read provider/model metadata, but cannot read existing keys back: the page shows only
  "key on file" and the source path.
- The page has no user accounts, sessions, CSRF tokens (not needed: a browser form POST from
  another origin cannot reach the token URL without the token, and the CSP restricts
  `form-action 'self'`), rate limiting or lockout. Use the token as the password and rotate
  it by restarting `serve` with a new `--token`.
- Receipts contain the question, context length and model answers; they are private user
  data on disk (default umask, not encrypted). Shared machines need filesystem permissions.
- The council sends the question and context to every ready seat's provider. Do not put
  secrets in questions or `--context` files.
- Provider free-tier terms, data-use policies and rate limits apply to whatever you send.
  Some free tiers (e.g. Google AI Studio free tier) may use prompts to improve products.
- Dependencies are pinned by `Cargo.lock`, checked weekly with `cargo audit`, and licensed/
  advisory-checked with `cargo deny` in CI.

## Reporting

Report vulnerabilities through GitHub private security advisories on this repository
(Security → Report a vulnerability). Include the version, a reproducer and impact. Do not
open a public issue for an unpatched vulnerability, and never attach real API keys or
`.env` files.
