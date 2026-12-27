import * as React from "react";
import {
  ClipboardPaste,
  CornerDownLeft,
  ImagePlus,
  Link2,
  Loader2,
  Sparkles,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { useToast } from "@/hooks/use-toast";
import { formatIpcError, ipc, listenFileDrop, pickMediaFilePath } from "@/lib/ipc";
import { extractFirstHttpUrl, isStandaloneUrl } from "@/lib/knowledge";
import { cn, getFileExtension, isImageExtension, isVideoExtension } from "@/lib/utils";
import type { FfmpegStatus, KnowledgeItem } from "@/types";

export interface KnowledgeQuickCaptureBarProps {
  ffmpegStatus: FfmpegStatus;
  onCreated: (item: KnowledgeItem) => void;
  onMetadataUpdated: (item: KnowledgeItem) => void;
}

export function KnowledgeQuickCaptureBar({
  ffmpegStatus,
  onCreated,
  onMetadataUpdated,
}: KnowledgeQuickCaptureBarProps) {
  const { toast } = useToast();
  const [text, setText] = React.useState("");
  const [submitting, setSubmitting] = React.useState(false);
  const [dragging, setDragging] = React.useState(false);

  const triggerAsyncLinkMetadata = React.useCallback(
    (url: string, itemId: string) => {
      void ipc
        .fetchLinkMetadata({ url, itemId, downloadImage: true })
        .then(async () => {
          const updated = await ipc.getKnowledgeItem(itemId);
          onMetadataUpdated(updated);
        })
        .catch(() => {
          // Non-blocking: card stays in inbox with raw URL even if fetch fails
        });
    },
    [onMetadataUpdated]
  );

  const captureMediaPaths = React.useCallback(
    async (
      sourcePaths: string[],
      via: "main_bar" | "drag_drop" = "main_bar"
    ) => {
      const validPaths: string[] = [];
      let blockedVideo = false;
      for (const sourcePath of sourcePaths) {
        const ext = getFileExtension(sourcePath);
        if (isVideoExtension(ext) && !ffmpegStatus.available) {
          blockedVideo = true;
          continue;
        }
        if (isImageExtension(ext) || isVideoExtension(ext)) {
          validPaths.push(sourcePath);
        }
      }

      if (validPaths.length === 0) {
        toast({
          title: blockedVideo
            ? "未检测到 FFmpeg，暂不支持视频导入"
            : "不支持的文件类型",
          description: blockedVideo
            ? "图片素材与文本灵感可正常收集。"
            : "目前支持 JPG/PNG/WebP 图片及 MP4/MOV/WebM 视频。",
          variant: "warning",
        });
        return;
      }

      setSubmitting(true);
      try {
        const importedMediaPaths: string[] = [];
        let firstFilename = "";
        let hasVideo = false;

        for (const sourcePath of validPaths.slice(0, 6)) {
          const media = await ipc.importMediaFile({ sourcePath });
          importedMediaPaths.push(media.relativePath);
          if (!firstFilename) firstFilename = media.originalFilename;
          if (media.mediaKind === "VIDEO") hasVideo = true;
        }

        const created = await ipc.createKnowledgeItem({
          kind: hasVideo ? "video" : "image",
          title:
            importedMediaPaths.length > 1
              ? `${firstFilename} 等 ${importedMediaPaths.length} 个素材`
              : firstFilename,
          content: "",
          mediaPaths: importedMediaPaths,
          status: "inbox",
          capturedVia: via,
        });
        onCreated(created);
        toast({
          title:
            importedMediaPaths.length > 1
              ? `已一次收录 ${importedMediaPaths.length} 个素材进灵感箱`
              : `已收进灵感箱（${hasVideo ? "视频" : "图片"}）`,
          description: firstFilename,
          variant: "success",
        });
      } catch (err) {
        toast({
          title: "导入素材建卡失败",
          description: formatIpcError(err),
          variant: "error",
        });
      } finally {
        setSubmitting(false);
      }
    },
    [ffmpegStatus.available, onCreated, toast]
  );

  const handlePasteClipboardImage = React.useCallback(async () => {
    setSubmitting(true);
    try {
      const media = await ipc.importMediaFromClipboard();
      const created = await ipc.createKnowledgeItem({
        kind: "image",
        title: media.originalFilename || "剪贴板截图",
        content: "",
        mediaPaths: [media.relativePath],
        status: "inbox",
        capturedVia: "main_bar",
      });
      onCreated(created);
      toast({
        title: "已粘贴剪贴板图片并收入灵感箱",
        variant: "success",
      });
    } catch (err) {
      toast({
        title: "剪贴板中没有可导入的图片",
        description: formatIpcError(err),
        variant: "warning",
      });
    } finally {
      setSubmitting(false);
    }
  }, [onCreated, toast]);

  // Listen to native Tauri drag-drop onto the main window
  React.useEffect(() => {
    let active = true;
    let unlisten: (() => void) | null = null;

    void listenFileDrop((paths) => {
      if (!active || paths.length === 0) return;
      void captureMediaPaths(paths, "drag_drop");
    }).then((fn) => {
      if (active) unlisten = fn;
      else fn();
    });

    return () => {
      active = false;
      unlisten?.();
    };
  }, [captureMediaPaths]);

  // Global Ctrl+V shortcut for quick image capture when focus is outside inputs
  React.useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.key.toLowerCase() !== "v") return;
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
      if (!submitting) {
        void handlePasteClipboardImage();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [submitting, handlePasteClipboardImage]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    const raw = text.trim();
    if (!raw || submitting) return;

    setSubmitting(true);
    try {
      const detectedUrl = extractFirstHttpUrl(raw);
      const standaloneUrl = isStandaloneUrl(raw);
      const firstLine = raw.split(/\r?\n/)[0]?.trim() ?? "";

      const created = await ipc.createKnowledgeItem({
        kind: detectedUrl ? "link" : "note",
        title: standaloneUrl
          ? detectedUrl ?? firstLine.slice(0, 60)
          : firstLine.slice(0, 60),
        content: standaloneUrl ? "" : raw,
        sourceUrl: detectedUrl,
        status: "inbox",
        capturedVia: "main_bar",
      });

      setText("");
      onCreated(created);
      toast({
        title: detectedUrl ? "已收藏链接，正在抓取网页预览..." : "已收入待整理灵感箱",
        variant: "success",
      });

      if (detectedUrl) {
        triggerAsyncLinkMetadata(detectedUrl, created.id);
      }
    } catch (err) {
      toast({
        title: "快速记录失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setSubmitting(false);
    }
  };

  const handlePickFile = async () => {
    if (submitting) return;
    const picked = await pickMediaFilePath({
      allowVideo: ffmpegStatus.available,
    });
    if (picked) {
      await captureMediaPaths([picked], "main_bar");
    }
  };

  const handleHtmlDrop = (e: React.DragEvent) => {
    e.preventDefault();
    setDragging(false);
    if (submitting) return;

    const files = Array.from(e.dataTransfer.files ?? []) as Array<
      File & { path?: string }
    >;
    const filePaths = files
      .map((f) => f.path)
      .filter((p): p is string => typeof p === "string" && p.length > 0);
    if (filePaths.length > 0) {
      void captureMediaPaths(filePaths, "drag_drop");
      return;
    }

    const droppedUri =
      e.dataTransfer.getData("text/uri-list") ||
      e.dataTransfer.getData("text/plain");
    if (droppedUri && droppedUri.trim()) {
      setText(droppedUri.trim());
    }
  };

  const hasUrlHint = Boolean(extractFirstHttpUrl(text));

  return (
    <form
      onSubmit={(e) => void handleSubmit(e)}
      onDragOver={(e) => {
        e.preventDefault();
        setDragging(true);
      }}
      onDragLeave={(e) => {
        e.preventDefault();
        setDragging(false);
      }}
      onDrop={handleHtmlDrop}
      data-testid="knowledge-quick-capture-bar"
      className={cn(
        "rounded-xl border bg-card p-3 shadow-sm transition-all",
        dragging
          ? "border-primary bg-accent/40 ring-2 ring-ring"
          : "border-border/85"
      )}
    >
      <div className="flex flex-col gap-2 sm:flex-row sm:items-center">
        <div className="relative flex-1">
          <Sparkles className="pointer-events-none absolute left-3 top-2.5 h-4 w-4 text-muted-foreground" />
          <Input
            value={text}
            onChange={(e) => setText(e.target.value)}
            disabled={submitting}
            data-testid="quick-capture-input"
            placeholder="记一句灵感、粘贴链接（自动抓标题与预览），或直接拖拽/Ctrl+V 贴图入灵感箱..."
            className="h-9 pl-9 pr-20 text-xs"
          />
          {hasUrlHint && (
            <Badge
              variant="accent"
              className="pointer-events-none absolute right-2 top-2 px-1.5 py-0 text-[10px]"
            >
              <Link2 className="h-3 w-3" />
              链接
            </Badge>
          )}
        </div>

        <div className="flex shrink-0 items-center gap-1.5">
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={submitting}
            onClick={() => void handlePasteClipboardImage()}
            data-testid="quick-capture-paste-img-btn"
            className="h-9 gap-1 px-2.5 text-xs"
            title="粘贴剪贴板图片新建卡片 (Ctrl+V)"
          >
            <ClipboardPaste className="h-3.5 w-3.5" />
            <span className="hidden md:inline">贴图</span>
          </Button>
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={submitting}
            onClick={() => void handlePickFile()}
            data-testid="quick-capture-pick-file-btn"
            className="h-9 gap-1 px-2.5 text-xs"
            title="选择本地图片或视频新建卡片"
          >
            <ImagePlus className="h-3.5 w-3.5" />
            <span className="hidden md:inline">图片/视频</span>
          </Button>
          <Button
            type="submit"
            size="sm"
            disabled={submitting || !text.trim()}
            data-testid="quick-capture-submit-btn"
            className="h-9 gap-1.5 px-3.5 text-xs"
          >
            {submitting ? (
              <Loader2 className="h-3.5 w-3.5 animate-spin" />
            ) : (
              <CornerDownLeft className="h-3.5 w-3.5" />
            )}
            收入灵感箱
          </Button>
        </div>
      </div>
    </form>
  );
}
