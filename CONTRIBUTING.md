# Contributing

## Ground rules

- Rust only. No Python, Node, Go, C# or shell for logic; shell is limited to `install.sh`,
  `examples/demo.sh` and CI glue around the binary.
- Zero warnings: `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings` and
  `RUSTDOCFLAGS='-D warnings' cargo doc --no-deps --document-private-items` must pass.
- No key values in git, tests, fixtures, screenshots, logs or docs. Tests use obvious dummies
  like `sk-or-...-1111` in isolated temp `HOME` directories.
- Receipts and state files under `~/.hermes/free-council/` are user data; never commit them.
- Never delete a user's files without archiving them first.

## Build and test

```sh
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test --locked
RUSTDOCFLAGS='-D warnings' cargo doc --no-deps --document-private-items
cargo build --release --locked
```

Integration tests start local mock HTTP servers and set a temporary `HOME`; they never touch
the real `~/.hermes` or the network. Keep them that way.

## Changing the provider catalog

`src/catalog.rs` is the curated source of truth. Before adding or editing a provider:

1. Verify the sign-up URL and API-key page URL with `curl -sSL -o /dev/null -w '%{http_code} %{url_effective}\n' -A 'Mozilla/5.0' <url>`
   (403 from Cloudflare dashboards is bot protection; note it rather than dropping the link).
2. Verify the base URL, env var name and at least one free model id against the provider's
   docs or a real `GET <base>/models` with your own key (never commit the key or its output
   with keys in it).
3. Put today's date in `free_notes` and in the comment-block date at the top of the file.
4. Remove providers whose free tier ends. The catalog test asserts unique ids, valid env
   names, https links, notes, signup steps and that known-retired providers are absent.
5. Update `README.md`, `docs/MANUAL.md` and `CHANGELOG.md` when counts change.

## Changing behaviour

- Add a unit test next to the logic and an integration test in `tests/cli.rs` when the CLI,
  HTTP routes, env file writes or receipts change.
- Keep the key-handling invariants: masked flash only, no key in logs or receipts, 0600
  writes, constant-time token check, 404 for anything without the token, security headers on
  every response.
- If you change receipt fields, keep new fields optional with `#[serde(default)]` and bump
  `schema` only for breaking changes.
- Keep `SINGLE-MODEL` semantics: fewer than two answers is never a consensus.

## Commits and PRs

- Small, focused commits. Conventional-ish subject lines (`feat:`, `fix:`, `docs:`,
  `test:`, `refactor:`), imperative mood.
- One behaviour change per PR when possible; include the commands you ran and their real
  output in the PR description.
- Fill the pull request template; tick the checks you actually ran.
- Update `CHANGELOG.md` under `Unreleased`; releases are cut from `Cargo.toml` version and
  the `RELEASE_NOTES.md` entry.

## Docs and skill

- User-facing docs: `README.md`, `docs/MANUAL.md`, `ARCHITECTURE.md`, `SECURITY.md`.
- Agent skill: `skills/autonomous-ai-agents/free-council/SKILL.md`. Keep it public-safe (no
  personal paths, names or secrets) and in sync with the CLI.

## Release

1. Bump `version` in `Cargo.toml`, run `cargo build --locked` to refresh `Cargo.lock`.
2. Move `CHANGELOG.md` `Unreleased` into a dated section and write `RELEASE_NOTES.md`.
3. Update the version badge in `README.md` and the screenshot if counts changed.
4. Commit, tag `v<version>`, push the tag. The release workflow checks the tag against
   `Cargo.toml`, runs tests, packages `free-council-v<version>-x86_64-linux` plus
   `SHA256SUMS.txt`, creates a draft and publishes it.
