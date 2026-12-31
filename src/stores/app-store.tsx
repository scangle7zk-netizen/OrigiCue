import * as React from "react";
import { useTauriEvent } from "@/hooks/use-tauri-event";
import { useThemeSync } from "@/hooks/use-theme";
import { formatIpcError, ipc, isTauriRuntime } from "@/lib/ipc";
import {
  BUILTIN_PROVIDER_IDS,
  DEFAULT_GLOBAL_SHORTCUT,
  DEFAULT_VIDEO_KEYFRAME_COUNT,
  IPC_EVENTS,
  MAX_VIDEO_DURATION_SEC,
  MAX_VIDEO_SIZE_MB,
  type AppInfo,
  type AppSettings,
  type FfmpegStatus,
  type ProviderConfig,
  type ThemeMode,
  type UiMode,
  type UpdateCheckResult,
  type UpdateSettingsPayload,
} from "@/types";

const FALLBACK_SETTINGS: AppSettings = {
  imageProviderId: BUILTIN_PROVIDER_IDS.MOCK,
  imageModel: "mock-v1",
  videoProviderId: BUILTIN_PROVIDER_IDS.MOCK,
  videoModel: "mock-v1",
  defaultStyleBias: "PHOTOREALISTIC",
  maxVideoSizeMb: MAX_VIDEO_SIZE_MB,
  maxVideoDurationSec: MAX_VIDEO_DURATION_SEC,
  videoKeyframeCount: DEFAULT_VIDEO_KEYFRAME_COUNT,
  ffmpegCustomPath: null,
  minimizeToTrayOnClose: true,
  globalShortcut: DEFAULT_GLOBAL_SHORTCUT,
  theme: "system",
  defaultProjectId: null,
  enableExperimentalCliBridge: false,
  defaultOrganizeProviderId: BUILTIN_PROVIDER_IDS.MOCK,
  defaultOrganizeModel: "mock-v1",
  dropzoneEnabled: false,
  uiMode: "standard",
  autoCheckUpdates: true,
  updateEndpointUrl: null,
  skippedUpdateVersion: null,
  lastUpdateCheckAt: null,
  knowledgeCtrlDragSelect: true,
  knowledgeShiftRangeSelect: true,
  knowledgeQuickTrashVisible: false,
  updatedAt: new Date(0).toISOString(),
};

const FALLBACK_FFMPEG: FfmpegStatus = {
  available: false,
  version: null,
  ffmpegPath: null,
  ffprobePath: null,
  source: "unavailable",
};

export interface CheckUpdatesOptions {
  endpointOverride?: string;
  includeSkipped?: boolean;
  silent?: boolean;
}

export interface AppStoreValue {
  appInfo: AppInfo | null;
  settings: AppSettings;
  providers: ProviderConfig[];
  ffmpegStatus: FfmpegStatus;
  inboxCount: number;
  resolvedTheme: "light" | "dark";
  loading: boolean;
  error: string | null;
  // In-app updater state
  updateCheckResult: UpdateCheckResult | null;
  updateDialogOpen: boolean;
  setUpdateDialogOpen: (open: boolean) => void;
  checkingUpdate: boolean;
  updateError: string | null;
  checkForUpdates: (
    options?: CheckUpdatesOptions
  ) => Promise<UpdateCheckResult | null>;
  prepareOfflineUpdate: (zipPath: string) => Promise<UpdateCheckResult>;
  skipUpdateVersion: (version: string | null) => Promise<AppSettings>;
  // Existing actions
  refreshAll: () => Promise<void>;
  refreshSettings: () => Promise<AppSettings | null>;
  refreshProviders: () => Promise<ProviderConfig[]>;
  refreshFfmpeg: (forceRefresh?: boolean) => Promise<FfmpegStatus>;
  refreshInboxCount: () => Promise<number>;
  setInboxCount: (count: number) => void;
  updateSettings: (payload: UpdateSettingsPayload) => Promise<AppSettings>;
  setThemeLocal: (theme: ThemeMode) => void;
  setUiModeLocal: (uiMode: UiMode) => void;
  toggleUiMode: () => Promise<UiMode>;
}

const AppStoreContext = React.createContext<AppStoreValue | null>(null);

