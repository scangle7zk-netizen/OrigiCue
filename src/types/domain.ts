// Shared domain types & DTOs for OrigiCue Desktop (溯词桌面版)
// 100% aligned with `src-tauri/src/models.rs` and `docs/ipc-contract.md` (camelCase).

export type ProjectCategory = "AI_ART" | "AI_VIDEO" | "AGENT_DEV" | "GENERAL";

export type ProjectVisibility = "PRIVATE" | "PUBLIC";

export type ProjectLicense =
  | "MIT"
  | "CC-BY-4.0"
  | "CC0"
  | "All-Rights-Reserved";

export type PromptModality = "IMAGE" | "VIDEO" | "TEXT" | "SYSTEM";

export type PromptSourceType = "MANUAL" | "REVERSE_IMAGE" | "REVERSE_VIDEO";

export type MediaKind = "IMAGE" | "VIDEO";

export type StyleBias =
  | "PHOTOREALISTIC"
  | "ANIME"
  | "RENDER_3D"
  | "CINEMATIC";

export type ThemeMode = "light" | "dark" | "system";

export type UiMode = "standard" | "minimal";

export type ProviderKind =
  | "mock"
  | "openai_compatible"
  | "gemini"
  | "anthropic"
  | "clipboard_bridge"
  | "cli_bridge";

export type ExportFormat = "markdown" | "json";

export type DataDirSubpath = "media" | "logs" | "cache";

export type WindowLabel = "main" | "quick" | "dropzone";

export type QuickWindowMode = "capture" | "reverse";

export type KnowledgeItemKind =
  | "note"
  | "link"
  | "image"
  | "video"
  | "prompt"
  | "mixed";

export type KnowledgeItemStatus = "inbox" | "organized" | "archived";

export type KnowledgeCaptureSource =
  | "quick_window"
  | "main_bar"
  | "dropzone"
  | "drag_drop"
  | "reverse_result"
  | "browser_extension";

export type LinkMetadataStatus = "pending" | "fetched" | "failed";

export type KnowledgeSortBy =
  | "updated_desc"
  | "created_desc"
  | "created_asc"
  | "title_asc"
  | "pinned_updated_desc";

export type FfmpegSource =
  | "custom"
  | "system_path"
  | "windows_registry"
  | "winget_or_fallback"
  | "unavailable";

// --- Reverse Analysis Domain ---

export interface ReverseStructuredTags {
  subject?: string;
  style?: string;
  composition?: string;
  lighting?: string;
  color?: string;
  cameraMotion?: string;
  quality?: string;
  material?: string;
  mood?: string;
  environment?: string;
}

export interface ReverseTargetPresets {
  midjourney?: string;
  stableDiffusion?: string;
  sora?: string;
  veo?: string;
}

export interface ReverseResult {
  requestId: string;
  title: string;
  modality: MediaKind;
  sourceType: "REVERSE_IMAGE" | "REVERSE_VIDEO";
  targetModel: string;
  styleBias: StyleBias;
  promptEn: string;
  promptZh: string;
  negativePrompt: string;
  structuredTags: ReverseStructuredTags;
  targetPresets: ReverseTargetPresets;
  tags: string[];
  mediaPath: string;
  mediaAbsolutePath: string;
  thumbnailPath: string | null;
  thumbnailAbsolutePath: string | null;
  keyframePaths: string[];
  durationSec: number | null;
  width: number | null;
  height: number | null;
  providerId: string;
  providerKind: ProviderKind;
  modelUsed: string;
  elapsedMs: number;
  notice: string | null;
}

export interface ReverseRequest {
  requestId?: string;
  mediaPath: string;
  mediaKind: MediaKind;
  styleBias: StyleBias;
  providerId?: string;
  model?: string;
  notes?: string;
  keyframePaths?: string[];
  contactSheetPath?: string;
}

export interface RefineReverseRequest {
  requestId?: string;
  previousResult: ReverseResult;
  instruction: string;
  providerId?: string;
  model?: string;
  styleBias?: StyleBias;
}

export interface ProviderModelListResult {
  providerId: string;
  models: string[];
  fromRemote: boolean;
  notice: string | null;
}

// --- Provider & Settings Domain ---

export interface ProviderCapabilities {
  supportsImage: boolean;
  supportsNativeVideo: boolean;
  supportsKeyframeVideo: boolean;
  supportsJsonSchema: boolean;
  supportsStreaming: boolean;
  requiresApiKey: boolean;
  experimental: boolean;
  supportsOrganize: boolean;
}

