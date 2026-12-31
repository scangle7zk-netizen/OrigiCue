// Tauri v2 IPC command names, event names, error contract, and typed command map.
// Strictly aligned with `docs/ipc-contract.md` and `src-tauri/src/error.rs`.

import type {
  AiGenerateBoardMapOutcome,
  AiGenerateBoardMapRequest,
  AiGenerateBoardSchemaOutcome,
  AiGenerateBoardSchemaRequest,
  AppInfo,
  AppSettings,
  ApplyGeneratedBoardMapPayload,
  BatchOrganizeKnowledgeRequest,
  BatchOrganizeResult,
  BatchUpdateBoardMapLayoutPayload,
  BatchUpdateKnowledgePayload,
  BoardAiTargetKind,
  BoardDetail,
  BoardItem,
  BoardItemListResult,
  BoardMapDetail,
  BoardMapEdge,
  BoardMapNode,
  BoardMapSummary,
  BoardSummary,
  BoardTemplate,
  ClipboardBoardAiPackage,
  ClipboardBoardAiParsePayload,
  ClipboardBoardAiParseResult,
  ClipboardBoardAiPreparePayload,
  ClipboardBridgePackage,
  ClipboardBridgeParsePayload,
  ClipboardBridgePreparePayload,
  ClipboardInspection,
  ClipboardOrganizePackage,
  ClipboardOrganizeParsePayload,
  ClipboardOrganizePreparePayload,
  CreateBoardItemPayload,
  CreateBoardMapPayload,
  CreateBoardPayload,
  CreateKnowledgeItemPayload,
  CreateProjectPayload,
  CreatePromptPayload,
  CreatePromptVersionPayload,
  DataDirSubpath,
  ExportBoardPayload,
  ExportKnowledgePayload,
  ExportProjectPayload,
  ExportResult,
  FetchLinkMetadataPayload,
  FfmpegStatus,
  ImportMediaFilePayload,
  KnowledgeCategory,
  KnowledgeItem,
  KnowledgeItemKind,
  KnowledgeListResult,
  KnowledgeQuery,
  KnowledgeTag,
  LinkBoardItemKnowledgePayload,
  LinkMetadata,
  ListBoardItemsQuery,
  ListBoardsQuery,
  ListProjectsQuery,
  ListPromptsQuery,
  MediaInfo,
  OrganizeItemOutcome,
  OrganizeKnowledgeRequest,
  PatchBoardItemFieldPayload,
  PreprocessVideoPayload,
  ProjectDetail,
  ProjectSummary,
  PromptDetail,
  PromptSummary,
  ProviderConfig,
  ProviderModelListResult,
  ProviderSecretStatus,
  ProviderTestResult,
  QuickWindowMode,
  RefineReverseRequest,
  ReverseRequest,
  ReverseResult,
  RollbackPromptVersionPayload,
  SaveBoardMapPngPayload,
  SaveBoardMapPngResult,
  SaveKnowledgeToProjectPayload,
  SaveReverseToKnowledgePayload,
  SaveReverseToProjectPayload,
  ThemeMode,
  UiMode,
  UpdateBoardItemPayload,
  UpdateBoardMapPayload,
  UpdateBoardPayload,
  UpdateCheckResult,
  UpdateKnowledgeItemPayload,
  UpdateProgressStage,
  UpdateProjectPayload,
  UpdatePromptPayload,
  UpdateReadyInfo,
  UpdateSettingsPayload,
  UpsertBoardMapEdgePayload,
  UpsertBoardMapNodePayload,
  UpsertKnowledgeCategoryPayload,
  UpsertProviderPayload,
  VideoPreprocessResult,
  WindowLabel,
} from "./domain";

export type ErrorCode =
  | "VALIDATION_ERROR"
  | "NOT_FOUND"
  | "CONFLICT"
  | "DB_ERROR"
  | "STORAGE_ERROR"
  | "SECRET_STORE_ERROR"
  | "FFMPEG_UNAVAILABLE"
  | "MEDIA_PROCESSING_FAILED"
  | "MEDIA_LIMIT_EXCEEDED"
  | "PROVIDER_NOT_CONFIGURED"
  | "PROVIDER_AUTH_FAILED"
  | "PROVIDER_RATE_LIMITED"
  | "PROVIDER_TIMEOUT"
  | "PROVIDER_NETWORK_ERROR"
  | "PROVIDER_RESPONSE_INVALID"
  | "CLIPBOARD_ERROR"
  | "LINK_FETCH_FAILED"
  | "UPDATE_ERROR"
  | "UPDATE_SIGNATURE_INVALID"
  | "UPDATE_PACKAGE_INVALID"
  | "FEATURE_DISABLED"
  | "CANCELLED"
  | "INTERNAL_ERROR";

