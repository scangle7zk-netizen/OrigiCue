import * as React from "react";
import {
  AlertCircle,
  CheckCircle2,
  ClipboardCheck,
  ClipboardCopy,
  ClipboardList,
  LayoutGrid,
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
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Textarea } from "@/components/ui/textarea";
import { useTauriEvent } from "@/hooks/use-tauri-event";
import { useToast } from "@/hooks/use-toast";
import { BOARD_COLOR_PALETTE } from "@/lib/boards";
import { readTextFromClipboard } from "@/lib/clipboard";
import { formatIpcError, ipc, normalizeIpcError } from "@/lib/ipc";
import { getOrganizeProviders } from "@/lib/knowledge";
import { cn, generateRequestId } from "@/lib/utils";
import { useAppStore } from "@/stores/app-store";
import {
  BOARD_FIELD_TYPE_LABELS,
  IPC_EVENTS,
  type BoardAiProgressEvent,
  type BoardDetail,
  type BoardTemplate,
  type BoardTemplateId,
  type ClipboardBoardAiPackage,
  type GeneratedBoardSchema,
} from "@/types";

export interface CreateBoardDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onCreated: (board: BoardDetail) => void;
}

export function CreateBoardDialog({
  open,
  onOpenChange,
  onCreated,
}: CreateBoardDialogProps) {
  const { settings, providers } = useAppStore();
  const { toast } = useToast();

  const [tab, setTab] = React.useState<"template" | "ai">("template");
  const [templates, setTemplates] = React.useState<BoardTemplate[]>([]);
  const [selectedTemplateId, setSelectedTemplateId] =
    React.useState<BoardTemplateId>("movies");
  const [name, setName] = React.useState("");
  const [description, setDescription] = React.useState("");
  const [color, setColor] = React.useState<string>(BOARD_COLOR_PALETTE[0]);
  const [creating, setCreating] = React.useState(false);

  // AI Schema generation states
  const availableProviders = React.useMemo(
    () => getOrganizeProviders(providers, settings.enableExperimentalCliBridge),
    [providers, settings.enableExperimentalCliBridge]
  );
  const [aiPrompt, setAiPrompt] = React.useState("");
  const [aiProviderId, setAiProviderId] = React.useState(
    settings.defaultOrganizeProviderId
  );
  const [aiModel, setAiModel] = React.useState(settings.defaultOrganizeModel);
  const [generating, setGenerating] = React.useState(false);
  const [activeRequestId, setActiveRequestId] = React.useState<string | null>(
    null
  );
  const [aiProgress, setAiProgress] =
    React.useState<BoardAiProgressEvent | null>(null);
  const [aiError, setAiError] = React.useState<string | null>(null);

  // Clipboard bridge states
  const [clipPkg, setClipPkg] = React.useState<ClipboardBoardAiPackage | null>(
    null
  );
  const [clipRawText, setClipRawText] = React.useState("");
  const [clipParsing, setClipParsing] = React.useState(false);

  // Generated schema preview & tweak
  const [generatedSchema, setGeneratedSchema] =
    React.useState<GeneratedBoardSchema | null>(null);
  const [includeSampleItems, setIncludeSampleItems] = React.useState(true);

  React.useEffect(() => {
    if (!open) return;
    setTab("template");
    setAiPrompt("");
    setAiError(null);
    setAiProgress(null);
    setClipPkg(null);
    setClipRawText("");
    setGeneratedSchema(null);
    setIncludeSampleItems(true);

    const defProv =
      availableProviders.find(
        (p) => p.id === settings.defaultOrganizeProviderId
      ) ?? availableProviders[0];
    setAiProviderId(defProv?.id ?? settings.defaultOrganizeProviderId);
    setAiModel(
      defProv?.id === settings.defaultOrganizeProviderId
        ? settings.defaultOrganizeModel
        : (defProv?.defaultModel ?? settings.defaultOrganizeModel)
    );

    let cancelled = false;
    void ipc
      .listBoardTemplates()
      .then((list) => {
        if (cancelled) return;
        setTemplates(list);
        const first = list[0];
        if (first) {
          setSelectedTemplateId(first.id);
          setName(first.name);
          setDescription(first.description);
          setColor(first.color || BOARD_COLOR_PALETTE[0]);
        }
      })
      .catch(() => {
        if (!cancelled) setTemplates([]);
      });

    return () => {
      cancelled = true;
    };
  }, [
    open,
    availableProviders,
    settings.defaultOrganizeProviderId,
    settings.defaultOrganizeModel,
  ]);

  useTauriEvent(
    IPC_EVENTS.BOARD_AI_PROGRESS,
    (payload) => {
      if (payload.target !== "schema") return;
      if (activeRequestId && payload.requestId !== activeRequestId) return;
      setAiProgress(payload);
    },
    generating
  );

  const selectedTemplate = React.useMemo(
    () => templates.find((t) => t.id === selectedTemplateId) ?? null,
    [templates, selectedTemplateId]
  );

  const selectedAiProvider = availableProviders.find(
    (p) => p.id === aiProviderId
  );
  const isClipboardMode = selectedAiProvider?.kind === "clipboard_bridge";

  const handleSelectTemplate = (tpl: BoardTemplate) => {
    setSelectedTemplateId(tpl.id);
    setName(tpl.name);
    setDescription(tpl.description);
    setColor(tpl.color || BOARD_COLOR_PALETTE[0]);
  };

  const handleCreateFromTemplate = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim()) {
      toast({ title: "请输入面板名称", variant: "warning" });
      return;
    }
    setCreating(true);
    try {
      const created = await ipc.createBoard({
        name: name.trim(),
        description: description.trim(),
        icon: selectedTemplate?.icon ?? "layout",
        color,
        templateId: selectedTemplateId,
        defaultView: selectedTemplate?.defaultView ?? "cards",
        fields: selectedTemplate?.fields,
      });
      toast({ title: `已创建面板「${created.name}」`, variant: "success" });
      onCreated(created);
      onOpenChange(false);
    } catch (err) {
      toast({
        title: "创建面板失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setCreating(false);
    }
  };

  const handleAiGenerateSchema = async () => {
    if (!aiPrompt.trim()) {
      toast({ title: "请先描述您想创建的面板主题", variant: "warning" });
      return;
    }
    const requestId = generateRequestId("bschema");
    setActiveRequestId(requestId);
    setGenerating(true);
    setAiError(null);
    setAiProgress({
      requestId,
      target: "schema",
      stage: "preparing",
      progress: 12,
      message: "正在生成自定义面板结构与字段方案...",
    });

    try {
      const outcome = await ipc.aiGenerateBoardSchema({
        requestId,
        prompt: aiPrompt.trim(),
        providerId: aiProviderId,
        model: aiModel.trim() || undefined,
      });
      setGeneratedSchema(outcome.schema);
      toast({
        title: "面板结构方案已生成",
        description: `共包含 ${outcome.schema.fields.length} 个自定义字段，确认后即可建面板。`,
        variant: "success",
      });
    } catch (err) {
      const normalized = normalizeIpcError(err);
      if (normalized.code === "CANCELLED") {
        toast({ title: "已取消生成", variant: "default" });
      } else {
        setAiError(normalized.message);
      }
    } finally {
      setGenerating(false);
      setActiveRequestId(null);
      setAiProgress(null);
    }
  };

  const handleCancelAi = async () => {
    if (!activeRequestId) return;
    await ipc.cancelBoardAiGeneration(activeRequestId).catch(() => {});
  };

  const handlePrepareClipboard = async () => {
    if (!aiPrompt.trim()) {
      toast({ title: "请先描述您想创建的面板主题", variant: "warning" });
      return;
    }
    try {
      const pkg = await ipc.prepareClipboardBoardAiPackage({
        target: "schema",
        prompt: aiPrompt.trim(),
        copyToClipboard: true,
      });
      setClipPkg(pkg);
      toast({
        title: "面板生成指令已复制到剪贴板",
        variant: "success",
      });
    } catch (err) {
      toast({
        title: "准备指令失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleParseClipboard = async (overrideText?: string) => {
    const raw = (overrideText ?? clipRawText).trim();
    if (!raw) {
      setAiError("请先粘贴外部 AI 返回的 JSON 内容。");
      return;
    }
    setClipParsing(true);
    setAiError(null);
    try {
      const res = await ipc.parseClipboardBoardAiResponse({
        target: "schema",
        rawText: raw,
      });
      if (res.schema) {
        setGeneratedSchema(res.schema);
        toast({ title: "解析成功，请确认面板结构", variant: "success" });
      } else {
        setAiError("未能从回复中解析出面板结构，请检查 JSON 格式。");
      }
    } catch (err) {
      const normalized = normalizeIpcError(err);
      if (!clipRawText.trim() && normalized.rawOutput) {
        setClipRawText(normalized.rawOutput);
      }
      setAiError(normalized.message);
    } finally {
      setClipParsing(false);
    }
  };

  const handleConfirmCreateFromSchema = async () => {
    if (!generatedSchema) return;
    setCreating(true);
    try {
      const created = await ipc.createBoard({
        name: generatedSchema.name.trim() || "AI 自定义面板",
        description: generatedSchema.description,
        icon: generatedSchema.icon || "layout",
        color: generatedSchema.color || BOARD_COLOR_PALETTE[0],
        templateId: null,
        defaultView: generatedSchema.defaultView || "cards",
        fields: generatedSchema.fields,
      });

      if (includeSampleItems && generatedSchema.sampleItems.length > 0) {
        for (let idx = 0; idx < generatedSchema.sampleItems.length; idx++) {
          const sample = generatedSchema.sampleItems[idx];
          if (!sample) continue;
          await ipc.createBoardItem({
            boardId: created.id,
            title: sample.title,
            subtitle: sample.subtitle,
            summary: sample.summary,
            fieldValues: sample.fieldValues,
            tags: sample.tags,
            sortOrder: idx,
          });
        }
      }

      const refreshed = await ipc.getBoard(created.id);
      toast({
        title: `已创建面板「${refreshed.name}」`,
        variant: "success",
      });
      onCreated(refreshed);
      onOpenChange(false);
    } catch (err) {
      toast({
        title: "创建面板失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setCreating(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={(next) => !generating && onOpenChange(next)}>
      <DialogContent
        data-testid="create-board-dialog"
        className="max-h-[90vh] max-w-2xl overflow-y-auto"
      >
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <LayoutGrid className="h-4 w-4 text-accent-foreground" />
            新建 DIY 面板
          </DialogTitle>
          <DialogDescription>
            选择预置模板快速开始，或用一句话让 AI 为您设计专属字段与示例条目。
          </DialogDescription>
        </DialogHeader>

        <Tabs
          value={tab}
          onValueChange={(v) => setTab(v as "template" | "ai")}
          className="space-y-4"
        >
          <TabsList className="grid w-full grid-cols-2">
            <TabsTrigger value="template" data-testid="create-board-tab-template">
              <LayoutGrid className="h-3.5 w-3.5" />
              预置模板起步
            </TabsTrigger>
            <TabsTrigger value="ai" data-testid="create-board-tab-ai">
              <Sparkles className="h-3.5 w-3.5" />
              AI 一句话生成结构
            </TabsTrigger>
          </TabsList>

          {/* Tab 1: Templates */}
          <TabsContent value="template">
            <form
              onSubmit={(e) => void handleCreateFromTemplate(e)}
              className="space-y-4"
            >
              <div
                className="grid grid-cols-1 gap-2.5 sm:grid-cols-2"
                data-testid="board-templates-grid"
              >
                {templates.map((tpl) => {
                  const active = selectedTemplateId === tpl.id;
                  return (
                    <button
                      key={tpl.id}
                      type="button"
                      data-testid={`board-template-${tpl.id}`}
                      onClick={() => handleSelectTemplate(tpl)}
                      className={cn(
                        "rounded-xl border p-3 text-left transition-all",
                        active
                          ? "border-primary bg-accent/55 shadow-sm"
                          : "border-border/80 bg-card hover:bg-secondary/40"
                      )}
                    >
                      <div className="flex items-center justify-between gap-2">
                        <span className="flex items-center gap-2 text-xs font-semibold text-foreground">
                          <span
                            className="h-2.5 w-2.5 rounded-full"
                            style={{ backgroundColor: tpl.color || "#6366f1" }}
                          />
                          {tpl.name}
                        </span>
                        <Badge variant="secondary" className="font-mono text-[10px]">
                          {tpl.fields.length} 字段
                        </Badge>
                      </div>
                      <p className="mt-1 line-clamp-2 text-[11px] text-muted-foreground">
                        {tpl.description}
                      </p>
                    </button>
                  );
                })}
              </div>

              {selectedTemplate && selectedTemplate.fields.length > 0 && (
                <div className="rounded-lg border border-border/75 bg-secondary/20 p-3">
                  <div className="text-[11px] font-medium text-muted-foreground">
                    模板预置字段（创建后随时可在面板设置增删改）：
                  </div>
                  <div className="mt-1.5 flex flex-wrap gap-1.5">
                    {selectedTemplate.fields.map((f) => (
                      <Badge
                        key={f.id}
                        variant="outline"
                        className="text-[10px] font-normal"
                      >
                        {f.name} · {BOARD_FIELD_TYPE_LABELS[f.fieldType]}
                      </Badge>
                    ))}
                  </div>
                </div>
              )}

              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <div className="space-y-1.5">
                  <Label htmlFor="create-board-name">面板名称</Label>
                  <Input
                    id="create-board-name"
                    data-testid="create-board-name-input"
                    value={name}
                    onChange={(e) => setName(e.target.value)}
                    placeholder="例如：2026 年度观影与重刷清单"
                    required
                    className="h-9 text-xs"
                  />
                </div>
                <div className="space-y-1.5">
                  <Label className="text-xs">主题标记色</Label>
                  <div className="flex h-9 items-center gap-1.5">
                    {BOARD_COLOR_PALETTE.map((hex) => (
                      <button
                        key={hex}
                        type="button"
                        onClick={() => setColor(hex)}
                        className={cn(
                          "h-5 w-5 rounded-full border-2",
                          color === hex
                            ? "scale-110 border-foreground"
                            : "border-transparent"
                        )}
                        style={{ backgroundColor: hex }}
                      />
                    ))}
                  </div>
                </div>
              </div>

              <div className="space-y-1.5">
                <Label htmlFor="create-board-desc">简介（可选）</Label>
                <Input
                  id="create-board-desc"
                  value={description}
                  onChange={(e) => setDescription(e.target.value)}
                  placeholder="记录本面板的用途与风格..."
                  className="h-9 text-xs"
                />
              </div>

              <DialogFooter>
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  onClick={() => onOpenChange(false)}
                  disabled={creating}
                >
                  取消
                </Button>
                <Button
                  type="submit"
                  size="sm"
                  disabled={creating || !name.trim()}
                  data-testid="create-board-submit-btn"
                  className="gap-1.5"
                >
                  {creating && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
                  创建面板
                </Button>
              </DialogFooter>
            </form>
          </TabsContent>

          {/* Tab 2: AI One-Line Schema Generator */}
          <TabsContent value="ai" className="space-y-4">
            <div className="space-y-2">
              <Label htmlFor="ai-board-prompt">用一句话描述你想记录的主题</Label>
              <Textarea
                id="ai-board-prompt"
                data-testid="ai-board-schema-prompt"
                value={aiPrompt}
                onChange={(e) => setAiPrompt(e.target.value)}
                disabled={generating}
                rows={3}
                placeholder="例如：帮我做一个漫威电影宇宙观看记录面板，需要状态、重刷次数、评分、所属阶段、导演与短评"
                className="text-xs"
              />
            </div>

            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <div className="space-y-1.5">
                <Label>生成引擎</Label>
                <Select
                  value={aiProviderId}
                  disabled={generating}
                  onValueChange={(id) => {
                    setAiProviderId(id);
                    const found = availableProviders.find((p) => p.id === id);
                    if (found) setAiModel(found.defaultModel);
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
                    value={aiModel}
                    disabled={generating}
                    onChange={(e) => setAiModel(e.target.value)}
                    className="h-9 font-mono text-xs"
                  />
                </div>
              )}
            </div>

            {isClipboardMode ? (
              <div className="space-y-3 rounded-lg border border-accent-foreground/25 bg-accent/15 p-3">
                <div className="flex flex-wrap items-center gap-2">
                  <Button
                    type="button"
                    size="sm"
                    onClick={() => void handlePrepareClipboard()}
                    data-testid="clipboard-schema-prepare-btn"
                    className="h-8 gap-1.5 text-xs"
                  >
                    <ClipboardCopy className="h-3.5 w-3.5" />
                    复制生成指令
                  </Button>
                  {clipPkg && (
                    <CopyButton text={clipPkg.promptText} label="重新复制" />
                  )}
                </div>

                <div className="space-y-1.5">
                  <div className="flex items-center justify-between">
                    <Label className="flex items-center gap-1 text-xs">
                      <ClipboardList className="h-3.5 w-3.5" />
                      粘贴外部 AI 返回的 JSON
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
                    placeholder="粘贴 JSON 后点击下方解析..."
                    className="font-mono text-xs"
                  />
                  <div className="flex justify-end">
                    <Button
                      type="button"
                      size="sm"
                      disabled={clipParsing || !clipRawText.trim()}
                      onClick={() => void handleParseClipboard()}
                      data-testid="clipboard-schema-parse-btn"
                      className="h-8 gap-1 text-xs"
                    >
                      {clipParsing && (
                        <Loader2 className="h-3.5 w-3.5 animate-spin" />
                      )}
                      解析面板结构
                    </Button>
                  </div>
                </div>
              </div>
            ) : (
              <div className="flex items-center gap-2">
                <Button
                  type="button"
                  size="sm"
                  disabled={generating || !aiPrompt.trim()}
                  onClick={() => void handleAiGenerateSchema()}
                  data-testid="ai-generate-schema-btn"
                  className="h-9 gap-1.5 text-xs"
                >
                  {generating ? (
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  ) : (
                    <Sparkles className="h-3.5 w-3.5" />
                  )}
                  {generating ? "正在设计面板结构..." : "生成面板结构预览"}
                </Button>

                {generating && (
                  <Button
                    type="button"
                    variant="destructive"
                    size="sm"
                    onClick={() => void handleCancelAi()}
                    data-testid="ai-cancel-schema-btn"
                    className="h-9 gap-1 text-xs"
                  >
                    <Square className="h-3.5 w-3.5" />
                    取消
                  </Button>
                )}
              </div>
            )}

            {generating && aiProgress && (
              <div className="space-y-1.5 rounded-lg border border-border/80 bg-secondary/35 p-3">
                <div className="flex items-center justify-between text-xs">
                  <span>{aiProgress.message}</span>
                  <span className="font-mono text-[11px]">
                    {Math.round(aiProgress.progress)}%
                  </span>
                </div>
                <Progress value={aiProgress.progress} />
              </div>
            )}

            {aiError && (
              <Alert variant="destructive">
                <AlertCircle />
                <AlertDescription className="text-xs">{aiError}</AlertDescription>
              </Alert>
            )}

            {/* Schema Preview & Confirm */}
            {generatedSchema && (
              <div
                data-testid="ai-schema-preview-card"
                className="space-y-3 rounded-xl border border-emerald-500/35 bg-emerald-500/[0.04] p-4"
              >
                <div className="flex items-center justify-between gap-2">
                  <div className="flex items-center gap-1.5 text-xs font-semibold text-emerald-700 dark:text-emerald-300">
                    <CheckCircle2 className="h-4 w-4" />
                    预览确认面板结构（可微调名称后创建）
                  </div>
                  <Badge variant="secondary" className="font-mono text-[10px]">
                    {generatedSchema.fields.length} 字段 ·{" "}
                    {generatedSchema.sampleItems.length} 示例条目
                  </Badge>
                </div>

                <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                  <div className="space-y-1">
                    <Label className="text-[11px]">面板名称</Label>
                    <Input
                      value={generatedSchema.name}
                      onChange={(e) =>
                        setGeneratedSchema({
                          ...generatedSchema,
                          name: e.target.value,
                        })
                      }
                      className="h-8 text-xs"
                    />
                  </div>
                  <div className="space-y-1">
                    <Label className="text-[11px]">面板简介</Label>
                    <Input
                      value={generatedSchema.description}
                      onChange={(e) =>
                        setGeneratedSchema({
                          ...generatedSchema,
                          description: e.target.value,
                        })
                      }
                      className="h-8 text-xs"
                    />
                  </div>
                </div>

                <div className="space-y-1">
                  <span className="text-[11px] font-medium text-muted-foreground">
                    将创建的自定义字段：
                  </span>
                  <div className="flex flex-wrap gap-1.5">
                    {generatedSchema.fields.map((f) => (
                      <Badge
                        key={f.id}
                        variant={
                          f.isPrimaryStatus || f.isPrimaryCounter
                            ? "accent"
                            : "outline"
                        }
                        className="text-[10px]"
                      >
                        {f.name} ({BOARD_FIELD_TYPE_LABELS[f.fieldType]})
                      </Badge>
                    ))}
                  </div>
                </div>

                {generatedSchema.sampleItems.length > 0 && (
                  <div className="flex items-center justify-between rounded-lg border border-border/75 bg-card/80 px-3 py-2">
                    <span className="text-xs">
                      同时导入 AI 生成的 {generatedSchema.sampleItems.length}{" "}
                      条示例数据
                    </span>
                    <Switch
                      checked={includeSampleItems}
                      onCheckedChange={setIncludeSampleItems}
                    />
                  </div>
                )}

                <DialogFooter>
                  <Button
                    type="button"
                    size="sm"
                    disabled={creating}
                    onClick={() => void handleConfirmCreateFromSchema()}
                    data-testid="ai-schema-confirm-create-btn"
                    className="gap-1.5"
                  >
                    {creating && (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    )}
                    确认创建此面板
                  </Button>
                </DialogFooter>
              </div>
            )}

            {!generatedSchema && (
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
          </TabsContent>
        </Tabs>
      </DialogContent>
    </Dialog>
  );
}
