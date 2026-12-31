import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  DEFAULT_ERROR_MESSAGES,
  IPC_COMMANDS,
  isIpcError,
  type AiGenerateBoardMapRequest,
  type AiGenerateBoardSchemaRequest,
  type ApplyGeneratedBoardMapPayload,
  type BatchOrganizeKnowledgeRequest,
  type BatchUpdateBoardMapLayoutPayload,
  type BatchUpdateKnowledgePayload,
  type ClipboardBoardAiParsePayload,
  type ClipboardBoardAiPreparePayload,
  type ClipboardBridgeParsePayload,
  type ClipboardBridgePreparePayload,
  type ClipboardOrganizeParsePayload,
  type ClipboardOrganizePreparePayload,
  type CreateBoardItemPayload,
  type CreateBoardMapPayload,
  type CreateBoardPayload,
  type CreateKnowledgeItemPayload,
  type CreateProjectPayload,
  type CreatePromptPayload,
  type CreatePromptVersionPayload,
  type DataDirSubpath,
  type ExportBoardPayload,
  type ExportKnowledgePayload,
  type ExportProjectPayload,
  type FetchLinkMetadataPayload,
  type ImportMediaFilePayload,
  type InvokeCommandFn,
  type IpcCommandMap,
  type IpcCommandName,
  type IpcError,
  type IpcEventMap,
  type IpcEventName,
  type KnowledgeQuery,
  type LinkBoardItemKnowledgePayload,
  type ListBoardItemsQuery,
  type ListBoardsQuery,
  type ListProjectsQuery,
  type ListPromptsQuery,
  type OrganizeKnowledgeRequest,
  type PatchBoardItemFieldPayload,
  type PreprocessVideoPayload,
  type QuickWindowMode,
  type RefineReverseRequest,
  type ReverseRequest,
  type RollbackPromptVersionPayload,
  type SaveBoardMapPngPayload,
  type SaveKnowledgeToProjectPayload,
  type SaveReverseToKnowledgePayload,
  type SaveReverseToProjectPayload,
  type UpdateBoardItemPayload,
  type UpdateBoardMapPayload,
  type UpdateBoardPayload,
  type UpdateKnowledgeItemPayload,
  type UpdateProjectPayload,
  type UpdatePromptPayload,
  type UpdateSettingsPayload,
  type UpsertBoardMapEdgePayload,
  type UpsertBoardMapNodePayload,
  type UpsertKnowledgeCategoryPayload,
  type UpsertProviderPayload,
  type WindowLabel,
} from "@/types";

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
    __TAURI__?: unknown;
  }
}

/**
 * Detects whether the app is running inside a Tauri v2 WebView.
 * Returns false in plain browser preview or Vitest jsdom environments.
 */
export function isTauriRuntime(): boolean {
  if (typeof window === "undefined") return false;
  return Boolean(window.__TAURI_INTERNALS__ || window.__TAURI__);
}

/**
 * Safely converts an absolute local file path returned by Rust into a Tauri asset URL.
 * Falls back cleanly in browser/test environments.
 */
export function toAssetSrc(
  absolutePath: string | null | undefined
): string | undefined {
  if (!absolutePath) return undefined;
  if (
    absolutePath.startsWith("http://") ||
    absolutePath.startsWith("https://") ||
    absolutePath.startsWith("data:") ||
    absolutePath.startsWith("blob:") ||
    absolutePath.startsWith("asset://") ||
    absolutePath.startsWith("tauri://")
  ) {
    return absolutePath;
  }

  if (!isTauriRuntime()) {
    return absolutePath;
  }

  try {
    return convertFileSrc(absolutePath);
  } catch {
    return absolutePath;
  }
}

/**
 * Starts native frameless window dragging (e.g. for the floating Dropzone window).
 * Safely no-ops outside Tauri runtime.
 */
export async function startWindowDragging(): Promise<void> {
  if (!isTauriRuntime()) return;
  try {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().startDragging();
  } catch {
    // Ignore outside Tauri or when window drag cannot initiate
  }
}

