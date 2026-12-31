//! Multi-provider reverse prompting adapters and execution orchestrator:
//! `mock`, `openai_compatible`, `gemini`, `anthropic`, `clipboard_bridge`, and experimental `cli_bridge`.
//! Owned by `rust-providers`.

pub mod anthropic;
pub mod board_ai;
pub mod cli_bridge;
pub mod clipboard_bridge;
pub mod gemini;
pub mod http;
pub mod mock;
pub mod openai_compatible;
pub mod organize;
pub mod parser;
pub mod traits;

use std::path::Path;
use std::time::Instant;

use tauri::{AppHandle, Emitter};

use crate::error::{AppError, AppResult, ErrorCode};
use crate::models::{
    AppSettings, MediaKind, PreprocessVideoPayload, PromptSourceType, ProviderConfig, ProviderKind,
    ProviderModelListResult, ProviderTestResult, RefineReverseRequest, ReverseProgressEvent,
    ReverseProgressStage, ReverseRequest, ReverseResult, EVENT_REVERSE_PROGRESS,
};
use crate::providers::anthropic::AnthropicProvider;
use crate::providers::cli_bridge::CliBridgeProvider;
use crate::providers::clipboard_bridge::ClipboardBridgeProvider;
use crate::providers::gemini::GeminiProvider;
use crate::providers::http::infer_mime_from_path;
use crate::providers::mock::MockProvider;
use crate::providers::openai_compatible::OpenAiCompatibleProvider;
use crate::providers::traits::{
    ProviderCallContext, ProviderMediaAsset, ProviderReverseInput, RefineContext, ReverseProvider,
};
use crate::state::{AppState, CancelToken};

const MAX_VIDEO_KEYFRAMES_FOR_PROVIDER: usize = 6;

pub use board_ai::{
    execute_apply_generated_board_map, execute_generate_board_map, execute_generate_board_schema,
};
pub use organize::{
    execute_batch_organize, execute_organize_item, execute_undo_organize,
};

/// Instantiates the concrete `ReverseProvider` adapter for a given `ProviderKind`.
pub fn create_provider_adapter(kind: ProviderKind) -> Box<dyn ReverseProvider> {
    match kind {
        ProviderKind::Mock => Box::new(MockProvider::new()),
        ProviderKind::OpenaiCompatible => Box::new(OpenAiCompatibleProvider::new()),
        ProviderKind::Gemini => Box::new(GeminiProvider::new()),
        ProviderKind::Anthropic => Box::new(AnthropicProvider::new()),
        ProviderKind::ClipboardBridge => Box::new(ClipboardBridgeProvider::new()),
        ProviderKind::CliBridge => Box::new(CliBridgeProvider::new()),
    }
}

/// RAII guard ensuring active cancellation tokens are always removed from `AppState`.
pub(crate) struct CancellationCleanupGuard<'a> {
    pub(crate) state: &'a AppState,
    pub(crate) request_id: String,
}

impl Drop for CancellationCleanupGuard<'_> {
    fn drop(&mut self) {
        self.state.remove_cancellation(&self.request_id);
    }
}

fn emit_reverse_progress(
    app: Option<&AppHandle>,
    request_id: &str,
    provider_id: &str,
    model: &str,
    stage: ReverseProgressStage,
    progress: u8,
    message: impl Into<String>,
) {
    let Some(handle) = app else {
        return;
    };
    let payload = ReverseProgressEvent {
        request_id: request_id.to_string(),
        provider_id: provider_id.to_string(),
        model: model.to_string(),
        stage,
        progress,
        message: message.into(),
        partial_text: None,
    };
    let _ = handle.emit(EVENT_REVERSE_PROGRESS, payload);
}

pub(crate) fn send_completion_notification(app: Option<&AppHandle>, title: &str, body: &str) {
    let Some(handle) = app else {
        return;
    };
    crate::commands::desktop::send_desktop_notification(handle, title, body);
}

