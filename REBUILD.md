# Rebuilding DanQing with Modified MPL-2.0 Dependencies

DanQing links unmodified MPL-2.0 crates listed in [THIRD_PARTY.md](THIRD_PARTY.md) (such as `option-ext` and, on Windows, `dwrote`). Under MPL-2.0, you may inspect, modify, and rebuild DanQing with your own modified versions of those crates.

## 1. Prerequisites

- Rust toolchain `1.100.1` (via `rustup`)
- Platform build prerequisites documented in [README.md](README.md#build-from-source)
- DanQing source checkout matching the release tag from [GitHub Releases](https://github.com/timeroar/dan-qing/releases)

## 2. Extract and Verify the MPL-2.0 Source Archive

Each portable release package includes `licenses/mpl-sources/` containing the unmodified `.crate` tarballs and `SHA256SUMS.txt`.

```bash
# Verify checksums (Linux / macOS)
cd licenses/mpl-sources
sha256sum -c SHA256SUMS.txt

# Extract a crate (for example, option-ext 0.2.0)
tar -xzf option-ext-0.2.0.crate
```

On Windows PowerShell:

```powershell
Get-FileHash -Algorithm SHA256 licenses\mpl-sources\option-ext-0.2.0.crate
tar -xzf licenses\mpl-sources\option-ext-0.2.0.crate
```

## 3. Patch and Rebuild

After editing the extracted crate directory (for example `./option-ext-0.2.0`), add a `[patch.crates-io]` entry to DanQing's `Cargo.toml`:

```toml
[patch.crates-io]
option-ext = { path = "../path/to/option-ext-0.2.0" }
```

Then rebuild DanQing:

```bash
cargo build --release --bin danqing
```

All other locked crates are fetched by Cargo according to `Cargo.lock`.