export interface ProviderConfig {
  id: string;
  name: string;
  kind: ProviderKind;
  builtin: boolean;
  enabled: boolean;
  baseUrl: string | null;
  defaultModel: string;
  availableModels: string[];
  timeoutSec: number;
  capabilities: ProviderCapabilities;
  hasApiKey: boolean;
  maskedApiKey: string | null;
  cliCommand: string | null;
  cliArgsTemplate: string[] | null;
  extraHeaders: Record<string, string> | null;
  updatedAt: string;
}

export interface UpsertProviderPayload {
  id?: string;
  name: string;
  kind: ProviderKind;
  enabled?: boolean;
  baseUrl?: string | null;
  defaultModel: string;
  availableModels?: string[];
  timeoutSec?: number;
  cliCommand?: string | null;
  cliArgsTemplate?: string[] | null;
  extraHeaders?: Record<string, string> | null;
}

export interface ProviderSecretStatus {
  providerId: string;
  hasApiKey: boolean;
  maskedApiKey: string | null;
}

export interface ProviderTestResult {
  providerId: string;
  providerKind: ProviderKind;
  model: string;
  ok: boolean;
  latencyMs: number;
  message: string;
  details: string | null;
}

export interface AppSettings {
  imageProviderId: string;
  imageModel: string;
  videoProviderId: string;
  videoModel: string;
  defaultStyleBias: StyleBias;
  maxVideoSizeMb: number;
  maxVideoDurationSec: number;
  videoKeyframeCount: number;
  ffmpegCustomPath: string | null;
  minimizeToTrayOnClose: boolean;
  globalShortcut: string;
  theme: ThemeMode;
  defaultProjectId: string | null;
  enableExperimentalCliBridge: boolean;
  defaultOrganizeProviderId: string;
  defaultOrganizeModel: string;
  dropzoneEnabled: boolean;
  uiMode: UiMode;
  autoCheckUpdates: boolean;
  updateEndpointUrl: string | null;
  skippedUpdateVersion: string | null;
  lastUpdateCheckAt: string | null;
  knowledgeCtrlDragSelect: boolean;
  knowledgeShiftRangeSelect: boolean;
  knowledgeQuickTrashVisible: boolean;
  updatedAt: string;
}

export interface UpdateSettingsPayload {
  imageProviderId?: string;
  imageModel?: string;
  videoProviderId?: string;
  videoModel?: string;
  defaultStyleBias?: StyleBias;
  maxVideoSizeMb?: number;
  maxVideoDurationSec?: number;
  videoKeyframeCount?: number;
  ffmpegCustomPath?: string | null;
  minimizeToTrayOnClose?: boolean;
  globalShortcut?: string;
  theme?: ThemeMode;
  defaultProjectId?: string | null;
  enableExperimentalCliBridge?: boolean;
  defaultOrganizeProviderId?: string;
  defaultOrganizeModel?: string;
  dropzoneEnabled?: boolean;
  uiMode?: UiMode;
  autoCheckUpdates?: boolean;
  updateEndpointUrl?: string | null;
  skippedUpdateVersion?: string | null;
  knowledgeCtrlDragSelect?: boolean;
  knowledgeShiftRangeSelect?: boolean;
  knowledgeQuickTrashVisible?: boolean;
}

// --- Media & FFmpeg Domain ---

export interface FfmpegStatus {
  available: boolean;
  version: string | null;
  ffmpegPath: string | null;
  ffprobePath: string | null;
  source: FfmpegSource;
}

export interface MediaInfo {
  mediaKind: MediaKind;
  relativePath: string;
  absolutePath: string;
  thumbnailRelativePath: string | null;
  thumbnailAbsolutePath: string | null;
  originalFilename: string;
  mimeType: string;
  sizeBytes: number;
  width: number | null;
  height: number | null;
  durationSec: number | null;
  ffmpegUsed: boolean;
  notice: string | null;
}

export interface ImportMediaFilePayload {
  sourcePath: string;
}

export interface PreprocessVideoPayload {
  requestId?: string;
  mediaPath: string;
  maxKeyframes?: number;
  generateContactSheet?: boolean;
}

export interface VideoKeyframeItem {
  index: number;
  timestampSec: number;
  relativePath: string;
  absolutePath: string;
}

