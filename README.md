# OrigiCue 溯词 — Windows 桌面版

**OrigiCue（溯词）Windows 桌面版** 是一款本地优先（Local-First）的 **个人灵感与知识库 + AI 提示词反推与版本管理** 工作台，基于 **Tauri v2 + Rust + React 18 + TypeScript + Tailwind CSS + SQLite（FTS5）** 构建。

## 核心特性

- **个人知识库 / 灵感箱（默认首页 `#/`）**：随时收集笔记、网页链接（自动抓标题/摘要/封面）、图片、视频、提示词与图文混排条目；支持 SQLite FTS5 全文检索、分类排序、标签重命名/合并、手动触发单条/批量 AI 整理（支持一键撤销与剪贴板桥接整理）、以及 Markdown / JSON 打包导出。
- **多模态提示词反推（`#/reverse`）**：支持图片（JPG/PNG/WebP）与视频（MP4/MOV/WebM，≤ 200MB、≤ 180s）反推结构化中英文提示词、负向提示词、多维结构化标签与 Midjourney / Stable Diffusion / Sora / Veo 预设，支持多轮精修并一键存入项目或知识库。
- **极简版 ↔ 标准版一键来回切换**：固定位于左上角品牌栏右侧的统一按钮（两种模式下位置完全一致），亦可配合系统设置或主窗口快捷键 `Ctrl+Shift+M` 随时切换，偏好持久化落库；极简版隐藏左侧大边栏与复杂筛选，单栏聚焦「灵感速记」与「提示词反推」。
- **三窗口 + 系统托盘 + 全局快捷键**：
  - 主窗口（`main`）：承载知识库、反推工作台、项目与提示词版本库、设置；
  - 双模式悬浮小窗（`quick`，`#/quick`）：全局快捷键默认 `Ctrl+Shift+O` 优先以「速记收集」模式唤起，可一键切至「快速反推」；
  - 悬浮投递窗（`dropzone`，`#/dropzone`，默认关闭）：160×160 极简置顶无边框投递目标，拖入文件/链接/文本直入灵感箱。
- **多 Provider 统一抽象**：内置离线 Mock 模式（免 API Key 开箱体验）、Google Gemini（默认 `gemini-4-hydrogen`，兼容 `gemini-helium` / `gemini-4-neon` / `gemini-4-carbon`）、OpenAI-Compatible、Anthropic Claude、合法人工剪贴板桥接（`clipboard_bridge`）以及默认关闭的实验性本地 CLI 桥接骨架（`cli_bridge`）。
- **安全应用内签名更新**：内置基于官方 `tauri-plugin-updater`（Ed25519 验签）的在线（`latest.json`）与离线（`.zip`）双模式更新，升级过程 100% 保留 `origicue.db`、`media/` 与 Windows 凭据管理器中的 API Key；详见 [docs/updater.md](./docs/updater.md)。
- **本地资产与平滑升级**：包名保持 `com.origicue.desktop`，数据库 `origicue.db` 支持幂等版本化无损迁移（既有项目/提示词/版本/知识库/设置零丢失）；API Key 仅存于 Windows 凭据管理器（Credential Manager）；日志与错误严格脱敏；严禁任何浏览器 Cookie/Session 抓取或网页逆向。

---

## 环境要求（Windows 10/11 x64）

1. **Node.js**（>= 20）与 **pnpm**（建议使用 `pnpm.cmd`）：
   ```powershell
   node -v
   pnpm.cmd -v
   ```
2. **Microsoft C++ Build Tools**（含「使用 C++ 的桌面开发」工作负载与 Windows 10/11 SDK）：
   - 下载 Visual Studio Build Tools：<https://visualstudio.microsoft.com/visual-cpp-build-tools/>
   - 或通过 WinGet 安装：
     ```powershell
     winget install Microsoft.VisualStudio.2022.BuildTools --override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
     ```
3. **Rustup（Rust 工具链，MSVC ABI）**：
   - 下载安装：<https://rustup.rs/>（或 `winget install Rustlang.Rustup`）
   - 确认工具链：
     ```powershell
     rustc --version
     cargo --version
     ```
