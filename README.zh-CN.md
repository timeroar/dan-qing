# 丹青 / DanQing

简体中文 | [English](README.md)

丹青（DanQing）是一个本地桌面图片工作区，使用 Rust 2024 和 GPUI Kit 1.0.0 构建。它将图片会话、AI 生图与修图对话、非破坏性画布工具、本地拼图以及多供应商模型切换整合在一个原生应用中。

## 主要功能

- **图片会话与图层**：独立管理多组图片会话，每层拥有独立撤销/重做历史，支持重命名、导出、删除和跨会话图片库。
- **AI 生图与修图 Chat**：空图输入走文生图，带参考图或勾选当前图层走图生图；支持分辨率、比例、图标、自定义宽高、质量、审核与数量设置，最多 5 个会话并发且可随时取消。
- **画布与大图预览**：滚轮缩放、空白处拖拽平移、四角等比缩放、双击或大图预览旋转与导出（PNG / JPEG / WebP）。
- **修图工具栏**：悬停或 Tab 聚焦可预览效果；支持变清晰、消除、去水印、抠图、扩图、局部替换、文字替换、图片修复、17 种换风格预设、AI 重绘、相似图和提线稿。
- **选区与蒙版**：画笔、橡皮擦与智能连通选区，支持容差、追加、减去、识别背景、反选、撤销/重做和清空。
- **本地拼图**：支持添加本地文件或图库素材，自由排版并离线合成 2048 × 1536 PNG。
- **中英文界面切换**：在设置页顶部随时切换「中文」或「English」，即时生效并持久保存。
- **多供应商与多模型**：内置 OpenAI（`gpt-image-1`）、Grok / xAI（`grok-2-image`）和 OpenAI 兼容模式预填，支持顶栏按供应商分组快速切换模型。

## 下载与便携包

