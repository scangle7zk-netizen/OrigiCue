import * as React from "react";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/ipc", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@/lib/ipc")>();
  return {
    ...actual,
    listenEvent: vi.fn().mockResolvedValue(() => {}),
    listenFileDrop: vi.fn().mockResolvedValue(() => {}),
    startWindowDragging: vi.fn().mockResolvedValue(undefined),
    pickMediaFilePath: vi.fn().mockResolvedValue(null),
    pickFfmpegExecutablePath: vi.fn().mockResolvedValue(null),
    pickExportSavePath: vi.fn().mockResolvedValue(null),
    pickUpdatePackageZipPath: vi.fn().mockResolvedValue(null),
    pickBoardMapPngSavePath: vi.fn().mockResolvedValue(null),
    ipc: {
      getAppInfo: vi.fn(),
      showWindow: vi.fn(),
      hideWindow: vi.fn(),
      openDataDir: vi.fn(),
      revealMediaInExplorer: vi.fn(),
      checkClipboardMedia: vi.fn(),
      openExternalUrl: vi.fn(),
      setDropzoneVisible: vi.fn(),
      getDropzoneVisible: vi.fn(),
      getSettings: vi.fn(),
      updateSettings: vi.fn(),
      listProviders: vi.fn(),
      upsertProvider: vi.fn(),
      deleteProvider: vi.fn(),
      setProviderApiKey: vi.fn(),
      clearProviderApiKey: vi.fn(),
      listProjects: vi.fn(),
      getProject: vi.fn(),
      createProject: vi.fn(),
      updateProject: vi.fn(),
      deleteProject: vi.fn(),
      exportProject: vi.fn(),
      listPrompts: vi.fn(),
      getPrompt: vi.fn(),
      createPrompt: vi.fn(),
      updatePrompt: vi.fn(),
      deletePrompt: vi.fn(),
      createPromptVersion: vi.fn(),
      rollbackPromptVersion: vi.fn(),
      saveReverseToProject: vi.fn(),
      probeFfmpeg: vi.fn(),
      importMediaFile: vi.fn(),
      importMediaFromClipboard: vi.fn(),
      preprocessVideo: vi.fn(),
      inspectMedia: vi.fn(),
      testProviderConnection: vi.fn(),
      listProviderModels: vi.fn(),
      runReverseAnalysis: vi.fn(),
      refineReverseAnalysis: vi.fn(),
      cancelReverseAnalysis: vi.fn(),
      prepareClipboardBridgePackage: vi.fn(),
      parseClipboardBridgeResponse: vi.fn(),
      listKnowledgeItems: vi.fn(),
      getKnowledgeItem: vi.fn(),
      createKnowledgeItem: vi.fn(),
      updateKnowledgeItem: vi.fn(),
      deleteKnowledgeItem: vi.fn(),
      batchUpdateKnowledgeItems: vi.fn(),
      listKnowledgeCategories: vi.fn(),
      upsertKnowledgeCategory: vi.fn(),
      reorderKnowledgeCategories: vi.fn(),
      deleteKnowledgeCategory: vi.fn(),
      listKnowledgeTags: vi.fn(),
      renameKnowledgeTag: vi.fn(),
      mergeKnowledgeTags: vi.fn(),
      deleteKnowledgeTag: vi.fn(),
      saveReverseToKnowledge: vi.fn(),
      saveKnowledgeToProject: vi.fn(),
      exportKnowledge: vi.fn(),
      fetchLinkMetadata: vi.fn(),
      organizeKnowledgeItem: vi.fn(),
      batchOrganizeKnowledge: vi.fn(),
      cancelKnowledgeOrganize: vi.fn(),
      undoKnowledgeOrganize: vi.fn(),
      prepareClipboardOrganizePackage: vi.fn(),
      parseClipboardOrganizeResponse: vi.fn(),
      checkForUpdates: vi.fn(),
      prepareOfflineUpdatePackage: vi.fn(),
      downloadUpdate: vi.fn(),
      installDownloadedUpdate: vi.fn(),
      cancelUpdateDownload: vi.fn(),
      skipUpdateVersion: vi.fn(),
      listBoardTemplates: vi.fn(),
      listBoards: vi.fn(),
      getBoard: vi.fn(),
      createBoard: vi.fn(),
      updateBoard: vi.fn(),
      deleteBoard: vi.fn(),
      exportBoard: vi.fn(),
      listBoardItems: vi.fn(),
      getBoardItem: vi.fn(),
      createBoardItem: vi.fn(),
      updateBoardItem: vi.fn(),
      deleteBoardItem: vi.fn(),
      patchBoardItemField: vi.fn(),
      linkBoardItemKnowledge: vi.fn(),
      listBoardMaps: vi.fn(),
      getBoardMap: vi.fn(),
      createBoardMap: vi.fn(),
      updateBoardMap: vi.fn(),
      deleteBoardMap: vi.fn(),
      upsertBoardMapNode: vi.fn(),
      deleteBoardMapNode: vi.fn(),
      batchUpdateBoardMapLayout: vi.fn(),
      upsertBoardMapEdge: vi.fn(),
      deleteBoardMapEdge: vi.fn(),
      saveBoardMapPng: vi.fn(),
      aiGenerateBoardSchema: vi.fn(),
      aiGenerateBoardMap: vi.fn(),
      cancelBoardAiGeneration: vi.fn(),
      prepareClipboardBoardAiPackage: vi.fn(),
      parseClipboardBoardAiResponse: vi.fn(),
      applyGeneratedBoardMap: vi.fn(),
    },
  };
});

