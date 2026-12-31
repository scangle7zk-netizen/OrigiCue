import * as React from "react";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router-dom";
import { beforeEach, describe, expect, it, vi } from "vitest";

// Deterministic jsdom adapter for @xyflow/react that renders the real custom node components
vi.mock("@xyflow/react", () => {
  const Position = { Left: "left", Right: "right", Top: "top", Bottom: "bottom" };
  const MarkerType = { ArrowClosed: "arrowclosed" };
  const BackgroundVariant = { Dots: "dots", Lines: "lines", Cross: "cross" };

  function ReactFlowProvider({ children }: { children: React.ReactNode }) {
    return <>{children}</>;
  }

  function useNodesState<T>(initial: T[]) {
    const [nodes, setNodes] = React.useState<T[]>(initial);
    const onNodesChange = vi.fn();
    return [nodes, setNodes, onNodesChange] as const;
  }

  function useEdgesState<T>(initial: T[]) {
    const [edges, setEdges] = React.useState<T[]>(initial);
    const onEdgesChange = vi.fn();
    return [edges, setEdges, onEdgesChange] as const;
  }

  function useReactFlow() {
    return {
      fitView: vi.fn(),
      getViewport: () => ({ x: 0, y: 0, zoom: 1 }),
      setViewport: vi.fn(),
    };
  }

  function addEdge<E>(edge: E, list: E[]): E[] {
    return [...list, edge];
  }

  function ReactFlow({
    nodes = [],
    nodeTypes = {},
    children,
  }: {
    nodes?: Array<{ id: string; type?: string; data: Record<string, unknown>; selected?: boolean }>;
    nodeTypes?: Record<string, React.ComponentType<Record<string, unknown>>>;
    children?: React.ReactNode;
  }) {
    return (
      <div data-testid="mock-react-flow">
        {nodes.map((n) => {
          const Comp = n.type ? nodeTypes[n.type] : undefined;
          if (!Comp) return null;
          return (
            <div key={n.id}>
              <Comp id={n.id} type={n.type} data={n.data} selected={Boolean(n.selected)} />
            </div>
          );
        })}
        {children}
      </div>
    );
  }

  return {
    ReactFlow,
    ReactFlowProvider,
    Background: () => null,
    BackgroundVariant,
    Controls: () => null,
    MiniMap: () => null,
    Handle: () => null,
    NodeResizer: () => null,
    Position,
    MarkerType,
    useNodesState,
    useEdgesState,
    useReactFlow,
    addEdge,
  };
});

vi.mock("html-to-image", () => ({
  toPng: vi.fn().mockResolvedValue("data:image/png;base64,iVBORw0KGgo="),
}));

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
import { SaveKnowledgeToBoardDialog } from "@/components/boards/SaveKnowledgeToBoardDialog";
import { ToastProvider } from "@/hooks/use-toast";
import { computeAutoLayoutForMap, computeBoardStats } from "@/lib/boards";
import { ipc, listenEvent, listenFileDrop } from "@/lib/ipc";
import { AppStoreProvider } from "@/stores/app-store";
import { BUILTIN_PROVIDER_IDS } from "@/types";
import {
  FFMPEG_UNAVAILABLE,
  MOCK_APP_INFO,
  MOCK_BOARD_DETAIL,
  MOCK_BOARD_ITEMS,
  MOCK_BOARD_MAP_DETAIL,
  MOCK_BOARD_SUMMARY,
  MOCK_BOARD_TEMPLATES,
  MOCK_GENERATED_BOARD_MAP_DRAFT,
  MOCK_GENERATED_BOARD_SCHEMA,
  MOCK_KNOWLEDGE_CATEGORIES,
  MOCK_KNOWLEDGE_ITEM_INBOX,
  MOCK_KNOWLEDGE_LIST_RESULT,
  MOCK_KNOWLEDGE_TAGS,
  MOCK_PROJECT_SUMMARY,
  MOCK_PROVIDERS,
  MOCK_SETTINGS,
} from "./fixtures";

