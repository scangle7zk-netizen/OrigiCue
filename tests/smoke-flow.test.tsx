import { render, screen, waitFor } from "@testing-library/react";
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
import { ToastProvider } from "@/hooks/use-toast";
import { ipc, listenEvent, listenFileDrop } from "@/lib/ipc";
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
  MOCK_PROMPT_DETAIL,
  MOCK_PROVIDERS,
  MOCK_REFINED_RESULT,
  MOCK_REVERSE_RESULT,
  MOCK_SETTINGS,
} from "./fixtures";

describe("Frontend Mock IPC end-to-end smoke flow", () => {
  beforeEach(() => {
    vi.mocked(listenEvent).mockResolvedValue(() => {});
    vi.mocked(listenFileDrop).mockResolvedValue(() => {});
    vi.mocked(ipc.getAppInfo).mockResolvedValue(MOCK_APP_INFO);
    vi.mocked(ipc.getSettings).mockResolvedValue(MOCK_SETTINGS);
    vi.mocked(ipc.listProviders).mockResolvedValue(MOCK_PROVIDERS);
    vi.mocked(ipc.probeFfmpeg).mockResolvedValue(FFMPEG_UNAVAILABLE);
    vi.mocked(ipc.listKnowledgeItems).mockResolvedValue(
      MOCK_KNOWLEDGE_LIST_RESULT
    );
    vi.mocked(ipc.listKnowledgeCategories).mockResolvedValue(
      MOCK_KNOWLEDGE_CATEGORIES
    );
    vi.mocked(ipc.listKnowledgeTags).mockResolvedValue(MOCK_KNOWLEDGE_TAGS);
    vi.mocked(ipc.importMediaFromClipboard).mockResolvedValue(MOCK_MEDIA_IMAGE);
    vi.mocked(ipc.runReverseAnalysis).mockResolvedValue(MOCK_REVERSE_RESULT);
    vi.mocked(ipc.refineReverseAnalysis).mockResolvedValue(MOCK_REFINED_RESULT);
    vi.mocked(ipc.listProjects).mockResolvedValue([MOCK_PROJECT_SUMMARY]);
    vi.mocked(ipc.listPrompts).mockResolvedValue([]);
    vi.mocked(ipc.saveReverseToProject).mockResolvedValue(MOCK_PROMPT_DETAIL);
    vi.mocked(ipc.getPrompt).mockResolvedValue(MOCK_PROMPT_DETAIL);
  });

  it("completes Import -> Mock Reverse -> Refine -> Save to Project flow on /reverse", async () => {
    const user = userEvent.setup();

    render(
      <ToastProvider>
        <AppStoreProvider>
          <MemoryRouter initialEntries={["/reverse"]}>
            <AppRoutes />
          </MemoryRouter>
        </AppStoreProvider>
      </ToastProvider>
    );

    // Wait for workbench & providers to initialize
    expect(await screen.findByTestId("workbench-page")).toBeInTheDocument();

    // 1. Import media image via clipboard button
    await user.click(screen.getByTestId("paste-clipboard-image-btn"));
    expect(await screen.findByTestId("media-preview-card")).toBeInTheDocument();
    expect(ipc.importMediaFromClipboard).toHaveBeenCalledTimes(1);

    // 2. Run Mock reverse analysis
    await user.click(screen.getByTestId("start-reverse-btn"));
    expect(
      await screen.findByTestId("reverse-result-panel")
    ).toBeInTheDocument();
    expect(screen.getByTestId("reverse-result-title")).toHaveTextContent(
      MOCK_REVERSE_RESULT.title
    );
    expect(ipc.runReverseAnalysis).toHaveBeenCalledWith(
      expect.objectContaining({
        mediaPath: MOCK_MEDIA_IMAGE.relativePath,
        mediaKind: "IMAGE",
        providerId: BUILTIN_PROVIDER_IDS.MOCK,
      })
    );

    // 3. Submit refinement instruction and verify session iteration bar updates
    await user.type(
      screen.getByTestId("refinement-input"),
      "更强调胶片颗粒与暗部层次"
    );
    await user.click(screen.getByTestId("refinement-submit-btn"));

    await waitFor(() => {
      expect(ipc.refineReverseAnalysis).toHaveBeenCalledWith(
        expect.objectContaining({
          instruction: "更强调胶片颗粒与暗部层次",
          previousResult: MOCK_REVERSE_RESULT,
        })
      );
      expect(screen.getByTestId("reverse-result-title")).toHaveTextContent(
        MOCK_REFINED_RESULT.title
      );
      expect(screen.getByTestId("refinement-history-bar")).toBeInTheDocument();
    });

    // 4. Open SaveToProjectDialog and archive refined result into project
    await user.click(screen.getByTestId("save-reverse-to-project-btn"));
    expect(
      await screen.findByTestId("save-to-project-dialog")
    ).toBeInTheDocument();

    const confirmBtn = screen.getByTestId("confirm-save-to-project-btn");
    await waitFor(() => {
      expect(confirmBtn).not.toBeDisabled();
    });
    await user.click(confirmBtn);

    await waitFor(() => {
      expect(ipc.saveReverseToProject).toHaveBeenCalledWith(
        expect.objectContaining({
          projectId: MOCK_PROJECT_SUMMARY.id,
          targetPromptId: null,
          reverseResult: MOCK_REFINED_RESULT,
        })
      );
      // Navigates to PromptDetailPage after save
      expect(ipc.getPrompt).toHaveBeenCalledWith(MOCK_PROMPT_DETAIL.id);
    });
  });
});