/**
 * Normalizes any unknown error thrown by Tauri `invoke` into a structured `IpcError`.
 */
export function normalizeIpcError(err: unknown): IpcError {
  if (isIpcError(err)) {
    return err;
  }

  if (typeof err === "string") {
    try {
      const parsed: unknown = JSON.parse(err);
      if (isIpcError(parsed)) {
        return parsed;
      }
    } catch {
      // Treat as raw error string
    }
    return {
      code: "INTERNAL_ERROR",
      message: err || DEFAULT_ERROR_MESSAGES.INTERNAL_ERROR,
      details: null,
      retryable: false,
    };
  }

  if (err instanceof Error) {
    return {
      code: "INTERNAL_ERROR",
      message: err.message || DEFAULT_ERROR_MESSAGES.INTERNAL_ERROR,
      details: null,
      retryable: false,
    };
  }

  return {
    code: "INTERNAL_ERROR",
    message: DEFAULT_ERROR_MESSAGES.INTERNAL_ERROR,
    details: null,
    retryable: false,
  };
}

export function formatIpcError(err: unknown): string {
  const normalized = normalizeIpcError(err);
  return normalized.message || DEFAULT_ERROR_MESSAGES[normalized.code];
}

/**
 * Strongly-typed Tauri v2 command invoker aligned with `IpcCommandMap`.
 */
export const invokeCommand: InvokeCommandFn = async <K extends IpcCommandName>(
  command: K,
  ...args: IpcCommandMap[K]["args"] extends undefined
    ? []
    : [args: IpcCommandMap[K]["args"]]
): Promise<IpcCommandMap[K]["result"]> => {
  try {
    const payload = args[0] as Record<string, unknown> | undefined;
    return await invoke<IpcCommandMap[K]["result"]>(command, payload);
  } catch (err) {
    throw normalizeIpcError(err);
  }
};

/**
 * Strongly-typed Tauri v2 event listener with safe no-op fallback outside Tauri runtime.
 */
export async function listenEvent<E extends IpcEventName>(
  eventName: E,
  handler: (payload: IpcEventMap[E]) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }

  try {
    return await listen<IpcEventMap[E]>(eventName, (event) => {
      handler(event.payload);
    });
  } catch {
    return () => {};
  }
}

/**
 * Listens for native Tauri drag-and-drop file path events (`tauri://drag-drop`).
 */
export async function listenFileDrop(
  handler: (paths: string[]) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }

  try {
    return await listen<{ paths?: string[] }>("tauri://drag-drop", (event) => {
      const paths = event.payload?.paths;
      if (Array.isArray(paths) && paths.length > 0) {
        handler(paths);
      }
    });
  } catch {
    return () => {};
  }
}

/**
 * Opens native file dialog to pick an image or video file.
 */
export async function pickMediaFilePath(options: {
  allowVideo: boolean;
}): Promise<string | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  const { open } = await import("@tauri-apps/plugin-dialog");
  const filters = options.allowVideo
    ? [
        {
          name: "图片与视频素材",
          extensions: ["jpg", "jpeg", "png", "webp", "mp4", "mov", "webm"],
        },
        {
          name: "图片",
          extensions: ["jpg", "jpeg", "png", "webp"],
        },
        {
          name: "视频",
          extensions: ["mp4", "mov", "webm"],
        },
      ]
    : [
        {
          name: "图片素材",
          extensions: ["jpg", "jpeg", "png", "webp"],
        },
      ];

  const selected = await open({
    multiple: false,
    directory: false,
    title: options.allowVideo ? "选择图片或视频素材" : "选择图片素材",
    filters,
  });

  if (typeof selected === "string" && selected.trim().length > 0) {
    return selected;
  }
  return null;
}

/**
 * Opens native file dialog to pick a custom ffmpeg.exe path.
 */
export async function pickFfmpegExecutablePath(): Promise<string | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  const { open } = await import("@tauri-apps/plugin-dialog");
  const selected = await open({
    multiple: false,
    directory: false,
    title: "选择 FFmpeg 可执行文件",
    filters: [{ name: "可执行文件", extensions: ["exe"] }],
  });
  return typeof selected === "string" && selected.trim().length > 0
    ? selected
    : null;
}

