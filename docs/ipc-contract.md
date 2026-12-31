# OrigiCue 溯词桌面版 — IPC 契约、事件规范与目录所有权

> 本文档为前后端与多 Agent 协作的**唯一接口契约**。
> - 前端类型定义位于 [src/types/](../src/types/)；
> - Rust 公共模型与错误契约位于 [src-tauri/src/models.rs](../src-tauri/src/models.rs) 与 [src-tauri/src/error.rs](../src-tauri/src/error.rs)；
> - **序列化约定**：所有结构体使用 `#[serde(rename_all = "camelCase")]`；Tauri `#[tauri::command]` 的 Rust `snake_case` 参数名由 Tauri v2 自动映射为前端 `invoke(cmd, { camelCase })`。

---

## 1. 窗口定义、按窗最小权限与路由规范

应用采用 **Vite 单入口 SPA + React Router v6 `HashRouter`**，三窗口共享同一前端包：

| 窗口 Label | 入口 URL | 默认尺寸 / 最小尺寸 | 初始可见 | 特殊属性与关闭行为 | Capability 文件 |
|---|---|---|---|---|---|
| `main` | `index.html`（默认 `#/` 知识库，`#/reverse` 反推，`#/projects` 项目库，`#/settings` 设置） | `1280×820` / `960×640` | `true` | 居中启动；关闭时若 `settings.minimizeToTrayOnClose === true` 则隐藏至系统托盘，否则退出进程 | `capabilities/main.json`（窗口/事件/dialog/clipboard/notification，零 fs/shell） |
| `quick` | `index.html#/quick`（双模式：默认 `capture` 速记收集，可切 `reverse` 快速反推） | `560×680` / `460×560` | `false` | `alwaysOnTop: true`、`skipTaskbar: true`；全局快捷键 `Ctrl+Shift+O` 默认以 `capture` 模式唤起；关闭按钮仅隐藏 | `capabilities/quick.json`（仅窗口/事件/clipboard，无 dialog/notification/fs/shell） |
| `dropzone` | `index.html#/dropzone`（极简悬浮投递窗） | `160×160` / `140×140` | `false` | `alwaysOnTop: true`、`decorations: false`、`resizable: false`、`skipTaskbar: true`；默认关闭（受 `settings.dropzoneEnabled` 控制）；关闭事件仅隐藏 | `capabilities/dropzone.json`（仅拖拽 `allow-start-dragging`、隐藏、聚焦与事件，零 dialog/clipboard/notification/fs/shell） |

### 本地媒体安全预览规范
- 数据库与导出 JSON 中仅持久化**相对路径**（如 `media/2026-12/a1b2c3.png`）。
- Rust DTO 同时返回 `absolutePath`（如 `C:\Users\<user>\AppData\Local\com.origicue.desktop\media\2026-12\a1b2c3.png`）。
- 前端统一调用 `@tauri-apps/api/core` 的 `convertFileSrc(absolutePath)` 渲染 `<img>` / `<video>`。
- `tauri.conf.json` 的 `assetProtocol.scope` 严格限定为 `["$APPLOCALDATA/media/**", "$APPLOCALDATA/cache/**"]`。

---

## 2. 统一错误模型（`IpcError` / `AppError`）

所有 `#[tauri::command]` 统一返回 `Result<T, AppError>`。序列化后的 JSON 结构如下：

```json
{
  "code": "PROVIDER_AUTH_FAILED",
  "message": "Provider 鉴权失败，请检查设置中的 API Key 或访问权限。",
  "details": "HTTP 401: Unauthorized",
  "retryable": false
}
```

### 错误码与中文提示映射表

| `code`（`ErrorCode`） | 默认中文用户提示 | `retryable` | 适用场景 |
|---|---|---|---|
| `VALIDATION_ERROR` | 输入参数校验失败，请检查填写内容。 | `false` | 空标题、非法枚举、格式不支持、超大小/时长限制 |
| `NOT_FOUND` | 未找到请求的资源，可能已被删除。 | `false` | 项目、提示词、版本、Provider、文件不存在 |
| `CONFLICT` | 数据冲突，请更换名称或标识后重试。 | `false` | 项目 slug 冲突、唯一约束冲突 |
| `DB_ERROR` | 本地数据库读写异常，请重试或检查存储空间。 | `false` | SQLite 建表、查询、事务失败 |
| `STORAGE_ERROR` | 本地文件存储访问失败，请检查目录权限与磁盘空间。 | `false` | 媒体拷贝、写入导出文件、路径穿越拦截 |
| `SECRET_STORE_ERROR` | Windows 凭据管理器读写失败，请检查系统凭据服务。 | `false` | `keyring` 写入/读取/删除异常 |
| `FFMPEG_UNAVAILABLE` | 未检测到 FFmpeg，请安装 FFmpeg 或在设置中指定其路径。 | `false` | 视频预处理需要 FFmpeg 但未探测到 |
| `MEDIA_PROCESSING_FAILED` | 媒体文件解析或视频抽帧失败，请更换编码或素材重试。 | `false` | 损坏媒体、ffprobe/ffmpeg 执行异常、拼图失败 |
| `MEDIA_LIMIT_EXCEEDED` | 媒体超出试用版限制（视频最大 200MB 且不超过 180 秒）。 | `false` | 文件大小或视频时长超过配置限制 |
| `PROVIDER_NOT_CONFIGURED` | 所选 Provider 未启用或尚未配置 API Key。 | `false` | 缺少 Key 或 Provider 被禁用 |
| `PROVIDER_AUTH_FAILED` | Provider 鉴权失败，请检查 API Key 是否正确及模型权限。 | `false` | 401 / 403 / API_KEY_INVALID |
| `PROVIDER_RATE_LIMITED` | 模型请求频率或配额已达上限，请稍后重试或切换 Mock 模式。 | `true` | 429 / RESOURCE_EXHAUSTED |
| `PROVIDER_TIMEOUT` | 模型响应超时，请检查网络连接或适当调大超时时间。 | `true` | 请求超时 / 网络中断 |
| `PROVIDER_NETWORK_ERROR` | 网络连接失败，请检查网络、代理或自定义 Base URL。 | `true` | DNS / TLS / TCP 连接错误 |
| `PROVIDER_RESPONSE_INVALID` | 模型返回内容无法解析为标准结构化 JSON，请重试。 | `true` | 非法 JSON、缺少必填字段、响应为空 |
| `CLIPBOARD_ERROR` | 系统剪贴板读取或写入失败，请重试。 | `false` | 剪贴板为空、非图片、权限冲突 |
| `LINK_FETCH_FAILED` | 链接元信息抓取失败，请检查网址是否可访问或稍后重试。 | `true` | 目标 URL 不可达、超限、SSRF 拦截或解析失败 |
| `UPDATE_ERROR` | 检查或执行应用更新失败，请检查网络连接或稍后重试。 | `true` | 更新源网络失败、安装过程异常 |
| `UPDATE_SIGNATURE_INVALID` | 更新包数字签名校验失败，已中止安装以保护您的系统安全。 | `false` | Ed25519 / Minisign 验签不通过、文件被篡改或缺少签名 |
| `UPDATE_PACKAGE_INVALID` | 更新包格式无效、损坏或版本不满足升级条件，请重新获取官方更新包。 | `false` | 离线 `.zip` 损坏、Zip Slip 路径穿越、缺 `latest.json` 或版本号不大于当前版本 |
| `FEATURE_DISABLED` | 该实验性功能默认关闭，请在设置中确认合规说明后手动启用。 | `false` | 未启用 `enableExperimentalCliBridge` 时调用 `cli_bridge` |
| `CANCELLED` | 任务已取消。 | `false` | 用户主动调用 `cancel_reverse_analysis` |
| `INTERNAL_ERROR` | 应用发生内部异常，请查看脱敏日志或重试。 | `false` | 其他未归类内部错误 |

> **安全脱敏硬约束**：`message` 与 `details` 在构造和序列化前均须经 `sanitize_sensitive_text` 脱敏，严禁包含任何 API Key（`sk-...`、`AIza...`、`Bearer ...`）或本机用户目录绝对路径。

