#!/usr/bin/env node
/**
 * OrigiCue Desktop — Signed Update Package Builder (Windows x64)
 *
 * Pure Node.js ESM script (zero extra npm dependencies).
 *
 * Usage:
 *   pnpm.cmd build:update -- --notes "本次更新说明"
 *   pnpm.cmd build:update -- --version 0.1.1 --notes "修复若干问题" --endpoint-base "https://github.com/scangle7zk-netizen/OrigiCue/releases/latest/download"
 *   pnpm.cmd build:update -- --skip-build --notes "仅重新打包已构建的签名产物"
 *
 * Options:
 *   --version <x.y.z>         Assert package.json, tauri.conf.json, and Cargo.toml all equal this version
 *   --notes "<text>"          Release notes embedded in latest.json
 *   --endpoint-base "<url>"   Base download URL prefix for latest.json platforms["windows-x86_64"].url
 *   --key-path "<path>"       Path to Ed25519 signing private key (default: %USERPROFILE%\.tauri\origicue.key)
 *   --skip-build              Skip running `pnpm.cmd tauri build` and package existing signed NSIS artifacts
 *   --help                    Show this help message
 */

import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const ROOT_DIR = path.resolve(__dirname, "..");

const DEFAULT_ENDPOINT_BASE =
  "https://github.com/scangle7zk-netizen/OrigiCue/releases/latest/download";

function printHelp() {
  console.log(`OrigiCue 溯词 — 签名更新包一键构建脚本

用法:
  pnpm.cmd build:update -- [参数]

参数:
  --version <x.y.z>         校验 package.json / tauri.conf.json / Cargo.toml 三处版本号一致且等于该值
  --notes "<text>"          写入 latest.json 的中文更新说明
  --endpoint-base "<url>"   在线更新包下载前缀（默认: ${DEFAULT_ENDPOINT_BASE}）
  --key-path "<path>"       Ed25519 私钥路径（默认读取 TAURI_SIGNING_PRIVATE_KEY 环境变量或 %USERPROFILE%\\.tauri\\origicue.key）
  --skip-build              跳过 tauri build，直接对现有已签名 NSIS 产物生成 latest.json 与离线 .zip
  --help                    显示帮助信息
`);
}

function parseArgs(argv) {
  const opts = {
    version: null,
    notes: "常规功能优化与问题修复。",
    endpointBase: DEFAULT_ENDPOINT_BASE,
    keyPath: null,
    skipBuild: false,
    help: false,
  };

  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--") continue;
    if (arg === "--help" || arg === "-h") {
      opts.help = true;
    } else if (arg === "--skip-build") {
      opts.skipBuild = true;
    } else if (arg === "--version") {
      opts.version = argv[++i] ?? "";
    } else if (arg.startsWith("--version=")) {
      opts.version = arg.slice("--version=".length);
    } else if (arg === "--notes") {
      opts.notes = argv[++i] ?? "";
    } else if (arg.startsWith("--notes=")) {
      opts.notes = arg.slice("--notes=".length);
    } else if (arg === "--endpoint-base") {
      opts.endpointBase = argv[++i] ?? "";
    } else if (arg.startsWith("--endpoint-base=")) {
      opts.endpointBase = arg.slice("--endpoint-base=".length);
    } else if (arg === "--key-path") {
      opts.keyPath = argv[++i] ?? "";
    } else if (arg.startsWith("--key-path=")) {
      opts.keyPath = arg.slice("--key-path=".length);
    } else {
      throw new Error(`未知命令行参数: ${arg}（使用 --help 查看用法）`);
    }
  }

  opts.endpointBase = opts.endpointBase.trim().replace(/\/+$/, "");
  if (!/^https?:\/\//i.test(opts.endpointBase)) {
    throw new Error(`--endpoint-base 必须以 http:// 或 https:// 开头，当前值: ${opts.endpointBase}`);
  }
  return opts;
}

