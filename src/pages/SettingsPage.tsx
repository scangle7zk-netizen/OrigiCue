import * as React from "react";
import {
  AlertTriangle,
  CheckCircle2,
  Cpu,
  Film,
  FolderOpen,
  HardDriveDownload,
  KeyRound,
  Keyboard,
  Loader2,
  Maximize2,
  Minimize2,
  Monitor,
  Moon,
  PackageOpen,
  Pencil,
  PlugZap,
  Plus,
  RefreshCw,
  RotateCcw,
  Save,
  ShieldAlert,
  ShieldCheck,
  Sliders,
  Sun,
  Trash2,
  XCircle,
} from "lucide-react";
import { ProviderEditorDialog } from "@/components/settings/ProviderEditorDialog";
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
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { useToast } from "@/hooks/use-toast";
import {
  formatIpcError,
  ipc,
  pickFfmpegExecutablePath,
  pickUpdatePackageZipPath,
} from "@/lib/ipc";
import { getProviderCapabilityBadges } from "@/lib/models";
import { cn, formatDateTime } from "@/lib/utils";
import { useAppStore } from "@/stores/app-store";
import {
  DEFAULT_GLOBAL_SHORTCUT,
  DEFAULT_UPDATE_ENDPOINT,
  MAX_VIDEO_DURATION_SEC,
  MAX_VIDEO_SIZE_MB,
  PROVIDER_KIND_LABELS,
  STYLE_BIASES,
  type ProviderConfig,
  type ProviderTestResult,
  type StyleBias,
  type ThemeMode,
  type UiMode,
} from "@/types";

