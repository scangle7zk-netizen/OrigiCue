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
import { BatchOrganizeDialog } from "@/components/knowledge/BatchOrganizeDialog";
import { ClipboardOrganizeDialog } from "@/components/knowledge/ClipboardOrganizeDialog";
import { ToastProvider } from "@/hooks/use-toast";
import { ipc, listenEvent, listenFileDrop } from "@/lib/ipc";
import { SettingsPage } from "@/pages/SettingsPage";
import { AppStoreProvider } from "@/stores/app-store";
import { BUILTIN_PROVIDER_IDS } from "@/types";
import {
  FFMPEG_UNAVAILABLE,
  MOCK_APP_INFO,
  MOCK_KNOWLEDGE_CATEGORIES,
  MOCK_KNOWLEDGE_ITEM_INBOX,
  MOCK_KNOWLEDGE_ITEM_ORGANIZED,
  MOCK_KNOWLEDGE_LIST_RESULT,
  MOCK_KNOWLEDGE_TAGS,
  MOCK_MEDIA_IMAGE,
  MOCK_PROJECT_SUMMARY,
  MOCK_PROMPT_DETAIL,
  MOCK_PROVIDERS,
  MOCK_SETTINGS,
} from "./fixtures";

function renderAppAt(initialEntries: string[] = ["/"]) {
  return render(
    <ToastProvider>
      <AppStoreProvider>
        <MemoryRouter initialEntries={initialEntries}>
          <AppRoutes />
        </MemoryRouter>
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
  vi.mocked(ipc.listKnowledgeItems).mockResolvedValue(
    MOCK_KNOWLEDGE_LIST_RESULT
  );
  vi.mocked(ipc.listKnowledgeCategories).mockResolvedValue(
    MOCK_KNOWLEDGE_CATEGORIES
  );
  vi.mocked(ipc.listKnowledgeTags).mockResolvedValue(MOCK_KNOWLEDGE_TAGS);
  vi.mocked(ipc.inspectMedia).mockResolvedValue(MOCK_MEDIA_IMAGE);
  vi.mocked(ipc.hideWindow).mockResolvedValue(undefined);
});

describe("Knowledge Base V1 multi-window routes", () => {
  it("renders KnowledgePage on `/`, WorkbenchPage on `/reverse`, dual-mode QuickWindowPage on `/quick`, and DropzonePage on `/dropzone`", async () => {
    const user = userEvent.setup();

    // 1. Default `/` -> KnowledgePage
    const view1 = renderAppAt(["/"]);
    expect(await screen.findByTestId("knowledge-page")).toBeInTheDocument();
    expect(screen.getByTestId("knowledge-quick-capture-bar")).toBeInTheDocument();
    expect(screen.getByTestId("sidebar-inbox-badge")).toHaveTextContent("1");
    view1.unmount();

    // 2. `/reverse` -> WorkbenchPage
    const view2 = renderAppAt(["/reverse"]);
    expect(await screen.findByTestId("workbench-page")).toBeInTheDocument();
    view2.unmount();

    // 3. `/quick` -> Dual-mode QuickWindowPage (default capture -> switch reverse)
    const view3 = renderAppAt(["/quick"]);
    expect(await screen.findByTestId("quick-window-page")).toBeInTheDocument();
    expect(screen.getByTestId("quick-capture-panel")).toBeInTheDocument();
    await user.click(screen.getByTestId("quick-mode-reverse"));
    expect(await screen.findByTestId("quick-reverse-page")).toBeInTheDocument();
    view3.unmount();

    // 4. `/dropzone` -> Floating DropzonePage + text drop capture
    vi.mocked(ipc.createKnowledgeItem).mockResolvedValue({
      ...MOCK_KNOWLEDGE_ITEM_INBOX,
      id: "ki-drop-1",
      capturedVia: "dropzone",
      title: "悬浮窗拖入灵感",
    });

    const view4 = renderAppAt(["/dropzone"]);
    expect(await screen.findByTestId("dropzone-page")).toBeInTheDocument();
    expect(screen.getByTestId("dropzone-drag-handle")).toBeInTheDocument();

    fireEvent.drop(screen.getByTestId("dropzone-page"), {
      dataTransfer: {
        files: [],
        getData: (type: string) =>
          type === "text/plain" ? "悬浮窗拖入灵感正文" : "",
      },
    });
    expect(await screen.findByTestId("dropzone-success-msg")).toHaveTextContent(
      "已收入灵感箱"
    );
    expect(ipc.createKnowledgeItem).toHaveBeenCalledWith(
      expect.objectContaining({
        capturedVia: "dropzone",
        status: "inbox",
      })
    );
    view4.unmount();
  });
});

