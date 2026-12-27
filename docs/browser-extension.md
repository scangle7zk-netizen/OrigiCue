# OrigiCue 浏览器扩展未来接入设计（预留方案）

> [!NOTE]
> 本文档为 **Post-V1 架构预留设计**。当前 V1 版本**不启动任何本地 HTTP 监听端口**，也不实现浏览器扩展服务端；但已在 SQLite Schema 与 DTO 中预留 `capturedVia = "browser_extension"` 与 `sourceUrl` / `linkMetadata` 字段，确保未来接入零破坏性迁移。

---

## 1. 设计目标与合规边界

- **目标**：允许用户通过官方 Chrome / Edge 浏览器扩展（Manifest V3）一键将当前浏览网页的 URL、标题、选中文本或公开图片 URL 投递到本机运行的 OrigiCue 桌面端灵感箱（Inbox）。
- **绝对合规红线**：
  - 仅接收用户在浏览器中**主动点击扩展按钮/右键菜单**提交的当前页面内容；
  - **严禁**读取浏览器 Cookie、LocalStorage、IndexedDB、登录态 Session 或任何第三方 AI 网站私有凭据；
  - **严禁**自动化抓取付费墙后受保护页面或绕过第三方网站订阅限制。

---

## 2. 本地回环通信方案（Loopback HTTP Bridge）

### 2.1 绑定与端口策略
- 仅当用户在「设置 → 浏览器扩展」显式开启开关后启动（默认关闭）。
- 严格仅绑定本机回环地址：`127.0.0.1`（禁止 `0.0.0.0` 或局域网网卡监听）。
- 首选固定端口区间（如 `17380`–`17389`），若被占用则向后探测并展示当前实际端口。

### 2.2 一次性配对与鉴权（Pairing Token）
1. 用户在桌面端点击「生成配对码」，后端在内存中生成 6 位数字一次性配对码（有效期 120 秒）并展示在 UI；
2. 浏览器扩展调用 `POST http://127.0.0.1:<port>/v1/pair` 提交 `{ pairingCode, extensionId, browserName }`；
3. 桌面端校验配对码后签发 256-bit 随机 Bearer Token（明文仅返回一次给扩展存入 `chrome.storage.local`，桌面端仅在 Windows 凭据管理器 `keyring` 中保存其 SHA-256 哈希，支持一键吊销）。
4. 后续所有投递请求必须携带 `Authorization: Bearer <token>`。

### 2.3 防 DNS Rebinding 与 CSRF 校验
后端对每个入站请求强制校验：
1. `Host` 头必须严格匹配 `127.0.0.1:<port>` 或 `localhost:<port>`；
2. `Origin` 头必须严格属于允许列表：`chrome-extension://<paired_extension_id>` 或 `extension://<paired_extension_id>`（拒绝任意 `http://`/`https://` 网页直接调用）；
3. 请求体大小上限 `5 MiB`，仅接受 `application/json`，严禁接收本地文件系统路径（仅接受纯文本、URL 或经安全解码的 Base64 图片字节流）。

---

## 3. 预留接口契约

### `GET /v1/health`
返回桌面端存活状态与协议版本（不暴露任何用户数据）：
```json
{
  "ok": true,
  "app": "OrigiCue",
  "protocolVersion": "1.0"
}
```

### `POST /v1/capture`
复用 V1 `CreateKnowledgeItemPayload` 语义，强制将 `capturedVia` 固定为 `"browser_extension"`、`status` 固定为 `"inbox"`：
```json
{
  "kind": "link",
  "title": "页面标题（可选）",
  "content": "用户选中的摘录或备注（可选）",
  "sourceUrl": "https://example.com/article",
  "tags": ["网页摘录"],
  "imageBase64": null
}
```
后端落库后自动向主窗口推送既有事件 `origicue://knowledge-changed`，与桌面端其他收集入口体验完全一致。
