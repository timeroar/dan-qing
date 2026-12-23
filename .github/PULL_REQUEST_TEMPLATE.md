<!-- Use English for the PR title, description, and commit messages. -->

## What changed and why?

## How to verify

List the commands you ran, their results, and any coverage gaps. Include redacted screenshots for UI changes.

## Checklist

- [ ] `python3 scripts/check_notices.py --check` passes.
- [ ] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings --locked`, and `cargo test --locked` pass.
- [ ] `README.md` and `README.zh-CN.md` are updated together if user-visible behavior changed.
- [ ] Any new dependencies or assets retain upstream attribution and compatible licenses.
- [ ] No API keys, credentials, private paths, user data, or build artifacts are included.