export interface VideoPreprocessResult {
  mediaPath: string;
  coverRelativePath: string | null;
  coverAbsolutePath: string | null;
  keyframes: VideoKeyframeItem[];
  contactSheetRelativePath: string | null;
  contactSheetAbsolutePath: string | null;
  durationSec: number | null;
  width: number | null;
  height: number | null;
  ffmpegUsed: boolean;
  notice: string | null;
}

// --- Clipboard & Desktop Domain ---

export interface ClipboardInspection {
  hasImage: boolean;
  imageHash?: string | null;
  mediaFilePath: string | null;
  hasJsonCandidate: boolean;
  textPreview: string | null;
}

export interface ClipboardBridgePreparePayload {
  mediaPath: string;
  mediaKind: MediaKind;
  styleBias: StyleBias;
  notes?: string;
  contactSheetPath?: string;
  copyToClipboard?: boolean;
}

export interface ClipboardBridgePackage {
  promptText: string;
  mediaAbsolutePath: string;
  copiedToClipboard: boolean;
  instructions: string;
}

export interface ClipboardBridgeParsePayload {
  rawText?: string;
  mediaPath: string;
  mediaKind: MediaKind;
  styleBias: StyleBias;
  providerId?: string;
}

export interface AppInfo {
  appName: string;
  appVersion: string;
  dataDir: string;
  dbPath: string;
  mediaDir: string;
  platform: string;
  arch: string;
  ffmpegStatus: FfmpegStatus;
}

// --- Project, Prompt, Version & Export Domain ---

export interface ProjectSummary {
  id: string;
  name: string;
  slug: string;
  description: string;
  coverMediaPath: string | null;
  coverMediaAbsolutePath: string | null;
  category: ProjectCategory;
  tags: string[];
  visibility: ProjectVisibility;
  isOpenSource: boolean;
  license: ProjectLicense;
  promptCount: number;
  createdAt: string;
  updatedAt: string;
}

export interface PromptVersion {
  id: string;
  promptId: string;
  versionNumber: number;
  promptEn: string;
  promptZh: string;
  negativePrompt: string;
  systemPrompt: string;
  structuredTags: ReverseStructuredTags;
  targetPresets: ReverseTargetPresets | null;
  mediaPath: string | null;
  mediaAbsolutePath: string | null;
  thumbnailPath: string | null;
  thumbnailAbsolutePath: string | null;
  providerId: string | null;
  modelUsed: string | null;
  changelog: string;
  createdAt: string;
}

export interface PromptSummary {
  id: string;
  projectId: string;
  title: string;
  modality: PromptModality;
  targetModel: string;
  tags: string[];
  sourceType: PromptSourceType;
  versionCount: number;
  latestVersionNumber: number;
  latestMediaPath: string | null;
  latestMediaAbsolutePath: string | null;
  latestThumbnailPath: string | null;
  latestThumbnailAbsolutePath: string | null;
  latestPromptPreview: string;
  latestCopyText: string;
  createdAt: string;
  updatedAt: string;
}

export interface PromptParentProject {
  id: string;
  name: string;
  slug: string;
  category: ProjectCategory;
  visibility: ProjectVisibility;
  isOpenSource: boolean;
  license: ProjectLicense;
}

export interface PromptDetail {
  id: string;
  projectId: string;
  project: PromptParentProject;
  title: string;
  modality: PromptModality;
  targetModel: string;
  tags: string[];
  sourceType: PromptSourceType;
  versionCount: number;
  versions: PromptVersion[];
  latestVersion: PromptVersion | null;
  createdAt: string;
  updatedAt: string;
}

export interface ProjectDetail extends ProjectSummary {
  readme: string;
  prompts: PromptSummary[];
}

export interface PromptVersionDiff {
  fromVersionNumber: number;
  toVersionNumber: number;
  field: "promptEn" | "promptZh" | "negativePrompt" | "systemPrompt";
  fromText: string;
  toText: string;
}

export interface ListProjectsQuery {
  q?: string;
  category?: ProjectCategory | "ALL";
  visibility?: ProjectVisibility | "ALL";
  openSourceOnly?: boolean;
}

export interface CreateProjectPayload {
  name: string;
  slug?: string;
  description?: string;
  readme?: string;
  coverMediaPath?: string | null;
  category?: ProjectCategory;
  tags?: string[];
  visibility?: ProjectVisibility;
  isOpenSource?: boolean;
  license?: ProjectLicense;
}

