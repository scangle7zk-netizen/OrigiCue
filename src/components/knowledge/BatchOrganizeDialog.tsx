import * as React from "react";
import {
  AlertCircle,
  CheckCircle2,
  Sparkles,
  Square,
} from "lucide-react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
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
import { useTauriEvent } from "@/hooks/use-tauri-event";
import { useToast } from "@/hooks/use-toast";
import { formatIpcError, ipc, normalizeIpcError } from "@/lib/ipc";
import { getOrganizeProviders } from "@/lib/knowledge";
import { generateRequestId } from "@/lib/utils";
import { useAppStore } from "@/stores/app-store";
import {
  IPC_EVENTS,
  type BatchOrganizeResult,
  type OrganizeProgressEvent,
} from "@/types";

export interface BatchOrganizeDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  selectedItemIds: string[];
  inboxCount: number;
  onCompleted: () => Promise<void>;
}

export function BatchOrganizeDialog({
  open,
  onOpenChange,
  selectedItemIds,
  inboxCount,
  onCompleted,
}: BatchOrganizeDialogProps) {
  const { settings, providers } = useAppStore();
  const { toast } = useToast();

  const organizeProviders = React.useMemo(
    () =>
      getOrganizeProviders(providers, settings.enableExperimentalCliBridge).filter(
        (p) => p.kind !== "clipboard_bridge"
      ),
    [providers, settings.enableExperimentalCliBridge]
  );

  const [scope, setScope] = React.useState<"selected" | "inbox">("inbox");
  const [providerId, setProviderId] = React.useState(
    settings.defaultOrganizeProviderId
  );
  const [model, setModel] = React.useState(settings.defaultOrganizeModel);
  const [allowOverwriteTitle, setAllowOverwriteTitle] = React.useState(false);
  const [extraInstruction, setExtraInstruction] = React.useState("");

  const [running, setRunning] = React.useState(false);
  const [activeRequestId, setActiveRequestId] = React.useState<string | null>(
    null
  );
  const [progress, setProgress] = React.useState<OrganizeProgressEvent | null>(
    null
  );
  const [summary, setSummary] = React.useState<BatchOrganizeResult | null>(null);

  React.useEffect(() => {
    if (!open) return;
    setScope(selectedItemIds.length > 0 ? "selected" : "inbox");
    const defaultFound =
      organizeProviders.find((p) => p.id === settings.defaultOrganizeProviderId) ??
      organizeProviders[0];
    setProviderId(defaultFound?.id ?? settings.defaultOrganizeProviderId);
    setModel(
      defaultFound?.id === settings.defaultOrganizeProviderId
        ? settings.defaultOrganizeModel
        : (defaultFound?.defaultModel ?? settings.defaultOrganizeModel)
    );
    setAllowOverwriteTitle(false);
    setExtraInstruction("");
    setSummary(null);
    setProgress(null);
  }, [
    open,
    selectedItemIds.length,
    organizeProviders,
    settings.defaultOrganizeProviderId,
    settings.defaultOrganizeModel,
  ]);

  useTauriEvent(
    IPC_EVENTS.ORGANIZE_PROGRESS,
    (payload) => {
      if (activeRequestId && payload.requestId !== activeRequestId) return;
      setProgress(payload);
    },
    running
  );

  const selectedProvider = organizeProviders.find((p) => p.id === providerId);
  const modelOptions = React.useMemo(() => {
    if (!selectedProvider) return model ? [model] : [];
    const set = new Set<string>(selectedProvider.availableModels);
    if (selectedProvider.defaultModel) set.add(selectedProvider.defaultModel);
    if (model) set.add(model);
    return Array.from(set);
  }, [selectedProvider, model]);

  const handleStart = async () => {
    if (scope === "selected" && selectedItemIds.length === 0) {
      toast({ title: "未勾选任何条目", variant: "warning" });
      return;
    }
    if (scope === "inbox" && inboxCount === 0) {
      toast({ title: "灵感箱当前没有待整理条目", variant: "default" });
      return;
    }

    const requestId = generateRequestId("borg");
    setActiveRequestId(requestId);
    setRunning(true);
    setSummary(null);
    setProgress({
      requestId,
      itemId: null,
      stage: "preparing",
      progress: 5,
      completedCount: 0,
      totalCount: scope === "selected" ? selectedItemIds.length : inboxCount,
      message: "正在准备批量整理任务...",
    });

    try {
      const res = await ipc.batchOrganizeKnowledge({
        requestId,
        itemIds: scope === "selected" ? selectedItemIds : undefined,
        inboxOnly: scope === "inbox",
        providerId,
        model: model.trim() || undefined,
        instruction: extraInstruction.trim() || undefined,
        overwriteTitle: allowOverwriteTitle,
      });
      setSummary(res);
      await onCompleted();
      toast({
        title: res.cancelled
          ? `已取消批量整理（已完成 ${res.succeeded.length} 条）`
          : `批量整理完成：成功 ${res.succeeded.length} 条`,
        description:
          res.failed.length > 0 ? `有 ${res.failed.length} 条整理失败` : undefined,
        variant: res.failed.length > 0 ? "warning" : "success",
      });
    } catch (err) {
      const normalized = normalizeIpcError(err);
      toast({
        title:
          normalized.code === "CANCELLED"
            ? "已取消批量整理"
            : "批量整理失败",
        description:
          normalized.code === "CANCELLED" ? undefined : formatIpcError(err),
        variant: normalized.code === "CANCELLED" ? "default" : "error",
      });
    } finally {
      setRunning(false);
      setActiveRequestId(null);
    }
  };

  const handleCancel = async () => {
    if (!activeRequestId) return;
    await ipc.cancelKnowledgeOrganize(activeRequestId).catch(() => {});
  };

  return (
    <Dialog open={open} onOpenChange={(next) => !running && onOpenChange(next)}>
      <DialogContent
        data-testid="batch-organize-dialog"
        className="max-w-lg"
      >
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Sparkles className="h-4 w-4 text-accent-foreground" />
            批量 AI 整理灵感
          </DialogTitle>
          <DialogDescription>
            串行调用所选模型提炼标题、摘要、分类与标签；每条整理前均自动保存快照，支持随时取消或单条一键撤销。
          </DialogDescription>
        </DialogHeader>

        <div className="space-y-4">
          {/* Scope Picker */}
          <div className="flex flex-wrap items-center gap-2">
            <Button
              type="button"
              size="sm"
              variant={scope === "inbox" ? "default" : "outline"}
              disabled={running}
              onClick={() => setScope("inbox")}
              data-testid="batch-scope-inbox"
              className="h-8 text-xs"
            >
              全部待整理（{inboxCount} 条）
            </Button>
            <Button
              type="button"
              size="sm"
              variant={scope === "selected" ? "default" : "outline"}
              disabled={running || selectedItemIds.length === 0}
              onClick={() => setScope("selected")}
              data-testid="batch-scope-selected"
              className="h-8 text-xs"
            >
              当前已勾选（{selectedItemIds.length} 条）
            </Button>
          </div>

          {/* Provider & Model */}
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <div className="space-y-1.5">
              <Label htmlFor="batch-org-provider">整理 Provider</Label>
              <Select
                value={providerId}
                disabled={running}
                onValueChange={(id) => {
                  setProviderId(id);
                  const found = organizeProviders.find((p) => p.id === id);
                  if (found) setModel(found.defaultModel);
                }}
              >
                <SelectTrigger id="batch-org-provider" className="h-9 text-xs">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {organizeProviders.map((p) => (
                    <SelectItem key={p.id} value={p.id}>
                      {p.name}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="batch-org-model">整理模型</Label>
              {modelOptions.length > 0 ? (
                <Select value={model} disabled={running} onValueChange={setModel}>
                  <SelectTrigger
                    id="batch-org-model"
                    className="h-9 font-mono text-xs"
                  >
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {modelOptions.map((m) => (
                      <SelectItem key={m} value={m} className="font-mono text-xs">
                        {m}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              ) : (
                <Input
                  id="batch-org-model"
                  value={model}
                  disabled={running}
                  onChange={(e) => setModel(e.target.value)}
                  className="h-9 font-mono text-xs"
                />
              )}
            </div>
          </div>

          {/* Overwrite Title Toggle */}
          <div className="flex items-center justify-between gap-3 rounded-lg border border-border/80 bg-secondary/20 px-3 py-2.5">
            <div>
              <Label
                htmlFor="batch-overwrite-title-switch"
                className="text-xs font-medium"
              >
                允许覆盖已有手动标题
              </Label>
              <p className="text-[11px] text-muted-foreground">
                默认关闭，以保护您亲手起好的标题。
              </p>
            </div>
            <Switch
              id="batch-overwrite-title-switch"
              data-testid="batch-overwrite-title-switch"
              disabled={running}
              checked={allowOverwriteTitle}
              onCheckedChange={setAllowOverwriteTitle}
            />
          </div>

          <div className="space-y-1.5">
            <Label htmlFor="batch-org-instruction">补充整理要求（可选）</Label>
            <Input
              id="batch-org-instruction"
              value={extraInstruction}
              disabled={running}
              onChange={(e) => setExtraInstruction(e.target.value)}
              placeholder="例如：优先归类到已有分类，标签尽量控制在 3 个以内"
              className="h-9 text-xs"
            />
          </div>

          {/* Live Progress */}
          {running && progress && (
            <div
              data-testid="batch-organize-progress"
              className="space-y-1.5 rounded-lg border border-border/80 bg-secondary/35 p-3"
            >
              <div className="flex items-center justify-between text-xs">
                <span className="truncate font-medium text-foreground">
                  {progress.message}
                </span>
                <Badge variant="secondary" className="font-mono text-[10px]">
                  {progress.completedCount} / {progress.totalCount}
                </Badge>
              </div>
              <Progress value={progress.progress} />
            </div>
          )}

          {/* Completion Summary */}
          {summary && (
            <Alert
              variant={summary.failed.length > 0 ? "warning" : "success"}
              data-testid="batch-organize-summary"
            >
              {summary.failed.length > 0 ? <AlertCircle /> : <CheckCircle2 />}
              <div className="space-y-1">
                <AlertTitle className="text-xs">
                  {summary.cancelled ? "任务已中止" : "批量整理已完成"}：成功{" "}
                  {summary.succeeded.length} / {summary.totalRequested} 条
                </AlertTitle>
                {summary.failed.length > 0 && (
                  <AlertDescription className="space-y-0.5 text-[11px]">
                    {summary.failed.map((f) => (
                      <div key={f.itemId}>
                        • {f.title || f.itemId}：{f.errorMessage}
                      </div>
                    ))}
                  </AlertDescription>
                )}
              </div>
            </Alert>
          )}
        </div>

        <DialogFooter>
          {running ? (
            <Button
              type="button"
              variant="destructive"
              size="sm"
              onClick={() => void handleCancel()}
              data-testid="batch-organize-cancel-btn"
              className="gap-1.5"
            >
              <Square className="h-3.5 w-3.5" />
              取消整理
            </Button>
          ) : (
            <>
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => onOpenChange(false)}
              >
                关闭
              </Button>
              <Button
                type="button"
                size="sm"
                disabled={
                  (scope === "inbox" && inboxCount === 0) ||
                  (scope === "selected" && selectedItemIds.length === 0)
                }
                onClick={() => void handleStart()}
                data-testid="batch-organize-start-btn"
                className="gap-1.5"
              >
                <Sparkles className="h-3.5 w-3.5" />
                开始批量整理
              </Button>
            </>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
