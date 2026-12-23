# Third-Party Code, Dependencies, and Assets

DanQing's own code and original artwork are dual-licensed under the [GNU Affero General Public License v3.0 (AGPL-3.0-only)](LICENSE) and a [Commercial License](LICENSE-COMMERCIAL.md). Third-party crates, libraries, and icons retain their respective copyrights and licenses.

## Major Third-Party Components

| Component | Upstream / Authors | Usage & Modifications | License |
| --- | --- | --- | --- |
| GPUI 0.3.0, GPUI Kit 1.0.0, GPUI Fast 0.1.24 | Zed Industries, Inc. & Longbridge | Desktop UI framework, components, and GPU rendering (unmodified crates) | [Apache-2.0](licenses/GPUI-Apache-2.0.txt) |
| Lucide & Feather Icons | Lucide Contributors & Cole Bemis (via `gpui-kit-assets` 1.0.0) | UI icons bundled by `gpui-kit-assets` (unmodified) | [ISC / MIT](licenses/Lucide.txt) |
| `reqwest`, `tokio`, `image`, `serde`, `ashpd`, `dirs`, `windows-sys`, `embed-resource` | Respective Rust crate authors | HTTP client, async runtime, image codecs, serialization, OS dialogs & resources (unmodified crates) | MIT / Apache-2.0 / permissive (see [DEPENDENCIES.txt](licenses/DEPENDENCIES.txt)) |
| MPL-2.0 crates (listed below) | Respective authors | Indirect dependencies in `Cargo.lock` (unmodified crates; compatible with AGPL-3.0 under MPL-2.0 §3.3) | [MPL-2.0](licenses/MPL-2.0.txt) |

## Locked Dependency Inventory & Compatibility with AGPL-3.0

The full locked inventory of all 798 external crates in `Cargo.lock` is maintained in [licenses/DEPENDENCIES.txt](licenses/DEPENDENCIES.txt). It is verified automatically in CI and release packaging by `python3 scripts/check_notices.py --check`.

All 798 external crates are compatible with `AGPL-3.0-only`:
- Permissive crates (MIT, Apache-2.0, BSD-2/3-Clause, ISC, Zlib, Unicode-3.0, 0BSD, CC0-1.0, BSL-1.0, NCSA, CDLA-Permissive-2.0, Unlicense) are compatible with AGPL-3.0.
- For multi-licensed crates, DanQing elects a permissive license compatible with AGPL-3.0:
  - `self_cell 1.3.0` (`Apache-2.0 OR GPL-2.0-only`): used under **Apache-2.0**.
  - `r-efi 5.3.0` and `7.2.0` (`MIT OR Apache-2.0 OR LGPL-2.1-or-later`): used under **Apache-2.0** (or **MIT**).
- The 4 MPL-2.0 crates below are compatible with AGPL-3.0 as a Larger Work under MPL-2.0 §3.3.

No GPL-2.0-only, proprietary, or unknown-license crates are present in `Cargo.lock`.

## Weak Copyleft (MPL-2.0) Components

The following crates in `Cargo.lock` are licensed under the [Mozilla Public License 2.0](licenses/MPL-2.0.txt). DanQing uses them **unmodified**. Every portable release package includes `licenses/MPL-2.0.txt`, the exact `.crate` source archives in `licenses/mpl-sources/` (SHA-256 verified against `Cargo.lock`), and [REBUILD.md](REBUILD.md).

| Crate | Version | Modified | Upstream Source Archive |
| --- | --- | --- | --- |
| `option-ext` | 0.2.0 | No | [option-ext-0.2.0.crate](https://static.crates.io/crates/option-ext/option-ext-0.2.0.crate) |
| `dwrote` | 0.11.5 | No | [dwrote-0.11.5.crate](https://static.crates.io/crates/dwrote/dwrote-0.11.5.crate) |
| `cbindgen` | 0.28.0 | No (build-time only, macOS) | [cbindgen-0.28.0.crate](https://static.crates.io/crates/cbindgen/cbindgen-0.28.0.crate) |
| `cbindgen` | 0.29.4 | No (build-time only, macOS) | [cbindgen-0.29.4.crate](https://static.crates.io/crates/cbindgen/cbindgen-0.29.4.crate) |

## Project Assets

| Asset Path | Origin | License |
| --- | --- | --- |
| `assets/logo/danqing-final.{svg,ico}`, `assets/logo/danqing-final-{64,128}.png` | Original DanQing "Into the Frame" logo created for this project | Project dual license ([LICENSE](LICENSE) / [LICENSE-COMMERCIAL.md](LICENSE-COMMERCIAL.md)) |
| `assets/logo/danqing.desktop` | Original Linux desktop entry file for this project | Project dual license ([LICENSE](LICENSE) / [LICENSE-COMMERCIAL.md](LICENSE-COMMERCIAL.md)) |
| `assets/demos/*.png` | Original synthetic preview illustrations created for DanQing's toolbar hover previews | Project dual license ([LICENSE](LICENSE) / [LICENSE-COMMERCIAL.md](LICENSE-COMMERCIAL.md)) |
| `assets/style{0,1,2,3}.png` | Original synthetic sample images used by unit and integration tests | Project dual license ([LICENSE](LICENSE) / [LICENSE-COMMERCIAL.md](LICENSE-COMMERCIAL.md)) |

## External Unbundled System Components

DanQing relies on standard OS-provided runtime facilities that are **not bundled** in portable archives:

- **Linux**: X11/Wayland display server, Vulkan or OpenGL graphics driver, system fonts, and XDG Desktop Portal (`xdg-desktop-portal`) for native file dialogs.
- **Windows**: Standard Windows system libraries (Direct3D 11 / DirectWrite / Win32 APIs).
- **macOS**: Standard macOS system frameworks (AppKit / Metal / CoreText).

## Portable Release Bundle Contents

Every portable release archive for Windows, macOS, and Linux includes the same compliance materials:

- `LICENSE`
- `LICENSE-COMMERCIAL.md`
- `NOTICE`
- `THIRD_PARTY.md`
- `REBUILD.md`
- `licenses/DEPENDENCIES.txt`
- `licenses/Third-party.txt` (collected upstream license and notice texts)
- `licenses/GPUI-Apache-2.0.txt`
- `licenses/Lucide.txt`
- `licenses/MPL-2.0.txt`
- `licenses/mpl-sources/` (unmodified MPL-2.0 `.crate` archives and `SHA256SUMS.txt`)
