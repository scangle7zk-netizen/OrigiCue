//! Unified error model, Chinese user messages, and sensitive-data redaction.
//! Owned by `architect`; downstream Rust modules import `AppError`, `AppResult`, `ErrorCode`,
//! and `sanitize_sensitive_text` read-only.

use std::fmt;
use std::sync::OnceLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    ValidationError,
    NotFound,
    Conflict,
    DbError,
    StorageError,
    SecretStoreError,
    FfmpegUnavailable,
    MediaProcessingFailed,
    MediaLimitExceeded,
    ProviderNotConfigured,
    ProviderAuthFailed,
    ProviderRateLimited,
    ProviderTimeout,
    ProviderNetworkError,
    ProviderResponseInvalid,
    ClipboardError,
    LinkFetchFailed,
    UpdateError,
    UpdateSignatureInvalid,
    UpdatePackageInvalid,
    FeatureDisabled,
    Cancelled,
    InternalError,
}

impl ErrorCode {
    pub fn default_message(self) -> &'static str {
        match self {
            Self::ValidationError => "输入参数校验失败，请检查填写内容。",
            Self::NotFound => "未找到请求的资源，可能已被删除。",
            Self::Conflict => "数据冲突，请更换名称或标识后重试。",
            Self::DbError => "本地数据库读写异常，请重试或检查存储空间。",
            Self::StorageError => "本地文件存储访问失败，请检查目录权限与磁盘空间。",
            Self::SecretStoreError => "Windows 凭据管理器读写失败，请检查系统凭据服务。",
            Self::FfmpegUnavailable => "未检测到 FFmpeg，请安装 FFmpeg 或在设置中指定其路径。",
            Self::MediaProcessingFailed => "媒体文件解析或视频抽帧失败，请更换编码或素材重试。",
            Self::MediaLimitExceeded => "媒体超出试用版限制（视频最大 200MB 且不超过 180 秒）。",
            Self::ProviderNotConfigured => "所选 Provider 未启用或尚未配置 API Key。",
            Self::ProviderAuthFailed => "Provider 鉴权失败，请检查 API Key 是否正确及模型权限。",
            Self::ProviderRateLimited => "模型请求频率或配额已达上限，请稍后重试或切换 Mock 模式。",
            Self::ProviderTimeout => "模型响应超时，请检查网络连接或适当调大超时时间。",
            Self::ProviderNetworkError => "网络连接失败，请检查网络、代理或自定义 Base URL。",
            Self::ProviderResponseInvalid => "模型返回内容无法解析为标准结构化 JSON，请重试。",
            Self::ClipboardError => "系统剪贴板读取或写入失败，请重试。",
            Self::LinkFetchFailed => "链接元信息抓取失败，请检查网址是否可访问或稍后重试。",
            Self::UpdateError => "检查或执行应用更新失败，请检查网络连接或稍后重试。",
            Self::UpdateSignatureInvalid => "更新包数字签名校验失败，已中止安装以保护您的系统安全。",
            Self::UpdatePackageInvalid => "更新包格式无效、损坏或版本不满足升级条件，请重新获取官方更新包。",
            Self::FeatureDisabled => "该实验性功能默认关闭，请在设置中确认合规说明后手动启用。",
            Self::Cancelled => "任务已取消。",
            Self::InternalError => "应用发生内部异常，请查看脱敏日志或重试。",
        }
    }

    pub fn is_retryable(self) -> bool {
        matches!(
            self,
            Self::ProviderRateLimited
                | Self::ProviderTimeout
                | Self::ProviderNetworkError
                | Self::ProviderResponseInvalid
                | Self::LinkFetchFailed
                | Self::UpdateError
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppError {
    pub code: ErrorCode,
    pub message: String,
    pub details: Option<String>,
    pub retryable: bool,
    /// Optional secret-redacted raw model output preserved when structured JSON parsing fails.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_output: Option<String>,
}

pub type AppResult<T> = Result<T, AppError>;

impl AppError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        let raw_message = message.into();
        let cleaned = sanitize_sensitive_text(&raw_message);
        let final_message = if cleaned.is_empty() {
            code.default_message().to_string()
        } else {
            cleaned
        };
        Self {
            code,
            message: final_message,
            details: None,
            retryable: code.is_retryable(),
            raw_output: None,
        }
    }

    pub fn with_details(mut self, details: impl Into<String>) -> Self {
        let cleaned = sanitize_sensitive_text(&details.into());
        if !cleaned.is_empty() {
            self.details = Some(cleaned);
        }
        self
    }

    /// Attaches secret-redacted raw text (up to 16,000 chars, preserving newlines) for parse-failure recovery UI.
    pub fn with_raw_output(mut self, raw: impl Into<String>) -> Self {
        let cleaned = sanitize_preserving_newlines(&raw.into(), &[], 16_000);
        if !cleaned.is_empty() {
            self.raw_output = Some(cleaned);
        }
        self
    }

    pub fn with_redacted_secrets(mut self, secrets: &[&str]) -> Self {
        self.message = sanitize_with_secrets(&self.message, secrets);
        if let Some(details) = self.details.take() {
            let cleaned = sanitize_with_secrets(&details, secrets);
            if !cleaned.is_empty() {
                self.details = Some(cleaned);
            }
        }
        if let Some(raw_output) = self.raw_output.take() {
            let cleaned = sanitize_preserving_newlines(&raw_output, secrets, 16_000);
            if !cleaned.is_empty() {
                self.raw_output = Some(cleaned);
            }
        }
        self
    }

    pub fn validation(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::ValidationError, message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::NotFound, message)
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Conflict, message)
    }

    pub fn db(details: impl Into<String>) -> Self {
        Self::new(ErrorCode::DbError, ErrorCode::DbError.default_message()).with_details(details)
    }

    pub fn storage(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::StorageError, message)
    }

    pub fn secret_store(details: impl Into<String>) -> Self {
        Self::new(
            ErrorCode::SecretStoreError,
            ErrorCode::SecretStoreError.default_message(),
        )
        .with_details(details)
    }

    pub fn ffmpeg_unavailable(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::FfmpegUnavailable, message)
    }

    pub fn media_failed(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::MediaProcessingFailed, message)
    }

    pub fn media_limit(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::MediaLimitExceeded, message)
    }

    pub fn provider_not_configured(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::ProviderNotConfigured, message)
    }

    pub fn provider_auth(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::ProviderAuthFailed, message)
    }

    pub fn provider_rate_limited(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::ProviderRateLimited, message)
    }

    pub fn provider_timeout(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::ProviderTimeout, message)
    }

    pub fn provider_network(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::ProviderNetworkError, message)
    }

    pub fn provider_response_invalid(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::ProviderResponseInvalid, message)
    }

    pub fn clipboard(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::ClipboardError, message)
    }

    pub fn link_fetch_failed(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::LinkFetchFailed, message)
    }

    pub fn update_error(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::UpdateError, message)
    }

    pub fn update_signature_invalid(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::UpdateSignatureInvalid, message)
    }

    pub fn update_package_invalid(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::UpdatePackageInvalid, message)
    }

    pub fn feature_disabled(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::FeatureDisabled, message)
    }

    pub fn cancelled() -> Self {
        Self::new(ErrorCode::Cancelled, ErrorCode::Cancelled.default_message())
    }

    pub fn internal(details: impl Into<String>) -> Self {
        Self::new(
            ErrorCode::InternalError,
            ErrorCode::InternalError.default_message(),
        )
        .with_details(details)
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{:?}] {}", self.code, self.message)
    }
}

