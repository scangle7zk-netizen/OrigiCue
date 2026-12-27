import * as React from "react";
import { AlertCircle, Cpu, Sparkles } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { getProviderCapabilityBadges } from "@/lib/models";
import { cn } from "@/lib/utils";
import {
  PROVIDER_KIND_LABELS,
  STYLE_BIASES,
  type MediaKind,
  type ProviderConfig,
  type StyleBias,
} from "@/types";

export interface ProviderModelSelectorProps {
  mediaKind: MediaKind;
  providers: ProviderConfig[];
  selectedProviderId: string;
  selectedModel: string;
  styleBias: StyleBias;
  enableExperimentalCliBridge: boolean;
  disabled?: boolean;
  compact?: boolean;
  onProviderChange: (providerId: string) => void;
  onModelChange: (model: string) => void;
  onStyleBiasChange: (bias: StyleBias) => void;
}

export function ProviderModelSelector({
  mediaKind,
  providers,
  selectedProviderId,
  selectedModel,
  styleBias,
  enableExperimentalCliBridge,
  disabled = false,
  compact = false,
  onProviderChange,
  onModelChange,
  onStyleBiasChange,
}: ProviderModelSelectorProps) {
  const visibleProviders = React.useMemo(
    () =>
      providers.filter((p) => {
        if (!p.enabled) return false;
        if (p.kind === "cli_bridge" && !enableExperimentalCliBridge) {
          return false;
        }
        return true;
      }),
    [providers, enableExperimentalCliBridge]
  );

  const selectedProvider = React.useMemo(
    () =>
      visibleProviders.find((p) => p.id === selectedProviderId) ??
      providers.find((p) => p.id === selectedProviderId) ??
      visibleProviders[0] ??
      null,
    [visibleProviders, providers, selectedProviderId]
  );

  const capabilityBadges = React.useMemo(
    () =>
      selectedProvider
        ? getProviderCapabilityBadges(selectedProvider.capabilities)
        : [],
    [selectedProvider]
  );

  const availableModels = React.useMemo(() => {
    if (!selectedProvider) return [];
    const list = [...selectedProvider.availableModels];
    if (
      selectedProvider.defaultModel &&
      !list.includes(selectedProvider.defaultModel)
    ) {
      list.unshift(selectedProvider.defaultModel);
    }
    if (selectedModel && !list.includes(selectedModel)) {
      list.push(selectedModel);
    }
    return list;
  }, [selectedProvider, selectedModel]);

  const missingKeyWarning =
    selectedProvider &&
    selectedProvider.capabilities.requiresApiKey &&
    !selectedProvider.hasApiKey;

  const videoWarning =
    mediaKind === "VIDEO" &&
    selectedProvider &&
    !selectedProvider.capabilities.supportsNativeVideo &&
    !selectedProvider.capabilities.supportsKeyframeVideo;

  return (
    <div className="space-y-4" data-testid="provider-model-selector">
      {/* Style Bias Selector */}
      <div className="space-y-2">
        <Label className="flex items-center gap-1.5 text-xs font-medium">
          <Sparkles className="h-3.5 w-3.5 text-muted-foreground" />
          风格偏向
        </Label>
        <div
          className={cn(
            "grid gap-2",
            compact ? "grid-cols-2" : "grid-cols-2"
          )}
        >
          {STYLE_BIASES.map((bias) => {
            const active = styleBias === bias.value;
            return (
              <button
                key={bias.value}
                type="button"
                disabled={disabled}
                data-testid={`style-bias-${bias.value}`}
                onClick={() => onStyleBiasChange(bias.value)}
                className={cn(
                  "rounded-lg border px-3 py-2 text-left transition-all focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-50",
                  active
                    ? "border-primary bg-accent/60 text-foreground shadow-sm"
                    : "border-border/80 bg-background hover:border-foreground/30 hover:bg-secondary/40"
                )}
              >
                <div className="text-xs font-semibold text-foreground">
                  {bias.label}
                </div>
                {!compact && (
                  <p className="mt-0.5 line-clamp-2 text-[11px] leading-snug text-muted-foreground">
                    {bias.description}
                  </p>
                )}
              </button>
            );
          })}
        </div>
      </div>

      {/* Provider Selector */}
      <div className="space-y-2">
        <div className="flex items-center justify-between gap-2">
          <Label
            htmlFor="workbench-provider-select"
            className="flex items-center gap-1.5 text-xs font-medium"
          >
            <Cpu className="h-3.5 w-3.5 text-muted-foreground" />
            反推引擎（{mediaKind === "VIDEO" ? "视频路由" : "图片路由"}）
          </Label>
          {selectedProvider && (
            <span className="text-[11px] text-muted-foreground">
              {PROVIDER_KIND_LABELS[selectedProvider.kind]}
            </span>
          )}
        </div>

        <Select
          value={selectedProvider?.id ?? selectedProviderId}
          onValueChange={onProviderChange}
          disabled={disabled || visibleProviders.length === 0}
        >
          <SelectTrigger
            id="workbench-provider-select"
            data-testid="provider-select-trigger"
            className="h-9 text-xs"
          >
            <SelectValue placeholder="选择反推 Provider" />
          </SelectTrigger>
          <SelectContent>
            {visibleProviders.map((provider) => (
              <SelectItem key={provider.id} value={provider.id}>
                <span className="font-medium">{provider.name}</span>
                {provider.capabilities.requiresApiKey && !provider.hasApiKey
                  ? "（未配 Key）"
                  : ""}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>

        {/* Capability Badges */}
        {capabilityBadges.length > 0 && (
          <div
            className="flex flex-wrap items-center gap-1.5"
            data-testid="provider-capability-badges"
          >
            {capabilityBadges.map((badge) => (
              <Badge
                key={badge.key}
                variant={badge.variant}
                className="px-2 py-0 text-[10px]"
              >
                {badge.label}
              </Badge>
            ))}
          </div>
        )}

        {missingKeyWarning && (
          <p className="flex items-center gap-1.5 text-[11px] text-amber-700 dark:text-amber-300">
            <AlertCircle className="h-3.5 w-3.5 shrink-0" />
            该 Provider 尚未配置 API Key，请前往「系统设置」填写，或切换至内置 Mock
            / 剪贴板桥接模式。
          </p>
        )}

        {videoWarning && (
          <p className="flex items-center gap-1.5 text-[11px] text-amber-700 dark:text-amber-300">
            <AlertCircle className="h-3.5 w-3.5 shrink-0" />
            当前所选 Provider 不支持视频分析，建议切换支持原生视频或拼图视频的模型。
          </p>
        )}
      </div>

      {/* Model Selector (hidden for clipboard_bridge) */}
      {selectedProvider && selectedProvider.kind !== "clipboard_bridge" && (
        <div className="space-y-1.5">
          <Label htmlFor="workbench-model-select" className="text-xs font-medium">
            使用模型
          </Label>
          {availableModels.length > 0 ? (
            <Select
              value={selectedModel || selectedProvider.defaultModel}
              onValueChange={onModelChange}
              disabled={disabled}
            >
              <SelectTrigger
                id="workbench-model-select"
                data-testid="model-select-trigger"
                className="h-9 font-mono text-xs"
              >
                <SelectValue placeholder="选择模型" />
              </SelectTrigger>
              <SelectContent>
                {availableModels.map((modelId) => (
                  <SelectItem
                    key={modelId}
                    value={modelId}
                    className="font-mono text-xs"
                  >
                    {modelId}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          ) : (
            <Input
              id="workbench-model-select"
              value={selectedModel}
              onChange={(e) => onModelChange(e.target.value)}
              disabled={disabled}
              placeholder="输入模型标识，如 gpt-4o-mini"
              className="h-9 font-mono text-xs"
            />
          )}
        </div>
      )}
    </div>
  );
}
