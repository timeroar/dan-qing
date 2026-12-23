<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/readme/hero-dark.svg">
    <img src="docs/readme/hero-light.svg" width="900" alt="丹青 DanQing">
  </picture>
  <br>
  <strong>本地优先的 AI 图片工作室。生图、修图、拼图，使用你自己的 API Key。</strong>
</p>

<p align="center">
  <a href="README.md">English</a> &nbsp; / &nbsp; <strong>简体中文</strong>
</p>

<p align="center">
  <a href="https://github.com/timeroar/dan-qing/releases/tag/v0.1.0"><img src="docs/readme/platform.svg" width="566" alt="丹青 v0.1.0 · Windows · macOS · Linux · Rust · GPUI Kit · AGPL-3.0"></a>
</p>

<p align="center">
  <a href="https://github.com/timeroar/dan-qing/releases/tag/v0.1.0"><img src="docs/readme/download-win-zh.svg" height="40" alt="下载 Windows 版"></a>
  &nbsp;
  <a href="https://github.com/timeroar/dan-qing/releases/tag/v0.1.0"><img src="docs/readme/download-mac-zh.svg" height="40" alt="下载 macOS 版"></a>
  &nbsp;
  <a href="https://github.com/timeroar/dan-qing/releases/tag/v0.1.0"><img src="docs/readme/download-linux-zh.svg" height="40" alt="下载 Linux 版"></a>
</p>

<p align="center">
  <a href="#功能">功能</a> · <a href="#下载">下载</a> · <a href="#使用注意事项与安全">安全</a> · <a href="#从源码构建">构建</a> · <a href="#许可证">许可</a> · <a href="#项目文档">文档</a>
</p>

<p align="center">
  <a href="docs/readme/screenshot-main-zh.png"><img src="docs/readme/screenshot-main-zh.png" width="900" alt="丹青主界面：左侧图片会话与图层，中间画布，右侧 AI 修图 Chat"></a>
</p>

丹青（DanQing）是一个原生桌面图片工作区，使用 Rust 和 GPUI Kit 构建。它把图片会话、AI 生图与修图对话、非破坏性画布工具、本地拼图和多供应商模型管理整合在一个应用中。丹青没有自建后端：程序使用你自己的 API Key，直接连接你配置的 AI 图像供应商。

## 功能

下方为丹青的实际界面截图。

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/readme/screenshot-chat-zh.png"><img src="docs/readme/screenshot-chat-zh.png" width="400" alt="AI 修图 Chat：先文生图，再以当前画布为参考按「Warm evening light」继续修改"></a>
      <h3>生图与修图，同一个对话</h3>
      <p>空白对话中输入描述即可文生图；附上参考图或使用当前画布时，同一个对话自动转为图生图。可设置分辨率、比例、质量和数量，最多 5 个会话同时请求，并可随时取消。</p>
    </td>
    <td width="50%" valign="top">
      <a href="docs/readme/screenshot-tools-zh.png"><img src="docs/readme/screenshot-tools-zh.png" width="400" alt="顶部工具栏的 13 项 AI 图像处理工具，右侧对话中是提线稿的结果"></a>
      <h3>13 项 AI 图像处理工具</h3>
      <p>变清晰、消除、去水印、抠图、扩图、拼图、局部替换、文字替换、图片修复、换风格（17 种预设）、AI 重绘、相似图和提线稿。悬停或按 Tab 聚焦工具即可预览效果。</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/readme/screenshot-main-zh.png"><img src="docs/readme/screenshot-main-zh.png" width="400" alt="图片会话与图层列表，旁边是带缩放手柄的画布"></a>
      <h3>画布、图层与会话</h3>
      <p>多组图片会话独立管理，每个图层都有自己的撤销/重做历史。滚轮缩放、拖拽平移、四角等比缩放，大图预览支持旋转，可导出 PNG、JPEG 或 WebP。</p>
    </td>
    <td width="50%" valign="top">
      <a href="docs/readme/screenshot-providers-zh.png"><img src="docs/readme/screenshot-providers-zh.png" width="400" alt="供应商设置：两个供应商、OpenAI 兼容接口、已掩码的 API Key、获取模型列表按钮和已选模型"></a>
      <h3>自带 API Key</h3>
      <p>支持 OpenAI、Grok (xAI) 和 OpenAI 兼容接口。可添加多个供应商和自定义模型，一键获取模型列表，并在顶栏快速切换模型。</p>
    </td>
  </tr>
