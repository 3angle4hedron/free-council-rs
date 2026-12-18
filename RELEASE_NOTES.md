# Release notes

## 0.1.0 — 18 Dec 2026

The first release of `free-council`: a Rust CLI and tiny HTTP server that tracks free LLM
models and providers, gets API keys from your phone into `~/.hermes/.env` safely, and runs
a parallel council over the free seats.

- **Daily free-model digest.** `free-council refresh` pulls OpenRouter's `:free` chat models
  (14 on release day) and merges 13 verified free-tier providers. Re-running diffs against
  `state.json` so `today.md` and the page show exactly what is new. On release day the top
  of the list was `google/gemma-4-26b-a4b-it:free`, `google/gemma-4-31b-it:free` and
  `liquid/lfm-3-1.7b:free`.
- **Phone page with a key-paste form.** `free-council serve` prints
  `http://127.0.0.1:8787/t/<token>`. The page is mobile-first, script-free and asset-free:
  today's sign-ups with `NEW` badges, provider cards with sign-up/API-key links and free
  model ids, and a password field per provider. Saving writes the right line of
  `~/.hermes/.env` (0600, other lines untouched) and answers `saved GROQ_API_KEY ending
  ...9876` — never the key itself.
- **Seats.** `free-council seats list` reports 3 ready seats of 13 on the release machine
  (OpenRouter from `~/.hermes/.env`, Google AI Studio from the `default` profile fallback,
  keyless OVHcloud AI Endpoints). `free-council seats sync` pins one Hermes profile per
  ready seat with the canonical model keys and copies the key into the profile's own `.env`.
- **Parallel council with receipts.** Every ready seat is asked at once with
  `max_tokens: 400`. A seat that hits an upstream 429 on its first free model tries up to
  three free model ids. Receipts land in
  `~/.hermes/free-council/receipts/<UTC timestamp>.json`, never overwritten. Two or more
  answers produce a deterministic opening-sentence synthesis; fewer than two print a
  prominent `SINGLE-MODEL` banner.
- **Measured on release day.** Three-seat run: 2 of 3 answered (OpenRouter HTTP 200 via
  fallback to `liquid/lfm-3-1.7b:free`; OVHcloud HTTP 200 on `Qwen3.5-397B-A17B`; Google AI
  Studio HTTP 402 because the test key's prepayment credits are depleted). Two-seat run: 1 of
  2 answered, `SINGLE-MODEL` printed. The full outputs are in the README screenshots and in
  `~/.hermes/free-council/receipts/` on that machine.
- **Tests and CI.** 43 offline tests (mock HTTP servers, fake `hermes`, temp `HOME`); CI runs
  fmt, clippy `-D warnings`, tests, rustdoc `-D warnings`, release build, cargo-deny; weekly
  `cargo audit`; tag-gated releases with `SHA256SUMS.txt`.

Install (Linux x86_64):

```sh
curl -fsSL https://github.com/hunterlaidlawwork/free-council-rs/releases/download/v0.1.0/free-council-v0.1.0-x86_64-linux -o free-council
chmod +x free-council && mv free-council ~/.local/bin/
# or from a checkout:
./install.sh
```

Then:

```sh
free-council refresh
free-council serve
```
