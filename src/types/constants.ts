// Shared domain constants & display metadata for OrigiCue Desktop.

import type {
  BoardFieldType,
  BoardMapEdgeType,
  BoardMapNodeType,
  BoardTemplateId,
  BoardViewMode,
  KnowledgeCaptureSource,
  KnowledgeItemKind,
  KnowledgeItemStatus,
  ProjectCategory,
  ProjectLicense,
  ProjectVisibility,
  PromptModality,
  PromptSourceType,
  ProviderKind,
  StyleBias,
} from "./domain";
import type { ErrorCode } from "./ipc";

export const APP_NAME = "OrigiCue";
export const APP_ZH_NAME = "溯词";
export const APP_TAGLINE = "本地优先的 AI 提示词反推与项目版本工作台";

export const DEFAULT_GEMINI_MODEL = "gemini-4-hydrogen";
export const DEFAULT_GLOBAL_SHORTCUT = "Ctrl+Shift+O";
export const DEFAULT_UPDATE_ENDPOINT =
  "https://github.com/scangle7zk-netizen/OrigiCue/releases/latest/download/latest.json";
export const MAX_VIDEO_SIZE_MB = 200;
export const MAX_VIDEO_DURATION_SEC = 180;
export const DEFAULT_VIDEO_KEYFRAME_COUNT = 6;

export const BUILTIN_PROVIDER_IDS = {
  MOCK: "builtin-mock",
  GEMINI: "builtin-gemini",
  OPENAI: "builtin-openai",
  ANTHROPIC: "builtin-anthropic",
  CLIPBOARD: "builtin-clipboard",
  CLI: "builtin-cli",
} as const;

export const ALLOWED_IMAGE_EXTENSIONS = ["jpg", "jpeg", "png", "webp"] as const;
export const ALLOWED_VIDEO_EXTENSIONS = ["mp4", "mov", "webm"] as const;
export const ALLOWED_MEDIA_EXTENSIONS = [
  ...ALLOWED_IMAGE_EXTENSIONS,
  ...ALLOWED_VIDEO_EXTENSIONS,
] as const;

export interface StyleBiasMeta {
  value: StyleBias;
  label: string;
  description: string;
}

export const STYLE_BIASES: readonly StyleBiasMeta[] = [
  {
    value: "PHOTOREALISTIC",
    label: "写实摄影",
    description: "突出镜头焦段、景深、自然布光与材质肌理",
  },
  {
    value: "ANIME",
    label: "动漫插画",
    description: "突出画风流派、线条质感、赛璐璐光影与色彩氛围",
  },
  {
    value: "RENDER_3D",
    label: "3D 渲染",
    description: "突出 PBR 材质、光线追踪、体积光与工业造型",
  },
  {
    value: "CINEMATIC",
    label: "影视运镜",
    description: "突出镜位调度、推拉摇移、节奏氛围与电影调色",
  },
] as const;

export interface CategoryMeta {
  value: ProjectCategory;
  label: string;
  description: string;
}

export const PROJECT_CATEGORIES: readonly CategoryMeta[] = [
  {
    value: "AI_ART",
    label: "AI 绘画",
    description: "文生图、图生图、概念设计与风格化视觉提示词",
  },
  {
    value: "AI_VIDEO",
    label: "AI 视频",
    description: "影视分镜、运镜控制、动态光影与视频生成提示词",
  },
  {
    value: "AGENT_DEV",
    label: "Agent 开发",
    description: "系统提示词、工具编排、结构化输出与工作流模板",
  },
  {
    value: "GENERAL",
    label: "综合",
    description: "跨模态实验、提示词合集与通用研究归档",
  },
] as const;

export const PROJECT_VISIBILITY_LABELS: Record<ProjectVisibility, string> = {
  PRIVATE: "私有",
  PUBLIC: "公开",
};

