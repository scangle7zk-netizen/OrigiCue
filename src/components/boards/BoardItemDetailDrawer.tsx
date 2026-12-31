import * as React from "react";
import { useNavigate } from "react-router-dom";
import {
  ClipboardPaste,
  ExternalLink,
  ImagePlus,
  Link2,
  Loader2,
  Pin,
  Save,
  Search,
  Star,
  Trash2,
  Unlink,
  X,
} from "lucide-react";
import { BoardFieldInput } from "@/components/boards/BoardFieldInput";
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
import { Separator } from "@/components/ui/separator";
import { Switch } from "@/components/ui/switch";
import { Textarea } from "@/components/ui/textarea";
import { useToast } from "@/hooks/use-toast";
import {
  formatIpcError,
  ipc,
  pickMediaFilePath,
  toAssetSrc,
} from "@/lib/ipc";
import { formatDateTime, parseCommaTags } from "@/lib/utils";
import type {
  BoardFieldDef,
  BoardFieldValue,
  BoardItem,
  KnowledgeItem,
} from "@/types";

export interface BoardItemDetailDrawerProps {
  item: BoardItem | null;
  fields: BoardFieldDef[];
  onClose: () => void;
  onUpdated: (item: BoardItem) => void;
  onDeleted: (itemId: string) => void;
}

