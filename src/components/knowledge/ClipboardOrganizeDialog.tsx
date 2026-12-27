import * as React from "react";
import {
  AlertCircle,
  CheckCircle2,
  ClipboardCheck,
  ClipboardCopy,
  ClipboardList,
  Loader2,
  Sparkles,
} from "lucide-react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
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
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { Textarea } from "@/components/ui/textarea";
import { useToast } from "@/hooks/use-toast";
import { readTextFromClipboard } from "@/lib/clipboard";
import { formatIpcError, ipc, normalizeIpcError } from "@/lib/ipc";
import type {
  ClipboardOrganizePackage,
  KnowledgeItem,
  OrganizeItemOutcome,
} from "@/types";

export interface ClipboardOrganizeDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  item: KnowledgeItem | null;
  providerId?: string;
  onOrganized: (outcome: OrganizeItemOutcome) => void;
}

export function ClipboardOrganizeDialog({
  open,
  onOpenChange,
  item,
  providerId,
  onOrganized,
}: ClipboardOrganizeDialogProps) {
  const { toast } = useToast();
  const [preparing, setPreparing] = React.useState(false);
  const [pkg, setPkg] = React.useState<ClipboardOrganizePackage | null>(null);
  const [rawText, setRawText] = React.useState("");
  const [allowOverwriteTitle, setAllowOverwriteTitle] = React.useState(false);
  const [parsing, setParsing] = React.useState(false);
  const [parseError, setParseError] = React.useState<{
    message: string;
    details: string | null;
  } | null>(null);

  React.useEffect(() => {
    if (open) {
      setPkg(null);
      setRawText("");
      setAllowOverwriteTitle(false);
      setParseError(null);
    }
  }, [open, item?.id]);

  const handlePrepare = async () => {
    if (!item) return;
    setPreparing(true);
    try {
      const prepared = await ipc.prepareClipboardOrganizePackage({
        itemId: item.id,
        copyToClipboard: true,
      });
      setPkg(prepared);
      toast({
        title: "整理指令已复制到剪贴板",
        description: "请粘贴至外部 AI 工具，再将返回的 JSON 粘贴回下方解析。",
        variant: "success",
      });
    } catch (err) {
      toast({
        title: "生成整理指令失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setPreparing(false);
    }
  };

  const handleParse = async (textOverride?: string) => {
    if (!item) return;
    const textToParse = (textOverride ?? rawText).trim();
    if (!textToParse) {
      setParseError({
        message: "请先粘贴外部 AI 返回的 JSON 内容。",
        details: null,
      });
      return;
    }

    setParsing(true);
    setParseError(null);
    try {
      const outcome = await ipc.parseClipboardOrganizeResponse({
        itemId: item.id,
        rawText: textToParse,
        providerId,
        overwriteTitle: allowOverwriteTitle,
      });
      onOrganized(outcome);
      toast({
        title: "剪贴板整理已应用",
        description: `已归类为「${outcome.organizeResult.categoryName}」`,
        variant: "success",
      });
      onOpenChange(false);
    } catch (err) {
      const normalized = normalizeIpcError(err);
      if (!rawText.trim() && normalized.rawOutput) {
        setRawText(normalized.rawOutput);
      }
      setParseError({
        message: normalized.message,
        details: normalized.details,
      });
      toast({
        title: "解析失败（已保留原文）",
        description: normalized.message,
        variant: "error",
      });
    } finally {
      setParsing(false);
    }
  };

  const handleReadAndParse = async () => {
    const clip = await readTextFromClipboard();
    if (!clip.trim()) {
      toast({ title: "剪贴板中没有文本内容", variant: "warning" });
      return;
    }
    setRawText(clip);
    await handleParse(clip);
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        data-testid="clipboard-organize-dialog"
        className="max-w-lg"
      >
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <ClipboardList className="h-4 w-4 text-accent-foreground" />
            剪贴板桥接整理
          </DialogTitle>
          <DialogDescription>
            零 API Key 整理模式：复制标准化整理指令发给任意 AI 工具，再粘贴返回的 JSON
            自动完成摘要、分类与标签整理。
          </DialogDescription>
        </DialogHeader>

        <div className="space-y-4">
          <div className="space-y-2">
            <Button
              type="button"
              size="sm"
              disabled={!item || preparing}
              onClick={() => void handlePrepare()}
              data-testid="clipboard-organize-prepare-btn"
              className="gap-1.5 text-xs"
            >
              {preparing ? (
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <ClipboardCopy className="h-3.5 w-3.5" />
              )}
              一键复制整理指令
            </Button>

            {pkg && (
              <div className="space-y-1.5 rounded-lg border border-border/80 bg-secondary/25 p-2.5 text-xs">
                <div className="flex items-center justify-between">
                  <span className="flex items-center gap-1 font-medium text-emerald-700 dark:text-emerald-300">
                    <CheckCircle2 className="h-3.5 w-3.5" />
                    指令已复制
                  </span>
                  <CopyButton text={pkg.promptText} label="重新复制" />
                </div>
                <p className="text-[11px] text-muted-foreground">
                  {pkg.instructions}
                </p>
              </div>
            )}
          </div>

          <div className="space-y-1.5">
            <div className="flex items-center justify-between">
              <Label htmlFor="clipboard-organize-textarea">
                粘贴外部 AI 返回的 JSON
              </Label>
              <Button
                type="button"
                variant="ghost"
                size="sm"
                disabled={parsing}
                onClick={() => void handleReadAndParse()}
                className="h-7 gap-1 px-2 text-xs text-muted-foreground hover:text-foreground"
              >
                <ClipboardCheck className="h-3.5 w-3.5" />
                读取剪贴板并解析
              </Button>
            </div>
            <Textarea
              id="clipboard-organize-textarea"
              data-testid="clipboard-organize-textarea"
              value={rawText}
              onChange={(e) => setRawText(e.target.value)}
              rows={6}
              placeholder='粘贴包含 title / summary / categoryName / tags 的 JSON 回复...'
              className="font-mono text-xs"
            />
          </div>

          <div className="flex items-center justify-between gap-3 rounded-lg border border-border/80 bg-secondary/20 px-3 py-2">
            <Label
              htmlFor="clipboard-overwrite-title-switch"
              className="text-xs font-medium"
            >
              允许覆盖已有手动标题
            </Label>
            <Switch
              id="clipboard-overwrite-title-switch"
              data-testid="clipboard-overwrite-title-switch"
              checked={allowOverwriteTitle}
              onCheckedChange={setAllowOverwriteTitle}
            />
          </div>

          {parseError && (
            <Alert variant="destructive" data-testid="clipboard-organize-error">
              <AlertCircle />
              <div className="space-y-0.5">
                <AlertTitle className="text-xs">
                  解析失败（已完整保留原文供修改重试）
                </AlertTitle>
                <AlertDescription className="text-[11px]">
                  <p>{parseError.message}</p>
                  {parseError.details && (
                    <p className="mt-0.5 font-mono opacity-80">
                      {parseError.details}
                    </p>
                  )}
                </AlertDescription>
              </div>
            </Alert>
          )}
        </div>

        <DialogFooter>
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={() => onOpenChange(false)}
          >
            取消
          </Button>
          <Button
            type="button"
            size="sm"
            disabled={!item || parsing || !rawText.trim()}
            onClick={() => void handleParse()}
            data-testid="clipboard-organize-parse-btn"
            className="gap-1.5"
          >
            {parsing ? (
              <Loader2 className="h-3.5 w-3.5 animate-spin" />
            ) : (
              <Sparkles className="h-3.5 w-3.5" />
            )}
            解析并应用整理
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