</table>

此外还包括：

- **选区与蒙版**：画笔、橡皮擦与智能连通选区，支持容差、追加、减去、识别背景、反选和撤销/重做。
- **本地拼图**：在网格画布上排列本地文件或图库素材，离线合成并导出 2048 × 1536 PNG。
- **中英文界面**：在设置中随时切换「中文」或「English」，即时生效并持久保存。
- **深色工作室主题**：深色工作区，辅以少量石青、石绿与朱砂丹青点缀。

## 下载

[v0.1.0](https://github.com/timeroar/dan-qing/releases/tag/v0.1.0) 便携包已发布在 [GitHub Releases](https://github.com/timeroar/dan-qing/releases) 页面，请按系统选择对应的包：

| 平台 | 架构 | 便携包 | 可执行文件 |
| --- | --- | --- | --- |
| Windows | x64 | [DanQing-0.1.0-windows-x64-portable.zip](https://github.com/timeroar/dan-qing/releases/download/v0.1.0/DanQing-0.1.0-windows-x64-portable.zip) | <code>danqing.exe</code> |
| Windows | ARM64 | [DanQing-0.1.0-windows-arm64-portable.zip](https://github.com/timeroar/dan-qing/releases/download/v0.1.0/DanQing-0.1.0-windows-arm64-portable.zip) | <code>danqing.exe</code> |
| macOS | Apple Silicon（arm64） | [DanQing-0.1.0-macos-arm64-portable.tar.gz](https://github.com/timeroar/dan-qing/releases/download/v0.1.0/DanQing-0.1.0-macos-arm64-portable.tar.gz) | <code>danqing</code> |
| macOS | Intel（x64） | [DanQing-0.1.0-macos-x64-portable.tar.gz](https://github.com/timeroar/dan-qing/releases/download/v0.1.0/DanQing-0.1.0-macos-x64-portable.tar.gz) | <code>danqing</code> |
| Linux | x64 | [DanQing-0.1.0-linux-x64-portable.tar.gz](https://github.com/timeroar/dan-qing/releases/download/v0.1.0/DanQing-0.1.0-linux-x64-portable.tar.gz) | <code>danqing</code> |
| Linux | ARM64 | [DanQing-0.1.0-linux-arm64-portable.tar.gz](https://github.com/timeroar/dan-qing/releases/download/v0.1.0/DanQing-0.1.0-linux-arm64-portable.tar.gz) | <code>danqing</code> |

解压到任意可写目录后，直接运行 <code>danqing</code>（Windows 下为 <code>danqing.exe</code>）即可，无需安装器。

**签名状态**：当前便携包**未进行代码签名或公证**。如遇 Windows SmartScreen 或 macOS Gatekeeper 提示，请先核对校验值，再决定是否放行。

**校验值**：每次发布都附带 [SHA256SUMS.txt](https://github.com/timeroar/dan-qing/releases/download/v0.1.0/SHA256SUMS.txt)，请在运行前核对下载文件的 SHA-256：

~~~bash
# Linux / macOS
sha256sum -c SHA256SUMS.txt --ignore-missing
# macOS 如未安装 sha256sum，可用：
shasum -a 256 -c SHA256SUMS.txt --ignore-missing
~~~

~~~powershell
# Windows PowerShell
Get-FileHash -Algorithm SHA256 .\DanQing-0.1.0-windows-x64-portable.zip
~~~

**随包附带的许可证材料**：所有平台的便携包均附带 <code>LICENSE</code>、<code>LICENSE-COMMERCIAL.md</code>、<code>NOTICE</code>、<code>THIRD_PARTY.md</code>、<code>REBUILD.md</code>、<code>licenses/DEPENDENCIES.txt</code>、<code>licenses/Third-party.txt</code>、<code>licenses/GPUI-Apache-2.0.txt</code>、<code>licenses/Lucide.txt</code>、<code>licenses/MPL-2.0.txt</code> 以及 <code>licenses/mpl-sources/</code>（含未修改的 MPL-2.0 对应源码包和校验值）。

## 使用注意事项与安全

- **无自建后端，直连供应商**：程序直接从本机向你配置的图像供应商发起请求。导入、本地拼图、选区、预览与导出均可完全离线使用。
- **本机明文保存 API Key**：供应商配置中的密钥**未加密**保存在本机 <code>providers.json</code> 中（Unix 平台文件权限为 <code>0600</code>）。请妥善保护本机配置目录，切勿共享。
- **单实例运行**：请勿同时运行多个实例编辑同一数据目录。
- **取消请求限制**：取消会中止本地等待并忽略迟到结果，但远端服务端仍可能继续处理或计费。
- **未捆绑的外部系统组件**：程序依赖系统图形驱动（Vulkan / OpenGL / D3D11 / Metal）、系统字体，以及 Linux 下的桌面文件门户（<code>xdg-desktop-portal</code>）。便携包不捆绑上述系统组件。

<details>
<summary><strong>本机存储路径</strong></summary>

为兼容已有会话与供应商配置，配置和数据目录继续沿用 <code>shadewisp</code> 名称：

| 内容 | 路径 |
| --- | --- |
| 界面语言 | <code>dirs::config_dir()/shadewisp/language.json</code> |
| 供应商及默认项 | <code>dirs::config_dir()/shadewisp/providers.json</code> |
| 会话、草稿、历史、选区、图层和素材索引 | <code>dirs::data_local_dir()/shadewisp/workspace.json</code> |
| 原件与缩略图 | 同一数据目录下的 <code>images/</code> 与 <code>thumbnails/</code> |

</details>

## 从源码构建

<details>
<summary><strong>环境要求、构建与验证命令</strong></summary>

仓库通过 <code>rust-toolchain.toml</code> 固定 Rust <code>1.100.1</code> 工具链，并保留 <code>Cargo.lock</code>。

- **通用**：Rust <code>1.100.1</code>（rustup）、Python 3（用于第三方声明和依赖清单检查）
- **Linux**：C/C++ 工具链、<code>pkg-config</code>、FreeType、XCB、<code>xkbcommon</code>、<code>xkbcommon-x11</code>、Wayland 开发库，以及 Vulkan/OpenGL 运行时
  ~~~bash
  sudo apt-get install -y build-essential pkg-config libfreetype6-dev libfontconfig1-dev \
    libxcb1-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
    libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libvulkan-dev
  ~~~
- **Windows**：Visual Studio Build Tools（MSVC C++ 组件）与 Windows SDK
- **macOS**：Xcode Command Line Tools

~~~bash
python3 scripts/check_notices.py --check
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo build --release --locked --bin danqing
~~~

</details>

## 许可证

丹青（DanQing）的自有代码与原创素材采用 **AGPL-3.0 + 商业双许可**：

- **[GNU Affero General Public License v3.0（AGPL-3.0-only）](LICENSE)**：个人使用以及遵循 AGPL-3.0 条款的开源使用免费。
- **[商业授权（LICENSE-COMMERCIAL.md）](LICENSE-COMMERCIAL.md)**：如需闭源修改、集成到商业产品或免除 AGPL-3.0 条款，须向版权人 <code>timeroar</code> 获取商业授权。

第三方依赖与图标资源（包括 GPUI、GPUI Kit、Lucide / Feather 图标以及 MPL-2.0 依赖）均保留各自原有版权和许可证。

## 项目文档

[贡献说明](CONTRIBUTING.md) · [安全说明](SECURITY.md) · [行为准则](CODE_OF_CONDUCT.md) · [版权声明 NOTICE](NOTICE) · [第三方说明](THIRD_PARTY.md) · [MPL-2.0 组件重新构建说明](REBUILD.md)

[许可证全文（AGPL-3.0）](LICENSE) · [商业授权说明](LICENSE-COMMERCIAL.md)

<p align="center"><a href="https://github.com/timeroar/dan-qing">timeroar / dan-qing</a> · <a href="https://github.com/timeroar/dan-qing/releases">发布记录</a> · <a href="README.md">English</a></p>