export interface IpcError {
  code: ErrorCode;
  message: string;
  details: string | null;
  retryable: boolean;
  /** Optional secret-redacted raw LLM output preserved when JSON parsing fails. */
  rawOutput?: string | null;
}

export function isIpcError(value: unknown): value is IpcError {
  if (!value || typeof value !== "object") return false;
  const candidate = value as Record<string, unknown>;
  return (
    typeof candidate.code === "string" &&
    typeof candidate.message === "string" &&
    typeof candidate.retryable === "boolean"
  );
}

// --- Command Name Constants ---

export const IPC_COMMANDS = {
  // Desktop & System
  GET_APP_INFO: "get_app_info",
  SHOW_WINDOW: "show_window",
  HIDE_WINDOW: "hide_window",
  OPEN_DATA_DIR: "open_data_dir",
  REVEAL_MEDIA_IN_EXPLORER: "reveal_media_in_explorer",
  CHECK_CLIPBOARD_MEDIA: "check_clipboard_media",
  OPEN_EXTERNAL_URL: "open_external_url",
  SET_DROPZONE_VISIBLE: "set_dropzone_visible",
  GET_DROPZONE_VISIBLE: "get_dropzone_visible",

  // Settings & Providers
  GET_SETTINGS: "get_settings",
  UPDATE_SETTINGS: "update_settings",
  LIST_PROVIDERS: "list_providers",
  UPSERT_PROVIDER: "upsert_provider",
  DELETE_PROVIDER: "delete_provider",
  SET_PROVIDER_API_KEY: "set_provider_api_key",
  CLEAR_PROVIDER_API_KEY: "clear_provider_api_key",

  // Projects
  LIST_PROJECTS: "list_projects",
  GET_PROJECT: "get_project",
  CREATE_PROJECT: "create_project",
  UPDATE_PROJECT: "update_project",
  DELETE_PROJECT: "delete_project",
  EXPORT_PROJECT: "export_project",

  // Prompts & Versions
  LIST_PROMPTS: "list_prompts",
  GET_PROMPT: "get_prompt",
  CREATE_PROMPT: "create_prompt",
  UPDATE_PROMPT: "update_prompt",
  DELETE_PROMPT: "delete_prompt",
  CREATE_PROMPT_VERSION: "create_prompt_version",
  ROLLBACK_PROMPT_VERSION: "rollback_prompt_version",
  SAVE_REVERSE_TO_PROJECT: "save_reverse_to_project",

  // Media & FFmpeg
  PROBE_FFMPEG: "probe_ffmpeg",
  IMPORT_MEDIA_FILE: "import_media_file",
  IMPORT_MEDIA_FROM_CLIPBOARD: "import_media_from_clipboard",
  PREPROCESS_VIDEO: "preprocess_video",
  INSPECT_MEDIA: "inspect_media",

  // Reverse Execution & Clipboard Bridge
  TEST_PROVIDER_CONNECTION: "test_provider_connection",
  LIST_PROVIDER_MODELS: "list_provider_models",
  RUN_REVERSE_ANALYSIS: "run_reverse_analysis",
  REFINE_REVERSE_ANALYSIS: "refine_reverse_analysis",
  CANCEL_REVERSE_ANALYSIS: "cancel_reverse_analysis",
  PREPARE_CLIPBOARD_BRIDGE_PACKAGE: "prepare_clipboard_bridge_package",
  PARSE_CLIPBOARD_BRIDGE_RESPONSE: "parse_clipboard_bridge_response",

  // Personal Knowledge Base / Inspiration Box (V1)
  LIST_KNOWLEDGE_ITEMS: "list_knowledge_items",
  GET_KNOWLEDGE_ITEM: "get_knowledge_item",
  CREATE_KNOWLEDGE_ITEM: "create_knowledge_item",
  UPDATE_KNOWLEDGE_ITEM: "update_knowledge_item",
  DELETE_KNOWLEDGE_ITEM: "delete_knowledge_item",
  BATCH_UPDATE_KNOWLEDGE_ITEMS: "batch_update_knowledge_items",
  LIST_KNOWLEDGE_CATEGORIES: "list_knowledge_categories",
  UPSERT_KNOWLEDGE_CATEGORY: "upsert_knowledge_category",
  REORDER_KNOWLEDGE_CATEGORIES: "reorder_knowledge_categories",
  DELETE_KNOWLEDGE_CATEGORY: "delete_knowledge_category",
  LIST_KNOWLEDGE_TAGS: "list_knowledge_tags",
  RENAME_KNOWLEDGE_TAG: "rename_knowledge_tag",
  MERGE_KNOWLEDGE_TAGS: "merge_knowledge_tags",
  DELETE_KNOWLEDGE_TAG: "delete_knowledge_tag",
  SAVE_REVERSE_TO_KNOWLEDGE: "save_reverse_to_knowledge",
  SAVE_KNOWLEDGE_TO_PROJECT: "save_knowledge_to_project",
  EXPORT_KNOWLEDGE: "export_knowledge",

  // Link Metadata & Manual AI Knowledge Organize (V1)
  FETCH_LINK_METADATA: "fetch_link_metadata",
  ORGANIZE_KNOWLEDGE_ITEM: "organize_knowledge_item",
  BATCH_ORGANIZE_KNOWLEDGE: "batch_organize_knowledge",
  CANCEL_KNOWLEDGE_ORGANIZE: "cancel_knowledge_organize",
  UNDO_KNOWLEDGE_ORGANIZE: "undo_knowledge_organize",
  PREPARE_CLIPBOARD_ORGANIZE_PACKAGE: "prepare_clipboard_organize_package",
  PARSE_CLIPBOARD_ORGANIZE_RESPONSE: "parse_clipboard_organize_response",

  // In-App Updater (Online + Offline Signed Package)
  CHECK_FOR_UPDATES: "check_for_updates",
  PREPARE_OFFLINE_UPDATE_PACKAGE: "prepare_offline_update_package",
  DOWNLOAD_UPDATE: "download_update",
  INSTALL_DOWNLOADED_UPDATE: "install_downloaded_update",
  CANCEL_UPDATE_DOWNLOAD: "cancel_update_download",
  SKIP_UPDATE_VERSION: "skip_update_version",

  // Custom Boards & Series Maps (V1)
  LIST_BOARD_TEMPLATES: "list_board_templates",
  LIST_BOARDS: "list_boards",
  GET_BOARD: "get_board",
  CREATE_BOARD: "create_board",
  UPDATE_BOARD: "update_board",
  DELETE_BOARD: "delete_board",
  EXPORT_BOARD: "export_board",

  LIST_BOARD_ITEMS: "list_board_items",
  GET_BOARD_ITEM: "get_board_item",
  CREATE_BOARD_ITEM: "create_board_item",
  UPDATE_BOARD_ITEM: "update_board_item",
  DELETE_BOARD_ITEM: "delete_board_item",
  PATCH_BOARD_ITEM_FIELD: "patch_board_item_field",
  LINK_BOARD_ITEM_KNOWLEDGE: "link_board_item_knowledge",

  LIST_BOARD_MAPS: "list_board_maps",
  GET_BOARD_MAP: "get_board_map",
  CREATE_BOARD_MAP: "create_board_map",
  UPDATE_BOARD_MAP: "update_board_map",
  DELETE_BOARD_MAP: "delete_board_map",
  UPSERT_BOARD_MAP_NODE: "upsert_board_map_node",
  DELETE_BOARD_MAP_NODE: "delete_board_map_node",
  BATCH_UPDATE_BOARD_MAP_LAYOUT: "batch_update_board_map_layout",
  UPSERT_BOARD_MAP_EDGE: "upsert_board_map_edge",
  DELETE_BOARD_MAP_EDGE: "delete_board_map_edge",
  SAVE_BOARD_MAP_PNG: "save_board_map_png",

  // Custom Boards AI Generation (Manual Trigger + Clipboard Bridge)
  AI_GENERATE_BOARD_SCHEMA: "ai_generate_board_schema",
  AI_GENERATE_BOARD_MAP: "ai_generate_board_map",
  CANCEL_BOARD_AI_GENERATION: "cancel_board_ai_generation",
  PREPARE_CLIPBOARD_BOARD_AI_PACKAGE: "prepare_clipboard_board_ai_package",
  PARSE_CLIPBOARD_BOARD_AI_RESPONSE: "parse_clipboard_board_ai_response",
  APPLY_GENERATED_BOARD_MAP: "apply_generated_board_map",
} as const;

