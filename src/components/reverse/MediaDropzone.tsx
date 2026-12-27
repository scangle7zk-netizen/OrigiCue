import * as React from "react";
import { Link } from "react-router-dom";
import {
  AlertTriangle,
  ClipboardPaste,
  Film,
  Grid2x2,
  Image as ImageIcon,
  Loader2,
  RefreshCw,
  Settings,
  Trash2,
  Upload,
} from "lucide-react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Progress } from "@/components/ui/progress";
import { listenFileDrop, pickMediaFilePath, toAssetSrc } from "@/lib/ipc";
import {
  cn,
  formatDuration,
  formatFileSize,
  formatTimestamp,
  getFileExtension,
  isImageExtension,
  isVideoExtension,
} from "@/lib/utils";
import type {
  FfmpegStatus,
  MediaInfo,
  MediaProgressEvent,
  VideoPreprocessResult,
} from "@/types";

export interface MediaDropzoneProps {
  media: MediaInfo | null;
  videoPreprocess: VideoPreprocessResult | null;
  mediaProgress: MediaProgressEvent | null;
  ffmpegStatus: FfmpegStatus;
  maxVideoSizeMb: number;
  maxVideoDurationSec: number;
  importing: boolean;
  preprocessing: boolean;
  disabled?: boolean;
  compact?: boolean;
  onImportPath: (sourcePath: string) => Promise<void>;
  onImportClipboard: () => Promise<void>;
  onPreprocessVideo?: () => Promise<void>;
  onClearMedia: () => void;
  onUnsupportedFile?: (message: string) => void;
}