版本化便携包发布在 [GitHub Releases](https://github.com/timeroar/dan-qing/releases) 页面（首个版本：`v0.1.0`）。

| 平台 | 架构 | 便携包文件名 | 可执行文件 |
| --- | --- | --- | --- |
| Windows | x64（`x86_64-pc-windows-msvc`） | `DanQing-<version>-windows-x64-portable.zip` | `danqing.exe` |
| Windows | ARM64（`aarch64-pc-windows-msvc`） | `DanQing-<version>-windows-arm64-portable.zip` | `danqing.exe` |
| macOS | Apple Silicon（`aarch64-apple-darwin`） | `DanQing-<version>-macos-arm64-portable.tar.gz` | `danqing` |
| macOS | Intel x64（`x86_64-apple-darwin`） | `DanQing-<version>-macos-x64-portable.tar.gz` | `danqing` |
| Linux | x64（`x86_64-unknown-linux-gnu`） | `DanQing-<version>-linux-x64-portable.tar.gz` | `danqing` |
| Linux | ARM64（`aarch64-unknown-linux-gnu`） | `DanQing-<version>-linux-arm64-portable.tar.gz` | `danqing` |

> **用法**：解压到任意可写目录后直接运行 `danqing`（Windows 下为 `danqing.exe`）即可，无需安装器。

### 签名状态与校验值核对

- **签名状态**：当前所有便携包均**未进行代码签名或公证**。在 Windows SmartScreen 或 macOS Gatekeeper 提示时，请先核对校验值后再决定是否放行。
- **校验值核对**：每次发布都会在 [Releases 页面](https://github.com/timeroar/dan-qing/releases) 附上 `SHA256SUMS.txt`，请在运行前核对下载文件的 SHA-256：

```bash
# Linux / macOS
sha256sum -c SHA256SUMS.txt --ignore-missing
# macOS 如未安装 sha256sum，可用：
shasum -a 256 -c SHA256SUMS.txt --ignore-missing
```

```powershell
# Windows PowerShell
Get-FileHash -Algorithm SHA256 .\DanQing-<version>-windows-x64-portable.zip
```

### 随包附带的许可证材料

所有平台的便携包均附带一致的合规材料：`LICENSE`、`LICENSE-COMMERCIAL.md`、`NOTICE`、`THIRD_PARTY.md`、`REBUILD.md`、`licenses/DEPENDENCIES.txt`、`licenses/Third-party.txt`、`licenses/GPUI-Apache-2.0.txt`、`licenses/Lucide.txt`、`licenses/MPL-2.0.txt` 以及 `licenses/mpl-sources/`（含未修改的 MPL-2.0 对应源码包和校验值）。

## 使用注意事项与风险提示

- **无自建后端，直连供应商**：程序直接从本机向你配置的图像供应商发起请求。导入、本地拼图、选区、预览与导出均可完全离线使用。
- **本机明文保存 API Key**：供应商配置中的密钥**未加密**保存在本机 `providers.json` 中（Unix 平台文件权限为 `0600`）。请妥善保护本机配置目录，切勿共享。
- **单实例运行**：请勿同时运行多个实例编辑同一数据目录。
- **取消请求限制**：取消会中止本地等待并忽略迟到结果，但远端服务端仍可能继续处理或计费。
- **未捆绑的外部系统组件**：程序依赖系统图形驱动（Vulkan / OpenGL / D3D11 / Metal）、系统字体，以及 Linux 下的桌面文件门户（`xdg-desktop-portal`）。便携包不捆绑上述系统组件。

## 本机存储路径

为兼容已有会话与供应商配置，配置和数据目录继续沿用 `shadewisp` 名称：

| 内容 | 路径 |
| --- | --- |
| 界面语言 | `dirs::config_dir()/shadewisp/language.json` |
| 供应商及默认项 | `dirs::config_dir()/shadewisp/providers.json` |
| 会话、草稿、历史、选区、图层和素材索引 | `dirs::data_local_dir()/shadewisp/workspace.json` |
| 原件与缩略图 | 同一数据目录下的 `images/` 与 `thumbnails/` |

## 从源码构建

仓库通过 `rust-toolchain.toml` 固定 Rust `1.100.1` 工具链，并保留 `Cargo.lock`。

### 环境要求

- **通用**：Rust `1.100.1`（`rustup`）、Python 3（用于第三方声明和依赖清单检查）
- **Linux**：C/C++ 工具链、`pkg-config`、FreeType、XCB、`xkbcommon`、`xkbcommon-x11`、Wayland 开发库，以及 Vulkan/OpenGL 运行时
  ```bash
  sudo apt-get install -y build-essential pkg-config libfreetype6-dev libfontconfig1-dev \
    libxcb1-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
    libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libvulkan-dev
  ```
- **Windows**：Visual Studio Build Tools（MSVC C++ 组件）与 Windows SDK
- **macOS**：Xcode Command Line Tools

### 构建与验证命令

```bash
python3 scripts/check_notices.py --check
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo build --release --locked --bin danqing
```

## 许可证

丹青（DanQing）的自有代码与原创素材采用 **AGPL-3.0 + 商业双许可**：
- **[GNU Affero General Public License v3.0 (AGPL-3.0-only)](LICENSE)**：个人使用以及遵循 AGPL-3.0 条款的开源使用免费。
- **[商业授权（LICENSE-COMMERCIAL.md）](LICENSE-COMMERCIAL.md)**：如需闭源修改、集成到商业产品或免除 AGPL-3.0 条款，须向版权人 `timeroar` 获取商业授权。

第三方依赖与图标资源（包括 GPUI、GPUI Kit、Lucide / Feather 图标以及 MPL-2.0 依赖）均保留各自原有版权和许可证。

相关文档：
- [开源许可证全文（LICENSE / AGPL-3.0）](LICENSE)
- [商业授权说明（LICENSE-COMMERCIAL.md）](LICENSE-COMMERCIAL.md)
- [版权与第三方声明（NOTICE）](NOTICE)
- [第三方依赖与素材说明（THIRD_PARTY.md）](THIRD_PARTY.md)
- [MPL-2.0 组件重新构建说明（REBUILD.md）](REBUILD.md)
- [贡献说明（CONTRIBUTING.md）](CONTRIBUTING.md)
- [安全说明（SECURITY.md）](SECURITY.md)
- [行为准则（CODE_OF_CONDUCT.md）](CODE_OF_CONDUCT.md)