function renderAppAt(initialEntries: string[] = ["/boards"]) {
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
  vi.clearAllMocks();
  vi.mocked(listenEvent).mockResolvedValue(() => {});
  vi.mocked(listenFileDrop).mockResolvedValue(() => {});
  vi.mocked(ipc.getAppInfo).mockResolvedValue(MOCK_APP_INFO);
  vi.mocked(ipc.getSettings).mockResolvedValue(MOCK_SETTINGS);
  vi.mocked(ipc.updateSettings).mockImplementation(async (payload) => ({
    ...MOCK_SETTINGS,
    ...payload,
  }));
  vi.mocked(ipc.listProviders).mockResolvedValue(MOCK_PROVIDERS);
  vi.mocked(ipc.probeFfmpeg).mockResolvedValue(FFMPEG_UNAVAILABLE);
  vi.mocked(ipc.listProjects).mockResolvedValue([MOCK_PROJECT_SUMMARY]);
  vi.mocked(ipc.listPrompts).mockResolvedValue([]);
  vi.mocked(ipc.listKnowledgeItems).mockResolvedValue(MOCK_KNOWLEDGE_LIST_RESULT);
  vi.mocked(ipc.listKnowledgeCategories).mockResolvedValue(
    MOCK_KNOWLEDGE_CATEGORIES
  );
  vi.mocked(ipc.listKnowledgeTags).mockResolvedValue(MOCK_KNOWLEDGE_TAGS);
  vi.mocked(ipc.listBoardTemplates).mockResolvedValue(MOCK_BOARD_TEMPLATES);
  vi.mocked(ipc.listBoards).mockResolvedValue([MOCK_BOARD_SUMMARY]);
  vi.mocked(ipc.getBoard).mockResolvedValue(MOCK_BOARD_DETAIL);
  vi.mocked(ipc.listBoardItems).mockResolvedValue({
    items: MOCK_BOARD_ITEMS,
    total: MOCK_BOARD_ITEMS.length,
    statusCounts: { watched: 1, wishlist: 1 },
  });
  vi.mocked(ipc.getBoardMap).mockResolvedValue(MOCK_BOARD_MAP_DETAIL);
  vi.mocked(ipc.batchUpdateBoardMapLayout).mockResolvedValue(
    MOCK_BOARD_MAP_DETAIL
  );
});

describe("Custom Boards pure helpers (src/lib/boards.ts)", () => {
  it("computes completion rate, status counts, and counter sum accurately", () => {
    const stats = computeBoardStats(
      MOCK_BOARD_SUMMARY.fields,
      MOCK_BOARD_ITEMS
    );
    expect(stats.totalItems).toBe(2);
    expect(stats.completedCount).toBe(1);
    expect(stats.completionRate).toBe(50);
    expect(stats.totalCounterValue).toBe(2);
    expect(stats.statusCounts.watched).toBe(1);
    expect(stats.statusCounts.wishlist).toBe(1);
  });

  it("computes group-aware Dagre auto layout in LR and TB directions", () => {
    const lrPatches = computeAutoLayoutForMap(
      MOCK_BOARD_MAP_DETAIL.nodes,
      MOCK_BOARD_MAP_DETAIL.edges,
      "LR"
    );
    expect(lrPatches).toHaveLength(MOCK_BOARD_MAP_DETAIL.nodes.length);

    const grpLr = lrPatches.find((p) => p.nodeId === "node-grp-1")!;
    const item1Lr = lrPatches.find((p) => p.nodeId === "node-item-1")!;
    const item2Lr = lrPatches.find((p) => p.nodeId === "node-item-2")!;
    expect(item1Lr.parentGroupId).toBe("node-grp-1");
    expect(item2Lr.parentGroupId).toBe("node-grp-1");
    expect(item2Lr.x).toBeGreaterThan(item1Lr.x);
    expect((grpLr.width ?? 0)).toBeGreaterThan(item2Lr.x);

    const tbPatches = computeAutoLayoutForMap(
      MOCK_BOARD_MAP_DETAIL.nodes,
      MOCK_BOARD_MAP_DETAIL.edges,
      "TB"
    );
    const item1Tb = tbPatches.find((p) => p.nodeId === "node-item-1")!;
    const item2Tb = tbPatches.find((p) => p.nodeId === "node-item-2")!;
    expect(item2Tb.y).toBeGreaterThan(item1Tb.y);
  });
});