export type IpcCommandName = (typeof IPC_COMMANDS)[keyof typeof IPC_COMMANDS];

// --- Event Name Constants & Payloads ---

export const IPC_EVENTS = {
  MEDIA_PROGRESS: "origicue://media-progress",
  REVERSE_PROGRESS: "origicue://reverse-progress",
  QUICK_OPEN: "origicue://quick-open",
  CLIPBOARD_DETECTED: "origicue://clipboard-detected",
  SETTINGS_CHANGED: "origicue://settings-changed",
  ORGANIZE_PROGRESS: "origicue://organize-progress",
  KNOWLEDGE_CHANGED: "origicue://knowledge-changed",
  DROPZONE_CAPTURED: "origicue://dropzone-captured",
  UPDATE_PROGRESS: "origicue://update-progress",
  BOARD_CHANGED: "origicue://board-changed",
  BOARD_AI_PROGRESS: "origicue://board-ai-progress",
} as const;

export type IpcEventName = (typeof IPC_EVENTS)[keyof typeof IPC_EVENTS];

export type MediaProgressStage =
  | "probing"
  | "extracting_cover"
  | "extracting_keyframes"
  | "stitching_contact_sheet"
  | "completed"
  | "degraded";

export interface MediaProgressEvent {
  requestId: string;
  stage: MediaProgressStage;
  progress: number;
  message: string;
  currentFrame: number | null;
  totalFrames: number | null;
}

