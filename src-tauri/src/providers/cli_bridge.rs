//! Experimental Local CLI Bridge provider skeleton (`cli_bridge`).
//!
//! # Security & Compliance Prerequisites (MUST NOT BE BYPASSED)
//! 1. **Experimental Feature Gate**: Disabled by default (`settings.enable_experimental_cli_bridge == false`).
//!    Every entrypoint MUST check this flag first and return `ErrorCode::FeatureDisabled` with a clear
//!    Chinese explanation when disabled.
//! 2. **Third-Party ToS & Lawful Use**: Users may ONLY configure official, locally installed, and
//!    properly authorized CLI tools (e.g. local Ollama CLI or official vendor CLIs under valid user license).
//!    Scraping browser cookies/sessions, automating web UIs, or circumventing paid API terms is strictly forbidden.
//! 3. **Zero Shell Concatenation (No `cmd /C`)**: Future subprocess invocation MUST pass the executable path
//!    and argument vector directly to `tokio::process::Command::new(exe).args(args)`. Shell interpreters
//!    (`cmd`, `cmd.exe`, `powershell`, `pwsh`, `sh`, `bash`, etc.) and shell metacharacters are explicitly rejected.
//! 4. **CLI Image Input Caveats**: Local CLIs vary widely in multimodal image support (e.g. `--image <path>`,
//!    positional file arguments, or text-only tools that reject images altogether). Until per-tool certified
//!    adapters are added post-P0, this module intentionally exposes only the trait skeleton, feature-gate
//!    enforcement, command validation, and safe argument-template renderer.

use std::path::Path;
use std::time::Instant;

use crate::error::{AppError, AppResult};
use crate::models::{ProviderKind, ProviderModelListResult, ProviderTestResult};
use crate::providers::traits::{
    BoxFuture, ProviderBoardMapInput, ProviderBoardMapOutput, ProviderBoardSchemaInput,
    ProviderBoardSchemaOutput, ProviderCallContext, ProviderOrganizeInput, ProviderOrganizeOutput,
    ProviderRawOutput, ProviderReverseInput, ReverseProvider,
};

pub const CLI_BRIDGE_DEFAULT_MODEL: &str = "local-cli";

const FORBIDDEN_SHELL_EXECUTABLES: &[&str] = &[
    "cmd",
    "cmd.exe",
    "powershell",
    "powershell.exe",
    "pwsh",
    "pwsh.exe",
    "sh",
    "bash",
    "zsh",
    "wsl",
    "wsl.exe",
    "wscript",
    "wscript.exe",
    "cscript",
    "cscript.exe",
    "mshta",
    "mshta.exe",
];

#[derive(Debug, Default, Clone)]
pub struct CliBridgeProvider;

impl CliBridgeProvider {
    pub fn new() -> Self {
        Self
    }
}

/// Ensures the experimental CLI bridge switch is explicitly enabled in `AppSettings`.
pub fn ensure_cli_bridge_enabled(ctx: &ProviderCallContext) -> AppResult<()> {
    if !ctx.settings.enable_experimental_cli_bridge {
        return Err(AppError::feature_disabled(
            "本地 CLI 桥接属于实验性功能，默认已关闭。请先在「设置」中阅读并确认合规与服务条款说明后手动启用。",
        ));
    }
    Ok(())
}

/// Validates a configured CLI executable path/name, strictly rejecting shell wrappers (`cmd /C`,
/// `powershell`, `sh`, etc.) and shell metacharacters to prevent command injection.
pub fn validate_cli_command(raw_command: Option<&str>) -> AppResult<String> {
    let trimmed = raw_command
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            AppError::provider_not_configured(
                "尚未配置本地 CLI 可执行文件路径，请在 Provider 设置中指定合法的本地 CLI 程序。",
            )
        })?;

    if trimmed
        .chars()
        .any(|c| matches!(c, '|' | '&' | ';' | '>' | '<' | '`' | '\n' | '\r'))
    {
        return Err(AppError::validation(
            "CLI 命令仅允许填写单个可执行文件名或绝对路径，严禁包含管道或 Shell 拼接字符。",
        ));
    }

    let file_name = Path::new(trimmed)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(trimmed)
        .to_ascii_lowercase();

    if FORBIDDEN_SHELL_EXECUTABLES.contains(&file_name.as_str()) {
        return Err(AppError::validation(
            "安全策略禁止将 cmd / PowerShell / sh 等 Shell 解释器作为 CLI 桥接命令，请直接指定目标可执行程序。",
        ));
    }

    Ok(trimmed.to_string())
}

/// Renders an argument vector template (`{{prompt}}`, `{{media_path}}`, `{{model}}`) safely
/// into discrete OS arguments (never concatenated into a shell string).
pub fn render_cli_args(
    template: &[String],
    prompt: &str,
    media_path: &str,
    model: &str,
) -> Vec<String> {
    template
        .iter()
        .map(|arg| {
            arg.replace("{{prompt}}", prompt)
                .replace("{{media_path}}", media_path)
                .replace("{{model}}", model)
        })
        .collect()
}