impl std::error::Error for AppError {}

impl From<rusqlite::Error> for AppError {
    fn from(err: rusqlite::Error) -> Self {
        let raw = err.to_string();
        if raw.to_lowercase().contains("unique constraint") {
            Self::conflict("记录已存在（唯一标识冲突），请更换名称后重试。").with_details(raw)
        } else {
            Self::db(raw)
        }
    }
}

impl From<std::io::Error> for AppError {
    fn from(err: std::io::Error) -> Self {
        Self::storage(ErrorCode::StorageError.default_message()).with_details(err.to_string())
    }
}

impl From<serde_json::Error> for AppError {
    fn from(err: serde_json::Error) -> Self {
        Self::internal(format!("JSON 序列化/反序列化异常: {err}"))
    }
}

/// Redacts API keys, auth headers, query tokens, and local filesystem paths.
pub fn sanitize_sensitive_text(input: &str) -> String {
    sanitize_with_secrets(input, &[])
}

/// Redacts explicit runtime secrets alongside known API key/header/path patterns.
pub fn sanitize_with_secrets(input: &str, secrets: &[&str]) -> String {
    let mut cleaned = input.to_string();

    for secret in secrets {
        let trimmed = secret.trim();
        if trimmed.len() >= 6 {
            cleaned = cleaned.replace(trimmed, "[REDACTED_KEY]");
        }
    }

    static GOOGLE_KEY_RE: OnceLock<Regex> = OnceLock::new();
    static OPENAI_ANTHROPIC_KEY_RE: OnceLock<Regex> = OnceLock::new();
    static BEARER_RE: OnceLock<Regex> = OnceLock::new();
    static HEADER_SECRET_RE: OnceLock<Regex> = OnceLock::new();
    static QUERY_SECRET_RE: OnceLock<Regex> = OnceLock::new();
    static WIN_PATH_RE: OnceLock<Regex> = OnceLock::new();
    static UNIX_PATH_RE: OnceLock<Regex> = OnceLock::new();

    let google_re =
        GOOGLE_KEY_RE.get_or_init(|| Regex::new(r"AIza[0-9A-Za-z_\-]{10,}").expect("valid regex"));
    let sk_re = OPENAI_ANTHROPIC_KEY_RE
        .get_or_init(|| Regex::new(r"sk-(?:ant-|proj-)?[0-9A-Za-z_\-]{12,}").expect("valid regex"));
    let bearer_re =
        BEARER_RE.get_or_init(|| Regex::new(r"(?i)Bearer\s+[0-9A-Za-z._\-]{8,}").expect("valid regex"));
    let header_re = HEADER_SECRET_RE.get_or_init(|| {
        Regex::new(r#"(?i)(x-goog-api-key|x-api-key|authorization)\s*[:=]\s*[^\s,"']+"#)
            .expect("valid regex")
    });
    let query_re = QUERY_SECRET_RE.get_or_init(|| {
        Regex::new(r#"(?i)([?&](?:key|api_key|apikey|token)=)[^&\s"']+"#).expect("valid regex")
    });
    let win_path_re = WIN_PATH_RE.get_or_init(|| {
        Regex::new(r#"[A-Za-z]:\\(?:[^\\\r\n"'<>|]+\\)+[^\\\r\n"'<>|]*"#).expect("valid regex")
    });
    let unix_path_re = UNIX_PATH_RE.get_or_init(|| {
        Regex::new(r#"(?i)(^|[\s("'])/(?:Users|home|var|tmp|etc|opt|srv|root|mnt)/[^\s)"']+"#)
            .expect("valid regex")
    });

    cleaned = google_re.replace_all(&cleaned, "[REDACTED_KEY]").into_owned();
    cleaned = sk_re.replace_all(&cleaned, "[REDACTED_KEY]").into_owned();
    cleaned = bearer_re.replace_all(&cleaned, "Bearer [REDACTED]").into_owned();
    cleaned = header_re.replace_all(&cleaned, "$1: [REDACTED]").into_owned();
    cleaned = query_re.replace_all(&cleaned, "${1}[REDACTED]").into_owned();
    cleaned = win_path_re.replace_all(&cleaned, "[LOCAL_PATH]").into_owned();
    cleaned = unix_path_re.replace_all(&cleaned, "${1}[LOCAL_PATH]").into_owned();

    let compact = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    const MAX_LEN: usize = 360;
    if compact.chars().count() > MAX_LEN {
        let truncated: String = compact.chars().take(MAX_LEN - 3).collect();
        format!("{truncated}...")
    } else {
        compact
    }
}

/// Redacts secrets/paths while preserving line breaks (used for `AppError.raw_output`).
pub fn sanitize_preserving_newlines(input: &str, secrets: &[&str], max_chars: usize) -> String {
    let mut cleaned = input.to_string();
    for secret in secrets {
        let trimmed = secret.trim();
        if trimmed.len() >= 6 {
            cleaned = cleaned.replace(trimmed, "[REDACTED_KEY]");
        }
    }
    static GOOGLE_KEY_RE: OnceLock<Regex> = OnceLock::new();
    static OPENAI_ANTHROPIC_KEY_RE: OnceLock<Regex> = OnceLock::new();
    static BEARER_RE: OnceLock<Regex> = OnceLock::new();
    static HEADER_SECRET_RE: OnceLock<Regex> = OnceLock::new();
    static QUERY_SECRET_RE: OnceLock<Regex> = OnceLock::new();
    static WIN_PATH_RE: OnceLock<Regex> = OnceLock::new();
    static UNIX_PATH_RE: OnceLock<Regex> = OnceLock::new();

    let google_re =
        GOOGLE_KEY_RE.get_or_init(|| Regex::new(r"AIza[0-9A-Za-z_\-]{10,}").expect("valid regex"));
    let sk_re = OPENAI_ANTHROPIC_KEY_RE
        .get_or_init(|| Regex::new(r"sk-(?:ant-|proj-)?[0-9A-Za-z_\-]{12,}").expect("valid regex"));
    let bearer_re =
        BEARER_RE.get_or_init(|| Regex::new(r"(?i)Bearer\s+[0-9A-Za-z._\-]{8,}").expect("valid regex"));
    let header_re = HEADER_SECRET_RE.get_or_init(|| {
        Regex::new(r#"(?i)(x-goog-api-key|x-api-key|authorization)\s*[:=]\s*[^\s,"']+"#)
            .expect("valid regex")
    });
    let query_re = QUERY_SECRET_RE.get_or_init(|| {
        Regex::new(r#"(?i)([?&](?:key|api_key|apikey|token)=)[^&\s"']+"#).expect("valid regex")
    });
    let win_path_re = WIN_PATH_RE.get_or_init(|| {
        Regex::new(r#"[A-Za-z]:\\(?:[^\\\r\n"'<>|]+\\)+[^\\\r\n"'<>|]*"#).expect("valid regex")
    });
    let unix_path_re = UNIX_PATH_RE.get_or_init(|| {
        Regex::new(r#"(?i)(^|[\s("'])/(?:Users|home|var|tmp|etc|opt|srv|root|mnt)/[^\s)"']+"#)
            .expect("valid regex")
    });

    cleaned = google_re.replace_all(&cleaned, "[REDACTED_KEY]").into_owned();
    cleaned = sk_re.replace_all(&cleaned, "[REDACTED_KEY]").into_owned();
    cleaned = bearer_re.replace_all(&cleaned, "Bearer [REDACTED]").into_owned();
    cleaned = header_re.replace_all(&cleaned, "$1: [REDACTED]").into_owned();
    cleaned = query_re.replace_all(&cleaned, "${1}[REDACTED]").into_owned();
    cleaned = win_path_re.replace_all(&cleaned, "[LOCAL_PATH]").into_owned();
    cleaned = unix_path_re.replace_all(&cleaned, "${1}[LOCAL_PATH]").into_owned();

    let trimmed = cleaned.trim();
    if trimmed.chars().count() > max_chars {
        let truncated: String = trimmed.chars().take(max_chars.saturating_sub(3)).collect();
        format!("{truncated}...")
    } else {
        trimmed.to_string()
    }
}