export function AppStoreProvider({ children }: { children: React.ReactNode }) {
  const [appInfo, setAppInfo] = React.useState<AppInfo | null>(null);
  const [settings, setSettings] = React.useState<AppSettings>(FALLBACK_SETTINGS);
  const [providers, setProviders] = React.useState<ProviderConfig[]>([]);
  const [ffmpegStatus, setFfmpegStatus] =
    React.useState<FfmpegStatus>(FALLBACK_FFMPEG);
  const [inboxCount, setInboxCount] = React.useState<number>(0);
  const [loading, setLoading] = React.useState<boolean>(true);
  const [error, setError] = React.useState<string | null>(null);

  // In-app updater state
  const [updateCheckResult, setUpdateCheckResult] =
    React.useState<UpdateCheckResult | null>(null);
  const [updateDialogOpen, setUpdateDialogOpen] =
    React.useState<boolean>(false);
  const [checkingUpdate, setCheckingUpdate] = React.useState<boolean>(false);
  const [updateError, setUpdateError] = React.useState<string | null>(null);
  const startupUpdateCheckedRef = React.useRef<boolean>(false);

  const resolvedTheme = useThemeSync(settings.theme);

  const refreshSettings = React.useCallback(async () => {
    try {
      const next = await ipc.getSettings();
      setSettings(next);
      return next;
    } catch (err) {
      setError(formatIpcError(err));
      return null;
    }
  }, []);

  const refreshProviders = React.useCallback(async () => {
    try {
      const list = await ipc.listProviders();
      setProviders(list);
      return list;
    } catch (err) {
      setError(formatIpcError(err));
      return [];
    }
  }, []);

  const refreshFfmpeg = React.useCallback(async (forceRefresh = false) => {
    try {
      const status = await ipc.probeFfmpeg(forceRefresh);
      setFfmpegStatus(status);
      return status;
    } catch (err) {
      setError(formatIpcError(err));
      return FALLBACK_FFMPEG;
    }
  }, []);

  const refreshInboxCount = React.useCallback(async () => {
    if (typeof ipc.listKnowledgeItems !== "function") {
      return 0;
    }
    try {
      const res = await ipc.listKnowledgeItems({ status: "inbox", limit: 1 });
      if (res && typeof res.inboxCount === "number") {
        setInboxCount(res.inboxCount);
        return res.inboxCount;
      }
      return 0;
    } catch {
      return 0;
    }
  }, []);

  const refreshAll = React.useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [infoRes, settingsRes, providersRes] = await Promise.allSettled([
        ipc.getAppInfo(),
        ipc.getSettings(),
        ipc.listProviders(),
      ]);

      if (infoRes.status === "fulfilled" && infoRes.value) {
        setAppInfo(infoRes.value);
        setFfmpegStatus(infoRes.value.ffmpegStatus);
      }
      if (settingsRes.status === "fulfilled" && settingsRes.value) {
        setSettings(settingsRes.value);
      }
      if (providersRes.status === "fulfilled" && providersRes.value) {
        setProviders(providersRes.value);
      }

      if (infoRes.status === "rejected") {
        const probeRes = await ipc.probeFfmpeg(false).catch(() => null);
        if (probeRes) setFfmpegStatus(probeRes);
      }

      void refreshInboxCount();
    } catch (err) {
      setError(formatIpcError(err));
    } finally {
      setLoading(false);
    }
  }, [refreshInboxCount]);

  React.useEffect(() => {
    void refreshAll();
  }, [refreshAll]);

  const checkForUpdates = React.useCallback(
    async (
      options?: CheckUpdatesOptions
    ): Promise<UpdateCheckResult | null> => {
      if (typeof ipc.checkForUpdates !== "function") {
        return null;
      }
      const silent = Boolean(options?.silent);
      if (!silent) {
        setCheckingUpdate(true);
        setUpdateError(null);
      }
      try {
        const result = await ipc.checkForUpdates(
          options?.endpointOverride,
          options?.includeSkipped ?? false
        );
        setUpdateCheckResult(result);
        setSettings((prev) => ({
          ...prev,
          lastUpdateCheckAt: result.checkedAt ?? prev.lastUpdateCheckAt,
        }));
        if (!silent) {
          setUpdateError(null);
        }
        return result;
      } catch (err) {
        if (!silent) {
          const msg = formatIpcError(err);
          setUpdateError(msg);
          throw err;
        }
        // Background startup check must fail silently without disturbing the user
        return null;
      } finally {
        if (!silent) {
          setCheckingUpdate(false);
        }
      }
    },
    []
  );

  const prepareOfflineUpdate = React.useCallback(
    async (zipPath: string): Promise<UpdateCheckResult> => {
      setCheckingUpdate(true);
      setUpdateError(null);
      try {
        const result = await ipc.prepareOfflineUpdatePackage(zipPath);
        setUpdateCheckResult(result);
        setUpdateDialogOpen(true);
        return result;
      } catch (err) {
        const msg = formatIpcError(err);
        setUpdateError(msg);
        throw err;
      } finally {
        setCheckingUpdate(false);
      }
    },
    []
  );

  const skipUpdateVersion = React.useCallback(
    async (version: string | null): Promise<AppSettings> => {
      const updated = await ipc.skipUpdateVersion(version);
      setSettings(updated);
      setUpdateCheckResult((prev) => {
        if (!prev) return prev;
        const isSkipped = Boolean(
          version && prev.latestVersion && prev.latestVersion === version
        );
        return {
          ...prev,
          skipped: isSkipped,
        };
      });
      return updated;
    },
    []
  );

  // Silent background update check ~3s after launch (Tauri runtime only, never forces a modal)
  React.useEffect(() => {
    if (loading || startupUpdateCheckedRef.current) return;
    if (!isTauriRuntime() || !settings.autoCheckUpdates) return;

    startupUpdateCheckedRef.current = true;
    const timer = window.setTimeout(() => {
      void checkForUpdates({ includeSkipped: false, silent: true });
    }, 3000);

    return () => {
      window.clearTimeout(timer);
    };
  }, [loading, settings.autoCheckUpdates, checkForUpdates]);

  // Synchronize theme / shortcut / tray / dropzone changes emitted from other windows
  useTauriEvent(IPC_EVENTS.SETTINGS_CHANGED, (payload) => {
    setSettings((prev) => ({
      ...prev,
      theme: payload.theme,
      globalShortcut: payload.globalShortcut,
      minimizeToTrayOnClose: payload.minimizeToTrayOnClose,
      dropzoneEnabled:
        typeof payload.dropzoneEnabled === "boolean"
          ? payload.dropzoneEnabled
          : prev.dropzoneEnabled,
      uiMode: payload.uiMode ?? prev.uiMode,
    }));
  });

  // Keep sidebar inbox badge fresh across windows
  useTauriEvent(IPC_EVENTS.KNOWLEDGE_CHANGED, () => {
    void refreshInboxCount();
  });

  useTauriEvent(IPC_EVENTS.DROPZONE_CAPTURED, () => {
    void refreshInboxCount();
  });

  const updateSettings = React.useCallback(
    async (payload: UpdateSettingsPayload) => {
      const updated = await ipc.updateSettings(payload);
      setSettings(updated);
      return updated;
    },
    []
  );

  const setThemeLocal = React.useCallback((theme: ThemeMode) => {
    setSettings((prev) => ({ ...prev, theme }));
  }, []);

  const setUiModeLocal = React.useCallback((uiMode: UiMode) => {
    setSettings((prev) => ({ ...prev, uiMode }));
  }, []);

  const toggleUiMode = React.useCallback(async (): Promise<UiMode> => {
    const previousMode: UiMode = settings.uiMode ?? "standard";
    const nextMode: UiMode = previousMode === "minimal" ? "standard" : "minimal";
    setSettings((prev) => ({ ...prev, uiMode: nextMode }));
    try {
      const saved = await ipc.updateSettings({ uiMode: nextMode });
      setSettings(saved);
      return saved.uiMode ?? nextMode;
    } catch (err) {
      setSettings((prev) => ({ ...prev, uiMode: previousMode }));
      throw err;
    }
  }, [settings.uiMode]);

  const value = React.useMemo<AppStoreValue>(
    () => ({
      appInfo,
      settings,
      providers,
      ffmpegStatus,
      inboxCount,
      resolvedTheme,
      loading,
      error,
      updateCheckResult,
      updateDialogOpen,
      setUpdateDialogOpen,
      checkingUpdate,
      updateError,
      checkForUpdates,
      prepareOfflineUpdate,
      skipUpdateVersion,
      refreshAll,
      refreshSettings,
      refreshProviders,
      refreshFfmpeg,
      refreshInboxCount,
      setInboxCount,
      updateSettings,
      setThemeLocal,
      setUiModeLocal,
      toggleUiMode,
    }),
    [
      appInfo,
      settings,
      providers,
      ffmpegStatus,
      inboxCount,
      resolvedTheme,
      loading,
      error,
      updateCheckResult,
      updateDialogOpen,
      checkingUpdate,
      updateError,
      checkForUpdates,
      prepareOfflineUpdate,
      skipUpdateVersion,
      refreshAll,
      refreshSettings,
      refreshProviders,
      refreshFfmpeg,
      refreshInboxCount,
      updateSettings,
      setThemeLocal,
      setUiModeLocal,
      toggleUiMode,
    ]
  );

  return (
    <AppStoreContext.Provider value={value}>
      {children}
    </AppStoreContext.Provider>
  );
}

// eslint-disable-next-line react-refresh/only-export-components
export function useAppStore(): AppStoreValue {
  const ctx = React.useContext(AppStoreContext);
  if (!ctx) {
    throw new Error("useAppStore must be used within an AppStoreProvider");
  }
  return ctx;
}
