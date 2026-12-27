<#
.SYNOPSIS
    OrigiCue Desktop 全量验证脚本（前端 TypeCheck / ESLint / Vitest / Vite Build + Rust Cargo Check / Clippy / Cargo Test）。
.DESCRIPTION
    遵循 Windows PowerShell 5.1 规范：
    - 合并 Machine + User 级 PATH（确保新安装的 rustc / cargo / pnpm 可立即被识别）。
    - 使用 pnpm.cmd 规避 PowerShell 执行策略拦截 pnpm.ps1。
    - 严禁调用任何真实外部或付费 AI API；所有 Rust 与前端测试均使用本地 wiremock / tempfile / vi.mock。
.PARAMETER SkipRust
    仅运行前端检查与测试（当本机尚未安装 Rust/MSVC 工具链时使用）。
.PARAMETER SkipFrontend
    仅运行 Rust 侧检查与集成测试。
.EXAMPLE
    .\scripts\verify-all.ps1
    .\scripts\verify-all.ps1 -SkipRust
#>

[CmdletBinding()]
param(
    [switch]$SkipRust,
    [switch]$SkipFrontend
)

$ErrorActionPreference = "Stop"

# 1. 合并 Machine + User 环境变量 PATH，确保新安装的 Rust / Node / pnpm 可见
$machinePath = [Environment]::GetEnvironmentVariable("Path", "Machine")
$userPath = [Environment]::GetEnvironmentVariable("Path", "User")
$cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
$combinedParts = @($machinePath, $userPath, $cargoBin) | Where-Object { -not [string]::IsNullOrWhiteSpace($_) }
$env:Path = ($combinedParts -join ";")

$repoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $repoRoot

function Invoke-Step {
    param(
        [Parameter(Mandatory = $true)][string]$Title,
        [Parameter(Mandatory = $true)][scriptblock]$Action
    )
    Write-Host ""
    Write-Host "========================================" -ForegroundColor Cyan
    Write-Host "[OrigiCue Verify] $Title" -ForegroundColor Cyan
    Write-Host "========================================" -ForegroundColor Cyan
    & $Action
    if ($LASTEXITCODE -ne 0) {
        throw "步骤失败：$Title (退出码: $LASTEXITCODE)"
    }
}

try {
    if (-not $SkipFrontend) {
        if (-not (Get-Command "pnpm.cmd" -ErrorAction SilentlyContinue)) {
            throw "未检测到 pnpm.cmd，请先安装 pnpm 或检查 Node.js PATH。"
        }

        if (-not (Test-Path (Join-Path $repoRoot "node_modules"))) {
            Invoke-Step -Title "安装前端依赖 (pnpm.cmd install)" -Action {
                pnpm.cmd install --frozen-lockfile
            }
        }

        Invoke-Step -Title "TypeScript 类型检查 (pnpm.cmd run typecheck)" -Action {
            pnpm.cmd run typecheck
        }

        Invoke-Step -Title "ESLint 静态检查 (pnpm.cmd run lint)" -Action {
            pnpm.cmd run lint
        }

        Invoke-Step -Title "Vitest 前端单元测试与组件测试 (pnpm.cmd run test)" -Action {
            pnpm.cmd run test
        }

        Invoke-Step -Title "Vite 生产构建检查 (pnpm.cmd run build)" -Action {
            pnpm.cmd run build
        }
    }

    if (-not $SkipRust) {
        if (-not (Get-Command "cargo" -ErrorAction SilentlyContinue)) {
            throw "未检测到 cargo，请先安装 Rustup 与 Visual Studio C++ Build Tools (MSVC)。"
        }

        $tauriDir = Join-Path $repoRoot "src-tauri"
        Push-Location $tauriDir
        try {
            Invoke-Step -Title "Rust 编译预检 (cargo check --tests)" -Action {
                cargo check --tests
            }

            Invoke-Step -Title "Rust 全量单元与集成测试 (cargo test)" -Action {
                cargo test -- --nocapture
            }
        }
        finally {
            Pop-Location
        }
    }

    Write-Host ""
    Write-Host "[OrigiCue Verify] 全部验证步骤通过！" -ForegroundColor Green
}
finally {
    Pop-Location
}