---

## 3. 全量 Tauri Command 清单（103 个：既有 72 个兼容 + DIY 面板与系列导图 V1 新增 31 个）

### 3.1 桌面与系统（`commands/desktop.rs` — Owner: `rust-core`，共 9 个）

| 命令名 | 前端入参（camelCase） | 返回值 | 说明 |
|---|---|---|---|
| `get_app_info` | 无 | `AppInfo` | 获取应用版本、数据目录、数据库路径、媒体目录与 FFmpeg 摘要状态 |
| `show_window` | `{ label: "main" \| "quick" \| "dropzone", focus?: boolean, mode?: "capture" \| "reverse" }` | `void` | 显示并聚焦指定窗口；当 `label === "quick"` 时按 `mode`（默认 `capture`）发送 `origicue://quick-open` |
| `hide_window` | `{ label: "main" \| "quick" \| "dropzone" }` | `void` | 隐藏指定窗口 |
| `open_data_dir` | `{ subpath?: "media" \| "logs" \| "cache" }` | `void` | 在资源管理器中打开 `%LOCALAPPDATA%\com.origicue.desktop` 或指定白名单子目录 |
| `reveal_media_in_explorer` | `{ mediaPath: string }` | `void` | 校验相对路径安全位于 `media/` 或 `cache/` 内，通过 `explorer.exe /select,<abs>` 定位文件 |
| `check_clipboard_media` | 无 | `ClipboardInspection` | 检测剪贴板中是否存在图片、本地媒体路径或可解析的反推 JSON/文本 |
| `open_external_url` *(V1 新增)* | `{ url: string }` | `void` | 严格校验仅允许 `http://` 或 `https://`（拒绝 `file://`/`javascript:` 等及控制字符），直接调系统默认浏览器打开（禁 `cmd /C`） |
| `set_dropzone_visible` *(V1 新增)* | `{ visible: boolean }` | `boolean` | 显示或隐藏悬浮投递窗 `dropzone`，同步持久化 `settings.dropzoneEnabled` 并广播 `origicue://settings-changed` |
| `get_dropzone_visible` *(V1 新增)* | 无 | `boolean` | 返回悬浮投递窗 `dropzone` 当前是否可见 |

**`get_app_info` 出参示例：**
```json
{
  "appName": "OrigiCue",
  "appVersion": "0.1.0",
  "dataDir": "C:\\Users\\Alice\\AppData\\Local\\com.origicue.desktop",
  "dbPath": "C:\\Users\\Alice\\AppData\\Local\\com.origicue.desktop\\origicue.db",
  "mediaDir": "C:\\Users\\Alice\\AppData\\Local\\com.origicue.desktop\\media",
  "platform": "windows",
  "arch": "x86_64",
  "ffmpegStatus": {
    "available": true,
    "version": "7.1",
    "ffmpegPath": "C:\\ffmpeg\\bin\\ffmpeg.exe",
    "ffprobePath": "C:\\ffmpeg\\bin\\ffprobe.exe",
    "source": "system_path"
  }
}
```

### 3.2 应用设置与 Provider 管理（`commands/settings.rs` — Owner: `rust-core`）

| 命令名 | 前端入参（camelCase） | 返回值 | 说明 |
|---|---|---|---|
| `get_settings` | 无 | `AppSettings` | 读取全局应用设置（默认 Provider/Model、视频限制、快捷键、托盘、主题、实验开关） |
| `update_settings` | `{ payload: UpdateSettingsPayload }` | `AppSettings` | 增量更新设置；若修改快捷键则实时重新注册，若修改托盘行为则同步 `AppState` |
| `list_providers` | 无 | `ProviderConfig[]` | 列出所有内置与自定义 Provider（包含从 `keyring` 派生的 `hasApiKey` / `maskedApiKey`） |
| `upsert_provider` | `{ payload: UpsertProviderPayload }` | `ProviderConfig` | 新增或更新 Provider 元数据（不含明文 API Key） |
| `delete_provider` | `{ providerId: string }` | `void` | 删除自定义 Provider（内置 Provider 不可删除，返回 `VALIDATION_ERROR`）并清理其 keyring 条目 |
| `set_provider_api_key` | `{ providerId: string, apiKey: string }` | `ProviderSecretStatus` | 将 API Key 安全写入 Windows Credential Manager |
| `clear_provider_api_key` | `{ providerId: string }` | `ProviderSecretStatus` | 从 Windows Credential Manager 移除指定 Provider 的 API Key |

**`get_settings` 出参示例：**
```json
{
  "imageProviderId": "builtin-mock",
  "imageModel": "mock-vision-v1",
  "videoProviderId": "builtin-mock",
  "videoModel": "mock-video-v1",
  "defaultStyleBias": "PHOTOREALISTIC",
  "maxVideoSizeMb": 200,
  "maxVideoDurationSec": 180,
  "videoKeyframeCount": 6,
  "ffmpegCustomPath": null,
  "minimizeToTrayOnClose": true,
  "globalShortcut": "Ctrl+Shift+O",
  "theme": "system",
  "defaultProjectId": null,
  "enableExperimentalCliBridge": false,
  "defaultOrganizeProviderId": "builtin-mock",
  "defaultOrganizeModel": "mock-v1",
  "dropzoneEnabled": false,
  "uiMode": "standard",
  "autoCheckUpdates": true,
  "updateEndpointUrl": null,
  "skippedUpdateVersion": null,
  "lastUpdateCheckAt": null,
  "knowledgeCtrlDragSelect": true,
  "knowledgeShiftRangeSelect": true,
  "knowledgeQuickTrashVisible": false,
  "updatedAt": "2026-12-26T16:48:00Z"
}
```

**内置默认 Provider 预设清单（由 `rust-core` 在首次启动写入 SQLite）：**
- `builtin-mock`（`kind: "mock"`，默认启用，`defaultModel: "mock-v1"`）
- `builtin-gemini`（`kind: "gemini"`，`defaultModel: "gemini-4-hydrogen"`，候选 `["gemini-4-hydrogen", "gemini-helium", "gemini-4-neon", "gemini-4-carbon", "gemini-3.5-flash-lite", "gemini-3.1-flash-lite"]`）
- `builtin-openai`（`kind: "openai_compatible"`，`baseUrl: "https://api.openai.com/v1"`，`defaultModel: "gpt-4o-mini"`）
- `builtin-anthropic`（`kind: "anthropic"`，`baseUrl: "https://api.anthropic.com"`，`defaultModel: "claude-sonnet-4-20250514"`）
- `builtin-clipboard`（`kind: "clipboard_bridge"`，`defaultModel: "manual-clipboard"`，无需 API Key）
- `builtin-cli`（`kind: "cli_bridge"`，`enabled: false`，`defaultModel: "local-cli"`，受 `enableExperimentalCliBridge` 门控）

### 3.3 项目管理（`commands/projects.rs` — Owner: `rust-core`）

| 命令名 | 前端入参（camelCase） | 返回值 | 说明 |
|---|---|---|---|
| `list_projects` | `{ query?: ListProjectsQuery }` | `ProjectSummary[]` | 按关键词/分类/可见性/开源状态筛选项目列表 |
| `get_project` | `{ idOrSlug: string }` | `ProjectDetail` | 获取项目详情及下属提示词摘要列表 |
| `create_project` | `{ payload: CreateProjectPayload }` | `ProjectDetail` | 新建项目（自动生成唯一 slug） |
| `update_project` | `{ id: string, payload: UpdateProjectPayload }` | `ProjectDetail` | 更新项目信息、README、封面或协议 |
| `delete_project` | `{ id: string }` | `void` | 删除项目（级联删除其提示词与版本） |
| `export_project` | `{ payload: ExportProjectPayload }` | `ExportResult` | 导出项目为 Markdown 或 JSON；若提供 `outputPath` 则由 Rust 写文件，否则返回内容文本 |

### 3.4 提示词与版本管理（`commands/prompts.rs` — Owner: `rust-core`）