export const PROJECT_LICENSES: readonly ProjectLicense[] = [
  "CC-BY-4.0",
  "MIT",
  "CC0",
  "All-Rights-Reserved",
] as const;

export const PROMPT_MODALITY_LABELS: Record<PromptModality, string> = {
  IMAGE: "图像",
  VIDEO: "视频",
  TEXT: "文本",
  SYSTEM: "系统提示词",
};

export const PROMPT_SOURCE_LABELS: Record<PromptSourceType, string> = {
  MANUAL: "手动编写",
  REVERSE_IMAGE: "图片反推",
  REVERSE_VIDEO: "视频反推",
};

export const PROVIDER_KIND_LABELS: Record<ProviderKind, string> = {
  mock: "内置 Mock（离线演示）",
  gemini: "Google Gemini",
  openai_compatible: "OpenAI 兼容接口",
  anthropic: "Anthropic Claude",
  clipboard_bridge: "剪贴板人工桥接",
  cli_bridge: "本地 CLI 桥接（实验性）",
};

export interface SuggestedModelMeta {
  id: string;
  label: string;
  badge: string;
  description: string;
}

/**
 * Current Gemini models per gemini-api-dev skill (no deprecated 1.5/2.0/2.5 models).
 */
export const SUGGESTED_GEMINI_MODELS: readonly SuggestedModelMeta[] = [
  {
    id: "gemini-4-hydrogen",
    label: "Gemini 4 Hydrogen",
    badge: "默认推荐",
    description: "速度与多模态理解均衡，1M 上下文，适合日常图片与视频反推",
  },
  {
    id: "gemini-helium",
    label: "Gemini Helium",
    badge: "高速通用",
    description: "新一代快速高性价比多模态模型，适合高频日常反推",
  },
  {
    id: "gemini-4-neon",
    label: "Gemini 4 Neon",
    badge: "高精度",
    description: "前沿级多模态推理，适合复杂构图、光影与分镜细节深度反推",
  },
  {
    id: "gemini-4-carbon",
    label: "Gemini 4 Carbon",
    badge: "旗舰推理",
    description: "最强多模态分析能力，适合高密度艺术指导与多镜头视频拆解",
  },
  {
    id: "gemini-3.5-flash-lite",
    label: "Gemini 3.5 Flash-Lite",
    badge: "极速经济",
    description: "极快响应与更低成本，适合高频批量反推与快速草稿",
  },
  {
    id: "gemini-3.1-flash-lite",
    label: "Gemini 3.1 Flash-Lite",
    badge: "轻量高速",
    description: "超低延迟轻量多模态模型，适合简单主体快速提取",
  },
] as const;

export const STRUCTURED_TAG_LABELS: Record<string, string> = {
  subject: "主体与动作",
  style: "艺术风格",
  composition: "构图与景别",
  lighting: "光线与布光",
  color: "色彩与调色",
  cameraMotion: "镜头与运镜",
  quality: "画质与细节",
  material: "材质与肌理",
  mood: "氛围情绪",
  environment: "场景环境",
};

export const TARGET_PRESET_LABELS: Record<string, string> = {
  midjourney: "Midjourney",
  stableDiffusion: "Stable Diffusion / Flux",
  sora: "Sora",
  veo: "Veo / Runway",
};

