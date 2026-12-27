import * as React from "react";
import {
  ClipboardPaste,
  CornerDownLeft,
  ExternalLink,
  ImagePlus,
  Inbox,
  Link2,
  Loader2,
  Sparkles,
  Trash2,
  Wand2,
  X,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { useTauriEvent } from "@/hooks/use-tauri-event";
import { useToast } from "@/hooks/use-toast";
import { readTextFromClipboard } from "@/lib/clipboard";
import { formatIpcError, ipc, toAssetSrc } from "@/lib/ipc";
import { extractFirstHttpUrl, isStandaloneUrl } from "@/lib/knowledge";
import { cn, parseCommaTags } from "@/lib/utils";
import { QuickReversePage } from "@/pages/QuickReversePage";
import { useAppStore } from "@/stores/app-store";
import {
  APP_NAME,
  IPC_EVENTS,
  type LinkMetadata,
  type MediaInfo,
  type QuickWindowMode,
} from "@/types";

export function QuickWindowPage() {
  const { settings } = useAppStore();
  const { toast } = useToast();

  const [mode, setMode] = React.useState<QuickWindowMode>("capture");

  // Quick capture form state
  const [title, setTitle] = React.useState("");
  const [content, setContent] = React.useState("");
  const [sourceUrl, setSourceUrl] = React.useState("");
  const [linkPreview, setLinkPreview] = React.useState<LinkMetadata | null>(
    null
  );
  const [fetchingLink, setFetchingLink] = React.useState(false);
  const [tagsInput, setTagsInput] = React.useState("");
  const [attachedMedia, setAttachedMedia] = React.useState<MediaInfo[]>([]);
  const [pastingImage, setPastingImage] = React.useState(false);
  const [saving, setSaving] = React.useState(false);

  const lastClipSignatureRef = React.useRef<string>("");
  const lastImportedImageHashRef = React.useRef<string>("");

  const fetchLinkPreviewAsync = React.useCallback((url: string) => {
    setFetchingLink(true);
    void ipc
      .fetchLinkMetadata({ url, itemId: null, downloadImage: false })
      .then((meta) => {
        setLinkPreview(meta);
        setTitle((prev) => prev || meta.title || "");
      })
      .catch(() => {
        // Non-blocking preview failure
      })
      .finally(() => {
        setFetchingLink(false);
      });
  }, []);

  const handlePasteClipboardImage = React.useCallback(
    async (silent = false, knownImageHash?: string | null) => {
      if (
        silent &&
        knownImageHash &&
        knownImageHash === lastImportedImageHashRef.current
      ) {
        return;
      }

      setPastingImage(true);
      try {
        const imported = await ipc.importMediaFromClipboard();
        if (knownImageHash) {
          lastImportedImageHashRef.current = knownImageHash;
        }
        setAttachedMedia((prev) => {
          if (prev.some((m) => m.relativePath === imported.relativePath)) {
            return prev;
          }
          return [...prev, imported];
        });
        if (!silent) {
          toast({ title: "已贴入剪贴板图片", variant: "success" });
        }
      } catch (err) {
        if (!silent) {
          toast({
            title: "剪贴板中没有可导入的图片",
            description: formatIpcError(err),
            variant: "warning",
          });
        }
      } finally {
        setPastingImage(false);
      }
    },
    [toast]
  );

  const inspectClipboardForCapture = React.useCallback(async () => {
    try {
      const inspection = await ipc.checkClipboardMedia();
      if (inspection.hasImage) {
        // Deduplicate by clipboard image content hash so reopening/focusing never writes duplicate PNGs
        const hash = inspection.imageHash ?? null;
        if (hash && hash === lastImportedImageHashRef.current) {
          return;
        }
        await handlePasteClipboardImage(true, hash);
        return;
      }

      const clipText = (await readTextFromClipboard()).trim();
      if (!clipText || clipText === lastClipSignatureRef.current) {
        return;
      }
      lastClipSignatureRef.current = clipText;

      const url = extractFirstHttpUrl(clipText);
      if (url && isStandaloneUrl(clipText)) {
        setSourceUrl((prev) => prev || url);
        fetchLinkPreviewAsync(url);
      } else {
        setContent((prev) => (prev.trim() ? prev : clipText));
        if (url) {
          setSourceUrl((prev) => prev || url);
        }
      }
    } catch {
      // Ignore silent inspection error
    }
  }, [fetchLinkPreviewAsync, handlePasteClipboardImage]);

  // Listen to `origicue://quick-open` with mode switch
  useTauriEvent(IPC_EVENTS.QUICK_OPEN, (payload) => {
    const nextMode: QuickWindowMode = payload.mode ?? "capture";
    setMode(nextMode);
    if (nextMode === "capture") {
      if (payload.clipboardHint?.hasImage) {
        void handlePasteClipboardImage(
          true,
          payload.clipboardHint.imageHash ?? null
        );
      } else {
        void inspectClipboardForCapture();
      }
    }
  });

  // Auto-inspect clipboard once when entering capture mode (avoid duplicate imports on alt-tab focus)
  React.useEffect(() => {
    if (mode !== "capture") return;
    void inspectClipboardForCapture();
  }, [mode, inspectClipboardForCapture]);

  const resetCaptureForm = () => {
    setTitle("");
    setContent("");
    setSourceUrl("");
    setLinkPreview(null);
    setTagsInput("");
    setAttachedMedia([]);
    lastClipSignatureRef.current = "";
  };

  const handleSaveCapture = React.useCallback(async () => {
    if (saving) return;
    const trimmedContent = content.trim();
    const trimmedUrl = sourceUrl.trim() || extractFirstHttpUrl(trimmedContent) || "";
    const trimmedTitle = title.trim();

    if (!trimmedTitle && !trimmedContent && !trimmedUrl && attachedMedia.length === 0) {
      toast({ title: "请输入灵感内容、链接或贴图后再保存", variant: "warning" });
      return;
    }

    const inferredKind =
      attachedMedia.length > 0 && (trimmedContent || trimmedUrl)
        ? "mixed"
        : attachedMedia.length > 0
          ? attachedMedia[0]?.mediaKind === "VIDEO"
            ? "video"
            : "image"
          : trimmedUrl
            ? "link"
            : "note";

    setSaving(true);
    try {
      const created = await ipc.createKnowledgeItem({
        kind: inferredKind,
        title:
          trimmedTitle ||
          linkPreview?.title ||
          (trimmedContent.split(/\r?\n/)[0]?.slice(0, 60) ?? "") ||
          trimmedUrl ||
          attachedMedia[0]?.originalFilename ||
          "快速灵感",
        content: trimmedContent,
        sourceUrl: trimmedUrl || null,
        linkMetadata: linkPreview,
        tags: parseCommaTags(tagsInput),
        mediaPaths: attachedMedia.map((m) => m.relativePath),
        status: "inbox",
        capturedVia: "quick_window",
      });

      if (trimmedUrl && !linkPreview) {
        void ipc
          .fetchLinkMetadata({
            url: trimmedUrl,
            itemId: created.id,
            downloadImage: true,
          })
          .catch(() => {});
      }

      resetCaptureForm();
      toast({ title: "已保存至待整理灵感箱", variant: "success" });
      await ipc.hideWindow("quick").catch(() => {});
    } catch (err) {
      toast({
        title: "保存速记失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setSaving(false);
    }
  }, [
    saving,
    content,
    sourceUrl,
    title,
    attachedMedia,
    linkPreview,
    tagsInput,
    toast,
  ]);

  // Global keyboard shortcuts inside Quick Window: Ctrl+Enter save & hide, Esc hide, Ctrl+V paste image
  React.useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        void ipc.hideWindow("quick").catch(() => {});
        return;
      }

      if (mode === "capture" && (e.ctrlKey || e.metaKey) && e.key === "Enter") {
        e.preventDefault();
        void handleSaveCapture();
        return;
      }

      if (
        mode === "capture" &&
        (e.ctrlKey || e.metaKey) &&
        e.key.toLowerCase() === "v"
      ) {
        const target = e.target as HTMLElement | null;
        const tag = target?.tagName?.toLowerCase();
        if (tag !== "input" && tag !== "textarea") {
          e.preventDefault();
          void handlePasteClipboardImage(false);
        }
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [mode, handleSaveCapture, handlePasteClipboardImage]);

  const handleOpenMainWindow = async () => {
    try {
      await ipc.showWindow("main", true);
    } catch (err) {
      toast({
        title: "无法打开主窗口",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleHideQuick = async () => {
    await ipc.hideWindow("quick").catch(() => {});
  };

  if (mode === "reverse") {
    return (
      <div
        data-testid="quick-window-page"
        className="flex h-screen w-screen flex-col overflow-hidden bg-background"
      >
        <div className="flex shrink-0 items-center justify-between border-b border-border/80 bg-card px-3 py-1.5">
          <div className="inline-flex rounded-lg bg-muted p-0.5">
            <button
              type="button"
              data-testid="quick-mode-capture"
              onClick={() => setMode("capture")}
              className="inline-flex items-center gap-1 rounded-md px-2.5 py-1 text-[11px] font-medium text-muted-foreground hover:text-foreground"
            >
              <Inbox className="h-3 w-3" />
              速记收集
            </button>
            <button
              type="button"
              data-testid="quick-mode-reverse"
              onClick={() => setMode("reverse")}
              className="inline-flex items-center gap-1 rounded-md bg-background px-2.5 py-1 text-[11px] font-semibold text-foreground shadow-sm"
            >
              <Wand2 className="h-3 w-3" />
              快速反推
            </button>
          </div>
          <span className="font-mono text-[10px] text-muted-foreground">
            Esc 隐藏
          </span>
        </div>
        <div className="min-h-0 flex-1 overflow-hidden">
          <QuickReversePage embedded />
        </div>
      </div>
    );
  }

  return (
    <div
      data-testid="quick-window-page"
      className="flex h-screen w-screen flex-col overflow-hidden bg-background text-foreground"
    >
      {/* Top Dual-Mode Header */}
      <header className="flex shrink-0 items-center justify-between gap-2 border-b border-border/80 bg-card px-3.5 py-2.5">
        <div className="flex items-center gap-2">
          <div className="flex h-7 w-7 items-center justify-center rounded-lg bg-primary text-primary-foreground">
            <Sparkles className="h-3.5 w-3.5" />
          </div>
          <div className="inline-flex rounded-lg bg-muted p-0.5">
            <button
              type="button"
              data-testid="quick-mode-capture"
              onClick={() => setMode("capture")}
              className="inline-flex items-center gap-1 rounded-md bg-background px-2.5 py-1 text-[11px] font-semibold text-foreground shadow-sm"
            >
              <Inbox className="h-3 w-3" />
              速记收集
            </button>
            <button
              type="button"
              data-testid="quick-mode-reverse"
              onClick={() => setMode("reverse")}
              className="inline-flex items-center gap-1 rounded-md px-2.5 py-1 text-[11px] font-medium text-muted-foreground hover:text-foreground"
            >
              <Wand2 className="h-3 w-3" />
              快速反推
            </button>
          </div>
        </div>

        <div className="flex items-center gap-1">
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={() => void handleOpenMainWindow()}
            data-testid="quick-open-main-btn"
            className="h-7 gap-1 px-2 text-xs"
          >
            <ExternalLink className="h-3 w-3" />
            主窗口
          </Button>
          <Button
            type="button"
            variant="ghost"
            size="icon"
            onClick={() => void handleHideQuick()}
            aria-label="隐藏快捷小窗"
            className="h-7 w-7 text-muted-foreground hover:text-foreground"
          >
            <X className="h-3.5 w-3.5" />
          </Button>
        </div>
      </header>

      {/* Capture Mode Body */}
      <div
        data-testid="quick-capture-panel"
        className="flex-1 space-y-3 overflow-y-auto p-3.5"
      >
        <div className="flex items-center justify-between text-[11px] text-muted-foreground">
          <span>
            {APP_NAME} 灵感速记 · 存入「待整理」灵感箱
          </span>
          <Badge variant="secondary" className="font-mono text-[10px]">
            {settings.globalShortcut}
          </Badge>
        </div>

        <div className="space-y-1.5">
          <Label htmlFor="quick-capture-content">灵感 / 想法 / 提示词内容</Label>
          <Textarea
            id="quick-capture-content"
            data-testid="quick-capture-content-textarea"
            value={content}
            onChange={(e) => setContent(e.target.value)}
            rows={5}
            autoFocus
            placeholder="记一句闪现的灵感、粘贴文本或提示词，可同时附加多张截图..."
            className="text-xs leading-relaxed"
          />
        </div>

        {/* Optional Source URL */}
        <div className="space-y-1.5">
          <Label
            htmlFor="quick-capture-url"
            className="flex items-center gap-1 text-xs"
          >
            <Link2 className="h-3.5 w-3.5 text-muted-foreground" />
            来源链接（可选，自动识别剪贴板 URL）
          </Label>
          <div className="flex gap-1.5">
            <Input
              id="quick-capture-url"
              data-testid="quick-capture-url-input"
              value={sourceUrl}
              onChange={(e) => setSourceUrl(e.target.value)}
              placeholder="https://..."
              className="h-8 flex-1 font-mono text-xs"
            />
            {sourceUrl.trim() && (
              <Button
                type="button"
                variant="outline"
                size="sm"
                disabled={fetchingLink}
                onClick={() => fetchLinkPreviewAsync(sourceUrl.trim())}
                className="h-8 shrink-0 px-2 text-xs"
              >
                {fetchingLink ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  "抓预览"
                )}
              </Button>
            )}
          </div>
          {linkPreview && (
            <div className="rounded-md border border-border/75 bg-secondary/30 p-2 text-[11px]">
              <div className="font-medium text-foreground">
                {linkPreview.title || linkPreview.siteName}
              </div>
              {linkPreview.description && (
                <p className="mt-0.5 line-clamp-2 text-muted-foreground">
                  {linkPreview.description}
                </p>
              )}
            </div>
          )}
        </div>

        {/* Title & Tags */}
        <div className="grid grid-cols-2 gap-2">
          <div className="space-y-1">
            <Label htmlFor="quick-capture-title" className="text-[11px]">
              标题（留空自动生成）
            </Label>
            <Input
              id="quick-capture-title"
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder="可选标题"
              className="h-8 text-xs"
            />
          </div>
          <div className="space-y-1">
            <Label htmlFor="quick-capture-tags" className="text-[11px]">
              标签（逗号分隔）
            </Label>
            <Input
              id="quick-capture-tags"
              value={tagsInput}
              onChange={(e) => setTagsInput(e.target.value)}
              placeholder="想法, 待办"
              className="h-8 text-xs"
            />
          </div>
        </div>

        {/* Multi-image Clipboard Attachments */}
        <div className="space-y-2">
          <div className="flex items-center justify-between">
            <span className="text-xs font-medium text-muted-foreground">
              附带图片（{attachedMedia.length}）
            </span>
            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={pastingImage}
              onClick={() => void handlePasteClipboardImage(false)}
              data-testid="quick-capture-paste-img-btn"
              className="h-7 gap-1 px-2 text-xs"
            >
              {pastingImage ? (
                <Loader2 className="h-3 w-3 animate-spin" />
              ) : (
                <ClipboardPaste className="h-3 w-3" />
              )}
              贴入剪贴板图片
            </Button>
          </div>

          {attachedMedia.length > 0 && (
            <div className="grid grid-cols-3 gap-2">
              {attachedMedia.map((media) => (
                <div
                  key={media.relativePath}
                  className="group relative overflow-hidden rounded-lg border border-border/80 bg-muted/40"
                >
                  <img
                    src={toAssetSrc(media.absolutePath)}
                    alt={media.originalFilename}
                    className="aspect-video w-full object-cover"
                  />
                  <button
                    type="button"
                    onClick={() =>
                      setAttachedMedia((prev) =>
                        prev.filter((m) => m.relativePath !== media.relativePath)
                      )
                    }
                    aria-label="移除附图"
                    className="absolute right-1 top-1 rounded bg-black/65 p-0.5 text-white hover:bg-destructive"
                  >
                    <Trash2 className="h-3 w-3" />
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>

      {/* Footer Submit Bar */}
      <footer className="flex shrink-0 items-center justify-between gap-2 border-t border-border/80 bg-card px-3.5 py-2.5">
        <div className="flex items-center gap-1.5 text-[11px] text-muted-foreground">
          <ImagePlus className="h-3.5 w-3.5" />
          <span>Ctrl+Enter 保存并隐藏 · Esc 隐藏</span>
        </div>

        <Button
          type="button"
          size="sm"
          disabled={saving}
          onClick={() => void handleSaveCapture()}
          data-testid="quick-capture-save-btn"
          className={cn("h-8 gap-1.5 px-3.5 text-xs")}
        >
          {saving ? (
            <Loader2 className="h-3.5 w-3.5 animate-spin" />
          ) : (
            <CornerDownLeft className="h-3.5 w-3.5" />
          )}
          收入待整理
        </Button>
      </footer>
    </div>
  );
}