| 命令名 | 前端入参（camelCase） | 返回值 | 说明 |
|---|---|---|---|
| `list_prompts` | `{ query: ListPromptsQuery }` | `PromptSummary[]` | 列出指定项目或全局筛选的提示词列表 |
| `get_prompt` | `{ id: string }` | `PromptDetail` | 获取提示词完整详情与全部历史版本（按 `versionNumber` 降序） |
| `create_prompt` | `{ payload: CreatePromptPayload }` | `PromptDetail` | 手动创建提示词并生成 `v1` |
| `update_prompt` | `{ id: string, payload: UpdatePromptPayload }` | `PromptDetail` | 更新提示词标题、模态、目标模型与标签 |
| `delete_prompt` | `{ id: string }` | `void` | 删除提示词及全部版本 |
| `create_prompt_version` | `{ promptId: string, payload: CreatePromptVersionPayload }` | `PromptDetail` | 追加新版本（自动递增 `versionNumber`） |
| `rollback_prompt_version` | `{ promptId: string, payload: RollbackPromptVersionPayload }` | `PromptDetail` | 复制目标版本内容并生成最新版本号（保留不可变历史） |
| `save_reverse_to_project` | `{ payload: SaveReverseToProjectPayload }` | `PromptDetail` | 将 `ReverseResult` 一键存入项目（新建提示词 v1 或追加至已有 `targetPromptId`） |

### 3.5 媒体导入与视频预处理（`commands/media.rs` — Owner: `rust-media`）

| 命令名 | 前端入参（camelCase） | 返回值 | 说明 |
|---|---|---|---|
| `probe_ffmpeg` | `{ forceRefresh?: boolean }` | `FfmpegStatus` | 探测本机 `ffmpeg`/`ffprobe` 可用性与版本（优先使用 `settings.ffmpegCustomPath`） |
| `import_media_file` | `{ payload: ImportMediaFilePayload }` | `MediaInfo` | 将用户选择的本地图片/视频安全拷贝至 `%LOCALAPPDATA%\com.origicue.desktop\media\`，校验大小与视频时长并提取元信息与封面 |
| `import_media_from_clipboard` | 无 | `MediaInfo` | 从 Windows 系统剪贴板读取图片并保存为 PNG 至 `media/` |
| `preprocess_video` | `{ payload: PreprocessVideoPayload }` | `VideoPreprocessResult` | 抽取封面帧、均匀关键帧与可选网格拼图（Contact Sheet），全程触发 `origicue://media-progress` |
| `inspect_media` | `{ mediaPath: string }` | `MediaInfo` | 根据已导入的相对 `mediaPath` 返回当前完整元信息与绝对路径 |

**`import_media_file` 入参与出参示例：**
```json
// Request
{
  "payload": {
    "sourcePath": "D:\\Videos\\sample.mp4"
  }
}

// Response (MediaInfo)
{
  "mediaKind": "VIDEO",
  "relativePath": "media/2026-12/8f3a9c12.mp4",
  "absolutePath": "C:\\Users\\Alice\\AppData\\Local\\com.origicue.desktop\\media\\2026-12\\8f3a9c12.mp4",
  "thumbnailRelativePath": "media/2026-12/8f3a9c12_thumb.jpg",
  "thumbnailAbsolutePath": "C:\\Users\\Alice\\AppData\\Local\\com.origicue.desktop\\media\\2026-12\\8f3a9c12_thumb.jpg",
  "originalFilename": "sample.mp4",
  "mimeType": "video/mp4",
  "sizeBytes": 14582910,
  "width": 1920,
  "height": 1080,
  "durationSec": 12.4,
  "ffmpegUsed": true,
  "notice": null
}
```

### 3.6 反推执行与剪贴板桥接（`commands/reverse.rs` — Owner: `rust-providers`）

| 命令名 | 前端入参（camelCase） | 返回值 | 说明 |
|---|---|---|---|
| `test_provider_connection` | `{ providerId: string, modelOverride?: string }` | `ProviderTestResult` | 测试 Provider 连通性与 Key/配置有效性（Mock/Clipboard 直接返回本地状态） |
| `list_provider_models` | `{ providerId: string }` | `ProviderModelListResult` | 拉取 Provider 可用模型列表（`openai_compatible` 调用 `GET {baseUrl}/models`，其余返回内置推荐清单） |
| `run_reverse_analysis` | `{ payload: ReverseRequest }` | `ReverseResult` | 执行图片或视频反推；自动触发视频预处理（若未提供关键帧）与 `origicue://reverse-progress` |
| `refine_reverse_analysis` | `{ payload: RefineReverseRequest }` | `ReverseResult` | 基于已有 `ReverseResult` + 用户补充要求迭代精修提示词与预设 |
| `cancel_reverse_analysis` | `{ requestId: string }` | `boolean` | 取消指定 `requestId` 的进行中反推任务；存在且触发取消返回 `true` |
| `prepare_clipboard_bridge_package` | `{ payload: ClipboardBridgePreparePayload }` | `ClipboardBridgePackage` | 生成标准化反推提示指令并写入系统剪贴板，返回指令文本与待上传媒体（或视频拼图）绝对路径 |
| `parse_clipboard_bridge_response` | `{ payload: ClipboardBridgeParsePayload }` | `ReverseResult` | 解析用户粘贴回来的 JSON 或 Markdown 文本（若 `rawText` 为空则自动读取剪贴板）；解析失败时在 `AppError.rawOutput` 保留脱敏原文 |

**`run_reverse_analysis` 入参示例：**
```json
{
  "payload": {
    "requestId": "req-0194f3b2",
    "mediaPath": "media/2026-12/8f3a9c12.mp4",
    "mediaKind": "VIDEO",
    "styleBias": "CINEMATIC",
    "providerId": "builtin-gemini",
    "model": "gemini-4-hydrogen",
    "notes": "重点还原推轨节奏与青橙暗部层次",
    "keyframePaths": [
      "cache/kf-8f3a/frame_01.jpg",
      "cache/kf-8f3a/frame_02.jpg"
    ],
    "contactSheetPath": "cache/kf-8f3a/contact_sheet.jpg"
  }
}
```

**`ReverseResult` 出参示例：**
```json
{
  "requestId": "req-0194f3b2",
  "title": "变形宽银幕推轨调度电影级长镜头",
  "modality": "VIDEO",
  "sourceType": "REVERSE_VIDEO",
  "targetModel": "Veo / Sora",
  "styleBias": "CINEMATIC",
  "promptEn": "Anamorphic widescreen cinema sequence shot on ARRI Alexa 65...",
  "promptZh": "ARRI Alexa 65 拍摄的变形宽银幕电影级长镜头...",
  "negativePrompt": "shaky handheld, morphing artifacts, watermark, subtitles",
  "structuredTags": {
    "subject": "光影纵深中的建筑长廊与人物轮廓",
    "style": "好莱坞院线级变形宽银幕影视实拍",
    "composition": "2.39:1 宽银幕对称引导线构图",
    "lighting": "暖琥珀体积光束与低照度阴影对比",
    "color": "青橙电影调色",
    "cameraMotion": "缓慢推轨前进（Dolly-in）",
    "quality": "24fps 电影帧率、35mm 胶片颗粒",
    "mood": "克制、深邃、富有叙事张力",
    "environment": "薄雾弥漫的夜间现代建筑空间"
  },
  "targetPresets": {
    "midjourney": "Anamorphic widescreen cinema still... --ar 16:9 --style raw --v 6.1",
    "stableDiffusion": "cinematic film still, ARRI Alexa 65, anamorphic lens...",
    "sora": "Slow deliberate anamorphic dolly-in through mist-veiled architecture...",
    "veo": "24fps theatrical film sequence with steady Steadicam push-in..."
  },
  "tags": ["视频反推", "电影运镜", "Dolly推轨", "青橙调色"],
  "mediaPath": "media/2026-12/8f3a9c12.mp4",
  "mediaAbsolutePath": "C:\\Users\\Alice\\AppData\\Local\\com.origicue.desktop\\media\\2026-12\\8f3a9c12.mp4",
  "thumbnailPath": "media/2026-12/8f3a9c12_thumb.jpg",
  "thumbnailAbsolutePath": "C:\\Users\\Alice\\AppData\\Local\\com.origicue.desktop\\media\\2026-12\\8f3a9c12_thumb.jpg",
  "keyframePaths": [],
  "durationSec": 12.4,
  "width": 1920,
  "height": 1080,
  "providerId": "builtin-gemini",
  "providerKind": "gemini",
  "modelUsed": "gemini-4-hydrogen",
  "elapsedMs": 3420,
  "notice": null
}
```

