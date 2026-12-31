import * as React from "react";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router-dom";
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

import { AppRoutes } from "@/App";
import { VariablePlayground } from "@/components/prompts/VariablePlayground";
import {
  buildSideBySideDiff,
  VersionDiffViewer,
} from "@/components/prompts/VersionDiffViewer";
import { ClipboardBridgePanel } from "@/components/reverse/ClipboardBridgePanel";
import { MediaDropzone } from "@/components/reverse/MediaDropzone";
import { ReverseResultPanel } from "@/components/reverse/ReverseResultPanel";
import { ToastProvider } from "@/hooks/use-toast";
import { ipc, listenEvent, listenFileDrop } from "@/lib/ipc";
import { SettingsPage } from "@/pages/SettingsPage";
import { AppStoreProvider } from "@/stores/app-store";
import { BUILTIN_PROVIDER_IDS } from "@/types";
import {
  FFMPEG_UNAVAILABLE,
  MOCK_APP_INFO,
  MOCK_KNOWLEDGE_CATEGORIES,
  MOCK_KNOWLEDGE_LIST_RESULT,
  MOCK_KNOWLEDGE_TAGS,
  MOCK_MEDIA_IMAGE,
  MOCK_PROJECT_SUMMARY,
  MOCK_PROVIDERS,
  MOCK_REFINED_RESULT,
  MOCK_REVERSE_RESULT,
  MOCK_SETTINGS,
  MOCK_VERSIONS,
} from "./fixtures";