export type ReverseProgressStage =
  | "preparing"
  | "preprocessing_media"
  | "calling_provider"
  | "parsing_output"
  | "completed"
  | "cancelled"
  | "failed";

export interface ReverseProgressEvent {
  requestId: string;
  providerId: string;
  model: string;
  stage: ReverseProgressStage;
  progress: number;
  message: string;
  partialText: string | null;
}

export type QuickOpenSource = "shortcut" | "tray" | "command";

export interface QuickOpenEvent {
  source: QuickOpenSource;
  mode: QuickWindowMode;
  clipboardHint: ClipboardInspection | null;
}

export interface ClipboardDetectedEvent {
  hasImage: boolean;
  hasMediaPath: boolean;
  hasJsonCandidate: boolean;
  previewText: string | null;
}

export interface SettingsChangedEvent {
  theme: ThemeMode;
  globalShortcut: string;
  minimizeToTrayOnClose: boolean;
  dropzoneEnabled: boolean;
  uiMode?: UiMode;
}

export type OrganizeProgressStage =
  | "preparing"
  | "calling_provider"
  | "parsing_output"
  | "saving"
  | "completed"
  | "cancelled"
  | "failed";

export interface OrganizeProgressEvent {
  requestId: string;
  itemId: string | null;
  stage: OrganizeProgressStage;
  progress: number;
  completedCount: number;
  totalCount: number;
  message: string;
}

export type KnowledgeChangeReason =
  | "created"
  | "updated"
  | "deleted"
  | "organized"
  | "undone"
  | "batch_updated"
  | "categories_changed"
  | "tags_changed";

export interface KnowledgeChangedEvent {
  reason: KnowledgeChangeReason;
  itemIds: string[];
}

export interface DropzoneCapturedEvent {
  itemId: string;
  kind: KnowledgeItemKind;
  title: string;
}

export interface UpdateProgressEvent {
  requestId: string;
  stage: UpdateProgressStage;
  progress: number;
  downloadedBytes: number;
  totalBytes: number | null;
  message: string;
}

export type BoardChangeReason =
  | "board_created"
  | "board_updated"
  | "board_deleted"
  | "item_created"
  | "item_updated"
  | "item_field_patched"
  | "item_deleted"
  | "map_created"
  | "map_updated"
  | "map_deleted"
  | "map_layout_updated"
  | "map_applied";

export interface BoardChangedEvent {
  reason: BoardChangeReason;
  boardId: string;
  itemIds: string[];
  mapId: string | null;
}

export type BoardAiProgressStage =
  | "preparing"
  | "calling_provider"
  | "parsing_output"
  | "completed"
  | "cancelled"
  | "failed";

export interface BoardAiProgressEvent {
  requestId: string;
  target: BoardAiTargetKind;
  stage: BoardAiProgressStage;
  progress: number;
  message: string;
}