### 3.7 个人知识库 / 灵感箱管理与联动（`commands/knowledge.rs` — Owner: `rust-core`，V1 新增 17 个）

| 命令名 | 前端入参（camelCase） | 返回值 | 说明 |
|---|---|---|---|
| `list_knowledge_items` | `{ query?: KnowledgeQuery }` | `KnowledgeListResult` | 多维筛选 + FTS5 全文搜索（`>=3` 字符走 `trigram`，`<3` 字符安全回退 `LIKE`）+ 计数汇总（`inboxCount` 等） |
| `get_knowledge_item` | `{ id: string }` | `KnowledgeItem` | 获取单条知识库条目完整详情（含媒体附件、标签、分类、链接元信息与 `preOrganizeSnapshot`） |
| `create_knowledge_item` | `{ payload: CreateKnowledgeItemPayload }` | `KnowledgeItem` | 新增条目（支持 6 种类型与来源标记），触发 `origicue://knowledge-changed`（若来自投递窗则额外触发 `origicue://dropzone-captured`） |
| `update_knowledge_item` | `{ id: string, payload: UpdateKnowledgeItemPayload }` | `KnowledgeItem` | 更新条目内容/标题/摘要/状态/分类/标签/媒体/置顶/收藏，同步 `tags_text` 与 FTS5，触发 `origicue://knowledge-changed` |
| `delete_knowledge_item` | `{ id: string }` | `void` | 删除知识库条目及关联标签/媒体引用，触发 `origicue://knowledge-changed` |
| `batch_update_knowledge_items` | `{ payload: BatchUpdateKnowledgePayload }` | `number` | 批量更新状态/分类/加减标签或批量删除，返回受影响条目数 |
| `list_knowledge_categories` | 无 | `KnowledgeCategory[]` | 按 `sort ASC` 列出所有知识分类及条目计数 |
| `upsert_knowledge_category` | `{ payload: UpsertKnowledgeCategoryPayload }` | `KnowledgeCategory` | 新增或更新分类（名称、图标、颜色、排序） |
| `reorder_knowledge_categories` | `{ categoryIds: string[] }` | `KnowledgeCategory[]` | 事务化批量重排分类顺序 |
| `delete_knowledge_category` | `{ id: string }` | `void` | 删除自定义分类（内置分类不可删除），原条目 `categoryId` 置空 |
| `list_knowledge_tags` | `{ q?: string }` | `KnowledgeTag[]` | 列出全部标签及关联条目数（支持按前缀/关键词过滤） |
| `rename_knowledge_tag` | `{ id: string, newName: string }` | `KnowledgeTag` | 重命名标签并刷新受影响条目的 `tags_text` 与 FTS5 索引 |
| `merge_knowledge_tags` | `{ sourceTagId: string, targetTagId: string }` | `KnowledgeTag` | 将源标签合并入目标标签（去重），删除源标签并刷新 `tags_text` 与 FTS5 |
| `delete_knowledge_tag` | `{ id: string }` | `void` | 删除标签并刷新受影响条目的 `tags_text` 与 FTS5 索引 |
| `save_reverse_to_knowledge` | `{ payload: SaveReverseToKnowledgePayload }` | `KnowledgeItem` | 将反推结果一键收藏入知识库（`kind = "prompt"`, `capturedVia = "reverse_result"`） |
| `save_knowledge_to_project` | `{ payload: SaveKnowledgeToProjectPayload }` | `PromptDetail` | 将知识库条目转存为项目提示词（新建 v1 或追加已有提示词新版本） |
| `export_knowledge` | `{ payload: ExportKnowledgePayload }` | `ExportResult` | 导出全量/指定分类/当前筛选知识条目为 Markdown 或 JSON，打包相对媒体且绝不覆盖已有文件 |

### 3.8 链接元信息抓取与手动 AI 整理（`commands/organize.rs` — Owner: `rust-providers`，V1 新增 7 个）

| 命令名 | 前端入参（camelCase） | 返回值 | 说明 |
|---|---|---|---|
| `fetch_link_metadata` | `{ payload: FetchLinkMetadataPayload }` | `LinkMetadata` | 安全抓取 `http://`/`https://` 网页元信息（SSRF 防护、限时限量、可选下载封面至 `media/`；若传 `itemId` 则同步回写条目） |
| `organize_knowledge_item` | `{ payload: OrganizeKnowledgeRequest }` | `OrganizeItemOutcome` | 单条**手动触发** AI 整理（支持可选 `overwriteTitle?: boolean`，默认 `false` 保护已有手动标题）：先保存 `PreOrganizeSnapshot`，调用所选整理 Provider 生成标题/摘要/分类/标签，回写条目并推送 `origicue://organize-progress` 与 `origicue://knowledge-changed` |
| `batch_organize_knowledge` | `{ payload: BatchOrganizeKnowledgeRequest }` | `BatchOrganizeResult` | 批量**手动触发** AI 整理（支持可选 `overwriteTitle?: boolean`，逐条保存快照、推送进度、支持 `CancelToken` 随时取消、返回成功/失败明细） |
| `cancel_knowledge_organize` | `{ requestId: string }` | `boolean` | 取消进行中的单条或批量整理任务 |
| `undo_knowledge_organize` | `{ itemId: string }` | `KnowledgeItem` | 从 `preOrganizeSnapshot` 恢复最近一次 AI 整理前的标题/摘要/分类/标签/状态/类型并清空快照 |
| `prepare_clipboard_organize_package` | `{ payload: ClipboardOrganizePreparePayload }` | `ClipboardOrganizePackage` | 组装人工剪贴板整理指令（含现有分类列表与严格 JSON Schema）并可选写入剪贴板 |
| `parse_clipboard_organize_response` | `{ payload: ClipboardOrganizeParsePayload }` | `OrganizeItemOutcome` | 容错解析粘贴/剪贴板中的整理 JSON（支持可选 `overwriteTitle?: boolean`），保存快照后应用至目标条目（解析失败在 `AppError.rawOutput` 保留脱敏原文） |

### 3.9 应用内签名更新（`commands/updater.rs` — Owner: `rust-providers`，新增 6 个）

> 所有更新操作均在 Rust 后端强制校验内置 Ed25519 公钥签名，前端无 `updater` / `process` 任意权限。

| 命令名 | 前端入参（camelCase） | 返回值 | 说明 |
|---|---|---|---|
| `check_for_updates` | `{ endpointOverride?: string, includeSkipped?: boolean }` | `UpdateCheckResult` | 检查在线更新源（默认 `DEFAULT_UPDATE_ENDPOINT` 或 `settings.updateEndpointUrl`），仅放行 HTTPS（或测试源），记录 `lastUpdateCheckAt`；若发现更高 SemVer 版本且未被跳过则缓存待下载会话 |
| `prepare_offline_update_package` | `{ zipPath: string }` | `UpdateCheckResult` | 校验并解压本地 `.zip` 更新包至 `tempfile::TempDir`（防 Zip Slip / 防超限），解析 `latest.json` 校验 SemVer 严格递增，使用内置公钥执行 Minisign/Ed25519 预验签，通过后进入待安装就绪态 |
| `download_update` | `{ requestId?: string }` | `UpdateReadyInfo` | 下载并验签当前待下载的在线更新包（离线包已完成预验签则直接返回就绪信息），全程推送 `origicue://update-progress` 并响应 `CancelToken` |
| `install_downloaded_update` | 无 | `void` | 对已验签且就绪的更新包执行 NSIS 被动安装并触发重启（绝不跳过验签，绝不触碰用户数据库、媒体目录与 Windows 凭据管理器） |
| `cancel_update_download` | `{ requestId?: string }` | `boolean` | 取消进行中的更新下载并清理临时会话 |
| `skip_update_version` | `{ version?: string \| null }` | `AppSettings` | 记录要忽略提醒的版本号（传入 `null`/空字符串则清除跳过记录），持久化至 `app_settings` |

