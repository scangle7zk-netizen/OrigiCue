# OrigiCue 溯词（Windows 桌面试用版）— 需求规格与架构边界

> 本文档由 `architect` 维护，定义 **OrigiCue Desktop** 试用版（Trial P0）的功能范围、非目标、安全合规红线与扩展预留点。所有下游研发（`rust-core` / `rust-providers` / `rust-media` / `frontend` / `qa` / `verifier`）以本文件与 [ipc-contract.md](./ipc-contract.md) 为单一事实来源（SSOT）。

---

## 1. 产品定位

**OrigiCue Desktop（溯词桌面版）** 是一款 **本地优先（Local-First）、Windows 原生体验** 的 **个人灵感与知识库 + AI 提示词反推与版本管理** 工作台，基于 **Tauri v2 + Rust + React 18 + TypeScript + Tailwind CSS + 本地 SQLite（含 FTS5 全文检索）** 构建。

核心体验目标：
- **随时收集与速记**：默认首页为「个人知识库 / 灵感箱」（`#/`）；后台常驻系统托盘，全局快捷键（默认 `Ctrl+Shift+O`）优先以**速记收集模式**呼出双模式悬浮小窗（`quick`），并可一键切换至「快速反推」模式；另提供可选的极简置顶「悬浮投递窗（`dropzone`，默认关闭）」，支持随时拖入图片/视频/链接/文本直入灵感箱。
- **手动触发 AI 整理（绝不静默后台消费）**：灵感箱支持单条或批量**手动触发** AI 自动起标题、写摘要、推荐分类与标签，整理前自动保存 `PreOrganizeSnapshot` 快照支持一键撤销；同时支持合法人工「剪贴板桥接整理」与离线 Mock 整理。
- **开箱即用**：内置高质量离线 Mock 引擎与预置示例知识条目/项目，零 API Key 也能完整体验灵感收集、全文检索、AI 整理、图片/视频反推、变量填充、版本 Diff 与回滚、Markdown/JSON 导出。
- **多模型自由接入**：统一 Provider 抽象层，支持 OpenAI-Compatible（含国内中转/硅基流动/DeepSeek/Qwen-VL/Ollama/LM Studio）、Google Gemini（默认 `gemini-4-hydrogen`，亦支持 `gemini-helium` / `gemini-4-neon` / `gemini-4-carbon` / `gemini-3.5-flash-lite` / `gemini-3.1-flash-lite`）、Anthropic Claude、人工剪贴板桥接（`clipboard_bridge`）以及默认关闭的实验性本地 CLI 桥接骨架（`cli_bridge`）。
- **本地数据主权与平滑升级**：包名保持 `com.origicue.desktop`，数据库 `origicue.db` 与媒体资产统一存放在 `%LOCALAPPDATA%\com.origicue.desktop`（Tauri `$APPLOCALDATA`），支持从 v1 平滑迁移到 v2 零数据丢失；API Key 仅存于 Windows 凭据管理器（Credential Manager），永不落盘明文、永不回传前端明文。

---

## 2. 试用版 P0 功能范围

### 2.1 三窗口布局、路由调整与 Windows 桌面原生体验
- **主窗口（`main`）**：标题 `OrigiCue 溯词 - 个人灵感与知识库`，默认 `1280×820`（最小 `960×640`）：
  - **默认首页 `#/`**：个人知识库 / 灵感箱（支持顶部快速收集栏、灵感箱/已整理/已归档视图、分类树、标签云、FTS5 全文搜索、批量操作与右侧详情抽屉/面板）；
  - **`#/reverse`**：图片/视频反推工作室（保留全部既有反推、精修、剪贴板桥接与存入项目/存入知识库能力）；
  - **`#/projects`、`#/projects/:id`、`#/prompts/:id`**：项目库与提示词版本/变量工坊（既有能力零退化）；
  - **`#/settings`**：Provider、图片/视频/知识整理默认模型路由、视频限制、FFmpeg、桌面托盘/快捷键/悬浮投递窗设置。