export function MediaDropzone({
  media,
  videoPreprocess,
  mediaProgress,
  ffmpegStatus,
  maxVideoSizeMb,
  maxVideoDurationSec,
  importing,
  preprocessing,
  disabled = false,
  compact = false,
  onImportPath,
  onImportClipboard,
  onPreprocessVideo,
  onClearMedia,
  onUnsupportedFile,
}: MediaDropzoneProps) {
  const [dragging, setDragging] = React.useState(false);

  const validateAndImportPath = React.useCallback(
    async (filePath: string) => {
      const ext = getFileExtension(filePath);
      if (isVideoExtension(ext)) {
        if (!ffmpegStatus.available) {
          onUnsupportedFile?.(
            "当前未检测到 FFmpeg，视频导入已禁用。请先安装 FFmpeg 或前往设置指定路径；图片导入可正常使用。"
          );
          return;
        }
        await onImportPath(filePath);
        return;
      }

      if (isImageExtension(ext)) {
        await onImportPath(filePath);
        return;
      }

      onUnsupportedFile?.(
        `不支持的文件格式（.${ext || "未知"}）。仅支持 JPG/PNG/WebP 图片${
          ffmpegStatus.available ? "或 MP4/MOV/WebM 视频" : ""
        }。`
      );
    },
    [ffmpegStatus.available, onImportPath, onUnsupportedFile]
  );

  // Listen for native Tauri drag-and-drop paths
  React.useEffect(() => {
    if (disabled) return;
    let active = true;
    let unlisten: (() => void) | null = null;

    void listenFileDrop((paths) => {
      if (!active || disabled || importing) return;
      const first = paths[0];
      if (first) {
        void validateAndImportPath(first);
      }
    }).then((fn) => {
      if (active) {
        unlisten = fn;
      } else {
        fn();
      }
    });

    return () => {
      active = false;
      unlisten?.();
    };
  }, [disabled, importing, validateAndImportPath]);

  // Global Ctrl+V shortcut for pasting clipboard image when not typing in inputs
  React.useEffect(() => {
    if (disabled) return;
    const handleKeyDown = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.key.toLowerCase() !== "v") return;
      const target = e.target as HTMLElement | null;
      const tag = target?.tagName?.toLowerCase();
      const isEditable =
        tag === "input" ||
        tag === "textarea" ||
        Boolean(target?.isContentEditable);
      if (isEditable) return;

      e.preventDefault();
      if (!importing) {
        void onImportClipboard();
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [disabled, importing, onImportClipboard]);

  const handlePickFile = async () => {
    if (disabled || importing) return;
    const picked = await pickMediaFilePath({
      allowVideo: ffmpegStatus.available,
    });
    if (picked) {
      await validateAndImportPath(picked);
    }
  };

  const handleDragOver = (e: React.DragEvent) => {
    e.preventDefault();
    if (!disabled) setDragging(true);
  };

  const handleDragLeave = (e: React.DragEvent) => {
    e.preventDefault();
    setDragging(false);
  };

  const handleDrop = (e: React.DragEvent) => {
    e.preventDefault();
    setDragging(false);
    if (disabled || importing) return;

    const file = e.dataTransfer.files?.[0] as (File & { path?: string }) | undefined;
    if (file?.path) {
      void validateAndImportPath(file.path);
    } else if (file) {
      onUnsupportedFile?.(
        "请在桌面端拖入本地文件，或点击上方「选择本地文件」按钮导入。"
      );
    }
  };

  const mediaPreviewUrl = toAssetSrc(media?.absolutePath);
  const thumbPreviewUrl = toAssetSrc(media?.thumbnailAbsolutePath);
  const contactSheetUrl = toAssetSrc(videoPreprocess?.contactSheetAbsolutePath);

  return (
    <div className="space-y-3" data-testid="media-dropzone">
      {/* FFmpeg unavailable banner (gracefully disables video import only) */}
      {!ffmpegStatus.available && !compact && (
        <Alert variant="warning" data-testid="ffmpeg-unavailable-banner">
          <AlertTriangle />
          <div className="min-w-0 flex-1 space-y-1">
            <AlertTitle className="text-xs">
              未检测到 FFmpeg：视频导入与抽帧已暂停（图片反推完全可用）
            </AlertTitle>
            <AlertDescription className="space-y-1.5 text-[11px]">
              <p>
                在 Windows 中可使用{" "}
                <code className="rounded bg-amber-500/15 px-1 py-0.5 font-mono">
                  winget install Gyan.FFmpeg
                </code>{" "}
                安装，安装后重启应用或在系统设置中手动指定{" "}
                <code className="font-mono">ffmpeg.exe</code> 路径。
              </p>
              <div className="pt-0.5">
                <Button
                  asChild
                  variant="outline"
                  size="sm"
                  className="h-7 gap-1 border-amber-500/40 bg-background/80 px-2.5 text-[11px]"
                >
                  <Link to="/settings">
                    <Settings className="h-3 w-3" />
                    前往设置配置 FFmpeg
                  </Link>
                </Button>
              </div>
            </AlertDescription>
          </div>
        </Alert>
      )}

      {/* Dropzone or Loaded Media Preview */}
      {!media ? (
        <div
          role="button"
          tabIndex={0}
          data-testid="media-dropzone-empty"
          onClick={() => void handlePickFile()}
          onKeyDown={(e) => {
            if (e.key === "Enter" || e.key === " ") {
              e.preventDefault();
              void handlePickFile();
            }
          }}
          onDragOver={handleDragOver}
          onDragLeave={handleDragLeave}
          onDrop={handleDrop}
          className={cn(
            "group relative flex cursor-pointer flex-col items-center justify-center rounded-xl border-2 border-dashed transition-all focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
            compact ? "min-h-[150px] p-4" : "min-h-[210px] p-6",
            dragging
              ? "border-primary bg-accent/50"
              : "border-border/80 bg-secondary/20 hover:border-foreground/35 hover:bg-secondary/35",
            (disabled || importing) && "pointer-events-none opacity-60"
          )}
        >
          <div className="mb-3 flex h-11 w-11 items-center justify-center rounded-xl border border-border bg-card text-muted-foreground shadow-sm transition-transform group-hover:scale-105">
            {importing ? (
              <Loader2 className="h-5 w-5 animate-spin text-foreground" />
            ) : (
              <Upload className="h-5 w-5" />
            )}
          </div>

          <p className="text-center text-sm font-medium text-foreground">
            {importing
              ? "正在导入并解析素材..."
              : "拖拽图片或视频到此处，或点击选择文件"}
          </p>
          <p className="mt-1 text-center text-xs text-muted-foreground">
            支持 JPG / PNG / WebP 图片
            {ffmpegStatus.available
              ? `，以及 MP4 / MOV / WebM 视频（≤ ${maxVideoSizeMb}MB，≤ ${maxVideoDurationSec}秒）`
              : "（视频导入需先安装 FFmpeg）"}
          </p>

          <div
            className="mt-4 flex flex-wrap items-center justify-center gap-2"
            onClick={(e) => e.stopPropagation()}
          >
            <Button
              type="button"
              size="sm"
              variant="secondary"
              disabled={disabled || importing}
              onClick={() => void handlePickFile()}
              data-testid="pick-media-file-btn"
              className="gap-1.5 text-xs"
            >
              <Upload className="h-3.5 w-3.5" />
              选择本地文件
            </Button>
            <Button
              type="button"
              size="sm"
              variant="outline"
              disabled={disabled || importing}
              onClick={() => void onImportClipboard()}
              data-testid="paste-clipboard-image-btn"
              className="gap-1.5 text-xs"
            >
              <ClipboardPaste className="h-3.5 w-3.5" />
              粘贴剪贴板图片 (Ctrl+V)
            </Button>
          </div>
        </div>
      ) : (
        <Card data-testid="media-preview-card" className="overflow-hidden">
          <CardContent className="space-y-3 p-3.5">
            {/* Preview Surface */}
            <div className="relative overflow-hidden rounded-lg border border-border/75 bg-muted/35">
              {media.mediaKind === "VIDEO" ? (
                <video
                  src={mediaPreviewUrl}
                  poster={thumbPreviewUrl}
                  controls
                  playsInline
                  className={cn(
                    "w-full bg-black object-contain",
                    compact ? "max-h-[160px]" : "max-h-[240px]"
                  )}
                />
              ) : (
                <img
                  src={mediaPreviewUrl}
                  alt={media.originalFilename}
                  className={cn(
                    "w-full object-contain",
                    compact ? "max-h-[160px]" : "max-h-[240px]"
                  )}
                />
              )}

              <div className="absolute left-2 top-2 flex items-center gap-1.5">
                <Badge
                  variant="secondary"
                  className="bg-background/85 text-[10px] backdrop-blur-sm"
                >
                  {media.mediaKind === "VIDEO" ? (
                    <Film className="h-3 w-3" />
                  ) : (
                    <ImageIcon className="h-3 w-3" />
                  )}
                  {media.mediaKind === "VIDEO" ? "视频素材" : "图片素材"}
                </Badge>
              </div>
            </div>

            {/* File Metadata & Replace Actions */}
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="min-w-0 flex-1">
                <p
                  className="truncate text-xs font-medium text-foreground"
                  title={media.originalFilename}
                >
                  {media.originalFilename}
                </p>
                <div className="mt-0.5 flex flex-wrap items-center gap-2 font-mono text-[11px] text-muted-foreground">
                  <span>{formatFileSize(media.sizeBytes)}</span>
                  {media.width && media.height && (
                    <span>
                      {media.width}×{media.height}
                    </span>
                  )}
                  {media.durationSec !== null && (
                    <span>{formatDuration(media.durationSec)}</span>
                  )}
                </div>
              </div>

              <div className="flex items-center gap-1">
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  disabled={disabled || importing}
                  onClick={() => void handlePickFile()}
                  className="h-7 px-2 text-xs"
                >
                  更换
                </Button>
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  disabled={disabled || importing}
                  onClick={() => void onImportClipboard()}
                  className="h-7 px-2 text-xs"
                  title="粘贴剪贴板图片替换当前素材"
                >
                  <ClipboardPaste className="h-3.5 w-3.5" />
                </Button>
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  disabled={disabled || importing}
                  onClick={onClearMedia}
                  data-testid="clear-media-btn"
                  className="h-7 w-7 text-muted-foreground hover:text-destructive"
                  title="移除素材"
                  aria-label="移除素材"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                </Button>
              </div>
            </div>

            {media.notice && (
              <p className="rounded-md bg-secondary/50 px-2.5 py-1.5 text-[11px] text-muted-foreground">
                {media.notice}
              </p>
            )}

            {/* Video Preprocessing Progress Bar */}
            {media.mediaKind === "VIDEO" &&
              (preprocessing || mediaProgress) && (
                <div
                  data-testid="video-preprocess-progress"
                  className="space-y-1.5 rounded-lg border border-border/75 bg-secondary/30 p-2.5"
                >
                  <div className="flex items-center justify-between text-[11px]">
                    <span className="flex items-center gap-1.5 font-medium text-foreground">
                      {preprocessing && (
                        <Loader2 className="h-3 w-3 animate-spin" />
                      )}
                      {mediaProgress?.message || "正在预处理视频与抽取关键帧..."}
                    </span>
                    <span className="font-mono text-muted-foreground">
                      {Math.round(mediaProgress?.progress ?? 0)}%
                    </span>
                  </div>
                  <Progress value={mediaProgress?.progress ?? 12} />
                  {mediaProgress?.currentFrame != null &&
                    mediaProgress?.totalFrames != null && (
                      <p className="font-mono text-[10px] text-muted-foreground">
                        已抽取 {mediaProgress.currentFrame} /{" "}
                        {mediaProgress.totalFrames} 帧
                      </p>
                    )}
                </div>
              )}

            {/* Video Keyframes & Contact Sheet Preview */}
            {media.mediaKind === "VIDEO" && !compact && (
              <div className="space-y-2.5 border-t border-border/75 pt-2.5">
                <div className="flex items-center justify-between gap-2">
                  <span className="flex items-center gap-1.5 text-xs font-medium text-foreground">
                    <Grid2x2 className="h-3.5 w-3.5 text-muted-foreground" />
                    关键帧与时间戳拼图
                  </span>
                  {onPreprocessVideo && ffmpegStatus.available && (
                    <Button
                      type="button"
                      variant="outline"
                      size="sm"
                      disabled={disabled || preprocessing}
                      onClick={() => void onPreprocessVideo()}
                      data-testid="preprocess-video-btn"
                      className="h-7 gap-1 px-2 text-[11px]"
                    >
                      <RefreshCw
                        className={cn(
                          "h-3 w-3",
                          preprocessing && "animate-spin"
                        )}
                      />
                      {videoPreprocess ? "重新抽帧" : "预览抽帧与拼图"}
                    </Button>
                  )}
                </div>

                {videoPreprocess && (
                  <div className="space-y-2.5">
                    {contactSheetUrl && (
                      <div className="space-y-1">
                        <span className="text-[11px] text-muted-foreground">
                          时间序列网格拼图（Contact Sheet）
                        </span>
                        <div className="overflow-hidden rounded-lg border border-border/75 bg-muted/35">
                          <img
                            src={contactSheetUrl}
                            alt="视频关键帧拼图"
                            data-testid="contact-sheet-preview"
                            className="max-h-[200px] w-full object-contain"
                          />
                        </div>
                      </div>
                    )}

                    {videoPreprocess.keyframes.length > 0 && (
                      <div className="space-y-1">
                        <span className="text-[11px] text-muted-foreground">
                          均匀采样关键帧（{videoPreprocess.keyframes.length} 帧）
                        </span>
                        <div className="grid grid-cols-3 gap-1.5">
                          {videoPreprocess.keyframes.map((frame) => {
                            const src = toAssetSrc(frame.absolutePath);
                            return (
                              <div
                                key={`${frame.index}-${frame.relativePath}`}
                                className="relative overflow-hidden rounded-md border border-border/75 bg-muted/40"
                              >
                                <img
                                  src={src}
                                  alt={`关键帧 ${frame.index + 1}`}
                                  className="aspect-video w-full object-cover"
                                />
                                <span className="absolute bottom-1 right-1 rounded bg-black/70 px-1 py-0.5 font-mono text-[10px] text-white">
                                  {formatTimestamp(frame.timestampSec)}
                                </span>
                              </div>
                            );
                          })}
                        </div>
                      </div>
                    )}
                  </div>
                )}
              </div>
            )}
          </CardContent>
        </Card>
      )}
    </div>
  );
}