export const DEFAULT_ERROR_MESSAGES: Record<ErrorCode, string> = {
  VALIDATION_ERROR: "输入参数校验失败，请检查填写内容。",
  NOT_FOUND: "未找到请求的资源，可能已被删除。",
  CONFLICT: "数据冲突，请更换名称或标识后重试。",
  DB_ERROR: "本地数据库读写异常，请重试或检查存储空间。",
  STORAGE_ERROR: "本地文件存储访问失败，请检查目录权限与磁盘空间。",
  SECRET_STORE_ERROR: "Windows 凭据管理器读写失败，请检查系统凭据服务。",
  FFMPEG_UNAVAILABLE: "未检测到 FFmpeg，请安装 FFmpeg 或在设置中指定其路径。",
  MEDIA_PROCESSING_FAILED: "媒体文件解析或视频抽帧失败，请更换编码或素材重试。",
  MEDIA_LIMIT_EXCEEDED: "媒体超出试用版限制（视频最大 200MB 且不超过 180 秒）。",
  PROVIDER_NOT_CONFIGURED: "所选 Provider 未启用或尚未配置 API Key。",
  PROVIDER_AUTH_FAILED: "Provider 鉴权失败，请检查 API Key 是否正确及模型权限。",
  PROVIDER_RATE_LIMITED: "模型请求频率或配额已达上限，请稍后重试或切换 Mock 模式。",
  PROVIDER_TIMEOUT: "模型响应超时，请检查网络连接或适当调大超时时间。",
  PROVIDER_NETWORK_ERROR: "网络连接失败，请检查网络、代理或自定义 Base URL。",
  PROVIDER_RESPONSE_INVALID: "模型返回内容无法解析为标准结构化 JSON，请重试。",
  CLIPBOARD_ERROR: "系统剪贴板读取或写入失败，请重试。",
  LINK_FETCH_FAILED: "链接元信息抓取失败，请检查网址是否可访问或稍后重试。",
  UPDATE_ERROR: "检查或执行应用更新失败，请检查网络连接或稍后重试。",
  UPDATE_SIGNATURE_INVALID:
    "更新包数字签名校验失败，已中止安装以保护您的系统安全。",
  UPDATE_PACKAGE_INVALID:
    "更新包格式无效、损坏或版本不满足升级条件，请重新获取官方更新包。",
  FEATURE_DISABLED: "该实验性功能默认关闭，请在设置中确认合规说明后手动启用。",
  CANCELLED: "任务已取消。",
  INTERNAL_ERROR: "应用发生内部异常，请查看脱敏日志或重试。",
};

export const KNOWLEDGE_KIND_LABELS: Record<KnowledgeItemKind, string> = {
  note: "笔记",
  link: "链接",
  image: "图片",
  video: "视频",
  prompt: "提示词",
  mixed: "图文混排",
};

export const KNOWLEDGE_STATUS_LABELS: Record<KnowledgeItemStatus, string> = {
  inbox: "灵感箱",
  organized: "已整理",
  archived: "已归档",
};

export const KNOWLEDGE_CAPTURE_SOURCE_LABELS: Record<
  KnowledgeCaptureSource,
  string
> = {
  quick_window: "速记小窗",
  main_bar: "主收集栏",
  dropzone: "悬浮投递窗",
  drag_drop: "拖拽导入",
  reverse_result: "反推收藏",
  browser_extension: "浏览器扩展",
};

export const BOARD_TEMPLATE_LABELS: Record<BoardTemplateId, string> = {
  movies: "影视追剧清单",
  anime: "二次元追番与系列",
  books: "阅读书单与笔记",
  games: "游戏通关与评测",
  blank: "空白自定义面板",
};

export const BOARD_VIEW_MODE_LABELS: Record<BoardViewMode, string> = {
  cards: "卡片视图",
  table: "表格视图",
  map: "系列导图",
};

export const BOARD_FIELD_TYPE_LABELS: Record<BoardFieldType, string> = {
  select: "单选状态",
  counter: "计数器",
  rating: "评分",
  multiselect: "多选标签",
  date: "日期",
  text: "单行文本",
  textarea: "多行备注",
  url: "链接",
};

export const BOARD_MAP_NODE_TYPE_LABELS: Record<BoardMapNodeType, string> = {
  item: "条目节点",
  group: "分组容器",
  note: "自由备注",
};

export const BOARD_MAP_EDGE_TYPE_LABELS: Record<BoardMapEdgeType, string> = {
  sequel: "续作",
  prequel: "前传",
  spinoff: "外传 / 衍生",
  order: "推荐顺序",
  related: "关联",
  custom: "自定义关系",
};