describe("BoardsPage - Template creation and Mock AI schema generation", () => {
  it("creates a new board from Movies template and also supports AI schema generation preview & confirm", async () => {
    const user = userEvent.setup();
    vi.mocked(ipc.createBoard).mockResolvedValue({
      ...MOCK_BOARD_DETAIL,
      id: "board-new-1",
      name: "我的科幻电影库",
    });

    renderAppAt(["/boards"]);
    expect(await screen.findByTestId("boards-page")).toBeInTheDocument();
    expect(
      await screen.findByTestId("board-card-board-movies-1")
    ).toBeInTheDocument();

    // 1. Create board from Movies template
    await user.click(screen.getByTestId("create-board-btn"));
    expect(await screen.findByTestId("create-board-dialog")).toBeInTheDocument();
    await user.click(await screen.findByTestId("board-template-movies"));

    const nameInput = screen.getByTestId("create-board-name-input");
    await user.clear(nameInput);
    await user.type(nameInput, "我的科幻电影库");
    await user.click(screen.getByTestId("create-board-submit-btn"));

    await waitFor(() => {
      expect(ipc.createBoard).toHaveBeenCalledWith(
        expect.objectContaining({
          name: "我的科幻电影库",
          templateId: "movies",
        })
      );
    });
  });

  it("runs Mock AI schema generation preview and creates board with sample items", async () => {
    const user = userEvent.setup();
    vi.mocked(ipc.aiGenerateBoardSchema).mockResolvedValue({
      requestId: "req-schema-1",
      schema: MOCK_GENERATED_BOARD_SCHEMA,
      providerId: BUILTIN_PROVIDER_IDS.MOCK,
      providerKind: "mock",
      modelUsed: "mock-v1",
      elapsedMs: 42,
      notice: null,
    });
    vi.mocked(ipc.createBoard).mockResolvedValue({
      ...MOCK_BOARD_DETAIL,
      id: "board-coffee-1",
      name: MOCK_GENERATED_BOARD_SCHEMA.name,
    });
    vi.mocked(ipc.createBoardItem).mockResolvedValue(MOCK_BOARD_ITEMS[0]!);

    renderAppAt(["/boards"]);
    await screen.findByTestId("boards-page");

    await user.click(screen.getByTestId("create-board-btn"));
    await user.click(await screen.findByTestId("create-board-tab-ai"));

    await user.type(
      screen.getByTestId("ai-board-schema-prompt"),
      "记录喝过的手冲咖啡豆"
    );
    await user.click(screen.getByTestId("ai-generate-schema-btn"));

    const previewCard = await screen.findByTestId("ai-schema-preview-card");
    expect(previewCard).toHaveTextContent("4 字段 · 1 示例条目");
    expect(screen.getByDisplayValue("手冲咖啡豆风味录")).toBeInTheDocument();

    await user.click(screen.getByTestId("ai-schema-confirm-create-btn"));
    await waitFor(() => {
      expect(ipc.createBoard).toHaveBeenCalledWith(
        expect.objectContaining({ name: "手冲咖啡豆风味录" })
      );
      expect(ipc.createBoardItem).toHaveBeenCalledTimes(1);
    });
  });
});

