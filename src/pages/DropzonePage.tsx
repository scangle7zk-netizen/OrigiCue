import * as React from "react";
import {
  CheckCircle2,
  GripHorizontal,
  Inbox,
  Loader2,
  Sparkles,
  X,
} from "lucide-react";
import { ipc, listenFileDrop, startWindowDragging } from "@/lib/ipc";
import { extractFirstHttpUrl, isStandaloneUrl } from "@/lib/knowledge";
import { cn, getFileExtension, isImageExtension, isVideoExtension } from "@/lib/utils";

type DropStatus =
  | { state: "idle" }
  | { state: "dragging" }
  | { state: "capturing"; label: string }
  | { state: "success"; label: string }
  | { state: "error"; label: string };

/**
 * 160x160 frameless always-on-top mini dropzone window (`#/dropzone`).
 * Strictly respects `capabilities/dropzone.json` (zero dialog/clipboard/notification plugin calls).
 */
export function DropzonePage() {
  const [status, setStatus] = React.useState<DropStatus>({ state: "idle" });
  const resetTimerRef = React.useRef<number | null>(null);

  const scheduleReset = React.useCallback((delayMs = 1800) => {
    if (resetTimerRef.current !== null) {
      window.clearTimeout(resetTimerRef.current);
    }
    resetTimerRef.current = window.setTimeout(() => {
      setStatus({ state: "idle" });
    }, delayMs);
  }, []);

  React.useEffect(() => {
    return () => {
      if (resetTimerRef.current !== null) {
        window.clearTimeout(resetTimerRef.current);
      }
    };
  }, []);

  const captureLocalPaths = React.useCallback(
    async (paths: string[]) => {
      const validPaths = paths.filter((p) => {
        const ext = getFileExtension(p);
        return isImageExtension(ext) || isVideoExtension(ext);
      });
      if (validPaths.length === 0) {
        setStatus({ state: "error", label: "仅支持图片/视频" });
        scheduleReset(2000);
        return;
      }

      setStatus({ state: "capturing", label: "正在收录文件..." });
      try {
        const importedMediaPaths: string[] = [];
        let firstFilename = "";
        let hasVideo = false;

        for (const sourcePath of validPaths.slice(0, 6)) {
          const info = await ipc.importMediaFile({ sourcePath });
          importedMediaPaths.push(info.relativePath);
          if (!firstFilename) firstFilename = info.originalFilename;
          if (info.mediaKind === "VIDEO") hasVideo = true;
        }

        await ipc.createKnowledgeItem({
          kind: hasVideo ? "video" : "image",
          title:
            importedMediaPaths.length > 1
              ? `${firstFilename} 等 ${importedMediaPaths.length} 个素材`
              : firstFilename || "拖入素材",
          mediaPaths: importedMediaPaths,
          status: "inbox",
          capturedVia: "dropzone",
        });

        setStatus({ state: "success", label: "已收入灵感箱" });
        scheduleReset(1600);
      } catch {
        setStatus({ state: "error", label: "收录失败" });
        scheduleReset(2200);
      }
    },
    [scheduleReset]
  );

  // Listen for native Tauri drag-and-drop file paths
  React.useEffect(() => {
    let active = true;
    let unlisten: (() => void) | null = null;

    void listenFileDrop((paths) => {
      if (!active || paths.length === 0) return;
      void captureLocalPaths(paths);
    }).then((fn) => {
      if (active) unlisten = fn;
      else fn();
    });

    return () => {
      active = false;
      unlisten?.();
    };
  }, [captureLocalPaths]);

  const handleDomDrop = async (e: React.DragEvent) => {
    e.preventDefault();
    e.stopPropagation();

    // 1. Check for local files with path (Electron/WebView fallback)
    const files = Array.from(e.dataTransfer.files ?? []) as Array<
      File & { path?: string }
    >;
    const filePaths = files
      .map((f) => f.path)
      .filter((p): p is string => typeof p === "string" && p.length > 0);
    if (filePaths.length > 0) {
      await captureLocalPaths(filePaths);
      return;
    }

    // 2. Check for dragged web image / link / plain text
    const uriList = e.dataTransfer.getData("text/uri-list")?.trim() ?? "";
    const plainText = e.dataTransfer.getData("text/plain")?.trim() ?? "";
    const html = e.dataTransfer.getData("text/html") ?? "";

    // Extract <img src="https://..."> if dragging a web image
    const imgSrcMatch = /<img[^>]+src=["'](https?:\/\/[^"']+)["']/i.exec(html);
    const draggedUrl =
      extractFirstHttpUrl(uriList) ??
      imgSrcMatch?.[1] ??
      extractFirstHttpUrl(plainText);

    if (!draggedUrl && !plainText) {
      setStatus({ state: "idle" });
      return;
    }

    setStatus({ state: "capturing", label: "正在收入灵感箱..." });
    try {
      const isUrlOnly = Boolean(draggedUrl && (!plainText || isStandaloneUrl(plainText)));
      const created = await ipc.createKnowledgeItem({
        kind: draggedUrl ? "link" : "note",
        title: isUrlOnly
          ? draggedUrl ?? "网页链接"
          : (plainText.split(/\r?\n/)[0]?.slice(0, 60) ?? "拖入灵感"),
        content: isUrlOnly ? "" : plainText,
        sourceUrl: draggedUrl,
        status: "inbox",
        capturedVia: "dropzone",
      });

      if (draggedUrl) {
        void ipc
          .fetchLinkMetadata({
            url: draggedUrl,
            itemId: created.id,
            downloadImage: true,
          })
          .catch(() => {});
      }

      setStatus({ state: "success", label: "已收入灵感箱" });
      scheduleReset(1600);
    } catch {
      setStatus({ state: "error", label: "收录失败" });
      scheduleReset(2200);
    }
  };

  const handleClose = async (e: React.MouseEvent) => {
    e.stopPropagation();
    try {
      await ipc.setDropzoneVisible(false);
    } catch {
      await ipc.hideWindow("dropzone").catch(() => {});
    }
  };

  return (
    <div
      data-testid="dropzone-page"
      onDragOver={(e) => {
        e.preventDefault();
        if (status.state === "idle") {
          setStatus({ state: "dragging" });
        }
      }}
      onDragLeave={(e) => {
        e.preventDefault();
        if (status.state === "dragging") {
          setStatus({ state: "idle" });
        }
      }}
      onDrop={(e) => void handleDomDrop(e)}
      className={cn(
        "relative flex h-screen w-screen select-none flex-col overflow-hidden rounded-2xl border-2 bg-card/95 text-foreground shadow-xl transition-all",
        status.state === "dragging" &&
          "border-primary bg-accent/60 ring-2 ring-ring",
        status.state === "success" &&
          "border-emerald-500/70 bg-emerald-500/10",
        status.state === "error" && "border-destructive/70 bg-destructive/10",
        (status.state === "idle" || status.state === "capturing") &&
          "border-border/90"
      )}
    >
      {/* Top Drag Handle & Hide Button */}
      <div
        data-testid="dropzone-drag-handle"
        onMouseDown={() => void startWindowDragging()}
        className="flex h-6 shrink-0 cursor-move items-center justify-between px-2 text-muted-foreground"
        title="按住拖动悬浮投递窗"
      >
        <span className="flex items-center gap-1 text-[10px] font-medium">
          <Sparkles className="h-2.5 w-2.5 text-accent-foreground" />
          溯词
        </span>
        <GripHorizontal className="h-3.5 w-3.5 opacity-60" />
        <button
          type="button"
          onMouseDown={(e) => e.stopPropagation()}
          onClick={(e) => void handleClose(e)}
          data-testid="dropzone-close-btn"
          aria-label="隐藏悬浮投递窗"
          className="rounded p-0.5 text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground"
        >
          <X className="h-3 w-3" />
        </button>
      </div>

      {/* Main Drop Target */}
      <div
        data-testid="dropzone-drop-area"
        className="flex flex-1 flex-col items-center justify-center gap-1.5 px-2.5 pb-2.5 text-center"
      >
        {status.state === "capturing" ? (
          <>
            <Loader2 className="h-6 w-6 animate-spin text-primary" />
            <span className="text-[11px] font-medium text-foreground">
              {status.label}
            </span>
          </>
        ) : status.state === "success" ? (
          <>
            <CheckCircle2 className="h-6 w-6 text-emerald-600 dark:text-emerald-400" />
            <span
              data-testid="dropzone-success-msg"
              className="text-[11px] font-semibold text-emerald-700 dark:text-emerald-300"
            >
              {status.label}
            </span>
          </>
        ) : status.state === "error" ? (
          <>
            <Inbox className="h-6 w-6 text-destructive" />
            <span className="text-[11px] font-medium text-destructive">
              {status.label}
            </span>
          </>
        ) : (
          <>
            <div
              className={cn(
                "flex h-10 w-10 items-center justify-center rounded-xl border border-dashed border-border bg-secondary/50 transition-transform",
                status.state === "dragging" && "scale-110 border-primary"
              )}
            >
              <Inbox className="h-5 w-5 text-foreground" />
            </div>
            <p className="text-[11px] font-semibold leading-tight text-foreground">
              {status.state === "dragging" ? "松开立即收录" : "拖入灵感"}
            </p>
            <p className="text-[10px] leading-tight text-muted-foreground">
              图片 / 视频 / 链接 / 文本
            </p>
          </>
        )}
      </div>
    </div>
  );
}
