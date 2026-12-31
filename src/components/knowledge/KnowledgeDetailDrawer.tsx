import * as React from "react";
import {
  Archive,
  BookmarkPlus,
  ClipboardList,
  ClipboardPaste,
  ExternalLink,
  ImagePlus,
  LayoutGrid,
  Link2,
  Loader2,
  Pin,
  RefreshCw,
  Save,
  Sparkles,
  Star,
  Trash2,
  Undo2,
  Wand2,
  X,
} from "lucide-react";
import { SaveKnowledgeToBoardDialog } from "@/components/boards/SaveKnowledgeToBoardDialog";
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
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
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
import { cn, formatDateTime, parseCommaTags } from "@/lib/utils";
import {
  KNOWLEDGE_CAPTURE_SOURCE_LABELS,
  KNOWLEDGE_KIND_LABELS,
  KNOWLEDGE_STATUS_LABELS,
  type FfmpegStatus,
  type KnowledgeCategory,
  type KnowledgeItem,
  type KnowledgeItemStatus,
} from "@/types";

export interface KnowledgeDetailDrawerProps {
  item: KnowledgeItem | null;
  categories: KnowledgeCategory[];
  ffmpegStatus: FfmpegStatus;
  organizing: boolean;
  isClipboardMode: boolean;
  onClose: () => void;
  onUpdated: (item: KnowledgeItem) => void;
  onDeleted: (itemId: string) => void;
  onOrganize: (
    item: KnowledgeItem,
    options: { allowOverwriteTitle: boolean }
  ) => Promise<void>;
  onOpenClipboardOrganize: (item: KnowledgeItem) => void;
  onUndoOrganize: (item: KnowledgeItem) => Promise<void>;
  onSendToReverse: (mediaPath: string) => void;
  onOpenSaveToProject: (item: KnowledgeItem) => void;
}