export interface UpdateProjectPayload {
  name?: string;
  slug?: string;
  description?: string;
  readme?: string;
  coverMediaPath?: string | null;
  category?: ProjectCategory;
  tags?: string[];
  visibility?: ProjectVisibility;
  isOpenSource?: boolean;
  license?: ProjectLicense;
}

export interface ListPromptsQuery {
  projectId?: string;
  q?: string;
  modality?: PromptModality | "ALL";
}

export interface CreatePromptPayload {
  projectId: string;
  title: string;
  modality?: PromptModality;
  targetModel?: string;
  tags?: string[];
  sourceType?: PromptSourceType;
  promptEn?: string;
  promptZh?: string;
  negativePrompt?: string;
  systemPrompt?: string;
  structuredTags?: ReverseStructuredTags;
  targetPresets?: ReverseTargetPresets | null;
  mediaPath?: string | null;
  thumbnailPath?: string | null;
  providerId?: string | null;
  modelUsed?: string | null;
  changelog?: string;
}

export interface UpdatePromptPayload {
  title?: string;
  modality?: PromptModality;
  targetModel?: string;
  tags?: string[];
}

export interface CreatePromptVersionPayload {
  promptEn?: string;
  promptZh?: string;
  negativePrompt?: string;
  systemPrompt?: string;
  structuredTags?: ReverseStructuredTags;
  targetPresets?: ReverseTargetPresets | null;
  mediaPath?: string | null;
  thumbnailPath?: string | null;
  providerId?: string | null;
  modelUsed?: string | null;
  changelog?: string;
}

export interface RollbackPromptVersionPayload {
  targetVersionNumber: number;
  changelog?: string;
}

export interface SaveReverseToProjectPayload {
  projectId: string;
  /** If provided, appends a new version to this existing prompt; otherwise creates a new prompt v1 */
  targetPromptId?: string | null;
  title?: string;
  targetModel?: string;
  tags?: string[];
  changelog?: string;
  reverseResult: ReverseResult;
}

export interface ExportProjectPayload {
  projectId: string;
  format: ExportFormat;
  /** Optional local file path selected via save dialog; if omitted, content is returned directly */
  outputPath?: string | null;
}

export interface ExportResult {
  format: ExportFormat;
  filename: string;
  writtenPath: string | null;
  content: string;
}

export interface ExportPackage {
  schemaVersion: "1.0";
  exportedAt: string;
  source: "OrigiCue-Desktop";
  project: {
    name: string;
    slug: string;
    description: string;
    readme: string;
    category: ProjectCategory;
    tags: string[];
    visibility: ProjectVisibility;
    isOpenSource: boolean;
    license: ProjectLicense;
    coverMediaPath: string | null;
    createdAt: string;
    updatedAt: string;
  };
  prompts: Array<{
    id: string;
    title: string;
    modality: PromptModality;
    targetModel: string;
    tags: string[];
    sourceType: PromptSourceType;
    latestVersionNumber: number;
    versions: PromptVersion[];
  }>;
}

// --- Personal Knowledge Base / Inspiration Box Domain (V1) ---

export interface LinkMetadata {
  title: string | null;
  description: string | null;
  siteName: string | null;
  imageMediaPath: string | null;
  imageAbsolutePath: string | null;
  canonicalUrl: string | null;
  fetchedAt: string | null;
  status: LinkMetadataStatus;
}

export interface PreOrganizeSnapshot {
  title: string;
  summary: string;
  categoryId: string | null;
  tags: string[];
  status: KnowledgeItemStatus;
  kind: KnowledgeItemKind;
  organizedBy?: string | null;
  organizedAt?: string | null;
}

export interface KnowledgeCategory {
  id: string;
  name: string;
  icon: string;
  color: string;
  sort: number;
  builtin: boolean;
  itemCount: number;
}

export interface KnowledgeTag {
  id: string;
  name: string;
  itemCount: number;
}

export interface KnowledgeMediaItem {
  id: string;
  mediaPath: string;
  absolutePath: string;
  mediaType: MediaKind;
  sortOrder: number;
  createdAt: string;
}

