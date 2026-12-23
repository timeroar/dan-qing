<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/readme/hero-dark.svg">
    <img src="docs/readme/hero-light.svg" width="900" alt="DanQing 丹青">
  </picture>
  <br>
  <strong>A local-first AI image studio. Generate, edit, and compose — with your own API key.</strong>
</p>

<p align="center">
  <strong>English</strong> &nbsp; / &nbsp; <a href="README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <a href="https://github.com/timeroar/dan-qing/releases/tag/v0.1.0"><img src="docs/readme/platform.svg" width="566" alt="DanQing v0.1.0 · Windows · macOS · Linux · Rust · GPUI Kit · AGPL-3.0"></a>
</p>

<p align="center">
  <a href="https://github.com/timeroar/dan-qing/releases/tag/v0.1.0"><img src="docs/readme/download-win-en.svg" height="40" alt="Download for Windows"></a>
  &nbsp;
  <a href="https://github.com/timeroar/dan-qing/releases/tag/v0.1.0"><img src="docs/readme/download-mac-en.svg" height="40" alt="Download for macOS"></a>
  &nbsp;
  <a href="https://github.com/timeroar/dan-qing/releases/tag/v0.1.0"><img src="docs/readme/download-linux-en.svg" height="40" alt="Download for Linux"></a>
</p>

<p align="center">
  <a href="#features">Features</a> · <a href="#download">Download</a> · <a href="#security--usage-notes">Security</a> · <a href="#build-from-source">Build</a> · <a href="#license">License</a> · <a href="#docs">Docs</a>
</p>

<p align="center">
  <a href="docs/readme/screenshot-main-en.png"><img src="docs/readme/screenshot-main-en.png" width="900" alt="DanQing main window: sessions and layers on the left, the canvas in the middle, and AI Image Chat on the right"></a>
</p>

DanQing (丹青) is a native desktop image workspace built with Rust and GPUI Kit. It brings image sessions, an AI generation and editing chat, non-destructive canvas tools, local collage composition, and multi-provider model management into one application. There is no DanQing backend: the app talks directly to the AI image providers you configure with your own API key.

## Features

Below are actual screenshots of the DanQing interface.

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/readme/screenshot-chat-en.png"><img src="docs/readme/screenshot-chat-en.png" width="400" alt="AI Image Chat: an image generated from text, then edited from the current canvas with the follow-up prompt “Warm evening light”"></a>
      <h3>One chat for generation and editing</h3>
      <p>Describe an image in an empty chat to generate it from text. Attach reference images or use the current canvas, and the same chat edits the image instead. Set resolution, aspect ratio, quality, and count, run requests in up to 5 sessions at once, and cancel at any time.</p>
    </td>
    <td width="50%" valign="top">
      <a href="docs/readme/screenshot-tools-en.png"><img src="docs/readme/screenshot-tools-en.png" width="400" alt="The toolbar's 13 AI image tools, with a Line Art result in the chat on the right"></a>
      <h3>13 AI image tools</h3>
      <p>Enhance, Erase, Remove Watermark, Cutout, Outpaint, Collage, Local Replace, Text Replace, Repair, Change Style (17 presets), AI Redraw, Similar, and Line Art. Hover over a tool or focus it with Tab to preview its effect.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/readme/screenshot-main-en.png"><img src="docs/readme/screenshot-main-en.png" width="400" alt="Sessions and layers beside a canvas with resize handles"></a>
      <h3>Canvas, layers, and sessions</h3>
      <p>Keep separate image sessions, each layer with its own undo and redo history. Zoom with the scroll wheel, drag to pan, resize from the corners, preview at full size with rotation, and export to PNG, JPEG, or WebP.</p>
    </td>
    <td width="50%" valign="top">
      <a href="docs/readme/screenshot-providers-en.png"><img src="docs/readme/screenshot-providers-en.png" width="400" alt="Provider settings with two providers, an OpenAI-compatible endpoint, a masked API key, the Fetch models button, and selected models"></a>
      <h3>Bring your own key</h3>
      <p>Use OpenAI, Grok (xAI), or any OpenAI-compatible endpoint. Add several providers and models, fetch the model list in one click, and switch models from the top bar.</p>
    </td>
  </tr>