describe("KnowledgePage quick capture, search highlighting, organize & undo", () => {
  it("captures quick note on Enter, highlights search matches, organizes item, and undoes organize", async () => {
    const user = userEvent.setup();

    vi.mocked(ipc.createKnowledgeItem).mockResolvedValue({
      ...MOCK_KNOWLEDGE_ITEM_INBOX,
      id: "ki-new-note",
      kind: "note",
      title: "新的设计灵感碎片",
      content: "新的设计灵感碎片",
      media: [],
    });

    vi.mocked(ipc.organizeKnowledgeItem).mockResolvedValue({
      requestId: "org-1",
      item: MOCK_KNOWLEDGE_ITEM_ORGANIZED,
      organizeResult: {
        title: MOCK_KNOWLEDGE_ITEM_ORGANIZED.title,
        summary: MOCK_KNOWLEDGE_ITEM_ORGANIZED.summary,
        categoryName: "视觉与设计",
        tags: ["电影光影"],
        suggestedKind: "mixed",
      },
      providerId: BUILTIN_PROVIDER_IDS.MOCK,
      providerKind: "mock",
      modelUsed: "mock-v1",
      elapsedMs: 42,
      notice: null,
    });

    vi.mocked(ipc.undoKnowledgeOrganize).mockResolvedValue(
      MOCK_KNOWLEDGE_ITEM_INBOX
    );

    renderAppAt(["/"]);

    // Wait for initial inbox card to render
    expect(
      await screen.findByTestId(`knowledge-card-${MOCK_KNOWLEDGE_ITEM_INBOX.id}`)
    ).toBeInTheDocument();

    // 1. Quick capture bar: type note and press Enter
    const quickInput = screen.getByTestId("quick-capture-input");
    await user.type(quickInput, "新的设计灵感碎片{enter}");
    await waitFor(() => {
      expect(ipc.createKnowledgeItem).toHaveBeenCalledWith(
        expect.objectContaining({
          kind: "note",
          content: "新的设计灵感碎片",
          status: "inbox",
          capturedVia: "main_bar",
        })
      );
    });

    // 2. Full-text search highlighting (<mark data-testid="search-highlight">)
    const searchInput = screen.getByTestId("knowledge-search-input");
    await user.type(searchInput, "电影光影");
    const highlights = await screen.findAllByTestId("search-highlight");
    expect(highlights.length).toBeGreaterThan(0);
    expect(highlights[0]).toHaveTextContent("电影光影");

    // 3. Single-card one-click organize -> shows undo button -> click undo
    vi.mocked(ipc.listKnowledgeItems).mockResolvedValue({
      ...MOCK_KNOWLEDGE_LIST_RESULT,
      items: [MOCK_KNOWLEDGE_ITEM_ORGANIZED],
      inboxCount: 0,
      organizedCount: 1,
    });

    await user.click(
      screen.getByTestId(`knowledge-organize-btn-${MOCK_KNOWLEDGE_ITEM_INBOX.id}`)
    );
    await waitFor(() => {
      expect(ipc.organizeKnowledgeItem).toHaveBeenCalledWith(
        expect.objectContaining({
          itemId: MOCK_KNOWLEDGE_ITEM_INBOX.id,
        })
      );
    });

    const undoBtn = await screen.findByTestId(
      `knowledge-undo-btn-${MOCK_KNOWLEDGE_ITEM_ORGANIZED.id}`
    );
    vi.mocked(ipc.listKnowledgeItems).mockResolvedValue(
      MOCK_KNOWLEDGE_LIST_RESULT
    );
    await user.click(undoBtn);
    await waitFor(() => {
      expect(ipc.undoKnowledgeOrganize).toHaveBeenCalledWith(
        MOCK_KNOWLEDGE_ITEM_ORGANIZED.id
      );
    });
  });

  it("opens detail drawer, saves knowledge to project, and guards deletion with confirm dialog", async () => {
    const user = userEvent.setup();
    vi.mocked(ipc.deleteKnowledgeItem).mockResolvedValue(undefined);
    vi.mocked(ipc.saveKnowledgeToProject).mockResolvedValue(MOCK_PROMPT_DETAIL);
    vi.mocked(ipc.getPrompt).mockResolvedValue(MOCK_PROMPT_DETAIL);

    // 1. Delete item requires confirmation dialog
    const view1 = renderAppAt(["/"]);
    const card1 = await screen.findByTestId(
      `knowledge-card-${MOCK_KNOWLEDGE_ITEM_INBOX.id}`
    );
    await user.click(card1);
    expect(
      await screen.findByTestId("knowledge-detail-drawer")
    ).toBeInTheDocument();
    expect(
      screen.getByTestId("knowledge-send-to-reverse-btn")
    ).toBeInTheDocument();

    await user.click(screen.getByTestId("drawer-delete-btn"));
    expect(
      await screen.findByTestId("delete-knowledge-confirm-dialog")
    ).toBeInTheDocument();
    expect(ipc.deleteKnowledgeItem).not.toHaveBeenCalled();

    await user.click(screen.getByTestId("confirm-delete-knowledge-btn"));
    await waitFor(() => {
      expect(ipc.deleteKnowledgeItem).toHaveBeenCalledWith(
        MOCK_KNOWLEDGE_ITEM_INBOX.id
      );
    });
    view1.unmount();

    // 2. Save knowledge item to project via dialog
    renderAppAt(["/"]);
    const card2 = await screen.findByTestId(
      `knowledge-card-${MOCK_KNOWLEDGE_ITEM_INBOX.id}`
    );
    await user.click(card2);
    await user.click(
      await screen.findByTestId("knowledge-save-to-project-btn")
    );
    expect(
      await screen.findByTestId("save-knowledge-to-project-dialog")
    ).toBeInTheDocument();
    const confirmSave = screen.getByTestId(
      "confirm-save-knowledge-to-project-btn"
    );
    await waitFor(() => expect(confirmSave).not.toBeDisabled());
    await user.click(confirmSave);
    await waitFor(() => {
      expect(ipc.saveKnowledgeToProject).toHaveBeenCalledWith(
        expect.objectContaining({
          itemId: MOCK_KNOWLEDGE_ITEM_INBOX.id,
          projectId: MOCK_PROJECT_SUMMARY.id,
        })
      );
    });
  });

  it("navigates to /reverse with media preloaded when clicking send-to-reverse in drawer", async () => {
    const user = userEvent.setup();
    renderAppAt(["/"]);

    await user.click(
      await screen.findByTestId(
        `knowledge-card-${MOCK_KNOWLEDGE_ITEM_INBOX.id}`
      )
    );
    await user.click(
      await screen.findByTestId("knowledge-send-to-reverse-btn")
    );

    expect(await screen.findByTestId("workbench-page")).toBeInTheDocument();
    await waitFor(() => {
      expect(ipc.inspectMedia).toHaveBeenCalledWith(
        MOCK_MEDIA_IMAGE.relativePath
      );
    });
  });
});