export interface IpcEventMap {
  [IPC_EVENTS.MEDIA_PROGRESS]: MediaProgressEvent;
  [IPC_EVENTS.REVERSE_PROGRESS]: ReverseProgressEvent;
  [IPC_EVENTS.QUICK_OPEN]: QuickOpenEvent;
  [IPC_EVENTS.CLIPBOARD_DETECTED]: ClipboardDetectedEvent;
  [IPC_EVENTS.SETTINGS_CHANGED]: SettingsChangedEvent;
  [IPC_EVENTS.ORGANIZE_PROGRESS]: OrganizeProgressEvent;
  [IPC_EVENTS.KNOWLEDGE_CHANGED]: KnowledgeChangedEvent;
  [IPC_EVENTS.DROPZONE_CAPTURED]: DropzoneCapturedEvent;
  [IPC_EVENTS.UPDATE_PROGRESS]: UpdateProgressEvent;
  [IPC_EVENTS.BOARD_CHANGED]: BoardChangedEvent;
  [IPC_EVENTS.BOARD_AI_PROGRESS]: BoardAiProgressEvent;
}

// --- Typed Command Args & Return Map ---

export interface IpcCommandMap {
  [IPC_COMMANDS.GET_APP_INFO]: {
    args: undefined;
    result: AppInfo;
  };
  [IPC_COMMANDS.SHOW_WINDOW]: {
    args: { label: WindowLabel; focus?: boolean; mode?: QuickWindowMode };
    result: void;
  };
  [IPC_COMMANDS.HIDE_WINDOW]: {
    args: { label: WindowLabel };
    result: void;
  };
  [IPC_COMMANDS.OPEN_DATA_DIR]: {
    args: { subpath?: DataDirSubpath };
    result: void;
  };
  [IPC_COMMANDS.REVEAL_MEDIA_IN_EXPLORER]: {
    args: { mediaPath: string };
    result: void;
  };
  [IPC_COMMANDS.CHECK_CLIPBOARD_MEDIA]: {
    args: undefined;
    result: ClipboardInspection;
  };
  [IPC_COMMANDS.OPEN_EXTERNAL_URL]: {
    args: { url: string };
    result: void;
  };
  [IPC_COMMANDS.SET_DROPZONE_VISIBLE]: {
    args: { visible: boolean };
    result: boolean;
  };
  [IPC_COMMANDS.GET_DROPZONE_VISIBLE]: {
    args: undefined;
    result: boolean;
  };

  [IPC_COMMANDS.GET_SETTINGS]: {
    args: undefined;
    result: AppSettings;
  };
  [IPC_COMMANDS.UPDATE_SETTINGS]: {
    args: { payload: UpdateSettingsPayload };
    result: AppSettings;
  };
  [IPC_COMMANDS.LIST_PROVIDERS]: {
    args: undefined;
    result: ProviderConfig[];
  };
  [IPC_COMMANDS.UPSERT_PROVIDER]: {
    args: { payload: UpsertProviderPayload };
    result: ProviderConfig;
  };
  [IPC_COMMANDS.DELETE_PROVIDER]: {
    args: { providerId: string };
    result: void;
  };
  [IPC_COMMANDS.SET_PROVIDER_API_KEY]: {
    args: { providerId: string; apiKey: string };
    result: ProviderSecretStatus;
  };
  [IPC_COMMANDS.CLEAR_PROVIDER_API_KEY]: {
    args: { providerId: string };
    result: ProviderSecretStatus;
  };

  [IPC_COMMANDS.LIST_PROJECTS]: {
    args: { query?: ListProjectsQuery };
    result: ProjectSummary[];
  };
  [IPC_COMMANDS.GET_PROJECT]: {
    args: { idOrSlug: string };
    result: ProjectDetail;
  };
  [IPC_COMMANDS.CREATE_PROJECT]: {
    args: { payload: CreateProjectPayload };
    result: ProjectDetail;
  };
  [IPC_COMMANDS.UPDATE_PROJECT]: {
    args: { id: string; payload: UpdateProjectPayload };
    result: ProjectDetail;
  };
  [IPC_COMMANDS.DELETE_PROJECT]: {
    args: { id: string };
    result: void;
  };
  [IPC_COMMANDS.EXPORT_PROJECT]: {
    args: { payload: ExportProjectPayload };
    result: ExportResult;
  };

  [IPC_COMMANDS.LIST_PROMPTS]: {
    args: { query: ListPromptsQuery };
    result: PromptSummary[];
  };
  [IPC_COMMANDS.GET_PROMPT]: {
    args: { id: string };
    result: PromptDetail;
  };
  [IPC_COMMANDS.CREATE_PROMPT]: {
    args: { payload: CreatePromptPayload };
    result: PromptDetail;
  };
  [IPC_COMMANDS.UPDATE_PROMPT]: {
    args: { id: string; payload: UpdatePromptPayload };
    result: PromptDetail;
  };
  [IPC_COMMANDS.DELETE_PROMPT]: {
    args: { id: string };
    result: void;
  };
  [IPC_COMMANDS.CREATE_PROMPT_VERSION]: {
    args: { promptId: string; payload: CreatePromptVersionPayload };
    result: PromptDetail;
  };
  [IPC_COMMANDS.ROLLBACK_PROMPT_VERSION]: {
    args: { promptId: string; payload: RollbackPromptVersionPayload };
    result: PromptDetail;
  };
  [IPC_COMMANDS.SAVE_REVERSE_TO_PROJECT]: {
    args: { payload: SaveReverseToProjectPayload };
    result: PromptDetail;
  };

