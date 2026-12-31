import * as React from "react";
import {
  AlertCircle,
  CheckCircle2,
  ClipboardCheck,
  ClipboardCopy,
  ClipboardList,
  GitBranch,
  Loader2,
  Sparkles,
  Square,
} from "lucide-react";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { CopyButton } from "@/components/ui/copy-button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Progress } from "@/components/ui/progress";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { Textarea } from "@/components/ui/textarea";
import { useTauriEvent } from "@/hooks/use-tauri-event";
import { useToast } from "@/hooks/use-toast";
import { readTextFromClipboard } from "@/lib/clipboard";
import { formatIpcError, ipc, normalizeIpcError } from "@/lib/ipc";
import { getOrganizeProviders } from "@/lib/knowledge";
import { generateRequestId } from "@/lib/utils";
import { useAppStore } from "@/stores/app-store";
import {
  BOARD_MAP_EDGE_TYPE_LABELS,
  IPC_EVENTS,
  type BoardAiProgressEvent,
  type BoardMapDetail,
  type ClipboardBoardAiPackage,
  type GeneratedBoardMapDraft,
} from "@/types";

export interface AiGenerateMapDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  boardId: string;
  currentMapId: string | null;
  currentMapName: string | null;
  existingTitles: Set<string>;
  onApplied: (mapDetail: BoardMapDetail) => Promise<void>;
}