- **双模式快速小窗（`quick`）**：标题 `OrigiCue 速记与快速反推`，默认 `560×680`、初始隐藏、置顶悬浮（`alwaysOnTop: true`），路由 `#/quick`：
  - 全局快捷键（默认 `Ctrl+Shift+O`）优先以 **`capture`（速记收集）模式**唤起，可一键切换至 **`reverse`（快速反推）模式**；
  - 速记模式支持秒记文字、粘贴链接（自动触发可选元信息抓取）、粘贴截图/拖入图片直入灵感箱（`capturedVia = "quick_window"`）；
  - 关闭小窗仅隐藏不退出进程，再次唤起零延迟。
- **悬浮投递窗（`dropzone`）**：默认 `160×160`、置顶无边框（`alwaysOnTop: true`、`decorations: false`、`resizable: false`、`skipTaskbar: true`）、**默认关闭**（`visible: false`，`settings.dropzoneEnabled = false`），路由 `#/dropzone`：
  - 支持从桌面/资源管理器/浏览器拖入图片、视频、链接或纯文本，直接快速收集入灵感箱（`capturedVia = "dropzone"`）并推送 `origicue://dropzone-captured` 提示；
  - 严格最小权限（仅拖拽、隐藏、聚焦与事件），关闭事件仅隐藏不销毁。
- **系统托盘（Tray）**：
  - 菜单项：「打开 OrigiCue 主窗口」「速记收集 (`Ctrl+Shift+O`)」「快速反推」「显示/隐藏悬浮投递窗」「退出 OrigiCue」；
  - 主窗口点击关闭按钮时，默认最小化到托盘（`minimizeToTrayOnClose = true`，可在设置中切换为直接退出）。

### 2.2 媒体导入与视频预处理（Rust + FFmpeg）
- **图片支持**：`.jpg` / `.jpeg` / `.png` / `.webp`，支持拖拽、文件选择对话框、系统剪贴板粘贴导入；统一复制到 `%LOCALAPPDATA%\com.origicue.desktop\media\YYYY-MM\` 并生成安全相对路径。
- **视频支持**：`.mp4` / `.mov` / `.webm`，试用版上限 **200 MB** 且时长 **≤ 180 秒**（可在设置中下调，硬上限 200MB / 180s）。
- **FFmpeg 探测与抽帧**：
  - 自动探测系统 PATH、Windows 注册表 Machine/User PATH、WinGet/Scoop/Chocolatey 常见路径以及用户自定义 FFmpeg 路径；
  - 缺失 FFmpeg 时友好提示安装指引并优雅降级（不崩溃、不阻断图片反推或 Mock 模式）；
  - 视频预处理抽取：封面缩略图（`_thumb.jpg`）、均匀关键帧（默认 6 帧，最多 12 帧），以及使用纯 Rust `image` crate 拼接的九宫格/网格拼图（Contact Sheet），供不支持原生视频的视觉模型一次性理解跨帧动态与运镜；
  - 全程通过 `origicue://media-progress` 事件推送进度。

### 2.3 多模态提示词反推与多 Provider 体系
- **统一输出契约（`ReverseResult`）**：
  - `title`、`modality`（`IMAGE | VIDEO`）、`sourceType`（`REVERSE_IMAGE | REVERSE_VIDEO`）、`targetModel`、`styleBias`；
  - `promptEn`（英文生成提示词）、`promptZh`（中文提示词）、`negativePrompt`（负向提示词）；
  - `structuredTags`（9 维结构化拆解：`subject`、`style`、`composition`、`lighting`、`color`、`cameraMotion`、`quality`、`mood`、`environment`）；
  - `targetPresets`（`midjourney`、`stableDiffusion`、`sora`、`veo` 针对性预设）；
  - `tags`（标签数组）、媒体元数据与所用 Provider/Model 溯源信息。
- **风格偏向（`StyleBias`）**：
  - `PHOTOREALISTIC`（写实摄影）
  - `ANIME`（动漫插画）
  - `RENDER_3D`（3D 渲染）
  - `CINEMATIC`（影视运镜）