  [IPC_COMMANDS.PROBE_FFMPEG]: {
    args: { forceRefresh?: boolean };
    result: FfmpegStatus;
  };
  [IPC_COMMANDS.IMPORT_MEDIA_FILE]: {
    args: { payload: ImportMediaFilePayload };
    result: MediaInfo;
  };
  [IPC_COMMANDS.IMPORT_MEDIA_FROM_CLIPBOARD]: {
    args: undefined;
    result: MediaInfo;
  };
  [IPC_COMMANDS.PREPROCESS_VIDEO]: {
    args: { payload: PreprocessVideoPayload };
    result: VideoPreprocessResult;
  };
  [IPC_COMMANDS.INSPECT_MEDIA]: {
    args: { mediaPath: string };
    result: MediaInfo;
  };

  [IPC_COMMANDS.TEST_PROVIDER_CONNECTION]: {
    args: { providerId: string; modelOverride?: string };
    result: ProviderTestResult;
  };
  [IPC_COMMANDS.LIST_PROVIDER_MODELS]: {
    args: { providerId: string };
    result: ProviderModelListResult;
  };
  [IPC_COMMANDS.RUN_REVERSE_ANALYSIS]: {
    args: { payload: ReverseRequest };
    result: ReverseResult;
  };
  [IPC_COMMANDS.REFINE_REVERSE_ANALYSIS]: {
    args: { payload: RefineReverseRequest };
    result: ReverseResult;
  };
  [IPC_COMMANDS.CANCEL_REVERSE_ANALYSIS]: {
    args: { requestId: string };
    result: boolean;
  };
  [IPC_COMMANDS.PREPARE_CLIPBOARD_BRIDGE_PACKAGE]: {
    args: { payload: ClipboardBridgePreparePayload };
    result: ClipboardBridgePackage;
  };
  [IPC_COMMANDS.PARSE_CLIPBOARD_BRIDGE_RESPONSE]: {
    args: { payload: ClipboardBridgeParsePayload };
    result: ReverseResult;
  };

  // Knowledge Base / Inspiration Box
  [IPC_COMMANDS.LIST_KNOWLEDGE_ITEMS]: {
    args: { query?: KnowledgeQuery };
    result: KnowledgeListResult;
  };
  [IPC_COMMANDS.GET_KNOWLEDGE_ITEM]: {
    args: { id: string };
    result: KnowledgeItem;
  };
  [IPC_COMMANDS.CREATE_KNOWLEDGE_ITEM]: {
    args: { payload: CreateKnowledgeItemPayload };
    result: KnowledgeItem;
  };
  [IPC_COMMANDS.UPDATE_KNOWLEDGE_ITEM]: {
    args: { id: string; payload: UpdateKnowledgeItemPayload };
    result: KnowledgeItem;
  };
  [IPC_COMMANDS.DELETE_KNOWLEDGE_ITEM]: {
    args: { id: string };
    result: void;
  };
  [IPC_COMMANDS.BATCH_UPDATE_KNOWLEDGE_ITEMS]: {
    args: { payload: BatchUpdateKnowledgePayload };
    result: number;
  };
  [IPC_COMMANDS.LIST_KNOWLEDGE_CATEGORIES]: {
    args: undefined;
    result: KnowledgeCategory[];
  };
  [IPC_COMMANDS.UPSERT_KNOWLEDGE_CATEGORY]: {
    args: { payload: UpsertKnowledgeCategoryPayload };
    result: KnowledgeCategory;
  };
  [IPC_COMMANDS.REORDER_KNOWLEDGE_CATEGORIES]: {
    args: { categoryIds: string[] };
    result: KnowledgeCategory[];
  };
  [IPC_COMMANDS.DELETE_KNOWLEDGE_CATEGORY]: {
    args: { id: string };
    result: void;
  };
  [IPC_COMMANDS.LIST_KNOWLEDGE_TAGS]: {
    args: { q?: string };
    result: KnowledgeTag[];
  };
  [IPC_COMMANDS.RENAME_KNOWLEDGE_TAG]: {
    args: { id: string; newName: string };
    result: KnowledgeTag;
  };
  [IPC_COMMANDS.MERGE_KNOWLEDGE_TAGS]: {
    args: { sourceTagId: string; targetTagId: string };
    result: KnowledgeTag;
  };
  [IPC_COMMANDS.DELETE_KNOWLEDGE_TAG]: {
    args: { id: string };
    result: void;
  };
  [IPC_COMMANDS.SAVE_REVERSE_TO_KNOWLEDGE]: {
    args: { payload: SaveReverseToKnowledgePayload };
    result: KnowledgeItem;
  };
  [IPC_COMMANDS.SAVE_KNOWLEDGE_TO_PROJECT]: {
    args: { payload: SaveKnowledgeToProjectPayload };
    result: PromptDetail;
  };
  [IPC_COMMANDS.EXPORT_KNOWLEDGE]: {
    args: { payload: ExportKnowledgePayload };
    result: ExportResult;
  };