export function SettingsPage() {
  const {
    appInfo,
    settings,
    providers,
    ffmpegStatus,
    updateCheckResult,
    setUpdateDialogOpen,
    checkingUpdate,
    updateError,
    checkForUpdates,
    prepareOfflineUpdate,
    skipUpdateVersion,
    refreshProviders,
    refreshFfmpeg,
    updateSettings,
    setThemeLocal,
    setUiModeLocal,
  } = useAppStore();
  const { toast } = useToast();

  // Provider management states
  const [editorOpen, setEditorOpen] = React.useState(false);
  const [editingProvider, setEditingProvider] =
    React.useState<ProviderConfig | null>(null);
  const [apiKeyDrafts, setApiKeyDrafts] = React.useState<Record<string, string>>(
    {}
  );
  const [savingKeyId, setSavingKeyId] = React.useState<string | null>(null);
  const [testingId, setTestingId] = React.useState<string | null>(null);
  const [testResults, setTestResults] = React.useState<
    Record<string, ProviderTestResult>
  >({});
  const [fetchingModelsId, setFetchingModelsId] = React.useState<string | null>(
    null
  );

  // Routing & media settings draft
  const [imageProviderId, setImageProviderId] = React.useState(
    settings.imageProviderId
  );
  const [imageModel, setImageModel] = React.useState(settings.imageModel);
  const [videoProviderId, setVideoProviderId] = React.useState(
    settings.videoProviderId
  );
  const [videoModel, setVideoModel] = React.useState(settings.videoModel);
  const [organizeProviderId, setOrganizeProviderId] = React.useState(
    settings.defaultOrganizeProviderId
  );
  const [organizeModel, setOrganizeModel] = React.useState(
    settings.defaultOrganizeModel
  );
  const [defaultStyleBias, setDefaultStyleBias] = React.useState<StyleBias>(
    settings.defaultStyleBias
  );
  const [maxVideoSizeMb, setMaxVideoSizeMb] = React.useState(
    String(settings.maxVideoSizeMb)
  );
  const [maxVideoDurationSec, setMaxVideoDurationSec] = React.useState(
    String(settings.maxVideoDurationSec)
  );
  const [videoKeyframeCount, setVideoKeyframeCount] = React.useState(
    String(settings.videoKeyframeCount)
  );
  const [ffmpegCustomPath, setFfmpegCustomPath] = React.useState(
    settings.ffmpegCustomPath ?? ""
  );
  const [savingMediaSettings, setSavingMediaSettings] = React.useState(false);
  const [probingFfmpeg, setProbingFfmpeg] = React.useState(false);

  // Desktop & experimental settings draft
  const [globalShortcut, setGlobalShortcut] = React.useState(
    settings.globalShortcut
  );
  const [savingDesktop, setSavingDesktop] = React.useState(false);
  const [cliConfirmOpen, setCliConfirmOpen] = React.useState(false);

  // In-app updater settings draft
  const [updateEndpointDraft, setUpdateEndpointDraft] = React.useState(
    settings.updateEndpointUrl ?? ""
  );
  const [savingUpdateEndpoint, setSavingUpdateEndpoint] = React.useState(false);
  const [endpointValidationError, setEndpointValidationError] = React.useState<
    string | null
  >(null);
  const [clearingSkipped, setClearingSkipped] = React.useState(false);

  React.useEffect(() => {
    setImageProviderId(settings.imageProviderId);
    setImageModel(settings.imageModel);
    setVideoProviderId(settings.videoProviderId);
    setVideoModel(settings.videoModel);
    setOrganizeProviderId(settings.defaultOrganizeProviderId);
    setOrganizeModel(settings.defaultOrganizeModel);
    setDefaultStyleBias(settings.defaultStyleBias);
    setMaxVideoSizeMb(String(settings.maxVideoSizeMb));
    setMaxVideoDurationSec(String(settings.maxVideoDurationSec));
    setVideoKeyframeCount(String(settings.videoKeyframeCount));
    setFfmpegCustomPath(settings.ffmpegCustomPath ?? "");
    setGlobalShortcut(settings.globalShortcut);
    setUpdateEndpointDraft(settings.updateEndpointUrl ?? "");
  }, [settings]);

  const handleSaveApiKey = async (providerId: string) => {
    const rawKey = (apiKeyDrafts[providerId] ?? "").trim();
    if (!rawKey) {
      toast({ title: "请先输入 API Key", variant: "warning" });
      return;
    }

    setSavingKeyId(providerId);
    try {
      await ipc.setProviderApiKey(providerId, rawKey);
      // Immediately wipe transient input from memory after saving to OS keyring
      setApiKeyDrafts((prev) => ({ ...prev, [providerId]: "" }));
      await refreshProviders();
      toast({
        title: "API Key 已安全写入 Windows 凭据管理器",
        variant: "success",
      });
    } catch (err) {
      toast({
        title: "保存 API Key 失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setSavingKeyId(null);
    }
  };

  const handleClearApiKey = async (providerId: string) => {
    setSavingKeyId(providerId);
    try {
      await ipc.clearProviderApiKey(providerId);
      setApiKeyDrafts((prev) => ({ ...prev, [providerId]: "" }));
      await refreshProviders();
      toast({
        title: "已清除该 Provider 的 API Key",
        variant: "default",
      });
    } catch (err) {
      toast({
        title: "清除 API Key 失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setSavingKeyId(null);
    }
  };

  const handleTestProvider = async (provider: ProviderConfig) => {
    setTestingId(provider.id);
    try {
      const res = await ipc.testProviderConnection(
        provider.id,
        provider.defaultModel
      );
      setTestResults((prev) => ({ ...prev, [provider.id]: res }));
      toast({
        title: res.ok ? `连接测试成功（${res.latencyMs}ms）` : "连接测试失败",
        description: res.message,
        variant: res.ok ? "success" : "error",
      });
    } catch (err) {
      const message = formatIpcError(err);
      setTestResults((prev) => ({
        ...prev,
        [provider.id]: {
          providerId: provider.id,
          providerKind: provider.kind,
          model: provider.defaultModel,
          ok: false,
          latencyMs: 0,
          message,
          details: null,
        },
      }));
      toast({
        title: "连接测试失败",
        description: message,
        variant: "error",
      });
    } finally {
      setTestingId(null);
    }
  };

  const handleFetchModels = async (provider: ProviderConfig) => {
    setFetchingModelsId(provider.id);
    try {
      const res = await ipc.listProviderModels(provider.id);
      if (res.models.length > 0) {
        await ipc.upsertProvider({
          id: provider.id,
          name: provider.name,
          kind: provider.kind,
          enabled: provider.enabled,
          baseUrl: provider.baseUrl,
          defaultModel: provider.defaultModel || res.models[0] || "",
          availableModels: res.models,
          timeoutSec: provider.timeoutSec,
          cliCommand: provider.cliCommand,
          cliArgsTemplate: provider.cliArgsTemplate,
          extraHeaders: provider.extraHeaders,
        });
        await refreshProviders();
      }
      toast({
        title: `已拉取 ${res.models.length} 个模型`,
        description:
          res.notice ??
          (res.fromRemote ? "已从远端 /models 接口更新候选模型列表。" : "已加载预置模型列表。"),
        variant: "success",
      });
    } catch (err) {
      toast({
        title: "拉取模型列表失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setFetchingModelsId(null);
    }
  };

  const handleToggleProviderEnabled = async (
    provider: ProviderConfig,
    enabled: boolean
  ) => {
    try {
      await ipc.upsertProvider({
        id: provider.id,
        name: provider.name,
        kind: provider.kind,
        enabled,
        baseUrl: provider.baseUrl,
        defaultModel: provider.defaultModel,
        availableModels: provider.availableModels,
        timeoutSec: provider.timeoutSec,
        cliCommand: provider.cliCommand,
        cliArgsTemplate: provider.cliArgsTemplate,
        extraHeaders: provider.extraHeaders,
      });
      await refreshProviders();
    } catch (err) {
      toast({
        title: "更新启用状态失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleDeleteProvider = async (provider: ProviderConfig) => {
    if (provider.builtin) return;
    try {
      await ipc.deleteProvider(provider.id);
      await refreshProviders();
      toast({
        title: `已删除自定义 Provider「${provider.name}」`,
        variant: "success",
      });
    } catch (err) {
      toast({
        title: "删除 Provider 失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleSaveRoutingAndMedia = async (e: React.FormEvent) => {
    e.preventDefault();
    setSavingMediaSettings(true);
    try {
      const clampedSize = Math.max(
        5,
        Math.min(MAX_VIDEO_SIZE_MB, Number(maxVideoSizeMb) || MAX_VIDEO_SIZE_MB)
      );
      const clampedDuration = Math.max(
        5,
        Math.min(
          MAX_VIDEO_DURATION_SEC,
          Number(maxVideoDurationSec) || MAX_VIDEO_DURATION_SEC
        )
      );
      const clampedKeyframes = Math.max(
        1,
        Math.min(12, Number(videoKeyframeCount) || 6)
      );

      await updateSettings({
        imageProviderId,
        imageModel: imageModel.trim(),
        videoProviderId,
        videoModel: videoModel.trim(),
        defaultOrganizeProviderId: organizeProviderId,
        defaultOrganizeModel: organizeModel.trim(),
        defaultStyleBias,
        maxVideoSizeMb: clampedSize,
        maxVideoDurationSec: clampedDuration,
        videoKeyframeCount: clampedKeyframes,
        ffmpegCustomPath: ffmpegCustomPath.trim() || null,
      });

      await refreshFfmpeg(true);
      toast({
        title: "默认路由与媒体设置已保存",
        variant: "success",
      });
    } catch (err) {
      toast({
        title: "保存设置失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setSavingMediaSettings(false);
    }
  };

  const handleProbeFfmpeg = async () => {
    setProbingFfmpeg(true);
    try {
      const status = await refreshFfmpeg(true);
      toast({
        title: status.available ? "FFmpeg 探测成功" : "仍未检测到 FFmpeg",
        description: status.available
          ? `版本 ${status.version ?? "未知"} (${status.ffmpegPath ?? ""})`
          : "请确认已安装 FFmpeg 或在下方手动选择 ffmpeg.exe 路径。",
        variant: status.available ? "success" : "warning",
      });
    } finally {
      setProbingFfmpeg(false);
    }
  };

  const handlePickFfmpegPath = async () => {
    const picked = await pickFfmpegExecutablePath();
    if (picked) {
      setFfmpegCustomPath(picked);
    }
  };

  const handleThemeSelect = async (theme: ThemeMode) => {
    setThemeLocal(theme);
    try {
      await updateSettings({ theme });
      toast({ title: "主题已更新", variant: "success" });
    } catch (err) {
      toast({
        title: "更新主题失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleUiModeSelect = async (uiMode: UiMode) => {
    setUiModeLocal(uiMode);
    try {
      await updateSettings({ uiMode });
      toast({
        title: uiMode === "minimal" ? "已切换至极简版" : "已切换至完整版",
        variant: "success",
      });
    } catch (err) {
      toast({
        title: "更新界面模式失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleSaveDesktopSettings = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = globalShortcut.trim();
    if (!trimmed) {
      toast({ title: "请输入有效的全局快捷键", variant: "warning" });
      return;
    }
    setSavingDesktop(true);
    try {
      await updateSettings({ globalShortcut: trimmed });
      toast({
        title: "桌面快捷键已更新",
        description: `当前全局快捷键：${trimmed}`,
        variant: "success",
      });
    } catch (err) {
      toast({
        title: "更新快捷键失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setSavingDesktop(false);
    }
  };

  const handleToggleKnowledgeSelectionOption = async (
    key:
      | "knowledgeCtrlDragSelect"
      | "knowledgeShiftRangeSelect"
      | "knowledgeQuickTrashVisible",
    checked: boolean,
    label: string
  ) => {
    try {
      await updateSettings({ [key]: checked });
      toast({
        title: checked ? `已开启「${label}」` : `已关闭「${label}」`,
        variant: "success",
      });
    } catch (err) {
      toast({
        title: "保存快捷多选设置失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleToggleMinimizeTray = async (checked: boolean) => {
    try {
      await updateSettings({ minimizeToTrayOnClose: checked });
      toast({
        title: checked ? "已开启关闭时最小化到托盘" : "已切换为关闭窗口直接退出",
        variant: "success",
      });
    } catch (err) {
      toast({
        title: "更新托盘设置失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleToggleDropzone = async (checked: boolean) => {
    try {
      await updateSettings({ dropzoneEnabled: checked });
      await ipc.setDropzoneVisible(checked).catch(() => {});
      toast({
        title: checked ? "已开启迷你悬浮投递窗" : "已隐藏迷你悬浮投递窗",
        description: checked
          ? "可将图片、视频、链接或文本直接拖入桌面悬浮窗收录。"
          : undefined,
        variant: "success",
      });
    } catch (err) {
      toast({
        title: "切换悬浮投递窗失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleRequestToggleCliBridge = async (checked: boolean) => {
    if (checked) {
      setCliConfirmOpen(true);
      return;
    }
    try {
      await updateSettings({ enableExperimentalCliBridge: false });
      toast({ title: "已关闭实验性 CLI 桥接功能", variant: "default" });
    } catch (err) {
      toast({
        title: "更新设置失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleConfirmEnableCliBridge = async () => {
    try {
      await updateSettings({ enableExperimentalCliBridge: true });
      setCliConfirmOpen(false);
      toast({
        title: "已启用实验性 cli_bridge",
        description: "请确保仅调用您自行安装并获得授权的本地 CLI 工具。",
        variant: "warning",
      });
    } catch (err) {
      toast({
        title: "启用失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const validateEndpointUrl = (raw: string): string | null => {
    const trimmed = raw.trim();
    if (!trimmed) return null;
    if (/[\s\r\n\t]/.test(trimmed)) {
      return "更新源地址不能包含空白或控制字符。";
    }
    try {
      const parsed = new URL(trimmed);
      if (parsed.username || parsed.password) {
        return "更新源地址不允许包含内嵌账号或密码。";
      }
      const isHttps = parsed.protocol === "https:";
      const isLocalDebugHttp =
        parsed.protocol === "http:" &&
        (parsed.hostname === "127.0.0.1" || parsed.hostname === "localhost");
      if (!isHttps && !isLocalDebugHttp) {
        return "自定义更新源仅支持 https:// 地址（本地测试仅限 http://127.0.0.1 或 http://localhost）。";
      }
      return null;
    } catch {
      return "请输入合法的 URL（例如 https://example.com/latest.json）。";
    }
  };

  const handleCheckUpdates = async () => {
    try {
      const res = await checkForUpdates({
        includeSkipped: true,
        silent: false,
      });
      if (!res) return;
      if (res.available) {
        setUpdateDialogOpen(true);
        toast({
          title: `发现新版本 v${res.latestVersion ?? ""}`,
          description: res.message,
          variant: "success",
        });
      } else {
        toast({
          title: "当前已是最新版本",
          description: res.message,
          variant: "default",
        });
      }
    } catch (err) {
      toast({
        title: "检查更新失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleOfflineZipUpdate = async () => {
    const zipPath = await pickUpdatePackageZipPath();
    if (!zipPath) return;
    try {
      const res = await prepareOfflineUpdate(zipPath);
      if (res.available) {
        toast({
          title: `离线更新包已就绪（v${res.latestVersion ?? ""}）`,
          variant: "success",
        });
      }
    } catch (err) {
      toast({
        title: "离线更新包校验失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleToggleAutoCheckUpdates = async (checked: boolean) => {
    try {
      await updateSettings({ autoCheckUpdates: checked });
      toast({
        title: checked ? "已开启启动时自动检查更新" : "已关闭启动时自动检查更新",
        variant: "success",
      });
    } catch (err) {
      toast({
        title: "保存更新偏好失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleSaveUpdateEndpoint = async (e: React.FormEvent) => {
    e.preventDefault();
    const validationErr = validateEndpointUrl(updateEndpointDraft);
    setEndpointValidationError(validationErr);
    if (validationErr) return;

    setSavingUpdateEndpoint(true);
    try {
      const trimmed = updateEndpointDraft.trim();
      await updateSettings({
        updateEndpointUrl: trimmed.length > 0 ? trimmed : null,
      });
      toast({
        title: trimmed ? "自定义更新源已保存" : "已恢复默认官方更新源",
        variant: "success",
      });
    } catch (err) {
      toast({
        title: "保存更新源失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setSavingUpdateEndpoint(false);
    }
  };

  const handleResetUpdateEndpoint = async () => {
    setEndpointValidationError(null);
    setUpdateEndpointDraft("");
    setSavingUpdateEndpoint(true);
    try {
      await updateSettings({ updateEndpointUrl: null });
      toast({
        title: "已恢复默认官方更新源",
        variant: "success",
      });
    } catch (err) {
      toast({
        title: "恢复默认更新源失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setSavingUpdateEndpoint(false);
    }
  };

  const handleClearSkippedVersion = async () => {
    setClearingSkipped(true);
    try {
      await skipUpdateVersion(null);
      toast({
        title: "已清除跳过版本记录",
        variant: "success",
      });
    } catch (err) {
      toast({
        title: "清除跳过版本失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setClearingSkipped(false);
    }
  };

  const enabledProviders = React.useMemo(
    () =>
      providers.filter(
        (p) =>
          p.enabled &&
          (p.kind !== "cli_bridge" || settings.enableExperimentalCliBridge)
      ),
    [providers, settings.enableExperimentalCliBridge]
  );

  const selectedImageProvider = providers.find((p) => p.id === imageProviderId);
  const selectedVideoProvider = providers.find((p) => p.id === videoProviderId);
  const selectedOrganizeProvider = providers.find(
    (p) => p.id === organizeProviderId
  );

  return (
    <div className="space-y-6" data-testid="settings-page">
      {/* Header */}
      <div>
        <h1 className="text-xl font-semibold tracking-tight text-foreground">
          系统设置
        </h1>
        <p className="mt-1 text-xs text-muted-foreground">
          管理多模态 Provider 与凭据安全存储、图片/视频默认路由、FFmpeg 本地路径以及桌面托盘与快捷键。
        </p>
      </div>

      <Tabs defaultValue="providers" className="space-y-4">
        <TabsList>
          <TabsTrigger value="providers" data-testid="settings-tab-providers">
            <Cpu className="h-3.5 w-3.5" />
            模型与 Provider
          </TabsTrigger>
          <TabsTrigger value="routing" data-testid="settings-tab-routing">
            <Film className="h-3.5 w-3.5" />
            默认路由与 FFmpeg
          </TabsTrigger>
          <TabsTrigger value="desktop" data-testid="settings-tab-desktop">
            <Sliders className="h-3.5 w-3.5" />
            桌面、外观与实验功能
          </TabsTrigger>
          <TabsTrigger value="updates" data-testid="settings-tab-updates">
            <HardDriveDownload className="h-3.5 w-3.5" />
            应用更新
            {updateCheckResult?.available && !updateCheckResult.skipped && (
              <span className="ml-1 h-1.5 w-1.5 rounded-full bg-rose-500" />
            )}
          </TabsTrigger>
        </TabsList>

        {/* Tab 1: Providers & API Keys */}
        <TabsContent value="providers" className="space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <p className="text-xs text-muted-foreground">
              所有 API Key 仅加密存储于 Windows 凭据管理器（Credential
              Manager），前端绝不回显明文、绝不写入本地浏览器存储。
            </p>
            <Button
              type="button"
              size="sm"
              onClick={() => {
                setEditingProvider(null);
                setEditorOpen(true);
              }}
              data-testid="add-provider-btn"
              className="gap-1.5 text-xs"
            >
              <Plus className="h-3.5 w-3.5" />
              添加自定义 Provider
            </Button>
          </div>

          <div className="space-y-3" data-testid="providers-list">
            {providers.map((provider) => {
              const badges = getProviderCapabilityBadges(provider.capabilities);
              const testRes = testResults[provider.id];
              const isCliHidden =
                provider.kind === "cli_bridge" &&
                !settings.enableExperimentalCliBridge;

              return (
                <Card
                  key={provider.id}
                  data-testid={`provider-card-${provider.id}`}
                  className={cn(isCliHidden && "opacity-65")}
                >
                  <CardContent className="space-y-3.5 p-4">
                    {/* Top Row */}
                    <div className="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
                      <div className="min-w-0 space-y-1.5">
                        <div className="flex flex-wrap items-center gap-1.5">
                          <h3 className="text-sm font-semibold text-foreground">
                            {provider.name}
                          </h3>
                          {provider.builtin && (
                            <Badge variant="secondary" className="text-[10px]">
                              内置
                            </Badge>
                          )}
                          <Badge variant="outline" className="text-[10px]">
                            {PROVIDER_KIND_LABELS[provider.kind]}
                          </Badge>
                          {provider.capabilities.requiresApiKey && (
                            <Badge
                              variant={provider.hasApiKey ? "success" : "warning"}
                              data-testid={`provider-key-status-${provider.id}`}
                              className="text-[10px]"
                            >
                              {provider.hasApiKey
                                ? `已配置 Key (${provider.maskedApiKey ?? "****"})`
                                : "未配置 Key"}
                            </Badge>
                          )}
                        </div>

                        <div className="flex flex-wrap items-center gap-1.5">
                          {badges.map((badge) => (
                            <Badge
                              key={badge.key}
                              variant={badge.variant}
                              className="px-2 py-0 text-[10px]"
                            >
                              {badge.label}
                            </Badge>
                          ))}
                          <span className="font-mono text-[11px] text-muted-foreground">
                            默认模型：{provider.defaultModel}
                          </span>
                          {provider.baseUrl && (
                            <span className="truncate font-mono text-[11px] text-muted-foreground">
                              · {provider.baseUrl}
                            </span>
                          )}
                        </div>
                      </div>

                      {/* Controls */}
                      <div className="flex shrink-0 flex-wrap items-center gap-1.5">
                        <Switch
                          checked={provider.enabled}
                          disabled={isCliHidden}
                          onCheckedChange={(checked) =>
                            void handleToggleProviderEnabled(provider, checked)
                          }
                          aria-label={`启用 ${provider.name}`}
                        />

                        {(provider.kind === "openai_compatible" ||
                          provider.kind === "gemini" ||
                          provider.kind === "anthropic") && (
                          <Button
                            type="button"
                            variant="outline"
                            size="sm"
                            disabled={fetchingModelsId === provider.id}
                            onClick={() => void handleFetchModels(provider)}
                            data-testid={`fetch-models-btn-${provider.id}`}
                            className="h-7 gap-1 px-2 text-xs"
                          >
                            {fetchingModelsId === provider.id ? (
                              <Loader2 className="h-3 w-3 animate-spin" />
                            ) : (
                              <RefreshCw className="h-3 w-3" />
                            )}
                            拉取模型
                          </Button>
                        )}

                        <Button
                          type="button"
                          variant="outline"
                          size="sm"
                          disabled={testingId === provider.id || isCliHidden}
                          onClick={() => void handleTestProvider(provider)}
                          data-testid={`test-provider-btn-${provider.id}`}
                          className="h-7 gap-1 px-2 text-xs"
                        >
                          {testingId === provider.id ? (
                            <Loader2 className="h-3 w-3 animate-spin" />
                          ) : (
                            <PlugZap className="h-3 w-3" />
                          )}
                          测试连接
                        </Button>

                        <Button
                          type="button"
                          variant="ghost"
                          size="icon"
                          onClick={() => {
                            setEditingProvider(provider);
                            setEditorOpen(true);
                          }}
                          className="h-7 w-7 text-muted-foreground hover:text-foreground"
                          title="编辑配置"
                          aria-label={`编辑 ${provider.name}`}
                        >
                          <Pencil className="h-3.5 w-3.5" />
                        </Button>

                        <Button
                          type="button"
                          variant="ghost"
                          size="icon"
                          disabled={provider.builtin}
                          onClick={() => void handleDeleteProvider(provider)}
                          data-testid={`delete-provider-btn-${provider.id}`}
                          className="h-7 w-7 text-muted-foreground hover:text-destructive disabled:opacity-35"
                          title={
                            provider.builtin
                              ? "内置 Provider 不可删除"
                              : "删除自定义 Provider"
                          }
                          aria-label={`删除 ${provider.name}`}
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </Button>
                      </div>
                    </div>

                    {/* API Key Input Row (only for providers requiring API Key) */}
                    {provider.capabilities.requiresApiKey && (
                      <div className="flex flex-col gap-2 rounded-lg border border-border/75 bg-secondary/25 p-2.5 sm:flex-row sm:items-center">
                        <div className="flex flex-1 items-center gap-2">
                          <KeyRound className="h-3.5 w-3.5 shrink-0 text-muted-foreground" />
                          <Input
                            type="password"
                            autoComplete="off"
                            data-testid={`api-key-input-${provider.id}`}
                            value={apiKeyDrafts[provider.id] ?? ""}
                            onChange={(e) =>
                              setApiKeyDrafts((prev) => ({
                                ...prev,
                                [provider.id]: e.target.value,
                              }))
                            }
                            placeholder={
                              provider.hasApiKey
                                ? "已安全存储于系统凭据管理器；输入新 Key 可覆盖"
                                : "输入 API Key（提交后仅存入 Windows 凭据管理器）"
                            }
                            className="h-8 font-mono text-xs"
                          />
                        </div>
                        <div className="flex shrink-0 items-center gap-1.5">
                          <Button
                            type="button"
                            size="sm"
                            disabled={
                              savingKeyId === provider.id ||
                              !(apiKeyDrafts[provider.id] ?? "").trim()
                            }
                            onClick={() => void handleSaveApiKey(provider.id)}
                            data-testid={`save-api-key-btn-${provider.id}`}
                            className="h-8 px-3 text-xs"
                          >
                            {savingKeyId === provider.id ? (
                              <Loader2 className="h-3 w-3 animate-spin" />
                            ) : (
                              "保存 Key"
                            )}
                          </Button>
                          {provider.hasApiKey && (
                            <Button
                              type="button"
                              variant="outline"
                              size="sm"
                              disabled={savingKeyId === provider.id}
                              onClick={() => void handleClearApiKey(provider.id)}
                              className="h-8 px-2.5 text-xs text-destructive hover:text-destructive"
                            >
                              清除
                            </Button>
                          )}
                        </div>
                      </div>
                    )}

                    {/* Connection Test Output */}
                    {testRes && (
                      <Alert
                        variant={testRes.ok ? "success" : "destructive"}
                        data-testid={`provider-test-result-${provider.id}`}
                        className="py-2"
                      >
                        {testRes.ok ? <CheckCircle2 /> : <XCircle />}
                        <AlertDescription className="text-xs">
                          <span className="font-medium">{testRes.message}</span>
                          {testRes.latencyMs > 0 && (
                            <span className="ml-2 font-mono opacity-80">
                              ({testRes.latencyMs}ms)
                            </span>
                          )}
                          {testRes.details && (
                            <p className="mt-0.5 font-mono text-[11px] opacity-80">
                              {testRes.details}
                            </p>
                          )}
                        </AlertDescription>
                      </Alert>
                    )}
                  </CardContent>
                </Card>
              );
            })}
          </div>
        </TabsContent>

        {/* Tab 2: Default Routing, Video Limits & FFmpeg */}
        <TabsContent value="routing">
          <form
            onSubmit={(e) => void handleSaveRoutingAndMedia(e)}
            className="space-y-4"
          >
            {/* Image & Video Default Routing */}
            <Card>
              <CardHeader className="pb-3">
                <CardTitle className="text-sm">图片与视频默认路由</CardTitle>
                <CardDescription className="text-xs">
                  分别为图片反推与视频反推指定默认 Provider 与模型，工作台导入素材时将自动切换。
                </CardDescription>
              </CardHeader>
              <CardContent className="space-y-4">
                <div className="grid grid-cols-1 gap-4 md:grid-cols-3">
                  {/* Image Defaults */}
                  <div className="space-y-3 rounded-lg border border-border/75 bg-secondary/20 p-3.5">
                    <h4 className="text-xs font-semibold text-foreground">
                      图片反推默认配置
                    </h4>
                    <div className="space-y-1.5">
                      <Label htmlFor="default-image-provider">默认 Provider</Label>
                      <Select
                        value={imageProviderId}
                        onValueChange={(id) => {
                          setImageProviderId(id);
                          const found = providers.find((p) => p.id === id);
                          if (found) setImageModel(found.defaultModel);
                        }}
                      >
                        <SelectTrigger id="default-image-provider" className="h-9 text-xs">
                          <SelectValue />
                        </SelectTrigger>
                        <SelectContent>
                          {enabledProviders.map((p) => (
                            <SelectItem key={p.id} value={p.id}>
                              {p.name}
                            </SelectItem>
                          ))}
                        </SelectContent>
                      </Select>
                    </div>
                    <div className="space-y-1.5">
                      <Label htmlFor="default-image-model">默认图片模型</Label>
                      {selectedImageProvider &&
                      selectedImageProvider.availableModels.length > 0 ? (
                        <Select value={imageModel} onValueChange={setImageModel}>
                          <SelectTrigger id="default-image-model" className="h-9 font-mono text-xs">
                            <SelectValue />
                          </SelectTrigger>
                          <SelectContent>
                            {Array.from(
                              new Set([
                                ...selectedImageProvider.availableModels,
                                imageModel,
                              ]).values()
                            )
                              .filter(Boolean)
                              .map((m) => (
                                <SelectItem key={m} value={m} className="font-mono text-xs">
                                  {m}
                                </SelectItem>
                              ))}
                          </SelectContent>
                        </Select>
                      ) : (
                        <Input
                          id="default-image-model"
                          value={imageModel}
                          onChange={(e) => setImageModel(e.target.value)}
                          className="h-9 font-mono text-xs"
                        />
                      )}
                    </div>
                  </div>

                  {/* Video Defaults */}
                  <div className="space-y-3 rounded-lg border border-border/75 bg-secondary/20 p-3.5">
                    <h4 className="text-xs font-semibold text-foreground">
                      视频反推默认配置
                    </h4>
                    <div className="space-y-1.5">
                      <Label htmlFor="default-video-provider">默认 Provider</Label>
                      <Select
                        value={videoProviderId}
                        onValueChange={(id) => {
                          setVideoProviderId(id);
                          const found = providers.find((p) => p.id === id);
                          if (found) setVideoModel(found.defaultModel);
                        }}
                      >
                        <SelectTrigger id="default-video-provider" className="h-9 text-xs">
                          <SelectValue />
                        </SelectTrigger>
                        <SelectContent>
                          {enabledProviders.map((p) => (
                            <SelectItem key={p.id} value={p.id}>
                              {p.name}
                            </SelectItem>
                          ))}
                        </SelectContent>
                      </Select>
                    </div>
                    <div className="space-y-1.5">
                      <Label htmlFor="default-video-model">默认视频模型</Label>
                      {selectedVideoProvider &&
                      selectedVideoProvider.availableModels.length > 0 ? (
                        <Select value={videoModel} onValueChange={setVideoModel}>
                          <SelectTrigger id="default-video-model" className="h-9 font-mono text-xs">
                            <SelectValue />
                          </SelectTrigger>
                          <SelectContent>
                            {Array.from(
                              new Set([
                                ...selectedVideoProvider.availableModels,
                                videoModel,
                              ]).values()
                            )
                              .filter(Boolean)
                              .map((m) => (
                                <SelectItem key={m} value={m} className="font-mono text-xs">
                                  {m}
                                </SelectItem>
                              ))}
                          </SelectContent>
                        </Select>
                      ) : (
                        <Input
                          id="default-video-model"
                          value={videoModel}
                          onChange={(e) => setVideoModel(e.target.value)}
                          className="h-9 font-mono text-xs"
                        />
                      )}
                    </div>
                  </div>

                  {/* Knowledge Organize Defaults */}
                  <div className="space-y-3 rounded-lg border border-border/75 bg-secondary/20 p-3.5">
                    <h4 className="text-xs font-semibold text-foreground">
                      知识整理默认配置
                    </h4>
                    <div className="space-y-1.5">
                      <Label htmlFor="default-organize-provider">
                        默认整理 Provider
                      </Label>
                      <Select
                        value={organizeProviderId}
                        onValueChange={(id) => {
                          setOrganizeProviderId(id);
                          const found = providers.find((p) => p.id === id);
                          if (found) setOrganizeModel(found.defaultModel);
                        }}
                      >
                        <SelectTrigger
                          id="default-organize-provider"
                          data-testid="default-organize-provider-select"
                          className="h-9 text-xs"
                        >
                          <SelectValue />
                        </SelectTrigger>
                        <SelectContent>
                          {enabledProviders.map((p) => (
                            <SelectItem key={p.id} value={p.id}>
                              {p.name}
                            </SelectItem>
                          ))}
                        </SelectContent>
                      </Select>
                    </div>
                    <div className="space-y-1.5">
                      <Label htmlFor="default-organize-model">
                        默认整理模型
                      </Label>
                      {selectedOrganizeProvider &&
                      selectedOrganizeProvider.availableModels.length > 0 ? (
                        <Select
                          value={organizeModel}
                          onValueChange={setOrganizeModel}
                        >
                          <SelectTrigger
                            id="default-organize-model"
                            data-testid="default-organize-model-select"
                            className="h-9 font-mono text-xs"
                          >
                            <SelectValue />
                          </SelectTrigger>
                          <SelectContent>
                            {Array.from(
                              new Set([
                                ...selectedOrganizeProvider.availableModels,
                                organizeModel,
                              ]).values()
                            )
                              .filter(Boolean)
                              .map((m) => (
                                <SelectItem
                                  key={m}
                                  value={m}
                                  className="font-mono text-xs"
                                >
                                  {m}
                                </SelectItem>
                              ))}
                          </SelectContent>
                        </Select>
                      ) : (
                        <Input
                          id="default-organize-model"
                          value={organizeModel}
                          onChange={(e) => setOrganizeModel(e.target.value)}
                          className="h-9 font-mono text-xs"
                        />
                      )}
                    </div>
                  </div>
                </div>

                <div className="space-y-1.5">
                  <Label htmlFor="default-style-bias-select">默认风格偏向</Label>
                  <Select
                    value={defaultStyleBias}
                    onValueChange={(v) => setDefaultStyleBias(v as StyleBias)}
                  >
                    <SelectTrigger id="default-style-bias-select" className="h-9 max-w-xs text-xs">
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      {STYLE_BIASES.map((bias) => (
                        <SelectItem key={bias.value} value={bias.value}>
                          {bias.label} — {bias.description}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                </div>
              </CardContent>
            </Card>

            {/* Video Limits & FFmpeg Configuration */}
            <Card>
              <CardHeader className="pb-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <CardTitle className="text-sm">视频限制与 FFmpeg 探测</CardTitle>
                    <CardDescription className="text-xs">
                      控制本地视频导入上限（试用版硬上限 200MB / 180秒）及 FFmpeg 可执行路径。
                    </CardDescription>
                  </div>
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    disabled={probingFfmpeg}
                    onClick={() => void handleProbeFfmpeg()}
                    data-testid="probe-ffmpeg-btn"
                    className="h-8 gap-1.5 text-xs"
                  >
                    <RefreshCw
                      className={cn(
                        "h-3.5 w-3.5",
                        probingFfmpeg && "animate-spin"
                      )}
                    />
                    重新探测 FFmpeg
                  </Button>
                </div>
              </CardHeader>
              <CardContent className="space-y-4">
                <Alert
                  variant={ffmpegStatus.available ? "success" : "warning"}
                  data-testid="ffmpeg-status-card"
                >
                  {ffmpegStatus.available ? (
                    <CheckCircle2 />
                  ) : (
                    <AlertTriangle />
                  )}
                  <div className="space-y-1">
                    <AlertTitle className="text-xs">
                      {ffmpegStatus.available
                        ? `FFmpeg 已就绪（版本 ${ffmpegStatus.version ?? "未知"}）`
                        : "未检测到系统 FFmpeg（图片功能不受影响）"}
                    </AlertTitle>
                    <AlertDescription className="text-[11px]">
                      {ffmpegStatus.available ? (
                        <div className="space-y-0.5 font-mono">
                          <div>路径：{ffmpegStatus.ffmpegPath}</div>
                          <div>来源：{ffmpegStatus.source}</div>
                        </div>
                      ) : (
                        <p>
                          请在终端执行{" "}
                          <code className="rounded bg-amber-500/15 px-1 font-mono">
                            winget install Gyan.FFmpeg
                          </code>{" "}
                          安装，或在下方手动选择本机{" "}
                          <code className="font-mono">ffmpeg.exe</code> 路径。
                        </p>
                      )}
                    </AlertDescription>
                  </div>
                </Alert>

                <div className="space-y-1.5">
                  <Label htmlFor="ffmpeg-custom-path">
                    自定义 FFmpeg 路径覆盖（留空则自动探测系统 PATH）
                  </Label>
                  <div className="flex gap-2">
                    <Input
                      id="ffmpeg-custom-path"
                      data-testid="ffmpeg-custom-path-input"
                      value={ffmpegCustomPath}
                      onChange={(e) => setFfmpegCustomPath(e.target.value)}
                      placeholder="例如：C:\ffmpeg\bin\ffmpeg.exe"
                      className="h-9 flex-1 font-mono text-xs"
                    />
                    <Button
                      type="button"
                      variant="outline"
                      size="sm"
                      onClick={() => void handlePickFfmpegPath()}
                      className="h-9 shrink-0 text-xs"
                    >
                      浏览文件
                    </Button>
                  </div>
                </div>

                <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
                  <div className="space-y-1.5">
                    <Label htmlFor="max-video-size-input">
                      视频大小上限 (MB, ≤{MAX_VIDEO_SIZE_MB})
                    </Label>
                    <Input
                      id="max-video-size-input"
                      type="number"
                      min={5}
                      max={MAX_VIDEO_SIZE_MB}
                      value={maxVideoSizeMb}
                      onChange={(e) => setMaxVideoSizeMb(e.target.value)}
                      className="h-9 font-mono text-xs"
                    />
                  </div>
                  <div className="space-y-1.5">
                    <Label htmlFor="max-video-duration-input">
                      视频时长上限 (秒, ≤{MAX_VIDEO_DURATION_SEC})
                    </Label>
                    <Input
                      id="max-video-duration-input"
                      type="number"
                      min={5}
                      max={MAX_VIDEO_DURATION_SEC}
                      value={maxVideoDurationSec}
                      onChange={(e) => setMaxVideoDurationSec(e.target.value)}
                      className="h-9 font-mono text-xs"
                    />
                  </div>
                  <div className="space-y-1.5">
                    <Label htmlFor="keyframe-count-input">
                      关键帧采样数 (1-12 帧)
                    </Label>
                    <Input
                      id="keyframe-count-input"
                      type="number"
                      min={1}
                      max={12}
                      value={videoKeyframeCount}
                      onChange={(e) => setVideoKeyframeCount(e.target.value)}
                      className="h-9 font-mono text-xs"
                    />
                  </div>
                </div>

                <div className="flex justify-end">
                  <Button
                    type="submit"
                    size="sm"
                    disabled={savingMediaSettings}
                    data-testid="save-routing-settings-btn"
                    className="gap-1.5"
                  >
                    {savingMediaSettings ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <Save className="h-3.5 w-3.5" />
                    )}
                    保存路由与媒体配置
                  </Button>
                </div>
              </CardContent>
            </Card>
          </form>
        </TabsContent>

        {/* Tab 3: Desktop, Theme & Experimental */}
        <TabsContent value="desktop" className="space-y-4">
          {/* UI Mode: Standard vs Minimal */}
          <Card>
            <CardHeader className="pb-3">
              <div className="flex items-center justify-between gap-2">
                <div>
                  <CardTitle className="text-sm">界面模式（完整版 / 极简版）</CardTitle>
                  <CardDescription className="mt-0.5 text-xs">
                    随时在完整工作台与专注极简版之间来回切换，也可在主窗口按{" "}
                    <kbd className="rounded bg-secondary px-1.5 py-0.5 font-mono text-[10px]">
                      Ctrl+Shift+M
                    </kbd>{" "}
                    一键切换。
                  </CardDescription>
                </div>
              </div>
            </CardHeader>
            <CardContent>
              <div className="grid max-w-xl grid-cols-1 gap-3 sm:grid-cols-2">
                <button
                  type="button"
                  data-testid="ui-mode-standard-btn"
                  onClick={() => void handleUiModeSelect("standard")}
                  className={cn(
                    "flex flex-col items-start gap-1.5 rounded-xl border p-3.5 text-left transition-all",
                    settings.uiMode !== "minimal"
                      ? "border-primary bg-accent/60 text-foreground shadow-sm"
                      : "border-border/80 text-muted-foreground hover:bg-secondary/40 hover:text-foreground"
                  )}
                >
                  <div className="flex items-center gap-2 text-xs font-semibold text-foreground">
                    <Maximize2 className="h-3.5 w-3.5" />
                    完整版（标准工作台）
                  </div>
                  <p className="text-[11px] leading-relaxed text-muted-foreground">
                    完整侧边栏、分类标签树、多维组合筛选、项目版本库与打包导出。
                  </p>
                </button>

                <button
                  type="button"
                  data-testid="ui-mode-minimal-btn"
                  onClick={() => void handleUiModeSelect("minimal")}
                  className={cn(
                    "flex flex-col items-start gap-1.5 rounded-xl border p-3.5 text-left transition-all",
                    settings.uiMode === "minimal"
                      ? "border-primary bg-accent/60 text-foreground shadow-sm"
                      : "border-border/80 text-muted-foreground hover:bg-secondary/40 hover:text-foreground"
                  )}
                >
                  <div className="flex items-center gap-2 text-xs font-semibold text-foreground">
                    <Minimize2 className="h-3.5 w-3.5" />
                    极简版（专注速记与反推）
                  </div>
                  <p className="text-[11px] leading-relaxed text-muted-foreground">
                    隐藏侧边栏与复杂筛选项，单栏聚焦灵感速记与提示词反推，随时一键切回完整版。
                  </p>
                </button>
              </div>
            </CardContent>
          </Card>

          {/* Knowledge Quick Selection & Batch Management Preferences */}
          <Card data-testid="knowledge-selection-settings-card">
            <CardHeader className="pb-3">
              <CardTitle className="text-sm">知识库快捷多选与管理</CardTitle>
              <CardDescription className="text-xs">
                按个人习惯自由开关快捷选卡方式，修改后立即生效；默认均支持{" "}
                <kbd className="rounded bg-secondary px-1 py-0.5 font-mono text-[10px]">
                  Ctrl + 单击
                </kbd>{" "}
                跳选、
                <kbd className="rounded bg-secondary px-1 py-0.5 font-mono text-[10px]">
                  Ctrl + A
                </kbd>{" "}
                全选当前列表、
                <kbd className="rounded bg-secondary px-1 py-0.5 font-mono text-[10px]">
                  Delete
                </kbd>{" "}
                删除已选与{" "}
                <kbd className="rounded bg-secondary px-1 py-0.5 font-mono text-[10px]">
                  Esc
                </kbd>{" "}
                清空选择。
              </CardDescription>
            </CardHeader>
            <CardContent className="space-y-3">
              <div className="flex items-start justify-between gap-4 rounded-lg border border-border/80 bg-secondary/20 px-3.5 py-2.5">
                <div className="space-y-0.5">
                  <Label
                    htmlFor="setting-ctrl-drag-select"
                    className="text-xs font-medium text-foreground"
                  >
                    Ctrl 拖动扫选（单键连选）
                  </Label>
                  <p className="text-[11px] leading-relaxed text-muted-foreground">
                    按住 Ctrl 并按下左键滑过卡片，可像刷子一样连续勾选或取消，一只手按着 Ctrl 就能同时完成跳选与连选。
                  </p>
                </div>
                <Switch
                  id="setting-ctrl-drag-select"
                  data-testid="setting-ctrl-drag-select-switch"
                  checked={settings.knowledgeCtrlDragSelect ?? true}
                  onCheckedChange={(checked) =>
                    void handleToggleKnowledgeSelectionOption(
                      "knowledgeCtrlDragSelect",
                      checked,
                      "Ctrl 拖动扫选"
                    )
                  }
                />
              </div>

              <div className="flex items-start justify-between gap-4 rounded-lg border border-border/80 bg-secondary/20 px-3.5 py-2.5">
                <div className="space-y-0.5">
                  <Label
                    htmlFor="setting-shift-range-select"
                    className="text-xs font-medium text-foreground"
                  >
                    Shift 首尾范围连选
                  </Label>
                  <p className="text-[11px] leading-relaxed text-muted-foreground">
                    先选中首张卡片，再按住 Shift 点击末张卡片，自动选中两张之间的全部条目（Windows 资源管理器习惯）。
                  </p>
                </div>
                <Switch
                  id="setting-shift-range-select"
                  data-testid="setting-shift-range-select-switch"
                  checked={settings.knowledgeShiftRangeSelect ?? true}
                  onCheckedChange={(checked) =>
                    void handleToggleKnowledgeSelectionOption(
                      "knowledgeShiftRangeSelect",
                      checked,
                      "Shift 首尾范围连选"
                    )
                  }
                />
              </div>

              <div className="flex items-start justify-between gap-4 rounded-lg border border-border/80 bg-secondary/20 px-3.5 py-2.5">
                <div className="space-y-0.5">
                  <Label
                    htmlFor="setting-quick-trash-visible"
                    className="text-xs font-medium text-foreground"
                  >
                    工具栏常驻红色快捷垃圾桶
                  </Label>
                  <p className="text-[11px] leading-relaxed text-muted-foreground">
                    关闭时界面更清爽，仅选中卡片后显示红色删除栏；开启后在列表右上角常驻红色垃圾桶，点一下即可单手点选或一键删除已选条目。
                  </p>
                </div>
                <Switch
                  id="setting-quick-trash-visible"
                  data-testid="setting-quick-trash-visible-switch"
                  checked={settings.knowledgeQuickTrashVisible ?? false}
                  onCheckedChange={(checked) =>
                    void handleToggleKnowledgeSelectionOption(
                      "knowledgeQuickTrashVisible",
                      checked,
                      "工具栏常驻红色快捷垃圾桶"
                    )
                  }
                />
              </div>
            </CardContent>
          </Card>

          {/* Theme */}
          <Card>
            <CardHeader className="pb-3">
              <CardTitle className="text-sm">外观与主题</CardTitle>
              <CardDescription className="text-xs">
                切换后将通过桌面事件实时同步至主窗口与快速反推小窗。
              </CardDescription>
            </CardHeader>
            <CardContent>
              <div className="grid grid-cols-3 gap-3 max-w-md">
                {(
                  [
                    { value: "light", label: "浅色模式", icon: Sun },
                    { value: "dark", label: "深色模式", icon: Moon },
                    { value: "system", label: "跟随系统", icon: Monitor },
                  ] as const
                ).map((item) => {
                  const Icon = item.icon;
                  const active = settings.theme === item.value;
                  return (
                    <button
                      key={item.value}
                      type="button"
                      data-testid={`theme-option-${item.value}`}
                      onClick={() => void handleThemeSelect(item.value)}
                      className={cn(
                        "flex flex-col items-center gap-2 rounded-xl border p-3.5 text-xs font-medium transition-all",
                        active
                          ? "border-primary bg-accent/60 text-foreground shadow-sm"
                          : "border-border/80 text-muted-foreground hover:bg-secondary/40 hover:text-foreground"
                      )}
                    >
                      <Icon className="h-4 w-4" />
                      <span>{item.label}</span>
                    </button>
                  );
                })}
              </div>
            </CardContent>
          </Card>

          {/* Tray & Global Shortcut */}
          <Card>
            <CardHeader className="pb-3">
              <CardTitle className="text-sm">桌面托盘与全局快捷键</CardTitle>
            </CardHeader>
            <CardContent className="space-y-4">
              <div className="flex items-center justify-between gap-4 rounded-lg border border-border/80 bg-secondary/20 p-3.5">
                <div className="space-y-0.5">
                  <Label
                    htmlFor="minimize-tray-switch"
                    className="text-xs font-semibold"
                  >
                    关闭主窗口时最小化到系统托盘
                  </Label>
                  <p className="text-[11px] text-muted-foreground">
                    开启后点击关闭按钮将保持后台驻留，可随时使用全局快捷键唤起快速反推小窗。
                  </p>
                </div>
                <Switch
                  id="minimize-tray-switch"
                  data-testid="minimize-tray-switch"
                  checked={settings.minimizeToTrayOnClose}
                  onCheckedChange={(checked) =>
                    void handleToggleMinimizeTray(checked)
                  }
                />
              </div>

              <div className="flex items-center justify-between gap-4 rounded-lg border border-border/80 bg-secondary/20 p-3.5">
                <div className="space-y-0.5">
                  <Label
                    htmlFor="dropzone-enabled-switch"
                    className="text-xs font-semibold"
                  >
                    启用迷你悬浮投递窗（Dropzone）
                  </Label>
                  <p className="text-[11px] text-muted-foreground">
                    默认关闭。开启后在桌面置顶显示 160×160
                    极简投递窗，可随时把图片、视频、链接或文本拖入灵感箱。
                  </p>
                </div>
                <Switch
                  id="dropzone-enabled-switch"
                  data-testid="dropzone-enabled-switch"
                  checked={settings.dropzoneEnabled}
                  onCheckedChange={(checked) =>
                    void handleToggleDropzone(checked)
                  }
                />
              </div>

              <form
                onSubmit={(e) => void handleSaveDesktopSettings(e)}
                className="space-y-2"
              >
                <Label
                  htmlFor="global-shortcut-input"
                  className="flex items-center gap-1.5 text-xs"
                >
                  <Keyboard className="h-3.5 w-3.5 text-muted-foreground" />
                  唤起快速反推小窗全局快捷键
                </Label>
                <div className="flex flex-wrap items-center gap-2">
                  <Input
                    id="global-shortcut-input"
                    data-testid="global-shortcut-input"
                    value={globalShortcut}
                    onChange={(e) => setGlobalShortcut(e.target.value)}
                    placeholder={DEFAULT_GLOBAL_SHORTCUT}
                    className="h-9 max-w-xs font-mono text-xs"
                  />
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    onClick={() => setGlobalShortcut(DEFAULT_GLOBAL_SHORTCUT)}
                    className="h-9 text-xs"
                  >
                    恢复默认 ({DEFAULT_GLOBAL_SHORTCUT})
                  </Button>
                  <Button
                    type="submit"
                    size="sm"
                    disabled={savingDesktop}
                    data-testid="save-shortcut-btn"
                    className="h-9 gap-1.5 text-xs"
                  >
                    {savingDesktop ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <Save className="h-3.5 w-3.5" />
                    )}
                    应用快捷键
                  </Button>
                </div>
              </form>

              <Separator />

              {/* Data directory quick shortcuts */}
              <div className="space-y-2">
                <div className="text-xs font-medium text-foreground">
                  本地数据目录
                </div>
                {appInfo && (
                  <p className="break-all font-mono text-[11px] text-muted-foreground">
                    {appInfo.dataDir}
                  </p>
                )}
                <div className="flex flex-wrap gap-2">
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    onClick={() => void ipc.openDataDir()}
                    className="h-8 gap-1.5 text-xs"
                  >
                    <FolderOpen className="h-3.5 w-3.5" />
                    打开数据根目录
                  </Button>
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    onClick={() => void ipc.openDataDir("media")}
                    className="h-8 text-xs"
                  >
                    媒体目录 (media)
                  </Button>
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    onClick={() => void ipc.openDataDir("logs")}
                    className="h-8 text-xs"
                  >
                    日志目录 (logs)
                  </Button>
                </div>
              </div>
            </CardContent>
          </Card>

          {/* Experimental cli_bridge Toggle */}
          <Card className="border-amber-500/35">
            <CardHeader className="pb-3">
              <CardTitle className="flex items-center gap-2 text-sm">
                <ShieldAlert className="h-4 w-4 text-amber-600 dark:text-amber-400" />
                实验性功能：本地 CLI 桥接（cli_bridge）
              </CardTitle>
              <CardDescription className="text-xs">
                默认关闭。开启后允许配置并调用您本机自行安装且获得合法授权的命令行模型工具。
              </CardDescription>
            </CardHeader>
            <CardContent className="space-y-3">
              <Alert variant="warning">
                <AlertTriangle />
                <AlertDescription className="text-[11px] leading-relaxed">
                  合规与安全提示：OrigiCue 严禁抓取浏览器 Cookie/Session
                  或绕过第三方 AI 网页端鉴权。开启此开关即表示您承诺仅调用合法授权的官方
                  CLI 或本地推理工具（如 Ollama），并自行承担本地命令执行风险。
                </AlertDescription>
              </Alert>

              <div className="flex items-center justify-between rounded-lg border border-border/80 bg-secondary/20 px-3.5 py-2.5">
                <div>
                  <Label
                    htmlFor="experimental-cli-switch"
                    className="text-xs font-medium"
                  >
                    启用实验性 cli_bridge
                  </Label>
                  <p className="text-[11px] text-muted-foreground">
                    关闭状态下任何 cli_bridge 调用均会被后端强制拦截。
                  </p>
                </div>
                <Switch
                  id="experimental-cli-switch"
                  data-testid="experimental-cli-switch"
                  checked={settings.enableExperimentalCliBridge}
                  onCheckedChange={(checked) =>
                    void handleRequestToggleCliBridge(checked)
                  }
                />
              </div>
            </CardContent>
          </Card>
        </TabsContent>

        {/* Tab 4: Application Updates (Online + Offline Signed Package) */}
        <TabsContent value="updates" className="space-y-4">
          <Card>
            <CardHeader className="pb-3">
              <div className="flex flex-wrap items-start justify-between gap-3">
                <div>
                  <CardTitle className="flex items-center gap-2 text-sm">
                    <ShieldCheck className="h-4 w-4 text-emerald-600 dark:text-emerald-400" />
                    应用版本与安全更新
                  </CardTitle>
                  <CardDescription className="mt-1 text-xs">
                    在线更新与离线更新包均强制通过内置 Ed25519
                    公钥验签，升级过程自动保留全部本地数据库、媒体文件与系统凭据。
                  </CardDescription>
                </div>

                <Badge
                  variant={
                    updateCheckResult?.available ? "accent" : "secondary"
                  }
                  data-testid="update-status-badge"
                  className="font-mono text-[11px]"
                >
                  {updateCheckResult?.available
                    ? `有新版本 v${updateCheckResult.latestVersion ?? ""}`
                    : "当前版本正常"}
                </Badge>
              </div>
            </CardHeader>

            <CardContent className="space-y-4">
              {/* Version Metadata Bar */}
              <div className="grid grid-cols-1 gap-3 rounded-lg border border-border/80 bg-secondary/25 p-3.5 sm:grid-cols-2">
                <div>
                  <div className="text-[11px] text-muted-foreground">
                    当前安装版本
                  </div>
                  <div
                    data-testid="current-app-version"
                    className="mt-0.5 font-mono text-sm font-semibold text-foreground"
                  >
                    v{appInfo?.appVersion ?? "0.1.0"}
                  </div>
                </div>
                <div>
                  <div className="text-[11px] text-muted-foreground">
                    上次检查时间
                  </div>
                  <div
                    data-testid="last-update-check-time"
                    className="mt-0.5 text-xs font-medium text-foreground"
                  >
                    {settings.lastUpdateCheckAt
                      ? formatDateTime(settings.lastUpdateCheckAt)
                      : "尚未检查"}
                  </div>
                </div>
              </div>

              {/* Action Buttons */}
              <div className="flex flex-wrap items-center gap-2">
                <Button
                  type="button"
                  size="sm"
                  disabled={checkingUpdate}
                  onClick={() => void handleCheckUpdates()}
                  data-testid="check-updates-btn"
                  className="h-9 gap-1.5 text-xs"
                >
                  {checkingUpdate ? (
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  ) : (
                    <RefreshCw className="h-3.5 w-3.5" />
                  )}
                  检查更新
                </Button>

                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  disabled={checkingUpdate}
                  onClick={() => void handleOfflineZipUpdate()}
                  data-testid="offline-update-zip-btn"
                  className="h-9 gap-1.5 text-xs"
                >
                  <PackageOpen className="h-3.5 w-3.5" />
                  从本地更新包升级（.zip）
                </Button>
              </div>

              {/* Skipped Version Info */}
              {settings.skippedUpdateVersion && (
                <Alert variant="default" data-testid="skipped-version-banner">
                  <AlertDescription className="flex flex-wrap items-center justify-between gap-2 text-xs">
                    <span>
                      已跳过版本{" "}
                      <span className="font-mono font-semibold">
                        v{settings.skippedUpdateVersion}
                      </span>
                      （启动静默检查将不再提醒该版本）
                    </span>
                    <Button
                      type="button"
                      variant="outline"
                      size="sm"
                      disabled={clearingSkipped}
                      onClick={() => void handleClearSkippedVersion()}
                      data-testid="clear-skipped-version-btn"
                      className="h-7 px-2.5 text-xs"
                    >
                      {clearingSkipped ? "清除中..." : "清除跳过"}
                    </Button>
                  </AlertDescription>
                </Alert>
              )}

              {/* Latest Check Result or Error Card */}
              {updateError && (
                <Alert
                  variant="destructive"
                  data-testid="update-check-error-alert"
                >
                  <XCircle />
                  <div className="space-y-0.5">
                    <AlertTitle className="text-xs">更新检查失败</AlertTitle>
                    <AlertDescription className="text-[11px]">
                      {updateError}
                    </AlertDescription>
                  </div>
                </Alert>
              )}

              {updateCheckResult && !updateError && (
                <Alert
                  variant={updateCheckResult.available ? "accent" : "success"}
                  data-testid="update-check-result-card"
                >
                  {updateCheckResult.available ? (
                    <HardDriveDownload />
                  ) : (
                    <CheckCircle2 />
                  )}
                  <div className="flex flex-1 flex-wrap items-center justify-between gap-2">
                    <div className="space-y-0.5">
                      <AlertTitle className="text-xs">
                        {updateCheckResult.available
                          ? `发现可安装版本 v${updateCheckResult.latestVersion ?? ""}`
                          : "当前已是最新版本"}
                      </AlertTitle>
                      <AlertDescription className="text-[11px]">
                        {updateCheckResult.message}
                      </AlertDescription>
                    </div>
                    {updateCheckResult.available && (
                      <Button
                        type="button"
                        size="sm"
                        onClick={() => setUpdateDialogOpen(true)}
                        data-testid="open-update-dialog-btn"
                        className="h-7 shrink-0 text-xs"
                      >
                        查看并更新
                      </Button>
                    )}
                  </div>
                </Alert>
              )}

              <Separator />

              {/* Auto-check on Startup Switch */}
              <div className="flex items-center justify-between gap-4 rounded-lg border border-border/80 bg-secondary/20 p-3.5">
                <div className="space-y-0.5">
                  <Label
                    htmlFor="auto-check-updates-switch"
                    className="text-xs font-semibold"
                  >
                    启动时自动检查更新
                  </Label>
                  <p className="text-[11px] text-muted-foreground">
                    启动约 3 秒后在后台静默检查，失败不报错，有新版本时仅显示低调角标，不打断工作流。
                  </p>
                </div>
                <Switch
                  id="auto-check-updates-switch"
                  data-testid="auto-check-updates-switch"
                  checked={settings.autoCheckUpdates}
                  onCheckedChange={(checked) =>
                    void handleToggleAutoCheckUpdates(checked)
                  }
                />
              </div>

              {/* Custom Update Endpoint Form */}
              <form
                onSubmit={(e) => void handleSaveUpdateEndpoint(e)}
                className="space-y-2"
              >
                <Label htmlFor="update-endpoint-input" className="text-xs">
                  自定义更新源 URL（可选，留空使用官方默认源）
                </Label>
                <div className="flex flex-wrap items-center gap-2">
                  <Input
                    id="update-endpoint-input"
                    data-testid="update-endpoint-input"
                    value={updateEndpointDraft}
                    onChange={(e) => {
                      setUpdateEndpointDraft(e.target.value);
                      if (endpointValidationError) {
                        setEndpointValidationError(
                          validateEndpointUrl(e.target.value)
                        );
                      }
                    }}
                    placeholder={DEFAULT_UPDATE_ENDPOINT}
                    className="h-9 flex-1 font-mono text-xs"
                  />
                  <Button
                    type="submit"
                    size="sm"
                    disabled={savingUpdateEndpoint}
                    data-testid="save-update-endpoint-btn"
                    className="h-9 gap-1.5 text-xs"
                  >
                    {savingUpdateEndpoint ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <Save className="h-3.5 w-3.5" />
                    )}
                    保存更新源
                  </Button>
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    disabled={savingUpdateEndpoint}
                    onClick={() => void handleResetUpdateEndpoint()}
                    data-testid="reset-update-endpoint-btn"
                    className="h-9 gap-1 text-xs"
                  >
                    <RotateCcw className="h-3.5 w-3.5" />
                    恢复默认
                  </Button>
                </div>
                {endpointValidationError ? (
                  <p
                    data-testid="update-endpoint-error"
                    className="text-[11px] text-destructive"
                  >
                    {endpointValidationError}
                  </p>
                ) : (
                  <p className="text-[11px] text-muted-foreground">
                    仅支持 <code className="font-mono">https://</code>{" "}
                    更新源（本地调试允许{" "}
                    <code className="font-mono">http://127.0.0.1</code> 或{" "}
                    <code className="font-mono">http://localhost</code>
                    ）；无论使用何种镜像源，安装前均会强制校验内置 Ed25519 签名。
                  </p>
                )}
              </form>
            </CardContent>
          </Card>
        </TabsContent>
      </Tabs>

      {/* Provider Editor Dialog */}
      <ProviderEditorDialog
        open={editorOpen}
        onOpenChange={setEditorOpen}
        editingProvider={editingProvider}
        enableExperimentalCliBridge={settings.enableExperimentalCliBridge}
        onSaved={() => void refreshProviders()}
      />

      {/* Experimental CLI Bridge Compliance Confirmation Dialog */}
      <Dialog open={cliConfirmOpen} onOpenChange={setCliConfirmOpen}>
        <DialogContent data-testid="cli-bridge-confirm-dialog" className="max-w-md">
          <DialogHeader>
            <DialogTitle className="flex items-center gap-2">
              <ShieldAlert className="h-4 w-4 text-amber-600" />
              确认启用实验性 cli_bridge
            </DialogTitle>
            <DialogDescription asChild>
              <div className="space-y-2 pt-1 text-xs leading-relaxed text-muted-foreground">
                <p>
                  启用后，OrigiCue 将允许通过直接进程调用方式执行您在 Provider
                  中指定的本地可执行文件。
                </p>
                <p>
                  请确认您仅将其用于合法授权的官方 CLI 或本地开源模型工具，绝不违反任何第三方服务条款。
                </p>
              </div>
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={() => setCliConfirmOpen(false)}
            >
              保持关闭
            </Button>
            <Button
              type="button"
              size="sm"
              onClick={() => void handleConfirmEnableCliBridge()}
              data-testid="confirm-enable-cli-btn"
            >
              我已知晓风险并启用
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}