pub(crate) fn load_provider_api_key(config: &ProviderConfig) -> AppResult<Option<String>> {
    match config.kind {
        ProviderKind::Mock | ProviderKind::ClipboardBridge | ProviderKind::CliBridge => Ok(None),
        ProviderKind::Gemini | ProviderKind::OpenaiCompatible | ProviderKind::Anthropic => {
            crate::secrets::get_provider_api_key(&config.id)
        }
    }
}

fn resolve_provider_and_model(
    state: &AppState,
    settings: &AppSettings,
    media_kind: MediaKind,
    requested_provider_id: Option<&str>,
    requested_model: Option<&str>,
) -> AppResult<(ProviderConfig, String)> {
    let default_provider_id = match media_kind {
        MediaKind::Image => settings.image_provider_id.as_str(),
        MediaKind::Video => settings.video_provider_id.as_str(),
    };
    let provider_id = requested_provider_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(default_provider_id);

    let config = state.with_db(|conn| crate::db::get_provider_record(conn, provider_id))?;

    // Check experimental CLI gate before generic disabled error so the user gets exact compliance guidance
    if config.kind == ProviderKind::CliBridge && !settings.enable_experimental_cli_bridge {
        return Err(AppError::feature_disabled(
            "本地 CLI 桥接属于实验性功能，默认已关闭。请先在「设置」中阅读并确认合规说明后手动启用。",
        ));
    }

    if !config.enabled {
        return Err(AppError::provider_not_configured(format!(
            "所选 Provider「{}」当前未启用，请前往「设置」开启或切换其他 Provider。",
            config.name
        )));
    }

    let settings_model = match media_kind {
        MediaKind::Image if provider_id == settings.image_provider_id => {
            Some(settings.image_model.as_str())
        }
        MediaKind::Video if provider_id == settings.video_provider_id => {
            Some(settings.video_model.as_str())
        }
        _ => None,
    };

    let model = requested_model
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| settings_model.map(str::trim).filter(|s| !s.is_empty()))
        .unwrap_or(config.default_model.trim())
        .to_string();

    Ok((config, model))
}

pub(crate) fn build_asset_from_relative(
    state: &AppState,
    relative_path: &str,
    label: Option<String>,
) -> AppResult<ProviderMediaAsset> {
    let abs = crate::storage::resolve_media_path(state, relative_path)?;
    if !abs.exists() {
        return Err(AppError::not_found(format!(
            "本地媒体文件不存在：{}",
            Path::new(relative_path)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("未知文件")
        )));
    }
    let mime = infer_mime_from_path(&abs).to_string();
    Ok(ProviderMediaAsset {
        path: abs,
        relative_path: relative_path.to_string(),
        mime_type: mime,
        label,
    })
}