function readRepoVersions() {
  const pkgPath = path.join(ROOT_DIR, "package.json");
  const tauriConfPath = path.join(ROOT_DIR, "src-tauri", "tauri.conf.json");
  const cargoTomlPath = path.join(ROOT_DIR, "src-tauri", "Cargo.toml");

  const pkg = JSON.parse(fs.readFileSync(pkgPath, "utf8"));
  const tauriConf = JSON.parse(fs.readFileSync(tauriConfPath, "utf8"));
  const cargoToml = fs.readFileSync(cargoTomlPath, "utf8");

  const pkgSectionMatch = cargoToml.match(/\[package\][\s\S]*?(?:\n\[|$)/);
  const cargoVersionMatch = pkgSectionMatch?.[0].match(/^\s*version\s*=\s*"([^"]+)"/m);
  const cargoVersion = cargoVersionMatch?.[1] ?? null;

  return {
    packageJson: String(pkg.version || "").trim(),
    tauriConf: String(tauriConf.version || "").trim(),
    cargoToml: String(cargoVersion || "").trim(),
  };
}

function validateVersions(expectedVersion) {
  const versions = readRepoVersions();
  if (!versions.packageJson || !versions.tauriConf || !versions.cargoToml) {
    throw new Error(`无法读取完整版本号: ${JSON.stringify(versions)}`);
  }
  if (
    versions.packageJson !== versions.tauriConf ||
    versions.packageJson !== versions.cargoToml
  ) {
    throw new Error(
      [
        "检测到三处版本号不一致，请先手动同步后再构建更新包：",
        `  - package.json:            ${versions.packageJson}`,
        `  - src-tauri/tauri.conf.json: ${versions.tauriConf}`,
        `  - src-tauri/Cargo.toml:      ${versions.cargoToml}`,
      ].join("\n")
    );
  }
  if (expectedVersion && expectedVersion !== versions.packageJson) {
    throw new Error(
      [
        `传入的 --version (${expectedVersion}) 与当前仓库版本号 (${versions.packageJson}) 不一致。`,
        "本脚本不会私自篡改源码文件，请先同步修改以下三处版本号后重试：",
        "  1. package.json -> \"version\"",
        "  2. src-tauri/tauri.conf.json -> \"version\"",
        "  3. src-tauri/Cargo.toml -> [package] version",
      ].join("\n")
    );
  }
  return versions.packageJson;
}

function resolveSigningPrivateKey(explicitKeyPath) {
  const envKey = process.env.TAURI_SIGNING_PRIVATE_KEY?.trim();
  if (envKey) {
    return { keyContent: envKey, sourceLabel: "环境变量 TAURI_SIGNING_PRIVATE_KEY" };
  }

  const candidatePath = explicitKeyPath
    ? path.resolve(explicitKeyPath)
    : path.join(os.homedir(), ".tauri", "origicue.key");

  if (!fs.existsSync(candidatePath)) {
    throw new Error(
      [
        "未检测到签名私钥（已检查环境变量 TAURI_SIGNING_PRIVATE_KEY 与默认路径）。",
        `请确认私钥文件位于: ${candidatePath}`,
        "或通过 --key-path / TAURI_SIGNING_PRIVATE_KEY 指定（注意：绝不要将私钥放入代码仓库）。",
      ].join("\n")
    );
  }

  const keyContent = fs.readFileSync(candidatePath, "utf8").trim();
  if (!keyContent) {
    throw new Error(`签名私钥文件内容为空: ${candidatePath}`);
  }
  return { keyContent, sourceLabel: "本地私钥文件（已脱敏，不输出内容）" };
}

function findVs2022Vcvars64() {
  const roots = [
    process.env["ProgramFiles"] || "C:\\Program Files",
    process.env["ProgramFiles(x86)"] || "C:\\Program Files (x86)",
  ];
  const editions = ["Community", "BuildTools", "Professional", "Enterprise"];
  for (const root of roots) {
    for (const edition of editions) {
      const candidate = path.join(
        root,
        "Microsoft Visual Studio",
        "2022",
        edition,
        "VC",
        "Auxiliary",
        "Build",
        "vcvars64.bat"
      );
      if (fs.existsSync(candidate)) {
        return candidate;
      }
    }
  }
  return null;
}

