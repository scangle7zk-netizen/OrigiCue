import * as React from "react";
import { useTauriEvent } from "@/hooks/use-tauri-event";
import { useThemeSync } from "@/hooks/use-theme";
import { formatIpcError, ipc } from "@/lib/ipc";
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
  updatedAt: new Date(0).toISOString(),
};

const FALLBACK_FFMPEG: FfmpegStatus = {
  available: false,
  version: null,
  ffmpegPath: null,
  ffprobePath: null,
  source: "unavailable",
};

export interface AppStoreValue {
  appInfo: AppInfo | null;
  settings: AppSettings;
  providers: ProviderConfig[];
  ffmpegStatus: FfmpegStatus;
  inboxCount: number;
  resolvedTheme: "light" | "dark";
  loading: boolean;
  error: string | null;
  refreshAll: () => Promise<void>;
  refreshSettings: () => Promise<AppSettings | null>;
  refreshProviders: () => Promise<ProviderConfig[]>;
  refreshFfmpeg: (forceRefresh?: boolean) => Promise<FfmpegStatus>;
  refreshInboxCount: () => Promise<number>;
  setInboxCount: (count: number) => void;
  updateSettings: (payload: UpdateSettingsPayload) => Promise<AppSettings>;
  setThemeLocal: (theme: ThemeMode) => void;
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
      refreshAll,
      refreshSettings,
      refreshProviders,
      refreshFfmpeg,
      refreshInboxCount,
      setInboxCount,
      updateSettings,
      setThemeLocal,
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
      refreshAll,
      refreshSettings,
      refreshProviders,
      refreshFfmpeg,
      refreshInboxCount,
      updateSettings,
      setThemeLocal,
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