/// Dispatches a multimodal reverse analysis request to the configured provider adapter.
/// Automatically performs smart video routing:
/// - Providers with `capabilities().supports_native_video == true` (Gemini, Mock) receive the original video directly.
/// - Other providers automatically use (or trigger FFmpeg preprocessing for) the contact sheet + keyframes.
pub async fn execute_reverse(
    app: Option<&AppHandle>,
    state: &AppState,
    request: ReverseRequest,
) -> AppResult<ReverseResult> {
    let started = Instant::now();
    let request_id = request
        .request_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| format!("req-{}", uuid::Uuid::new_v4().simple()));

    let cancel = state.register_cancellation(&request_id);
    let _cleanup_guard = CancellationCleanupGuard {
        state,
        request_id: request_id.clone(),
    };

    let settings = state.with_db(crate::db::get_app_settings)?;
    let (config, model) = resolve_provider_and_model(
        state,
        &settings,
        request.media_kind,
        request.provider_id.as_deref(),
        request.model.as_deref(),
    )?;
    let adapter = create_provider_adapter(config.kind);
    let caps = adapter.capabilities();

    emit_reverse_progress(
        app,
        &request_id,
        &config.id,
        &model,
        ReverseProgressStage::Preparing,
        5,
        format!("正在准备反推任务（{} / {}）...", config.name, model),
    );

    if cancel.is_cancelled() {
        emit_reverse_progress(
            app,
            &request_id,
            &config.id,
            &model,
            ReverseProgressStage::Cancelled,
            0,
            "任务已取消。",
        );
        return Err(AppError::cancelled());
    }

    let api_key = load_provider_api_key(&config)?;

    // Inspect media metadata (gracefully falling back to resolve_media_path if needed)
    let media_abs = crate::storage::resolve_media_path(state, &request.media_path)?;
    if !media_abs.exists() {
        return Err(AppError::not_found("待反推的本地媒体文件不存在，请重新导入。"));
    }

    let inspected = crate::media::inspect_media_internal(state, &request.media_path).ok();
    let media_mime = inspected
        .as_ref()
        .map(|i| i.mime_type.clone())
        .unwrap_or_else(|| infer_mime_from_path(&media_abs).to_string());
    let mut width = inspected.as_ref().and_then(|i| i.width);
    let mut height = inspected.as_ref().and_then(|i| i.height);
    let mut duration_sec = inspected.as_ref().and_then(|i| i.duration_sec);
    let mut thumbnail_path = inspected
        .as_ref()
        .and_then(|i| i.thumbnail_relative_path.clone());
    let mut thumbnail_absolute_path = inspected
        .as_ref()
        .and_then(|i| i.thumbnail_absolute_path.clone());
    let original_filename = inspected
        .as_ref()
        .map(|i| i.original_filename.clone())
        .or_else(|| {
            media_abs
                .file_name()
                .and_then(|s| s.to_str())
                .map(ToString::to_string)
        });

    let mut image_assets: Vec<ProviderMediaAsset> = Vec::new();
    let mut native_video: Option<ProviderMediaAsset> = None;
    let mut contact_sheet_used = false;
    let mut result_keyframe_paths: Vec<String> = request.keyframe_paths.clone().unwrap_or_default();
    let mut notices: Vec<String> = Vec::new();

    match request.media_kind {
        MediaKind::Image => {
            image_assets.push(ProviderMediaAsset {
                path: media_abs.clone(),
                relative_path: request.media_path.clone(),
                mime_type: media_mime,
                label: Some("original_image".to_string()),
            });
            if thumbnail_path.is_none() {
                thumbnail_path = Some(request.media_path.clone());
                thumbnail_absolute_path = Some(media_abs.to_string_lossy().to_string());
            }
        }
        MediaKind::Video => {
            if caps.supports_native_video {
                // Smart route: native video directly to Gemini / Mock
                native_video = Some(ProviderMediaAsset {
                    path: media_abs.clone(),
                    relative_path: request.media_path.clone(),
                    mime_type: media_mime,
                    label: Some("native_video".to_string()),
                });
            } else {
                // Smart route: use supplied contact sheet / keyframes, or auto-preprocess via FFmpeg
                let supplied_contact = request
                    .contact_sheet_path
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty());

                if supplied_contact.is_some() || !result_keyframe_paths.is_empty() {
                    if let Some(cs_rel) = supplied_contact {
                        if let Ok(asset) = build_asset_from_relative(
                            state,
                            cs_rel,
                            Some("contact_sheet".to_string()),
                        ) {
                            image_assets.push(asset);
                            contact_sheet_used = true;
                        }
                    }
                    for kf_rel in result_keyframe_paths
                        .iter()
                        .take(MAX_VIDEO_KEYFRAMES_FOR_PROVIDER)
                    {
                        if let Ok(asset) =
                            build_asset_from_relative(state, kf_rel, Some("keyframe".to_string()))
                        {
                            image_assets.push(asset);
                        }
                    }
                } else {
                    emit_reverse_progress(
                        app,
                        &request_id,
                        &config.id,
                        &model,
                        ReverseProgressStage::PreprocessingMedia,
                        20,
                        "所选模型不支持原生视频，正在自动抽取关键帧与时间戳拼图...",
                    );

                    let preprocess_payload = PreprocessVideoPayload {
                        request_id: Some(request_id.clone()),
                        media_path: request.media_path.clone(),
                        max_keyframes: Some(settings.video_keyframe_count.clamp(2, 12)),
                        generate_contact_sheet: Some(true),
                    };

                    let preprocessed = crate::media::preprocess_video_with_cancel(
                        app,
                        state,
                        &preprocess_payload,
                        Some(cancel.clone()),
                    )
                    .await
                    .inspect_err(|err| {
                        if err.code == ErrorCode::Cancelled {
                            emit_reverse_progress(
                                app,
                                &request_id,
                                &config.id,
                                &model,
                                ReverseProgressStage::Cancelled,
                                0,
                                "视频预处理已取消。",
                            );
                        }
                    })?;

                    if let Some(n) = preprocessed.notice {
                        notices.push(n);
                    }
                    if width.is_none() {
                        width = preprocessed.width;
                    }
                    if height.is_none() {
                        height = preprocessed.height;
                    }
                    if duration_sec.is_none() {
                        duration_sec = preprocessed.duration_sec;
                    }
                    if thumbnail_path.is_none() {
                        thumbnail_path = preprocessed.cover_relative_path.clone();
                        thumbnail_absolute_path = preprocessed.cover_absolute_path.clone();
                    }

                    result_keyframe_paths = preprocessed
                        .keyframes
                        .iter()
                        .map(|kf| kf.relative_path.clone())
                        .collect();

                    if let Some(cs_rel) = &preprocessed.contact_sheet_relative_path {
                        if let Ok(asset) = build_asset_from_relative(
                            state,
                            cs_rel,
                            Some("contact_sheet".to_string()),
                        ) {
                            image_assets.push(asset);
                            contact_sheet_used = true;
                        }
                    }

                    for kf in preprocessed
                        .keyframes
                        .iter()
                        .take(MAX_VIDEO_KEYFRAMES_FOR_PROVIDER)
                    {
                        if let Ok(asset) = build_asset_from_relative(
                            state,
                            &kf.relative_path,
                            Some(format!("keyframe_{}", kf.index)),
                        ) {
                            image_assets.push(asset);
                        }
                    }

                    if image_assets.is_empty() {
                        if let Some(cover_rel) = &preprocessed.cover_relative_path {
                            if let Ok(asset) = build_asset_from_relative(
                                state,
                                cover_rel,
                                Some("video_cover".to_string()),
                            ) {
                                image_assets.push(asset);
                            }
                        }
                    }
                }

                if image_assets.is_empty() {
                    return Err(AppError::ffmpeg_unavailable(format!(
                        "当前所选模型不支持原生视频，且未能抽取到视频关键帧或拼图。{}（或切换为支持原生视频的 Gemini 模型）",
                        crate::media::ffmpeg_install_guidance()
                    )));
                }
            }
        }
    }

    if cancel.is_cancelled() {
        emit_reverse_progress(
            app,
            &request_id,
            &config.id,
            &model,
            ReverseProgressStage::Cancelled,
            0,
            "任务已取消。",
        );
        return Err(AppError::cancelled());
    }

    emit_reverse_progress(
        app,
        &request_id,
        &config.id,
        &model,
        ReverseProgressStage::CallingProvider,
        50,
        format!("正在调用 {} ({}) 进行多模态反推...", config.name, model),
    );

    let ctx = ProviderCallContext {
        config: config.clone(),
        api_key,
        settings,
        cancel: cancel.clone(),
    };
    let provider_input = ProviderReverseInput {
        request_id: request_id.clone(),
        media_kind: request.media_kind,
        style_bias: request.style_bias,
        model: model.clone(),
        notes: request.notes.clone(),
        width,
        height,
        duration_sec,
        original_filename,
        image_assets,
        contact_sheet_used,
        native_video,
        refine_context: None,
    };

    let raw_output = match adapter.reverse(&ctx, &provider_input).await {
        Ok(out) => out,
        Err(err) => {
            let stage = if err.code == ErrorCode::Cancelled {
                ReverseProgressStage::Cancelled
            } else {
                ReverseProgressStage::Failed
            };
            emit_reverse_progress(app, &request_id, &config.id, &model, stage, 0, &err.message);
            return Err(err);
        }
    };

    emit_reverse_progress(
        app,
        &request_id,
        &config.id,
        &raw_output.model_used,
        ReverseProgressStage::ParsingOutput,
        90,
        "正在整理结构化反推结果...",
    );

    if let Some(n) = raw_output.notice {
        notices.push(n);
    }

    let result = ReverseResult {
        request_id: request_id.clone(),
        title: raw_output.parsed.title,
        modality: request.media_kind,
        source_type: match request.media_kind {
            MediaKind::Image => PromptSourceType::ReverseImage,
            MediaKind::Video => PromptSourceType::ReverseVideo,
        },
        target_model: raw_output.parsed.target_model,
        style_bias: request.style_bias,
        prompt_en: raw_output.parsed.prompt_en,
        prompt_zh: raw_output.parsed.prompt_zh,
        negative_prompt: raw_output.parsed.negative_prompt,
        structured_tags: raw_output.parsed.structured_tags,
        target_presets: raw_output.parsed.target_presets,
        tags: raw_output.parsed.tags,
        media_path: request.media_path,
        media_absolute_path: media_abs.to_string_lossy().to_string(),
        thumbnail_path,
        thumbnail_absolute_path,
        keyframe_paths: result_keyframe_paths,
        duration_sec,
        width,
        height,
        provider_id: config.id.clone(),
        provider_kind: config.kind,
        model_used: raw_output.model_used.clone(),
        elapsed_ms: started.elapsed().as_millis().max(1) as u64,
        notice: if notices.is_empty() {
            None
        } else {
            Some(notices.join(" "))
        },
    };

    emit_reverse_progress(
        app,
        &request_id,
        &config.id,
        &result.model_used,
        ReverseProgressStage::Completed,
        100,
        "提示词反推已完成。",
    );

    send_completion_notification(
        app,
        "OrigiCue 反推完成",
        &format!("已生成「{}」（{}）", result.title, result.model_used),
    );

    Ok(result)
}