/**
 * Opens native save file dialog for exporting a project or knowledge base as Markdown or JSON.
 */
export async function pickExportSavePath(
  defaultFilename: string,
  format: "markdown" | "json"
): Promise<string | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  const { save } = await import("@tauri-apps/plugin-dialog");
  const selected = await save({
    title: format === "markdown" ? "导出为 Markdown 文档" : "导出为 JSON 资产包",
    defaultPath: defaultFilename,
    filters:
      format === "markdown"
        ? [{ name: "Markdown 文档", extensions: ["md"] }]
        : [{ name: "JSON 文件", extensions: ["json"] }],
  });
  return typeof selected === "string" && selected.trim().length > 0
    ? selected
    : null;
}

/**
 * Opens native file dialog to pick an offline signed update package (.zip).
 */
export async function pickUpdatePackageZipPath(): Promise<string | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  const { open } = await import("@tauri-apps/plugin-dialog");
  const selected = await open({
    multiple: false,
    directory: false,
    title: "选择离线签名更新包 (.zip)",
    filters: [{ name: "签名更新包 (.zip)", extensions: ["zip"] }],
  });
  return typeof selected === "string" && selected.trim().length > 0
    ? selected
    : null;
}

/**
 * Opens native save file dialog for exporting a series map canvas as PNG.
 */
export async function pickBoardMapPngSavePath(
  defaultFilename: string
): Promise<string | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  const { save } = await import("@tauri-apps/plugin-dialog");
  const selected = await save({
    title: "导出系列导图为 PNG 图片",
    defaultPath: defaultFilename.endsWith(".png")
      ? defaultFilename
      : `${defaultFilename}.png`,
    filters: [{ name: "PNG 图片", extensions: ["png"] }],
  });
  return typeof selected === "string" && selected.trim().length > 0
    ? selected
    : null;
}

/**
 * Domain-organized typed IPC client covering all 103 Tauri commands.
 */
