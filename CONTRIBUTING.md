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


## Community contribution path — built by community, for community

**Built by community, for community.** Anyone can push a change: you do not need write access to
the repo. The path is always **fork → branch → pull request**.

```sh
# 1. fork on GitHub, clone your fork
git clone git@github.com:<you>/free-council-rs.git && cd free-council-rs
git remote add upstream https://github.com/Lobotomy-Labs/free-council-rs.git
# 2. short-lived branch off main
git switch -c feat/my-change
# 3. commit with a DCO sign-off and a Conventional Commit subject
git commit -s -m "feat(scope): imperative summary"
# 4. push to your fork and open the PR
git push -u origin feat/my-change
gh pr create --repo Lobotomy-Labs/free-council-rs --base main --fill
```

- **Branches:** `feat/<slug>`, `fix/<slug>`, `docs/<slug>`, `chore/<slug>`, `refactor/<slug>`,
  `test/<slug>`, `perf/<slug>`, `ci/<slug>`, `build/<slug>`. `main` is the only long-lived branch.
- **Commits:** Conventional Commits (`<type>(<scope>): <imperative summary>`) and a DCO sign-off
  (`git commit -s`, [developercertificate.org](https://developercertificate.org/)). No CLA form.
- **Gates:** the repo's `.github/workflows/ci.yml` is the source of truth; run it locally before
  pushing — `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`,
  `cargo test --locked`, `RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps`, plus `sh -n`
  on install scripts. A PR merges only with CI green.
- **Licence:** MIT OR Apache-2.0; contributions are accepted under the same dual licence.
- **Labels:** `good first issue` marks scoped starter work (file pointer + expected test);
  `build-request` feeds the community loop. See [docs/LABELS.md](docs/LABELS.md).
- **Community loop:** issues, feature requests and build requests go through
  `community-build scan` → `plan` (master brain) → `build` (branch, gates, PR) → `release`
  (next tagged version); see
  [community-build-rs](https://github.com/Lobotomy-Labs/community-build-rs) and the
  *Community loop* section of
  [HOW-IT-WORKS.md](https://github.com/Lobotomy-Labs/lobotomy-stack/blob/main/HOW-IT-WORKS.md).
- **After merge:** a release is tagged `vX.Y.Z` (matching `Cargo.toml`), the release workflow
  builds artifacts + `SHA256SUMS` and publishes the GitHub release automatically.
- **Conduct:** [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md). **Security:** report privately, see
  [SECURITY.md](SECURITY.md).
