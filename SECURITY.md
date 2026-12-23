# Security Policy

## Supported Versions

Security fixes target the `main` branch and the latest official release.

## Reporting a Vulnerability

Please report security issues privately using **GitHub Private Vulnerability Reporting**:

- Open [Security → Report a vulnerability](https://github.com/timeroar/dan-qing/security/advisories/new) on `timeroar/dan-qing`.

*(If an additional email contact channel is designated by the maintainer in the future, it will be added here.)*

**Do not** disclose vulnerability details, exploit payloads, or sensitive logs in public GitHub Issues, Pull Requests, Discussions, or comments.

## What to Include (Redacted)

Please provide:
- DanQing version or commit SHA, operating system, and architecture
- Minimal reproduction steps
- Expected vs. actual behavior and estimated impact
- Redacted logs or test inputs only

**Always redact before submitting**:
- Remove all provider API keys, authorization headers, and gateway tokens
- Replace usernames, home directories, and private file paths with placeholders
- Do not attach `providers.json`, real `workspace.json`, or private user images

## Security Boundaries

- **Local plaintext API keys**: DanQing stores provider API keys unencrypted in `dirs::config_dir()/shadewisp/providers.json` (written with `0600` permissions on Unix). Protect your local user account and configuration directory.
- **Direct provider connections**: DanQing has no backend server and connects directly to the provider endpoints configured by the user. HTTP is rejected except for loopback addresses, and result-image downloads do not send provider authorization headers.
- **Unsigned portable builds**: Portable release archives are currently unsigned. Verify `SHA256SUMS.txt` from the official [Releases](https://github.com/timeroar/dan-qing/releases) page before running.
