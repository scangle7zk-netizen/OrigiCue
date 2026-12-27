import * as React from "react";
import { GitMerge, Loader2, Pencil, Tag, Trash2 } from "lucide-react";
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
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { useToast } from "@/hooks/use-toast";
import { formatIpcError, ipc } from "@/lib/ipc";
import type { KnowledgeTag } from "@/types";

export interface TagManagerDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  tags: KnowledgeTag[];
  onChanged: () => Promise<void>;
}

export function TagManagerDialog({
  open,
  onOpenChange,
  tags,
  onChanged,
}: TagManagerDialogProps) {
  const { toast } = useToast();
  const [renamingId, setRenamingId] = React.useState<string | null>(null);
  const [renameText, setRenameText] = React.useState("");
  const [mergeSourceId, setMergeSourceId] = React.useState<string>("");
  const [mergeTargetId, setMergeTargetId] = React.useState<string>("");
  const [busy, setBusy] = React.useState(false);

  React.useEffect(() => {
    if (!open) {
      setRenamingId(null);
      setRenameText("");
      setMergeSourceId("");
      setMergeTargetId("");
    }
  }, [open]);

  const handleRename = async (tagId: string) => {
    const trimmed = renameText.trim();
    if (!trimmed) return;
    setBusy(true);
    try {
      await ipc.renameKnowledgeTag(tagId, trimmed);
      await onChanged();
      setRenamingId(null);
      setRenameText("");
      toast({ title: `标签已重命名为「#${trimmed}」`, variant: "success" });
    } catch (err) {
      toast({
        title: "重命名标签失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setBusy(false);
    }
  };

  const handleMerge = async () => {
    if (!mergeSourceId || !mergeTargetId || mergeSourceId === mergeTargetId) {
      toast({ title: "请选择两个不同的标签进行合并", variant: "warning" });
      return;
    }
    setBusy(true);
    try {
      const merged = await ipc.mergeKnowledgeTags(mergeSourceId, mergeTargetId);
      await onChanged();
      setMergeSourceId("");
      setMergeTargetId("");
      toast({
        title: `已合并至标签「#${merged.name}」`,
        variant: "success",
      });
    } catch (err) {
      toast({
        title: "合并标签失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setBusy(false);
    }
  };

  const handleDelete = async (tag: KnowledgeTag) => {
    setBusy(true);
    try {
      await ipc.deleteKnowledgeTag(tag.id);
      await onChanged();
      toast({ title: `已删除标签「#${tag.name}」`, variant: "success" });
    } catch (err) {
      toast({
        title: "删除标签失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        data-testid="tag-manager-dialog"
        className="max-h-[88vh] max-w-lg overflow-y-auto"
      >
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Tag className="h-4 w-4 text-muted-foreground" />
            管理知识库标签
          </DialogTitle>
          <DialogDescription>
            支持标签重命名、合并同义标签以及清理无用标签，所有变更会同步刷新全文索引。
          </DialogDescription>
        </DialogHeader>

        {/* Merge Section */}
        {tags.length >= 2 && (
          <div className="space-y-2.5 rounded-lg border border-border/80 bg-secondary/20 p-3">
            <Label className="flex items-center gap-1.5 text-xs font-semibold">
              <GitMerge className="h-3.5 w-3.5 text-muted-foreground" />
              合并两个标签
            </Label>
            <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
              <Select value={mergeSourceId} onValueChange={setMergeSourceId}>
                <SelectTrigger className="h-8 text-xs">
                  <SelectValue placeholder="源标签（将被合并删除）" />
                </SelectTrigger>
                <SelectContent>
                  {tags.map((t) => (
                    <SelectItem key={`src-${t.id}`} value={t.id}>
                      #{t.name} ({t.itemCount})
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>

              <Select value={mergeTargetId} onValueChange={setMergeTargetId}>
                <SelectTrigger className="h-8 text-xs">
                  <SelectValue placeholder="目标标签（保留）" />
                </SelectTrigger>
                <SelectContent>
                  {tags
                    .filter((t) => t.id !== mergeSourceId)
                    .map((t) => (
                      <SelectItem key={`dst-${t.id}`} value={t.id}>
                        #{t.name} ({t.itemCount})
                      </SelectItem>
                    ))}
                </SelectContent>
              </Select>
            </div>
            <div className="flex justify-end">
              <Button
                type="button"
                size="sm"
                variant="outline"
                disabled={
                  busy ||
                  !mergeSourceId ||
                  !mergeTargetId ||
                  mergeSourceId === mergeTargetId
                }
                onClick={() => void handleMerge()}
                data-testid="tag-merge-submit-btn"
                className="h-7 gap-1 text-xs"
              >
                {busy && <Loader2 className="h-3 w-3 animate-spin" />}
                执行合并
              </Button>
            </div>
          </div>
        )}

        {/* Tags List */}
        {tags.length === 0 ? (
          <p className="py-8 text-center text-xs text-muted-foreground">
            暂无知识库标签。
          </p>
        ) : (
          <div className="space-y-1.5" data-testid="tag-manager-list">
            {tags.map((tag) => {
              const isRenaming = renamingId === tag.id;
              return (
                <div
                  key={tag.id}
                  data-testid={`tag-row-${tag.id}`}
                  className="flex items-center justify-between gap-2 rounded-lg border border-border/80 bg-card px-3 py-2"
                >
                  {isRenaming ? (
                    <div className="flex flex-1 items-center gap-2">
                      <Input
                        value={renameText}
                        onChange={(e) => setRenameText(e.target.value)}
                        className="h-7 flex-1 text-xs"
                        autoFocus
                      />
                      <Button
                        type="button"
                        size="sm"
                        disabled={busy || !renameText.trim()}
                        onClick={() => void handleRename(tag.id)}
                        className="h-7 px-2 text-xs"
                      >
                        保存
                      </Button>
                      <Button
                        type="button"
                        variant="ghost"
                        size="sm"
                        onClick={() => setRenamingId(null)}
                        className="h-7 px-2 text-xs"
                      >
                        取消
                      </Button>
                    </div>
                  ) : (
                    <>
                      <div className="flex min-w-0 items-center gap-2">
                        <span className="truncate text-xs font-medium text-foreground">
                          #{tag.name}
                        </span>
                        <Badge variant="secondary" className="font-mono text-[10px]">
                          {tag.itemCount}
                        </Badge>
                      </div>
                      <div className="flex shrink-0 items-center gap-0.5">
                        <Button
                          type="button"
                          variant="ghost"
                          size="icon"
                          onClick={() => {
                            setRenamingId(tag.id);
                            setRenameText(tag.name);
                          }}
                          aria-label={`重命名 ${tag.name}`}
                          className="h-7 w-7 text-muted-foreground hover:text-foreground"
                        >
                          <Pencil className="h-3.5 w-3.5" />
                        </Button>
                        <Button
                          type="button"
                          variant="ghost"
                          size="icon"
                          disabled={busy}
                          onClick={() => void handleDelete(tag)}
                          aria-label={`删除 ${tag.name}`}
                          className="h-7 w-7 text-muted-foreground hover:text-destructive"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </Button>
                      </div>
                    </>
                  )}
                </div>
              );
            })}
          </div>
        )}

        <DialogFooter>
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={() => onOpenChange(false)}
          >
            完成
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