export function BoardItemDetailDrawer({
  item,
  fields,
  onClose,
  onUpdated,
  onDeleted,
}: BoardItemDetailDrawerProps) {
  const navigate = useNavigate();
  const { toast } = useToast();

  const [title, setTitle] = React.useState("");
  const [subtitle, setSubtitle] = React.useState("");
  const [summary, setSummary] = React.useState("");
  const [tagsText, setTagsText] = React.useState("");
  const [pinned, setPinned] = React.useState(false);
  const [favorite, setFavorite] = React.useState(false);
  const [coverMediaPath, setCoverMediaPath] = React.useState<string | null>(
    null
  );
  const [coverAbsPath, setCoverAbsPath] = React.useState<string | null>(null);
  const [fieldValues, setFieldValues] = React.useState<
    Record<string, BoardFieldValue>
  >({});

  const [saving, setSaving] = React.useState(false);
  const [importingCover, setImportingCover] = React.useState(false);
  const [deleteOpen, setDeleteOpen] = React.useState(false);
  const [deleting, setDeleting] = React.useState(false);

  // Knowledge base linking state
  const [linkedItems, setLinkedItems] = React.useState<KnowledgeItem[]>([]);
  const [kbQuery, setKbQuery] = React.useState("");
  const [kbCandidates, setKbCandidates] = React.useState<KnowledgeItem[]>([]);
  const [searchingKb, setSearchingKb] = React.useState(false);

  const sortedFields = React.useMemo(
    () => [...fields].sort((a, b) => a.sortOrder - b.sortOrder),
    [fields]
  );

  React.useEffect(() => {
    if (!item) return;
    setTitle(item.title);
    setSubtitle(item.subtitle);
    setSummary(item.summary);
    setTagsText(item.tags.join(", "));
    setPinned(item.pinned);
    setFavorite(item.favorite);
    setCoverMediaPath(item.coverMediaPath);
    setCoverAbsPath(item.coverMediaAbsolutePath);
    setFieldValues({ ...item.fieldValues });
    setKbQuery("");
    setKbCandidates([]);

    if (item.linkedKnowledgeIds.length === 0) {
      setLinkedItems([]);
      return;
    }

    let cancelled = false;
    void Promise.allSettled(
      item.linkedKnowledgeIds.map((kid) => ipc.getKnowledgeItem(kid))
    ).then((results) => {
      if (cancelled) return;
      const loaded: KnowledgeItem[] = [];
      for (const r of results) {
        if (r.status === "fulfilled" && r.value) loaded.push(r.value);
      }
      setLinkedItems(loaded);
    });

    return () => {
      cancelled = true;
    };
  }, [item]);

  const handlePasteCoverClipboard = React.useCallback(async () => {
    if (!item || importingCover) return;
    setImportingCover(true);
    try {
      const media = await ipc.importMediaFromClipboard();
      setCoverMediaPath(media.relativePath);
      setCoverAbsPath(media.absolutePath);
      const updated = await ipc.updateBoardItem(item.id, {
        coverMediaPath: media.relativePath,
      });
      onUpdated(updated);
      toast({ title: "已从剪贴板更新条目封面", variant: "success" });
    } catch (err) {
      toast({
        title: "粘贴剪贴板图片失败",
        description: formatIpcError(err),
        variant: "warning",
      });
    } finally {
      setImportingCover(false);
    }
  }, [item, importingCover, onUpdated, toast]);

  // Esc closes drawer; Ctrl+V when not focused in text inputs pastes clipboard cover image
  React.useEffect(() => {
    if (!item) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !deleteOpen) {
        onClose();
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "v") {
        const target = e.target as HTMLElement | null;
        const tag = target?.tagName?.toLowerCase();
        if (
          tag === "input" ||
          tag === "textarea" ||
          Boolean(target?.isContentEditable)
        ) {
          return;
        }
        e.preventDefault();
        void handlePasteCoverClipboard();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [item, deleteOpen, onClose, handlePasteCoverClipboard]);

  if (!item) return null;

  const handlePickCoverFile = async () => {
    const picked = await pickMediaFilePath({ allowVideo: false });
    if (!picked) return;
    setImportingCover(true);
    try {
      const media = await ipc.importMediaFile({ sourcePath: picked });
      setCoverMediaPath(media.relativePath);
      setCoverAbsPath(media.absolutePath);
      const updated = await ipc.updateBoardItem(item.id, {
        coverMediaPath: media.relativePath,
      });
      onUpdated(updated);
      toast({ title: "已更新条目封面", variant: "success" });
    } catch (err) {
      toast({
        title: "导入封面失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setImportingCover(false);
    }
  };

  const handleClearCover = async () => {
    setCoverMediaPath(null);
    setCoverAbsPath(null);
    try {
      const updated = await ipc.updateBoardItem(item.id, {
        coverMediaPath: null,
      });
      onUpdated(updated);
      toast({ title: "已移除封面", variant: "default" });
    } catch (err) {
      toast({
        title: "移除封面失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleSave = async () => {
    if (!title.trim()) {
      toast({ title: "条目标题不能为空", variant: "warning" });
      return;
    }
    setSaving(true);
    try {
      const updated = await ipc.updateBoardItem(item.id, {
        title: title.trim(),
        subtitle: subtitle.trim(),
        summary: summary.trim(),
        coverMediaPath,
        fieldValues,
        tags: parseCommaTags(tagsText),
        pinned,
        favorite,
      });
      onUpdated(updated);
      toast({ title: "条目修改已保存", variant: "success" });
    } catch (err) {
      toast({
        title: "保存条目失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setSaving(false);
    }
  };

  const handleSearchKnowledge = async () => {
    setSearchingKb(true);
    try {
      const res = await ipc.listKnowledgeItems({
        search: kbQuery.trim() || undefined,
        limit: 8,
      });
      setKbCandidates(
        res.items.filter((k) => !item.linkedKnowledgeIds.includes(k.id))
      );
    } catch {
      setKbCandidates([]);
    } finally {
      setSearchingKb(false);
    }
  };

  const handleLinkKnowledge = async (
    knowledgeItemId: string,
    link: boolean
  ) => {
    try {
      const updated = await ipc.linkBoardItemKnowledge({
        itemId: item.id,
        knowledgeItemId,
        link,
      });
      onUpdated(updated);
      if (link) {
        const added = kbCandidates.find((k) => k.id === knowledgeItemId);
        if (added) setLinkedItems((prev) => [...prev, added]);
        setKbCandidates((prev) => prev.filter((k) => k.id !== knowledgeItemId));
        toast({ title: "已关联知识库条目", variant: "success" });
      } else {
        setLinkedItems((prev) => prev.filter((k) => k.id !== knowledgeItemId));
        toast({ title: "已解除知识库关联", variant: "default" });
      }
    } catch (err) {
      toast({
        title: link ? "关联失败" : "解除关联失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleConfirmDelete = async () => {
    setDeleting(true);
    try {
      await ipc.deleteBoardItem(item.id);
      toast({ title: `已删除条目「${item.title}」`, variant: "success" });
      setDeleteOpen(false);
      onDeleted(item.id);
      onClose();
    } catch (err) {
      toast({
        title: "删除条目失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setDeleting(false);
    }
  };

  const coverSrc = toAssetSrc(coverAbsPath);

  return (
    <>
      <div
        className="fixed inset-0 z-40 bg-black/40 backdrop-blur-[1px]"
        onClick={onClose}
      />
      <aside
        data-testid="board-item-detail-drawer"
        aria-label="面板条目详情抽屉"
        className="fixed inset-y-0 right-0 z-50 flex w-full max-w-xl flex-col border-l border-border bg-card shadow-2xl"
      >
        {/* Header */}
        <div className="flex items-center justify-between gap-2 border-b border-border/80 px-5 py-3.5">
          <div className="min-w-0">
            <h2 className="truncate text-sm font-semibold text-foreground">
              条目详情与动态字段
            </h2>
            <p className="text-[11px] text-muted-foreground">
              更新于 {formatDateTime(item.updatedAt)} · 支持 Ctrl+V 贴图更换封面
            </p>
          </div>
          <Button
            type="button"
            variant="ghost"
            size="icon"
            onClick={onClose}
            aria-label="关闭条目抽屉"
            className="h-8 w-8"
          >
            <X className="h-4 w-4" />
          </Button>
        </div>

        {/* Body */}
        <div className="flex-1 space-y-5 overflow-y-auto p-5">
          {/* Cover Picker */}
          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <Label className="text-xs">封面海报</Label>
              <div className="flex items-center gap-1.5">
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  disabled={importingCover}
                  onClick={() => void handlePasteCoverClipboard()}
                  data-testid="board-item-paste-cover-btn"
                  className="h-7 gap-1 px-2 text-[11px]"
                >
                  <ClipboardPaste className="h-3 w-3" />
                  贴图 (Ctrl+V)
                </Button>
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  disabled={importingCover}
                  onClick={() => void handlePickCoverFile()}
                  data-testid="board-item-pick-cover-btn"
                  className="h-7 gap-1 px-2 text-[11px]"
                >
                  <ImagePlus className="h-3 w-3" />
                  选图片
                </Button>
                {coverSrc && (
                  <Button
                    type="button"
                    variant="ghost"
                    size="sm"
                    onClick={() => void handleClearCover()}
                    className="h-7 px-2 text-[11px] text-muted-foreground hover:text-destructive"
                  >
                    清除
                  </Button>
                )}
              </div>
            </div>

            {coverSrc ? (
              <div className="overflow-hidden rounded-lg border border-border/80 bg-muted/35">
                <img
                  src={coverSrc}
                  alt={title}
                  className="max-h-48 w-full object-contain"
                />
              </div>
            ) : (
              <div className="rounded-lg border border-dashed border-border bg-secondary/20 p-4 text-center text-[11px] text-muted-foreground">
                暂无封面图片，可点击上方按钮或直接按 Ctrl+V 粘贴剪贴板图片。
              </div>
            )}
          </div>

          {/* Title / Subtitle / Summary */}
          <div className="space-y-3">
            <div className="space-y-1.5">
              <Label htmlFor="board-item-title">标题</Label>
              <Input
                id="board-item-title"
                data-testid="board-item-title-input"
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                className="h-9 text-sm font-medium"
              />
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="board-item-subtitle">副标题 / 别名（可选）</Label>
              <Input
                id="board-item-subtitle"
                value={subtitle}
                onChange={(e) => setSubtitle(e.target.value)}
                placeholder="例如：2014 · 克里斯托弗·诺兰"
                className="h-8 text-xs"
              />
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="board-item-summary">简介 / 随记</Label>
              <Textarea
                id="board-item-summary"
                value={summary}
                onChange={(e) => setSummary(e.target.value)}
                rows={3}
                placeholder="记录观后感、关键亮点或个人评价..."
                className="text-xs"
              />
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="board-item-tags">标签（逗号分隔）</Label>
              <Input
                id="board-item-tags"
                value={tagsText}
                onChange={(e) => setTagsText(e.target.value)}
                placeholder="科幻, 必看, 重刷"
                className="h-8 text-xs"
              />
            </div>

            <div className="flex flex-wrap items-center gap-4 pt-1">
              <label className="inline-flex cursor-pointer items-center gap-2 text-xs">
                <Switch checked={pinned} onCheckedChange={setPinned} />
                <Pin className="h-3.5 w-3.5 text-muted-foreground" />
                置顶条目
              </label>
              <label className="inline-flex cursor-pointer items-center gap-2 text-xs">
                <Switch checked={favorite} onCheckedChange={setFavorite} />
                <Star className="h-3.5 w-3.5 text-muted-foreground" />
                收藏条目
              </label>
            </div>
          </div>

          <Separator />

          {/* Dynamic Custom Fields */}
          <div className="space-y-3.5">
            <h3 className="text-xs font-semibold text-foreground">
              自定义字段（{sortedFields.length}）
            </h3>
            {sortedFields.length === 0 ? (
              <p className="text-xs text-muted-foreground">
                当前面板暂无自定义字段，可在顶部「面板设置」中添加。
              </p>
            ) : (
              <div className="space-y-3">
                {sortedFields.map((field) => (
                  <div key={field.id} className="space-y-1.5">
                    <Label className="flex items-center gap-1.5 text-xs">
                      <span>{field.name}</span>
                      {field.isPrimaryStatus && (
                        <Badge variant="accent" className="px-1.5 py-0 text-[10px]">
                          主状态
                        </Badge>
                      )}
                      {field.isPrimaryCounter && (
                        <Badge variant="secondary" className="px-1.5 py-0 text-[10px]">
                          主计数
                        </Badge>
                      )}
                    </Label>
                    <BoardFieldInput
                      field={field}
                      value={fieldValues[field.id]}
                      onChange={(val) =>
                        setFieldValues((prev) => ({
                          ...prev,
                          [field.id]: val,
                        }))
                      }
                      onOpenExternalUrl={(url) => {
                        void ipc.openExternalUrl(url).catch((err) => {
                          toast({
                            title: "无法打开外链",
                            description: formatIpcError(err),
                            variant: "error",
                          });
                        });
                      }}
                    />
                  </div>
                ))}
              </div>
            )}
          </div>

          <Separator />

          {/* Linked Knowledge Base Items */}
          <div className="space-y-3" data-testid="board-item-knowledge-links">
            <div className="flex items-center justify-between">
              <Label className="flex items-center gap-1.5 text-xs font-semibold">
                <Link2 className="h-3.5 w-3.5 text-muted-foreground" />
                关联知识库条目（{linkedItems.length}）
              </Label>
            </div>

            {linkedItems.length > 0 && (
              <div className="space-y-1.5">
                {linkedItems.map((kb) => (
                  <div
                    key={kb.id}
                    className="flex items-center justify-between gap-2 rounded-lg border border-border/80 bg-secondary/25 px-3 py-2 text-xs"
                  >
                    <span className="truncate font-medium text-foreground">
                      {kb.title || "未命名灵感"}
                    </span>
                    <div className="flex shrink-0 items-center gap-1">
                      <Button
                        type="button"
                        variant="ghost"
                        size="sm"
                        onClick={() => {
                          onClose();
                          navigate("/");
                        }}
                        className="h-6 gap-1 px-2 text-[11px]"
                      >
                        <ExternalLink className="h-3 w-3" />
                        去知识库
                      </Button>
                      <Button
                        type="button"
                        variant="ghost"
                        size="icon"
                        onClick={() => void handleLinkKnowledge(kb.id, false)}
                        aria-label={`解除关联 ${kb.title}`}
                        className="h-6 w-6 text-muted-foreground hover:text-destructive"
                      >
                        <Unlink className="h-3 w-3" />
                      </Button>
                    </div>
                  </div>
                ))}
              </div>
            )}

            <div className="flex gap-1.5">
              <Input
                value={kbQuery}
                onChange={(e) => setKbQuery(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    e.preventDefault();
                    void handleSearchKnowledge();
                  }
                }}
                placeholder="搜索知识库条目以建立关联..."
                className="h-8 flex-1 text-xs"
              />
              <Button
                type="button"
                variant="outline"
                size="sm"
                disabled={searchingKb}
                onClick={() => void handleSearchKnowledge()}
                className="h-8 gap-1 px-2.5 text-xs"
              >
                {searchingKb ? (
                  <Loader2 className="h-3 w-3 animate-spin" />
                ) : (
                  <Search className="h-3 w-3" />
                )}
                搜索
              </Button>
            </div>

            {kbCandidates.length > 0 && (
              <div className="space-y-1 rounded-lg border border-border/75 bg-card p-2">
                {kbCandidates.map((cand) => (
                  <div
                    key={cand.id}
                    className="flex items-center justify-between gap-2 rounded px-2 py-1 text-xs hover:bg-secondary/50"
                  >
                    <span className="truncate">{cand.title || "未命名灵感"}</span>
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      onClick={() => void handleLinkKnowledge(cand.id, true)}
                      className="h-6 px-2 text-[10px]"
                    >
                      关联
                    </Button>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>

        {/* Footer */}
        <div className="flex items-center justify-between gap-2 border-t border-border/80 bg-secondary/20 px-5 py-3">
          <Button
            type="button"
            variant="ghost"
            size="sm"
            onClick={() => setDeleteOpen(true)}
            data-testid="board-item-delete-btn"
            className="h-8 gap-1 text-xs text-destructive hover:text-destructive"
          >
            <Trash2 className="h-3.5 w-3.5" />
            删除条目
          </Button>
          <Button
            type="button"
            size="sm"
            disabled={saving}
            onClick={() => void handleSave()}
            data-testid="board-item-save-btn"
            className="h-8 gap-1.5 px-4 text-xs"
          >
            {saving ? (
              <Loader2 className="h-3.5 w-3.5 animate-spin" />
            ) : (
              <Save className="h-3.5 w-3.5" />
            )}
            保存修改
          </Button>
        </div>
      </aside>

      {/* Delete Confirmation */}
      <Dialog open={deleteOpen} onOpenChange={setDeleteOpen}>
        <DialogContent className="max-w-sm">
          <DialogHeader>
            <DialogTitle>确认删除条目「{item.title}」？</DialogTitle>
            <DialogDescription>
              删除后将同时移除其在各系列导图中的节点引用，且不可撤销。
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={() => setDeleteOpen(false)}
              disabled={deleting}
            >
              取消
            </Button>
            <Button
              type="button"
              variant="destructive"
              size="sm"
              disabled={deleting}
              onClick={() => void handleConfirmDelete()}
              data-testid="confirm-delete-board-item-btn"
              className="gap-1.5"
            >
              {deleting && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
              确认删除
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  );
}