function runSignedTauriBuild(signingKeyContent) {
  const cargoBin = path.join(os.homedir(), ".cargo", "bin");
  const mergedPath = [process.env.PATH || process.env.Path || "", cargoBin]
    .filter(Boolean)
    .join(path.delimiter);

  const env = {
    ...process.env,
    PATH: mergedPath,
    Path: mergedPath,
    TAURI_SIGNING_PRIVATE_KEY: signingKeyContent,
  };

  if (process.platform === "win32") {
    const vcvars = findVs2022Vcvars64();
    const cmdLine = vcvars
      ? `call "${vcvars}" && pnpm.cmd tauri build`
      : "pnpm.cmd tauri build";
    console.log(
      vcvars
        ? `[build:update] 已定位 VS 2022 MSVC 环境，开始执行签名构建...`
        : `[build:update] 未找到预设 vcvars64.bat，直接执行 pnpm.cmd tauri build...`
    );
    const res = spawnSync("cmd.exe", ["/d", "/s", "/c", `"${cmdLine}"`], {
      cwd: ROOT_DIR,
      env,
      stdio: "inherit",
      windowsVerbatimArguments: true,
    });
    if (res.status !== 0) {
      throw new Error(`pnpm.cmd tauri build 执行失败（exit code: ${res.status ?? "unknown"}）`);
    }
  } else {
    const res = spawnSync("pnpm", ["tauri", "build"], {
      cwd: ROOT_DIR,
      env,
      stdio: "inherit",
    });
    if (res.status !== 0) {
      throw new Error(`pnpm tauri build 执行失败（exit code: ${res.status ?? "unknown"}）`);
    }
  }
}

function locateSignedNsisArtifact(version) {
  const nsisDir = path.join(ROOT_DIR, "src-tauri", "target", "release", "bundle", "nsis");
  if (!fs.existsSync(nsisDir)) {
    throw new Error(`未找到 NSIS 构建输出目录: ${nsisDir}（请先执行构建或去掉 --skip-build）`);
  }

  const files = fs.readdirSync(nsisDir);
  // Tauri v2 NSIS updater artifacts are typically `OrigiCue_<version>_x64-setup.exe` + `.sig`
  const setupCandidates = files.filter(
    (name) =>
      name.endsWith("-setup.exe") &&
      fs.existsSync(path.join(nsisDir, `${name}.sig`))
  );

  let installerName =
    setupCandidates.find((name) => name.includes(`_${version}_`)) ?? setupCandidates[0];

  // Fallback for `.nsis.zip` + `.nsis.zip.sig` if emitted by older/custom bundler config
  if (!installerName) {
    const zipCandidates = files.filter(
      (name) =>
        name.endsWith(".nsis.zip") &&
        fs.existsSync(path.join(nsisDir, `${name}.sig`))
    );
    installerName =
      zipCandidates.find((name) => name.includes(`_${version}_`)) ?? zipCandidates[0];
  }

  if (!installerName) {
    throw new Error(
      [
        `在 ${nsisDir} 中未找到成对的签名更新产物（*-setup.exe 与 *.sig）。`,
        "请确认 tauri.conf.json 中已开启 bundle.createUpdaterArtifacts = true 且构建时已提供签名私钥。",
      ].join("\n")
    );
  }

  const installerPath = path.join(nsisDir, installerName);
  const sigPath = path.join(nsisDir, `${installerName}.sig`);
  const signature = fs.readFileSync(sigPath, "utf8").trim();
  if (!signature) {
    throw new Error(`签名文件为空: ${sigPath}`);
  }

  return { installerName, installerPath, sigName: `${installerName}.sig`, sigPath, signature };
}