function renderWithProviders(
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

beforeEach(() => {
  vi.mocked(listenEvent).mockResolvedValue(() => {});
  vi.mocked(listenFileDrop).mockResolvedValue(() => {});
  vi.mocked(ipc.getAppInfo).mockResolvedValue(MOCK_APP_INFO);
  vi.mocked(ipc.getSettings).mockResolvedValue(MOCK_SETTINGS);
  vi.mocked(ipc.listProviders).mockResolvedValue(MOCK_PROVIDERS);
  vi.mocked(ipc.probeFfmpeg).mockResolvedValue(FFMPEG_UNAVAILABLE);
  vi.mocked(ipc.checkClipboardMedia).mockResolvedValue({
    hasImage: false,
    mediaFilePath: null,
    hasJsonCandidate: false,
    textPreview: null,
  });
  vi.mocked(ipc.listProjects).mockResolvedValue([MOCK_PROJECT_SUMMARY]);
  vi.mocked(ipc.listPrompts).mockResolvedValue([]);
  vi.mocked(ipc.listKnowledgeItems).mockResolvedValue(MOCK_KNOWLEDGE_LIST_RESULT);
  vi.mocked(ipc.listKnowledgeCategories).mockResolvedValue(
    MOCK_KNOWLEDGE_CATEGORIES
  );
  vi.mocked(ipc.listKnowledgeTags).mockResolvedValue(MOCK_KNOWLEDGE_TAGS);
});

describe("VariablePlayground", () => {
  it("detects variables, updates live preview on input, and copies rendered output", async () => {
    const user = userEvent.setup();
    const writeTextSpy = vi
      .spyOn(navigator.clipboard, "writeText")
      .mockResolvedValue(undefined);

    render(
      <VariablePlayground
        promptEn="Cinematic portrait of {{主体}} lit by {{光线}}, emphasizing {{主体}}"
        promptZh=""
        negativePrompt=""
        systemPrompt=""
      />
    );

    expect(screen.getByTestId("variable-playground")).toBeInTheDocument();
    expect(screen.getByTestId("variable-count-badge")).toHaveTextContent(
      "0 / 2 已填"
    );

    await user.type(screen.getByTestId("var-input-主体"), "赛博舞者");
    await user.type(screen.getByTestId("var-input-光线"), "冷暖霓虹侧逆光");

    expect(screen.getByTestId("variable-count-badge")).toHaveTextContent(
      "2 / 2 已填"
    );
    expect(screen.getByTestId("variable-preview-output")).toHaveTextContent(
      "Cinematic portrait of 赛博舞者 lit by 冷暖霓虹侧逆光, emphasizing 赛博舞者"
    );

    await user.click(screen.getByTestId("copy-rendered-prompt-btn"));
    await waitFor(() => {
      expect(writeTextSpy).toHaveBeenCalledWith(
        "Cinematic portrait of 赛博舞者 lit by 冷暖霓虹侧逆光, emphasizing 赛博舞者"
      );
    });
  });
});

describe("VersionDiffViewer", () => {
  it("computes side-by-side diff rows and completes rollback confirmation flow", async () => {
    const user = userEvent.setup();
    const onRollback = vi.fn().mockResolvedValue(undefined);

    const diff = buildSideBySideDiff("line one\nold value", "line one\nnew value");
    expect(diff.addedCount).toBe(1);
    expect(diff.removedCount).toBe(1);

    render(
      <VersionDiffViewer
        versions={MOCK_VERSIONS}
        rollingBack={false}
        onRollback={onRollback}
      />
    );

    expect(screen.getByTestId("version-diff-viewer")).toBeInTheDocument();
    expect(screen.getByTestId("version-item-v2")).toBeInTheDocument();
    expect(screen.getByTestId("version-item-v1")).toBeInTheDocument();
    expect(screen.getByTestId("diff-rows-container")).toBeInTheDocument();
    expect(screen.getByTestId("diff-summary-badges")).toHaveTextContent(
      "新增行"
    );

    // Latest version (v2) should not have a rollback button
    expect(screen.queryByTestId("rollback-v2-btn")).not.toBeInTheDocument();

    // Open rollback confirmation dialog for v1
    await user.click(screen.getByTestId("rollback-v1-btn"));
    expect(screen.getByTestId("rollback-confirm-dialog")).toBeInTheDocument();

    await user.click(screen.getByTestId("confirm-rollback-btn"));
    await waitFor(() => {
      expect(onRollback).toHaveBeenCalledWith(1, "回滚至 v1");
    });
  });
});

describe("MediaDropzone", () => {
  it("shows FFmpeg degraded banner, blocks video drop, and keeps image import enabled", async () => {
    const user = userEvent.setup();
    const onImportPath = vi.fn().mockResolvedValue(undefined);
    const onImportClipboard = vi.fn().mockResolvedValue(undefined);
    const onUnsupportedFile = vi.fn();

    render(
      <MemoryRouter>
        <MediaDropzone
          media={null}
          videoPreprocess={null}
          mediaProgress={null}
          ffmpegStatus={FFMPEG_UNAVAILABLE}
          maxVideoSizeMb={200}
          maxVideoDurationSec={180}
          importing={false}
          preprocessing={false}
          onImportPath={onImportPath}
          onImportClipboard={onImportClipboard}
          onClearMedia={vi.fn()}
          onUnsupportedFile={onUnsupportedFile}
        />
      </MemoryRouter>
    );

    expect(screen.getByTestId("ffmpeg-unavailable-banner")).toHaveTextContent(
      "winget install Gyan.FFmpeg"
    );

    const dropzone = screen.getByTestId("media-dropzone-empty");

    // Dropping a video file while FFmpeg is unavailable must be rejected
    const fakeVideo = Object.assign(new File(["video"], "clip.mp4"), {
      path: "C:\\tmp\\clip.mp4",
    });
    fireEvent.drop(dropzone, { dataTransfer: { files: [fakeVideo] } });
    expect(onUnsupportedFile).toHaveBeenCalledTimes(1);
    expect(onImportPath).not.toHaveBeenCalled();

    // Dropping an image file must still succeed
    const fakeImage = Object.assign(new File(["img"], "photo.png"), {
      path: "C:\\tmp\\photo.png",
    });
    fireEvent.drop(dropzone, { dataTransfer: { files: [fakeImage] } });
    await waitFor(() => {
      expect(onImportPath).toHaveBeenCalledWith("C:\\tmp\\photo.png");
    });

    // Clipboard image button stays active
    await user.click(screen.getByTestId("paste-clipboard-image-btn"));
    expect(onImportClipboard).toHaveBeenCalledTimes(1);
  });
});

describe("ClipboardBridgePanel", () => {
  it("prepares prompt package, detects clipboard JSON, and preserves raw text on parse error", async () => {
    const user = userEvent.setup();
    const onParsedResult = vi.fn();

    vi.mocked(ipc.prepareClipboardBridgePackage).mockResolvedValue({
      promptText: "请按 JSON Schema 输出反推结果",
      mediaAbsolutePath: MOCK_MEDIA_IMAGE.absolutePath,
      copiedToClipboard: true,
      instructions: "请上传原图并粘贴指令",
    });
    vi.mocked(ipc.revealMediaInExplorer).mockResolvedValue(undefined);
    vi.mocked(ipc.checkClipboardMedia).mockResolvedValue({
      hasImage: false,
      mediaFilePath: null,
      hasJsonCandidate: true,
      textPreview: '{"promptEn": "detected json"}',
    });
    vi.mocked(ipc.parseClipboardBridgeResponse).mockRejectedValue({
      code: "PROVIDER_RESPONSE_INVALID",
      message: "模型返回内容无法解析为标准结构化 JSON",
      details: "JSON 语法错误",
      retryable: true,
      rawOutput: "{ broken json payload",
    });

    render(
      <ToastProvider>
        <ClipboardBridgePanel
          media={MOCK_MEDIA_IMAGE}
          contactSheetPath={null}
          styleBias="PHOTOREALISTIC"
          notes="保留自然光"
          providerId={BUILTIN_PROVIDER_IDS.CLIPBOARD}
          onParsedResult={onParsedResult}
        />
      </ToastProvider>
    );

    // Step 1: Prepare instruction package
    await user.click(screen.getByTestId("clipboard-prepare-btn"));
    await waitFor(() => {
      expect(ipc.prepareClipboardBridgePackage).toHaveBeenCalledTimes(1);
      expect(ipc.revealMediaInExplorer).toHaveBeenCalledWith(
        MOCK_MEDIA_IMAGE.relativePath
      );
    });

    // Step 2: Enable auto-monitor -> shows detected JSON banner
    await user.click(screen.getByTestId("clipboard-monitor-switch"));
    expect(
      await screen.findByTestId("clipboard-json-detected-alert")
    ).toBeInTheDocument();

    // Step 3: Paste invalid JSON -> shows error alert AND preserves raw text in textarea
    const textarea = screen.getByTestId(
      "clipboard-response-textarea"
    ) as HTMLTextAreaElement;
    fireEvent.change(textarea, { target: { value: "{ broken json payload" } });
    await user.click(screen.getByTestId("clipboard-parse-btn"));

    expect(
      await screen.findByTestId("clipboard-parse-error")
    ).toBeInTheDocument();
    expect(textarea.value).toBe("{ broken json payload");
    expect(onParsedResult).not.toHaveBeenCalled();
  });
});

describe("ReverseResultPanel", () => {
  it("renders structured result with material tag and submits refinement instruction", async () => {
    const user = userEvent.setup();
    const onRefine = vi.fn().mockResolvedValue(undefined);
    const onSaveClick = vi.fn();

    render(
      <ReverseResultPanel
        result={MOCK_REVERSE_RESULT}
        analyzing={false}
        refining={false}
        history={[
          {
            id: "h-1",
            round: 1,
            instruction: "初始反推",
            createdAt: "2026-12-27T01:00:00Z",
            result: MOCK_REVERSE_RESULT,
          },
          {
            id: "h-2",
            round: 2,
            instruction: "更强调胶片颗粒",
            createdAt: "2026-12-27T01:02:00Z",
            result: MOCK_REFINED_RESULT,
          },
        ]}
        activeHistoryId="h-1"
        onSelectHistory={vi.fn()}
        onRefine={onRefine}
        onSaveClick={onSaveClick}
      />
    );

    expect(screen.getByTestId("reverse-result-panel")).toBeInTheDocument();
    expect(screen.getByTestId("reverse-result-title")).toHaveTextContent(
      MOCK_REVERSE_RESULT.title
    );
    expect(screen.getByTestId("structured-tags-card")).toHaveTextContent(
      "雨后微湿洞石与拉丝玻璃质感"
    );
    expect(screen.getByTestId("target-presets-card")).toBeInTheDocument();
    expect(screen.getByTestId("refinement-history-bar")).toBeInTheDocument();

    const refineInput = screen.getByTestId("refinement-input");
    await user.type(refineInput, "增强胶片颗粒与暗部细节");
    await user.click(screen.getByTestId("refinement-submit-btn"));

    await waitFor(() => {
      expect(onRefine).toHaveBeenCalledWith("增强胶片颗粒与暗部细节");
    });

    await user.click(screen.getByTestId("save-reverse-to-project-btn"));
    expect(onSaveClick).toHaveBeenCalledTimes(1);
  });
});

describe("SettingsPage", () => {
  it("protects builtin providers, saves API key safely, tests connection, and gates cli_bridge with confirmation", async () => {
    const user = userEvent.setup();
    vi.mocked(ipc.setProviderApiKey).mockResolvedValue({
      providerId: BUILTIN_PROVIDER_IDS.GEMINI,
      hasApiKey: true,
      maskedApiKey: "AIza••••9999",
    });
    vi.mocked(ipc.testProviderConnection).mockResolvedValue({
      providerId: BUILTIN_PROVIDER_IDS.MOCK,
      providerKind: "mock",
      model: "mock-v1",
      ok: true,
      latencyMs: 5,
      message: "内置 Mock 演示引擎就绪",
      details: null,
    });
    vi.mocked(ipc.deleteProvider).mockResolvedValue(undefined);
    vi.mocked(ipc.updateSettings).mockResolvedValue({
      ...MOCK_SETTINGS,
      enableExperimentalCliBridge: true,
    });

    renderWithProviders(<SettingsPage />, ["/settings"]);

    // Wait for provider list to populate from AppStoreProvider
    expect(
      await screen.findByTestId(`provider-card-${BUILTIN_PROVIDER_IDS.MOCK}`)
    ).toBeInTheDocument();
    expect(
      screen.getByTestId(`provider-card-${BUILTIN_PROVIDER_IDS.GEMINI}`)
    ).toBeInTheDocument();

    // Built-in providers cannot be deleted, custom provider can
    expect(
      screen.getByTestId(`delete-provider-btn-${BUILTIN_PROVIDER_IDS.MOCK}`)
    ).toBeDisabled();
    expect(
      screen.getByTestId(`delete-provider-btn-${BUILTIN_PROVIDER_IDS.GEMINI}`)
    ).toBeDisabled();
    expect(
      screen.getByTestId("delete-provider-btn-custom-ollama-1")
    ).not.toBeDisabled();

    // Save API Key for Gemini -> calls IPC, clears input, never stores in Web Storage
    const storageSetItemSpy =
      typeof Storage !== "undefined"
        ? vi.spyOn(Storage.prototype, "setItem")
        : null;
    const keyInput = screen.getByTestId(
      `api-key-input-${BUILTIN_PROVIDER_IDS.GEMINI}`
    ) as HTMLInputElement;
    await user.type(keyInput, "AIzaSyFakeTestKey000011119999");
    await user.click(
      screen.getByTestId(`save-api-key-btn-${BUILTIN_PROVIDER_IDS.GEMINI}`)
    );

    await waitFor(() => {
      expect(ipc.setProviderApiKey).toHaveBeenCalledWith(
        BUILTIN_PROVIDER_IDS.GEMINI,
        "AIzaSyFakeTestKey000011119999"
      );
      expect(keyInput.value).toBe("");
    });
    if (storageSetItemSpy) {
      expect(storageSetItemSpy).not.toHaveBeenCalled();
      storageSetItemSpy.mockRestore();
    }
    expect(window.localStorage?.length ?? 0).toBe(0);
    expect(window.sessionStorage?.length ?? 0).toBe(0);

    // Test connection on Mock provider
    await user.click(
      screen.getByTestId(`test-provider-btn-${BUILTIN_PROVIDER_IDS.MOCK}`)
    );
    expect(
      await screen.findByTestId(
        `provider-test-result-${BUILTIN_PROVIDER_IDS.MOCK}`
      )
    ).toHaveTextContent("内置 Mock 演示引擎就绪");

    // Delete custom provider
    await user.click(screen.getByTestId("delete-provider-btn-custom-ollama-1"));
    await waitFor(() => {
      expect(ipc.deleteProvider).toHaveBeenCalledWith("custom-ollama-1");
    });

    // Switch to Desktop & Experimental tab -> verify cli_bridge default OFF + confirmation dialog
    await user.click(screen.getByTestId("settings-tab-desktop"));
    const cliSwitch = await screen.findByTestId("experimental-cli-switch");
    expect(cliSwitch).toHaveAttribute("data-state", "unchecked");

    await user.click(cliSwitch);
    expect(
      await screen.findByTestId("cli-bridge-confirm-dialog")
    ).toBeInTheDocument();
    expect(ipc.updateSettings).not.toHaveBeenCalled();

    await user.click(screen.getByTestId("confirm-enable-cli-btn"));
    await waitFor(() => {
      expect(ipc.updateSettings).toHaveBeenCalledWith({
        enableExperimentalCliBridge: true,
      });
    });
  });
});

describe("AppRoutes multi-window route isolation", () => {
  it("renders KnowledgePage on `/` and WorkbenchPage on `/reverse`", async () => {
    renderWithProviders(<AppRoutes />, ["/"]);
    expect(await screen.findByTestId("knowledge-page")).toBeInTheDocument();
    expect(screen.queryByTestId("quick-window-page")).not.toBeInTheDocument();
  });

  it("renders WorkbenchPage on `/reverse` without QuickWindowPage", async () => {
    renderWithProviders(<AppRoutes />, ["/reverse"]);
    expect(await screen.findByTestId("workbench-page")).toBeInTheDocument();
    expect(screen.queryByTestId("quick-window-page")).not.toBeInTheDocument();
  });

  it("renders dual-mode QuickWindowPage on `/quick` and switches to QuickReversePage", async () => {
    const user = userEvent.setup();
    renderWithProviders(<AppRoutes />, ["/quick"]);

    expect(await screen.findByTestId("quick-window-page")).toBeInTheDocument();
    expect(screen.getByTestId("quick-capture-panel")).toBeInTheDocument();
    expect(screen.queryByTestId("workbench-page")).not.toBeInTheDocument();

    await user.click(screen.getByTestId("quick-mode-reverse"));
    expect(await screen.findByTestId("quick-reverse-page")).toBeInTheDocument();
  });
});