import { MainLayout } from "@/components/layout/MainLayout";
import { UpdateAvailableDialog } from "@/components/updater/UpdateAvailableDialog";
import { ToastProvider } from "@/hooks/use-toast";
import {
  ipc,
  listenEvent,
  listenFileDrop,
  pickUpdatePackageZipPath,
} from "@/lib/ipc";
import { SettingsPage } from "@/pages/SettingsPage";
import { AppStoreProvider, useAppStore } from "@/stores/app-store";
import {
  IPC_EVENTS,
  type IpcError,
  type UpdateProgressEvent,
  type UpdateReadyInfo,
} from "@/types";
import {
  FFMPEG_UNAVAILABLE,
  MOCK_APP_INFO,
  MOCK_KNOWLEDGE_CATEGORIES,
  MOCK_KNOWLEDGE_LIST_RESULT,
  MOCK_KNOWLEDGE_TAGS,
  MOCK_PROJECT_SUMMARY,
  MOCK_PROVIDERS,
  MOCK_SETTINGS,
  MOCK_UPDATE_CHECK_AVAILABLE,
  MOCK_UPDATE_CHECK_OFFLINE_AVAILABLE,
  MOCK_UPDATE_CHECK_UP_TO_DATE,
  MOCK_UPDATE_READY_INFO,
} from "./fixtures";

function renderWithStore(
  ui: React.ReactElement,
  initialEntries: string[] = ["/"]
) {
  return render(
    <ToastProvider>
      <AppStoreProvider>
        <MemoryRouter initialEntries={initialEntries}>{ui}</MemoryRouter>
      </AppStoreProvider>
    </ToastProvider>
  );
}

/** Test helper inside MainLayout outlet to invoke silent startup check without forced modal. */
function SilentCheckTrigger() {
  const { checkForUpdates } = useAppStore();
  return (
    <button
      type="button"
      data-testid="trigger-silent-update-check"
      onClick={() => void checkForUpdates({ includeSkipped: false, silent: true })}
    >
      触发静默检查
    </button>
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(listenEvent).mockResolvedValue(() => {});
  vi.mocked(listenFileDrop).mockResolvedValue(() => {});
  vi.mocked(pickUpdatePackageZipPath).mockResolvedValue(null);
  vi.mocked(ipc.getAppInfo).mockResolvedValue(MOCK_APP_INFO);
  vi.mocked(ipc.getSettings).mockResolvedValue(MOCK_SETTINGS);
  vi.mocked(ipc.listProviders).mockResolvedValue(MOCK_PROVIDERS);
  vi.mocked(ipc.probeFfmpeg).mockResolvedValue(FFMPEG_UNAVAILABLE);
  vi.mocked(ipc.listProjects).mockResolvedValue([MOCK_PROJECT_SUMMARY]);
  vi.mocked(ipc.listPrompts).mockResolvedValue([]);
  vi.mocked(ipc.listKnowledgeItems).mockResolvedValue(
    MOCK_KNOWLEDGE_LIST_RESULT
  );
  vi.mocked(ipc.listKnowledgeCategories).mockResolvedValue(
    MOCK_KNOWLEDGE_CATEGORIES
  );
  vi.mocked(ipc.listKnowledgeTags).mockResolvedValue(MOCK_KNOWLEDGE_TAGS);
  vi.mocked(ipc.checkForUpdates).mockResolvedValue(
    MOCK_UPDATE_CHECK_UP_TO_DATE
  );
  vi.mocked(ipc.prepareOfflineUpdatePackage).mockResolvedValue(
    MOCK_UPDATE_CHECK_OFFLINE_AVAILABLE
  );
  vi.mocked(ipc.downloadUpdate).mockResolvedValue(MOCK_UPDATE_READY_INFO);
  vi.mocked(ipc.installDownloadedUpdate).mockResolvedValue(undefined);
  vi.mocked(ipc.cancelUpdateDownload).mockResolvedValue(true);
  vi.mocked(ipc.skipUpdateVersion).mockImplementation(async (version) => ({
    ...MOCK_SETTINGS,
    skippedUpdateVersion: version ?? null,
  }));
  vi.mocked(ipc.updateSettings).mockImplementation(async (payload) => ({
    ...MOCK_SETTINGS,
    ...payload,
  }));
});

