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
import type { ExportFormat, ExportResult, KnowledgeQuery } from "@/types";

export interface ExportKnowledgeDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  activeCategoryId: string | null;
  activeCategoryName: string | null;
  currentQuery: KnowledgeQuery;
}

export function ExportKnowledgeDialog({
  open,
  onOpenChange,
  activeCategoryId,
  activeCategoryName,
  currentQuery,
}: ExportKnowledgeDialogProps) {
  const { toast } = useToast();
  const [scope, setScope] = React.useState<"all" | "category" | "filtered">(
    "all"
  );
  const [format, setFormat] = React.useState<ExportFormat>("markdown");
  const [exporting, setExporting] = React.useState(false);
  const [result, setResult] = React.useState<ExportResult | null>(null);

  React.useEffect(() => {
    if (open) {
      setResult(null);
      setFormat("markdown");
      setScope(activeCategoryId ? "category" : "all");
    }
  }, [open, activeCategoryId]);

  const buildPayload = (outputPath: string | null) => ({
    format,
    categoryId: scope === "category" ? activeCategoryId : null,
    query: scope === "filtered" ? currentQuery : null,
    outputPath,
  });

  const handleExportToFile = async () => {
    setExporting(true);
    try {
      const ext = format === "markdown" ? "md" : "json";
      const defaultFile = `origicue-knowledge-${scope}.${ext}`;
      const chosenPath = await pickExportSavePath(defaultFile, format);
      if (isTauriRuntime() && !chosenPath) {
        return;
      }

      const exported = await ipc.exportKnowledge(buildPayload(chosenPath));
      setResult(exported);
      toast({
        title: exported.writtenPath ? "知识库已导出到本地" : "导出内容已生成",
        description: exported.writtenPath ?? exported.filename,
        variant: "success",
      });
    } catch (err) {
      toast({
        title: "导出知识库失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setExporting(false);
    }
  };

  const handlePreview = async () => {
    setExporting(true);
    try {
      const exported = await ipc.exportKnowledge(buildPayload(null));
      setResult(exported);
      toast({ title: "已生成导出预览内容", variant: "success" });
    } catch (err) {
      toast({
        title: "生成导出预览失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setExporting(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        data-testid="export-knowledge-dialog"
        className="max-w-xl"
      >
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Download className="h-4 w-4 text-muted-foreground" />
            导出个人知识库
          </DialogTitle>
          <DialogDescription>
            导出产物完全本地生成，媒体以安全相对路径打包，绝不包含本机绝对路径或任何 API Key。
          </DialogDescription>
        </DialogHeader>

        <div className="space-y-4">
          {/* Scope Selector */}
          <div className="flex flex-wrap gap-2">
            <Button
              type="button"
              size="sm"
              variant={scope === "all" ? "default" : "outline"}
              onClick={() => setScope("all")}
              className="h-8 text-xs"
            >
              全部知识库
            </Button>
            {activeCategoryId && (
              <Button
                type="button"
                size="sm"
                variant={scope === "category" ? "default" : "outline"}
                onClick={() => setScope("category")}
                className="h-8 text-xs"
              >
                当前分类「{activeCategoryName}」
              </Button>
            )}
            <Button
              type="button"
              size="sm"
              variant={scope === "filtered" ? "default" : "outline"}
              onClick={() => setScope("filtered")}
              className="h-8 text-xs"
            >
              当前筛选结果
            </Button>
          </div>

          {/* Format Picker */}
          <div className="grid grid-cols-2 gap-3">
            <button
              type="button"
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
                  按条目整理为清晰文档并随目录复制媒体资源。
                </p>
              </div>
            </button>

            <button
              type="button"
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
                  完整保留分类、标签、链接元信息与相对媒体路径。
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
                <CopyButton text={result.content} label="复制内容" />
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
            disabled={exporting}
            onClick={() => void handlePreview()}
          >
            仅生成预览
          </Button>
          <Button
            type="button"
            size="sm"
            disabled={exporting}
            onClick={() => void handleExportToFile()}
            data-testid="confirm-export-knowledge-btn"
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
