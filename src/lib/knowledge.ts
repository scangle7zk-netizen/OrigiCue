import type { ProviderConfig } from "@/types";

const HTTP_URL_REGEX = /https?:\/\/[^\s<>"{}|\\^`[\]]+/i;

export function extractFirstHttpUrl(text: string): string | null {
  const match = HTTP_URL_REGEX.exec(text.trim());
  if (!match) return null;
  return match[0].replace(/[.,;:!?)]+$/, "");
}

export function isStandaloneUrl(text: string): boolean {
  const trimmed = text.trim();
  if (!trimmed || /\s/.test(trimmed)) return false;
  try {
    const parsed = new URL(trimmed);
    return parsed.protocol === "http:" || parsed.protocol === "https:";
  } catch {
    return false;
  }
}

export function extractHostname(url: string | null | undefined): string {
  if (!url) return "";
  try {
    return new URL(url).hostname.replace(/^www\./, "");
  } catch {
    return url;
  }
}

export interface HighlightSegment {
  text: string;
  match: boolean;
}

function escapeRegExp(raw: string): string {
  return raw.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

/**
 * Splits `text` into matched and unmatched segments for safe search keyword highlighting.
 */
export function highlightTextSegments(
  text: string,
  query: string
): HighlightSegment[] {
  if (!text) return [];
  const terms = query
    .trim()
    .split(/\s+/)
    .map((t) => t.trim())
    .filter((t) => t.length > 0);
  if (terms.length === 0) {
    return [{ text, match: false }];
  }

  const pattern = new RegExp(
    `(${terms.map(escapeRegExp).join("|")})`,
    "gi"
  );
  const parts = text.split(pattern);
  const loweredTerms = terms.map((t) => t.toLowerCase());

  return parts
    .filter((p) => p.length > 0)
    .map((part) => ({
      text: part,
      match: loweredTerms.includes(part.toLowerCase()),
    }));
}

export function getOrganizeProviders(
  providers: ProviderConfig[],
  enableExperimentalCliBridge: boolean
): ProviderConfig[] {
  return providers.filter((p) => {
    if (!p.enabled) return false;
    if (p.kind === "cli_bridge" && !enableExperimentalCliBridge) return false;
    return p.capabilities.supportsOrganize !== false;
  });
}

export const KNOWLEDGE_CATEGORY_COLORS = [
  "#6366f1",
  "#0ea5e9",
  "#10b981",
  "#f59e0b",
  "#ec4899",
  "#8b5cf6",
  "#ef4444",
  "#64748b",
] as const;

export const KNOWLEDGE_CATEGORY_ICON_OPTIONS = [
  { value: "lightbulb", label: "点子" },
  { value: "code", label: "技术" },
  { value: "palette", label: "设计" },
  { value: "sparkles", label: "提示词" },
  { value: "globe", label: "链接" },
  { value: "book", label: "学习" },
  { value: "check-square", label: "待办" },
  { value: "folder", label: "通用" },
] as const;

export type TimeRangePreset = "all" | "today" | "7d" | "30d";

export function computeDateFromForPreset(
  preset: TimeRangePreset
): string | undefined {
  if (preset === "all") return undefined;
  const now = new Date();
  if (preset === "today") {
    now.setHours(0, 0, 0, 0);
    return now.toISOString();
  }
  const days = preset === "7d" ? 7 : 30;
  now.setDate(now.getDate() - days);
  return now.toISOString();
}