describe("SettingsPage - 应用更新标签页", () => {
  it("displays dynamic appVersion, toggles autoCheckUpdates, validates/saves/resets custom endpoint, checks updates, imports offline zip, and clears skipped version", async () => {
    const user = userEvent.setup();

    vi.mocked(ipc.getAppInfo).mockResolvedValue({
      ...MOCK_APP_INFO,
      appVersion: "0.2.3",
    });
    vi.mocked(ipc.getSettings).mockResolvedValue({
      ...MOCK_SETTINGS,
      skippedUpdateVersion: "0.2.4",
    });

    renderWithStore(<SettingsPage />);

    // Open "应用更新" tab
    const updatesTab = await screen.findByTestId("settings-tab-updates");
    await user.click(updatesTab);

    // 1. Dynamic app version from appInfo
    await waitFor(() => {
      expect(screen.getByTestId("current-app-version")).toHaveTextContent(
        "v0.2.3"
      );
    });
    expect(screen.getByTestId("update-status-badge")).toHaveTextContent(
      "当前版本正常"
    );

    // 2. Skipped version banner + clear skipped version
    expect(screen.getByTestId("skipped-version-banner")).toHaveTextContent(
      "v0.2.4"
    );
    await user.click(screen.getByTestId("clear-skipped-version-btn"));
    await waitFor(() => {
      expect(ipc.skipUpdateVersion).toHaveBeenCalledWith(null);
    });
    await waitFor(() => {
      expect(
        screen.queryByTestId("skipped-version-banner")
      ).not.toBeInTheDocument();
    });

    // 3. Toggle autoCheckUpdates switch
    const autoSwitch = screen.getByTestId("auto-check-updates-switch");
    expect(autoSwitch).toHaveAttribute("aria-checked", "true");
    await user.click(autoSwitch);
    await waitFor(() => {
      expect(ipc.updateSettings).toHaveBeenCalledWith({
        autoCheckUpdates: false,
      });
    });

    // 4. Custom endpoint validation rejects public http://
    const endpointInput = screen.getByTestId("update-endpoint-input");
    await user.type(endpointInput, "http://public-mirror.example.com/latest.json");
    await user.click(screen.getByTestId("save-update-endpoint-btn"));
    expect(await screen.findByTestId("update-endpoint-error")).toHaveTextContent(
      "https://"
    );
    expect(ipc.updateSettings).not.toHaveBeenCalledWith({
      updateEndpointUrl: "http://public-mirror.example.com/latest.json",
    });

    // Valid https:// saves cleanly, and reset restores null
    await user.clear(endpointInput);
    await user.type(endpointInput, "https://mirror.origicue.example.com/latest.json");
    await user.click(screen.getByTestId("save-update-endpoint-btn"));
    await waitFor(() => {
      expect(ipc.updateSettings).toHaveBeenCalledWith({
        updateEndpointUrl: "https://mirror.origicue.example.com/latest.json",
      });
    });

    await user.click(screen.getByTestId("reset-update-endpoint-btn"));
    await waitFor(() => {
      expect(ipc.updateSettings).toHaveBeenCalledWith({
        updateEndpointUrl: null,
      });
    });

    // 5. Manual check for updates -> shows result card
    vi.mocked(ipc.checkForUpdates).mockResolvedValueOnce(
      MOCK_UPDATE_CHECK_AVAILABLE
    );
    await user.click(screen.getByTestId("check-updates-btn"));
    await waitFor(() => {
      expect(ipc.checkForUpdates).toHaveBeenCalledWith(undefined, true);
    });
    expect(
      await screen.findByTestId("update-check-result-card")
    ).toHaveTextContent("v0.1.1");
    expect(screen.getByTestId("open-update-dialog-btn")).toBeInTheDocument();

    // 6. Import offline .zip package
    vi.mocked(pickUpdatePackageZipPath).mockResolvedValueOnce(
      "C:\\Downloads\\OrigiCue_0.1.1_offline.zip"
    );
    await user.click(screen.getByTestId("offline-update-zip-btn"));
    await waitFor(() => {
      expect(ipc.prepareOfflineUpdatePackage).toHaveBeenCalledWith(
        "C:\\Downloads\\OrigiCue_0.1.1_offline.zip"
      );
    });
  });
});

