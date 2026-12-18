# Tests

43 tests, all offline and deterministic:

- **33 unit tests** live in `src/*.rs` (`#[cfg(test)]` modules):

  | Module | Covers |
  | --- | --- |
  | `date` | epoch, leap day, known timestamps, date/stamp agreement |
  | `envfile` | line parsing (`export`, quotes, comments), validation, masking, 0600 create, in-place replace preserving other lines, rejection without echo |
  | `state` | defaults, JSON roundtrip, partial JSON |
  | `catalog` | unique ids, valid env names, https URLs, notes/steps present, excluded retired providers, keyless OVHcloud |
  | `model` | free-model filter (zero prices, text only, per-request exclusion, sort/dedupe), bad payloads, context formatting |
  | `seats` | URL joining, model truncation, char truncation |
  | `council` | content extraction (string/array/reasoning fallback/errors), key redaction, error excerpt, retry policy, deterministic synthesis and opening sentences |
  | `server` | HTML escaping, form decoding, constant-time token compare, path matching, token charset, generated token shape |

- **10 integration tests** live in `tests/cli.rs` and run the real binary
  (`CARGO_BIN_EXE_free-council`) with `HOME` set to a temp directory and `env_clear()`, against
  local `tiny_http` mock servers and a fake `hermes` shell script:

  | Test | What it proves |
  | --- | --- |
  | `refresh_writes_state_today_and_daily_reports_new` | first refresh marks everything new; second marks only the added model; `today.md` and `daily` agree |
  | `refresh_keeps_working_when_fetch_fails` | exit 1, warning, cached/empty list, state and today.md still written |
  | `serve_gates_every_route_and_saves_keys_masked` | 200 page with security headers/CSP, 404 for wrong/missing token and `/`, 405 on wrong method, save + in-place update in `.env`, 0600, other lines preserved, masked flash only, no key echoed, 400 for unknown provider / bad key / keyless provider |
  | `seats_list_reads_root_and_default_fallback_without_exposing_keys` | ready seats from root `.env` and `default` fallback, missing keys listed, keyless unreachable, no key in stdout or `seats.json` |
  | `seats_sync_pins_hermes_profiles_via_cli` | exact `hermes` argv for create/config set, profile `.env` 0600, `seats.json` profile/configured, second sync does not recreate |
  | `council_runs_seats_in_parallel_and_synthesizes_two_answers` | one request per seat with Bearer key and `max_tokens: 400`, context appended, 2 answered/none SINGLE-MODEL, literal-match synthesis, receipt fields, no key in output or receipt, second run adds a receipt |
  | `council_prints_single_model_when_fewer_than_two_seats_answer` | single seat prints `SINGLE-MODEL`, not consensus, receipt `single_model: true` |
  | `council_records_http_errors_and_zero_answers_never_claim_consensus` | 429/402 recorded with status and error, 0 answered prints `SINGLE-MODEL`, no key leak |
  | `council_falls_back_to_next_free_model_on_rate_limit` | 429 on first model retries second model, receipt `tried` lists both |
  | `council_with_no_seats_exits_two` | no ready seats exits 2 with guidance |

Run:

```sh
cargo test --locked
cargo test --locked --test cli -- --nocapture   # show server logs from the child where asserted
```

The tests rely on two debug hooks that are also useful in production mirrors:
`FREE_COUNCIL_OPENROUTER_MODELS_URL`, `FREE_COUNCIL_BASE_URL_<PROVIDER_ID>`,
`FREE_COUNCIL_HERMES_BIN`. A closed local port (`127.0.0.1:9`) stands in for an unreachable
keyless endpoint; nothing reaches the internet.