### 3.10 DIY 面板与系列导图（`commands/boards.rs` — Owner: `rust-core`，V1 新增 25 个）

> 8 种自定义字段类型：`select`（带色选项 + `isPrimaryStatus`）、`counter`（非负整数 + `isPrimaryCounter`）、`rating`（`ratingMax: 5 | 10`）、`multiselect`、`date`、`text`、`textarea`、`url`（打开前仅放行 `http://`/`https://` 复用 `open_external_url`），均含 `showOnCard: boolean`、`sortOrder: number`。
> 3 种导图节点类型：`item` | `group` | `note`；6 种连线类型：`sequel` | `prequel` | `spinoff` | `order` | `related` | `custom`。

| 命令名 | 前端入参（camelCase） | 返回值 | 说明 |
|---|---|---|---|
| `list_board_templates` | 无 | `BoardTemplate[]` | 返回内置 5 套面板模板（`movies`/`anime`/`books`/`games`/`blank`）及字段定义 |
| `list_boards` | `{ query?: ListBoardsQuery }` | `BoardSummary[]` | 列出所有自定义面板及条目/导图数量汇总（支持按名称/描述关键词筛选） |
| `get_board` | `{ id: string }` | `BoardDetail` | 获取面板详情、字段 Schema 与下属全部导图摘要列表 |
| `create_board` | `{ payload: CreateBoardPayload }` | `BoardDetail` | 创建面板（支持指定 `templateId` 继承模板字段或传入自定义 `fields`） |
| `update_board` | `{ id: string, payload: UpdateBoardPayload }` | `BoardDetail` | 更新面板名称、描述、图标、配色、默认视图、字段 Schema 与排序 |
| `delete_board` | `{ id: string }` | `void` | 删除面板（外键级联删除条目、导图、节点与连线） |
| `export_board` | `{ payload: ExportBoardPayload }` | `ExportResult` | 导出整面板为 Markdown（含各导图 Mermaid 流程图）或 JSON，相对媒体安全打包且 `create_new(true)` 防覆盖 |
| `list_board_items` | `{ query: ListBoardItemsQuery }` | `BoardItemListResult` | 按关键词、主状态值、标签、置顶/收藏与排序分页查询面板条目并返回主状态分布计数 |
| `get_board_item` | `{ id: string }` | `BoardItem` | 获取单条面板条目完整字段与封面绝对路径 |
| `create_board_item` | `{ payload: CreateBoardItemPayload }` | `BoardItem` | 新建条目（校验 `fieldValues` 与字段 Schema 一致），推送 `origicue://board-changed` |
| `update_board_item` | `{ id: string, payload: UpdateBoardItemPayload }` | `BoardItem` | 更新条目元信息、封面（支持 `null` 清空）、自定义字段值、标签与关联知识 ID |
| `delete_board_item` | `{ id: string }` | `void` | 删除条目（外键级联清理引用该条目的导图节点），推送 `origicue://board-changed` |
| `patch_board_item_field` | `{ payload: PatchBoardItemFieldPayload }` | `BoardItem` | 原子更新单字段（一键切换主状态、计数器 `counterDelta: +1/-1` 钳制 `>=0`、评分等），推送 `origicue://board-changed` 即时同步全视图 |
| `link_board_item_knowledge` | `{ payload: LinkBoardItemKnowledgePayload }` | `BoardItem` | 关联或解除关联指定知识库条目 ID（校验知识条目存在），推送 `origicue://board-changed` |
| `list_board_maps` | `{ boardId: string }` | `BoardMapSummary[]` | 列出面板下所有系列导图摘要 |
| `get_board_map` | `{ mapId: string }` | `BoardMapDetail` | 返回导图详情、`nodes`、`edges` 与 `itemsById`（所引用条目的完整映射） |
| `create_board_map` | `{ payload: CreateBoardMapPayload }` | `BoardMapDetail` | 在面板下新建一张导图 |
| `update_board_map` | `{ mapId: string, payload: UpdateBoardMapPayload }` | `BoardMapDetail` | 更新导图名称、描述、方向（`LR`/`TB`）、视口与排序 |
| `delete_board_map` | `{ mapId: string }` | `void` | 删除导图（级联删节点与连线，不删面板条目） |
| `upsert_board_map_node` | `{ payload: UpsertBoardMapNodePayload }` | `BoardMapNode` | 新增或更新导图节点（`item`/`group`/`note`，支持 `parentGroupId: null` 脱离分组） |
| `delete_board_map_node` | `{ nodeId: string }` | `void` | 删除导图节点（外键级联删关联边，若为分组节点则子节点 `parent_group_id` 置空） |
| `batch_update_board_map_layout` | `{ payload: BatchUpdateBoardMapLayoutPayload }` | `BoardMapDetail` | 事务批量保存防抖后的节点位置/尺寸/分组归属与视口 JSON |
| `upsert_board_map_edge` | `{ payload: UpsertBoardMapEdgePayload }` | `BoardMapEdge` | 新增或更新导图有向边（校验源/目标节点同属本导图且非自环） |
| `delete_board_map_edge` | `{ edgeId: string }` | `void` | 删除导图连线 |
| `save_board_map_png` | `{ payload: SaveBoardMapPngPayload }` | `SaveBoardMapPngResult` | 校验前端画布导出的 PNG base64 魔数（`\x89PNG\r\n\x1a\n`）与体积上限（≤20MB），拒绝符号链接/设备前缀后以 `create_new(true)` 安全落盘 |

### 3.11 DIY 面板 AI 辅助生成与一键应用（`commands/board_ai.rs` — Owner: `rust-providers`，V1 新增 6 个）

> 严格遵守手动触发红线（绝不静默后台调用）；支持全部现有 Provider（含 Mock 与剪贴板桥接），解析失败在 `AppError.rawOutput` 保留脱敏原文。

| 命令名 | 前端入参（camelCase） | 返回值 | 说明 |
|---|---|---|---|
| `ai_generate_board_schema` | `{ payload: AiGenerateBoardSchemaRequest }` | `AiGenerateBoardSchemaOutcome` | 根据自然语言需求生成面板名称、配色图标、8 类自定义字段 Schema 与示例条目预览，推送 `origicue://board-ai-progress` |
| `ai_generate_board_map` | `{ payload: AiGenerateBoardMapRequest }` | `AiGenerateBoardMapOutcome` | 根据系列/主题描述及当前面板已有条目生成导图草案（分组、复用/建议新建条目、备注节点与关系连线），推送 `origicue://board-ai-progress` |
| `cancel_board_ai_generation` | `{ requestId: string }` | `boolean` | 通过 `AppState::cancel_request` 取消进行中的 AI 面板/导图生成任务 |
| `prepare_clipboard_board_ai_package` | `{ payload: ClipboardBoardAiPreparePayload }` | `ClipboardBoardAiPackage` | 针对 `schema` 或 `map` 生成包含严格 JSON Schema 的剪贴板指令包并可选复制到剪贴板 |
| `parse_clipboard_board_ai_response` | `{ payload: ClipboardBoardAiParsePayload }` | `ClipboardBoardAiParseResult` | 容错解析粘贴回的 JSON 产出面板 Schema 或导图草案（失败保留脱敏 `rawOutput`） |
| `apply_generated_board_map` | `{ payload: ApplyGeneratedBoardMapPayload }` | `BoardMapDetail` | 在单个 SQLite 事务中将用户预览确认后的分组、按标题去重/新建的条目、备注节点与连线写入目标导图（或新建导图），并推送 `origicue://board-changed` |

