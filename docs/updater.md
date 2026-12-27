# OrigiCue 溯词 — 应用内签名更新指南（在线 + 离线更新包）

> 本文档说明 OrigiCue Windows 桌面版基于 **Tauri v2 官方 `tauri-plugin-updater`（Ed25519 / Minisign 验签）** 的安全更新架构、密钥保管规范、打包命令、本机升级演练与线上发布接入方法。

---

## 1. 安全架构概览

OrigiCue 支持 **在线更新（`latest.json`）** 与 **离线更新包（`.zip`）** 两种模式，二者共享同一套 **Ed25519 数字签名校验** 与 **NSIS `currentUser` 被动升级（`installMode: "passive"`）**：

- **强制验签，零绕过**：公钥固定写入 `src-tauri/tauri.conf.json` 的 `plugins.updater.pubkey`；无论是线上拉取还是本地选择的 `.zip` 离线包，若签名不匹配、文件被篡改、缺少 `.sig` 或目标版本 `<= 当前版本`，后端立即拦截并返回 `UPDATE_SIGNATURE_INVALID` / `UPDATE_PACKAGE_INVALID`。
- **最小权限边界**：`capabilities/{main,quick,dropzone}.json` 不向前端暴露 `updater` 或 `process` 任意权限；所有更新检查、下载、验签、临时解压、安装与重启均封装在 Rust `#[tauri::command]` 中。`tauri.conf.json` 中 `dangerousInsecureTransportProtocol: true` 仅用于使 Release 构建允许官方插件访问本机只读 `127.0.0.1` 离线更新回环服务；Rust 侧对所有请求端点与 `latest.json` 返回的 `download_url` 均强制执行 `validate_update_endpoint_url`（公网强制 `https://`，仅放行 `127.0.0.1`/`localhost`/`[::1]` 本机调试与离线回环）。
- **用户数据 100% 保留**：NSIS `currentUser` 覆盖安装仅替换程序二进制与资源，绝不触碰：
  - `%LOCALAPPDATA%\com.origicue.desktop\origicue.db`（本地 SQLite 数据库，新版本启动时自动执行幂等迁移）；
  - `%LOCALAPPDATA%\com.origicue.desktop\media\`（导入的图片、视频与封面）；
  - Windows 凭据管理器（Credential Manager，`com.origicue.desktop` 下的全部 Provider API Key）。

---

## 2. Ed25519 密钥生成与安全保管

> [!CAUTION]
> **私钥（`*.key`）绝不可提交到 Git 仓库、贴入日志、写入源码或随安装包分发！** `.gitignore` 已强制忽略 `*.key`、`*.sig` 与 `release-updates/`。

### 2.1 本机默认密钥位置
- 私钥：`%USERPROFILE%\.tauri\origicue.key`（仅本地或 GitHub Secrets 保管，请离线备份至密码管理器）
- 公钥：`%USERPROFILE%\.tauri\origicue.key.pub`（其 Base64 内容已写入 `src-tauri/tauri.conf.json`）

### 2.2 若需在全新环境重新生成密钥对（仅限首次或轮换）
```powershell
pnpm.cmd tauri signer generate -w "$env:USERPROFILE\.tauri\origicue.key"
```
生成后将 `.key.pub` 内容更新到 `src-tauri/tauri.conf.json` 的 `plugins.updater.pubkey`。注意：更换公钥后，旧版本客户端将无法验证新密钥签名的更新包，需通过完整安装包过渡。

---

## 3. 更新包结构

### 3.1 在线更新清单（`latest.json`）
符合 Tauri v2 静态更新清单规范：
```json
{
  "version": "0.1.1",
  "notes": "修复若干问题并优化体验。",
  "pub_date": "2026-12-27T12:00:00.000Z",
  "platforms": {
    "windows-x86_64": {
      "signature": "<OrigiCue_0.1.1_x64-setup.exe.sig 内容>",
      "url": "https://github.com/scangle7zk-netizen/OrigiCue/releases/latest/download/OrigiCue_0.1.1_x64-setup.exe"
    }
  }
}
```

### 3.2 离线更新包（`origicue-update-<version>-windows-x64.zip`）
解压平铺结构，包含以下 3 个文件（严禁包含 `..` 路径穿越或绝对路径条目）：
```text
origicue-update-0.1.1-windows-x64.zip
├── latest.json
├── OrigiCue_0.1.1_x64-setup.exe
└── OrigiCue_0.1.1_x64-setup.exe.sig
```
离线安装流程：用户在「设置 → 软件更新 → 导入本地更新包」选择 `.zip` → Rust 校验 ZIP 安全性（防 Zip Slip、防 Zip Bomb、仅解压至 `tempfile::TempDir`）→ 解析 `latest.json` 校验 SemVer 严格递增 → 用内置公钥执行 Minisign/Ed25519 验签（校验 `.sig` 与安装包字节）→ 用户确认后执行安装并重启。

---

## 4. 一键构建签名更新包（`pnpm.cmd build:update`）

1. 先同步更新三处版本号（三处必须严格一致，脚本不会私自篡改源码）：
   - `package.json` → `"version"`
   - `src-tauri/tauri.conf.json` → `"version"`
   - `src-tauri/Cargo.toml` → `[package] version`
2. 合并 PATH 后运行构建脚本：
   ```powershell
   $env:Path = [Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [Environment]::GetEnvironmentVariable('Path','User') + ';' + "$env:USERPROFILE\.cargo\bin"

   pnpm.cmd build:update -- --version 0.1.1 --notes "新增应用内签名更新与问题修复"
   ```
   - 如私钥设有密码，提前在当前终端设置 `$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = "<你的密码>"`。
   - 可选参数：
     - `--endpoint-base "https://updates.example.com/origicue"`：自定义静态服务器下载地址前缀；
     - `--key-path "D:\secure\origicue.key"`：指定非默认私钥路径；
     - `--skip-build`：跳过 `tauri build`，直接对 `src-tauri/target/release/bundle/nsis/` 已有签名产物重新生成 `latest.json` 与 `.zip`。
3. 产物统一输出在 `release-updates/`（已加入 `.gitignore`）：
   - `release-updates/latest.json`
   - `release-updates/OrigiCue_<version>_x64-setup.exe`
   - `release-updates/OrigiCue_<version>_x64-setup.exe.sig`
   - `release-updates/origicue-update-<version>-windows-x64.zip`

---

## 5. 本机 `0.1.0 → 0.1.1` 真实升级演练步骤

1. **安装并初始化 `0.1.0`**：
   - 运行 `OrigiCue_0.1.0_x64-setup.exe` 安装到当前用户目录；
   - 启动应用，新建 1 条知识库灵感、上传 1 张测试图片、在「设置」中为某个 Provider 保存测试 API Key，确认数据正常；
   - 备份现网数据库（可选安全习惯）：复制 `%LOCALAPPDATA%\com.origicue.desktop\origicue.db` 到临时备份目录。
2. **构建 `0.1.1` 签名更新包**：
   - 将三处版本号临时改为 `0.1.1`，运行：
     ```powershell
     pnpm.cmd build:update -- --version 0.1.1 --notes "0.1.1 升级演练测试版"
     ```
   - 确认产出 `release-updates/origicue-update-0.1.1-windows-x64.zip` 与 `release-updates/latest.json`。
3. **验证方式 A（离线 `.zip` 升级）**：
   - 在运行中的 `0.1.0` 客户端打开「设置 → 软件更新」→ 点击「选择本地更新包 (.zip)」→ 选中 `origicue-update-0.1.1-windows-x64.zip`；
   - 确认弹窗展示版本号 `0.1.1` 与更新说明 → 点击「准备/验证并立即安装」→ NSIS 被动安装完成后应用自动重启。
4. **验证方式 B（本地静态 HTTPS/HTTP 源模拟在线更新）**：
   - 在测试机将 `release-updates/` 挂载到本机静态服务，在设置页「自定义更新源」临时填入本地测试 `latest.json` 地址（或通过 GitHub Draft/Release 测试）→ 点击「检查更新」→ 下载并验签安装。
5. **升级后数据完整性验收**：
   - 打开「设置 → 关于/更新」，确认当前版本已变为 **`0.1.1`**；
   - 核实先前新建的知识库条目、项目与提示词版本 100% 完好；
   - 核实 `%LOCALAPPDATA%\com.origicue.desktop\media\` 下图片预览正常；
   - 核实先前录入的 Provider API Key 仍显示「已配置」（Windows 凭据管理器条目完好无损）。
6. **篡改拦截负面测试（推荐）**：
   - 复制一份 `.zip`，改动其中 `OrigiCue_0.1.1_x64-setup.exe` 任意 1 字节重新压缩，导入后确认应用立即弹出中文错误提示 `UPDATE_SIGNATURE_INVALID` 并拒绝安装。

---

## 6. 接入线上发布渠道

### 方式 A：GitHub Releases（推荐，已内置手动 Workflow）
1. 在 GitHub 仓库打开 `Settings → Secrets and variables → Actions`；
2. 新建 Repository Secret：
   - `TAURI_SIGNING_PRIVATE_KEY`：粘贴 `%USERPROFILE%\.tauri\origicue.key` 全部内容；
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`：若私钥无密码可留空；
3. 同步版本号并推送后，在 GitHub `Actions → Release Windows Signed Update` 点击 **Run workflow** 手动触发（本模板配置为 `workflow_dispatch`，不会自动触发）。
4. 发布后，客户端默认源 `https://github.com/scangle7zk-netizen/OrigiCue/releases/latest/download/latest.json` 将自动生效。

### 方式 B：自建 HTTPS 静态服务器 / 对象存储（OSS / R2 / COS）
1. 构建时指定下载前缀：
   ```powershell
   pnpm.cmd build:update -- --endpoint-base "https://updates.yourdomain.com/origicue" --notes "版本更新说明"
   ```
2. 将 `release-updates/latest.json` 与 `release-updates/OrigiCue_<version>_x64-setup.exe` 上传至同一目录（确保全链路 HTTPS，且对 `latest.json` 设置短缓存如 `Cache-Control: no-cache`）；
3. 在客户端「设置 → 软件更新 → 自定义更新源 URL」填入 `https://updates.yourdomain.com/origicue/latest.json`（清空即可恢复默认 GitHub 源）。