describe("BatchOrganizeDialog & ClipboardOrganizeDialog", () => {
  it("shows live progress and triggers cancel_knowledge_organize during batch run", async () => {
    const user = userEvent.setup();

    let resolveBatch!: (value: {
      requestId: string;
      totalRequested: number;
      succeeded: [];
      failed: [];
      cancelled: boolean;
      elapsedMs: number;
    }) => void;

    vi.mocked(ipc.batchOrganizeKnowledge).mockImplementation(
      () =>
        new Promise((resolve) => {
          resolveBatch = resolve;
        })
    );
    vi.mocked(ipc.cancelKnowledgeOrganize).mockResolvedValue(true);

    render(
      <ToastProvider>
        <AppStoreProvider>
          <BatchOrganizeDialog
            open
            onOpenChange={vi.fn()}
            selectedItemIds={[]}
            inboxCount={3}
            onCompleted={vi.fn().mockResolvedValue(undefined)}
          />
        </AppStoreProvider>
      </ToastProvider>
    );

    expect(screen.getByTestId("batch-organize-dialog")).toBeInTheDocument();
    await user.click(screen.getByTestId("batch-organize-start-btn"));

    expect(
      await screen.findByTestId("batch-organize-progress")
    ).toBeInTheDocument();
    await user.click(screen.getByTestId("batch-organize-cancel-btn"));

    await waitFor(() => {
      expect(ipc.cancelKnowledgeOrganize).toHaveBeenCalledTimes(1);
    });

    resolveBatch({
      requestId: "borg-test",
      totalRequested: 3,
      succeeded: [],
      failed: [],
      cancelled: true,
      elapsedMs: 120,
    });
    expect(
      await screen.findByTestId("batch-organize-summary")
    ).toHaveTextContent("任务已中止");
  });

  it("prepares clipboard organize package and preserves raw text on parse error", async () => {
    const user = userEvent.setup();
    vi.mocked(ipc.prepareClipboardOrganizePackage).mockResolvedValue({
      itemId: MOCK_KNOWLEDGE_ITEM_INBOX.id,
      promptText: "请输出标准知识整理 JSON",
      copiedToClipboard: true,
      instructions: "粘贴到外部 AI 客户端后复制回复",
    });
    vi.mocked(ipc.parseClipboardOrganizeResponse).mockRejectedValue({
      code: "PROVIDER_RESPONSE_INVALID",
      message: "整理回复无法解析为有效 JSON",
      details: "JSON 语法错误",
      retryable: true,
      rawOutput: "{ malformed organize json",
    });

    render(
      <ToastProvider>
        <ClipboardOrganizeDialog
          open
          onOpenChange={vi.fn()}
          item={MOCK_KNOWLEDGE_ITEM_INBOX}
          providerId={BUILTIN_PROVIDER_IDS.CLIPBOARD}
          onOrganized={vi.fn()}
        />
      </ToastProvider>
    );

    await user.click(screen.getByTestId("clipboard-organize-prepare-btn"));
    await waitFor(() => {
      expect(ipc.prepareClipboardOrganizePackage).toHaveBeenCalledWith(
        expect.objectContaining({
          itemId: MOCK_KNOWLEDGE_ITEM_INBOX.id,
        })
      );
    });

    const textarea = screen.getByTestId(
      "clipboard-organize-textarea"
    ) as HTMLTextAreaElement;
    fireEvent.change(textarea, {
      target: { value: "{ malformed organize json" },
    });
    await user.click(screen.getByTestId("clipboard-organize-parse-btn"));

    expect(
      await screen.findByTestId("clipboard-organize-error")
    ).toBeInTheDocument();
    expect(textarea.value).toBe("{ malformed organize json");
  });
});

