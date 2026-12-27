import * as React from "react";
import {
  BookmarkPlus,
  ClipboardPaste,
  ExternalLink,
  Loader2,
  Play,
  Sparkles,
  Square,
  X,
} from "lucide-react";
import { MediaDropzone } from "@/components/reverse/MediaDropzone";
import { ProviderModelSelector } from "@/components/reverse/ProviderModelSelector";
import { SaveToProjectDialog } from "@/components/reverse/SaveToProjectDialog";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { CopyButton } from "@/components/ui/copy-button";
import { Progress } from "@/components/ui/progress";
import { useTauriEvent } from "@/hooks/use-tauri-event";
import { useToast } from "@/hooks/use-toast";
import { formatIpcError, ipc, normalizeIpcError } from "@/lib/ipc";
import { generateRequestId } from "@/lib/utils";
import { useAppStore } from "@/stores/app-store";
import {
  APP_NAME,
  IPC_EVENTS,
  type MediaInfo,
  type ReverseProgressEvent,
  type ReverseResult,
  type StyleBias,
} from "@/types";

export interface QuickReversePageProps {
  embedded?: boolean;
}

export function QuickReversePage({ embedded = false }: QuickReversePageProps) {
  const { settings, providers, ffmpegStatus } = useAppStore();
  const { toast } = useToast();

  const [media, setMedia] = React.useState<MediaInfo | null>(null);
  const [importing, setImporting] = React.useState(false);
  const [clipboardHint, setClipboardHint] = React.useState(false);

  const [styleBias, setStyleBias] = React.useState<StyleBias>(
    settings.defaultStyleBias
  );
  const [selectedProviderId, setSelectedProviderId] = React.useState(
    settings.imageProviderId
  );
  const [selectedModel, setSelectedModel] = React.useState(settings.imageModel);

  const [analyzing, setAnalyzing] = React.useState(false);
  const [activeRequestId, setActiveRequestId] = React.useState<string | null>(
    null
  );
  const [progress, setProgress] = React.useState<ReverseProgressEvent | null>(
    null
  );
  const [result, setResult] = React.useState<ReverseResult | null>(null);
  const [errorMsg, setErrorMsg] = React.useState<string | null>(null);
  const [saveOpen, setSaveOpen] = React.useState(false);

  const mediaRef = React.useRef<MediaInfo | null>(null);
  mediaRef.current = media;

  React.useEffect(() => {
    setStyleBias(settings.defaultStyleBias);
  }, [settings.defaultStyleBias]);

  React.useEffect(() => {
    if (media?.mediaKind === "VIDEO") {
      setSelectedProviderId(settings.videoProviderId);
      setSelectedModel(settings.videoModel);
    } else {
      setSelectedProviderId(settings.imageProviderId);
      setSelectedModel(settings.imageModel);
    }
  }, [
    media?.mediaKind,
    settings.imageProviderId,
    settings.imageModel,
    settings.videoProviderId,
    settings.videoModel,
  ]);

  const handleImportClipboard = React.useCallback(
    async (silent = false) => {
      setImporting(true);
      setErrorMsg(null);
      try {
        const imported = await ipc.importMediaFromClipboard();
        setMedia(imported);
        setClipboardHint(false);
        if (!silent) {
          toast({
            title: "已从剪贴板导入图片",
            variant: "success",
          });
        }
      } catch (err) {
        if (!silent) {
          toast({
            title: "未检测到剪贴板图片",
            description: formatIpcError(err),
            variant: "warning",
          });
        }
      } finally {
        setImporting(false);
      }
    },
    [toast]
  );

  const checkAndAutoImportClipboard = React.useCallback(async () => {
    try {
      const inspection = await ipc.checkClipboardMedia();
      if (inspection.hasImage) {
        if (!mediaRef.current) {
          await handleImportClipboard(true);
        } else {
          setClipboardHint(true);
        }
      } else if (inspection.mediaFilePath && !mediaRef.current) {
        setImporting(true);
        try {
          const imported = await ipc.importMediaFile({
            sourcePath: inspection.mediaFilePath,
          });
          setMedia(imported);
        } finally {
          setImporting(false);
        }
      }
    } catch {
      // Ignore silent clipboard inspection error
    }
  }, [handleImportClipboard]);

  // Auto-check clipboard on mount and window focus
  React.useEffect(() => {
    void checkAndAutoImportClipboard();
    const onFocus = () => {
      void checkAndAutoImportClipboard();
    };
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [checkAndAutoImportClipboard]);

  // Listen to backend `origicue://quick-open` event
  useTauriEvent(IPC_EVENTS.QUICK_OPEN, (payload) => {
    if (payload.clipboardHint?.hasImage) {
      void handleImportClipboard(true);
    } else {
      void checkAndAutoImportClipboard();
    }
  });

  useTauriEvent(IPC_EVENTS.REVERSE_PROGRESS, (payload) => {
    if (activeRequestId && payload.requestId !== activeRequestId) return;
    setProgress(payload);
  });

  const handleImportPath = async (sourcePath: string) => {
    setImporting(true);
    setErrorMsg(null);
    try {
      const imported = await ipc.importMediaFile({ sourcePath });
      setMedia(imported);
      setClipboardHint(false);
    } catch (err) {
      toast({
        title: "导入素材失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setImporting(false);
    }
  };

  const handleQuickReverse = async () => {
    if (!media) {
      toast({ title: "请先粘贴截图或选择图片", variant: "warning" });
      return;
    }

    const requestId = generateRequestId("qrev");
    setActiveRequestId(requestId);
    setAnalyzing(true);
    setErrorMsg(null);
    setProgress({
      requestId,
      providerId: selectedProviderId,
      model: selectedModel,
      stage: "preparing",
      progress: 15,
      message: "正在快速反推提示词...",
      partialText: null,
    });

    try {
      const res = await ipc.runReverseAnalysis({
        requestId,
        mediaPath: media.relativePath,
        mediaKind: media.mediaKind,
        styleBias,
        providerId: selectedProviderId,
        model: selectedModel || undefined,
      });
      setResult(res);
      toast({
        title: "快速反推完成",
        variant: "success",
      });
    } catch (err) {
      const normalized = normalizeIpcError(err);
      if (normalized.code !== "CANCELLED") {
        setErrorMsg(normalized.message);
      }
    } finally {
      setAnalyzing(false);
      setActiveRequestId(null);
      setProgress(null);
    }
  };

  const handleCancel = async () => {
    if (!activeRequestId) return;
    await ipc.cancelReverseAnalysis(activeRequestId).catch(() => {});
  };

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

  const quickProviders = React.useMemo(
    () => providers.filter((p) => p.kind !== "clipboard_bridge"),
    [providers]
  );

  return (
    <div
      data-testid="quick-reverse-page"
      className={
        embedded
          ? "flex h-full w-full flex-col overflow-hidden bg-background text-foreground"
          : "flex h-screen w-screen flex-col overflow-hidden bg-background text-foreground"
      }
    >
      {/* Compact Top Bar */}
      <header className="flex shrink-0 items-center justify-between border-b border-border/80 bg-card px-3.5 py-2.5">
        <div className="flex items-center gap-2">
          <div className="flex h-7 w-7 items-center justify-center rounded-lg bg-primary text-primary-foreground">
            <Sparkles className="h-3.5 w-3.5" />
          </div>
          <div>
            <div className="flex items-center gap-1.5">
              <span className="text-xs font-semibold">{APP_NAME} 快速反推</span>
              <Badge variant="secondary" className="px-1.5 py-0 font-mono text-[10px]">
                {settings.globalShortcut}
              </Badge>
            </div>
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
            打开主窗口
          </Button>
          <Button
            type="button"
            variant="ghost"
            size="icon"
            onClick={() => void handleHideQuick()}
            aria-label="隐藏快速小窗"
            className="h-7 w-7 text-muted-foreground hover:text-foreground"
          >
            <X className="h-3.5 w-3.5" />
          </Button>
        </div>
      </header>

      {/* Scrollable Compact Body */}
      <div className="flex-1 space-y-3 overflow-y-auto p-3.5">
        {clipboardHint && (
          <Alert variant="accent" className="items-center justify-between py-2">
            <AlertDescription className="text-xs">
              检测到剪贴板中有新截图
            </AlertDescription>
            <Button
              type="button"
              size="sm"
              variant="secondary"
              onClick={() => void handleImportClipboard(false)}
              className="h-7 shrink-0 gap-1 text-xs"
            >
              <ClipboardPaste className="h-3 w-3" />
              替换导入
            </Button>
          </Alert>
        )}

        <MediaDropzone
          media={media}
          videoPreprocess={null}
          mediaProgress={null}
          ffmpegStatus={ffmpegStatus}
          maxVideoSizeMb={settings.maxVideoSizeMb}
          maxVideoDurationSec={settings.maxVideoDurationSec}
          importing={importing}
          preprocessing={false}
          disabled={analyzing}
          compact
          onImportPath={handleImportPath}
          onImportClipboard={() => handleImportClipboard(false)}
          onClearMedia={() => {
            setMedia(null);
            setResult(null);
          }}
          onUnsupportedFile={(message) =>
            toast({ title: "格式不支持", description: message, variant: "warning" })
          }
        />

        {/* Compact Settings */}
        <Card>
          <CardContent className="p-3.5">
            <ProviderModelSelector
              mediaKind={media?.mediaKind ?? "IMAGE"}
              providers={quickProviders}
              selectedProviderId={selectedProviderId}
              selectedModel={selectedModel}
              styleBias={styleBias}
              enableExperimentalCliBridge={settings.enableExperimentalCliBridge}
              disabled={analyzing}
              compact
              onProviderChange={(id) => {
                setSelectedProviderId(id);
                const found = quickProviders.find((p) => p.id === id);
                if (found) setSelectedModel(found.defaultModel);
              }}
              onModelChange={setSelectedModel}
              onStyleBiasChange={setStyleBias}
            />

            <div className="mt-3 flex items-center gap-2">
              <Button
                type="button"
                disabled={!media || analyzing || importing}
                onClick={() => void handleQuickReverse()}
                data-testid="quick-start-reverse-btn"
                className="h-9 flex-1 gap-1.5 text-xs"
              >
                {analyzing ? (
                  <>
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    正在反推...
                  </>
                ) : (
                  <>
                    <Play className="h-3.5 w-3.5" />
                    一键反推
                  </>
                )}
              </Button>
              {analyzing && (
                <Button
                  type="button"
                  variant="destructive"
                  size="sm"
                  onClick={() => void handleCancel()}
                  className="h-9 gap-1 px-3 text-xs"
                >
                  <Square className="h-3 w-3" />
                  取消
                </Button>
              )}
            </div>

            {progress && (
              <div className="mt-2.5 space-y-1">
                <div className="flex items-center justify-between text-[11px] text-muted-foreground">
                  <span className="truncate">{progress.message}</span>
                  <span className="font-mono">
                    {Math.round(progress.progress)}%
                  </span>
                </div>
                <Progress value={progress.progress} />
              </div>
            )}

            {errorMsg && (
              <Alert variant="destructive" className="mt-2.5 py-2">
                <AlertDescription className="text-xs">
                  {errorMsg}
                </AlertDescription>
              </Alert>
            )}
          </CardContent>
        </Card>

        {/* Compact Result Card */}
        {result && (
          <Card data-testid="quick-reverse-result">
            <CardContent className="space-y-3 p-3.5">
              <div className="flex items-start justify-between gap-2">
                <div className="min-w-0">
                  <h3 className="truncate text-xs font-semibold text-foreground">
                    {result.title}
                  </h3>
                  <p className="font-mono text-[10px] text-muted-foreground">
                    {result.modelUsed} · {(result.elapsedMs / 1000).toFixed(2)}s
                  </p>
                </div>
                <Button
                  type="button"
                  size="sm"
                  onClick={() => setSaveOpen(true)}
                  data-testid="quick-save-btn"
                  className="h-7 shrink-0 gap-1 px-2.5 text-xs"
                >
                  <BookmarkPlus className="h-3.5 w-3.5" />
                  存入项目
                </Button>
              </div>

              <div className="space-y-1">
                <div className="flex items-center justify-between">
                  <span className="text-[11px] font-medium text-muted-foreground">
                    英文提示词
                  </span>
                  <CopyButton text={result.promptEn} label="复制英文" />
                </div>
                <div className="max-h-28 overflow-y-auto rounded-md border border-border/80 bg-secondary/35 p-2.5 font-mono text-[11px] leading-relaxed whitespace-pre-wrap">
                  {result.promptEn}
                </div>
              </div>

              <div className="space-y-1">
                <div className="flex items-center justify-between">
                  <span className="text-[11px] font-medium text-muted-foreground">
                    中文提示词
                  </span>
                  <CopyButton text={result.promptZh} label="复制中文" />
                </div>
                <div className="max-h-24 overflow-y-auto rounded-md border border-border/80 bg-secondary/25 p-2.5 text-xs leading-relaxed whitespace-pre-wrap">
                  {result.promptZh}
                </div>
              </div>
            </CardContent>
          </Card>
        )}
      </div>

      <SaveToProjectDialog
        open={saveOpen}
        onOpenChange={setSaveOpen}
        reverseResult={result}
        defaultProjectId={settings.defaultProjectId}
      />
    </div>
  );
}