/// Iteratively refines an existing `ReverseResult` using a user instruction (e.g. "更强调胶片颗粒").
pub async fn execute_refine(
    app: Option<&AppHandle>,
    state: &AppState,
    request: RefineReverseRequest,
) -> AppResult<ReverseResult> {
    let started = Instant::now();
    let instruction = request.instruction.trim().to_string();
    if instruction.is_empty() {
        return Err(AppError::validation(
            "请输入精修补充要求（例如：更强调胶片颗粒、加强冷暖光影对比）。",
        ));
    }

    let request_id = request
        .request_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| format!("refine-{}", uuid::Uuid::new_v4().simple()));

    let cancel = state.register_cancellation(&request_id);
    let _cleanup_guard = CancellationCleanupGuard {
        state,
        request_id: request_id.clone(),
    };

    let previous = request.previous_result;
    let effective_style_bias = request.style_bias.unwrap_or(previous.style_bias);
    let settings = state.with_db(crate::db::get_app_settings)?;

    let fallback_provider_id = if !previous.provider_id.trim().is_empty()
        && previous.provider_kind != ProviderKind::ClipboardBridge
    {
        Some(previous.provider_id.as_str())
    } else {
        None
    };

    let (config, model) = resolve_provider_and_model(
        state,
        &settings,
        previous.modality,
        request.provider_id.as_deref().or(fallback_provider_id),
        request.model.as_deref(),
    )?;
    let adapter = create_provider_adapter(config.kind);

    emit_reverse_progress(
        app,
        &request_id,
        &config.id,
        &model,
        ReverseProgressStage::Preparing,
        10,
        format!("正在准备精修迭代任务（{} / {}）...", config.name, model),
    );

    let api_key = load_provider_api_key(&config)?;

    // Optional visual grounding image (best-effort; refinement still works purely from previous JSON)
    let mut image_assets: Vec<ProviderMediaAsset> = Vec::new();
    let grounding_rel = if previous.modality == MediaKind::Image {
        Some(previous.media_path.as_str())
    } else {
        previous.thumbnail_path.as_deref()
    };
    if let Some(rel) = grounding_rel {
        if let Ok(asset) = build_asset_from_relative(state, rel, Some("grounding".to_string())) {
            image_assets.push(asset);
        }
    }

    if cancel.is_cancelled() {
        emit_reverse_progress(
            app,
            &request_id,
            &config.id,
            &model,
            ReverseProgressStage::Cancelled,
            0,
            "精修任务已取消。",
        );
        return Err(AppError::cancelled());
    }

    emit_reverse_progress(
        app,
        &request_id,
        &config.id,
        &model,
        ReverseProgressStage::CallingProvider,
        55,
        format!("正在调用 {} ({}) 执行提示词精修...", config.name, model),
    );

    let ctx = ProviderCallContext {
        config: config.clone(),
        api_key,
        settings,
        cancel: cancel.clone(),
    };

    let provider_input = ProviderReverseInput {
        request_id: request_id.clone(),
        media_kind: previous.modality,
        style_bias: effective_style_bias,
        model: model.clone(),
        notes: Some(instruction.clone()),
        width: previous.width,
        height: previous.height,
        duration_sec: previous.duration_sec,
        original_filename: None,
        image_assets,
        contact_sheet_used: false,
        native_video: None,
        refine_context: Some(RefineContext {
            previous: previous.clone(),
            instruction,
        }),
    };

    let raw_output = match adapter.reverse(&ctx, &provider_input).await {
        Ok(out) => out,
        Err(err) => {
            let stage = if err.code == ErrorCode::Cancelled {
                ReverseProgressStage::Cancelled
            } else {
                ReverseProgressStage::Failed
            };
            emit_reverse_progress(app, &request_id, &config.id, &model, stage, 0, &err.message);
            return Err(err);
        }
    };

    let refined = ReverseResult {
        request_id: request_id.clone(),
        title: raw_output.parsed.title,
        modality: previous.modality,
        source_type: previous.source_type,
        target_model: raw_output.parsed.target_model,
        style_bias: effective_style_bias,
        prompt_en: raw_output.parsed.prompt_en,
        prompt_zh: raw_output.parsed.prompt_zh,
        negative_prompt: raw_output.parsed.negative_prompt,
        structured_tags: raw_output.parsed.structured_tags,
        target_presets: raw_output.parsed.target_presets,
        tags: raw_output.parsed.tags,
        media_path: previous.media_path,
        media_absolute_path: previous.media_absolute_path,
        thumbnail_path: previous.thumbnail_path,
        thumbnail_absolute_path: previous.thumbnail_absolute_path,
        keyframe_paths: previous.keyframe_paths,
        duration_sec: previous.duration_sec,
        width: previous.width,
        height: previous.height,
        provider_id: config.id.clone(),
        provider_kind: config.kind,
        model_used: raw_output.model_used.clone(),
        elapsed_ms: started.elapsed().as_millis().max(1) as u64,
        notice: raw_output.notice,
    };

    emit_reverse_progress(
        app,
        &request_id,
        &config.id,
        &refined.model_used,
        ReverseProgressStage::Completed,
        100,
        "提示词精修已完成。",
    );

    send_completion_notification(
        app,
        "OrigiCue 精修完成",
        &format!("已生成精修版本「{}」", refined.title),
    );

    Ok(refined)
}

/// Tests connectivity and credentials for a configured provider.
pub async fn test_provider(
    state: &AppState,
    provider_id: &str,
    model_override: Option<&str>,
) -> AppResult<ProviderTestResult> {
    let settings = state.with_db(crate::db::get_app_settings)?;
    let config = state.with_db(|conn| crate::db::get_provider_record(conn, provider_id))?;
    let api_key = load_provider_api_key(&config)?;
    let adapter = create_provider_adapter(config.kind);

    let ctx = ProviderCallContext {
        config,
        api_key,
        settings,
        cancel: CancelToken::new(),
    };

    adapter.test_connection(&ctx, model_override).await
}

/// Lists remote or curated available models for a configured provider.
pub async fn list_provider_models(
    state: &AppState,
    provider_id: &str,
) -> AppResult<ProviderModelListResult> {
    let settings = state.with_db(crate::db::get_app_settings)?;
    let config = state.with_db(|conn| crate::db::get_provider_record(conn, provider_id))?;
    let api_key = load_provider_api_key(&config)?;
    let adapter = create_provider_adapter(config.kind);

    let ctx = ProviderCallContext {
        config,
        api_key,
        settings,
        cancel: CancelToken::new(),
    };

    adapter.list_models(&ctx).await
}