  // Link Metadata & Manual AI Knowledge Organize
  [IPC_COMMANDS.FETCH_LINK_METADATA]: {
    args: { payload: FetchLinkMetadataPayload };
    result: LinkMetadata;
  };
  [IPC_COMMANDS.ORGANIZE_KNOWLEDGE_ITEM]: {
    args: { payload: OrganizeKnowledgeRequest };
    result: OrganizeItemOutcome;
  };
  [IPC_COMMANDS.BATCH_ORGANIZE_KNOWLEDGE]: {
    args: { payload: BatchOrganizeKnowledgeRequest };
    result: BatchOrganizeResult;
  };
  [IPC_COMMANDS.CANCEL_KNOWLEDGE_ORGANIZE]: {
    args: { requestId: string };
    result: boolean;
  };
  [IPC_COMMANDS.UNDO_KNOWLEDGE_ORGANIZE]: {
    args: { itemId: string };
    result: KnowledgeItem;
  };
  [IPC_COMMANDS.PREPARE_CLIPBOARD_ORGANIZE_PACKAGE]: {
    args: { payload: ClipboardOrganizePreparePayload };
    result: ClipboardOrganizePackage;
  };
  [IPC_COMMANDS.PARSE_CLIPBOARD_ORGANIZE_RESPONSE]: {
    args: { payload: ClipboardOrganizeParsePayload };
    result: OrganizeItemOutcome;
  };

  // In-App Updater
  [IPC_COMMANDS.CHECK_FOR_UPDATES]: {
    args: { endpointOverride?: string; includeSkipped?: boolean };
    result: UpdateCheckResult;
  };
  [IPC_COMMANDS.PREPARE_OFFLINE_UPDATE_PACKAGE]: {
    args: { zipPath: string };
    result: UpdateCheckResult;
  };
  [IPC_COMMANDS.DOWNLOAD_UPDATE]: {
    args: { requestId?: string };
    result: UpdateReadyInfo;
  };
  [IPC_COMMANDS.INSTALL_DOWNLOADED_UPDATE]: {
    args: undefined;
    result: void;
  };
  [IPC_COMMANDS.CANCEL_UPDATE_DOWNLOAD]: {
    args: { requestId?: string };
    result: boolean;
  };
  [IPC_COMMANDS.SKIP_UPDATE_VERSION]: {
    args: { version?: string | null };
    result: AppSettings;
  };

  // Custom Boards & Series Maps
  [IPC_COMMANDS.LIST_BOARD_TEMPLATES]: {
    args: undefined;
    result: BoardTemplate[];
  };
  [IPC_COMMANDS.LIST_BOARDS]: {
    args: { query?: ListBoardsQuery };
    result: BoardSummary[];
  };
  [IPC_COMMANDS.GET_BOARD]: {
    args: { id: string };
    result: BoardDetail;
  };
  [IPC_COMMANDS.CREATE_BOARD]: {
    args: { payload: CreateBoardPayload };
    result: BoardDetail;
  };
  [IPC_COMMANDS.UPDATE_BOARD]: {
    args: { id: string; payload: UpdateBoardPayload };
    result: BoardDetail;
  };
  [IPC_COMMANDS.DELETE_BOARD]: {
    args: { id: string };
    result: void;
  };
  [IPC_COMMANDS.EXPORT_BOARD]: {
    args: { payload: ExportBoardPayload };
    result: ExportResult;
  };