- **6 类 Provider 契约**：
  1. `mock`：内置本地高质量演示引擎，免 Key 开箱即用；
  2. `openai_compatible`：兼容 `/v1/chat/completions` 多模态视觉接口（OpenAI、OpenRouter、SiliconFlow、Qwen-VL、Ollama 等）；
  3. `gemini`：Google Gemini REST API，默认 `gemini-4-hydrogen`，推荐清单含 `gemini-helium`、`gemini-4-hydrogen`、`gemini-4-neon`、`gemini-4-carbon`、`gemini-3.5-flash-lite`、`gemini-3.1-flash-lite`；自动拦截并替换已弃用模型（`gemini-1.5-*`、`gemini-2.0-*`、`gemini-2.5-*`、`gemini-4-argon`）；
  4. `anthropic`：Anthropic Messages API（Claude 视觉模型）；
  5. `clipboard_bridge`：合法合规的「人工剪贴板桥接」模式——生成标准化反推指令包并复制到剪贴板，用户自行粘贴至任意外部 AI 工具，将回复复制后由 OrigiCue 解析回 `ReverseResult`；
  6. `cli_bridge`：实验性本地 CLI 桥接骨架（**默认关闭**，需显式开启开关并确认合规声明，见第 4 节）。
- **独立路由配置**：支持在设置中分别为「图片反推」与「视频反推」指定不同的默认 Provider 与模型（例如图片走高性价比视觉模型，视频走原生支持视频的 Gemini）。
- **任务取消与连接测试**：支持 `cancel_reverse_analysis` 取消进行中的请求，支持 `test_provider_connection` 验证配置与连通性。

### 2.4 本地项目与提示词版本管理（SQLite）
- **项目管理**：创建/编辑/删除项目，支持分类（`AI_ART` / `AI_VIDEO` / `AGENT_DEV` / `GENERAL`）、标签、README（Markdown）、封面图、可见性标记（`PRIVATE` / `PUBLIC`）、开源标记与协议（`MIT` / `CC-BY-4.0` / `CC0` / `All-Rights-Reserved`）。
- **提示词与版本历史**：
  - 支持手动创建或从反推结果「一键存入项目」（新建提示词 v1 或追加为已有提示词新版本）；
  - 每次编辑保存生成递增版本号（`v1, v2, ...`）与变更说明（`changelog`）；
  - 版本左右 Diff 对比（前端 `diff` 库渲染）与一键回滚（生成新版本号，保留不可变历史）；
  - `{{变量名}}` 模板解析与实时变量填充工坊，一键复制渲染后的最终提示词。
- **导出能力**：支持将项目导出为结构化 Markdown 文档或标准 JSON 资产包（`schemaVersion: "1.0"`，与网页版 OrigiCue 格式对齐）。
- **首次启动预置数据**：首次初始化空数据库时自动写入 2~3 个精简高质量示例项目（与网页版风格一致），便于零配置体验。

### 2.5 个人知识库 / 灵感箱（V1 增量模块）
- **多模态条目管理**：支持 `note`（笔记/速记）、`link`（网页链接）、`image`（图片）、`video`（视频）、`prompt`（提示词收藏）、`mixed`（图文混排）6 种类型，支持 `inbox`（灵感箱待整理）/ `organized`（已整理）/ `archived`（已归档）三态流转、置顶（`pinned`）与收藏（`favorite`）、多图/多视频媒体附件。
- **分类与标签体系**：
  - 内置与自定义分类（图标、颜色、排序），支持新建、编辑、拖拽/排序与删除（内置分类受保护不可删）；
  - 独立标签管理：支持按关键词筛选、重命名、将两个标签合并（自动去重并同步全文索引）与删除。
- **全文检索与多维筛选**：
  - 基于 SQLite FTS5 外部内容表 + `trigram` 分词覆盖标题、正文、摘要、来源 URL 与标签文本（`< 3` 字符自动安全回退 `LIKE` 匹配，保障中英文短词精准命中）；
  - 支持按类型、状态、分类、多标签、置顶/收藏、时间区间与排序方式组合筛选。
- **链接元信息安全抓取（`fetch_link_metadata`）**：
  - 仅放行公开 `http://` / `https://` 网址，强制 SSRF 防护（拦截私网、回环、链路本地 IP，除非测试显式注入）、限时限量解析 `<title>` / Open Graph / canonical / 缩略图并安全落盘至 `media/`；抓取失败非阻断，保留原链接供手动重试。
  - 点击外部链接通过 `open_external_url` 校验 `http://`/`https://` 后调用系统默认浏览器打开。
- **手动触发 AI 整理与一键撤销**：
  - 支持单条手动整理与勾选/灵感箱批量整理（独立可配置的默认整理 Provider 与模型，支持实时 `origicue://organize-progress` 进度与随时取消）；
  - 支持 `clipboard_bridge` 剪贴板桥接人工整理模式（复制整理指令 → 粘贴回 JSON 解析）；
  - 整理前自动保存 `PreOrganizeSnapshot`（原标题/摘要/分类/标签/状态/类型），支持一键撤销最近一次 AI 整理。