describe("MainLayout - 低调新版本角标（完整版与极简版）", () => {
  it("shows subtle update-available-badge in standard mode without forced modal and opens dialog on click", async () => {
    const user = userEvent.setup();
    vi.mocked(ipc.checkForUpdates).mockResolvedValueOnce(
      MOCK_UPDATE_CHECK_AVAILABLE
    );

    renderWithStore(
      <Routes>
        <Route path="/" element={<MainLayout />}>
          <Route index element={<SilentCheckTrigger />} />
        </Route>
      </Routes>
    );

    await screen.findByTestId("main-layout");
    expect(
      screen.queryByTestId("update-available-badge")
    ).not.toBeInTheDocument();

    // Simulate silent background update discovery
    await user.click(screen.getByTestId("trigger-silent-update-check"));

    const badge = await screen.findByTestId("update-available-badge");
    expect(badge).toHaveTextContent("v0.1.1");
    // Must NOT force open dialog automatically
    expect(
      screen.queryByTestId("update-available-dialog")
    ).not.toBeInTheDocument();

    // Clicking badge opens UpdateAvailableDialog
    await user.click(badge);
    expect(
      await screen.findByTestId("update-available-dialog")
    ).toBeInTheDocument();
  });

  it("shows subtle update-available-badge in minimal mode and hides it when version is skipped", async () => {
    const user = userEvent.setup();
    vi.mocked(ipc.getSettings).mockResolvedValue({
      ...MOCK_SETTINGS,
      uiMode: "minimal",
    });
    vi.mocked(ipc.checkForUpdates).mockResolvedValueOnce(
      MOCK_UPDATE_CHECK_AVAILABLE
    );

    renderWithStore(
      <Routes>
        <Route path="/" element={<MainLayout />}>
          <Route index element={<SilentCheckTrigger />} />
        </Route>
      </Routes>
    );

    expect(await screen.findByTestId("minimal-layout")).toBeInTheDocument();

    await user.click(screen.getByTestId("trigger-silent-update-check"));
    const badge = await screen.findByTestId("update-available-badge");
    expect(badge).toHaveTextContent("v0.1.1");

    // Open dialog and skip this version -> badge disappears
    await user.click(badge);
    expect(
      await screen.findByTestId("update-available-dialog")
    ).toBeInTheDocument();
    await user.click(screen.getByTestId("update-skip-btn"));

    await waitFor(() => {
      expect(ipc.skipUpdateVersion).toHaveBeenCalledWith("0.1.1");
    });
    await waitFor(() => {
      expect(
        screen.queryByTestId("update-available-badge")
      ).not.toBeInTheDocument();
    });
  });
});