4. **WebView2 Runtime**：Windows 11 默认内置，Windows 10 如缺失请安装 [Microsoft Edge WebView2](https://developer.microsoft.com/microsoft-edge/webview2/)。
5. **FFmpeg（可选，推荐用于视频封面与关键帧抽取）**：
   ```powershell
   winget install Gyan.FFmpeg
   ```
   > 未安装 FFmpeg 时图片反推与 Mock 模式仍可正常使用；视频处理将给出清晰的安装提示或降级处理。

---

## 安装依赖与开发运行

在 Windows PowerShell 环境下（若系统禁用 `.ps1`，请始终使用 `pnpm.cmd` / `npx.cmd`）：

```powershell
# 1. 合并最新 PATH（新安装 Rust/FFmpeg 后）
$env:Path = [Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [Environment]::GetEnvironmentVariable('Path','User')

# 2. 安装前端与 Tauri CLI 依赖
pnpm.cmd install

# 3. 仅启动前端 Vite 开发服务器（浏览器调试）
pnpm.cmd dev

# 4. 启动完整 Tauri 桌面应用开发模式
pnpm.cmd tauri:dev
```

## 常用检查与打包命令

```powershell
# TypeScript 类型检查
pnpm.cmd typecheck

# 前端单元测试（Vitest）
pnpm.cmd test

# 构建前端静态资源
pnpm.cmd build

# 构建 Windows 安装包（NSIS / MSI）
pnpm.cmd tauri:build

# 一键构建带 Ed25519 签名的在线/离线更新包（产出至 release-updates/，详见 docs/updater.md）
pnpm.cmd build:update -- --notes "本次更新说明"

# Rust 后端检查与单元测试
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
```

---

## 项目架构

```text
origicue-desktop/
├── docs/
│   ├── requirements.md          # 需求规格、知识库 V1、非目标、安全合规红线与扩展点
│   ├── ipc-contract.md          # 全量 72 个 Tauri Command / 9 个 Event 契约、FTS5 方案与目录所有权
│   ├── updater.md               # 应用内 Ed25519 签名更新（在线 + 离线包）、演练与发布指南
│   └── browser-extension.md     # 浏览器扩展未来安全接入预留设计（本阶段不启动监听端口）
├── scripts/
│   └── build-update.mjs         # 一键签名构建并生成 latest.json 与离线更新包 .zip
├── .github/workflows/
│   └── release.yml              # 手动触发（workflow_dispatch）Windows 签名发布模板
├── src/                         # React 18 + Vite + TypeScript + Tailwind 前端
│   ├── types/                   # 前后端 100% 对齐的 TypeScript 契约类型与 IPC 常量
│   ├── lib/                     # IPC 封装、变量模板、工具函数
│   ├── components/              # UI 组件、知识库/灵感箱、反推工作室、项目库、版本 Diff、设置抽屉
│   └── pages/                   # 知识库首页 (#/)、反推 (#/reverse)、双模式小窗 (#/quick)、悬浮投递窗 (#/dropzone)
└── src-tauri/                   # Tauri v2 + Rust 后端
    ├── capabilities/            # 按窗口拆分的最小权限配置（main.json / quick.json / dropzone.json）
    ├── icons/                   # 应用与托盘图标
    ├── tauri.conf.json          # 三窗口（main / quick / dropzone）、CSP 与打包配置
    └── src/
        ├── error.rs             # 统一错误码、中文提示与密钥/路径脱敏
        ├── models.rs            # 跨模块共享 DTO 与枚举
        ├── state.rs             # AppState（SQLite 连接、目录、取消令牌、托盘态）
        ├── db/                  # SQLite v1→v2 幂等迁移、FTS5 检索、CRUD、种子数据
        ├── storage/             # 本地媒体目录管理、防路径穿越、项目与知识库导出落盘
        ├── secrets/             # Windows Credential Manager (keyring) 封装
        ├── media/               # FFmpeg 探测、媒体导入、视频抽帧与纯 Rust 拼图
        ├── linkmeta/            # SSRF 安全防护链接元信息抓取与封面落盘
        ├── updater/             # Ed25519 签名校验、在线 latest.json 与离线 .zip 更新引擎
        ├── prompts/             # 反推与知识库 AI 整理系统提示词与结构化 JSON 解析器
        ├── providers/           # Mock / OpenAI-Compatible / Gemini / Anthropic / Clipboard / CLI
        └── commands/            # 按领域拆分的 72 个 Tauri Command 处理器
```

## 数据存放路径

- 应用数据根目录：`%LOCALAPPDATA%\com.origicue.desktop`（与 Tauri `$APPLOCALDATA` 保持一致，确保 `asset://` 协议安全预览）
  - 数据库：`%LOCALAPPDATA%\com.origicue.desktop\origicue.db`
  - 媒体资源：`%LOCALAPPDATA%\com.origicue.desktop\media\`
  - 临时抽帧缓存：`%LOCALAPPDATA%\com.origicue.desktop\cache\`
- API Key：安全存放于 Windows 凭据管理器（服务名 `com.origicue.desktop`），不在磁盘明文保存。
