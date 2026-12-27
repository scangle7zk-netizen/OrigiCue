import * as React from "react";
import { useLocation, useNavigate } from "react-router-dom";
import {
  AlertCircle,
  Loader2,
  Play,
  Square,
  Wand2,
} from "lucide-react";
import { ClipboardBridgePanel } from "@/components/reverse/ClipboardBridgePanel";
import { MediaDropzone } from "@/components/reverse/MediaDropzone";
import { ProviderModelSelector } from "@/components/reverse/ProviderModelSelector";
import {
  ReverseResultPanel,
  type RefinementHistoryEntry,
} from "@/components/reverse/ReverseResultPanel";
import { SaveToProjectDialog } from "@/components/reverse/SaveToProjectDialog";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { CopyButton } from "@/components/ui/copy-button";
import { Label } from "@/components/ui/label";
import { Progress } from "@/components/ui/progress";
import { Textarea } from "@/components/ui/textarea";
import { useTauriEvent } from "@/hooks/use-tauri-event";
import { useToast } from "@/hooks/use-toast";
import { formatIpcError, ipc, normalizeIpcError } from "@/lib/ipc";
import { generateRequestId } from "@/lib/utils";
import { useAppStore } from "@/stores/app-store";
import {
  IPC_EVENTS,
  type IpcError,
  type MediaInfo,
  type MediaKind,
  type MediaProgressEvent,
  type ReverseProgressEvent,
  type ReverseResult,
  type StyleBias,
  type VideoPreprocessResult,
} from "@/types";

