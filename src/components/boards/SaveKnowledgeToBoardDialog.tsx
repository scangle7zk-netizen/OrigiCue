import * as React from "react";
import { LayoutGrid, Loader2 } from "lucide-react";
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
import { Textarea } from "@/components/ui/textarea";
import { useToast } from "@/hooks/use-toast";
import { formatIpcError, ipc } from "@/lib/ipc";
import type { BoardItem, BoardSummary, KnowledgeItem } from "@/types";

export interface SaveKnowledgeToBoardDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  knowledgeItem: KnowledgeItem | null;
  onSaved?: (boardId: string, item: BoardItem) => void;
}

export function SaveKnowledgeToBoardDialog({
  open,
  onOpenChange,
  knowledgeItem,
  onSaved,
}: SaveKnowledgeToBoardDialogProps) {
  const { toast } = useToast();
  const [boards, setBoards] = React.useState<BoardSummary[]>([]);
  const [loading, setLoading] = React.useState(false);
  const [selectedBoardId, setSelectedBoardId] = React.useState("");
  const [title, setTitle] = React.useState("");
  const [summary, setSummary] = React.useState("");
  const [saving, setSaving] = React.useState(false);

  React.useEffect(() => {
    if (!open || !knowledgeItem) return;
    setTitle(knowledgeItem.title || "来自知识库的灵感");
    setSummary(knowledgeItem.summary || knowledgeItem.content.slice(0, 200));

    let cancelled = false;
    setLoading(true);
    void ipc
      .listBoards()
      .then((list) => {
        if (cancelled) return;
        setBoards(list);
        setSelectedBoardId(list[0]?.id ?? "");
      })
      .catch((err) => {
        if (!cancelled) {
          toast({
            title: "加载 DIY 面板列表失败",
            description: formatIpcError(err),
            variant: "error",
          });
        }
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });

    return () => {
      cancelled = true;
    };
  }, [open, knowledgeItem, toast]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!knowledgeItem || !selectedBoardId) return;
    setSaving(true);
    try {
      const firstImage =
        knowledgeItem.media.find((m) => m.mediaType === "IMAGE")?.mediaPath ??
        knowledgeItem.linkMetadata?.imageMediaPath ??
        null;

      const created = await ipc.createBoardItem({
        boardId: selectedBoardId,
        title: title.trim() || knowledgeItem.title || "未命名条目",
        summary: summary.trim(),
        coverMediaPath: firstImage,
        tags: knowledgeItem.tags.map((t) => t.name),
        linkedKnowledgeIds: [knowledgeItem.id],
      });

      const boardName =
        boards.find((b) => b.id === selectedBoardId)?.name ?? "DIY 面板";
      toast({
        title: `已收入面板「${boardName}」`,
        description: `条目「${created.title}」已自动关联原知识库条目。`,
        variant: "success",
      });
      onSaved?.(selectedBoardId, created);
      onOpenChange(false);
    } catch (err) {
      toast({
        title: "收入 DIY 面板失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setSaving(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        data-testid="save-knowledge-to-board-dialog"
        className="max-w-md"
      >
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <LayoutGrid className="h-4 w-4 text-accent-foreground" />
            收入 DIY 面板
          </DialogTitle>
          <DialogDescription>
            自动带上原知识库关联与首图封面，方便后续在卡片/表格/系列导图中继续追踪。
          </DialogDescription>
        </DialogHeader>

        <form onSubmit={(e) => void handleSubmit(e)} className="space-y-3.5">
          <div className="space-y-1.5">
            <Label htmlFor="k2b-board-select">目标面板</Label>
            <Select
              value={selectedBoardId}
              onValueChange={setSelectedBoardId}
              disabled={loading || boards.length === 0}
            >
              <SelectTrigger
                id="k2b-board-select"
                data-testid="k2b-board-select"
                className="h-9 text-xs"
              >
                <SelectValue
                  placeholder={
                    loading ? "加载面板中..." : "暂无面板，请先前往 DIY 面板新建"
                  }
                />
              </SelectTrigger>
              <SelectContent>
                {boards.map((b) => (
                  <SelectItem key={b.id} value={b.id}>
                    {b.name}（{b.itemCount} 条）
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>

          <div className="space-y-1.5">
            <Label htmlFor="k2b-title-input">条目标题</Label>
            <Input
              id="k2b-title-input"
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              required
              className="h-9 text-xs"
            />
          </div>

          <div className="space-y-1.5">
            <Label htmlFor="k2b-summary-input">简介 / 备注</Label>
            <Textarea
              id="k2b-summary-input"
              value={summary}
              onChange={(e) => setSummary(e.target.value)}
              rows={3}
              className="text-xs"
            />
          </div>

          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={() => onOpenChange(false)}
              disabled={saving}
            >
              取消
            </Button>
            <Button
              type="submit"
              size="sm"
              disabled={saving || !selectedBoardId || !title.trim()}
              data-testid="confirm-save-knowledge-to-board-btn"
              className="gap-1.5"
            >
              {saving && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
              确认收入面板
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