export function KnowledgeDetailDrawer({
  item,
  categories,
  ffmpegStatus,
  organizing,
  isClipboardMode,
  onClose,
  onUpdated,
  onDeleted,
  onOrganize,
  onOpenClipboardOrganize,
  onUndoOrganize,
  onSendToReverse,
  onOpenSaveToProject,
}: KnowledgeDetailDrawerProps) {
  const { toast } = useToast();

  const [title, setTitle] = React.useState("");
  const [content, setContent] = React.useState("");
  const [summary, setSummary] = React.useState("");
  const [sourceUrl, setSourceUrl] = React.useState("");
  const [categoryId, setCategoryId] = React.useState<string>("__NONE__");
  const [tagsText, setTagsText] = React.useState("");
  const [status, setStatus] = React.useState<KnowledgeItemStatus>("inbox");
  const [pinned, setPinned] = React.useState(false);
  const [favorite, setFavorite] = React.useState(false);
  const [mediaPaths, setMediaPaths] = React.useState<string[]>([]);
  const [allowOverwriteTitle, setAllowOverwriteTitle] = React.useState(false);

  const [saving, setSaving] = React.useState(false);
  const [fetchingMeta, setFetchingMeta] = React.useState(false);
  const [deleteConfirmOpen, setDeleteConfirmOpen] = React.useState(false);
  const [deleting, setDeleting] = React.useState(false);
  const [saveToBoardOpen, setSaveToBoardOpen] = React.useState(false);

  React.useEffect(() => {
    if (!item) return;
    setTitle(item.title);
    setContent(item.content);
    setSummary(item.summary);
    setSourceUrl(item.sourceUrl ?? "");
    setCategoryId(item.categoryId ?? "__NONE__");
    setTagsText(item.tags.map((t) => t.name).join(", "));
    setStatus(item.status);
    setPinned(item.pinned);
    setFavorite(item.favorite);
    setMediaPaths(item.media.map((m) => m.mediaPath));
    setAllowOverwriteTitle(false);
  }, [item]);

  React.useEffect(() => {
    if (!item) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !deleteConfirmOpen) {
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [item, deleteConfirmOpen, onClose]);

  if (!item) return null;

  const handleSave = async () => {
    setSaving(true);
    try {
      const updated = await ipc.updateKnowledgeItem(item.id, {
        title: title.trim(),
        content,
        summary: summary.trim(),
        sourceUrl: sourceUrl.trim() || null,
        categoryId: categoryId === "__NONE__" ? null : categoryId,
        tags: parseCommaTags(tagsText),
        status,
        pinned,
        favorite,
        mediaPaths,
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

  const handleAddMediaFile = async () => {
    const picked = await pickMediaFilePath({
      allowVideo: ffmpegStatus.available,
    });
    if (!picked) return;
    try {
      const imported = await ipc.importMediaFile({ sourcePath: picked });
      const nextPaths = [...mediaPaths, imported.relativePath];
      setMediaPaths(nextPaths);
      const updated = await ipc.updateKnowledgeItem(item.id, {
        mediaPaths: nextPaths,
      });
      onUpdated(updated);
      toast({ title: "已附加媒体素材", variant: "success" });
    } catch (err) {
      toast({
        title: "添加媒体失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleAddMediaClipboard = async () => {
    try {
      const imported = await ipc.importMediaFromClipboard();
      const nextPaths = [...mediaPaths, imported.relativePath];
      setMediaPaths(nextPaths);
      const updated = await ipc.updateKnowledgeItem(item.id, {
        mediaPaths: nextPaths,
      });
      onUpdated(updated);
      toast({ title: "已粘贴剪贴板图片", variant: "success" });
    } catch (err) {
      toast({
        title: "粘贴剪贴板图片失败",
        description: formatIpcError(err),
        variant: "warning",
      });
    }
  };

  const handleRemoveMedia = async (pathToRemove: string) => {
    const nextPaths = mediaPaths.filter((p) => p !== pathToRemove);
    setMediaPaths(nextPaths);
    try {
      const updated = await ipc.updateKnowledgeItem(item.id, {
        mediaPaths: nextPaths,
      });
      onUpdated(updated);
    } catch (err) {
      toast({
        title: "移除媒体失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleOpenExternalUrl = async () => {
    const url = sourceUrl.trim() || item.sourceUrl;
    if (!url) return;
    try {
      await ipc.openExternalUrl(url);
    } catch (err) {
      toast({
        title: "无法打开链接",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleRefreshLinkMeta = async () => {
    const url = sourceUrl.trim() || item.sourceUrl;
    if (!url) return;
    setFetchingMeta(true);
    try {
      await ipc.fetchLinkMetadata({
        url,
        itemId: item.id,
        downloadImage: true,
      });
      const refreshed = await ipc.getKnowledgeItem(item.id);
      onUpdated(refreshed);
      toast({ title: "已刷新链接预览信息", variant: "success" });
    } catch (err) {
      toast({
        title: "抓取链接元信息失败",
        description: formatIpcError(err),
        variant: "warning",
      });
    } finally {
      setFetchingMeta(false);
    }
  };

  const handleToggleArchive = async () => {
    const nextStatus: KnowledgeItemStatus =
      status === "archived" ? "organized" : "archived";
    setStatus(nextStatus);
    try {
      const updated = await ipc.updateKnowledgeItem(item.id, {
        status: nextStatus,
      });
      onUpdated(updated);
      toast({
        title: nextStatus === "archived" ? "已归档条目" : "已从归档恢复",
        variant: "success",
      });
    } catch (err) {
      toast({
        title: "更新状态失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleConfirmDelete = async () => {
    setDeleting(true);
    try {
      await ipc.deleteKnowledgeItem(item.id);
      toast({ title: "已删除该知识条目", variant: "success" });
      setDeleteConfirmOpen(false);
      onDeleted(item.id);
      onClose();
    } catch (err) {
      toast({
        title: "删除失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setDeleting(false);
    }
  };

  const firstMedia = item.media[0] ?? null;
  const copyPayload = [title.trim(), summary.trim(), content.trim(), sourceUrl.trim()]
    .filter(Boolean)
    .join("\n\n");

  return (
    <>
      <div
        className="fixed inset-0 z-40 bg-black/40 backdrop-blur-[1px]"
        onClick={onClose}
      />
      <aside
        data-testid="knowledge-detail-drawer"
        aria-label="知识条目详情抽屉"
        className="fixed inset-y-0 right-0 z-50 flex w-full max-w-xl flex-col border-l border-border bg-card shadow-2xl"
      >
        {/* Header */}
        <div className="flex items-center justify-between gap-2 border-b border-border/80 px-5 py-3.5">
          <div className="flex min-w-0 flex-wrap items-center gap-1.5">
            <Badge variant="outline" className="text-[10px]">
              {KNOWLEDGE_KIND_LABELS[item.kind]}
            </Badge>
            <Badge
              variant={item.status === "inbox" ? "warning" : "secondary"}
              className="text-[10px]"
            >
              {KNOWLEDGE_STATUS_LABELS[item.status]}
            </Badge>
            <span className="text-[11px] text-muted-foreground">
              来源：{KNOWLEDGE_CAPTURE_SOURCE_LABELS[item.capturedVia]}
            </span>
          </div>

          <div className="flex shrink-0 items-center gap-1">
            <CopyButton text={copyPayload} label="复制全文" />
            <Button
              type="button"
              variant="ghost"
              size="icon"
              onClick={onClose}
              aria-label="关闭详情抽屉"
              className="h-8 w-8"
            >
              <X className="h-4 w-4" />
            </Button>
          </div>
        </div>

        {/* Scrollable Body */}
        <div className="flex-1 space-y-5 overflow-y-auto p-5">
          {/* Cross-Module Linkage & AI Organize Toolbar */}
          <div className="space-y-3 rounded-xl border border-border/80 bg-secondary/25 p-3.5">
            <div className="flex flex-wrap items-center gap-2">
              <Button
                type="button"
                size="sm"
                disabled={organizing}
                onClick={() => {
                  if (isClipboardMode) {
                    onOpenClipboardOrganize(item);
                  } else {
                    void onOrganize(item, { allowOverwriteTitle });
                  }
                }}
                data-testid="drawer-organize-btn"
                className="h-8 gap-1.5 text-xs"
              >
                {organizing ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                ) : isClipboardMode ? (
                  <ClipboardList className="h-3.5 w-3.5" />
                ) : (
                  <Sparkles className="h-3.5 w-3.5" />
                )}
                {isClipboardMode ? "剪贴板整理" : "一键 AI 整理"}
              </Button>

              {item.hasUndoSnapshot && (
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  disabled={organizing}
                  onClick={() => void onUndoOrganize(item)}
                  data-testid="drawer-undo-organize-btn"
                  className="h-8 gap-1.5 border-amber-500/40 text-xs text-amber-800 dark:text-amber-300"
                >
                  <Undo2 className="h-3.5 w-3.5" />
                  撤销本次整理
                </Button>
              )}

              {firstMedia && (
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  onClick={() => onSendToReverse(firstMedia.mediaPath)}
                  data-testid="knowledge-send-to-reverse-btn"
                  className="h-8 gap-1.5 text-xs"
                >
                  <Wand2 className="h-3.5 w-3.5" />
                  送去反推
                </Button>
              )}

              <Button
                type="button"
                size="sm"
                variant="outline"
                onClick={() => onOpenSaveToProject(item)}
                data-testid="knowledge-save-to-project-btn"
                className="h-8 gap-1.5 text-xs"
              >
                <BookmarkPlus className="h-3.5 w-3.5" />
                存入项目
              </Button>

              <Button
                type="button"
                size="sm"
                variant="outline"
                onClick={() => setSaveToBoardOpen(true)}
                data-testid="knowledge-save-to-board-btn"
                className="h-8 gap-1.5 text-xs"
              >
                <LayoutGrid className="h-3.5 w-3.5" />
                收入 DIY 面板
              </Button>
            </div>

            <div className="flex flex-wrap items-center justify-between gap-2 text-[11px] text-muted-foreground">
              <label className="inline-flex cursor-pointer items-center gap-1.5">
                <Switch
                  checked={allowOverwriteTitle}
                  onCheckedChange={setAllowOverwriteTitle}
                />
                <span>整理时允许覆盖手动标题</span>
              </label>
              <span>更新于 {formatDateTime(item.updatedAt)}</span>
            </div>

            {(item.organizedBy || item.organizedAt) && (
              <div
                data-testid="drawer-organized-meta"
                className="flex flex-wrap items-center gap-x-3 gap-y-1 border-t border-border/60 pt-2 text-[11px] text-muted-foreground"
              >
                {item.organizedBy && (
                  <span>
                    整理模型：<strong className="font-mono font-medium text-foreground">{item.organizedBy}</strong>
                  </span>
                )}
                {item.organizedAt && (
                  <span>整理时间：{formatDateTime(item.organizedAt)}</span>
                )}
              </div>
            )}
          </div>

          {/* Core Editable Fields */}
          <div className="space-y-3.5">
            <div className="space-y-1.5">
              <Label htmlFor="drawer-title-input">标题</Label>
              <Input
                id="drawer-title-input"
                data-testid="drawer-title-input"
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                placeholder="输入条目名称"
                className="h-9 text-sm font-medium"
              />
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="drawer-summary-input">摘要</Label>
              <Textarea
                id="drawer-summary-input"
                value={summary}
                onChange={(e) => setSummary(e.target.value)}
                rows={2}
                placeholder="AI 提炼或手写的一句话摘要..."
                className="text-xs"
              />
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="drawer-content-input">正文 / 提示词内容</Label>
              <Textarea
                id="drawer-content-input"
                data-testid="drawer-content-input"
                value={content}
                onChange={(e) => setContent(e.target.value)}
                rows={7}
                placeholder="记录完整灵感、摘录或提示词..."
                className="font-mono text-xs leading-relaxed"
              />
            </div>

            {/* Category & Status */}
            <div className="grid grid-cols-2 gap-3">
              <div className="space-y-1.5">
                <Label htmlFor="drawer-category-select">分类</Label>
                <Select value={categoryId} onValueChange={setCategoryId}>
                  <SelectTrigger id="drawer-category-select" className="h-9 text-xs">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="__NONE__">未分类</SelectItem>
                    {categories.map((cat) => (
                      <SelectItem key={cat.id} value={cat.id}>
                        {cat.name}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </div>

              <div className="space-y-1.5">
                <Label htmlFor="drawer-status-select">处理状态</Label>
                <Select
                  value={status}
                  onValueChange={(v) => setStatus(v as KnowledgeItemStatus)}
                >
                  <SelectTrigger id="drawer-status-select" className="h-9 text-xs">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="inbox">待整理（灵感箱）</SelectItem>
                    <SelectItem value="organized">已整理</SelectItem>
                    <SelectItem value="archived">已归档</SelectItem>
                  </SelectContent>
                </Select>
              </div>
            </div>

            {/* Tags */}
            <div className="space-y-1.5">
              <Label htmlFor="drawer-tags-input">标签（逗号分隔）</Label>
              <Input
                id="drawer-tags-input"
                value={tagsText}
                onChange={(e) => setTagsText(e.target.value)}
                placeholder="设计参考, 光影, 待验证"
                className="h-9 text-xs"
              />
            </div>

            {/* Source URL */}
            <div className="space-y-1.5">
              <Label htmlFor="drawer-url-input" className="flex items-center gap-1.5">
                <Link2 className="h-3.5 w-3.5 text-muted-foreground" />
                <span>来源链接</span>
                {item.sourceDomain && (
                  <Badge variant="outline" className="px-1.5 py-0 font-mono text-[10px]">
                    {item.sourceDomain}
                  </Badge>
                )}
              </Label>
              <div className="flex gap-1.5">
                <Input
                  id="drawer-url-input"
                  value={sourceUrl}
                  onChange={(e) => setSourceUrl(e.target.value)}
                  placeholder="https://..."
                  className="h-9 flex-1 font-mono text-xs"
                />
                {sourceUrl.trim() && (
                  <>
                    <Button
                      type="button"
                      variant="outline"
                      size="sm"
                      onClick={() => void handleOpenExternalUrl()}
                      data-testid="drawer-open-external-url-btn"
                      className="h-9 shrink-0 gap-1 px-2.5 text-xs"
                      title="在浏览器打开原链接"
                    >
                      <ExternalLink className="h-3.5 w-3.5" />
                      打开
                    </Button>
                    <Button
                      type="button"
                      variant="outline"
                      size="icon"
                      disabled={fetchingMeta}
                      onClick={() => void handleRefreshLinkMeta()}
                      className="h-9 w-9 shrink-0"
                      title="重新抓取链接元信息"
                      aria-label="重新抓取链接元信息"
                    >
                      <RefreshCw
                        className={cn(
                          "h-3.5 w-3.5",
                          fetchingMeta && "animate-spin"
                        )}
                      />
                    </Button>
                  </>
                )}
              </div>
              {item.linkMetadata && (
                <div className="rounded-lg border border-border/75 bg-secondary/20 p-2.5 text-[11px] text-muted-foreground">
                  <div className="font-medium text-foreground">
                    {item.linkMetadata.title || item.linkMetadata.siteName || "已抓取网页信息"}
                  </div>
                  {item.linkMetadata.description && (
                    <p className="mt-0.5 line-clamp-2">
                      {item.linkMetadata.description}
                    </p>
                  )}
                </div>
              )}
            </div>

            {/* Pin & Favorite Switches */}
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

          {/* Media Attachments Manager */}
          <div className="space-y-2.5">
            <div className="flex items-center justify-between gap-2">
              <Label className="text-xs font-semibold">
                附带媒体素材（{item.media.length}）
              </Label>
              <div className="flex items-center gap-1.5">
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  onClick={() => void handleAddMediaClipboard()}
                  className="h-7 gap-1 px-2 text-[11px]"
                >
                  <ClipboardPaste className="h-3 w-3" />
                  贴图
                </Button>
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  onClick={() => void handleAddMediaFile()}
                  className="h-7 gap-1 px-2 text-[11px]"
                >
                  <ImagePlus className="h-3 w-3" />
                  添加文件
                </Button>
              </div>
            </div>

            {item.media.length === 0 ? (
              <p className="rounded-lg border border-dashed border-border p-4 text-center text-xs text-muted-foreground">
                暂无附带图片或视频，可随时添加参考素材。
              </p>
            ) : (
              <div className="grid grid-cols-2 gap-2.5">
                {item.media.map((m) => {
                  const src = toAssetSrc(m.absolutePath);
                  return (
                    <div
                      key={m.id}
                      className="group relative overflow-hidden rounded-lg border border-border/80 bg-muted/35"
                    >
                      {m.mediaType === "VIDEO" ? (
                        <video
                          src={src}
                          controls
                          className="aspect-video w-full bg-black object-contain"
                        />
                      ) : (
                        <img
                          src={src}
                          alt="附件预览"
                          className="aspect-video w-full object-cover"
                        />
                      )}
                      <div className="absolute right-1.5 top-1.5 flex gap-1">
                        <Button
                          type="button"
                          variant="secondary"
                          size="icon"
                          onClick={() => onSendToReverse(m.mediaPath)}
                          className="h-6 w-6 bg-background/85 backdrop-blur-sm"
                          title="将此素材送去反推"
                          aria-label="将此素材送去反推"
                        >
                          <Wand2 className="h-3 w-3" />
                        </Button>
                        <Button
                          type="button"
                          variant="destructive"
                          size="icon"
                          onClick={() => void handleRemoveMedia(m.mediaPath)}
                          className="h-6 w-6"
                          title="移除附件"
                          aria-label="移除附件"
                        >
                          <X className="h-3 w-3" />
                        </Button>
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        </div>

        {/* Footer */}
        <div className="flex items-center justify-between gap-2 border-t border-border/80 bg-secondary/20 px-5 py-3">
          <div className="flex items-center gap-1.5">
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={() => void handleToggleArchive()}
              className="h-8 gap-1 text-xs"
            >
              <Archive className="h-3.5 w-3.5" />
              {status === "archived" ? "取消归档" : "归档"}
            </Button>
            <Button
              type="button"
              variant="ghost"
              size="sm"
              onClick={() => setDeleteConfirmOpen(true)}
              data-testid="drawer-delete-btn"
              className="h-8 gap-1 text-xs text-destructive hover:text-destructive"
            >
              <Trash2 className="h-3.5 w-3.5" />
              删除
            </Button>
          </div>

          <Button
            type="button"
            size="sm"
            disabled={saving}
            onClick={() => void handleSave()}
            data-testid="drawer-save-btn"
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

      {/* Delete Confirmation Dialog */}
      <Dialog open={deleteConfirmOpen} onOpenChange={setDeleteConfirmOpen}>
        <DialogContent
          data-testid="delete-knowledge-confirm-dialog"
          className="max-w-sm"
        >
          <DialogHeader>
            <DialogTitle>确认删除该知识条目？</DialogTitle>
            <DialogDescription>
              删除「{item.title || "未命名灵感"}」后将无法恢复。
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={() => setDeleteConfirmOpen(false)}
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
              data-testid="confirm-delete-knowledge-btn"
              className="gap-1.5"
            >
              {deleting && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
              确认删除
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
      {/* Save to DIY Board Dialog */}
      <SaveKnowledgeToBoardDialog
        open={saveToBoardOpen}
        onOpenChange={setSaveToBoardOpen}
        knowledgeItem={item}
      />
    </>
  );
}