describe("SettingsPage V1 additions (organize defaults & dropzone switch)", () => {
  it("shows knowledge organize default provider/model selects and dropzone switch defaulted OFF", async () => {
    const user = userEvent.setup();
    vi.mocked(ipc.setDropzoneVisible).mockResolvedValue(true);
    vi.mocked(ipc.updateSettings).mockResolvedValue({
      ...MOCK_SETTINGS,
      dropzoneEnabled: true,
    });

    render(
      <ToastProvider>
        <AppStoreProvider>
          <MemoryRouter initialEntries={["/settings"]}>
            <SettingsPage />
          </MemoryRouter>
        </AppStoreProvider>
      </ToastProvider>
    );

    // Routing tab: knowledge organize default provider & model selects
    await user.click(await screen.findByTestId("settings-tab-routing"));
    expect(
      await screen.findByTestId("default-organize-provider-select")
    ).toBeInTheDocument();
    expect(
      screen.getByTestId("default-organize-model-select")
    ).toBeInTheDocument();

    // Desktop tab: floating Dropzone switch defaults to OFF and toggles via IPC
    await user.click(screen.getByTestId("settings-tab-desktop"));
    const dropzoneSwitch = await screen.findByTestId("dropzone-enabled-switch");
    expect(dropzoneSwitch).toHaveAttribute("data-state", "unchecked");

    await user.click(dropzoneSwitch);
    await waitFor(() => {
      expect(ipc.updateSettings).toHaveBeenCalledWith({
        dropzoneEnabled: true,
      });
    });
  });
});

