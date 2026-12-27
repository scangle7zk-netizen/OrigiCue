import * as React from "react";
import {
  BookmarkPlus,
  ChevronDown,
  ChevronUp,
  Film,
  History,
  Image as ImageIcon,
  Inbox,
  Info,
  Layers,
  Loader2,
  Send,
  Sparkles,
  Tag,
  Trash2,
  Wand2,
} from "lucide-react";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { CopyButton } from "@/components/ui/copy-button";
import { Input } from "@/components/ui/input";
import { Skeleton } from "@/components/ui/skeleton";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { toAssetSrc } from "@/lib/ipc";
import { cn, formatDuration } from "@/lib/utils";
import {
  PROMPT_SOURCE_LABELS,
  PROVIDER_KIND_LABELS,
  STRUCTURED_TAG_LABELS,
  STYLE_BIASES,
  TARGET_PRESET_LABELS,
  type ReverseResult,
} from "@/types";

export interface RefinementHistoryEntry {
  id: string;
  round: number;
  instruction: string;
  createdAt: string;
  result: ReverseResult;
}

const EXTRA_TAG_LABELS: Record<string, string> = {
  ...STRUCTURED_TAG_LABELS,
  material: "材质与纹理",
  texture: "材质与肌理",
};

const QUICK_REFINEMENT_CHIPS = [
  "更强调胶片颗粒与暗部层次",
  "增强电影级广角镜头纵深感",
  "提炼为更精炼的 Midjourney 关键词",
  "补充人物微表情与服装材质细节",
];

export interface ReverseResultPanelProps {
  result: ReverseResult | null;
  analyzing: boolean;
  refining?: boolean;
  minimal?: boolean;
  history: RefinementHistoryEntry[];
  activeHistoryId: string | null;
  onSelectHistory: (id: string) => void;
  onRefine?: (instruction: string) => Promise<void>;
  onSaveClick: () => void;
  onSaveToKnowledge?: () => void;
  savingToKnowledge?: boolean;
  onClearResult?: () => void;
  canRefine?: boolean;
}

