# free-council Rattle core

The pure council decisions of `free-council` live here as a Rattle core
(`core/src/main.rt`, Rust dialect) with a Rust twin in `twin/src/policy.rs`.
Both speak the `FC1` wire and must answer every line identically.

## Slice

Moved to Rattle: the per-seat retry policy (`retryable`), the model-fallback
loop condition (`next_model`), the until-done round stop decision
(`stop_reason`), the chair answer parse (`parse_verdict`: `VERDICT`, `GAPS`,
`NEXT`) and the next-round seat selection (`select_next`: match by provider or
display name, merge tasks, fall back to the ok seats of the previous round).

Stays in Rust: HTTP calls, threads and deadlines, keys and redaction, prompts,
digests, receipts and file names, synthesis, rendering and CLI wiring.
`src/council.rs` calls the twin for these decisions; the Rattle binary is the
parallel core and the differential oracle.

## Wire

One request line on stdin, one response line on stdout, exit 0 (errors are
`ERR <kind>` lines). Fields are tab-separated and ASCII-only; free text is
lowercase hex.

```text
FC1<TAB>retryable<TAB><ok 0|1><TAB><status none|N>          -> <0|1>
FC1<TAB>next_model<TAB><index><TAB><models_len><TAB><max_attempts><TAB><has_last 0|1><TAB><remaining_ms>
                                                            -> try|stop
FC1<TAB>stop<TAB><until_done><TAB><any_ok><TAB><chair_ok><TAB><verdict done|continue|none><TAB><deadline_expired><TAB><round><TAB><rounds_limit><TAB><running_tokens><TAB><budget_tokens>
                                                            -> done|no_answer|timeout|max_rounds|budget|continue
FC1<TAB>verdict<TAB><hex(answer)>
  -> <done|continue|none><TAB><hex(final)><TAB><hex gap,hex gap><TAB><hex seat>=<hex task>,...
FC1<TAB>select<TAB><hex provider>=<hex name>,...<TAB><job_idx:ok,...><TAB><hex seat>=<hex task>,...<TAB><hex gap>,...
  -> picked=<idx,idx><TAB>tasks=<hex key>=<hex task>,...
```

`next_model` is the `ask` loop: try while the index is inside the model list
and `MAX_ATTEMPTS` (3), and after a first attempt only with at least 250 ms
left. `stop` keeps the run loop's order: `done` verdict first, then the
deadline, then missing answers, the round cap and the token budget. `select`
rejects a `selected` job index outside the seat list with `ERR bad_selected`.
Hex text is ASCII; a decoded byte >= 128 is `ERR bad_utf8` in the Rattle core.

## Build and check

```bash
RATTLE_HOME=~/.local/share/rattle-toolchain/rattle-main/rattle bash rattle/check.sh
```

`build.sh` runs `rattle build --unproved` (no proof is checked; this carries no
theorem) and emits the static x86-64 Linux binary
`rattle/build/free-council-policy-rattle`. `check.sh` builds it and the twin
binary, then runs:

- `tests/policy_vectors.rs`: the 108 pinned rows of `vectors/policy-v1.tsv`
  through the in-process twin, the twin binary and the Rattle binary, plus the
  oversize and non-ASCII cases.
- `tests/policy_differential.rs`: a deterministic 1200-case randomized sweep;
  twin, twin binary and Rattle binary must return byte-identical responses.

Without `FREE_COUNCIL_POLICY_RATTLE_BIN` the tests fall back to the in-process
twin only (or fail when `FREE_COUNCIL_POLICY_REQUIRE_RATTLE=1`).

Built with `--unproved`: no proof is claimed.
