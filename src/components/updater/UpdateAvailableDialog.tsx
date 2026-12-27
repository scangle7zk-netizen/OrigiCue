import * as React from "react";
import {
  AlertCircle,
  ArrowRight,
  Calendar,
  CheckCircle2,
  Download,
  HardDriveDownload,
  Loader2,
  PackageCheck,
  RotateCw,
  ShieldCheck,
  Square,
} from "lucide-react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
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
import { Progress } from "@/components/ui/progress";
import { useTauriEvent } from "@/hooks/use-tauri-event";
import { useToast } from "@/hooks/use-toast";
import { formatIpcError, ipc, normalizeIpcError } from "@/lib/ipc";
import { formatDateTime, formatFileSize, generateRequestId } from "@/lib/utils";
import { useAppStore } from "@/stores/app-store";
import {
  IPC_EVENTS,
  type UpdateCheckResult,
  type UpdateProgressEvent,
  type UpdateReadyInfo,
} from "@/types";

export interface UpdateAvailableDialogProps {
  /** Optional overrides for standalone testing; defaults to AppStore state. */
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  result?: UpdateCheckResult | null;
}

type DialogPhase = "idle" | "downloading" | "ready" | "installing" | "error";

export function UpdateAvailableDialog({
  open: openProp,
  onOpenChange: onOpenChangeProp,
  result: resultProp,
}: UpdateAvailableDialogProps) {
  const {
    updateCheckResult,
    updateDialogOpen,
    setUpdateDialogOpen,
    skipUpdateVersion,
  } = useAppStore();
  const { toast } = useToast();

  const open = openProp ?? updateDialogOpen;
  const setOpen = onOpenChangeProp ?? setUpdateDialogOpen;
  const checkResult = resultProp !== undefined ? resultProp : updateCheckResult;

  const [phase, setPhase] = React.useState<DialogPhase>("idle");
  const [activeRequestId, setActiveRequestId] = React.useState<string | null>(
    null
  );
  const [progressEvent, setProgressEvent] =
    React.useState<UpdateProgressEvent | null>(null);
  const [readyInfo, setReadyInfo] = React.useState<UpdateReadyInfo | null>(
    null
  );
  const [errorMessage, setErrorMessage] = React.useState<string | null>(null);
  const [skipping, setSkipping] = React.useState(false);

  // Reset phase cleanly whenever a new check result is opened
  const resultKey = checkResult
    ? `${checkResult.source}:${checkResult.latestVersion ?? ""}:${checkResult.checkedAt}`
    : "";
  React.useEffect(() => {
    if (!open) return;
    setPhase("idle");
    setActiveRequestId(null);
    setProgressEvent(null);
    setReadyInfo(null);
    setErrorMessage(null);
  }, [open, resultKey]);

  useTauriEvent(
    IPC_EVENTS.UPDATE_PROGRESS,
    (payload) => {
      if (activeRequestId && payload.requestId !== activeRequestId) return;
      setProgressEvent(payload);
      if (payload.stage === "cancelled") {
        setPhase("idle");
        setActiveRequestId(null);
      } else if (payload.stage === "failed") {
        setPhase("error");
        setErrorMessage(payload.message || "更新下载或验签失败。");
        setActiveRequestId(null);
      }
    },
    open && (phase === "downloading" || phase === "installing")
  );

  const handleStartDownload = async () => {
    if (!checkResult?.available) return;
    const requestId = generateRequestId("upd");
    setActiveRequestId(requestId);
    setPhase("downloading");
    setErrorMessage(null);
    setProgressEvent({
      requestId,
      stage: checkResult.source === "offline_zip" ? "verifying" : "downloading",
      progress: 5,
      downloadedBytes: 0,
      totalBytes: checkResult.downloadSizeBytes,
      message:
        checkResult.source === "offline_zip"
          ? "正在校验离线更新包 Ed25519 数字签名..."
          : "正在下载更新包并进行签名校验...",
    });

    try {
      const ready = await ipc.downloadUpdate(requestId);
      setReadyInfo(ready);
      setPhase("ready");
      setActiveRequestId(null);
      setProgressEvent(null);
    } catch (err) {
      const normalized = normalizeIpcError(err);
      setActiveRequestId(null);
      if (normalized.code === "CANCELLED") {
        setPhase("idle");
        setProgressEvent(null);
        toast({ title: "已取消更新下载", variant: "default" });
      } else {
        setPhase("error");
        setErrorMessage(normalized.message || formatIpcError(err));
      }
    }
  };

  const handleCancelDownload = async () => {
    if (!activeRequestId) return;
    try {
      await ipc.cancelUpdateDownload(activeRequestId);
    } catch {
      // Best-effort cancellation
    }
  };

  const handleInstallNow = async () => {
    setPhase("installing");
    setErrorMessage(null);
    try {
      await ipc.installDownloadedUpdate();
      toast({
        title: "正在重启应用以完成升级...",
        variant: "success",
      });
    } catch (err) {
      setPhase("error");
      setErrorMessage(formatIpcError(err));
    }
  };

  const handleSkipVersion = async () => {
    const targetVersion = checkResult?.latestVersion;
    if (!targetVersion) {
      setOpen(false);
      return;
    }
    setSkipping(true);
    try {
      await skipUpdateVersion(targetVersion);
      toast({
        title: `已跳过版本 v${targetVersion}`,
        description: "后续可在「系统设置 → 应用更新」中重新检查或清除跳过。",
        variant: "default",
      });
      setOpen(false);
    } catch (err) {
      toast({
        title: "跳过版本失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setSkipping(false);
    }
  };

  const isBusy = phase === "downloading" || phase === "installing";

  if (!checkResult) {
    return null;
  }

  const isOffline = checkResult.source === "offline_zip";
  const versionDisplay = checkResult.latestVersion ?? readyInfo?.version ?? "";
  const downloadedBytes = progressEvent?.downloadedBytes ?? 0;
  const totalBytes =
    progressEvent?.totalBytes ?? checkResult.downloadSizeBytes ?? null;

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!isBusy) setOpen(next);
      }}
    >
      <DialogContent
        data-testid="update-available-dialog"
        className="max-w-lg"
      >
        <DialogHeader>
          <div className="flex flex-wrap items-center gap-2">
            <DialogTitle className="flex items-center gap-2">
              {phase === "ready" ? (
                <PackageCheck className="h-4 w-4 text-emerald-600 dark:text-emerald-400" />
              ) : (
                <HardDriveDownload className="h-4 w-4 text-accent-foreground" />
              )}
              {phase === "ready"
                ? "更新包已就绪，可重启安装"
                : isOffline
                  ? "离线更新包已就绪"
                  : "发现 OrigiCue 溯词新版本"}
            </DialogTitle>
            <Badge
              variant={isOffline ? "accent" : "secondary"}
              data-testid="update-source-badge"
              className="text-[10px]"
            >
              {isOffline ? "离线更新包" : "在线更新"}
            </Badge>
          </div>

          <DialogDescription asChild>
            <div className="flex flex-wrap items-center gap-2 pt-1 text-xs text-muted-foreground">
              <span
                data-testid="update-version-transition"
                className="inline-flex items-center gap-1.5 font-mono font-medium text-foreground"
              >
                <span>v{checkResult.currentVersion}</span>
                <ArrowRight className="h-3 w-3 text-muted-foreground" />
                <span className="text-accent-foreground">v{versionDisplay}</span>
              </span>
              {checkResult.pubDate && (
                <span className="inline-flex items-center gap-1">
                  ·
                  <Calendar className="h-3 w-3" />
                  {formatDateTime(checkResult.pubDate)}
                </span>
              )}
              {checkResult.downloadSizeBytes !== null &&
                checkResult.downloadSizeBytes > 0 && (
                  <span className="font-mono">
                    · {formatFileSize(checkResult.downloadSizeBytes)}
                  </span>
                )}
            </div>
          </DialogDescription>
        </DialogHeader>

        <div className="space-y-4">
          {/* Release Notes */}
          <div className="space-y-1.5">
            <div className="flex items-center justify-between text-xs font-medium text-foreground">
              <span>更新说明</span>
              <span className="inline-flex items-center gap-1 text-[11px] font-normal text-muted-foreground">
                <ShieldCheck className="h-3.5 w-3.5 text-emerald-600 dark:text-emerald-400" />
                Ed25519 数字签名保护
              </span>
            </div>
            <div
              data-testid="update-release-notes"
              className="max-h-44 overflow-y-auto rounded-lg border border-border/80 bg-secondary/30 p-3 text-xs leading-relaxed text-foreground whitespace-pre-wrap"
            >
              {checkResult.notes?.trim() ||
                checkResult.message ||
                "本次更新包含功能改进与稳定性优化。"}
            </div>
          </div>

          {/* Downloading / Verifying Progress */}
          {phase === "downloading" && progressEvent && (
            <div
              data-testid="update-download-progress"
              className="space-y-2 rounded-lg border border-border/80 bg-secondary/35 p-3"
            >
              <div className="flex items-center justify-between gap-2 text-xs">
                <span className="flex items-center gap-1.5 font-medium text-foreground">
                  <Loader2 className="h-3.5 w-3.5 animate-spin text-accent-foreground" />
                  {progressEvent.message}
                </span>
                <span className="shrink-0 font-mono text-[11px] text-muted-foreground">
                  {Math.round(progressEvent.progress)}%
                </span>
              </div>
              <Progress value={progressEvent.progress} />
              <div className="flex items-center justify-between font-mono text-[11px] text-muted-foreground">
                <span>
                  {totalBytes && totalBytes > 0
                    ? `${formatFileSize(downloadedBytes)} / ${formatFileSize(totalBytes)}`
                    : downloadedBytes > 0
                      ? `已下载 ${formatFileSize(downloadedBytes)}`
                      : "正在建立安全连接..."}
                </span>
                <span>
                  {progressEvent.stage === "verifying"
                    ? "校验签名中"
                    : "下载中"}
                </span>
              </div>
            </div>
          )}

          {/* Ready to Install Banner */}
          {(phase === "ready" || phase === "installing") && (
            <Alert variant="success" data-testid="update-ready-alert">
              <CheckCircle2 />
              <div className="space-y-1">
                <AlertTitle className="text-xs">
                  更新包已下载并通过 Ed25519 签名校验
                </AlertTitle>
                <AlertDescription className="text-[11px] leading-relaxed">
                  即将重启应用完成升级（您的本地数据库、媒体资产与 Windows
                  凭据管理器中的 API Key 将 100% 保留）。
                  {readyInfo && readyInfo.downloadedBytes > 0 && (
                    <span className="ml-1 font-mono">
                      （已校验 {formatFileSize(readyInfo.downloadedBytes)}）
                    </span>
                  )}
                </AlertDescription>
              </div>
            </Alert>
          )}

          {/* Error Banner */}
          {phase === "error" && errorMessage && (
            <Alert variant="destructive" data-testid="update-error-alert">
              <AlertCircle />
              <div className="space-y-0.5">
                <AlertTitle className="text-xs">更新失败</AlertTitle>
                <AlertDescription className="text-[11px] leading-relaxed">
                  {errorMessage}
                </AlertDescription>
              </div>
            </Alert>
          )}
        </div>

        <DialogFooter className="gap-2 sm:justify-between">
          {/* Left secondary action */}
          <div>
            {phase === "idle" && checkResult.latestVersion && !isOffline && (
              <Button
                type="button"
                variant="ghost"
                size="sm"
                disabled={skipping}
                onClick={() => void handleSkipVersion()}
                data-testid="update-skip-btn"
                className="text-xs text-muted-foreground hover:text-foreground"
              >
                {skipping ? "处理中..." : "跳过此版本"}
              </Button>
            )}
          </div>

          {/* Right primary actions */}
          <div className="flex flex-wrap items-center justify-end gap-2">
            {phase === "downloading" ? (
              <Button
                type="button"
                variant="destructive"
                size="sm"
                onClick={() => void handleCancelDownload()}
                data-testid="update-cancel-btn"
                className="gap-1.5 text-xs"
              >
                <Square className="h-3.5 w-3.5" />
                取消下载
              </Button>
            ) : phase === "ready" || phase === "installing" ? (
              <>
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  disabled={phase === "installing"}
                  onClick={() => setOpen(false)}
                  data-testid="update-later-btn"
                  className="text-xs"
                >
                  稍后重启
                </Button>
                <Button
                  type="button"
                  size="sm"
                  disabled={phase === "installing"}
                  onClick={() => void handleInstallNow()}
                  data-testid="update-install-btn"
                  className="gap-1.5 text-xs"
                >
                  {phase === "installing" ? (
                    <>
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                      正在重启安装...
                    </>
                  ) : (
                    <>
                      <RotateCw className="h-3.5 w-3.5" />
                      立即重启并更新
                    </>
                  )}
                </Button>
              </>
            ) : phase === "error" ? (
              <>
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  onClick={() => setOpen(false)}
                  data-testid="update-later-btn"
                  className="text-xs"
                >
                  关闭
                </Button>
                <Button
                  type="button"
                  size="sm"
                  onClick={() => void handleStartDownload()}
                  data-testid="update-download-btn"
                  className="gap-1.5 text-xs"
                >
                  <Download className="h-3.5 w-3.5" />
                  重试更新
                </Button>
              </>
            ) : (
              <>
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  onClick={() => setOpen(false)}
                  data-testid="update-later-btn"
                  className="text-xs"
                >
                  稍后提醒
                </Button>
                <Button
                  type="button"
                  size="sm"
                  onClick={() => void handleStartDownload()}
                  data-testid="update-download-btn"
                  className="gap-1.5 text-xs"
                >
                  <Download className="h-3.5 w-3.5" />
                  立即下载并更新
                </Button>
              </>
            )}
          </div>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
