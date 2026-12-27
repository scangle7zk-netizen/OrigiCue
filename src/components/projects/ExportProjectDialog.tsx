import * as React from "react";
import { CheckCircle2, Download, FileCode2, FileText, Loader2 } from "lucide-react";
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

export interface ExportProjectDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  projectId: string | null;
  projectName: string;
  projectSlug: string;
}

export function ExportProjectDialog({
  open,
  onOpenChange,
  projectId,
  projectName,
  projectSlug,
}: ExportProjectDialogProps) {
  const { toast } = useToast();
  const [format, setFormat] = React.useState<ExportFormat>("markdown");
  const [exporting, setExporting] = React.useState(false);
  const [result, setResult] = React.useState<ExportResult | null>(null);

  React.useEffect(() => {
    if (open) {
      setResult(null);
      setFormat("markdown");
    }
  }, [open]);

  const handleExportToFile = async () => {
    if (!projectId) return;
    setExporting(true);
    try {
      const ext = format === "markdown" ? "md" : "json";
      const defaultFile = `${projectSlug || "origicue-project"}.${ext}`;
      const chosenPath = await pickExportSavePath(defaultFile, format);
      if (isTauriRuntime() && !chosenPath) {
        return;
      }

      const exported = await ipc.exportProject({
        projectId,
        format,
        outputPath: chosenPath,
      });

      setResult(exported);
      toast({
        title: exported.writtenPath
          ? "项目已导出到本地文件"
          : "导出内容已生成",
        description: exported.writtenPath ?? exported.filename,
        variant: "success",
      });
    } catch (err) {
      toast({
        title: "导出项目失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setExporting(false);
    }
  };

  const handleGeneratePreview = async () => {
    if (!projectId) return;
    setExporting(true);
    try {
      const exported = await ipc.exportProject({
        projectId,
        format,
        outputPath: null,
      });
      setResult(exported);
      toast({
        title: "已生成导出预览内容",
        variant: "success",
      });
    } catch (err) {
      toast({
        title: "生成导出内容失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setExporting(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent data-testid="export-project-dialog" className="max-w-xl">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Download className="h-4 w-4 text-muted-foreground" />
            导出项目「{projectName}」
          </DialogTitle>
          <DialogDescription>
            支持导出为易阅读的 Markdown 文档或完整包含版本历史的 JSON 资产包。
          </DialogDescription>
        </DialogHeader>

        <div className="space-y-4">
          {/* Format Picker */}
          <div className="grid grid-cols-2 gap-3">
            <button
              type="button"
              data-testid="export-format-markdown"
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
              <FileText className="mt-0.5 h-4 w-4 shrink-0 text-foreground" />
              <div>
                <div className="text-xs font-semibold text-foreground">
                  Markdown 文档 (.md)
                </div>
                <p className="mt-0.5 text-[11px] text-muted-foreground">
                  包含项目简介、README 与各提示词中英文内容，适合阅读与分享。
                </p>
              </div>
            </button>

            <button
              type="button"
              data-testid="export-format-json"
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
              <FileCode2 className="mt-0.5 h-4 w-4 shrink-0 text-foreground" />
              <div>
                <div className="text-xs font-semibold text-foreground">
                  JSON 资产包 (.json)
                </div>
                <p className="mt-0.5 text-[11px] text-muted-foreground">
                  保留完整结构化标签、平台预设与全部历史版本，适合备份与迁移。
                </p>
              </div>
            </button>
          </div>

          {/* Export Output Preview */}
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
              <pre className="max-h-56 overflow-auto rounded-lg border border-border/80 bg-secondary/35 p-3 font-mono text-[11px] leading-relaxed text-foreground">
                {result.content}
              </pre>
            </div>
          )}
        </div>

        <DialogFooter className="gap-2">
          <Button
            type="button"
            variant="ghost"
            size="sm"
            disabled={exporting || !projectId}
            onClick={() => void handleGeneratePreview()}
          >
            仅生成预览并复制
          </Button>
          <Button
            type="button"
            size="sm"
            disabled={exporting || !projectId}
            onClick={() => void handleExportToFile()}
            data-testid="confirm-export-btn"
            className="gap-1.5"
          >
            {exporting ? (
              <>
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
                导出中...
              </>
            ) : (
              <>
                <Download className="h-3.5 w-3.5" />
                选择保存路径并导出
              </>
            )}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