describe("Knowledge Base bug-fix regressions (uncat filter, batch delete confirm, load more)", () => {
  it("queries `uncategorized`, requires confirmation before batch delete, and supports loading more items", async () => {
    const user = userEvent.setup();
    vi.mocked(ipc.listKnowledgeItems).mockResolvedValue({
      ...MOCK_KNOWLEDGE_LIST_RESULT,
      total: 80,
      uncategorizedCount: 3,
    });
    vi.mocked(ipc.batchUpdateKnowledgeItems).mockResolvedValue(1);

    renderAppAt(["/"]);

    // 1. Uncategorized nav sends "uncategorized" (not mismatched "UNCAT")
    const uncatBtn = await screen.findByTestId("knav-uncat");
    expect(uncatBtn).toHaveTextContent("3");
    await user.click(uncatBtn);
    await waitFor(() => {
      expect(ipc.listKnowledgeItems).toHaveBeenCalledWith(
        expect.objectContaining({ categoryId: "uncategorized" })
      );
    });

    // 2. Load More button renders when items.length < total and requests next offset
    const loadMoreBtn = await screen.findByTestId("knowledge-load-more-btn");
    await user.click(loadMoreBtn);
    await waitFor(() => {
      expect(ipc.listKnowledgeItems).toHaveBeenCalledWith(
        expect.objectContaining({ offset: MOCK_KNOWLEDGE_LIST_RESULT.items.length })
      );
    });

    // 3. Batch delete requires explicit confirmation dialog before invoking IPC
    await user.click(
      screen.getByTestId(`knowledge-select-${MOCK_KNOWLEDGE_ITEM_INBOX.id}`)
    );
    await user.click(screen.getByTestId("knowledge-batch-delete-btn"));
    expect(
      await screen.findByTestId("batch-delete-confirm-dialog")
    ).toBeInTheDocument();
    expect(ipc.batchUpdateKnowledgeItems).not.toHaveBeenCalled();

    await user.click(screen.getByTestId("confirm-batch-delete-btn"));
    await waitFor(() => {
      expect(ipc.batchUpdateKnowledgeItems).toHaveBeenCalledWith({
        itemIds: [MOCK_KNOWLEDGE_ITEM_INBOX.id],
        delete: true,
      });
    });
  });
});

describe("Minimal Mode <-> Standard Mode bidirectional switching", () => {
  it("switches smoothly between Standard Mode and Minimal Mode via toggle button and Settings", async () => {
    const user = userEvent.setup();
    vi.mocked(ipc.updateSettings).mockImplementation(async (payload) => ({
      ...MOCK_SETTINGS,
      ...payload,
      uiMode: payload.uiMode ?? MOCK_SETTINGS.uiMode,
    }));

    // 1. Starts in Standard Mode with full secondary sidebar & toggle inside brand header
    renderAppAt(["/"]);
    expect(await screen.findByTestId("knowledge-secondary-nav")).toBeInTheDocument();
    expect(screen.queryByTestId("minimal-layout")).not.toBeInTheDocument();
    const standardBrandHeader = screen.getByTestId("brand-header");
    const standardToggleBtn = screen.getByTestId("toggle-ui-mode-btn");
    expect(standardBrandHeader).toContainElement(standardToggleBtn);
    expect(standardToggleBtn).toHaveTextContent("极简版");

    // 2. One-click switch to Minimal Mode -> toggle stays inside the exact same top-left brand header
    await user.click(standardToggleBtn);
    await waitFor(() => {
      expect(ipc.updateSettings).toHaveBeenCalledWith({ uiMode: "minimal" });
    });
    expect(await screen.findByTestId("minimal-layout")).toBeInTheDocument();
    expect(screen.getByTestId("knowledge-minimal-view")).toBeInTheDocument();
    expect(screen.queryByTestId("knowledge-secondary-nav")).not.toBeInTheDocument();
    const minimalBrandHeader = screen.getByTestId("brand-header");
    const minimalToggleBtn = screen.getByTestId("toggle-ui-mode-btn");
    expect(minimalBrandHeader).toContainElement(minimalToggleBtn);
    expect(minimalToggleBtn).toHaveTextContent("标准版");

    // 3. One-click switch back to Standard Mode
    await user.click(minimalToggleBtn);
    await waitFor(() => {
      expect(ipc.updateSettings).toHaveBeenCalledWith({ uiMode: "standard" });
    });
    expect(await screen.findByTestId("knowledge-secondary-nav")).toBeInTheDocument();
    expect(screen.queryByTestId("minimal-layout")).not.toBeInTheDocument();

    // 4. SettingsPage desktop tab also exposes Standard/Minimal selectors
    await user.click(screen.getByTestId("nav-settings"));
    await user.click(await screen.findByTestId("settings-tab-desktop"));
    expect(await screen.findByTestId("ui-mode-standard-btn")).toBeInTheDocument();
    const minimalBtn = screen.getByTestId("ui-mode-minimal-btn");
    await user.click(minimalBtn);
    await waitFor(() => {
      expect(ipc.updateSettings).toHaveBeenCalledWith({ uiMode: "minimal" });
    });
  });
});

