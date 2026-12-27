<div align="center">

# 🦋 Morpho — 万物皆可转

**本地、极速、隐私优先的全格式转换器。** 图片 · 音视频 · 文档 · 表格 · 演示 · PDF · OCR

[English](#english) | [中文](#中文)

</div>

<img src="docs/screenshot.png" alt="Morpho 主界面" width="720"/>

---

<a name="中文"></a>

## 为什么是 Morpho

市面上的转换器要么把你的文件上传到别人的服务器，要么是数百 MB 的 Electron 套壳。Morpho 的答案：

- 🔒 **100% 本地处理** — 无网络请求、无遥测、无账号。文件永远不离开你的电脑。
- ⚡ **Rust 核心** — 原生性能，多任务并行转换，逐文件实时进度，随时取消。
- 🧰 **六引擎合一** — 内置 FFmpeg、LibreOffice、Poppler、Tesseract、Pandoc、qpdf，装完即用，零环境配置。
- 🖥️ **GUI + CLI** — 同一个引擎内核：图形界面给日常使用，`morpho` 命令行给自动化脚本。
- 🌍 **中英双语** · 深浅主题 · 免安装便携版
- 📜 **MIT 协议** — 个人与企业均可自由使用（第三方引擎协议说明见 [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md)）。

## 功能矩阵

| 类别 | 输入 | 输出 |
|---|---|---|
| 图片 | png jpg webp gif bmp tiff ico avif heic | png jpg webp gif bmp tiff ico avif · pdf · txt(OCR) |
| 视频 | mp4 mkv webm mov avi m4v wmv flv | mp4 mkv webm mov avi m4v wmv flv · gif(两遍调色板高清) · mp3/m4a 等提取 · 首帧图片 |
| 音频 | mp3 wav flac ogg opus m4a aac | 全组互转 |
| 文档 | doc docx odt rtf txt md html epub | pdf docx odt rtf html md epub txt |
| 表格 | xlsx xls ods csv | xlsx csv pdf ods html |
| 演示 | pptx ppt odp | pdf |
| PDF | pdf | **docx/odt/rtf/html（版式还原引擎）** · md · txt(可保留版面) · png/jpg(逐页) · 合并 · 拆分 · AES-256 加解密 |
| OCR | 图片 · 扫描件 | **可搜索 PDF（隐藏文字层）** · **docx（扫描件自动 OCR 兜底）** · txt（eng + chi_sim） |

命令行查看实时矩阵：`morpho formats`（逐格式列出全部可行目标）。

## 安装

从 [Releases](../../releases) 下载（提供轻量按需版与全量离线版）：

- **Windows Lite (`Morpho-Lite_*_x64-setup.exe`, ~10 MB，推荐)** — 轻量安装包，点击右上角「引擎」面板或运行 `morpho engines --install <name>` 按需下载所需转换引擎，下载后完全离线运行
- **Windows Full (`Morpho_*_x64-setup.exe`)** — 内置全部 6 个引擎的纯离线包，适合断网环境
- **macOS Apple Silicon (`Morpho_aarch64.app.tar.gz`, ~5 MB)** — 轻量安装包，自动发现 Homebrew / 系统已装引擎（含 `/Applications/LibreOffice.app`），也支持在右上角「引擎」面板一键安装

## 命令行

```bash
morpho convert *.png --to webp              # 批量图片
morpho convert clip.mov --to mp4 --preset web   # 视频压缩预设: wechat | web | archive
morpho convert report.docx --to pdf --out ~/docs
morpho convert scan.pdf --to spdf           # 扫描件 -> 可搜索 PDF（逐页 OCR）
morpho convert paper.pdf --to docx          # PDF -> Word 版式还原
morpho formats docx                          # 查询 docx 能转什么
morpho engines                               # 检查引擎状态
morpho engines --install ffmpeg              # 按需安装单个引擎（或 --install all）
morpho pdf merge a.pdf b.pdf -o merged.pdf   # PDF 工具
morpho pdf split book.pdf -o pages/
morpho pdf encrypt secret.pdf -p 密码
morpho pdf rotate in.pdf -o out.pdf -d 90      # 旋转页面（90/180/270）
morpho pdf delete in.pdf -o out.pdf -p 1,3-5   # 删除页面
morpho pdf reorder in.pdf -o out.pdf --order 3,1,2  # 重排页面
morpho pdf compress in.pdf -o out.pdf         # 压缩体积
morpho serve --port 8080                      # 本地 HTTP API（仅绑定 127.0.0.1）
```

## 从源码构建

```bash
# 0) 依赖: Node 18+, Rust 1.77+, Python 3 (引擎下载脚本)
npm install
python scripts/fetch_engines.py   # 下载 FFmpeg/LibreOffice/Poppler/Tesseract/Pandoc/qpdf 到 engines/
npm run tauri build               # 产出 NSIS 安装包
npm run tauri dev                 # 开发模式
bash scripts/e2e_test.sh          # E2E 回归测试（29 条转换链路）
```

macOS：无需手动软链，Morpho 会自动发现 Homebrew（`/opt/homebrew/bin`、`/usr/local/bin`）及 `/Applications/LibreOffice.app` 中的引擎，也可直接在 GUI「引擎」面板或命令行执行 `morpho engines --install <name>` 一键安装。构建轻量 `Morpho.app`：

```bash
./scripts/build_mac.sh            # 产出瘦版 Morpho.app（引擎不入包体）
./scripts/build_mac.sh --desktop  # 顺手拷到桌面
```

## 本地 HTTP API

morpho serve 在本机启动一个 JSON API（仅绑定 127.0.0.1，供脚本和本地应用调用，不对外暴露）：

```bash
morpho serve --port 8080
# 提交转换
curl -X POST localhost:8080/convert -d @request.json
# 查询任务
curl localhost:8080/jobs/1
# 取消
curl -X POST localhost:8080/jobs/1/cancel
# 格式矩阵 / 引擎状态
curl localhost:8080/formats
curl localhost:8080/engines
```

## 架构

```
crates/morpho-engine   纯 Rust 转换引擎（GUI 与 CLI 共用）
  ├─ 图片管线          image crate，纯本地零依赖
  ├─ 音视频管线        FFmpeg sidecar，-progress 实时进度，两遍 GIF 调色板
  ├─ 文档管线          LibreOffice headless（独立 profile 隔离）
  ├─ PDF 管线          Poppler + qpdf
  ├─ PDF→Word          自研版式还原：pdftohtml 坐标提取 → 几何重排 → docx
  ├─ OCR 管线          Tesseract（eng+chi_sim，可搜索 PDF / 扫描件自动兜底）
  └─ 队列              tokio 并行 + 信号量并发上限 + 广播事件 + 协作取消
crates/morpho-cli      命令行入口
src/                   Tauri 2 前端（Vite + TypeScript，零框架）
src-tauri/             Tauri 主进程（IPC、事件桥、缩略图、历史）
scripts/               引擎获取 / 图标生成
```

## Roadmap

- [x] PDF → Word 版式还原引擎（自研：pdftohtml 几何重排 → docx）
- [ ] 相机 RAW 解码（cr2/cr3/nef/arw/dng）
- [ ] PDF → Word：表格精细版式与多栏阅读顺序
- [ ] 视频 → 图片序列帧 / 图片 → 幻灯片视频
- [ ] 自动更新器 + 代码签名
- [ ] macOS / Linux 官方包

## 对比

| | Morpho | 飞鼠格式 | 在线转换站 |
|---|---|---|---|
| 文件上传云端 | ❌ 永不 | ❌ | ✅ |
| 批量并行 + 实时进度 | ✅ | 部分 | 视网站 |
| CLI 自动化 | ✅ | ❌ | ❌ |
| 许可证 | MIT | 非商用自定义 | — |
| 引擎 | Rust + 6 sidecar | Electron + 5 | — |

---

<a name="english"></a>

## Why Morpho

Most converters either upload your files to someone else's server, or are
hundreds of megabytes of Electron. Morpho's answer:

- 🔒 **100% local** — no network calls, no telemetry, no accounts. Files never leave your machine.
- ⚡ **Rust core** — native speed, parallel batch jobs, per-file live progress, instant cancel.
- 🧰 **Lite + Full editions** — grab the ~10 MB **Lite** installer and install engines on demand (`morpho engines --install <name>` or via the in-app Engines panel), or use the **Full** offline Windows bundle with all 6 engines pre-packaged.
- 🖥️ **GUI + CLI** — one engine kernel behind both.
- 🌍 **English & 中文** · dark/light · portable-friendly.
- 📜 **MIT licensed** — free for personal and commercial use.

See the matrix and CLI examples above. Build from source:

```bash
npm install
python scripts/fetch_engines.py   # optional: only needed for Full offline bundle
npm run tauri build
bash scripts/e2e_test.sh          # E2E regression suite (29 pipelines)
```

macOS: Morpho automatically discovers system/Homebrew engines (including `/Applications/LibreOffice.app`) and supports one-click Homebrew installation from the Engines panel or `morpho engines --install <name>`. Run `./scripts/build_mac.sh` for a slim `Morpho.app`.

## License

MIT © 2026 Morpho contributors. Bundled engines keep their own licenses
(FFmpeg GPL/LGPL, LibreOffice MPL-2.0, Poppler GPL-2.0, Tesseract Apache-2.0,
Pandoc GPL-2.0+, qpdf Apache-2.0). Morpho invokes them as separate executables;
see [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) for full notices and
upstream source links.