  [IPC_COMMANDS.LIST_BOARD_ITEMS]: {
    args: { query: ListBoardItemsQuery };
    result: BoardItemListResult;
  };
  [IPC_COMMANDS.GET_BOARD_ITEM]: {
    args: { id: string };
    result: BoardItem;
  };
  [IPC_COMMANDS.CREATE_BOARD_ITEM]: {
    args: { payload: CreateBoardItemPayload };
    result: BoardItem;
  };
  [IPC_COMMANDS.UPDATE_BOARD_ITEM]: {
    args: { id: string; payload: UpdateBoardItemPayload };
    result: BoardItem;
  };
  [IPC_COMMANDS.DELETE_BOARD_ITEM]: {
    args: { id: string };
    result: void;
  };
  [IPC_COMMANDS.PATCH_BOARD_ITEM_FIELD]: {
    args: { payload: PatchBoardItemFieldPayload };
    result: BoardItem;
  };
  [IPC_COMMANDS.LINK_BOARD_ITEM_KNOWLEDGE]: {
    args: { payload: LinkBoardItemKnowledgePayload };
    result: BoardItem;
  };

  [IPC_COMMANDS.LIST_BOARD_MAPS]: {
    args: { boardId: string };
    result: BoardMapSummary[];
  };
  [IPC_COMMANDS.GET_BOARD_MAP]: {
    args: { mapId: string };
    result: BoardMapDetail;
  };
  [IPC_COMMANDS.CREATE_BOARD_MAP]: {
    args: { payload: CreateBoardMapPayload };
    result: BoardMapDetail;
  };
  [IPC_COMMANDS.UPDATE_BOARD_MAP]: {
    args: { mapId: string; payload: UpdateBoardMapPayload };
    result: BoardMapDetail;
  };
  [IPC_COMMANDS.DELETE_BOARD_MAP]: {
    args: { mapId: string };
    result: void;
  };
  [IPC_COMMANDS.UPSERT_BOARD_MAP_NODE]: {
    args: { payload: UpsertBoardMapNodePayload };
    result: BoardMapNode;
  };
  [IPC_COMMANDS.DELETE_BOARD_MAP_NODE]: {
    args: { nodeId: string };
    result: void;
  };
  [IPC_COMMANDS.BATCH_UPDATE_BOARD_MAP_LAYOUT]: {
    args: { payload: BatchUpdateBoardMapLayoutPayload };
    result: BoardMapDetail;
  };
  [IPC_COMMANDS.UPSERT_BOARD_MAP_EDGE]: {
    args: { payload: UpsertBoardMapEdgePayload };
    result: BoardMapEdge;
  };
  [IPC_COMMANDS.DELETE_BOARD_MAP_EDGE]: {
    args: { edgeId: string };
    result: void;
  };
  [IPC_COMMANDS.SAVE_BOARD_MAP_PNG]: {
    args: { payload: SaveBoardMapPngPayload };
    result: SaveBoardMapPngResult;
  };

  // Custom Boards AI Generation
  [IPC_COMMANDS.AI_GENERATE_BOARD_SCHEMA]: {
    args: { payload: AiGenerateBoardSchemaRequest };
    result: AiGenerateBoardSchemaOutcome;
  };
  [IPC_COMMANDS.AI_GENERATE_BOARD_MAP]: {
    args: { payload: AiGenerateBoardMapRequest };
    result: AiGenerateBoardMapOutcome;
  };
  [IPC_COMMANDS.CANCEL_BOARD_AI_GENERATION]: {
    args: { requestId: string };
    result: boolean;
  };
  [IPC_COMMANDS.PREPARE_CLIPBOARD_BOARD_AI_PACKAGE]: {
    args: { payload: ClipboardBoardAiPreparePayload };
    result: ClipboardBoardAiPackage;
  };
  [IPC_COMMANDS.PARSE_CLIPBOARD_BOARD_AI_RESPONSE]: {
    args: { payload: ClipboardBoardAiParsePayload };
    result: ClipboardBoardAiParseResult;
  };
  [IPC_COMMANDS.APPLY_GENERATED_BOARD_MAP]: {
    args: { payload: ApplyGeneratedBoardMapPayload };
    result: BoardMapDetail;
  };
}

/**
 * Type-safe invoke signature implemented by frontend's IPC transport layer (`src/lib/ipc.ts`).
 */
export type InvokeCommandFn = <K extends IpcCommandName>(
  command: K,
  ...args: IpcCommandMap[K]["args"] extends undefined
    ? []
    : [args: IpcCommandMap[K]["args"]]
) => Promise<IpcCommandMap[K]["result"]>;