export const ipc = {
  // Desktop & System (9)
  getAppInfo: () => invokeCommand(IPC_COMMANDS.GET_APP_INFO),
  showWindow: (label: WindowLabel, focus = true, mode?: QuickWindowMode) =>
    invokeCommand(IPC_COMMANDS.SHOW_WINDOW, { label, focus, mode }),
  hideWindow: (label: WindowLabel) =>
    invokeCommand(IPC_COMMANDS.HIDE_WINDOW, { label }),
  openDataDir: (subpath?: DataDirSubpath) =>
    invokeCommand(IPC_COMMANDS.OPEN_DATA_DIR, { subpath }),
  revealMediaInExplorer: (mediaPath: string) =>
    invokeCommand(IPC_COMMANDS.REVEAL_MEDIA_IN_EXPLORER, { mediaPath }),
  checkClipboardMedia: () => invokeCommand(IPC_COMMANDS.CHECK_CLIPBOARD_MEDIA),
  openExternalUrl: (url: string) =>
    invokeCommand(IPC_COMMANDS.OPEN_EXTERNAL_URL, { url }),
  setDropzoneVisible: (visible: boolean) =>
    invokeCommand(IPC_COMMANDS.SET_DROPZONE_VISIBLE, { visible }),
  getDropzoneVisible: () => invokeCommand(IPC_COMMANDS.GET_DROPZONE_VISIBLE),

  // Settings & Providers (7)
  getSettings: () => invokeCommand(IPC_COMMANDS.GET_SETTINGS),
  updateSettings: (payload: UpdateSettingsPayload) =>
    invokeCommand(IPC_COMMANDS.UPDATE_SETTINGS, { payload }),
  listProviders: () => invokeCommand(IPC_COMMANDS.LIST_PROVIDERS),
  upsertProvider: (payload: UpsertProviderPayload) =>
    invokeCommand(IPC_COMMANDS.UPSERT_PROVIDER, { payload }),
  deleteProvider: (providerId: string) =>
    invokeCommand(IPC_COMMANDS.DELETE_PROVIDER, { providerId }),
  setProviderApiKey: (providerId: string, apiKey: string) =>
    invokeCommand(IPC_COMMANDS.SET_PROVIDER_API_KEY, { providerId, apiKey }),
  clearProviderApiKey: (providerId: string) =>
    invokeCommand(IPC_COMMANDS.CLEAR_PROVIDER_API_KEY, { providerId }),

  // Projects (6)
  listProjects: (query?: ListProjectsQuery) =>
    invokeCommand(IPC_COMMANDS.LIST_PROJECTS, { query }),
  getProject: (idOrSlug: string) =>
    invokeCommand(IPC_COMMANDS.GET_PROJECT, { idOrSlug }),
  createProject: (payload: CreateProjectPayload) =>
    invokeCommand(IPC_COMMANDS.CREATE_PROJECT, { payload }),
  updateProject: (id: string, payload: UpdateProjectPayload) =>
    invokeCommand(IPC_COMMANDS.UPDATE_PROJECT, { id, payload }),
  deleteProject: (id: string) =>
    invokeCommand(IPC_COMMANDS.DELETE_PROJECT, { id }),
  exportProject: (payload: ExportProjectPayload) =>
    invokeCommand(IPC_COMMANDS.EXPORT_PROJECT, { payload }),

  // Prompts & Versions (8)
  listPrompts: (query: ListPromptsQuery) =>
    invokeCommand(IPC_COMMANDS.LIST_PROMPTS, { query }),
  getPrompt: (id: string) => invokeCommand(IPC_COMMANDS.GET_PROMPT, { id }),
  createPrompt: (payload: CreatePromptPayload) =>
    invokeCommand(IPC_COMMANDS.CREATE_PROMPT, { payload }),
  updatePrompt: (id: string, payload: UpdatePromptPayload) =>
    invokeCommand(IPC_COMMANDS.UPDATE_PROMPT, { id, payload }),
  deletePrompt: (id: string) =>
    invokeCommand(IPC_COMMANDS.DELETE_PROMPT, { id }),
  createPromptVersion: (promptId: string, payload: CreatePromptVersionPayload) =>
    invokeCommand(IPC_COMMANDS.CREATE_PROMPT_VERSION, { promptId, payload }),
  rollbackPromptVersion: (
    promptId: string,
    payload: RollbackPromptVersionPayload
  ) =>
    invokeCommand(IPC_COMMANDS.ROLLBACK_PROMPT_VERSION, { promptId, payload }),
  saveReverseToProject: (payload: SaveReverseToProjectPayload) =>
    invokeCommand(IPC_COMMANDS.SAVE_REVERSE_TO_PROJECT, { payload }),

  // Media & FFmpeg (5)
  probeFfmpeg: (forceRefresh = false) =>
    invokeCommand(IPC_COMMANDS.PROBE_FFMPEG, { forceRefresh }),
  importMediaFile: (payload: ImportMediaFilePayload) =>
    invokeCommand(IPC_COMMANDS.IMPORT_MEDIA_FILE, { payload }),
  importMediaFromClipboard: () =>
    invokeCommand(IPC_COMMANDS.IMPORT_MEDIA_FROM_CLIPBOARD),
  preprocessVideo: (payload: PreprocessVideoPayload) =>
    invokeCommand(IPC_COMMANDS.PREPROCESS_VIDEO, { payload }),
  inspectMedia: (mediaPath: string) =>
    invokeCommand(IPC_COMMANDS.INSPECT_MEDIA, { mediaPath }),

  // Reverse & Clipboard Bridge (7)
  testProviderConnection: (providerId: string, modelOverride?: string) =>
    invokeCommand(IPC_COMMANDS.TEST_PROVIDER_CONNECTION, {
      providerId,
      modelOverride,
    }),
  listProviderModels: (providerId: string) =>
    invokeCommand(IPC_COMMANDS.LIST_PROVIDER_MODELS, { providerId }),
  runReverseAnalysis: (payload: ReverseRequest) =>
    invokeCommand(IPC_COMMANDS.RUN_REVERSE_ANALYSIS, { payload }),
  refineReverseAnalysis: (payload: RefineReverseRequest) =>
    invokeCommand(IPC_COMMANDS.REFINE_REVERSE_ANALYSIS, { payload }),
  cancelReverseAnalysis: (requestId: string) =>
    invokeCommand(IPC_COMMANDS.CANCEL_REVERSE_ANALYSIS, { requestId }),
  prepareClipboardBridgePackage: (payload: ClipboardBridgePreparePayload) =>
    invokeCommand(IPC_COMMANDS.PREPARE_CLIPBOARD_BRIDGE_PACKAGE, { payload }),
  parseClipboardBridgeResponse: (payload: ClipboardBridgeParsePayload) =>
    invokeCommand(IPC_COMMANDS.PARSE_CLIPBOARD_BRIDGE_RESPONSE, { payload }),

  // Personal Knowledge Base / Inspiration Box (17)
  listKnowledgeItems: (query?: KnowledgeQuery) =>
    invokeCommand(IPC_COMMANDS.LIST_KNOWLEDGE_ITEMS, { query }),
  getKnowledgeItem: (id: string) =>
    invokeCommand(IPC_COMMANDS.GET_KNOWLEDGE_ITEM, { id }),
  createKnowledgeItem: (payload: CreateKnowledgeItemPayload) =>
    invokeCommand(IPC_COMMANDS.CREATE_KNOWLEDGE_ITEM, { payload }),
  updateKnowledgeItem: (id: string, payload: UpdateKnowledgeItemPayload) =>
    invokeCommand(IPC_COMMANDS.UPDATE_KNOWLEDGE_ITEM, { id, payload }),
  deleteKnowledgeItem: (id: string) =>
    invokeCommand(IPC_COMMANDS.DELETE_KNOWLEDGE_ITEM, { id }),
  batchUpdateKnowledgeItems: (payload: BatchUpdateKnowledgePayload) =>
    invokeCommand(IPC_COMMANDS.BATCH_UPDATE_KNOWLEDGE_ITEMS, { payload }),
  listKnowledgeCategories: () =>
    invokeCommand(IPC_COMMANDS.LIST_KNOWLEDGE_CATEGORIES),
  upsertKnowledgeCategory: (payload: UpsertKnowledgeCategoryPayload) =>
    invokeCommand(IPC_COMMANDS.UPSERT_KNOWLEDGE_CATEGORY, { payload }),
  reorderKnowledgeCategories: (categoryIds: string[]) =>
    invokeCommand(IPC_COMMANDS.REORDER_KNOWLEDGE_CATEGORIES, { categoryIds }),
  deleteKnowledgeCategory: (id: string) =>
    invokeCommand(IPC_COMMANDS.DELETE_KNOWLEDGE_CATEGORY, { id }),
  listKnowledgeTags: (q?: string) =>
    invokeCommand(IPC_COMMANDS.LIST_KNOWLEDGE_TAGS, { q }),
  renameKnowledgeTag: (id: string, newName: string) =>
    invokeCommand(IPC_COMMANDS.RENAME_KNOWLEDGE_TAG, { id, newName }),
  mergeKnowledgeTags: (sourceTagId: string, targetTagId: string) =>
    invokeCommand(IPC_COMMANDS.MERGE_KNOWLEDGE_TAGS, {
      sourceTagId,
      targetTagId,
    }),
  deleteKnowledgeTag: (id: string) =>
    invokeCommand(IPC_COMMANDS.DELETE_KNOWLEDGE_TAG, { id }),
  saveReverseToKnowledge: (payload: SaveReverseToKnowledgePayload) =>
    invokeCommand(IPC_COMMANDS.SAVE_REVERSE_TO_KNOWLEDGE, { payload }),
  saveKnowledgeToProject: (payload: SaveKnowledgeToProjectPayload) =>
    invokeCommand(IPC_COMMANDS.SAVE_KNOWLEDGE_TO_PROJECT, { payload }),
  exportKnowledge: (payload: ExportKnowledgePayload) =>
    invokeCommand(IPC_COMMANDS.EXPORT_KNOWLEDGE, { payload }),

  // Link Metadata & Manual AI Knowledge Organize (7)
  fetchLinkMetadata: (payload: FetchLinkMetadataPayload) =>
    invokeCommand(IPC_COMMANDS.FETCH_LINK_METADATA, { payload }),
  organizeKnowledgeItem: (payload: OrganizeKnowledgeRequest) =>
    invokeCommand(IPC_COMMANDS.ORGANIZE_KNOWLEDGE_ITEM, { payload }),
  batchOrganizeKnowledge: (payload: BatchOrganizeKnowledgeRequest) =>
    invokeCommand(IPC_COMMANDS.BATCH_ORGANIZE_KNOWLEDGE, { payload }),
  cancelKnowledgeOrganize: (requestId: string) =>
    invokeCommand(IPC_COMMANDS.CANCEL_KNOWLEDGE_ORGANIZE, { requestId }),
  undoKnowledgeOrganize: (itemId: string) =>
    invokeCommand(IPC_COMMANDS.UNDO_KNOWLEDGE_ORGANIZE, { itemId }),
  prepareClipboardOrganizePackage: (
    payload: ClipboardOrganizePreparePayload
  ) =>
    invokeCommand(IPC_COMMANDS.PREPARE_CLIPBOARD_ORGANIZE_PACKAGE, { payload }),
  parseClipboardOrganizeResponse: (payload: ClipboardOrganizeParsePayload) =>
    invokeCommand(IPC_COMMANDS.PARSE_CLIPBOARD_ORGANIZE_RESPONSE, { payload }),

  // In-App Updater (6)
  checkForUpdates: (endpointOverride?: string, includeSkipped?: boolean) =>
    invokeCommand(IPC_COMMANDS.CHECK_FOR_UPDATES, {
      endpointOverride,
      includeSkipped,
    }),
  prepareOfflineUpdatePackage: (zipPath: string) =>
    invokeCommand(IPC_COMMANDS.PREPARE_OFFLINE_UPDATE_PACKAGE, { zipPath }),
  downloadUpdate: (requestId?: string) =>
    invokeCommand(IPC_COMMANDS.DOWNLOAD_UPDATE, { requestId }),
  installDownloadedUpdate: () =>
    invokeCommand(IPC_COMMANDS.INSTALL_DOWNLOADED_UPDATE),
  cancelUpdateDownload: (requestId?: string) =>
    invokeCommand(IPC_COMMANDS.CANCEL_UPDATE_DOWNLOAD, { requestId }),
  skipUpdateVersion: (version?: string | null) =>
    invokeCommand(IPC_COMMANDS.SKIP_UPDATE_VERSION, { version }),

  // Custom Boards & Series Maps (25)
  listBoardTemplates: () => invokeCommand(IPC_COMMANDS.LIST_BOARD_TEMPLATES),
  listBoards: (query?: ListBoardsQuery) =>
    invokeCommand(IPC_COMMANDS.LIST_BOARDS, { query }),
  getBoard: (id: string) => invokeCommand(IPC_COMMANDS.GET_BOARD, { id }),
  createBoard: (payload: CreateBoardPayload) =>
    invokeCommand(IPC_COMMANDS.CREATE_BOARD, { payload }),
  updateBoard: (id: string, payload: UpdateBoardPayload) =>
    invokeCommand(IPC_COMMANDS.UPDATE_BOARD, { id, payload }),
  deleteBoard: (id: string) =>
    invokeCommand(IPC_COMMANDS.DELETE_BOARD, { id }),
  exportBoard: (payload: ExportBoardPayload) =>
    invokeCommand(IPC_COMMANDS.EXPORT_BOARD, { payload }),

  listBoardItems: (query: ListBoardItemsQuery) =>
    invokeCommand(IPC_COMMANDS.LIST_BOARD_ITEMS, { query }),
  getBoardItem: (id: string) =>
    invokeCommand(IPC_COMMANDS.GET_BOARD_ITEM, { id }),
  createBoardItem: (payload: CreateBoardItemPayload) =>
    invokeCommand(IPC_COMMANDS.CREATE_BOARD_ITEM, { payload }),
  updateBoardItem: (id: string, payload: UpdateBoardItemPayload) =>
    invokeCommand(IPC_COMMANDS.UPDATE_BOARD_ITEM, { id, payload }),
  deleteBoardItem: (id: string) =>
    invokeCommand(IPC_COMMANDS.DELETE_BOARD_ITEM, { id }),
  patchBoardItemField: (payload: PatchBoardItemFieldPayload) =>
    invokeCommand(IPC_COMMANDS.PATCH_BOARD_ITEM_FIELD, { payload }),
  linkBoardItemKnowledge: (payload: LinkBoardItemKnowledgePayload) =>
    invokeCommand(IPC_COMMANDS.LINK_BOARD_ITEM_KNOWLEDGE, { payload }),

  listBoardMaps: (boardId: string) =>
    invokeCommand(IPC_COMMANDS.LIST_BOARD_MAPS, { boardId }),
  getBoardMap: (mapId: string) =>
    invokeCommand(IPC_COMMANDS.GET_BOARD_MAP, { mapId }),
  createBoardMap: (payload: CreateBoardMapPayload) =>
    invokeCommand(IPC_COMMANDS.CREATE_BOARD_MAP, { payload }),
  updateBoardMap: (mapId: string, payload: UpdateBoardMapPayload) =>
    invokeCommand(IPC_COMMANDS.UPDATE_BOARD_MAP, { mapId, payload }),
  deleteBoardMap: (mapId: string) =>
    invokeCommand(IPC_COMMANDS.DELETE_BOARD_MAP, { mapId }),
  upsertBoardMapNode: (payload: UpsertBoardMapNodePayload) =>
    invokeCommand(IPC_COMMANDS.UPSERT_BOARD_MAP_NODE, { payload }),
  deleteBoardMapNode: (nodeId: string) =>
    invokeCommand(IPC_COMMANDS.DELETE_BOARD_MAP_NODE, { nodeId }),
  batchUpdateBoardMapLayout: (payload: BatchUpdateBoardMapLayoutPayload) =>
    invokeCommand(IPC_COMMANDS.BATCH_UPDATE_BOARD_MAP_LAYOUT, { payload }),
  upsertBoardMapEdge: (payload: UpsertBoardMapEdgePayload) =>
    invokeCommand(IPC_COMMANDS.UPSERT_BOARD_MAP_EDGE, { payload }),
  deleteBoardMapEdge: (edgeId: string) =>
    invokeCommand(IPC_COMMANDS.DELETE_BOARD_MAP_EDGE, { edgeId }),
  saveBoardMapPng: (payload: SaveBoardMapPngPayload) =>
    invokeCommand(IPC_COMMANDS.SAVE_BOARD_MAP_PNG, { payload }),

  // Custom Boards AI Generation (6)
  aiGenerateBoardSchema: (payload: AiGenerateBoardSchemaRequest) =>
    invokeCommand(IPC_COMMANDS.AI_GENERATE_BOARD_SCHEMA, { payload }),
  aiGenerateBoardMap: (payload: AiGenerateBoardMapRequest) =>
    invokeCommand(IPC_COMMANDS.AI_GENERATE_BOARD_MAP, { payload }),
  cancelBoardAiGeneration: (requestId: string) =>
    invokeCommand(IPC_COMMANDS.CANCEL_BOARD_AI_GENERATION, { requestId }),
  prepareClipboardBoardAiPackage: (payload: ClipboardBoardAiPreparePayload) =>
    invokeCommand(IPC_COMMANDS.PREPARE_CLIPBOARD_BOARD_AI_PACKAGE, { payload }),
  parseClipboardBoardAiResponse: (payload: ClipboardBoardAiParsePayload) =>
    invokeCommand(IPC_COMMANDS.PARSE_CLIPBOARD_BOARD_AI_RESPONSE, { payload }),
  applyGeneratedBoardMap: (payload: ApplyGeneratedBoardMapPayload) =>
    invokeCommand(IPC_COMMANDS.APPLY_GENERATED_BOARD_MAP, { payload }),
};
