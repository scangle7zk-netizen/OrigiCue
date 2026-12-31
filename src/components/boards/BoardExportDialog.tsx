import * as React from "react";
import {
  CheckCircle2,
  Download,
  FileCode2,
  FileText,
  Loader2,
} from "lucide-react";
import { Alert, AlertDescription } from "@/components/ui/alert";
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
import { useToast } from "@/hooks/use-toast";
import {
  formatIpcError,
  ipc,
  isTauriRuntime,
  pickExportSavePath,
} from "@/lib/ipc";
import { cn } from "@/lib/utils";
import type { ExportFormat, ExportResult } from "@/types";

export interface BoardExportDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  boardId: string | null;
  boardName: string;
}

export function BoardExportDialog({
  open,
  onOpenChange,
  boardId,
  boardName,
}: BoardExportDialogProps) {
  const { toast } = useToast();
  const [format, setFormat] = React.useState<ExportFormat>("markdown");
  const [exporting, setExporting] = React.useState(false);
  const [result, setResult] = React.useState<ExportResult | null>(null);

  React.useEffect(() => {
    if (open) {
      setFormat("markdown");
      setResult(null);
    }
  }, [open]);

  const handleExportToFile = async () => {
    if (!boardId) return;
    setExporting(true);
    try {
      const ext = format === "markdown" ? "md" : "json";
      const safeBase =
        boardName.replace(/[\\/:*?"<>|]/g, "_").trim() || "origicue-board";
      const chosenPath = await pickExportSavePath(`${safeBase}.${ext}`, format);
      if (isTauriRuntime() && !chosenPath) {
        return;
      }

      const exported = await ipc.exportBoard({
        boardId,
        format,
        outputPath: chosenPath,
      });
      setResult(exported);
      toast({
        title: exported.writtenPath ? "面板已导出到本地" : "导出内容已生成",
        description: exported.writtenPath ?? exported.filename,
        variant: "success",
      });
    } catch (err) {
      toast({
        title: "导出面板失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setExporting(false);
    }
  };

  const handlePreview = async () => {
    if (!boardId) return;
    setExporting(true);
    try {
      const exported = await ipc.exportBoard({
        boardId,
        format,
        outputPath: null,
      });
      setResult(exported);
      toast({ title: "已生成导出预览", variant: "success" });
    } catch (err) {
      toast({
        title: "生成预览失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setExporting(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent data-testid="board-export-dialog" className="max-w-xl">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Download className="h-4 w-4 text-muted-foreground" />
            导出面板「{boardName}」
          </DialogTitle>
          <DialogDescription>
            支持导出含统计摘要、条目表格与系列导图 Mermaid 流程图的 Markdown 文档，或完整 JSON 数据包。
          </DialogDescription>
        </DialogHeader>

        <div className="space-y-4">
          <div className="grid grid-cols-2 gap-3">
            <button
              type="button"
              data-testid="board-export-format-markdown"
              onClick={() => {
                setFormat("markdown");
                setResult(null);
              }}
              className={cn(
                "flex items-start gap-2.5 rounded-xl border p-3 text-left transition-colors",
                format === "markdown"
                  ? "border-primary bg-accent/60"
                  : "border-border/80 hover:bg-secondary/40"
              )}
            >
              <FileText className="mt-0.5 h-4 w-4 shrink-0" />
              <div>
                <div className="text-xs font-semibold">Markdown 文档 (.md)</div>
                <p className="mt-0.5 text-[11px] text-muted-foreground">
                  包含统计汇总、条目表格、每张系列导图 Mermaid 流程图与相对路径封面。
                </p>
              </div>
            </button>

            <button
              type="button"
              data-testid="board-export-format-json"
              onClick={() => {
                setFormat("json");
                setResult(null);
              }}
              className={cn(
                "flex items-start gap-2.5 rounded-xl border p-3 text-left transition-colors",
                format === "json"
                  ? "border-primary bg-accent/60"
                  : "border-border/80 hover:bg-secondary/40"
              )}
            >
              <FileCode2 className="mt-0.5 h-4 w-4 shrink-0" />
              <div>
                <div className="text-xs font-semibold">JSON 数据包 (.json)</div>
                <p className="mt-0.5 text-[11px] text-muted-foreground">
                  完整保留自定义字段定义、全部条目与系列导图坐标/连线数据。
                </p>
              </div>
            </button>
          </div>

          {result && (
            <div className="space-y-2">
              {result.writtenPath && (
                <Alert variant="success" className="py-2">
                  <CheckCircle2 />
                  <AlertDescription className="break-all font-mono text-[11px]">
                    已写入：{result.writtenPath}
                  </AlertDescription>
                </Alert>
              )}
              <div className="flex items-center justify-between">
                <span className="font-mono text-xs text-muted-foreground">
                  {result.filename}（{result.content.length} 字符）
                </span>
                <CopyButton text={result.content} label="复制导出内容" />
              </div>
              <pre className="max-h-52 overflow-auto rounded-lg border border-border/80 bg-secondary/35 p-3 font-mono text-[11px]">
                {result.content}
              </pre>
            </div>
          )}
        </div>

        <DialogFooter>
          <Button
            type="button"
            variant="ghost"
            size="sm"
            disabled={exporting || !boardId}
            onClick={() => void handlePreview()}
          >
            仅生成预览
          </Button>
          <Button
            type="button"
            size="sm"
            disabled={exporting || !boardId}
            onClick={() => void handleExportToFile()}
            data-testid="confirm-export-board-btn"
            className="gap-1.5"
          >
            {exporting ? (
              <Loader2 className="h-3.5 w-3.5 animate-spin" />
            ) : (
              <Download className="h-3.5 w-3.5" />
            )}
            选择路径并导出
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
