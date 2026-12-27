import * as React from "react";
import {
  AlertCircle,
  CheckCircle2,
  ClipboardCheck,
  ClipboardCopy,
  ClipboardList,
  FolderOpen,
  Loader2,
  Radio,
  Sparkles,
} from "lucide-react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { CopyButton } from "@/components/ui/copy-button";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { Textarea } from "@/components/ui/textarea";
import { useTauriEvent } from "@/hooks/use-tauri-event";
import { useToast } from "@/hooks/use-toast";
import { readTextFromClipboard } from "@/lib/clipboard";
import { formatIpcError, ipc, normalizeIpcError } from "@/lib/ipc";
import {
  IPC_EVENTS,
  type ClipboardBridgePackage,
  type MediaInfo,
  type ReverseResult,
  type StyleBias,
} from "@/types";

export interface ClipboardBridgePanelProps {
  media: MediaInfo | null;
  contactSheetPath: string | null;
  styleBias: StyleBias;
  notes: string;
  providerId: string;
  onParsedResult: (result: ReverseResult) => void;
}

export function ClipboardBridgePanel({
  media,
  contactSheetPath,
  styleBias,
  notes,
  providerId,
  onParsedResult,
}: ClipboardBridgePanelProps) {
  const { toast } = useToast();

  const [preparing, setPreparing] = React.useState(false);
  const [bridgePkg, setBridgePkg] =
    React.useState<ClipboardBridgePackage | null>(null);

  const [monitoring, setMonitoring] = React.useState(false);
  const [detectedCandidate, setDetectedCandidate] = React.useState<string | null>(
    null
  );
  const lastPreviewRef = React.useRef<string>("");

  const [rawText, setRawText] = React.useState("");
  const [parsing, setParsing] = React.useState(false);
  const [parseError, setParseError] = React.useState<{
    message: string;
    details: string | null;
  } | null>(null);

  // Listen to backend clipboard-detected event when monitoring is enabled
  useTauriEvent(
    IPC_EVENTS.CLIPBOARD_DETECTED,
    (payload) => {
      if (!monitoring) return;
      if (payload.hasJsonCandidate) {
        const preview = payload.previewText ?? "JSON 内容";
        if (preview !== lastPreviewRef.current) {
          lastPreviewRef.current = preview;
          setDetectedCandidate(preview);
        }
      }
    },
    monitoring
  );

  // Poll check_clipboard_media while monitor switch is ON
  React.useEffect(() => {
    if (!monitoring) {
      setDetectedCandidate(null);
      return;
    }

    let cancelled = false;
    const poll = async () => {
      try {
        const info = await ipc.checkClipboardMedia();
        if (cancelled) return;
        if (info.hasJsonCandidate && info.textPreview) {
          if (info.textPreview !== lastPreviewRef.current) {
            lastPreviewRef.current = info.textPreview;
            setDetectedCandidate(info.textPreview);
          }
        }
      } catch {
        // Ignore transient clipboard lock errors during background polling
      }
    };

    void poll();
    const timer = window.setInterval(() => {
      void poll();
    }, 2500);

    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [monitoring]);

  const handlePreparePackage = async () => {
    if (!media) {
      toast({
        title: "请先导入参考图片或视频",
        variant: "warning",
      });
      return;
    }

    setPreparing(true);
    try {
      const targetMediaPath =
        media.mediaKind === "VIDEO" && contactSheetPath
          ? contactSheetPath
          : media.relativePath;

      const pkg = await ipc.prepareClipboardBridgePackage({
        mediaPath: media.relativePath,
        mediaKind: media.mediaKind,
        styleBias,
        notes: notes.trim() || undefined,
        contactSheetPath: contactSheetPath ?? undefined,
        copyToClipboard: true,
      });
      setBridgePkg(pkg);

      // Highlight the exact image or video contact sheet in Windows Explorer
      void ipc.revealMediaInExplorer(targetMediaPath).catch(() => {
        const fallbackDir = targetMediaPath.startsWith("cache/")
          ? "cache"
          : "media";
        return ipc.openDataDir(fallbackDir).catch(() => {});
      });

      toast({
        title: "反推指令已复制到剪贴板",
        description: "已在资源管理器中定位原图/拼图，请上传素材并粘贴指令。",
        variant: "success",
      });
    } catch (err) {
      toast({
        title: "准备剪贴板桥接包失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setPreparing(false);
    }
  };

  const handleParse = async (textOverride?: string) => {
    if (!media) {
      toast({
        title: "请先导入参考素材",
        variant: "warning",
      });
      return;
    }

    const textToParse = (textOverride ?? rawText).trim();
    if (!textToParse) {
      setParseError({
        message: "请先粘贴外部 AI 返回的 JSON 或结构化文本，再点击解析。",
        details: null,
      });
      return;
    }

    setParsing(true);
    setParseError(null);
    try {
      const result = await ipc.parseClipboardBridgeResponse({
        rawText: textToParse,
        mediaPath: media.relativePath,
        mediaKind: media.mediaKind,
        styleBias,
        providerId,
      });
      onParsedResult(result);
      setDetectedCandidate(null);
      toast({
        title: "回复解析成功",
        description: `已生成结构化反推结果「${result.title}」`,
        variant: "success",
      });
    } catch (err) {
      const normalized = normalizeIpcError(err);
      // Preserve rawText (or restored backend rawOutput if empty) for editing & retrying
      if (!rawText.trim() && normalized.rawOutput) {
        setRawText(normalized.rawOutput);
      }
      setParseError({
        message: normalized.message,
        details: normalized.details,
      });
      toast({
        title: "解析失败（已保留原文）",
        description: normalized.message,
        variant: "error",
      });
    } finally {
      setParsing(false);
    }
  };

  const handleImportFromClipboard = async () => {
    const clipText = await readTextFromClipboard();
    if (!clipText.trim()) {
      toast({
        title: "剪贴板中没有可读取的文本",
        variant: "warning",
      });
      return;
    }
    setRawText(clipText);
    setDetectedCandidate(null);
    await handleParse(clipText);
  };

  return (
    <Card
      data-testid="clipboard-bridge-panel"
      className="border-accent-foreground/25 bg-accent/15"
    >
      <CardHeader className="pb-3">
        <div className="flex items-center justify-between gap-2">
          <CardTitle className="flex items-center gap-2 text-sm">
            <ClipboardList className="h-4 w-4 text-accent-foreground" />
            剪贴板人工桥接工作流
          </CardTitle>
          <Badge variant="accent" className="text-[10px]">
            合规零 Key
          </Badge>
        </div>
        <CardDescription className="text-xs">
          复制标准反推指令并上传素材到任意外部 AI 工具，再将返回的 JSON
          回复粘贴回此处自动解析。
        </CardDescription>
      </CardHeader>

      <CardContent className="space-y-4">
        {/* Step 1: Copy instruction & locate file */}
        <div className="space-y-2">
          <div className="flex flex-wrap items-center gap-2">
            <Button
              type="button"
              size="sm"
              disabled={!media || preparing}
              onClick={() => void handlePreparePackage()}
              data-testid="clipboard-prepare-btn"
              className="gap-1.5 text-xs"
            >
              {preparing ? (
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <ClipboardCopy className="h-3.5 w-3.5" />
              )}
              一键复制反推指令并定位原图/拼图
            </Button>

            {bridgePkg && media && (
              <Button
                type="button"
                size="sm"
                variant="outline"
                onClick={() =>
                  void ipc.revealMediaInExplorer(
                    media.mediaKind === "VIDEO" && contactSheetPath
                      ? contactSheetPath
                      : media.relativePath
                  )
                }
                className="gap-1.5 text-xs"
              >
                <FolderOpen className="h-3.5 w-3.5" />
                再次定位原图/拼图
              </Button>
            )}
          </div>

          {bridgePkg && (
            <div className="space-y-2 rounded-lg border border-border/80 bg-card p-3 text-xs">
              <div className="flex items-center justify-between gap-2">
                <span className="flex items-center gap-1.5 font-medium text-emerald-700 dark:text-emerald-300">
                  <CheckCircle2 className="h-3.5 w-3.5" />
                  指令包已就绪
                </span>
                <CopyButton
                  text={bridgePkg.promptText}
                  label="重新复制指令"
                />
              </div>
              <p className="text-[11px] text-muted-foreground">
                {bridgePkg.instructions}
              </p>
              <div className="flex items-center justify-between gap-2 rounded bg-secondary/50 px-2 py-1 font-mono text-[11px]">
                <span className="truncate" title={bridgePkg.mediaAbsolutePath}>
                  {bridgePkg.mediaAbsolutePath}
                </span>
                <CopyButton text={bridgePkg.mediaAbsolutePath} label="复制路径" />
              </div>
            </div>
          )}
        </div>

        {/* Step 2: Clipboard JSON Monitor Toggle */}
        <div className="flex items-center justify-between gap-3 rounded-lg border border-border/80 bg-card/80 px-3 py-2.5">
          <div className="min-w-0 space-y-0.5">
            <Label
              htmlFor="clipboard-monitor-switch"
              className="flex items-center gap-1.5 text-xs font-medium"
            >
              <Radio
                className={
                  monitoring
                    ? "h-3.5 w-3.5 animate-pulse text-emerald-600 dark:text-emerald-400"
                    : "h-3.5 w-3.5 text-muted-foreground"
                }
              />
              剪贴板 JSON 自动监听
            </Label>
            <p className="text-[11px] text-muted-foreground">
              开启后将自动检测剪贴板中的反推 JSON 回复并提示一键导入。
            </p>
          </div>
          <Switch
            id="clipboard-monitor-switch"
            data-testid="clipboard-monitor-switch"
            checked={monitoring}
            onCheckedChange={setMonitoring}
          />
        </div>

        {detectedCandidate && (
          <Alert variant="success" data-testid="clipboard-json-detected-alert">
            <Sparkles />
            <div className="min-w-0 flex-1 space-y-1.5">
              <AlertTitle className="text-xs">
                检测到剪贴板包含可解析的反推 JSON
              </AlertTitle>
              <AlertDescription className="space-y-2">
                <p className="line-clamp-2 font-mono text-[11px]">
                  {detectedCandidate}
                </p>
                <div className="flex items-center gap-2">
                  <Button
                    type="button"
                    size="sm"
                    onClick={() => void handleImportFromClipboard()}
                    disabled={parsing}
                    data-testid="clipboard-auto-import-btn"
                    className="h-7 gap-1 text-xs"
                  >
                    <ClipboardCheck className="h-3.5 w-3.5" />
                    一键导入并解析
                  </Button>
                  <Button
                    type="button"
                    size="sm"
                    variant="ghost"
                    onClick={() => setDetectedCandidate(null)}
                    className="h-7 text-xs"
                  >
                    忽略
                  </Button>
                </div>
              </AlertDescription>
            </div>
          </Alert>
        )}

        {/* Step 3: Manual Paste & Parse */}
        <div className="space-y-2">
          <div className="flex items-center justify-between gap-2">
            <Label htmlFor="clipboard-response-textarea" className="text-xs">
              粘贴回复并解析
            </Label>
            <Button
              type="button"
              variant="ghost"
              size="sm"
              disabled={!media || parsing}
              onClick={() => void handleImportFromClipboard()}
              className="h-7 gap-1 px-2 text-xs text-muted-foreground hover:text-foreground"
            >
              <ClipboardCheck className="h-3.5 w-3.5" />
              从剪贴板读取并解析
            </Button>
          </div>

          <Textarea
            id="clipboard-response-textarea"
            data-testid="clipboard-response-textarea"
            value={rawText}
            onChange={(e) => setRawText(e.target.value)}
            placeholder='粘贴外部 AI 返回的 JSON（支持 ```json ... ``` 代码块）或结构化文本...'
            rows={5}
            className="font-mono text-xs"
          />

          {parseError && (
            <Alert variant="destructive" data-testid="clipboard-parse-error">
              <AlertCircle />
              <div className="min-w-0 flex-1 space-y-1">
                <AlertTitle className="text-xs">
                  解析失败（已完整保留上方原文供修改重试）
                </AlertTitle>
                <AlertDescription className="text-[11px]">
                  <p>{parseError.message}</p>
                  {parseError.details && (
                    <p className="mt-1 font-mono opacity-80">
                      {parseError.details}
                    </p>
                  )}
                </AlertDescription>
              </div>
            </Alert>
          )}

          <div className="flex items-center justify-end gap-2">
            {rawText && (
              <Button
                type="button"
                variant="ghost"
                size="sm"
                onClick={() => {
                  setRawText("");
                  setParseError(null);
                }}
                className="text-xs"
              >
                清空文本
              </Button>
            )}
            <Button
              type="button"
              size="sm"
              disabled={!media || parsing || !rawText.trim()}
              onClick={() => void handleParse()}
              data-testid="clipboard-parse-btn"
              className="gap-1.5 text-xs"
            >
              {parsing ? (
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <Sparkles className="h-3.5 w-3.5" />
              )}
              解析回复
            </Button>
          </div>
        </div>
      </CardContent>
    </Card>
  );
}