impl ReverseProvider for CliBridgeProvider {
    fn kind(&self) -> ProviderKind {
        ProviderKind::CliBridge
    }

    fn reverse<'a>(
        &'a self,
        ctx: &'a ProviderCallContext,
        input: &'a ProviderReverseInput,
    ) -> BoxFuture<'a, AppResult<ProviderRawOutput>> {
        Box::pin(async move {
            ensure_cli_bridge_enabled(ctx)?;
            let executable = validate_cli_command(ctx.config.cli_command.as_deref())?;

            // Prepare validated discrete arguments (skeleton only — no external process executed in P0)
            let media_arg = input
                .image_assets
                .first()
                .map(|a| a.path.to_string_lossy().to_string())
                .unwrap_or_default();
            let template = ctx.config.cli_args_template.as_deref().unwrap_or(&[]);
            let _prepared_args = render_cli_args(template, "", &media_arg, &input.model);

            Err(AppError::feature_disabled(format!(
                "本地 CLI 桥接（{}）当前为试用版预留骨架：不同 CLI 工具的图片传参与输出协议各异，暂未内置自动执行器。建议使用「剪贴板桥接」或官方 API（Gemini / OpenAI 兼容 / Claude）。",
                executable
            )))
        })
    }

    fn organize<'a>(
        &'a self,
        ctx: &'a ProviderCallContext,
        _input: &'a ProviderOrganizeInput,
    ) -> BoxFuture<'a, AppResult<ProviderOrganizeOutput>> {
        Box::pin(async move {
            ensure_cli_bridge_enabled(ctx)?;
            let executable = validate_cli_command(ctx.config.cli_command.as_deref())?;
            Err(AppError::feature_disabled(format!(
                "本地 CLI 桥接（{}）当前为实验性骨架，暂不支持知识库自动整理。请切换内置 Mock、官方 API 或剪贴板桥接模式。",
                executable
            )))
        })
    }

    fn generate_board_schema<'a>(
        &'a self,
        ctx: &'a ProviderCallContext,
        _input: &'a ProviderBoardSchemaInput,
    ) -> BoxFuture<'a, AppResult<ProviderBoardSchemaOutput>> {
        Box::pin(async move {
            ensure_cli_bridge_enabled(ctx)?;
            let executable = validate_cli_command(ctx.config.cli_command.as_deref())?;
            Err(AppError::feature_disabled(format!(
                "本地 CLI 桥接（{}）当前为实验性骨架，暂不支持 AI 面板结构生成。请切换内置 Mock、官方 API 或剪贴板桥接模式。",
                executable
            )))
        })
    }

    fn generate_board_map<'a>(
        &'a self,
        ctx: &'a ProviderCallContext,
        _input: &'a ProviderBoardMapInput,
    ) -> BoxFuture<'a, AppResult<ProviderBoardMapOutput>> {
        Box::pin(async move {
            ensure_cli_bridge_enabled(ctx)?;
            let executable = validate_cli_command(ctx.config.cli_command.as_deref())?;
            Err(AppError::feature_disabled(format!(
                "本地 CLI 桥接（{}）当前为实验性骨架，暂不支持 AI 系列导图生成。请切换内置 Mock、官方 API 或剪贴板桥接模式。",
                executable
            )))
        })
    }

    fn test_connection<'a>(
        &'a self,
        ctx: &'a ProviderCallContext,
        model_override: Option<&'a str>,
    ) -> BoxFuture<'a, AppResult<ProviderTestResult>> {
        Box::pin(async move {
            let started = Instant::now();
            ensure_cli_bridge_enabled(ctx)?;
            let executable = validate_cli_command(ctx.config.cli_command.as_deref())?;
            let model = model_override
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(&ctx.config.default_model)
                .to_string();

            let exists_as_path = Path::new(&executable).exists();
            let details = if exists_as_path {
                format!(
                    "已校验可执行路径存在（{}），当前为试用版预留骨架，不会执行 Shell 拼接命令。",
                    executable
                )
            } else {
                "命令名已通过安全校验（非 Shell 解释器）；试用版仅提供实验性骨架，暂不自动唤起子进程。"
                    .to_string()
            };

            Ok(ProviderTestResult {
                provider_id: ctx.config.id.clone(),
                provider_kind: ProviderKind::CliBridge,
                model,
                ok: true,
                latency_ms: started.elapsed().as_millis().max(1) as u64,
                message: "实验性 CLI 桥接开关已开启且命令安全校验通过（当前为预留骨架）。".to_string(),
                details: Some(details),
            })
        })
    }

    fn list_models<'a>(
        &'a self,
        ctx: &'a ProviderCallContext,
    ) -> BoxFuture<'a, AppResult<ProviderModelListResult>> {
        Box::pin(async move {
            ensure_cli_bridge_enabled(ctx)?;
            Ok(ProviderModelListResult {
                provider_id: ctx.config.id.clone(),
                models: vec![CLI_BRIDGE_DEFAULT_MODEL.to_string()],
                from_remote: false,
                notice: Some("本地 CLI 桥接当前为实验性骨架，请按实际 CLI 工具文档配置模型参数。".to_string()),
            })
        })
    }
}