- **双向联动与导出**：
  - 反推结果一键「存入知识库」（`save_reverse_to_knowledge`）；
  - 知识库条目一键「转存到项目提示词」（`save_knowledge_to_project`）；
  - 支持全量、按分类或按当前筛选条件导出为结构化 Markdown 或 JSON（`export_knowledge`，打包相对路径媒体且绝不覆盖已有文件）。

### 2.6 DIY 面板与系列导图（Custom Boards & Maps，V1 一级模块）
- **一级导航与多视图工作台（`#/boards`、`#/boards/:boardId`）**：
  - 标准模式下在一级侧边栏新增「DIY 面板」（`nav-boards`）；极简模式继续专注于「知识库 / 灵感箱」与「反推工作台」（显式按 `testId` 过滤，不依赖数组下标切片）。
  - 每个自定义面板支持 3 种联动视图：**卡片视图（`cards`）**、**表格视图（`table`）**、**系列导图（`map`，支持同一面板创建多张导图）**。
- **内置模板与 8 种自定义字段**：
  - 内置 5 套开箱模板：`movies`（影视追剧清单）、`anime`（二次元追番与系列）、`books`（阅读书单与笔记）、`games`（游戏通关与评测）、`blank`（空白自定义面板），并支持完全自定义字段增删改排序；
  - 8 种强类型字段：`select`（带色选项 + `isPrimaryStatus` 主状态胶囊）、`counter`（非负整数 + `isPrimaryCounter` 快捷 `+1`/`-1` 计数器）、`rating`（5 星或 10 分制）、`multiselect`、`date`、`text`、`textarea`、`url`（打开前仅放行 `http://`/`https://` 经既有 `open_external_url`）；
  - 卡片/表格/导图节点上的一键切状态、计数器 `+1`/`-1`、评分修改全部经 `patch_board_item_field` 原子落库，并推送 `origicue://board-changed` 实时同步全视图。
- **多导图与自由画布（React Flow v12 + Dagre）**：
  - 支持 3 种节点类型：`item`（引用面板条目，实时展示封面/主状态/主计数器/评分）、`group`（分组容器，如「正片系列」「剧场版」「第一季」）、`note`（自由备注便签）；
  - 支持 6 种有向关系连线：`sequel`（续作）、`prequel`（前传）、`spinoff`（外传/衍生）、`order`（推荐顺序）、`related`（关联）、`custom`（自定义关系）；
  - 支持 Dagre 一键自动排版（`LR` 左右 / `TB` 上下）、防抖批量保存布局与视口（`batch_update_board_map_layout`）、知识库条目双向关联（`link_board_item_knowledge`）、画布 PNG 导出（前端 `html-to-image` 导出 base64 → Rust 校验 PNG 魔数后防覆盖落盘）以及整面板 Markdown（含每张导图的 Mermaid 流程图）与 JSON 导出（含相对媒体打包）。
- **手动触发 AI 辅助生成与剪贴板桥接**：
  - 严格遵守「仅手动触发、绝不静默后台调用」红线；
  - 支持 AI 生成自定义面板字段 Schema 与示例条目预览（`ai_generate_board_schema`），支持 AI 为当前面板生成系列导图草案（分组、复用/新建条目、备注节点与连线，`ai_generate_board_map`），均推送 `origicue://board-ai-progress`、支持 `CancelToken` 取消与剪贴板桥接模式；
  - AI 导图草案经用户预览确认后，通过 `apply_generated_board_map` 在单个 SQLite 事务中一键落库。

---

## 3. 试用版非目标（Non-Goals）

