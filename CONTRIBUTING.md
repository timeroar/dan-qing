# Contributing to DanQing

Thank you for your interest in contributing to DanQing.

## Language & Documentation

- Use **English** for commit subjects and bodies, pull request titles and descriptions, changelogs, and release notes.
- Keep [README.md](README.md) (English) and [README.zh-CN.md](README.zh-CN.md) (Simplified Chinese) synchronized whenever user-visible behavior, build steps, or download instructions change.
- Day-to-day issue discussions may be in English or Simplified Chinese.

Please read and follow our [Code of Conduct](CODE_OF_CONDUCT.md).

## Workflow

1. Create a short-lived branch from `main`. Keep each PR focused on a single change.
2. Reproduce bugs and run tests using temporary directories, synthetic images, and loopback mock servers. Never test against real user workspaces or real API keys.
3. Keep existing configuration and workspace data directories (`shadewisp`) backward-compatible unless an explicit migration is planned.
4. When adding or updating dependencies in `Cargo.toml` / `Cargo.lock`:
   - Explain why the dependency is needed.
   - Review its license for compatibility with this project (and check for copyleft or asset attribution requirements).
   - Update `licenses/DEPENDENCIES.txt` via `python3 scripts/check_notices.py --write`, update `THIRD_PARTY.md` / `NOTICE` / `licenses/` as needed, and review the diff carefully. Automated checks do not replace manual license review.

## What Must Not Be Committed

- API keys, tokens, credentials, or `providers.json`
- Private or machine-specific absolute paths (such as `/home/<user>/...`, `/Users/<user>/...`, `C:\Users\<user>\...`)
- Personal user data, real workspace backups, debug logs, or unredacted screenshots
- Build outputs, release archives, or temporary artifacts

## Verification Commands

Use the pinned Rust `1.100.1` toolchain (configured in `rust-toolchain.toml`). Run the same checks that CI enforces:

```bash
python3 scripts/check_notices.py --check
cargo fmt --check
cargo clippy --all-targets -- -D warnings --locked
cargo test --locked
git diff --check
```

## Attribution & Licensing

- Preserve accurate author attribution and retain upstream copyright and license notices for any third-party code or assets.
- By submitting original contributions to this repository, you agree that your contributions will be licensed under the project's dual-licensing model ([AGPL-3.0-only](LICENSE) and [Commercial License](LICENSE-COMMERCIAL.md)).
- Do not report security vulnerabilities in public issues or pull requests; follow [SECURITY.md](SECURITY.md).