describe("BoardDetailPage - Cards/Table views, counter sync, field editor, and Map canvas + AI map", () => {
  it("switches Cards/Table views, syncs counter +1 with stats bar, and edits custom fields", async () => {
    const user = userEvent.setup();
    vi.mocked(ipc.patchBoardItemField).mockResolvedValue({
      ...MOCK_BOARD_ITEMS[0]!,
      fieldValues: {
        ...MOCK_BOARD_ITEMS[0]!.fieldValues,
        watch_count: 3,
      },
    });
    vi.mocked(ipc.updateBoard).mockImplementation(async (_id, payload) => ({
      ...MOCK_BOARD_DETAIL,
      name: payload.name ?? MOCK_BOARD_DETAIL.name,
      fields: payload.fields ?? MOCK_BOARD_DETAIL.fields,
    }));

    renderAppAt(["/boards/board-movies-1"]);
    expect(await screen.findByTestId("board-detail-page")).toBeInTheDocument();
    expect(screen.getByTestId("board-stats-total")).toHaveTextContent("2");
    expect(screen.getByTestId("board-stats-counter-total")).toHaveTextContent(
      "2"
    );
    expect(screen.getByTestId("board-stats-completion")).toHaveTextContent(
      "50%"
    );

    // Click counter +1 on item 1 -> patches field and updates stats bar to 3
    await user.click(screen.getByTestId("card-counter-inc-bitem-1"));
    await waitFor(() => {
      expect(ipc.patchBoardItemField).toHaveBeenCalledWith({
        itemId: "bitem-1",
        fieldId: "watch_count",
        counterDelta: 1,
      });
    });
    await waitFor(() => {
      expect(screen.getByTestId("board-stats-counter-total")).toHaveTextContent(
        "3"
      );
    });

    // Switch to Table view and back to Cards view
    await user.click(screen.getByTestId("board-view-table-btn"));
    expect(await screen.findByTestId("board-table-view")).toBeInTheDocument();
    await user.click(screen.getByTestId("board-view-cards-btn"));
    expect(await screen.findByTestId("board-cards-grid")).toBeInTheDocument();

    // Open Custom Field Editor, add a new field, save
    await user.click(screen.getByTestId("board-settings-btn"));
    expect(
      await screen.findByTestId("board-settings-dialog")
    ).toBeInTheDocument();
    await user.click(screen.getByTestId("add-board-field-btn"));
    await user.click(screen.getByTestId("board-settings-save-btn"));

    await waitFor(() => {
      expect(ipc.updateBoard).toHaveBeenCalledWith(
        "board-movies-1",
        expect.objectContaining({
          fields: expect.arrayContaining([
            expect.objectContaining({ id: "status" }),
          ]),
        })
      );
      const savedFields =
        vi.mocked(ipc.updateBoard).mock.calls[0]?.[1].fields ?? [];
      expect(savedFields.length).toBe(MOCK_BOARD_DETAIL.fields.length + 1);
    });
  });

  it("renders multi-map canvas with group/item/note nodes, supports in-node +1, and runs AI map preview -> confirm apply", async () => {
    const user = userEvent.setup();
    vi.mocked(ipc.patchBoardItemField).mockResolvedValue({
      ...MOCK_BOARD_ITEMS[0]!,
      fieldValues: {
        ...MOCK_BOARD_ITEMS[0]!.fieldValues,
        watch_count: 3,
      },
    });
    vi.mocked(ipc.aiGenerateBoardMap).mockResolvedValue({
      requestId: "req-map-1",
      boardId: "board-movies-1",
      draft: MOCK_GENERATED_BOARD_MAP_DRAFT,
      providerId: BUILTIN_PROVIDER_IDS.MOCK,
      providerKind: "mock",
      modelUsed: "mock-v1",
      elapsedMs: 55,
      notice: null,
    });
    vi.mocked(ipc.applyGeneratedBoardMap).mockResolvedValue(
      MOCK_BOARD_MAP_DETAIL
    );

    renderAppAt(["/boards/board-movies-1"]);
    await screen.findByTestId("board-detail-page");

    // Switch to Map view
    await user.click(screen.getByTestId("board-view-map-btn"));
    expect(
      await screen.findByTestId("board-map-canvas-wrapper")
    ).toBeInTheDocument();
    expect(screen.getByTestId("board-map-tabs")).toBeInTheDocument();
    expect(screen.getByTestId("board-map-tab-bmap-1")).toBeInTheDocument();
    expect(screen.getByTestId("board-map-tab-bmap-2")).toBeInTheDocument();

    // Group, Item, and Note nodes render inside canvas
    expect(
      await screen.findByTestId("map-group-node-node-grp-1")
    ).toHaveTextContent("第一阶段：正传三部曲");
    expect(
      screen.getByTestId("map-item-node-node-item-1")
    ).toHaveTextContent("指环王：护戒使者");
    expect(
      screen.getByTestId("map-note-node-node-note-1")
    ).toHaveTextContent("建议观看加长版体验更佳");
    expect(screen.getByTestId("board-map-completion-badge")).toHaveTextContent(
      "50%"
    );

    // Click in-node counter +1 -> patches item and syncs top stats bar
    await user.click(screen.getByTestId("map-node-counter-inc-bitem-1"));
    await waitFor(() => {
      expect(ipc.patchBoardItemField).toHaveBeenCalledWith({
        itemId: "bitem-1",
        fieldId: "watch_count",
        counterDelta: 1,
      });
    });

    // Switch to second map tab -> loads bmap-2
    await user.click(screen.getByTestId("board-map-tab-bmap-2"));
    await waitFor(() => {
      expect(ipc.getBoardMap).toHaveBeenCalledWith("bmap-2");
    });

    // Open AI Generate Map dialog -> preview -> confirm apply
    await user.click(screen.getByTestId("map-ai-generate-btn"));
    expect(
      await screen.findByTestId("ai-generate-map-dialog")
    ).toBeInTheDocument();
    await user.type(
      screen.getByTestId("ai-map-prompt-input"),
      "《指环王》完整观影路线"
    );
    await user.click(screen.getByTestId("ai-generate-map-start-btn"));

    expect(
      await screen.findByTestId("ai-map-preview-panel")
    ).toHaveTextContent("AI 中土世界完整路线");
    await user.click(screen.getByTestId("ai-map-apply-confirm-btn"));

    await waitFor(() => {
      expect(ipc.applyGeneratedBoardMap).toHaveBeenCalledWith(
        expect.objectContaining({
          boardId: "board-movies-1",
        })
      );
      expect(ipc.batchUpdateBoardMapLayout).toHaveBeenCalled();
    });
  });
});