以下能力明确**不在** V1 范围内，避免范围蔓延：
1. **自动后台静默 AI 整理**：绝不在用户未点击操作时自动调用 LLM 消耗配额或修改用户笔记；所有 AI 整理必须由用户显式手动触发。
2. **浏览器扩展本地 HTTP 监听端点**：仅在 [docs/browser-extension.md](./browser-extension.md) 输出架构与安全接入方案并预留 `capturedVia = "browser_extension"`，本阶段不启动本地 HTTP Server。
3. **云端账号体系 / 多端云同步 / 在线探索广场托管**：桌面版为单机本地优先应用，不包含远端服务器部署或多人协作。
4. **Owner / Guest 访客模式与口令认证**：桌面端运行在用户本机账户下，不引入 Web 端 Cookie 访客切换。
5. **内置文生图 / 文生视频生成推理引擎**：OrigiCue 聚焦「灵感收集、反推、组织、版本管理与复用」。
6. **自动更新服务端（Updater Server）与 macOS/Linux 打包**：聚焦 **Windows 10/11 x64** 交付。

---

## 4. 安全与合规红线（绝对禁止事项）

> [!CAUTION]
> 以下红线对全部代码模块强制生效，由 `verifier` 在最终验收时逐项审计：

1. **严禁抓取浏览器 Cookie / Session 或逆向网页端白嫖订阅**：
   - 严禁读取 Chrome / Edge / Firefox 等浏览器本地 Cookie 数据库、LocalStorage、IndexedDB 或注入脚本操控第三方 AI 网页版（ChatGPT / Gemini / Claude / Poe 等）；
   - 严禁逆向非公开网页端私有接口以绕过官方 API 计费或风控。
2. **`cli_bridge` 实验骨架合规约束**：
   - 默认开关 `settings.enableExperimentalCliBridge = false`；
   - 仅作为可扩展本地命令行桥接骨架预留，**严禁**在未开启开关时执行任何外部 CLI；
   - 用户手动开启前，UI 必须明确展示条款与合规提示（仅允许调用用户自行安装并获得授权的官方 CLI / 本地模型工具，严禁违反第三方服务条款或抓取凭据）；
   - 仅通过 `std::process::Command` 直接执行可执行文件并传参数组（禁止 `cmd /C` 或 PowerShell 字符串拼接，防止命令注入）。
3. **凭据与日志零泄漏**：
   - 所有 API Key 仅通过 `keyring` 存入 Windows Credential Manager，SQLite 与配置文件中严禁保存明文 Key；
   - 所有 IPC 错误响应与日志文件均经过 `error::sanitize_sensitive_text` 脱敏，剥离 `AIza...`、`sk-...`、`Bearer ...`、`x-api-key`、`?key=...` 及本机绝对路径。
4. **Tauri 最小权限原则**：
   - `capabilities/default.json` 严禁向前端暴露任意文件系统读写（`fs:allow-*` 通配）或任意命令执行（`shell:allow-execute`）；
   - 所有文件拷贝、FFmpeg 调用、SQLite 读写与外部 HTTP 请求全部收口在 Rust 后端 `#[tauri::command]` 中，并强制校验路径规范化（防 `..` 路径穿越）。
5. **只读参考仓库保护**：
   - 严禁修改参考网页版目录 `D:\anti\origicue` 中的任何文件。

---

## 5. 预留扩展点（Post-P0 Roadmap）

1. **网页版 OrigiCue SQLite 数据库导入（`D:\anti\origicue\data\origicue.db`）**：
   - 桌面版 SQLite Schema 与网页版 Prisma 模型（`Project` / `Prompt` / `PromptVersion`）保持字段级语义对齐；
   - 未来可新增 `import_web_origicue_db(dbPath, uploadsDir)` 命令：以只读模式打开网页版 `origicue.db`，按 `slug` 去重合并项目与提示词版本，并将 `data/uploads/` 对应媒体拷贝至 `%LOCALAPPDATA%\com.origicue.desktop\media\imported\` 同时重写相对路径；
   - 不导入网页版的 `AppSetting.geminiApiKeyEncrypted`（因密钥加密方式不同，桌面端要求在 Windows Credential Manager 中重新录入）。
2. **自定义提示词模板与反推 Schema 预设**：`src-tauri/src/prompts/` 独立模块化，未来可支持用户自定义系统提示词与目标模型预设（如 Flux、Kling、Seedance、Runway Gen-4）。
3. **本地目录监视 / 批量反推队列**：`AppState` 已内置基于 `requestId` 的取消令牌表，未来可扩展多任务并发队列与文件夹监听。
4. **剪贴板后台监听开关**：已预留 `origicue://clipboard-detected` 事件与 `check_clipboard_media` 命令，P0 采用按需检测（唤起小窗/点击粘贴时触发），后续可平滑升级为可选后台监听。