export interface KnowledgeItem {
  id: string;
  kind: KnowledgeItemKind;
  title: string;
  content: string;
  summary: string;
  sourceUrl: string | null;
  sourceDomain?: string | null;
  linkMetadata: LinkMetadata | null;
  status: KnowledgeItemStatus;
  categoryId: string | null;
  categoryName: string | null;
  tags: KnowledgeTag[];
  media: KnowledgeMediaItem[];
  capturedVia: KnowledgeCaptureSource;
  pinned: boolean;
  favorite: boolean;
  organizedBy?: string | null;
  organizedAt?: string | null;
  preOrganizeSnapshot: PreOrganizeSnapshot | null;
  hasUndoSnapshot: boolean;
  sourceProjectPromptId: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface KnowledgeQuery {
  kind?: KnowledgeItemKind | "ALL";
  status?: KnowledgeItemStatus | "ALL";
  categoryId?: string | "uncategorized" | "UNCAT" | "ALL";
  tagIds?: string[];
  pinned?: boolean;
  favorite?: boolean;
  dateFrom?: string;
  dateTo?: string;
  search?: string;
  sort?: KnowledgeSortBy;
  limit?: number;
  offset?: number;
}

export interface KnowledgeListResult {
  items: KnowledgeItem[];
  total: number;
  inboxCount: number;
  organizedCount: number;
  archivedCount: number;
  uncategorizedCount?: number;
  totalAll: number;
}

export interface CreateKnowledgeItemPayload {
  kind?: KnowledgeItemKind;
  title?: string;
  content?: string;
  summary?: string;
  sourceUrl?: string | null;
  linkMetadata?: LinkMetadata | null;
  status?: KnowledgeItemStatus;
  categoryId?: string | null;
  tags?: string[];
  mediaPaths?: string[];
  capturedVia?: KnowledgeCaptureSource;
  pinned?: boolean;
  favorite?: boolean;
  sourceProjectPromptId?: string | null;
}

export interface UpdateKnowledgeItemPayload {
  kind?: KnowledgeItemKind;
  title?: string;
  content?: string;
  summary?: string;
  sourceUrl?: string | null;
  linkMetadata?: LinkMetadata | null;
  status?: KnowledgeItemStatus;
  categoryId?: string | null;
  tags?: string[];
  mediaPaths?: string[];
  pinned?: boolean;
  favorite?: boolean;
}

export interface BatchUpdateKnowledgePayload {
  itemIds: string[];
  status?: KnowledgeItemStatus;
  categoryId?: string | null;
  addTags?: string[];
  removeTags?: string[];
  delete?: boolean;
}

export interface UpsertKnowledgeCategoryPayload {
  id?: string;
  name: string;
  icon?: string;
  color?: string;
  sort?: number;
}

export interface SaveReverseToKnowledgePayload {
  reverseResult: ReverseResult;
  title?: string;
  categoryId?: string | null;
  tags?: string[];
  status?: KnowledgeItemStatus;
}

export interface SaveKnowledgeToProjectPayload {
  itemId: string;
  projectId: string;
  targetPromptId?: string | null;
  title?: string;
  modality?: PromptModality;
  targetModel?: string;
  tags?: string[];
  changelog?: string;
}

export interface ExportKnowledgePayload {
  format: ExportFormat;
  /** Optional filter query; omit to export all non-deleted items (or combine with categoryId). */
  query?: KnowledgeQuery | null;
  categoryId?: string | null;
  outputPath?: string | null;
}

export interface FetchLinkMetadataPayload {
  url: string;
  /** If provided, persists fetched metadata directly onto this knowledge item. */
  itemId?: string | null;
  downloadImage?: boolean;
}

export interface OrganizeResult {
  title: string;
  summary: string;
  categoryName: string;
  tags: string[];
  suggestedKind: KnowledgeItemKind;
}

export interface OrganizeKnowledgeRequest {
  requestId?: string;
  itemId: string;
  providerId?: string;
  model?: string;
  instruction?: string;
  overwriteTitle?: boolean;
}

export interface OrganizeItemOutcome {
  requestId: string;
  item: KnowledgeItem;
  organizeResult: OrganizeResult;
  providerId: string;
  providerKind: ProviderKind;
  modelUsed: string;
  elapsedMs: number;
  notice: string | null;
}

export interface BatchOrganizeKnowledgeRequest {
  requestId?: string;
  /** Explicit item IDs to organize; if omitted/empty and inboxOnly is true, organizes all inbox items. */
  itemIds?: string[];
  inboxOnly?: boolean;
  providerId?: string;
  model?: string;
  instruction?: string;
  overwriteTitle?: boolean;
}

export interface BatchOrganizeItemFailure {
  itemId: string;
  title: string;
  errorMessage: string;
}

export interface BatchOrganizeResult {
  requestId: string;
  totalRequested: number;
  succeeded: OrganizeItemOutcome[];
  failed: BatchOrganizeItemFailure[];
  cancelled: boolean;
  elapsedMs: number;
}

export interface ClipboardOrganizePreparePayload {
  itemId: string;
  instruction?: string;
  copyToClipboard?: boolean;
}

export interface ClipboardOrganizePackage {
  itemId: string;
  promptText: string;
  copiedToClipboard: boolean;
  instructions: string;
}

export interface ClipboardOrganizeParsePayload {
  itemId: string;
  rawText?: string;
  providerId?: string;
  overwriteTitle?: boolean;
}

// --- In-App Updater Domain (Online `latest.json` + Offline `.zip`, Ed25519 Signed) ---

export type UpdateSourceKind = "online" | "offline_zip";

export type UpdateProgressStage =
  | "checking"
  | "downloading"
  | "verifying"
  | "ready"
  | "installing"
  | "cancelled"
  | "failed";

export interface UpdateCheckResult {
  available: boolean;
  currentVersion: string;
  latestVersion: string | null;
  pubDate: string | null;
  notes: string | null;
  source: UpdateSourceKind;
  downloadSizeBytes: number | null;
  skipped: boolean;
  checkedAt: string;
  endpointUsed: string;
  message: string;
}

export interface UpdateReadyInfo {
  version: string;
  notes: string | null;
  pubDate: string | null;
  source: UpdateSourceKind;
  downloadedBytes: number;
}

// --- Custom Boards & Series Maps Domain (V1) ---

export type BoardTemplateId = "movies" | "anime" | "books" | "games" | "blank";

export type BoardViewMode = "cards" | "table" | "map";

export type BoardFieldType =
  | "select"
  | "counter"
  | "rating"
  | "multiselect"
  | "date"
  | "text"
  | "textarea"
  | "url";

export type BoardFieldValue = string | number | string[] | null;

export type BoardMapDirection = "LR" | "TB";

export type BoardMapNodeType = "item" | "group" | "note";

export type BoardMapEdgeType =
  | "sequel"
  | "prequel"
  | "spinoff"
  | "order"
  | "related"
  | "custom";

export type BoardItemSortBy =
  | "pinned_updated_desc"
  | "updated_desc"
  | "created_desc"
  | "sort_order_asc"
  | "title_asc";

export type BoardAiTargetKind = "schema" | "map";

export interface BoardSelectOption {
  value: string;
  label: string;
  color: string;
}

export interface BoardFieldDef {
  id: string;
  name: string;
  fieldType: BoardFieldType;
  options: BoardSelectOption[];
  isPrimaryStatus: boolean;
  isPrimaryCounter: boolean;
  counterUnit: string | null;
  counterMax: number | null;
  ratingMax: number | null;
  placeholder: string | null;
  showOnCard: boolean;
  sortOrder: number;
}

export interface BoardTemplate {
  id: BoardTemplateId;
  name: string;
  description: string;
  icon: string;
  color: string;
  defaultView: BoardViewMode;
  fields: BoardFieldDef[];
}

export interface BoardSummary {
  id: string;
  name: string;
  description: string;
  icon: string;
  color: string;
  templateId: BoardTemplateId | null;
  defaultView: BoardViewMode;
  fields: BoardFieldDef[];
  itemCount: number;
  mapCount: number;
  sortOrder: number;
  createdAt: string;
  updatedAt: string;
}

export interface BoardMapViewport {
  x: number;
  y: number;
  zoom: number;
}

export interface BoardMapSummary {
  id: string;
  boardId: string;
  name: string;
  description: string;
  direction: BoardMapDirection;
  viewport: BoardMapViewport | null;
  nodeCount: number;
  edgeCount: number;
  sortOrder: number;
  createdAt: string;
  updatedAt: string;
}

export interface BoardDetail extends BoardSummary {
  maps: BoardMapSummary[];
}

export interface ListBoardsQuery {
  q?: string;
}

export interface CreateBoardPayload {
  name: string;
  description?: string;
  icon?: string;
  color?: string;
  templateId?: BoardTemplateId | null;
  defaultView?: BoardViewMode;
  fields?: BoardFieldDef[];
}

export interface UpdateBoardPayload {
  name?: string;
  description?: string;
  icon?: string;
  color?: string;
  defaultView?: BoardViewMode;
  fields?: BoardFieldDef[];
  sortOrder?: number;
}

export interface ExportBoardPayload {
  boardId: string;
  format: ExportFormat;
  outputPath?: string | null;
}

export interface BoardItem {
  id: string;
  boardId: string;
  title: string;
  subtitle: string;
  summary: string;
  coverMediaPath: string | null;
  coverMediaAbsolutePath: string | null;
  fieldValues: Record<string, BoardFieldValue>;
  tags: string[];
  linkedKnowledgeIds: string[];
  pinned: boolean;
  favorite: boolean;
  sortOrder: number;
  createdAt: string;
  updatedAt: string;
}

export interface ListBoardItemsQuery {
  boardId: string;
  q?: string;
  statusValue?: string;
  tag?: string;
  pinned?: boolean;
  favorite?: boolean;
  sort?: BoardItemSortBy;
  limit?: number;
  offset?: number;
}

export interface BoardItemListResult {
  items: BoardItem[];
  total: number;
  statusCounts: Record<string, number>;
}

export interface CreateBoardItemPayload {
  boardId: string;
  title: string;
  subtitle?: string;
  summary?: string;
  coverMediaPath?: string | null;
  fieldValues?: Record<string, BoardFieldValue>;
  tags?: string[];
  linkedKnowledgeIds?: string[];
  pinned?: boolean;
  favorite?: boolean;
  sortOrder?: number;
}

export interface UpdateBoardItemPayload {
  title?: string;
  subtitle?: string;
  summary?: string;
  coverMediaPath?: string | null;
  fieldValues?: Record<string, BoardFieldValue>;
  tags?: string[];
  linkedKnowledgeIds?: string[];
  pinned?: boolean;
  favorite?: boolean;
  sortOrder?: number;
}

export interface PatchBoardItemFieldPayload {
  itemId: string;
  fieldId: string;
  /** Direct value assignment (ignored when `counterDelta` is provided). */
  value?: BoardFieldValue;
  /** Atomic integer delta (e.g. +1 / -1) for `counter` fields; clamped to >= 0 (and <= counterMax if set). */
  counterDelta?: number;
}

export interface LinkBoardItemKnowledgePayload {
  itemId: string;
  knowledgeItemId: string;
  /** `true` to link, `false` to unlink. */
  link: boolean;
}

export interface BoardMapNode {
  id: string;
  mapId: string;
  nodeType: BoardMapNodeType;
  itemId: string | null;
  parentGroupId: string | null;
  label: string;
  noteText: string;
  color: string | null;
  x: number;
  y: number;
  width: number | null;
  height: number | null;
  zIndex: number;
  createdAt: string;
  updatedAt: string;
}

export interface BoardMapEdge {
  id: string;
  mapId: string;
  sourceNodeId: string;
  targetNodeId: string;
  edgeType: BoardMapEdgeType;
  label: string;
  animated: boolean;
  createdAt: string;
  updatedAt: string;
}

export interface BoardMapDetail {
  map: BoardMapSummary;
  nodes: BoardMapNode[];
  edges: BoardMapEdge[];
  /** Lookup map of `itemId -> BoardItem` for every item referenced by `nodes`. */
  itemsById: Record<string, BoardItem>;
}

export interface CreateBoardMapPayload {
  boardId: string;
  name: string;
  description?: string;
  direction?: BoardMapDirection;
}

export interface UpdateBoardMapPayload {
  name?: string;
  description?: string;
  direction?: BoardMapDirection;
  viewport?: BoardMapViewport | null;
  sortOrder?: number;
}

export interface UpsertBoardMapNodePayload {
  id?: string;
  mapId: string;
  nodeType: BoardMapNodeType;
  itemId?: string | null;
  parentGroupId?: string | null;
  label?: string;
  noteText?: string;
  color?: string | null;
  x: number;
  y: number;
  width?: number | null;
  height?: number | null;
  zIndex?: number;
}

export interface BoardMapNodeLayoutPatch {
  nodeId: string;
  x: number;
  y: number;
  width?: number | null;
  height?: number | null;
  parentGroupId?: string | null;
  zIndex?: number;
}

export interface BatchUpdateBoardMapLayoutPayload {
  mapId: string;
  nodes: BoardMapNodeLayoutPatch[];
  viewport?: BoardMapViewport | null;
}

export interface UpsertBoardMapEdgePayload {
  id?: string;
  mapId: string;
  sourceNodeId: string;
  targetNodeId: string;
  edgeType: BoardMapEdgeType;
  label?: string;
  animated?: boolean;
}

export interface SaveBoardMapPngPayload {
  mapId: string;
  /** Raw base64 or `data:image/png;base64,...` PNG image payload from frontend canvas export. */
  pngBase64: string;
  outputPath: string;
}

export interface SaveBoardMapPngResult {
  writtenPath: string;
  sizeBytes: number;
}

// --- Board AI Generation (Manual Trigger + Clipboard Bridge) ---

export interface GeneratedBoardSampleItem {
  title: string;
  subtitle?: string;
  summary?: string;
  fieldValues: Record<string, BoardFieldValue>;
  tags: string[];
}

export interface GeneratedBoardSchema {
  name: string;
  description: string;
  icon: string;
  color: string;
  defaultView: BoardViewMode;
  fields: BoardFieldDef[];
  sampleItems: GeneratedBoardSampleItem[];
}

export interface AiGenerateBoardSchemaRequest {
  requestId?: string;
  prompt: string;
  providerId?: string;
  model?: string;
}

export interface AiGenerateBoardSchemaOutcome {
  requestId: string;
  schema: GeneratedBoardSchema;
  providerId: string;
  providerKind: ProviderKind;
  modelUsed: string;
  elapsedMs: number;
  notice: string | null;
}

export interface GeneratedBoardMapGroup {
  tempId: string;
  label: string;
  color?: string | null;
}

export interface GeneratedBoardMapItemNode {
  tempId: string;
  /** Existing board item ID if matched, otherwise null to create/deduplicate by title on apply. */
  existingItemId?: string | null;
  title: string;
  subtitle?: string;
  summary?: string;
  fieldValues?: Record<string, BoardFieldValue>;
  tags?: string[];
  groupTempId?: string | null;
  orderIndex?: number | null;
}

export interface GeneratedBoardMapNoteNode {
  tempId: string;
  label: string;
  noteText: string;
  color?: string | null;
  groupTempId?: string | null;
}

export interface GeneratedBoardMapEdge {
  sourceTempId: string;
  targetTempId: string;
  edgeType: BoardMapEdgeType;
  label?: string;
}

export interface GeneratedBoardMapDraft {
  name: string;
  description: string;
  direction: BoardMapDirection;
  groups: GeneratedBoardMapGroup[];
  items: GeneratedBoardMapItemNode[];
  notes: GeneratedBoardMapNoteNode[];
  edges: GeneratedBoardMapEdge[];
}

export interface AiGenerateBoardMapRequest {
  requestId?: string;
  boardId: string;
  prompt: string;
  providerId?: string;
  model?: string;
  includeExistingItems?: boolean;
}

export interface AiGenerateBoardMapOutcome {
  requestId: string;
  boardId: string;
  draft: GeneratedBoardMapDraft;
  providerId: string;
  providerKind: ProviderKind;
  modelUsed: string;
  elapsedMs: number;
  notice: string | null;
}

export interface ClipboardBoardAiPreparePayload {
  target: BoardAiTargetKind;
  boardId?: string | null;
  prompt: string;
  copyToClipboard?: boolean;
}

export interface ClipboardBoardAiPackage {
  target: BoardAiTargetKind;
  promptText: string;
  copiedToClipboard: boolean;
  instructions: string;
}

export interface ClipboardBoardAiParsePayload {
  target: BoardAiTargetKind;
  boardId?: string | null;
  rawText?: string;
}

export interface ClipboardBoardAiParseResult {
  target: BoardAiTargetKind;
  schema: GeneratedBoardSchema | null;
  mapDraft: GeneratedBoardMapDraft | null;
  notice: string | null;
}

export interface ApplyGeneratedBoardMapPayload {
  boardId: string;
  /** Optional target map ID; if omitted, creates a new map named `draft.name`. */
  targetMapId?: string | null;
  draft: GeneratedBoardMapDraft;
  /** When `true` and `targetMapId` is given, replaces existing nodes/edges; otherwise appends cleanly. */
  replaceExisting?: boolean;
}