describe("UpdateAvailableDialog - 下载进度、取消、就绪重启安装、跳过与验签报错", () => {
  it("streams origicue://update-progress, supports cancel, completes ready install, and calls installDownloadedUpdate", async () => {
    const user = userEvent.setup();

    let progressHandler: ((payload: UpdateProgressEvent) => void) | null = null;
    vi.mocked(listenEvent).mockImplementation(async (eventName, handler) => {
      if (eventName === IPC_EVENTS.UPDATE_PROGRESS) {
        progressHandler = handler as (payload: UpdateProgressEvent) => void;
      }
      return () => {
        if (eventName === IPC_EVENTS.UPDATE_PROGRESS) {
          progressHandler = null;
        }
      };
    });

    let resolveDownload: ((value: UpdateReadyInfo) => void) | null = null;
    vi.mocked(ipc.downloadUpdate).mockImplementation(
      () =>
        new Promise<UpdateReadyInfo>((resolve) => {
          resolveDownload = resolve;
        })
    );

    const onOpenChange = vi.fn();
    renderWithStore(
      <UpdateAvailableDialog
        open={true}
        onOpenChange={onOpenChange}
        result={MOCK_UPDATE_CHECK_AVAILABLE}
      />
    );

    expect(
      await screen.findByTestId("update-available-dialog")
    ).toBeInTheDocument();
    expect(screen.getByTestId("update-source-badge")).toHaveTextContent(
      "在线更新"
    );
    expect(screen.getByTestId("update-version-transition")).toHaveTextContent(
      "v0.1.0"
    );
    expect(screen.getByTestId("update-version-transition")).toHaveTextContent(
      "v0.1.1"
    );
    expect(screen.getByTestId("update-release-notes")).toHaveTextContent(
      "Ed25519"
    );

    // Start download
    await user.click(screen.getByTestId("update-download-btn"));
    await waitFor(() => {
      expect(ipc.downloadUpdate).toHaveBeenCalledTimes(1);
    });
    const issuedRequestId = vi.mocked(ipc.downloadUpdate).mock.calls[0]?.[0];
    expect(typeof issuedRequestId).toBe("string");

    // Emit live progress event
    await waitFor(() => {
      expect(progressHandler).not.toBeNull();
    });
    act(() => {
      progressHandler?.({
        requestId: issuedRequestId!,
        stage: "downloading",
        progress: 65,
        downloadedBytes: 6_500_000,
        totalBytes: 10_000_000,
        message: "正在下载更新包（65%）...",
      });
    });

    expect(screen.getByTestId("update-download-progress")).toHaveTextContent(
      "65%"
    );

    // Clicking cancel invokes cancelUpdateDownload with the active requestId
    await user.click(screen.getByTestId("update-cancel-btn"));
    await waitFor(() => {
      expect(ipc.cancelUpdateDownload).toHaveBeenCalledWith(issuedRequestId);
    });

    // Resolve download -> transitions to ready state
    act(() => {
      resolveDownload?.(MOCK_UPDATE_READY_INFO);
    });

    expect(await screen.findByTestId("update-ready-alert")).toHaveTextContent(
      "100% 保留"
    );
    const installBtn = screen.getByTestId("update-install-btn");
    await user.click(installBtn);

    await waitFor(() => {
      expect(ipc.installDownloadedUpdate).toHaveBeenCalledTimes(1);
    });
  });

  it("displays Chinese signature error alert when downloadUpdate rejects with UPDATE_SIGNATURE_INVALID", async () => {
    const user = userEvent.setup();
    const sigError: IpcError = {
      code: "UPDATE_SIGNATURE_INVALID",
      message:
        "更新包 Ed25519 数字签名校验失败，文件可能已被篡改或签名不匹配，已拒绝安装。",
      details: "signature verification failed",
      retryable: false,
    };
    vi.mocked(ipc.downloadUpdate).mockRejectedValueOnce(sigError);

    renderWithStore(
      <UpdateAvailableDialog
        open={true}
        onOpenChange={() => {}}
        result={MOCK_UPDATE_CHECK_OFFLINE_AVAILABLE}
      />
    );

    expect(
      await screen.findByTestId("update-source-badge")
    ).toHaveTextContent("离线更新包");
    // Offline update hides "skip version" button
    expect(screen.queryByTestId("update-skip-btn")).not.toBeInTheDocument();

    await user.click(screen.getByTestId("update-download-btn"));

    const errAlert = await screen.findByTestId("update-error-alert");
    expect(errAlert).toHaveTextContent("Ed25519 数字签名校验失败");
    expect(screen.getByTestId("update-download-btn")).toHaveTextContent(
      "重试更新"
    );
  });
});