function createOfflineZipArchive(sourcePaths, destinationZip) {
  if (fs.existsSync(destinationZip)) {
    fs.rmSync(destinationZip, { force: true });
  }

  if (process.platform === "win32") {
    const psPaths = sourcePaths
      .map((p) => `'${p.replace(/'/g, "''")}'`)
      .join(", ");
    const psDest = destinationZip.replace(/'/g, "''");
    const command = `Compress-Archive -LiteralPath @(${psPaths}) -DestinationPath '${psDest}' -CompressionLevel Optimal -Force`;
    const res = spawnSync(
      "powershell.exe",
      ["-NoProfile", "-NonInteractive", "-Command", command],
      { stdio: "inherit" }
    );
    if (res.status !== 0) {
      throw new Error(`创建离线更新 ZIP 失败（exit code: ${res.status ?? "unknown"}）`);
    }
  } else {
    const res = spawnSync("zip", ["-j", destinationZip, ...sourcePaths], {
      stdio: "inherit",
    });
    if (res.status !== 0) {
      throw new Error(`创建离线更新 ZIP 失败（exit code: ${res.status ?? "unknown"}）`);
    }
  }
}

function main() {
  const opts = parseArgs(process.argv.slice(2));
  if (opts.help) {
    printHelp();
    return;
  }

  const version = validateVersions(opts.version);
  console.log(`[build:update] 版本号校验通过: v${version}`);

  if (!opts.skipBuild) {
    const { keyContent, sourceLabel } = resolveSigningPrivateKey(opts.keyPath);
    console.log(`[build:update] 签名密钥来源: ${sourceLabel}`);
    runSignedTauriBuild(keyContent);
  } else {
    console.log("[build:update] 已指定 --skip-build，跳过 tauri build。");
  }

  const artifact = locateSignedNsisArtifact(version);
  const outDir = path.join(ROOT_DIR, "release-updates");
  fs.mkdirSync(outDir, { recursive: true });

  const latestJson = {
    version,
    notes: opts.notes,
    pub_date: new Date().toISOString(),
    platforms: {
      "windows-x86_64": {
        signature: artifact.signature,
        url: `${opts.endpointBase}/${encodeURIComponent(artifact.installerName)}`,
      },
    },
  };

  const latestJsonPath = path.join(outDir, "latest.json");
  const copiedInstallerPath = path.join(outDir, artifact.installerName);
  const copiedSigPath = path.join(outDir, artifact.sigName);
  const offlineZipName = `origicue-update-${version}-windows-x64.zip`;
  const offlineZipPath = path.join(outDir, offlineZipName);

  fs.writeFileSync(latestJsonPath, `${JSON.stringify(latestJson, null, 2)}\n`, "utf8");
  fs.copyFileSync(artifact.installerPath, copiedInstallerPath);
  fs.copyFileSync(artifact.sigPath, copiedSigPath);

  createOfflineZipArchive(
    [latestJsonPath, copiedInstallerPath, copiedSigPath],
    offlineZipPath
  );

  const installerSize = fs.statSync(copiedInstallerPath).size;
  const zipSize = fs.statSync(offlineZipPath).size;

  console.log("\n[build:update] 签名更新产物生成完成：");
  console.log(`  - 版本号:         v${version}`);
  console.log(`  - 清单文件:       ${latestJsonPath}`);
  console.log(`  - 签名安装包:     ${copiedInstallerPath} (${(installerSize / 1024 / 1024).toFixed(2)} MiB)`);
  console.log(`  - 签名文件:       ${copiedSigPath}`);
  console.log(`  - 离线更新包 ZIP: ${offlineZipPath} (${(zipSize / 1024 / 1024).toFixed(2)} MiB)`);
}

try {
  main();
} catch (err) {
  console.error(`\n[build:update] 失败: ${err instanceof Error ? err.message : String(err)}`);
  process.exit(1);
}