export function WorkbenchPage() {
  const navigate = useNavigate();
  const location = useLocation();
  const { settings, providers, ffmpegStatus } = useAppStore();
  const { toast } = useToast();

  // Media & video preprocessing state
  const [media, setMedia] = React.useState<MediaInfo | null>(null);
  const [importing, setImporting] = React.useState(false);
  const [preprocessing, setPreprocessing] = React.useState(false);
  const [videoPreprocess, setVideoPreprocess] =
    React.useState<VideoPreprocessResult | null>(null);
  const [mediaProgress, setMediaProgress] =
    React.useState<MediaProgressEvent | null>(null);

  // Reverse config state
  const [styleBias, setStyleBias] = React.useState<StyleBias>(
    settings.defaultStyleBias
  );
  const [selectedProviderId, setSelectedProviderId] = React.useState<string>(
    settings.imageProviderId
  );
  const [selectedModel, setSelectedModel] = React.useState<string>(
    settings.imageModel
  );
  const [notes, setNotes] = React.useState("");

  // Reverse execution & session refinement history state
  const [analyzing, setAnalyzing] = React.useState(false);
  const [refining, setRefining] = React.useState(false);
  const [activeRequestId, setActiveRequestId] = React.useState<string | null>(
    null
  );
  const [reverseProgress, setReverseProgress] =
    React.useState<ReverseProgressEvent | null>(null);
  const [reverseError, setReverseError] = React.useState<IpcError | null>(null);

  const [history, setHistory] = React.useState<RefinementHistoryEntry[]>([]);
  const [activeHistoryId, setActiveHistoryId] = React.useState<string | null>(
    null
  );
  const [saveDialogOpen, setSaveDialogOpen] = React.useState(false);
  const [savingToKnowledge, setSavingToKnowledge] = React.useState(false);
  const preloadedMediaRef = React.useRef<string | null>(null);

  const mediaKind: MediaKind = media?.mediaKind ?? "IMAGE";

  // Sync default style bias when settings finish loading
  const initializedStyleRef = React.useRef(false);
  React.useEffect(() => {
    if (!initializedStyleRef.current && settings.defaultStyleBias) {
      setStyleBias(settings.defaultStyleBias);
      initializedStyleRef.current = true;
    }
  }, [settings.defaultStyleBias]);

  // Auto-switch default Provider & Model based on IMAGE vs VIDEO routing settings
  React.useEffect(() => {
    if (mediaKind === "VIDEO") {
      setSelectedProviderId(settings.videoProviderId);
      setSelectedModel(settings.videoModel);
    } else {
      setSelectedProviderId(settings.imageProviderId);
      setSelectedModel(settings.imageModel);
    }
  }, [
    mediaKind,
    settings.imageProviderId,
    settings.imageModel,
    settings.videoProviderId,
    settings.videoModel,
  ]);

  const selectedProvider = React.useMemo(
    () => providers.find((p) => p.id === selectedProviderId) ?? null,
    [providers, selectedProviderId]
  );

  const activeResult = React.useMemo<ReverseResult | null>(() => {
    if (!activeHistoryId) return history[history.length - 1]?.result ?? null;
    return (
      history.find((entry) => entry.id === activeHistoryId)?.result ??
      history[history.length - 1]?.result ??
      null
    );
  }, [history, activeHistoryId]);

  // Listen to backend video preprocessing progress
  useTauriEvent(IPC_EVENTS.MEDIA_PROGRESS, (payload) => {
    setMediaProgress(payload);
    if (payload.stage === "completed" || payload.stage === "degraded") {
      setPreprocessing(false);
    }
  });

  // Listen to backend reverse analysis progress
  useTauriEvent(IPC_EVENTS.REVERSE_PROGRESS, (payload) => {
    if (activeRequestId && payload.requestId !== activeRequestId) {
      return;
    }
    setReverseProgress(payload);
  });

  const handleProviderChange = (providerId: string) => {
    setSelectedProviderId(providerId);
    const provider = providers.find((p) => p.id === providerId);
    if (provider) {
      setSelectedModel(provider.defaultModel);
    }
  };

  const triggerVideoPreprocess = React.useCallback(
    async (mediaInfo: MediaInfo) => {
      if (mediaInfo.mediaKind !== "VIDEO" || !ffmpegStatus.available) return;
      const reqId = generateRequestId("media");
      setPreprocessing(true);
      setMediaProgress({
        requestId: reqId,
        stage: "probing",
        progress: 10,
        message: "正在分析视频流并准备抽帧...",
        currentFrame: null,
        totalFrames: settings.videoKeyframeCount,
      });

      try {
        const res = await ipc.preprocessVideo({
          requestId: reqId,
          mediaPath: mediaInfo.relativePath,
          maxKeyframes: settings.videoKeyframeCount,
          generateContactSheet: true,
        });
        setVideoPreprocess(res);
        setMediaProgress(null);
      } catch (err) {
        setMediaProgress(null);
        toast({
          title: "视频预处理失败",
          description: formatIpcError(err),
          variant: "warning",
        });
      } finally {
        setPreprocessing(false);
      }
    },
    [ffmpegStatus.available, settings.videoKeyframeCount, toast]
  );

  const onMediaLoaded = React.useCallback(
    (imported: MediaInfo) => {
      setMedia(imported);
      setVideoPreprocess(null);
      setMediaProgress(null);
      setReverseError(null);
      toast({
        title: `已导入${imported.mediaKind === "VIDEO" ? "视频" : "图片"}素材`,
        description: imported.originalFilename,
        variant: "success",
      });
      if (imported.mediaKind === "VIDEO" && ffmpegStatus.available) {
        void triggerVideoPreprocess(imported);
      }
    },
    [ffmpegStatus.available, toast, triggerVideoPreprocess]
  );

  // Auto-load media passed from Knowledge Base "送去反推" via route state or ?mediaPath=
  React.useEffect(() => {
    const state = location.state as { preloadMediaPath?: string } | null;
    const searchParams = new URLSearchParams(location.search);
    const targetPath =
      state?.preloadMediaPath ?? searchParams.get("mediaPath") ?? null;
    if (!targetPath || preloadedMediaRef.current === targetPath) return;
    preloadedMediaRef.current = targetPath;

    let cancelled = false;
    setImporting(true);
    void ipc
      .inspectMedia(targetPath)
      .then((info) => {
        if (!cancelled) {
          onMediaLoaded(info);
        }
      })
      .catch((err) => {
        if (!cancelled) {
          toast({
            title: "载入知识库素材失败",
            description: formatIpcError(err),
            variant: "error",
          });
        }
      })
      .finally(() => {
        if (!cancelled) setImporting(false);
      });

    return () => {
      cancelled = true;
    };
  }, [location.state, location.search, onMediaLoaded, toast]);

  const handleImportPath = React.useCallback(
    async (sourcePath: string) => {
      setImporting(true);
      try {
        const imported = await ipc.importMediaFile({ sourcePath });
        onMediaLoaded(imported);
      } catch (err) {
        toast({
          title: "导入素材失败",
          description: formatIpcError(err),
          variant: "error",
        });
      } finally {
        setImporting(false);
      }
    },
    [onMediaLoaded, toast]
  );

  const handleImportClipboard = React.useCallback(async () => {
    setImporting(true);
    try {
      const imported = await ipc.importMediaFromClipboard();
      onMediaLoaded(imported);
    } catch (err) {
      toast({
        title: "读取剪贴板图片失败",
        description: formatIpcError(err),
        variant: "warning",
      });
    } finally {
      setImporting(false);
    }
  }, [onMediaLoaded, toast]);

  const handleClearMedia = () => {
    setMedia(null);
    setVideoPreprocess(null);
    setMediaProgress(null);
    setReverseError(null);
  };

  const pushNewHistoryEntry = React.useCallback(
    (result: ReverseResult, instruction: string, resetHistory: boolean) => {
      const entryId = generateRequestId("hist");
      setHistory((prev) => {
        const base = resetHistory ? [] : prev;
        const entry: RefinementHistoryEntry = {
          id: entryId,
          round: base.length + 1,
          instruction,
          createdAt: new Date().toISOString(),
          result,
        };
        return [...base, entry];
      });
      setActiveHistoryId(entryId);
    },
    []
  );

  const handleRunReverse = async () => {
    if (!media) {
      toast({ title: "请先导入图片或视频素材", variant: "warning" });
      return;
    }

    const requestId = generateRequestId("rev");
    setActiveRequestId(requestId);
    setAnalyzing(true);
    setReverseError(null);
    setReverseProgress({
      requestId,
      providerId: selectedProviderId,
      model: selectedModel,
      stage: "preparing",
      progress: 8,
      message: "正在准备反推请求与上下文...",
      partialText: null,
    });

    try {
      const result = await ipc.runReverseAnalysis({
        requestId,
        mediaPath: media.relativePath,
        mediaKind: media.mediaKind,
        styleBias,
        providerId: selectedProviderId,
        model: selectedModel || undefined,
        notes: notes.trim() || undefined,
        keyframePaths: videoPreprocess?.keyframes.map((k) => k.relativePath),
        contactSheetPath: videoPreprocess?.contactSheetRelativePath ?? undefined,
      });

      pushNewHistoryEntry(result, "初始反推", true);
      toast({
        title: "提示词反推完成",
        description: `已生成「${result.title}」`,
        variant: "success",
      });
    } catch (err) {
      const normalized = normalizeIpcError(err);
      if (normalized.code === "CANCELLED") {
        toast({ title: "已取消本次反推任务", variant: "default" });
      } else {
        setReverseError(normalized);
        toast({
          title: "反推失败",
          description: normalized.message,
          variant: "error",
        });
      }
    } finally {
      setAnalyzing(false);
      setActiveRequestId(null);
      setReverseProgress(null);
    }
  };

  const handleRefine = async (instruction: string) => {
    if (!activeResult) return;

    const requestId = generateRequestId("ref");
    setActiveRequestId(requestId);
    setRefining(true);
    setReverseError(null);
    setReverseProgress({
      requestId,
      providerId: selectedProviderId,
      model: selectedModel,
      stage: "calling_provider",
      progress: 25,
      message: `正在按要求精修提示词：「${instruction}」...`,
      partialText: null,
    });

    try {
      const refined = await ipc.refineReverseAnalysis({
        requestId,
        previousResult: activeResult,
        instruction,
        providerId:
          selectedProvider?.kind === "clipboard_bridge"
            ? activeResult.providerId
            : selectedProviderId,
        model: selectedModel || activeResult.modelUsed,
        styleBias,
      });

      pushNewHistoryEntry(refined, instruction, false);
      toast({
        title: "精修迭代版本已生成",
        description: instruction,
        variant: "success",
      });
    } catch (err) {
      const normalized = normalizeIpcError(err);
      if (normalized.code === "CANCELLED") {
        toast({ title: "已取消精修任务", variant: "default" });
      } else {
        setReverseError(normalized);
        toast({
          title: "精修失败",
          description: normalized.message,
          variant: "error",
        });
      }
    } finally {
      setRefining(false);
      setActiveRequestId(null);
      setReverseProgress(null);
    }
  };

  const handleCancelReverse = async () => {
    if (!activeRequestId) return;
    try {
      await ipc.cancelReverseAnalysis(activeRequestId);
    } catch {
      // Cancellation best-effort
    }
  };

  const handleSaveToKnowledge = async () => {
    if (!activeResult || savingToKnowledge) return;
    setSavingToKnowledge(true);
    try {
      const saved = await ipc.saveReverseToKnowledge({
        reverseResult: activeResult,
        status: "inbox",
      });
      toast({
        title: "已存入个人知识库",
        description: `条目「${saved.title}」已收入待整理灵感箱`,
        variant: "success",
      });
    } catch (err) {
      toast({
        title: "存入知识库失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setSavingToKnowledge(false);
    }
  };

  const isClipboardBridge = selectedProvider?.kind === "clipboard_bridge";
  const isBusy = analyzing || refining;
  const isMinimal = settings.uiMode === "minimal";
  const [showMinimalNotes, setShowMinimalNotes] = React.useState(false);

  return (
    <div className="space-y-6" data-testid="workbench-page">
      {/* Page Header */}
      <div className="flex flex-col gap-2 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <div className="flex items-center gap-2">
            <h1 className="text-xl font-semibold tracking-tight text-foreground">
              {isMinimal ? "提示词反推" : "提示词反推工作台"}
            </h1>
            <Badge variant="secondary" className="text-[11px]">
              {isMinimal ? "极简版" : "本地优先"}
            </Badge>
          </div>
          {!isMinimal && (
            <p className="mt-1 text-xs text-muted-foreground">
              导入图片或视频素材，自动拆解中英双语提示词、视觉标签与平台预设，并支持会话精修与版本化归档。
            </p>
          )}
        </div>
      </div>

      {/* Main Split Workspace */}
      <div className="grid grid-cols-1 items-start gap-6 xl:grid-cols-12">
        {/* Left Control Column */}
        <div className="space-y-4 xl:col-span-5">
          {/* Step 1: Media Import */}
          <Card>
            <CardHeader className="pb-3">
              <CardTitle className="text-sm">1. 导入视觉参考素材</CardTitle>
            </CardHeader>
            <CardContent>
              <MediaDropzone
                media={media}
                videoPreprocess={videoPreprocess}
                mediaProgress={mediaProgress}
                ffmpegStatus={ffmpegStatus}
                maxVideoSizeMb={settings.maxVideoSizeMb}
                maxVideoDurationSec={settings.maxVideoDurationSec}
                importing={importing}
                preprocessing={preprocessing}
                disabled={isBusy}
                onImportPath={handleImportPath}
                onImportClipboard={handleImportClipboard}
                onPreprocessVideo={
                  media ? () => triggerVideoPreprocess(media) : undefined
                }
                onClearMedia={handleClearMedia}
                onUnsupportedFile={(message) =>
                  toast({
                    title: "无法导入该文件",
                    description: message,
                    variant: "warning",
                  })
                }
              />
            </CardContent>
          </Card>

          {/* Step 2: Style & Provider/Model Configuration */}
          <Card>
            <CardHeader className="pb-3">
              <CardTitle className="text-sm">2. 风格偏向与反推引擎</CardTitle>
            </CardHeader>
            <CardContent className="space-y-4">
              <ProviderModelSelector
                mediaKind={mediaKind}
                providers={providers}
                selectedProviderId={selectedProviderId}
                selectedModel={selectedModel}
                styleBias={styleBias}
                enableExperimentalCliBridge={
                  settings.enableExperimentalCliBridge
                }
                disabled={isBusy}
                onProviderChange={handleProviderChange}
                onModelChange={setSelectedModel}
                onStyleBiasChange={setStyleBias}
              />

              {/* Additional Focus Notes (collapsed behind toggle in Minimal Mode) */}
              {!isMinimal || showMinimalNotes ? (
                <div className="space-y-1.5">
                  <Label htmlFor="reverse-notes-input" className="text-xs">
                    补充分析重点（可选）
                  </Label>
                  <Textarea
                    id="reverse-notes-input"
                    data-testid="reverse-notes-input"
                    value={notes}
                    onChange={(e) => setNotes(e.target.value)}
                    disabled={isBusy}
                    rows={2}
                    placeholder="例如：重点还原人物光影和 35mm 镜头压缩感，忽略背景水印..."
                    className="text-xs"
                  />
                </div>
              ) : (
                <button
                  type="button"
                  onClick={() => setShowMinimalNotes(true)}
                  className="text-[11px] text-muted-foreground underline-offset-4 hover:text-foreground hover:underline"
                >
                  + 添加补充分析重点（可选）
                </button>
              )}

              {/* Action Bar for non-clipboard providers */}
              {!isClipboardBridge && (
                <div className="space-y-3 pt-1">
                  <div className="flex items-center gap-2">
                    <Button
                      type="button"
                      disabled={!media || isBusy || importing}
                      onClick={() => void handleRunReverse()}
                      data-testid="start-reverse-btn"
                      className="h-10 flex-1 gap-2"
                    >
                      {analyzing ? (
                        <>
                          <Loader2 className="h-4 w-4 animate-spin" />
                          正在反推分析...
                        </>
                      ) : (
                        <>
                          <Play className="h-4 w-4" />
                          开始反推提示词
                        </>
                      )}
                    </Button>

                    {isBusy && (
                      <Button
                        type="button"
                        variant="destructive"
                        onClick={() => void handleCancelReverse()}
                        data-testid="cancel-reverse-btn"
                        className="h-10 shrink-0 gap-1.5 px-3.5"
                      >
                        <Square className="h-3.5 w-3.5" />
                        取消
                      </Button>
                    )}
                  </div>

                  {/* Reverse Real-Time Progress */}
                  {reverseProgress && (
                    <div
                      data-testid="reverse-progress-panel"
                      className="space-y-1.5 rounded-lg border border-border/80 bg-secondary/35 p-3"
                    >
                      <div className="flex items-center justify-between gap-2 text-xs">
                        <span className="flex items-center gap-1.5 font-medium text-foreground">
                          <Wand2 className="h-3.5 w-3.5 animate-pulse text-accent-foreground" />
                          {reverseProgress.message}
                        </span>
                        <span className="font-mono text-[11px] text-muted-foreground">
                          {Math.round(reverseProgress.progress)}%
                        </span>
                      </div>
                      <Progress value={reverseProgress.progress} />
                      {reverseProgress.partialText && (
                        <p className="line-clamp-2 font-mono text-[11px] text-muted-foreground">
                          {reverseProgress.partialText}
                        </p>
                      )}
                    </div>
                  )}
                </div>
              )}

              {/* Reverse Error Alert (with rawOutput preservation if available) */}
              {reverseError && (
                <Alert variant="destructive" data-testid="reverse-error-alert">
                  <AlertCircle />
                  <div className="min-w-0 flex-1 space-y-1.5">
                    <AlertTitle className="text-xs">
                      {reverseError.message}
                    </AlertTitle>
                    {reverseError.details && (
                      <AlertDescription className="font-mono text-[11px]">
                        {reverseError.details}
                      </AlertDescription>
                    )}
                    {reverseError.rawOutput && (
                      <div className="space-y-1 pt-1">
                        <div className="flex items-center justify-between">
                          <span className="text-[11px] font-medium">
                            模型原始返回（已脱敏）：
                          </span>
                          <CopyButton
                            text={reverseError.rawOutput}
                            label="复制原文"
                          />
                        </div>
                        <pre className="max-h-32 overflow-auto rounded border border-destructive/30 bg-background/80 p-2 font-mono text-[10px] text-foreground">
                          {reverseError.rawOutput}
                        </pre>
                      </div>
                    )}
                  </div>
                </Alert>
              )}
            </CardContent>
          </Card>

          {/* Clipboard Bridge Dedicated Workflow */}
          {isClipboardBridge && (
            <ClipboardBridgePanel
              media={media}
              contactSheetPath={videoPreprocess?.contactSheetRelativePath ?? null}
              styleBias={styleBias}
              notes={notes}
              providerId={selectedProviderId}
              onParsedResult={(parsed) => {
                setReverseError(null);
                pushNewHistoryEntry(parsed, "剪贴板桥接解析", true);
              }}
            />
          )}
        </div>

        {/* Right Result Column */}
        <div className="xl:col-span-7">
          <ReverseResultPanel
            result={activeResult}
            analyzing={analyzing}
            refining={refining}
            minimal={isMinimal}
            history={history}
            activeHistoryId={activeHistoryId}
            onSelectHistory={setActiveHistoryId}
            onRefine={handleRefine}
            canRefine={!isClipboardBridge}
            onSaveClick={() => setSaveDialogOpen(true)}
            onSaveToKnowledge={() => void handleSaveToKnowledge()}
            savingToKnowledge={savingToKnowledge}
            onClearResult={() => {
              setHistory([]);
              setActiveHistoryId(null);
              setReverseError(null);
            }}
          />
        </div>
      </div>

      {/* Save To Project Modal */}
      <SaveToProjectDialog
        open={saveDialogOpen}
        onOpenChange={setSaveDialogOpen}
        reverseResult={activeResult}
        defaultProjectId={settings.defaultProjectId}
        onSaved={(saved) => {
          toast({
            title: "已归档到项目库",
            description: `提示词「${saved.title}」当前最新版本 v${saved.versionCount}`,
            variant: "success",
          });
          navigate(`/prompts/${saved.id}`);
        }}
      />
    </div>
  );
}
