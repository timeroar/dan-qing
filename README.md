# DanQing (丹青)

[简体中文](README.zh-CN.md) | English

DanQing is a local desktop image workspace built with Rust 2024 and GPUI Kit 1.0.0. It brings together image sessions, AI image generation and editing chat, non-destructive canvas tools, local collage composition, and multi-provider model management in a single native application.

## Features

- **Image Sessions & Layers**: Create isolated sessions, manage per-layer undo/redo history, rename/export/delete sessions, and browse the shared local asset library.
- **AI Generation & Editing Chat**: Text-to-image on an empty prompt, image-to-image with reference images or the active canvas layer, configurable resolution/aspect/quality/count, and up to 5 concurrent session requests with cancellation.
- **Canvas & Preview**: Scroll-wheel zoom, drag-to-pan, corner aspect-ratio resize, full-size preview with rotation, and export to PNG, JPEG, or WebP.
- **Editing Toolbar**: Hover or Tab-focus previews for upscale/clarify, object removal, watermark removal, cutout, outpaint/expand, local replace, text replace, restore, 17 style presets, AI redraw, similar image, and line-art extraction.
- **Selection & Masks**: Brush, eraser, and smart flood-fill selection with tolerance, add/subtract, background detection, invert, and undo/redo.
- **Local Collage**: Compose multiple local or library images on a grid canvas and export a 2048 × 1536 PNG completely offline.
- **Bilingual UI**: Switch between **English** and **中文** in Settings at any time; changes apply immediately and persist across restarts.
- **Multi-Provider Support**: Built-in presets for OpenAI (`gpt-image-1`), Grok / xAI (`grok-2-image`), and OpenAI-compatible gateways, with quick model switching in the top bar.

## Downloads (Portable Packages)

Versioned portable builds are published on the [GitHub Releases](https://github.com/timeroar/dan-qing/releases) page (initial release: `v0.1.0`).

| Platform | Architecture | Package | Executable |
| --- | --- | --- | --- |
| Windows | x64 (`x86_64-pc-windows-msvc`) | `DanQing-<version>-windows-x64-portable.zip` | `danqing.exe` |
| Windows | ARM64 (`aarch64-pc-windows-msvc`) | `DanQing-<version>-windows-arm64-portable.zip` | `danqing.exe` |
| macOS | Apple Silicon (`aarch64-apple-darwin`) | `DanQing-<version>-macos-arm64-portable.tar.gz` | `danqing` |
| macOS | Intel x64 (`x86_64-apple-darwin`) | `DanQing-<version>-macos-x64-portable.tar.gz` | `danqing` |
| Linux | x64 (`x86_64-unknown-linux-gnu`) | `DanQing-<version>-linux-x64-portable.tar.gz` | `danqing` |
| Linux | ARM64 (`aarch64-unknown-linux-gnu`) | `DanQing-<version>-linux-arm64-portable.tar.gz` | `danqing` |

> **Usage**: Extract the archive to any writable folder and run `danqing` (or `danqing.exe` on Windows) directly. No installer is required.

### Code Signing & Checksum Verification

- **Signing status**: Portable builds are currently **unsigned** (not code-signed or notarized). On Windows SmartScreen or macOS Gatekeeper, you may need to explicitly allow running an unsigned binary after verifying its checksum.
- **Verify checksums**: Every release includes a `SHA256SUMS.txt` file on the [Releases page](https://github.com/timeroar/dan-qing/releases). Always verify the downloaded archive before running:

```bash
# Linux / macOS
sha256sum -c SHA256SUMS.txt --ignore-missing
# or on macOS if sha256sum is not installed:
shasum -a 256 -c SHA256SUMS.txt --ignore-missing
```

```powershell
# Windows PowerShell
Get-FileHash -Algorithm SHA256 .\DanQing-<version>-windows-x64-portable.zip
```

### Bundled License Materials

Every portable archive includes `LICENSE`, `LICENSE-COMMERCIAL.md`, `NOTICE`, `THIRD_PARTY.md`, `REBUILD.md`, `licenses/DEPENDENCIES.txt`, `licenses/Third-party.txt`, `licenses/GPUI-Apache-2.0.txt`, `licenses/Lucide.txt`, `licenses/MPL-2.0.txt`, and `licenses/mpl-sources/`.

## Security & Usage Notes

- **No backend server**: DanQing connects directly from your machine to the AI image provider endpoints you configure. Importing, collage, selection, preview, and export work completely offline.
- **Plaintext local API keys**: Provider API keys are stored **unencrypted** in your local configuration file (`providers.json`). On Unix systems, configuration files are written with `0600` permissions. Protect your local user profile and do not share your config directory.
- **Single instance**: Do not run multiple DanQing instances against the same data directory simultaneously.
- **Cancellation**: Canceling an in-flight request aborts local waiting and ignores late responses, but the remote provider may still complete or bill the request.
- **External unbundled components**: DanQing uses OS-provided graphics drivers (Vulkan / OpenGL / D3D11 / Metal), system fonts, and on Linux the XDG Desktop Portal (`xdg-desktop-portal`) for file dialogs. None of these are bundled in the portable archives.

## Local Storage Paths

For backward compatibility with existing workspaces, DanQing keeps the `shadewisp` directory name:

| Data | Path |
| --- | --- |
| UI language | `dirs::config_dir()/shadewisp/language.json` |
| Providers & default selection | `dirs::config_dir()/shadewisp/providers.json` |
| Sessions, drafts, history, layers, asset index | `dirs::data_local_dir()/shadewisp/workspace.json` |
| Original images & thumbnails | `images/` and `thumbnails/` under the same data directory |

## Build from Source

DanQing pins Rust `1.100.1` in `rust-toolchain.toml` and commits `Cargo.lock`.

### Prerequisites

- **All platforms**: Rust `1.100.1` (`rustup`), Python 3 (for dependency notice checks)
- **Linux**: C/C++ toolchain, `pkg-config`, FreeType, XCB, `xkbcommon`, `xkbcommon-x11`, Wayland development libraries, and Vulkan/OpenGL runtime
  ```bash
  sudo apt-get install -y build-essential pkg-config libfreetype6-dev libfontconfig1-dev \
    libxcb1-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
    libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libvulkan-dev
  ```
- **Windows**: Visual Studio Build Tools (MSVC C++ workload) and Windows SDK
- **macOS**: Xcode Command Line Tools

### Build & Verify

```bash
python3 scripts/check_notices.py --check
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo build --release --locked --bin danqing
```

## License

DanQing's original code and original artwork are **dual-licensed** under:
- **[GNU Affero General Public License v3.0 (AGPL-3.0-only)](LICENSE)** — free for personal and AGPL-3.0-compliant open-source use.
- **[Commercial License](LICENSE-COMMERCIAL.md)** — required for closed-source modifications, proprietary integration, or exemption from AGPL-3.0 terms (available from `timeroar`).

Third-party crates and icons (including GPUI, GPUI Kit, Lucide/Feather icons, and MPL-2.0 dependencies) retain their respective copyrights and licenses.

See also:
- [LICENSE (AGPL-3.0)](LICENSE)
- [Commercial Licensing (LICENSE-COMMERCIAL.md)](LICENSE-COMMERCIAL.md)
- [NOTICE](NOTICE)
- [Third-Party Dependencies & Assets (THIRD_PARTY.md)](THIRD_PARTY.md)
- [Rebuilding with Modified MPL-2.0 Dependencies (REBUILD.md)](REBUILD.md)
- [Contributing Guide](CONTRIBUTING.md)
- [Security Policy](SECURITY.md)
- [Code of Conduct](CODE_OF_CONDUCT.md)