---

## 4. Tauri Event 规范（11 个）

所有后端推送事件统一以 `origicue://` 为前缀：

| 事件名称 | 常量名（TS / Rust） | Payload 类型 | 触发时机 |
|---|---|---|---|
| `origicue://media-progress` | `EVENT_MEDIA_PROGRESS` | `MediaProgressEvent` | 视频探测、抽帧、拼图阶段进度推送 |
| `origicue://reverse-progress` | `EVENT_REVERSE_PROGRESS` | `ReverseProgressEvent` | 反推准备、预处理、上传/请求、解析阶段与可选流式片段推送 |
| `origicue://quick-open` | `EVENT_QUICK_OPEN` | `QuickOpenEvent` | 全局快捷键或托盘/命令唤起 `quick` 窗口时发送，附带 `mode: "capture" \| "reverse"` 与剪贴板线索 |
| `origicue://clipboard-detected` | `EVENT_CLIPBOARD_DETECTED` | `ClipboardDetectedEvent` | 检测到剪贴板存在可导入媒体或反推 JSON 时推送 |
| `origicue://settings-changed` | `EVENT_SETTINGS_CHANGED` | `SettingsChangedEvent` | 任一窗口修改主题/快捷键/托盘/悬浮投递窗状态后广播，保持三窗口同步 |
| `origicue://organize-progress` *(V1 新增)* | `EVENT_ORGANIZE_PROGRESS` | `OrganizeProgressEvent` | 单条或批量 AI 知识整理各阶段与逐条进度推送 |
| `origicue://knowledge-changed` *(V1 新增)* | `EVENT_KNOWLEDGE_CHANGED` | `KnowledgeChangedEvent` | 知识条目/分类/标签发生增删改/整理/撤销后广播，保证 `main` / `quick` / `dropzone` 实时同步 |
| `origicue://dropzone-captured` *(V1 新增)* | `EVENT_DROPZONE_CAPTURED` | `DropzoneCapturedEvent` | 通过悬浮投递窗成功收集一条灵感后推送（携带 `itemId`、`kind`、`title` 供动效与主窗刷新） |
| `origicue://update-progress` *(Updater 新增)* | `EVENT_UPDATE_PROGRESS` | `UpdateProgressEvent` | 在线/离线更新检查、下载、Ed25519 验签、就绪、安装与取消进度推送 |
| `origicue://board-changed` *(Boards 新增)* | `EVENT_BOARD_CHANGED` | `BoardChangedEvent` | 面板、条目字段快捷更新、导图或一键应用变更后广播，保持卡片/表格/导图三视图实时同步 |
| `origicue://board-ai-progress` *(Boards 新增)* | `EVENT_BOARD_AI_PROGRESS` | `BoardAiProgressEvent` | AI 生成自定义面板 Schema 或系列导图草案时的阶段进度推送 |

### Event Payload 示例

```json
// origicue://media-progress
{
  "requestId": "req-0194f3b2",
  "stage": "extracting_keyframes",
  "progress": 55,
  "message": "正在抽取第 3 / 6 帧关键帧...",
  "currentFrame": 3,
  "totalFrames": 6
}

// origicue://reverse-progress
{
  "requestId": "req-0194f3b2",
  "providerId": "builtin-gemini",
  "model": "gemini-4-hydrogen",
  "stage": "calling_provider",
  "progress": 60,
  "message": "正在调用 Gemini (gemini-4-hydrogen) 进行多模态反推...",
  "partialText": null
}

// origicue://quick-open
{
  "source": "shortcut",
  "mode": "capture",
  "clipboardHint": {
    "hasImage": true,
    "mediaFilePath": null,
    "hasJsonCandidate": false,
    "textPreview": null
  }
}

// origicue://organize-progress
{
  "requestId": "org-0194f3c8",
  "itemId": "ki_8a2f...",
  "stage": "calling_provider",
  "progress": 50,
  "completedCount": 1,
  "totalCount": 3,
  "message": "正在使用 Gemini (gemini-4-hydrogen) 整理第 2 / 3 条灵感..."
}

// origicue://knowledge-changed
{
  "reason": "created",
  "itemIds": ["ki_8a2f..."]
}

// origicue://dropzone-captured
{
  "itemId": "ki_8a2f...",
  "kind": "image",
  "title": "未命名截图"
}

// origicue://update-progress
{
  "requestId": "upd-0194f4a1",
  "stage": "downloading",
  "progress": 64,
  "downloadedBytes": 2411724,
  "totalBytes": 3768320,
  "message": "正在下载 v0.1.1 更新包 (64%)..."
}

// origicue://board-changed
{
  "reason": "item_field_patched",
  "boardId": "board-9f21...",
  "itemIds": ["bitem-4e1a..."],
  "mapId": null
}

// origicue://board-ai-progress
{
  "requestId": "bai-0194f5c2",
  "target": "map",
  "stage": "calling_provider",
  "progress": 55,
  "message": "正在调用 Gemini 生成系列导图草案..."
}
```

---

## 5. SQLite v2 迁移与 FTS5 全文检索契约（供 `rust-core` 零歧义实现）

### 5.1 平滑升级要求（v1 → v2）
- 保持包名 `com.origicue.desktop` 与数据库文件 `origicue.db` 不变；
- 在 `schema_migrations` 中新增迁移版本 `2`，所有 `ALTER TABLE` / `CREATE TABLE IF NOT EXISTS` / 触发器均幂等执行；
- `app_settings` 表增量加列（带安全默认值）：
  - `default_organize_provider_id TEXT NOT NULL DEFAULT 'builtin-mock'`
  - `default_organize_model TEXT NOT NULL DEFAULT 'mock-v1'`
  - `dropzone_enabled INTEGER NOT NULL DEFAULT 0`
- 既有 `projects`、`prompts`、`prompt_versions`、`provider_configs`、`media_assets` 表与用户数据 100% 原样保留。

### 5.2 知识库核心表结构
1. `knowledge_categories`：`id TEXT PRIMARY KEY`, `name TEXT NOT NULL UNIQUE`, `icon TEXT NOT NULL DEFAULT 'folder'`, `color TEXT NOT NULL DEFAULT '#6366f1'`, `sort INTEGER NOT NULL DEFAULT 0`, `builtin INTEGER NOT NULL DEFAULT 0`, `created_at TEXT NOT NULL`, `updated_at TEXT NOT NULL`。
   - 首次迁移写入默认内置分类（如「灵感碎片」「AI 提示词」「设计参考」「技术文章」「视频素材」）。
2. `knowledge_items`：`id TEXT PRIMARY KEY`, `kind TEXT NOT NULL`, `title TEXT NOT NULL DEFAULT ''`, `content TEXT NOT NULL DEFAULT ''`, `summary TEXT NOT NULL DEFAULT ''`, `source_url TEXT`, `link_metadata_json TEXT`, `status TEXT NOT NULL DEFAULT 'inbox'`, `category_id TEXT REFERENCES knowledge_categories(id) ON DELETE SET NULL`, `captured_via TEXT NOT NULL DEFAULT 'main_bar'`, `pinned INTEGER NOT NULL DEFAULT 0`, `favorite INTEGER NOT NULL DEFAULT 0`, `tags_text TEXT NOT NULL DEFAULT ''`（冗余空格分隔标签名，供 FTS5 外部内容表直接索引）, `pre_organize_snapshot_json TEXT`, `source_project_prompt_id TEXT`, `created_at TEXT NOT NULL`, `updated_at TEXT NOT NULL`。
3. `knowledge_media`：`id TEXT PRIMARY KEY`, `item_id TEXT NOT NULL REFERENCES knowledge_items(id) ON DELETE CASCADE`, `media_path TEXT NOT NULL`, `media_type TEXT NOT NULL`, `sort_order INTEGER NOT NULL DEFAULT 0`, `created_at TEXT NOT NULL`。
4. `knowledge_tags`：`id TEXT PRIMARY KEY`, `name TEXT NOT NULL UNIQUE`, `created_at TEXT NOT NULL`。
5. `knowledge_item_tags`：`item_id TEXT NOT NULL REFERENCES knowledge_items(id) ON DELETE CASCADE`, `tag_id TEXT NOT NULL REFERENCES knowledge_tags(id) ON DELETE CASCADE`, `PRIMARY KEY (item_id, tag_id)`。