describe("Knowledge Ctrl rapid/drag multi-select, Ctrl+A, & Settings toggles", () => {
  it("supports Ctrl drag brush-select, Ctrl+A select-all, Escape clear, and Settings switches", async () => {
    const user = userEvent.setup();
    const secondItem = {
      ...MOCK_KNOWLEDGE_ITEM_ORGANIZED,
      id: "ki-organized-2",
      title: "第二条灵感条目",
    };
    const thirdItem = {
      ...MOCK_KNOWLEDGE_ITEM_ORGANIZED,
      id: "ki-organized-3",
      title: "第三条灵感条目",
    };
    vi.mocked(ipc.listKnowledgeItems).mockResolvedValue({
      ...MOCK_KNOWLEDGE_LIST_RESULT,
      items: [MOCK_KNOWLEDGE_ITEM_INBOX, secondItem, thirdItem],
      total: 3,
      totalAll: 3,
    });
    vi.mocked(ipc.batchUpdateKnowledgeItems).mockResolvedValue(3);
    vi.mocked(ipc.updateSettings).mockImplementation(async (payload) => ({
      ...MOCK_SETTINGS,
      ...payload,
    }));

    renderAppAt(["/"]);
    const card1 = await screen.findByTestId(
      `knowledge-card-${MOCK_KNOWLEDGE_ITEM_INBOX.id}`
    );
    const card2 = screen.getByTestId(`knowledge-card-${secondItem.id}`);
    const card3 = screen.getByTestId(`knowledge-card-${thirdItem.id}`);

    // Default: no always-visible trash button and no batch bar until selected
    expect(
      screen.queryByTestId("knowledge-quick-trash-btn")
    ).not.toBeInTheDocument();
    expect(
      screen.queryByTestId("knowledge-batch-delete-btn")
    ).not.toBeInTheDocument();

    // 1. Ctrl + mousedown + mouseenter brush drag selects swept cards without opening detail drawer
    fireEvent.mouseDown(card1, { button: 0, ctrlKey: true });
    fireEvent.mouseEnter(card2);
    fireEvent.mouseUp(window);

    expect(card1).toHaveAttribute("data-selected", "true");
    expect(card2).toHaveAttribute("data-selected", "true");
    expect(card3).toHaveAttribute("data-selected", "false");
    expect(
      screen.queryByTestId("knowledge-detail-drawer")
    ).not.toBeInTheDocument();
    expect(screen.getByTestId("knowledge-batch-delete-btn")).toBeInTheDocument();

    // 2. Escape clears selection
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => {
      expect(card1).toHaveAttribute("data-selected", "false");
      expect(
        screen.queryByTestId("knowledge-batch-delete-btn")
      ).not.toBeInTheDocument();
    });

    // 3. Ctrl+A selects all visible cards
    fireEvent.keyDown(window, { key: "a", ctrlKey: true });
    await waitFor(() => {
      expect(card1).toHaveAttribute("data-selected", "true");
      expect(card2).toHaveAttribute("data-selected", "true");
      expect(card3).toHaveAttribute("data-selected", "true");
    });

    // 4. Delete confirms batch delete of all 3
    await user.click(screen.getByTestId("knowledge-batch-delete-btn"));
    expect(
      await screen.findByTestId("batch-delete-confirm-dialog")
    ).toBeInTheDocument();
    await user.click(screen.getByTestId("confirm-batch-delete-btn"));
    await waitFor(() => {
      expect(ipc.batchUpdateKnowledgeItems).toHaveBeenCalledWith({
        itemIds: [MOCK_KNOWLEDGE_ITEM_INBOX.id, secondItem.id, thirdItem.id],
        delete: true,
      });
    });

    // 5. Settings desktop tab exposes all 3 toggles and enables optional quick trash button
    await user.click(screen.getByTestId("nav-settings"));
    await user.click(await screen.findByTestId("settings-tab-desktop"));
    expect(
      await screen.findByTestId("knowledge-selection-settings-card")
    ).toBeInTheDocument();
    expect(
      screen.getByTestId("setting-ctrl-drag-select-switch")
    ).toHaveAttribute("data-state", "checked");
    expect(
      screen.getByTestId("setting-shift-range-select-switch")
    ).toHaveAttribute("data-state", "checked");
    const quickTrashSwitch = screen.getByTestId(
      "setting-quick-trash-visible-switch"
    );
    expect(quickTrashSwitch).toHaveAttribute("data-state", "unchecked");

    await user.click(quickTrashSwitch);
    await waitFor(() => {
      expect(ipc.updateSettings).toHaveBeenCalledWith({
        knowledgeQuickTrashVisible: true,
      });
    });

    // Return to Knowledge page -> optional red quick trash button is now shown
    await user.click(screen.getByTestId("nav-knowledge"));
    expect(
      await screen.findByTestId("knowledge-quick-trash-btn")
    ).toBeInTheDocument();
  });
});
