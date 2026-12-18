## Summary

<!-- What changed and why, in two or three sentences. -->

## Type

- [ ] Bug fix
- [ ] Feature
- [ ] Provider catalog update (verified date: YYYY-MM-DD)
- [ ] Docs / tests only

## Checks run

- [ ] `cargo fmt --all --check`
- [ ] `cargo clippy --locked --all-targets -- -D warnings`
- [ ] `cargo test --locked`
- [ ] `RUSTDOCFLAGS='-D warnings' cargo doc --locked --no-deps --document-private-items`
- [ ] `sh -n install.sh` and `sh -n examples/demo.sh`
- [ ] Screenshots regenerated if CLI output or the page changed

## Key-handling and security checklist

- [ ] No key values, `.env` contents, tokens or private receipts in the diff, tests, docs or screenshots
- [ ] The page still requires the token on every route and returns 404 otherwise
- [ ] Security headers are still attached to every response
- [ ] Keys are still masked to the last four characters in responses and never logged
- [ ] `SINGLE-MODEL` is still printed when fewer than two seats answer

## Notes for reviewers

<!-- Trade-offs, follow-ups, anything you could not verify. -->