export function ReverseResultPanel({
  result,
  analyzing,
  refining = false,
  minimal = false,
  history,
  activeHistoryId,
  onSelectHistory,
  onRefine,
  onSaveClick,
  onSaveToKnowledge,
  savingToKnowledge = false,
  onClearResult,
  canRefine = true,
}: ReverseResultPanelProps) {
  const [refineInput, setRefineInput] = React.useState("");
  const [detailsExpanded, setDetailsExpanded] = React.useState(false);

  const showDetailedSections = !minimal || detailsExpanded;

  const structuredEntries = React.useMemo(() => {
    if (!result?.structuredTags) return [];
    return Object.entries(result.structuredTags).filter(
      ([, value]) => typeof value === "string" && value.trim().length > 0
    ) as Array<[string, string]>;
  }, [result]);

  const presetEntries = React.useMemo(() => {
    if (!result?.targetPresets) return [];
    return Object.entries(result.targetPresets).filter(
      ([, value]) => typeof value === "string" && value.trim().length > 0
    ) as Array<[string, string]>;
  }, [result]);

  const structuredSummaryText = React.useMemo(() => {
    return structuredEntries
      .map(([key, val]) => `${EXTRA_TAG_LABELS[key] ?? key}: ${val.trim()}`)
      .join("\n");
  }, [structuredEntries]);

  const handleSubmitRefine = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = refineInput.trim();
    if (!trimmed || !onRefine || refining || analyzing) return;
    await onRefine(trimmed);
    setRefineInput("");
  };

  if (analyzing && !result) {
    return (
      <Card data-testid="reverse-result-loading" className="h-full">
        <CardHeader className="space-y-2 pb-4">
          <Skeleton className="h-5 w-48" />
          <Skeleton className="h-4 w-72" />
        </CardHeader>
        <CardContent className="space-y-4">
          <Skeleton className="h-36 w-full rounded-xl" />
          <Skeleton className="h-28 w-full rounded-xl" />
          <Skeleton className="h-24 w-full rounded-xl" />
          <div className="grid grid-cols-2 gap-3">
            <Skeleton className="h-16 rounded-lg" />
            <Skeleton className="h-16 rounded-lg" />
          </div>
        </CardContent>
      </Card>
    );
  }

  if (!result) {
    return (
      <Card
        data-testid="reverse-result-empty"
        className="flex h-full min-h-[480px] flex-col items-center justify-center border-dashed bg-card/50 p-8 text-center"
      >
        <div className="mb-4 flex h-12 w-12 items-center justify-center rounded-2xl border border-border bg-secondary/50 text-muted-foreground">
          <Wand2 className="h-5 w-5" />
        </div>
        <h3 className="text-base font-semibold tracking-tight text-foreground">
          结构化反推结果将在此呈现
        </h3>
        <p className="mt-2 max-w-md text-xs leading-relaxed text-muted-foreground">
          在左侧导入图片或视频（支持拖拽、选择文件或 Ctrl+V
          粘贴截图），选定风格偏向与模型后开始反推。OrigiCue
          将拆解中英双语提示词、视觉要素标签与主流平台预设。
        </p>

        <div className="mt-8 grid w-full max-w-lg grid-cols-1 gap-3 text-left sm:grid-cols-3">
          {[
            {
              step: "01",
              title: "中英双语提示词",
              desc: "精准还原英文、中文与负面排除提示词，每段一键复制",
            },
            {
              step: "02",
              title: "视觉维度结构拆解",
              desc: "主体、风格、构图、光线、色彩、运镜、画质与氛围一目了然",
            },
            {
              step: "03",
              title: "对话式精修与归档",
              desc: "输入一句微调需求生成新迭代，一键存入项目库做版本管理",
            },
          ].map((item) => (
            <div
              key={item.step}
              className="rounded-lg border border-border/75 bg-background/70 p-3"
            >
              <span className="font-mono text-[10px] font-semibold text-muted-foreground">
                {item.step}
              </span>
              <p className="mt-1 text-xs font-medium text-foreground">
                {item.title}
              </p>
              <p className="mt-1 text-[11px] leading-relaxed text-muted-foreground">
                {item.desc}
              </p>
            </div>
          ))}
        </div>
      </Card>
    );
  }

  const styleMeta = STYLE_BIASES.find((s) => s.value === result.styleBias);
  const mediaSrc = toAssetSrc(result.mediaAbsolutePath);
  const thumbSrc = toAssetSrc(result.thumbnailAbsolutePath);

  return (
    <div className="space-y-4" data-testid="reverse-result-panel">
      {/* Refinement Session History Switcher */}
      {history.length > 1 && (
        <div
          data-testid="refinement-history-bar"
          className="flex flex-wrap items-center gap-1.5 rounded-xl border border-border/80 bg-card px-3.5 py-2.5"
        >
          <span className="mr-1 flex items-center gap-1.5 text-xs font-medium text-muted-foreground">
            <History className="h-3.5 w-3.5" />
            本次会话迭代（{history.length}）
          </span>
          {history.map((entry) => {
            const active = entry.id === activeHistoryId;
            return (
              <button
                key={entry.id}
                type="button"
                data-testid={`refinement-history-item-${entry.round}`}
                onClick={() => onSelectHistory(entry.id)}
                title={entry.instruction}
                className={cn(
                  "inline-flex max-w-[200px] items-center gap-1.5 rounded-md border px-2.5 py-1 text-xs transition-colors",
                  active
                    ? "border-primary bg-primary text-primary-foreground"
                    : "border-border/80 bg-background text-muted-foreground hover:bg-secondary hover:text-foreground"
                )}
              >
                <span className="font-mono text-[11px] font-semibold">
                  {entry.round === 1 ? "初始" : `精修 #${entry.round - 1}`}
                </span>
                <span className="truncate text-[11px] opacity-85">
                  {entry.round === 1 ? "首次反推" : entry.instruction}
                </span>
              </button>
            );
          })}
        </div>
      )}

      {/* Result Header Card */}
      <Card>
        <CardHeader className="pb-4">
          <div className="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
            <div className="min-w-0 space-y-2">
              <div className="flex flex-wrap items-center gap-1.5">
                <Badge
                  variant={result.providerKind === "mock" ? "warning" : "success"}
                  className="text-[11px]"
                >
                  <Sparkles className="h-3 w-3" />
                  {PROVIDER_KIND_LABELS[result.providerKind]}
                </Badge>
                <Badge variant="outline" className="font-mono text-[11px]">
                  {result.modelUsed}
                </Badge>
                <Badge variant="secondary" className="text-[11px]">
                  {PROMPT_SOURCE_LABELS[result.sourceType]}
                </Badge>
                {styleMeta && (
                  <Badge variant="accent" className="text-[11px]">
                    {styleMeta.label}
                  </Badge>
                )}
              </div>

              <CardTitle
                data-testid="reverse-result-title"
                className="text-lg leading-snug"
              >
                {result.title}
              </CardTitle>

              <CardDescription className="flex flex-wrap items-center gap-2 text-xs">
                <span>目标模型：{result.targetModel}</span>
                {result.width && result.height && (
                  <>
                    <span>·</span>
                    <span className="font-mono">
                      {result.width}×{result.height}
                    </span>
                  </>
                )}
                {result.durationSec !== null && result.durationSec > 0 && (
                  <>
                    <span>·</span>
                    <span className="font-mono">
                      {formatDuration(result.durationSec)}
                    </span>
                  </>
                )}
                <span>·</span>
                <span className="font-mono">
                  {(result.elapsedMs / 1000).toFixed(2)}s
                </span>
              </CardDescription>
            </div>

            <div className="flex shrink-0 items-center gap-1.5">
              {onClearResult && (
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  onClick={onClearResult}
                  className="gap-1 text-xs text-muted-foreground hover:text-foreground"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                  清空
                </Button>
              )}
              {onSaveToKnowledge && (
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  disabled={savingToKnowledge}
                  onClick={onSaveToKnowledge}
                  data-testid="save-reverse-to-knowledge-btn"
                  className="gap-1.5 text-xs"
                >
                  {savingToKnowledge ? (
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  ) : (
                    <Inbox className="h-3.5 w-3.5" />
                  )}
                  存入知识库
                </Button>
              )}
              <Button
                type="button"
                onClick={onSaveClick}
                data-testid="save-reverse-to-project-btn"
                className="gap-1.5"
              >
                <BookmarkPlus className="h-4 w-4" />
                存入项目
              </Button>
            </div>
          </div>
        </CardHeader>

        {result.notice && (
          <CardContent className="pt-0">
            <Alert variant="accent" className="py-2.5">
              <Info />
              <AlertDescription>{result.notice}</AlertDescription>
            </Alert>
          </CardContent>
        )}
      </Card>

      {/* Core Prompts: EN / ZH / Negative */}
      <Card>
        <CardContent className="space-y-4 p-5">
          {/* English Prompt */}
          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2">
                <span className="text-xs font-semibold text-foreground">
                  英文提示词（Prompt EN）
                </span>
                <span className="font-mono text-[11px] text-muted-foreground">
                  {result.promptEn.length} 字符
                </span>
              </div>
              <CopyButton
                text={result.promptEn}
                label="复制英文"
                data-testid="copy-prompt-en-btn"
              />
            </div>
            <div
              data-testid="reverse-prompt-en"
              className="rounded-lg border border-border/80 bg-secondary/35 p-3.5 font-mono text-xs leading-relaxed text-foreground whitespace-pre-wrap"
            >
              {result.promptEn}
            </div>
          </div>

          {/* Chinese Prompt */}
          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <span className="text-xs font-semibold text-foreground">
                中文提示词（Prompt ZH）
              </span>
              <CopyButton
                text={result.promptZh}
                label="复制中文"
                data-testid="copy-prompt-zh-btn"
              />
            </div>
            <div
              data-testid="reverse-prompt-zh"
              className="rounded-lg border border-border/80 bg-secondary/25 p-3.5 text-sm leading-relaxed text-foreground whitespace-pre-wrap"
            >
              {result.promptZh}
            </div>
          </div>

          {/* Negative Prompt */}
          {result.negativePrompt && (
            <div className="space-y-2">
              <div className="flex items-center justify-between">
                <span className="text-xs font-semibold text-foreground">
                  负面提示词（Negative Prompt）
                </span>
                <CopyButton
                  text={result.negativePrompt}
                  label="复制负面词"
                  data-testid="copy-negative-prompt-btn"
                />
              </div>
              <div
                data-testid="reverse-negative-prompt"
                className="rounded-lg border border-rose-500/20 bg-rose-500/[0.04] p-3.5 font-mono text-xs leading-relaxed text-foreground/90 whitespace-pre-wrap dark:bg-rose-500/[0.07]"
              >
                {result.negativePrompt}
              </div>
            </div>
          )}
        </CardContent>
      </Card>

      {/* Refinement Panel */}
      {onRefine && canRefine && (
        <Card data-testid="refinement-panel" className="border-primary/20">
          <CardHeader className="pb-3">
            <CardTitle className="flex items-center gap-2 text-sm">
              <Wand2 className="h-4 w-4 text-accent-foreground" />
              提示词精修面板
            </CardTitle>
            <CardDescription className="text-xs">
              基于当前反推结果输入一句补充要求，生成迭代新版本，并可在上方随时切换历史迭代对比。
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-3">
            <form onSubmit={(e) => void handleSubmitRefine(e)} className="flex gap-2">
              <Input
                value={refineInput}
                onChange={(e) => setRefineInput(e.target.value)}
                disabled={refining || analyzing}
                data-testid="refinement-input"
                placeholder="例如：更强调胶片颗粒与暖色逆光，镜头更贴近主体..."
                className="h-9 flex-1 text-xs"
              />
              <Button
                type="submit"
                size="sm"
                disabled={refining || analyzing || !refineInput.trim()}
                data-testid="refinement-submit-btn"
                className="h-9 gap-1.5 px-3.5 text-xs"
              >
                {refining ? (
                  <>
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    精修中...
                  </>
                ) : (
                  <>
                    <Send className="h-3.5 w-3.5" />
                    生成精修版
                  </>
                )}
              </Button>
            </form>

            <div className="flex flex-wrap items-center gap-1.5">
              <span className="text-[11px] text-muted-foreground">
                快捷灵感：
              </span>
              {QUICK_REFINEMENT_CHIPS.map((chip) => (
                <button
                  key={chip}
                  type="button"
                  disabled={refining || analyzing}
                  onClick={() => setRefineInput(chip)}
                  className="rounded-full border border-border/80 bg-secondary/40 px-2.5 py-0.5 text-[11px] text-muted-foreground transition-colors hover:border-foreground/30 hover:text-foreground disabled:opacity-50"
                >
                  {chip}
                </button>
              ))}
            </div>
          </CardContent>
        </Card>
      )}

      {/* Minimal Mode Collapse Toggle for Structured Tags & Platform Presets */}
      {minimal &&
        (structuredEntries.length > 0 ||
          result.tags.length > 0 ||
          presetEntries.length > 0 ||
          Boolean(mediaSrc)) && (
          <div className="flex justify-center">
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={() => setDetailsExpanded((prev) => !prev)}
              data-testid="minimal-expand-details-btn"
              className="h-8 gap-1.5 text-xs text-muted-foreground"
            >
              {detailsExpanded ? (
                <>
                  <ChevronUp className="h-3.5 w-3.5" />
                  收起详细标签与平台预设
                </>
              ) : (
                <>
                  <ChevronDown className="h-3.5 w-3.5" />
                  展开详细标签与平台预设
                </>
              )}
            </Button>
          </div>
        )}

      {/* Structured Tags & Keywords */}
      {showDetailedSections &&
        (structuredEntries.length > 0 || result.tags.length > 0) && (
        <Card data-testid="structured-tags-card">
          <CardHeader className="pb-3">
            <div className="flex items-center justify-between">
              <CardTitle className="flex items-center gap-2 text-sm">
                <Tag className="h-4 w-4 text-muted-foreground" />
                分类标签与视觉要素拆解
              </CardTitle>
              {structuredSummaryText && (
                <CopyButton text={structuredSummaryText} label="复制全部拆解" />
              )}
            </div>
          </CardHeader>
          <CardContent className="space-y-4">
            {structuredEntries.length > 0 && (
              <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
                {structuredEntries.map(([key, value]) => (
                  <div
                    key={key}
                    className="flex flex-col justify-between rounded-lg border border-border/75 bg-secondary/20 p-3 transition-colors hover:border-border"
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="text-[11px] font-medium text-muted-foreground">
                        {EXTRA_TAG_LABELS[key] ?? key}
                      </span>
                      <CopyButton text={value} label="复制" />
                    </div>
                    <p className="mt-1 text-xs leading-relaxed text-foreground">
                      {value}
                    </p>
                  </div>
                ))}
              </div>
            )}

            {result.tags.length > 0 && (
              <div className="flex flex-wrap items-center gap-1.5 pt-1">
                {result.tags.map((tag) => (
                  <Badge
                    key={tag}
                    variant="secondary"
                    className="px-2.5 py-0.5 text-[11px] font-normal"
                  >
                    # {tag}
                  </Badge>
                ))}
              </div>
            )}
          </CardContent>
        </Card>
      )}

      {/* Target Platform Presets */}
      {showDetailedSections && presetEntries.length > 0 && (
        <Card data-testid="target-presets-card">
          <CardHeader className="pb-3">
            <CardTitle className="flex items-center gap-2 text-sm">
              <Layers className="h-4 w-4 text-muted-foreground" />
              目标平台预设（Midjourney / Stable Diffusion / Sora / Veo）
            </CardTitle>
            <CardDescription className="text-xs">
              已按主流图像/视频模型的提示词语法自动改写，点击即可复制使用。
            </CardDescription>
          </CardHeader>
          <CardContent>
            <Tabs defaultValue={presetEntries[0]?.[0]}>
              <TabsList className="flex h-auto w-full flex-wrap justify-start gap-1">
                {presetEntries.map(([key]) => (
                  <TabsTrigger key={key} value={key}>
                    {TARGET_PRESET_LABELS[key] ?? key}
                  </TabsTrigger>
                ))}
              </TabsList>

              {presetEntries.map(([key, presetValue]) => (
                <TabsContent key={key} value={key} className="space-y-2">
                  <div className="flex items-center justify-between">
                    <span className="text-xs font-medium text-muted-foreground">
                      {TARGET_PRESET_LABELS[key] ?? key} 预设语法
                    </span>
                    <CopyButton text={presetValue} label="复制预设" />
                  </div>
                  <div className="rounded-lg border border-border/80 bg-secondary/35 p-3.5 font-mono text-xs leading-relaxed text-foreground whitespace-pre-wrap">
                    {presetValue}
                  </div>
                </TabsContent>
              ))}
            </Tabs>
          </CardContent>
        </Card>
      )}

      {/* Archived Media Preview */}
      {showDetailedSections && mediaSrc && (
        <Card>
          <CardHeader className="pb-3">
            <CardTitle className="flex items-center gap-2 text-sm">
              {result.modality === "VIDEO" ? (
                <Film className="h-4 w-4 text-muted-foreground" />
              ) : (
                <ImageIcon className="h-4 w-4 text-muted-foreground" />
              )}
              绑定素材参考
            </CardTitle>
          </CardHeader>
          <CardContent>
            {result.modality === "VIDEO" ? (
              <div className="overflow-hidden rounded-lg border border-border/80 bg-black">
                <video
                  src={mediaSrc}
                  poster={thumbSrc}
                  controls
                  playsInline
                  className="max-h-[240px] w-full object-contain"
                />
              </div>
            ) : (
              <div className="overflow-hidden rounded-lg border border-border/80 bg-muted/35">
                <img
                  src={mediaSrc}
                  alt={result.title}
                  className="max-h-[240px] w-full object-contain"
                />
              </div>
            )}
          </CardContent>
        </Card>
      )}
    </div>
  );
}