### 5.3 FTS5 外部内容表 + `trigram` 分词 + `<3` 字符回退契约
```sql
CREATE VIRTUAL TABLE IF NOT EXISTS knowledge_items_fts USING fts5(
    title,
    content,
    summary,
    source_url,
    tags_text,
    content='knowledge_items',
    content_rowid='rowid',
    tokenize='trigram'
);

CREATE TRIGGER IF NOT EXISTS knowledge_items_ai AFTER INSERT ON knowledge_items BEGIN
  INSERT INTO knowledge_items_fts(rowid, title, content, summary, source_url, tags_text)
  VALUES (new.rowid, new.title, new.content, new.summary, COALESCE(new.source_url, ''), new.tags_text);
END;

CREATE TRIGGER IF NOT EXISTS knowledge_items_ad AFTER DELETE ON knowledge_items BEGIN
  INSERT INTO knowledge_items_fts(knowledge_items_fts, rowid, title, content, summary, source_url, tags_text)
  VALUES ('delete', old.rowid, old.title, old.content, old.summary, COALESCE(old.source_url, ''), old.tags_text);
END;

CREATE TRIGGER IF NOT EXISTS knowledge_items_au AFTER UPDATE ON knowledge_items BEGIN
  INSERT INTO knowledge_items_fts(knowledge_items_fts, rowid, title, content, summary, source_url, tags_text)
  VALUES ('delete', old.rowid, old.title, old.content, old.summary, COALESCE(old.source_url, ''), old.tags_text);
  INSERT INTO knowledge_items_fts(rowid, title, content, summary, source_url, tags_text)
  VALUES (new.rowid, new.title, new.content, new.summary, COALESCE(new.source_url, ''), new.tags_text);
END;
```
- **标签同步规则**：每当写入/更新条目关联标签，或执行 `rename_knowledge_tag` / `merge_knowledge_tags` / `delete_knowledge_tag` 时，仓储层必须同步更新受影响 `knowledge_items.tags_text`（由 `UPDATE knowledge_items` 自动触发 `knowledge_items_au` 更新 FTS5）。
- **查询执行规则**：
  - 搜索词经 `trim()` 后按 Unicode 字符数（`chars().count()`）分流：
  - **`>= 3` 字符**：将搜索词内 `"` 转义为 `""` 后包成短语 `"{escaped}"`（防 FTS5 语法注入），执行 `JOIN knowledge_items_fts fts ON fts.rowid = ki.rowid WHERE knowledge_items_fts MATCH ?`；
  - **`1..=2` 字符**（`trigram` 最小 token 为 3 字符）：自动回退参数化 `LIKE '%' || ? || '%' ESCAPE '\'`（对 `%`、`_`、`\` 转义）匹配 `title` / `content` / `summary` / `COALESCE(source_url, '')` / `tags_text`。

### 5.4 SQLite v5 更新设置增量迁移（供 `rust-core` 实现）
- 在 `schema_migrations` 中新增迁移版本 `5`，以幂等 `ALTER TABLE app_settings ADD COLUMN ...` 无损新增 4 列（兼容既有全部用户数据）：
  - `auto_check_updates INTEGER NOT NULL DEFAULT 1`
  - `update_endpoint_url TEXT`
  - `skipped_update_version TEXT`
  - `last_update_check_at TEXT`
- 并在 `db` 导出便捷辅助函数（如 `record_last_update_check_at(&Connection, timestamp: &str)`、`set_skipped_update_version(&Connection, version: Option<&str>) -> AppResult<AppSettings>`）供 `rust-providers` 的 `commands/updater.rs` 调用。

### 5.5 SQLite v7 迁移（`0007_custom_boards`）契约（供 `rust-core` 实现）
- 保持既有 v1–v6 全部表（含 `0006_knowledge_selection_settings`）100% 无损兼容；在 `schema_migrations` 新增版本 `7`（`0007_custom_boards`），新建 5 张表及索引：
  1. `custom_boards`：`id TEXT PRIMARY KEY`, `name TEXT NOT NULL`, `description TEXT NOT NULL DEFAULT ''`, `icon TEXT NOT NULL DEFAULT 'layout-grid'`, `color TEXT NOT NULL DEFAULT '#6366f1'`, `template_id TEXT`, `default_view TEXT NOT NULL DEFAULT 'cards'`, `fields_json TEXT NOT NULL DEFAULT '[]'`, `sort_order INTEGER NOT NULL DEFAULT 0`, `created_at TEXT NOT NULL`, `updated_at TEXT NOT NULL`。
  2. `custom_board_items`：`id TEXT PRIMARY KEY`, `board_id TEXT NOT NULL REFERENCES custom_boards(id) ON DELETE CASCADE`, `title TEXT NOT NULL`, `subtitle TEXT NOT NULL DEFAULT ''`, `summary TEXT NOT NULL DEFAULT ''`, `cover_media_path TEXT`, `field_values_json TEXT NOT NULL DEFAULT '{}'`, `tags_json TEXT NOT NULL DEFAULT '[]'`, `linked_knowledge_ids_json TEXT NOT NULL DEFAULT '[]'`, `pinned INTEGER NOT NULL DEFAULT 0`, `favorite INTEGER NOT NULL DEFAULT 0`, `sort_order INTEGER NOT NULL DEFAULT 0`, `created_at TEXT NOT NULL`, `updated_at TEXT NOT NULL`。
  3. `custom_board_maps`：`id TEXT PRIMARY KEY`, `board_id TEXT NOT NULL REFERENCES custom_boards(id) ON DELETE CASCADE`, `name TEXT NOT NULL`, `description TEXT NOT NULL DEFAULT ''`, `direction TEXT NOT NULL DEFAULT 'LR'`, `viewport_json TEXT`, `sort_order INTEGER NOT NULL DEFAULT 0`, `created_at TEXT NOT NULL`, `updated_at TEXT NOT NULL`。
  4. `custom_board_map_nodes`：`id TEXT PRIMARY KEY`, `map_id TEXT NOT NULL REFERENCES custom_board_maps(id) ON DELETE CASCADE`, `node_type TEXT NOT NULL`, `item_id TEXT REFERENCES custom_board_items(id) ON DELETE CASCADE`, `parent_group_id TEXT REFERENCES custom_board_map_nodes(id) ON DELETE SET NULL`, `label TEXT NOT NULL DEFAULT ''`, `note_text TEXT NOT NULL DEFAULT ''`, `color TEXT`, `x REAL NOT NULL DEFAULT 0`, `y REAL NOT NULL DEFAULT 0`, `width REAL`, `height REAL`, `z_index INTEGER NOT NULL DEFAULT 0`, `created_at TEXT NOT NULL`, `updated_at TEXT NOT NULL`。
  5. `custom_board_map_edges`：`id TEXT PRIMARY KEY`, `map_id TEXT NOT NULL REFERENCES custom_board_maps(id) ON DELETE CASCADE`, `source_node_id TEXT NOT NULL REFERENCES custom_board_map_nodes(id) ON DELETE CASCADE`, `target_node_id TEXT NOT NULL REFERENCES custom_board_map_nodes(id) ON DELETE CASCADE`, `edge_type TEXT NOT NULL DEFAULT 'related'`, `label TEXT NOT NULL DEFAULT ''`, `animated INTEGER NOT NULL DEFAULT 0`, `created_at TEXT NOT NULL`, `updated_at TEXT NOT NULL`。
- **一次性示例种子守卫**：在 `app_meta` 写入 `key = 'custom_boards_seed_v7'` 标记；首次初始化时幂等写入 1 个中文示例面板（含若干条目与 1 张含分组/条目/备注/连线的系列导图），用户删除后绝不复活。
- **跨模块公开仓储接口**（供 `rust-providers` 的 `commands/board_ai.rs` 调用）：
  - `db::get_board(&Connection, board_id: &str) -> AppResult<BoardDetail>`
  - `db::list_board_items(&Connection, &AppState, &ListBoardItemsQuery) -> AppResult<BoardItemListResult>`
  - `db::apply_generated_board_map(&Connection, &AppState, &ApplyGeneratedBoardMapPayload) -> AppResult<BoardMapDetail>`（事务内建分组、按标题去重/建条目、建节点与连线）
- **前端极简模式导航对齐要求（供 `frontend`）**：
  - 在 `MainLayout.tsx` 中将极简模式导航过滤从 `NAV_ITEMS.slice(0, 2)` 改为显式按 `testId` 白名单过滤（仅保留 `nav-knowledge` 与 `nav-workbench`），确保新增 `nav-boards`（「DIY 面板」）在标准模式展示且绝不干扰极简模式。

---

## 6. 目录所有权表（严格独占，零碰撞）

> [!IMPORTANT]
> 每位 worker **仅允许**编辑自己独占列表中的路径。若需修改公共契约（`models.rs` / `error.rs` / `src/types/**` / `ipc-contract.md`），请向 `@architect` 提出变更请求，严禁跨界直改。

| 角色 | 独占文件路径 | 只读依赖路径 |
|---|---|---|
| `architect` | 根配置（`.gitignore`、`README.md`、`package.json`、`pnpm-workspace.yaml`、`tsconfig.json`、`tsconfig.node.json`、`vite.config.ts`、`tailwind.config.ts`、`postcss.config.js`、`components.json`、`index.html`）、`.github/workflows/release.yml`、`scripts/build-update.mjs`、`docs/**`、`src/types/**`、`src-tauri/Cargo.toml`、`src-tauri/build.rs`、`src-tauri/tauri.conf.json`、`src-tauri/capabilities/**`、`src-tauri/icons/**`、`src-tauri/src/main.rs`、`src-tauri/src/lib.rs`、`src-tauri/src/error.rs`、`src-tauri/src/models.rs`、`src-tauri/src/state.rs`、`src-tauri/src/commands/mod.rs` | `D:\anti\origicue`（只读参考） |
| `rust-core` | `src-tauri/src/db/**`、`src-tauri/src/storage/**`、`src-tauri/src/secrets/**`、`src-tauri/src/commands/projects.rs`、`src-tauri/src/commands/prompts.rs`、`src-tauri/src/commands/settings.rs`、`src-tauri/src/commands/desktop.rs`、`src-tauri/src/commands/knowledge.rs`、`src-tauri/src/commands/boards.rs` | `docs/**`、`src-tauri/src/{error,models,state,lib}.rs`、`src-tauri/src/media/mod.rs` |
| `rust-providers` | `src-tauri/src/providers/**`、`src-tauri/src/prompts/**`、`src-tauri/src/linkmeta/**`、`src-tauri/src/updater/**`、`src-tauri/src/commands/reverse.rs`、`src-tauri/src/commands/organize.rs`、`src-tauri/src/commands/updater.rs`、`src-tauri/src/commands/board_ai.rs` | `docs/**`、`src-tauri/src/{error,models,state}.rs`、`src-tauri/src/{db,storage,secrets,media}/mod.rs` |
| `rust-media` | `src-tauri/src/media/**`、`src-tauri/src/commands/media.rs` | `docs/**`、`src-tauri/src/{error,models,state}.rs`、`src-tauri/src/{db,storage}/mod.rs` |
| `frontend` | `src/main.tsx`、`src/App.tsx`、`src/index.css`、`src/lib/**`、`src/hooks/**`、`src/stores/**`、`src/components/**`、`src/pages/**` | `docs/**`、`src/types/**` |
| `qa` | `tests/**`、`src-tauri/tests/**`、`scripts/**`、`vitest.config.ts`、`eslint.config.js` | 全仓库只读；发现缺陷报告给对应作者，不修改业务源码 |
| `builder` | 锁文件（`pnpm-lock.yaml`、`src-tauri/Cargo.lock`）与构建产物 | 全仓库只读执行构建/测试/打包 |
| `verifier` | 无代码写入权（仅输出验收报告） | 全仓库只读审计与安全合规验收 |

---

## 7. Rust 跨模块协作内部函数约定

1. **`storage`（`rust-core` 实现，`rust-media` / `rust-providers` 调用）**：
   - `resolve_media_path(&AppState, relative_path: &str) -> AppResult<PathBuf>`
   - `to_relative_path(&AppState, absolute_path: &Path) -> AppResult<String>`
   - `save_bytes_to_media(&AppState, bytes: &[u8], ext: &str) -> AppResult<(String, PathBuf)>`
   - `copy_file_to_media(&AppState, source: &Path, ext: &str) -> AppResult<(String, PathBuf)>`
   - `create_cache_subdir(&AppState, prefix: &str) -> AppResult<PathBuf>`
   - `export_knowledge_package(&AppState, items: &[KnowledgeItem], categories: &[KnowledgeCategory], format: ExportFormat, output_path: Option<&str>) -> AppResult<ExportResult>` *(V1 新增)*
2. **`secrets`（`rust-core` 实现，`rust-providers` 调用）**：
   - `get_provider_api_key(provider_id: &str) -> AppResult<Option<String>>`
   - `set_provider_api_key(provider_id: &str, api_key: &str) -> AppResult<ProviderSecretStatus>`
   - `clear_provider_api_key(provider_id: &str) -> AppResult<ProviderSecretStatus>`
   - `mask_api_key(key: &str) -> String`
3. **`db`（`rust-core` 实现，`rust-media` / `rust-providers` 调用）**：
   - `init_database(&Connection) -> AppResult<()>`（含 v1→v2 平滑迁移与 FTS5 触发器）
   - `get_app_settings(&Connection) -> AppResult<AppSettings>`
   - `get_provider_record(&Connection, provider_id: &str) -> AppResult<ProviderConfig>`
   - 知识库仓储公开函数（供 `rust-providers` 的 `linkmeta` / `organize` 调用）：
     - `get_knowledge_item(&Connection, &AppState, id: &str) -> AppResult<KnowledgeItem>`
     - `list_knowledge_items(&Connection, &AppState, query: &KnowledgeQuery) -> AppResult<KnowledgeListResult>`
     - `list_knowledge_categories(&Connection) -> AppResult<Vec<KnowledgeCategory>>`
     - `update_knowledge_link_metadata(&Connection, &AppState, item_id: &str, metadata: &LinkMetadata) -> AppResult<KnowledgeItem>`
     - `apply_knowledge_organize_result(&Connection, &AppState, item_id: &str, result: &OrganizeResult) -> AppResult<KnowledgeItem>`（事务内自动保存 `PreOrganizeSnapshot`、匹配或创建分类/标签、更新 `status = 'organized'` 并同步 `tags_text`）
     - `undo_knowledge_organize(&Connection, &AppState, item_id: &str) -> AppResult<KnowledgeItem>`
4. **`media`（`rust-media` 实现，`rust-core` / `rust-providers` 调用）**：
   - `probe_ffmpeg_status(custom_path: Option<&str>, force_refresh: bool) -> FfmpegStatus`
   - `preprocess_video_with_cancel(app: Option<&AppHandle>, state: &AppState, payload: &PreprocessVideoPayload, cancel_token: Option<CancelToken>) -> AppResult<VideoPreprocessResult>`
   - `inspect_media_internal(state: &AppState, media_path: &str) -> AppResult<MediaInfo>`
5. **`linkmeta`（`rust-providers` 实现，供 `commands/organize.rs` 与 `qa` 调用）**：
   - `fetch_link_metadata_internal(state: &AppState, payload: &FetchLinkMetadataPayload) -> AppResult<LinkMetadata>`
   - `validate_public_http_url(raw_url: &str) -> AppResult<String>`（仅放行 `http://`/`https://`、拒绝私网/回环/链路本地 IP）
