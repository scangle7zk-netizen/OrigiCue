import type { ProviderCapabilities } from "@/types";

export interface CapabilityBadgeInfo {
  key: string;
  label: string;
  variant: "secondary" | "accent" | "success" | "warning" | "outline";
}

export function getProviderCapabilityBadges(
  caps: ProviderCapabilities
): CapabilityBadgeInfo[] {
  const badges: CapabilityBadgeInfo[] = [];

  if (caps.supportsImage) {
    badges.push({ key: "image", label: "图片", variant: "secondary" });
  }
  if (caps.supportsNativeVideo) {
    badges.push({ key: "native_video", label: "原生视频", variant: "success" });
  } else if (caps.supportsKeyframeVideo) {
    badges.push({ key: "keyframe_video", label: "拼图视频", variant: "accent" });
  }
  if (caps.supportsOrganize) {
    badges.push({ key: "organize", label: "知识整理", variant: "accent" });
  }
  if (caps.supportsJsonSchema) {
    badges.push({ key: "json", label: "结构化输出", variant: "outline" });
  }
  if (!caps.requiresApiKey) {
    badges.push({ key: "no_key", label: "免 Key", variant: "outline" });
  }
  if (caps.experimental) {
    badges.push({ key: "experimental", label: "实验性", variant: "warning" });
  }

  return badges;
}