export function AiGenerateMapDialog({
  open,
  onOpenChange,
  boardId,
  currentMapId,
  currentMapName,
  existingTitles,
  onApplied,
}: AiGenerateMapDialogProps) {
  const { settings, providers } = useAppStore();
  const { toast } = useToast();

  const availableProviders = React.useMemo(
    () => getOrganizeProviders(providers, settings.enableExperimentalCliBridge),
    [providers, settings.enableExperimentalCliBridge]
  );

  const [prompt, setPrompt] = React.useState("");
  const [providerId, setProviderId] = React.useState(
    settings.defaultOrganizeProviderId
  );
  const [model, setModel] = React.useState(settings.defaultOrganizeModel);
  const [includeExistingItems, setIncludeExistingItems] = React.useState(true);

  const [generating, setGenerating] = React.useState(false);
  const [activeRequestId, setActiveRequestId] = React.useState<string | null>(
    null
  );
  const [progress, setProgress] = React.useState<BoardAiProgressEvent | null>(
    null
  );
  const [errorMsg, setErrorMsg] = React.useState<string | null>(null);

  // Clipboard bridge states
  const [clipPkg, setClipPkg] = React.useState<ClipboardBoardAiPackage | null>(
    null
  );
  const [clipRawText, setClipRawText] = React.useState("");
  const [clipParsing, setClipParsing] = React.useState(false);

  // Preview confirmation state
  const [draft, setDraft] = React.useState<GeneratedBoardMapDraft | null>(null);
  const [checkedItemTempIds, setCheckedItemTempIds] = React.useState<
    Set<string>
  >(() => new Set());
  const [applyTarget, setApplyTarget] = React.useState<"new" | "append" | "replace">(
    "new"
  );
  const [applying, setApplying] = React.useState(false);

  React.useEffect(() => {
    if (!open) return;
    setPrompt("");
    setErrorMsg(null);
    setProgress(null);
    setClipPkg(null);
    setClipRawText("");
    setDraft(null);
    setCheckedItemTempIds(new Set());
    setApplyTarget("new");

    const defProv =
      availableProviders.find(
        (p) => p.id === settings.defaultOrganizeProviderId
      ) ?? availableProviders[0];
    setProviderId(defProv?.id ?? settings.defaultOrganizeProviderId);
    setModel(
      defProv?.id === settings.defaultOrganizeProviderId
        ? settings.defaultOrganizeModel
        : (defProv?.defaultModel ?? settings.defaultOrganizeModel)
    );
  }, [
    open,
    availableProviders,
    settings.defaultOrganizeProviderId,
    settings.defaultOrganizeModel,
  ]);

  useTauriEvent(
    IPC_EVENTS.BOARD_AI_PROGRESS,
    (payload) => {
      if (payload.target !== "map") return;
      if (activeRequestId && payload.requestId !== activeRequestId) return;
      setProgress(payload);
    },
    generating
  );

  const selectedProvider = availableProviders.find((p) => p.id === providerId);
  const isClipboardMode = selectedProvider?.kind === "clipboard_bridge";

  const hydrateDraftPreview = (nextDraft: GeneratedBoardMapDraft) => {
    setDraft(nextDraft);
    setCheckedItemTempIds(new Set(nextDraft.items.map((it) => it.tempId)));
  };

  const handleGenerate = async () => {
    if (!prompt.trim()) {
      toast({ title: "请输入系列名称与生成要求", variant: "warning" });
      return;
    }

    const requestId = generateRequestId("bmap");
    setActiveRequestId(requestId);
    setGenerating(true);
    setErrorMsg(null);
    setProgress({
      requestId,
      target: "map",
      stage: "preparing",
      progress: 12,
      message: "正在生成系列导图骨架（阶段分组、条目与关系连线）...",
    });

    try {
      const outcome = await ipc.aiGenerateBoardMap({
        requestId,
        boardId,
        prompt: prompt.trim(),
        providerId,
        model: model.trim() || undefined,
        includeExistingItems,
      });
      hydrateDraftPreview(outcome.draft);
      toast({
        title: "导图骨架已生成，请预览确认",
        description: `包含 ${outcome.draft.groups.length} 个分组、${outcome.draft.items.length} 个条目与 ${outcome.draft.edges.length} 条连线`,
        variant: "success",
      });
    } catch (err) {
      const normalized = normalizeIpcError(err);
      if (normalized.code === "CANCELLED") {
        toast({ title: "已取消生成", variant: "default" });
      } else {
        setErrorMsg(normalized.message);
      }
    } finally {
      setGenerating(false);
      setActiveRequestId(null);
      setProgress(null);
    }
  };

  const handleCancel = async () => {
    if (!activeRequestId) return;
    await ipc.cancelBoardAiGeneration(activeRequestId).catch(() => {});
  };

  const handlePrepareClipboard = async () => {
    if (!prompt.trim()) {
      toast({ title: "请先输入系列名称与要求", variant: "warning" });
      return;
    }
    try {
      const pkg = await ipc.prepareClipboardBoardAiPackage({
        target: "map",
        boardId,
        prompt: prompt.trim(),
        copyToClipboard: true,
      });
      setClipPkg(pkg);
      toast({ title: "导图生成指令已复制到剪贴板", variant: "success" });
    } catch (err) {
      toast({
        title: "生成指令失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleParseClipboard = async (overrideText?: string) => {
    const raw = (overrideText ?? clipRawText).trim();
    if (!raw) {
      setErrorMsg("请先粘贴外部 AI 返回的导图 JSON。");
      return;
    }
    setClipParsing(true);
    setErrorMsg(null);
    try {
      const res = await ipc.parseClipboardBoardAiResponse({
        target: "map",
        boardId,
        rawText: raw,
      });
      if (res.mapDraft) {
        hydrateDraftPreview(res.mapDraft);
        toast({ title: "解析成功，请预览确认应用", variant: "success" });
      } else {
        setErrorMsg("未能解析出导图草稿，请检查 JSON 结构。");
      }
    } catch (err) {
      const normalized = normalizeIpcError(err);
      if (!clipRawText.trim() && normalized.rawOutput) {
        setClipRawText(normalized.rawOutput);
      }
      setErrorMsg(normalized.message);
    } finally {
      setClipParsing(false);
    }
  };

  const toggleItemChecked = (tempId: string) => {
    setCheckedItemTempIds((prev) => {
      const next = new Set(prev);
      if (next.has(tempId)) next.delete(tempId);
      else next.add(tempId);
      return next;
    });
  };

  const handleApplyDraft = async () => {
    if (!draft) return;
    const keptItems = draft.items.filter((it) =>
      checkedItemTempIds.has(it.tempId)
    );
    const keptTempIds = new Set<string>([
      ...draft.groups.map((g) => g.tempId),
      ...keptItems.map((it) => it.tempId),
      ...draft.notes.map((n) => n.tempId),
    ]);
    const filteredDraft: GeneratedBoardMapDraft = {
      ...draft,
      items: keptItems,
      edges: draft.edges.filter(
        (e) =>
          keptTempIds.has(e.sourceTempId) && keptTempIds.has(e.targetTempId)
      ),
    };

    setApplying(true);
    try {
      const applied = await ipc.applyGeneratedBoardMap({
        boardId,
        targetMapId: applyTarget === "new" ? null : currentMapId,
        draft: filteredDraft,
        replaceExisting: applyTarget === "replace",
      });
      toast({
        title: `已应用导图「${applied.map.name}」并自动排版`,
        variant: "success",
      });
      await onApplied(applied);
      onOpenChange(false);
    } catch (err) {
      toast({
        title: "应用导图失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setApplying(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={(next) => !generating && onOpenChange(next)}>
      <DialogContent
        data-testid="ai-generate-map-dialog"
        className="max-h-[90vh] max-w-2xl overflow-y-auto"
      >
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <GitBranch className="h-4 w-4 text-accent-foreground" />
            AI 生成系列导图骨架
          </DialogTitle>
          <DialogDescription>
            输入系列名称或观看路线要求，先预览确认分组、条目（自动复用同名条目）、备注与连线，再一键写入画布并自动排版。
          </DialogDescription>
        </DialogHeader>

        <div className="space-y-4">
          <div className="space-y-1.5">
            <Label htmlFor="ai-map-prompt-input">系列名称与导图要求</Label>
            <Textarea
              id="ai-map-prompt-input"
              data-testid="ai-map-prompt-input"
              value={prompt}
              disabled={generating}
              onChange={(e) => setPrompt(e.target.value)}
              rows={3}
              placeholder="例如：帮我整理「魔戒 + 霍比特人」中土世界观电影推荐观看顺序导图，按三部曲阶段分组并标出前传/续作关系"
              className="text-xs"
            />
          </div>

          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <div className="space-y-1.5">
              <Label>生成引擎</Label>
              <Select
                value={providerId}
                disabled={generating}
                onValueChange={(id) => {
                  setProviderId(id);
                  const found = availableProviders.find((p) => p.id === id);
                  if (found) setModel(found.defaultModel);
                }}
              >
                <SelectTrigger className="h-9 text-xs">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {availableProviders.map((p) => (
                    <SelectItem key={p.id} value={p.id}>
                      {p.name}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>

            {!isClipboardMode && (
              <div className="space-y-1.5">
                <Label>使用模型</Label>
                <Input
                  value={model}
                  disabled={generating}
                  onChange={(e) => setModel(e.target.value)}
                  className="h-9 font-mono text-xs"
                />
              </div>
            )}
          </div>

          <div className="flex items-center justify-between rounded-lg border border-border/80 bg-secondary/20 px-3 py-2">
            <Label htmlFor="ai-map-include-existing" className="text-xs">
              参考面板已有条目以优先复用（避免重复建卡）
            </Label>
            <Switch
              id="ai-map-include-existing"
              disabled={generating}
              checked={includeExistingItems}
              onCheckedChange={setIncludeExistingItems}
            />
          </div>

          {isClipboardMode ? (
            <div className="space-y-3 rounded-lg border border-accent-foreground/25 bg-accent/15 p-3">
              <div className="flex flex-wrap items-center gap-2">
                <Button
                  type="button"
                  size="sm"
                  onClick={() => void handlePrepareClipboard()}
                  data-testid="clipboard-map-prepare-btn"
                  className="h-8 gap-1.5 text-xs"
                >
                  <ClipboardCopy className="h-3.5 w-3.5" />
                  复制导图生成指令
                </Button>
                {clipPkg && (
                  <CopyButton text={clipPkg.promptText} label="重新复制" />
                )}
              </div>

              <div className="space-y-1.5">
                <div className="flex items-center justify-between">
                  <Label className="flex items-center gap-1 text-xs">
                    <ClipboardList className="h-3.5 w-3.5" />
                    粘贴外部 AI 返回的导图 JSON
                  </Label>
                  <Button
                    type="button"
                    variant="ghost"
                    size="sm"
                    disabled={clipParsing}
                    onClick={() => {
                      void readTextFromClipboard().then((txt) => {
                        if (txt.trim()) {
                          setClipRawText(txt);
                          void handleParseClipboard(txt);
                        }
                      });
                    }}
                    className="h-6 gap-1 px-2 text-[11px]"
                  >
                    <ClipboardCheck className="h-3 w-3" />
                    读取剪贴板解析
                  </Button>
                </div>
                <Textarea
                  value={clipRawText}
                  onChange={(e) => setClipRawText(e.target.value)}
                  rows={4}
                  placeholder="粘贴导图 JSON 后点击解析..."
                  className="font-mono text-xs"
                />
                <div className="flex justify-end">
                  <Button
                    type="button"
                    size="sm"
                    disabled={clipParsing || !clipRawText.trim()}
                    onClick={() => void handleParseClipboard()}
                    data-testid="clipboard-map-parse-btn"
                    className="h-8 gap-1 text-xs"
                  >
                    {clipParsing && (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    )}
                    解析导图草稿
                  </Button>
                </div>
              </div>
            </div>
          ) : (
            <div className="flex items-center gap-2">
              <Button
                type="button"
                size="sm"
                disabled={generating || !prompt.trim()}
                onClick={() => void handleGenerate()}
                data-testid="ai-generate-map-start-btn"
                className="h-9 gap-1.5 text-xs"
              >
                {generating ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <Sparkles className="h-3.5 w-3.5" />
                )}
                {generating ? "正在生成导图草稿..." : "生成导图预览"}
              </Button>
              {generating && (
                <Button
                  type="button"
                  variant="destructive"
                  size="sm"
                  onClick={() => void handleCancel()}
                  data-testid="ai-generate-map-cancel-btn"
                  className="h-9 gap-1 text-xs"
                >
                  <Square className="h-3.5 w-3.5" />
                  取消
                </Button>
              )}
            </div>
          )}

          {generating && progress && (
            <div className="space-y-1.5 rounded-lg border border-border/80 bg-secondary/35 p-3">
              <div className="flex items-center justify-between text-xs">
                <span>{progress.message}</span>
                <span className="font-mono text-[11px]">
                  {Math.round(progress.progress)}%
                </span>
              </div>
              <Progress value={progress.progress} />
            </div>
          )}

          {errorMsg && (
            <Alert variant="destructive">
              <AlertCircle />
              <AlertDescription className="text-xs">{errorMsg}</AlertDescription>
            </Alert>
          )}

          {/* Preview & Confirm Panel */}
          {draft && (
            <div
              data-testid="ai-map-preview-panel"
              className="space-y-3 rounded-xl border border-emerald-500/35 bg-emerald-500/[0.04] p-4"
            >
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-1.5 text-xs font-semibold text-emerald-700 dark:text-emerald-300">
                  <CheckCircle2 className="h-4 w-4" />
                  导图预览确认：{draft.name}
                </div>
                <div className="flex flex-wrap gap-1.5">
                  <Badge variant="secondary" className="text-[10px]">
                    {draft.groups.length} 分组
                  </Badge>
                  <Badge variant="secondary" className="text-[10px]">
                    {checkedItemTempIds.size}/{draft.items.length} 条目
                  </Badge>
                  <Badge variant="secondary" className="text-[10px]">
                    {draft.notes.length} 备注
                  </Badge>
                  <Badge variant="secondary" className="text-[10px]">
                    {draft.edges.length} 连线
                  </Badge>
                </div>
              </div>

              {draft.groups.length > 0 && (
                <div className="space-y-1">
                  <span className="text-[11px] font-medium text-muted-foreground">
                    阶段分组：
                  </span>
                  <div className="flex flex-wrap gap-1.5">
                    {draft.groups.map((g) => (
                      <Badge key={g.tempId} variant="outline" className="text-[10px]">
                        <span
                          className="h-2 w-2 rounded-full"
                          style={{ backgroundColor: g.color || "#6366f1" }}
                        />
                        {g.label}
                      </Badge>
                    ))}
                  </div>
                </div>
              )}

              {/* Checkable Items with Existing Title Reuse Indicator */}
              <div className="space-y-1">
                <span className="text-[11px] font-medium text-muted-foreground">
                  将写入的条目（勾选要保留的条目）：
                </span>
                <div className="max-h-40 space-y-1 overflow-y-auto rounded-lg border border-border/75 bg-card p-2">
                  {draft.items.map((it) => {
                    const checked = checkedItemTempIds.has(it.tempId);
                    const isReuse =
                      Boolean(it.existingItemId) ||
                      existingTitles.has(it.title.trim().toLowerCase());
                    return (
                      <label
                        key={it.tempId}
                        className="flex cursor-pointer items-center justify-between gap-2 rounded px-2 py-1 text-xs hover:bg-secondary/40"
                      >
                        <span className="flex min-w-0 items-center gap-2">
                          <input
                            type="checkbox"
                            checked={checked}
                            onChange={() => toggleItemChecked(it.tempId)}
                            className="h-3.5 w-3.5 accent-primary"
                          />
                          <span className="truncate font-medium text-foreground">
                            {it.title}
                          </span>
                        </span>
                        <Badge
                          variant={isReuse ? "success" : "secondary"}
                          className="shrink-0 px-1.5 py-0 text-[10px]"
                        >
                          {isReuse ? "复用同名条目" : "新建条目"}
                        </Badge>
                      </label>
                    );
                  })}
                </div>
              </div>

              {draft.edges.length > 0 && (
                <div className="space-y-1">
                  <span className="text-[11px] font-medium text-muted-foreground">
                    关系连线预览（前 6 条）：
                  </span>
                  <div className="flex flex-wrap gap-1.5">
                    {draft.edges.slice(0, 6).map((e, idx) => (
                      <Badge
                        key={`${e.sourceTempId}-${e.targetTempId}-${idx}`}
                        variant="outline"
                        className="text-[10px] font-normal"
                      >
                        {e.label || BOARD_MAP_EDGE_TYPE_LABELS[e.edgeType]}
                      </Badge>
                    ))}
                  </div>
                </div>
              )}

              {/* Apply Destination */}
              <div className="flex flex-wrap items-center gap-2 pt-1">
                <Button
                  type="button"
                  size="sm"
                  variant={applyTarget === "new" ? "default" : "outline"}
                  onClick={() => setApplyTarget("new")}
                  className="h-7 text-[11px]"
                >
                  新建独立导图
                </Button>
                {currentMapId && (
                  <>
                    <Button
                      type="button"
                      size="sm"
                      variant={applyTarget === "append" ? "default" : "outline"}
                      onClick={() => setApplyTarget("append")}
                      className="h-7 text-[11px]"
                    >
                      追加到「{currentMapName}」
                    </Button>
                    <Button
                      type="button"
                      size="sm"
                      variant={applyTarget === "replace" ? "default" : "outline"}
                      onClick={() => setApplyTarget("replace")}
                      className="h-7 text-[11px]"
                    >
                      覆盖当前导图
                    </Button>
                  </>
                )}
              </div>

              <DialogFooter>
                <Button
                  type="button"
                  size="sm"
                  disabled={applying || checkedItemTempIds.size === 0}
                  onClick={() => void handleApplyDraft()}
                  data-testid="ai-map-apply-confirm-btn"
                  className="gap-1.5"
                >
                  {applying && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
                  确认写入画布并自动排版
                </Button>
              </DialogFooter>
            </div>
          )}
        </div>

        {!draft && (
          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={() => onOpenChange(false)}
              disabled={generating}
            >
              关闭
            </Button>
          </DialogFooter>
        )}
      </DialogContent>
    </Dialog>
  );
}