describe("Knowledge Base -> DIY Board linkage and Minimal Mode navigation protection", () => {
  it("saves a knowledge item into a DIY board carrying linkedKnowledgeIds and cover media", async () => {
    const user = userEvent.setup();
    vi.mocked(ipc.createBoardItem).mockResolvedValue({
      ...MOCK_BOARD_ITEMS[0]!,
      id: "bitem-from-kb",
      title: MOCK_KNOWLEDGE_ITEM_INBOX.title,
      linkedKnowledgeIds: [MOCK_KNOWLEDGE_ITEM_INBOX.id],
    });

    const onOpenChange = vi.fn();
    render(
      <ToastProvider>
        <SaveKnowledgeToBoardDialog
          open={true}
          onOpenChange={onOpenChange}
          knowledgeItem={MOCK_KNOWLEDGE_ITEM_INBOX}
        />
      </ToastProvider>
    );

    expect(
      await screen.findByTestId("save-knowledge-to-board-dialog")
    ).toBeInTheDocument();
    await waitFor(() => {
      expect(ipc.listBoards).toHaveBeenCalled();
    });

    await user.click(screen.getByTestId("confirm-save-knowledge-to-board-btn"));

    await waitFor(() => {
      expect(ipc.createBoardItem).toHaveBeenCalledWith(
        expect.objectContaining({
          boardId: "board-movies-1",
          linkedKnowledgeIds: [MOCK_KNOWLEDGE_ITEM_INBOX.id],
          coverMediaPath: MOCK_KNOWLEDGE_ITEM_INBOX.media[0]?.mediaPath,
        })
      );
    });
  });

  it("shows nav-boards in Standard Mode and hides nav-boards in Minimal Mode while keeping nav-knowledge and nav-workbench", async () => {
    const user = userEvent.setup();

    renderAppAt(["/"]);
    expect(await screen.findByTestId("knowledge-page")).toBeInTheDocument();

    // Standard mode sidebar shows DIY Boards entry
    expect(screen.getByTestId("nav-boards")).toBeInTheDocument();
    expect(screen.getByTestId("nav-knowledge")).toBeInTheDocument();
    expect(screen.getByTestId("nav-workbench")).toBeInTheDocument();

    // Toggle to minimal mode -> nav-boards must NOT appear in minimal top nav
    await user.click(screen.getByTestId("toggle-ui-mode-btn"));
    expect(await screen.findByTestId("minimal-layout")).toBeInTheDocument();
    expect(screen.getByTestId("nav-knowledge")).toBeInTheDocument();
    expect(screen.getByTestId("nav-workbench")).toBeInTheDocument();
    expect(screen.queryByTestId("nav-boards")).not.toBeInTheDocument();

    // Toggle back to standard mode -> nav-boards returns cleanly
    await user.click(screen.getByTestId("toggle-ui-mode-btn"));
    expect(await screen.findByTestId("nav-boards")).toBeInTheDocument();
  });
});