</table>

Also included:

- **Selection and masks** — Brush, eraser, and smart flood-fill selection with tolerance, add and subtract, background detection, invert, and undo/redo.
- **Local collage** — Arrange local files or library images on a grid canvas and export a 2048 × 1536 PNG, completely offline.
- **English and 中文 interface** — Switch languages in Settings at any time. The change applies immediately and is remembered.
- **Dark studio theme** — A dark workspace with small DanQing color accents in azurite, malachite, and cinnabar.

## Download

Portable packages for [v0.1.0](https://github.com/timeroar/dan-qing/releases/tag/v0.1.0) are published on the [GitHub Releases](https://github.com/timeroar/dan-qing/releases) page. Pick the package for your system:

| Platform | Architecture | Package | Executable |
| --- | --- | --- | --- |
| Windows | x64 | [DanQing-0.1.0-windows-x64-portable.zip](https://github.com/timeroar/dan-qing/releases/download/v0.1.0/DanQing-0.1.0-windows-x64-portable.zip) | <code>danqing.exe</code> |
| Windows | ARM64 | [DanQing-0.1.0-windows-arm64-portable.zip](https://github.com/timeroar/dan-qing/releases/download/v0.1.0/DanQing-0.1.0-windows-arm64-portable.zip) | <code>danqing.exe</code> |
| macOS | Apple Silicon (arm64) | [DanQing-0.1.0-macos-arm64-portable.tar.gz](https://github.com/timeroar/dan-qing/releases/download/v0.1.0/DanQing-0.1.0-macos-arm64-portable.tar.gz) | <code>danqing</code> |
| macOS | Intel (x64) | [DanQing-0.1.0-macos-x64-portable.tar.gz](https://github.com/timeroar/dan-qing/releases/download/v0.1.0/DanQing-0.1.0-macos-x64-portable.tar.gz) | <code>danqing</code> |
| Linux | x64 | [DanQing-0.1.0-linux-x64-portable.tar.gz](https://github.com/timeroar/dan-qing/releases/download/v0.1.0/DanQing-0.1.0-linux-x64-portable.tar.gz) | <code>danqing</code> |
| Linux | ARM64 | [DanQing-0.1.0-linux-arm64-portable.tar.gz](https://github.com/timeroar/dan-qing/releases/download/v0.1.0/DanQing-0.1.0-linux-arm64-portable.tar.gz) | <code>danqing</code> |

Extract the archive to any writable folder and run <code>danqing</code> (<code>danqing.exe</code> on Windows). No installer is required.

**Signing.** The portable packages are currently **unsigned** (not code-signed or notarized). If Windows SmartScreen or macOS Gatekeeper warns you, verify the checksum before deciding whether to allow the app to run.

**Checksums.** Every release includes [SHA256SUMS.txt](https://github.com/timeroar/dan-qing/releases/download/v0.1.0/SHA256SUMS.txt). Verify your download before running it:

~~~bash
# Linux / macOS
sha256sum -c SHA256SUMS.txt --ignore-missing
# macOS without sha256sum:
shasum -a 256 -c SHA256SUMS.txt --ignore-missing
~~~

~~~powershell
# Windows PowerShell
Get-FileHash -Algorithm SHA256 .\DanQing-0.1.0-windows-x64-portable.zip
~~~

**Bundled license materials.** Every portable archive includes <code>LICENSE</code>, <code>LICENSE-COMMERCIAL.md</code>, <code>NOTICE</code>, <code>THIRD_PARTY.md</code>, <code>REBUILD.md</code>, <code>licenses/DEPENDENCIES.txt</code>, <code>licenses/Third-party.txt</code>, <code>licenses/GPUI-Apache-2.0.txt</code>, <code>licenses/Lucide.txt</code>, <code>licenses/MPL-2.0.txt</code>, and <code>licenses/mpl-sources/</code>.

## Security & usage notes

- **No backend server.** DanQing connects directly from your machine to the AI image provider endpoints you configure. Importing, collage, selection, preview, and export work completely offline.
- **API keys are stored unencrypted** in the local configuration file <code>providers.json</code>. On Unix systems the file is written with <code>0600</code> permissions. Protect your user profile and do not share your configuration directory.
- **Single instance.** Do not run several DanQing instances against the same data directory at the same time.
- **Cancellation.** Canceling a request stops local waiting and ignores late responses, but the provider may still finish or bill the request.
- **External components not bundled.** DanQing uses graphics drivers provided by the operating system (Vulkan / OpenGL / D3D11 / Metal), system fonts, and on Linux the XDG Desktop Portal (<code>xdg-desktop-portal</code>) for file dialogs. None of these are bundled in the portable archives.

<details>
<summary><strong>Local storage paths</strong></summary>

To stay compatible with existing workspaces, the configuration and data directories keep the name <code>shadewisp</code>:

| Data | Path |
| --- | --- |
| UI language | <code>dirs::config_dir()/shadewisp/language.json</code> |
| Providers and default selection | <code>dirs::config_dir()/shadewisp/providers.json</code> |
| Sessions, drafts, history, layers, asset index | <code>dirs::data_local_dir()/shadewisp/workspace.json</code> |
| Original images and thumbnails | <code>images/</code> and <code>thumbnails/</code> under the same data directory |

</details>

## Build from source

<details>
<summary><strong>Prerequisites, build, and verification commands</strong></summary>

DanQing pins Rust <code>1.100.1</code> in <code>rust-toolchain.toml</code> and commits <code>Cargo.lock</code>.

- **All platforms**: Rust <code>1.100.1</code> (rustup) and Python 3 (for third-party notice and dependency inventory checks)
- **Linux**: C/C++ toolchain, <code>pkg-config</code>, FreeType, XCB, <code>xkbcommon</code>, <code>xkbcommon-x11</code>, Wayland development libraries, and a Vulkan/OpenGL runtime
  ~~~bash
  sudo apt-get install -y build-essential pkg-config libfreetype6-dev libfontconfig1-dev \
    libxcb1-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
    libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libvulkan-dev
  ~~~
- **Windows**: Visual Studio Build Tools (MSVC C++ workload) and the Windows SDK
- **macOS**: Xcode Command Line Tools

~~~bash
python3 scripts/check_notices.py --check
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo build --release --locked --bin danqing
~~~

</details>

## License

DanQing's original code and original artwork are **dual-licensed**:

- **[GNU Affero General Public License v3.0 (AGPL-3.0-only)](LICENSE)** — free for personal use and for open-source use that complies with AGPL-3.0.
- **[Commercial License](LICENSE-COMMERCIAL.md)** — required for closed-source modifications, integration into proprietary products, or an exemption from AGPL-3.0 terms. Available from the copyright holder, <code>timeroar</code>.

Third-party crates and icons, including GPUI, GPUI Kit, Lucide/Feather icons, and MPL-2.0 dependencies, retain their respective copyrights and licenses.

## Docs

[Contributing](CONTRIBUTING.md) · [Security policy](SECURITY.md) · [Code of Conduct](CODE_OF_CONDUCT.md) · [NOTICE](NOTICE) · [Third-party notices](THIRD_PARTY.md) · [Rebuilding MPL-2.0 components](REBUILD.md)

[LICENSE (AGPL-3.0)](LICENSE) · [Commercial licensing](LICENSE-COMMERCIAL.md)

<p align="center"><a href="https://github.com/timeroar/dan-qing">timeroar / dan-qing</a> · <a href="https://github.com/timeroar/dan-qing/releases">Releases</a> · <a href="README.zh-CN.md">简体中文</a></p>
