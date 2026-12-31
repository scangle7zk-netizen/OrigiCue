import * as React from "react";
import {
  Background,
  BackgroundVariant,
  Controls,
  MarkerType,
  MiniMap,
  ReactFlow,
  ReactFlowProvider,
  addEdge,
  useEdgesState,
  useNodesState,
  useReactFlow,
  type Connection,
  type Edge,
  type Node,
  type NodeTypes,
  type Viewport,
} from "@xyflow/react";
import { toPng } from "html-to-image";
import {
  ArrowDownWideNarrow,
  ArrowRightFromLine,
  FolderPlus,
  ImageDown,
  Loader2,
  Maximize,
  PanelLeftClose,
  PanelLeftOpen,
  Pencil,
  Plus,
  Search,
  Sparkles,
  StickyNote,
  Trash2,
} from "lucide-react";
import { AiGenerateMapDialog } from "@/components/boards/AiGenerateMapDialog";
import {
  BoardGroupFlowNode,
  BoardItemFlowNode,
  BoardNoteFlowNode,
  type GroupNodeData,
  type ItemNodeData,
  type NoteNodeData,
} from "@/components/boards/BoardMapNodes";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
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
import { Switch } from "@/components/ui/switch";
import { Textarea } from "@/components/ui/textarea";
import { useToast } from "@/hooks/use-toast";
import {
  DEFAULT_GROUP_NODE_HEIGHT,
  DEFAULT_GROUP_NODE_WIDTH,
  GROUP_NOTE_COLORS,
  computeAutoLayoutForMap,
  computeBoardStats,
  getPrimaryCounterField,
  getPrimaryStatusField,
} from "@/lib/boards";
import {
  formatIpcError,
  ipc,
  isTauriRuntime,
  pickBoardMapPngSavePath,
} from "@/lib/ipc";
import { cn } from "@/lib/utils";
import {
  BOARD_MAP_EDGE_TYPE_LABELS,
  type BoardDetail,
  type BoardFieldDef,
  type BoardItem,
  type BoardMapDetail,
  type BoardMapDirection,
  type BoardMapEdge,
  type BoardMapEdgeType,
  type BoardMapNode,
  type BoardMapNodeLayoutPatch,
} from "@/types";

const NODE_TYPES: NodeTypes = {
  item: BoardItemFlowNode,
  group: BoardGroupFlowNode,
  note: BoardNoteFlowNode,
};

export interface BoardMapCanvasProps {
  board: BoardDetail;
  allItems: BoardItem[];
  onBoardMapsChanged: () => Promise<void>;
  onItemPatched: (updated: BoardItem) => void;
  onItemCreated: (created: BoardItem) => void;
  onOpenItemDetail: (item: BoardItem) => void;
}

function BoardMapCanvasInner({
  board,
  allItems,
  onBoardMapsChanged,
  onItemPatched,
  onItemCreated,
  onOpenItemDetail,
}: BoardMapCanvasProps) {
  const { toast } = useToast();
  const reactFlow = useReactFlow();
  const canvasContainerRef = React.useRef<HTMLDivElement | null>(null);

  const [activeMapId, setActiveMapId] = React.useState<string | null>(
    board.maps[0]?.id ?? null
  );
  const [mapDetail, setMapDetail] = React.useState<BoardMapDetail | null>(null);
  const [loadingMap, setLoadingMap] = React.useState(false);

  const [nodes, setNodes, onNodesChange] = useNodesState<Node>([]);
  const [edges, setEdges, onEdgesChange] = useEdgesState<Edge>([]);

  // Left item drawer state
  const [drawerOpen, setDrawerOpen] = React.useState(true);
  const [itemSearch, setItemSearch] = React.useState("");
  const [quickNewTitle, setQuickNewTitle] = React.useState("");
  const [creatingQuickItem, setCreatingQuickItem] = React.useState(false);

  // Selection inspector state
  const [selectedNodeId, setSelectedNodeId] = React.useState<string | null>(
    null
  );
  const [selectedEdgeId, setSelectedEdgeId] = React.useState<string | null>(
    null
  );

  // Map CRUD modals
  const [mapModalMode, setMapModalMode] = React.useState<
    "create" | "rename" | null
  >(null);
  const [mapNameDraft, setMapNameDraft] = React.useState("");
  const [mapDirectionDraft, setMapDirectionDraft] =
    React.useState<BoardMapDirection>("LR");
  const [savingMapMeta, setSavingMapMeta] = React.useState(false);

  // AI Generate Map dialog & PNG export state
  const [aiMapDialogOpen, setAiMapDialogOpen] = React.useState(false);
  const [exportingPng, setExportingPng] = React.useState(false);

  const layoutTimerRef = React.useRef<number | null>(null);

  const primaryStatusField = React.useMemo(
    () => getPrimaryStatusField(board.fields),
    [board.fields]
  );
  const primaryCounterField = React.useMemo(
    () => getPrimaryCounterField(board.fields),
    [board.fields]
  );

  const itemsById = React.useMemo(() => {
    const map: Record<string, BoardItem> = {
      ...(mapDetail?.itemsById ?? {}),
    };
    for (const item of allItems) {
      map[item.id] = item;
    }
    return map;
  }, [mapDetail?.itemsById, allItems]);

  // Keep activeMapId valid when board maps change
  React.useEffect(() => {
    if (board.maps.length === 0) {
      setActiveMapId(null);
      setMapDetail(null);
      return;
    }
    if (!activeMapId || !board.maps.some((m) => m.id === activeMapId)) {
      setActiveMapId(board.maps[0]?.id ?? null);
    }
  }, [board.maps, activeMapId]);

  const handleCycleStatus = React.useCallback(
    async (item: BoardItem, field: BoardFieldDef) => {
      if (field.options.length === 0) return;
      const cur = item.fieldValues[field.id];
      const idx = field.options.findIndex((o) => o.value === cur);
      const nextOpt = field.options[(idx + 1) % field.options.length];
      if (!nextOpt) return;
      try {
        const updated = await ipc.patchBoardItemField({
          itemId: item.id,
          fieldId: field.id,
          value: nextOpt.value,
        });
        onItemPatched(updated);
      } catch (err) {
        toast({
          title: "更新状态失败",
          description: formatIpcError(err),
          variant: "error",
        });
      }
    },
    [onItemPatched, toast]
  );

  const handleDeltaCounter = React.useCallback(
    async (item: BoardItem, field: BoardFieldDef, delta: number) => {
      try {
        const updated = await ipc.patchBoardItemField({
          itemId: item.id,
          fieldId: field.id,
          counterDelta: delta,
        });
        onItemPatched(updated);
      } catch (err) {
        toast({
          title: "更新计数失败",
          description: formatIpcError(err),
          variant: "error",
        });
      }
    },
    [onItemPatched, toast]
  );

  // Convert BoardMapDetail -> React Flow Nodes & Edges (groups MUST precede children in React Flow v12)
  const buildFlowGraph = React.useCallback(
    (detail: BoardMapDetail) => {
      const sortedNodes = [...detail.nodes].sort((a, b) => {
        if (a.nodeType === "group" && b.nodeType !== "group") return -1;
        if (a.nodeType !== "group" && b.nodeType === "group") return 1;
        return a.zIndex - b.zIndex;
      });

      const validGroupIds = new Set(
        sortedNodes.filter((n) => n.nodeType === "group").map((n) => n.id)
      );

      const flowNodes: Node[] = sortedNodes.map((n) => {
        const parentId =
          n.parentGroupId && validGroupIds.has(n.parentGroupId)
            ? n.parentGroupId
            : undefined;

        if (n.nodeType === "group") {
          const data: GroupNodeData = {
            boardNodeId: n.id,
            label: n.label,
            color: n.color ?? "#6366f1",
          };
          return {
            id: n.id,
            type: "group",
            position: { x: n.x, y: n.y },
            style: {
              width: n.width ?? DEFAULT_GROUP_NODE_WIDTH,
              height: n.height ?? DEFAULT_GROUP_NODE_HEIGHT,
            },
            zIndex: 0,
            data,
          };
        }

        if (n.nodeType === "note") {
          const data: NoteNodeData = {
            boardNodeId: n.id,
            label: n.label,
            noteText: n.noteText,
            color: n.color ?? "#f59e0b",
          };
          return {
            id: n.id,
            type: "note",
            position: { x: n.x, y: n.y },
            parentId,
            extent: parentId ? ("parent" as const) : undefined,
            zIndex: Math.max(n.zIndex, 10),
            data,
          };
        }

        const resolvedItem = n.itemId ? (itemsById[n.itemId] ?? null) : null;
        const data: ItemNodeData = {
          boardNodeId: n.id,
          item: resolvedItem,
          fallbackLabel: n.label,
          primaryStatusField,
          primaryCounterField,
          onCycleStatus: (it, fld) => void handleCycleStatus(it, fld),
          onDeltaCounter: (it, fld, d) => void handleDeltaCounter(it, fld, d),
          onOpenItem: onOpenItemDetail,
        };
        return {
          id: n.id,
          type: "item",
          position: { x: n.x, y: n.y },
          parentId,
          extent: parentId ? ("parent" as const) : undefined,
          zIndex: Math.max(n.zIndex, 10),
          data,
        };
      });

      const flowEdges: Edge[] = detail.edges.map((e) => ({
        id: e.id,
        source: e.sourceNodeId,
        target: e.targetNodeId,
        label: e.label || BOARD_MAP_EDGE_TYPE_LABELS[e.edgeType],
        animated: e.animated,
        markerEnd: { type: MarkerType.ArrowClosed },
        data: { boardEdge: e },
      }));

      setNodes(flowNodes);
      setEdges(flowEdges);
    },
    [
      itemsById,
      primaryStatusField,
      primaryCounterField,
      handleCycleStatus,
      handleDeltaCounter,
      onOpenItemDetail,
      setNodes,
      setEdges,
    ]
  );

  const loadMapDetail = React.useCallback(
    async (mapId: string) => {
      setLoadingMap(true);
      try {
        const detail = await ipc.getBoardMap(mapId);
        setMapDetail(detail);
        setSelectedNodeId(null);
        setSelectedEdgeId(null);
      } catch (err) {
        toast({
          title: "加载系列导图失败",
          description: formatIpcError(err),
          variant: "error",
        });
      } finally {
        setLoadingMap(false);
      }
    },
    [toast]
  );

  React.useEffect(() => {
    if (activeMapId) {
      void loadMapDetail(activeMapId);
    }
  }, [activeMapId, loadMapDetail]);

  React.useEffect(() => {
    if (mapDetail) {
      buildFlowGraph(mapDetail);
    } else {
      setNodes([]);
      setEdges([]);
    }
  }, [mapDetail, buildFlowGraph, setNodes, setEdges]);

  React.useEffect(() => {
    return () => {
      if (layoutTimerRef.current !== null) {
        window.clearTimeout(layoutTimerRef.current);
      }
    };
  }, []);

  // Debounced layout save
  const schedulePersistLayout = React.useCallback(
    (flowNodes: Node[], viewport?: Viewport) => {
      if (!activeMapId) return;
      if (layoutTimerRef.current !== null) {
        window.clearTimeout(layoutTimerRef.current);
      }
      layoutTimerRef.current = window.setTimeout(() => {
        const patches: BoardMapNodeLayoutPatch[] = flowNodes.map((fn) => ({
          nodeId: fn.id,
          x: Math.round(fn.position.x),
          y: Math.round(fn.position.y),
          width:
            typeof fn.measured?.width === "number"
              ? Math.round(fn.measured.width)
              : typeof fn.style?.width === "number"
                ? Math.round(fn.style.width)
                : null,
          height:
            typeof fn.measured?.height === "number"
              ? Math.round(fn.measured.height)
              : typeof fn.style?.height === "number"
                ? Math.round(fn.style.height)
                : null,
          parentGroupId: fn.parentId ?? null,
          zIndex: fn.type === "group" ? 0 : 10,
        }));

        void ipc
          .batchUpdateBoardMapLayout({
            mapId: activeMapId,
            nodes: patches,
            viewport: viewport
              ? { x: viewport.x, y: viewport.y, zoom: viewport.zoom }
              : undefined,
          })
          .catch(() => {});
      }, 450);
    },
    [activeMapId]
  );

  // Per-map independent completion stats
  const mapStats = React.useMemo(() => {
    if (!mapDetail) return null;
    const uniqueItems: BoardItem[] = [];
    const seen = new Set<string>();
    for (const node of mapDetail.nodes) {
      if (node.nodeType === "item" && node.itemId && !seen.has(node.itemId)) {
        seen.add(node.itemId);
        const it = itemsById[node.itemId];
        if (it) uniqueItems.push(it);
      }
    }
    return computeBoardStats(board.fields, uniqueItems);
  }, [mapDetail, itemsById, board.fields]);

  const itemIdsOnMap = React.useMemo(() => {
    const set = new Set<string>();
    for (const n of mapDetail?.nodes ?? []) {
      if (n.itemId) set.add(n.itemId);
    }
    return set;
  }, [mapDetail?.nodes]);

  const filteredDrawerItems = React.useMemo(() => {
    const q = itemSearch.trim().toLowerCase();
    if (!q) return allItems;
    return allItems.filter(
      (it) =>
        it.title.toLowerCase().includes(q) ||
        it.subtitle.toLowerCase().includes(q) ||
        it.tags.some((t) => t.toLowerCase().includes(q))
    );
  }, [allItems, itemSearch]);

  const handleSaveMapModal = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = mapNameDraft.trim();
    if (!trimmed) return;
    setSavingMapMeta(true);
    try {
      if (mapModalMode === "create") {
        const created = await ipc.createBoardMap({
          boardId: board.id,
          name: trimmed,
          direction: mapDirectionDraft,
        });
        await onBoardMapsChanged();
        setActiveMapId(created.map.id);
        setMapDetail(created);
        toast({ title: `已新建导图「${created.map.name}」`, variant: "success" });
      } else if (mapModalMode === "rename" && activeMapId) {
        const updated = await ipc.updateBoardMap(activeMapId, {
          name: trimmed,
          direction: mapDirectionDraft,
        });
        await onBoardMapsChanged();
        setMapDetail(updated);
        toast({ title: `已更新导图名称为「${updated.map.name}」`, variant: "success" });
      }
      setMapModalMode(null);
    } catch (err) {
      toast({
        title: "保存导图失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setSavingMapMeta(false);
    }
  };

  const handleDeleteCurrentMap = async () => {
    if (!activeMapId || !mapDetail) return;
    try {
      await ipc.deleteBoardMap(activeMapId);
      toast({ title: `已删除导图「${mapDetail.map.name}」`, variant: "success" });
      await onBoardMapsChanged();
    } catch (err) {
      toast({
        title: "删除导图失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleAddItemToCanvas = async (item: BoardItem) => {
    if (!activeMapId) {
      toast({ title: "请先新建一张导图", variant: "warning" });
      return;
    }
    const offset = (mapDetail?.nodes.length ?? 0) * 28;
    try {
      const created = await ipc.upsertBoardMapNode({
        mapId: activeMapId,
        nodeType: "item",
        itemId: item.id,
        label: item.title,
        x: 80 + (offset % 320),
        y: 80 + (offset % 240),
        zIndex: 10,
      });
      setMapDetail((prev) =>
        prev
          ? {
              ...prev,
              nodes: [...prev.nodes, created],
              itemsById: { ...prev.itemsById, [item.id]: item },
            }
          : prev
      );
      toast({ title: `已将「${item.title}」加入画布`, variant: "success" });
    } catch (err) {
      toast({
        title: "添加节点失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleQuickCreateAndAdd = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = quickNewTitle.trim();
    if (!trimmed || !activeMapId) return;
    setCreatingQuickItem(true);
    try {
      const createdItem = await ipc.createBoardItem({
        boardId: board.id,
        title: trimmed,
      });
      onItemCreated(createdItem);
      await handleAddItemToCanvas(createdItem);
      setQuickNewTitle("");
    } catch (err) {
      toast({
        title: "新建条目失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setCreatingQuickItem(false);
    }
  };

  const handleAddGroupNode = async () => {
    if (!activeMapId) return;
    const groupCount =
      (mapDetail?.nodes.filter((n) => n.nodeType === "group").length ?? 0) + 1;
    try {
      const created = await ipc.upsertBoardMapNode({
        mapId: activeMapId,
        nodeType: "group",
        label: `阶段分组 ${groupCount}`,
        color:
          GROUP_NOTE_COLORS[groupCount % GROUP_NOTE_COLORS.length]?.value ??
          "#6366f1",
        x: 60 + groupCount * 30,
        y: 60 + groupCount * 20,
        width: DEFAULT_GROUP_NODE_WIDTH,
        height: DEFAULT_GROUP_NODE_HEIGHT,
        zIndex: 0,
      });
      setMapDetail((prev) =>
        prev ? { ...prev, nodes: [...prev.nodes, created] } : prev
      );
      setSelectedNodeId(created.id);
    } catch (err) {
      toast({
        title: "新建分组失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleAddNoteNode = async () => {
    if (!activeMapId) return;
    const offset = (mapDetail?.nodes.length ?? 0) * 24;
    try {
      const created = await ipc.upsertBoardMapNode({
        mapId: activeMapId,
        nodeType: "note",
        label: "观看提示",
        noteText: "点击选中可在右侧修改备注内容与配色。",
        color: "#f59e0b",
        x: 120 + (offset % 260),
        y: 120 + (offset % 180),
        zIndex: 10,
      });
      setMapDetail((prev) =>
        prev ? { ...prev, nodes: [...prev.nodes, created] } : prev
      );
      setSelectedNodeId(created.id);
    } catch (err) {
      toast({
        title: "新建备注失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleConnect = React.useCallback(
    async (connection: Connection) => {
      if (!activeMapId || !connection.source || !connection.target) return;
      if (connection.source === connection.target) return;
      try {
        const created = await ipc.upsertBoardMapEdge({
          mapId: activeMapId,
          sourceNodeId: connection.source,
          targetNodeId: connection.target,
          edgeType: "order",
          label: BOARD_MAP_EDGE_TYPE_LABELS.order,
          animated: false,
        });
        setMapDetail((prev) =>
          prev ? { ...prev, edges: [...prev.edges, created] } : prev
        );
        setEdges((eds) =>
          addEdge(
            {
              ...connection,
              id: created.id,
              label: created.label,
              markerEnd: { type: MarkerType.ArrowClosed },
              data: { boardEdge: created },
            },
            eds
          )
        );
        setSelectedEdgeId(created.id);
        setSelectedNodeId(null);
      } catch (err) {
        toast({
          title: "创建连线失败",
          description: formatIpcError(err),
          variant: "error",
        });
      }
    },
    [activeMapId, setEdges, toast]
  );

  const runAutoLayout = React.useCallback(
    async (direction: BoardMapDirection, detailOverride?: BoardMapDetail) => {
      const targetDetail = detailOverride ?? mapDetail;
      if (!targetDetail || targetDetail.nodes.length === 0) return;

      const patches = computeAutoLayoutForMap(
        targetDetail.nodes,
        targetDetail.edges,
        direction
      );

      try {
        const updated = await ipc.batchUpdateBoardMapLayout({
          mapId: targetDetail.map.id,
          nodes: patches,
        });
        if (updated.map.direction !== direction) {
          await ipc.updateBoardMap(targetDetail.map.id, { direction });
        }
        setMapDetail({
          ...updated,
          map: { ...updated.map, direction },
        });
        window.setTimeout(() => {
          void reactFlow.fitView({ padding: 0.16, duration: 250 });
        }, 60);
        toast({
          title:
            direction === "LR"
              ? "已按横向时间线自动排版"
              : "已按纵向树状自动排版",
          variant: "success",
        });
      } catch (err) {
        toast({
          title: "自动排版失败",
          description: formatIpcError(err),
          variant: "error",
        });
      }
    },
    [mapDetail, reactFlow, toast]
  );

  const handleExportPng = async () => {
    if (!activeMapId || !mapDetail || !canvasContainerRef.current) return;
    setExportingPng(true);
    try {
      const safeName =
        `${board.name}-${mapDetail.map.name}`.replace(/[\\/:*?"<>|]/g, "_") ||
        "series-map";
      const outputPath = await pickBoardMapPngSavePath(safeName);
      if (isTauriRuntime() && !outputPath) {
        return;
      }

      const dataUrl = await toPng(canvasContainerRef.current, {
        cacheBust: true,
        pixelRatio: 2,
        filter: (domNode) => {
          if (domNode instanceof HTMLElement) {
            if (
              domNode.classList.contains("react-flow__controls") ||
              domNode.classList.contains("react-flow__minimap")
            ) {
              return false;
            }
          }
          return true;
        },
      });

      if (outputPath) {
        const saved = await ipc.saveBoardMapPng({
          mapId: activeMapId,
          pngBase64: dataUrl,
          outputPath,
        });
        toast({
          title: "导图 PNG 已安全导出",
          description: saved.writtenPath,
          variant: "success",
        });
      } else {
        // Pure browser preview fallback
        const link = document.createElement("a");
        link.download = `${safeName}.png`;
        link.href = dataUrl;
        link.click();
        toast({ title: "导图 PNG 已下载", variant: "success" });
      }
    } catch (err) {
      toast({
        title: "导出 PNG 失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setExportingPng(false);
    }
  };

  // Selected node & edge helpers
  const selectedBoardNode: BoardMapNode | null = React.useMemo(
    () => mapDetail?.nodes.find((n) => n.id === selectedNodeId) ?? null,
    [mapDetail?.nodes, selectedNodeId]
  );
  const selectedBoardEdge: BoardMapEdge | null = React.useMemo(
    () => mapDetail?.edges.find((e) => e.id === selectedEdgeId) ?? null,
    [mapDetail?.edges, selectedEdgeId]
  );
  const availableGroups = React.useMemo(
    () => (mapDetail?.nodes ?? []).filter((n) => n.nodeType === "group"),
    [mapDetail?.nodes]
  );

  const handleUpdateSelectedNode = async (
    patch: Partial<{
      label: string;
      noteText: string;
      color: string | null;
      parentGroupId: string | null;
    }>
  ) => {
    if (!selectedBoardNode || !activeMapId) return;
    try {
      const updated = await ipc.upsertBoardMapNode({
        id: selectedBoardNode.id,
        mapId: activeMapId,
        nodeType: selectedBoardNode.nodeType,
        itemId: selectedBoardNode.itemId,
        parentGroupId:
          patch.parentGroupId !== undefined
            ? patch.parentGroupId
            : selectedBoardNode.parentGroupId,
        label: patch.label ?? selectedBoardNode.label,
        noteText: patch.noteText ?? selectedBoardNode.noteText,
        color: patch.color !== undefined ? patch.color : selectedBoardNode.color,
        x:
          patch.parentGroupId !== undefined &&
          patch.parentGroupId !== selectedBoardNode.parentGroupId
            ? 28
            : selectedBoardNode.x,
        y:
          patch.parentGroupId !== undefined &&
          patch.parentGroupId !== selectedBoardNode.parentGroupId
            ? 52
            : selectedBoardNode.y,
        width: selectedBoardNode.width,
        height: selectedBoardNode.height,
        zIndex: selectedBoardNode.zIndex,
      });
      setMapDetail((prev) =>
        prev
          ? {
              ...prev,
              nodes: prev.nodes.map((n) => (n.id === updated.id ? updated : n)),
            }
          : prev
      );
    } catch (err) {
      toast({
        title: "更新节点失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleDeleteSelectedNode = async () => {
    if (!selectedBoardNode) return;
    try {
      await ipc.deleteBoardMapNode(selectedBoardNode.id);
      setMapDetail((prev) =>
        prev
          ? {
              ...prev,
              nodes: prev.nodes
                .filter((n) => n.id !== selectedBoardNode.id)
                .map((n) =>
                  n.parentGroupId === selectedBoardNode.id
                    ? { ...n, parentGroupId: null }
                    : n
                ),
              edges: prev.edges.filter(
                (e) =>
                  e.sourceNodeId !== selectedBoardNode.id &&
                  e.targetNodeId !== selectedBoardNode.id
              ),
            }
          : prev
      );
      setSelectedNodeId(null);
      toast({ title: "已从画布移除该节点", variant: "default" });
    } catch (err) {
      toast({
        title: "移除节点失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleUpdateSelectedEdge = async (
    patch: Partial<{
      edgeType: BoardMapEdgeType;
      label: string;
      animated: boolean;
    }>
  ) => {
    if (!selectedBoardEdge || !activeMapId) return;
    const nextType = patch.edgeType ?? selectedBoardEdge.edgeType;
    const nextLabel =
      patch.label !== undefined
        ? patch.label
        : patch.edgeType
          ? BOARD_MAP_EDGE_TYPE_LABELS[patch.edgeType]
          : selectedBoardEdge.label;
    try {
      const updated = await ipc.upsertBoardMapEdge({
        id: selectedBoardEdge.id,
        mapId: activeMapId,
        sourceNodeId: selectedBoardEdge.sourceNodeId,
        targetNodeId: selectedBoardEdge.targetNodeId,
        edgeType: nextType,
        label: nextLabel,
        animated: patch.animated ?? selectedBoardEdge.animated,
      });
      setMapDetail((prev) =>
        prev
          ? {
              ...prev,
              edges: prev.edges.map((e) => (e.id === updated.id ? updated : e)),
            }
          : prev
      );
    } catch (err) {
      toast({
        title: "更新连线失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleDeleteSelectedEdge = async () => {
    if (!selectedBoardEdge) return;
    try {
      await ipc.deleteBoardMapEdge(selectedBoardEdge.id);
      setMapDetail((prev) =>
        prev
          ? {
              ...prev,
              edges: prev.edges.filter((e) => e.id !== selectedBoardEdge.id),
            }
          : prev
      );
      setSelectedEdgeId(null);
    } catch (err) {
      toast({
        title: "删除连线失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const existingTitleSet = React.useMemo(
    () => new Set(allItems.map((it) => it.title.trim().toLowerCase())),
    [allItems]
  );

  return (
    <div
      data-testid="board-map-canvas-wrapper"
      className="flex flex-col gap-3"
    >
      {/* Top Map Tabs + Per-Map Stats */}
      <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-border/80 bg-card px-3 py-2">
        <div className="flex flex-wrap items-center gap-1.5" data-testid="board-map-tabs">
          {board.maps.map((m) => {
            const active = m.id === activeMapId;
            return (
              <button
                key={m.id}
                type="button"
                data-testid={`board-map-tab-${m.id}`}
                onClick={() => setActiveMapId(m.id)}
                className={cn(
                  "inline-flex items-center gap-1.5 rounded-lg border px-2.5 py-1 text-xs font-medium transition-colors",
                  active
                    ? "border-primary bg-primary text-primary-foreground"
                    : "border-border/80 bg-background text-muted-foreground hover:text-foreground"
                )}
              >
                <span>{m.name}</span>
                <span className="font-mono text-[10px] opacity-80">
                  ({m.nodeCount})
                </span>
              </button>
            );
          })}

          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={() => {
              setMapNameDraft(`新系列导图 ${board.maps.length + 1}`);
              setMapDirectionDraft("LR");
              setMapModalMode("create");
            }}
            data-testid="create-board-map-btn"
            className="h-7 gap-1 px-2 text-xs"
          >
            <Plus className="h-3.5 w-3.5" />
            新建导图
          </Button>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {mapStats && mapStats.totalItems > 0 && (
            <Badge
              variant="accent"
              data-testid="board-map-completion-badge"
              className="font-mono text-[11px]"
            >
              本导图{mapStats.completedLabel} {mapStats.completedCount}/
              {mapStats.totalItems} · {mapStats.completionRate}%
            </Badge>
          )}

          {mapDetail && (
            <div className="flex items-center gap-1">
              <Button
                type="button"
                variant="ghost"
                size="icon"
                onClick={() => {
                  setMapNameDraft(mapDetail.map.name);
                  setMapDirectionDraft(mapDetail.map.direction);
                  setMapModalMode("rename");
                }}
                aria-label="重命名当前导图"
                className="h-7 w-7 text-muted-foreground hover:text-foreground"
              >
                <Pencil className="h-3.5 w-3.5" />
              </Button>
              <Button
                type="button"
                variant="ghost"
                size="icon"
                onClick={() => void handleDeleteCurrentMap()}
                aria-label="删除当前导图"
                className="h-7 w-7 text-muted-foreground hover:text-destructive"
              >
                <Trash2 className="h-3.5 w-3.5" />
              </Button>
            </div>
          )}
        </div>
      </div>

      {/* Canvas Toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-border/80 bg-card/80 px-3 py-2">
        <div className="flex flex-wrap items-center gap-1.5">
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={() => setDrawerOpen((v) => !v)}
            className="h-8 gap-1 px-2.5 text-xs"
          >
            {drawerOpen ? (
              <PanelLeftClose className="h-3.5 w-3.5" />
            ) : (
              <PanelLeftOpen className="h-3.5 w-3.5" />
            )}
            面板条目
          </Button>
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={!activeMapId}
            onClick={() => void handleAddGroupNode()}
            data-testid="map-add-group-btn"
            className="h-8 gap-1 px-2.5 text-xs"
          >
            <FolderPlus className="h-3.5 w-3.5" />
            + 分组
          </Button>
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={!activeMapId}
            onClick={() => void handleAddNoteNode()}
            data-testid="map-add-note-btn"
            className="h-8 gap-1 px-2.5 text-xs"
          >
            <StickyNote className="h-3.5 w-3.5" />
            + 备注
          </Button>
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={!mapDetail || mapDetail.nodes.length === 0}
            onClick={() => void runAutoLayout("LR")}
            data-testid="map-layout-lr-btn"
            className="h-8 gap-1 px-2.5 text-xs"
            title="按横向时间线自动排版"
          >
            <ArrowRightFromLine className="h-3.5 w-3.5" />
            横向排版
          </Button>
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={!mapDetail || mapDetail.nodes.length === 0}
            onClick={() => void runAutoLayout("TB")}
            data-testid="map-layout-tb-btn"
            className="h-8 gap-1 px-2.5 text-xs"
            title="按纵向树状自动排版"
          >
            <ArrowDownWideNarrow className="h-3.5 w-3.5" />
            纵向排版
          </Button>
          <Button
            type="button"
            variant="ghost"
            size="sm"
            disabled={!mapDetail}
            onClick={() => void reactFlow.fitView({ padding: 0.16, duration: 250 })}
            className="h-8 gap-1 px-2 text-xs"
          >
            <Maximize className="h-3.5 w-3.5" />
            适应画布
          </Button>
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          <Button
            type="button"
            size="sm"
            onClick={() => setAiMapDialogOpen(true)}
            data-testid="map-ai-generate-btn"
            className="h-8 gap-1.5 px-3 text-xs"
          >
            <Sparkles className="h-3.5 w-3.5" />
            AI 生成导图
          </Button>
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={!activeMapId || exportingPng}
            onClick={() => void handleExportPng()}
            data-testid="map-export-png-btn"
            className="h-8 gap-1 px-2.5 text-xs"
          >
            {exportingPng ? (
              <Loader2 className="h-3.5 w-3.5 animate-spin" />
            ) : (
              <ImageDown className="h-3.5 w-3.5" />
            )}
            导出 PNG
          </Button>
        </div>
      </div>

      {/* Main Canvas Area */}
      <div className="relative flex h-[620px] w-full overflow-hidden rounded-xl border border-border/85 bg-background">
        {/* Left Collapsible Board Items Drawer */}
        {drawerOpen && (
          <aside
            data-testid="map-items-drawer"
            className="flex w-64 shrink-0 flex-col border-r border-border/80 bg-card/85"
          >
            <div className="space-y-2 border-b border-border/75 p-3">
              <div className="relative">
                <Search className="pointer-events-none absolute left-2 top-2 h-3.5 w-3.5 text-muted-foreground" />
                <Input
                  value={itemSearch}
                  onChange={(e) => setItemSearch(e.target.value)}
                  placeholder="筛选面板条目..."
                  className="h-7 pl-7 text-xs"
                />
              </div>

              <form
                onSubmit={(e) => void handleQuickCreateAndAdd(e)}
                className="flex gap-1"
              >
                <Input
                  value={quickNewTitle}
                  onChange={(e) => setQuickNewTitle(e.target.value)}
                  disabled={!activeMapId || creatingQuickItem}
                  placeholder="新建条目并加入画布..."
                  className="h-7 flex-1 text-xs"
                />
                <Button
                  type="submit"
                  size="sm"
                  disabled={
                    !activeMapId || creatingQuickItem || !quickNewTitle.trim()
                  }
                  className="h-7 px-2 text-xs"
                >
                  <Plus className="h-3 w-3" />
                </Button>
              </form>
            </div>

            <div className="flex-1 space-y-1.5 overflow-y-auto p-2.5">
              {filteredDrawerItems.length === 0 ? (
                <p className="py-6 text-center text-[11px] text-muted-foreground">
                  暂无匹配条目
                </p>
              ) : (
                filteredDrawerItems.map((it) => {
                  const onMap = itemIdsOnMap.has(it.id);
                  return (
                    <div
                      key={it.id}
                      className="flex items-center justify-between gap-1.5 rounded-lg border border-border/75 bg-background px-2.5 py-1.5 text-xs"
                    >
                      <span className="truncate font-medium text-foreground">
                        {it.title}
                      </span>
                      <Button
                        type="button"
                        size="sm"
                        variant={onMap ? "secondary" : "outline"}
                        disabled={!activeMapId}
                        onClick={() => void handleAddItemToCanvas(it)}
                        data-testid={`drawer-add-item-to-map-${it.id}`}
                        className="h-6 shrink-0 px-2 text-[10px]"
                      >
                        {onMap ? "再加" : "加入"}
                      </Button>
                    </div>
                  );
                })
              )}
            </div>
          </aside>
        )}

        {/* React Flow Canvas */}
        <div
          ref={canvasContainerRef}
          data-testid="board-map-flow-container"
          className="origicue-flow relative flex-1"
        >
          {!activeMapId ? (
            <div className="flex h-full flex-col items-center justify-center gap-3 p-8 text-center">
              <p className="text-sm font-medium text-foreground">
                当前面板还没有系列导图
              </p>
              <p className="max-w-sm text-xs text-muted-foreground">
                点击「新建导图」自由拖拽排版，或使用「AI 生成导图」一键梳理系列时间线与观看顺序。
              </p>
              <div className="flex items-center gap-2">
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  onClick={() => {
                    setMapNameDraft("系列观看导图");
                    setMapDirectionDraft("LR");
                    setMapModalMode("create");
                  }}
                >
                  新建空白导图
                </Button>
                <Button
                  type="button"
                  size="sm"
                  onClick={() => setAiMapDialogOpen(true)}
                  className="gap-1.5"
                >
                  <Sparkles className="h-3.5 w-3.5" />
                  AI 生成导图
                </Button>
              </div>
            </div>
          ) : loadingMap && !mapDetail ? (
            <div className="flex h-full items-center justify-center text-xs text-muted-foreground">
              <Loader2 className="mr-2 h-4 w-4 animate-spin" />
              正在加载导图画布...
            </div>
          ) : (
            <ReactFlow
              nodes={nodes}
              edges={edges}
              nodeTypes={NODE_TYPES}
              onNodesChange={onNodesChange}
              onEdgesChange={onEdgesChange}
              onConnect={(conn) => void handleConnect(conn)}
              onNodeClick={(_, node) => {
                setSelectedNodeId(node.id);
                setSelectedEdgeId(null);
              }}
              onEdgeClick={(_, edge) => {
                setSelectedEdgeId(edge.id);
                setSelectedNodeId(null);
              }}
              onPaneClick={() => {
                setSelectedNodeId(null);
                setSelectedEdgeId(null);
              }}
              onNodeDragStop={() => {
                schedulePersistLayout(reactFlow.getNodes(), reactFlow.getViewport());
              }}
              onMoveEnd={(_, viewport) => {
                schedulePersistLayout(reactFlow.getNodes(), viewport);
              }}
              defaultViewport={
                mapDetail?.map.viewport ?? { x: 40, y: 40, zoom: 0.9 }
              }
              fitView={!mapDetail?.map.viewport}
            >
              <Background
                variant={BackgroundVariant.Dots}
                gap={20}
                size={1}
              />
              <Controls showInteractive={false} />
              <MiniMap pannable zoomable />
            </ReactFlow>
          )}
        </div>

        {/* Right Floating Selection Inspector */}
        {(selectedBoardNode || selectedBoardEdge) && (
          <aside
            data-testid="map-selection-inspector"
            className="w-64 shrink-0 space-y-3 overflow-y-auto border-l border-border/80 bg-card/95 p-3.5"
          >
            {selectedBoardNode && (
              <>
                <div className="flex items-center justify-between">
                  <span className="text-xs font-semibold text-foreground">
                    {selectedBoardNode.nodeType === "group"
                      ? "编辑分组容器"
                      : selectedBoardNode.nodeType === "note"
                        ? "编辑自由备注"
                        : "条目节点设置"}
                  </span>
                  <Button
                    type="button"
                    variant="ghost"
                    size="icon"
                    onClick={() => void handleDeleteSelectedNode()}
                    data-testid="map-delete-selected-node-btn"
                    aria-label="从画布移除节点"
                    className="h-7 w-7 text-muted-foreground hover:text-destructive"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </Button>
                </div>

                {selectedBoardNode.nodeType !== "item" && (
                  <div className="space-y-1.5">
                    <Label className="text-[11px]">标题</Label>
                    <Input
                      value={selectedBoardNode.label}
                      onChange={(e) =>
                        void handleUpdateSelectedNode({ label: e.target.value })
                      }
                      className="h-8 text-xs"
                    />
                  </div>
                )}

                {selectedBoardNode.nodeType === "note" && (
                  <div className="space-y-1.5">
                    <Label className="text-[11px]">便签文字</Label>
                    <Textarea
                      value={selectedBoardNode.noteText}
                      onChange={(e) =>
                        void handleUpdateSelectedNode({
                          noteText: e.target.value,
                        })
                      }
                      rows={4}
                      className="text-xs"
                    />
                  </div>
                )}

                {selectedBoardNode.nodeType !== "item" && (
                  <div className="space-y-1.5">
                    <Label className="text-[11px]">配色</Label>
                    <div className="flex flex-wrap gap-1.5">
                      {GROUP_NOTE_COLORS.map((c) => (
                        <button
                          key={c.value}
                          type="button"
                          onClick={() =>
                            void handleUpdateSelectedNode({ color: c.value })
                          }
                          className={cn(
                            "h-5 w-5 rounded-full border-2",
                            selectedBoardNode.color === c.value
                              ? "scale-110 border-foreground"
                              : "border-transparent"
                          )}
                          style={{ backgroundColor: c.value }}
                        />
                      ))}
                    </div>
                  </div>
                )}

                {selectedBoardNode.nodeType !== "group" && (
                  <div className="space-y-1.5">
                    <Label className="text-[11px]">所属分组容器</Label>
                    <Select
                      value={selectedBoardNode.parentGroupId ?? "__NONE__"}
                      onValueChange={(v) =>
                        void handleUpdateSelectedNode({
                          parentGroupId: v === "__NONE__" ? null : v,
                        })
                      }
                    >
                      <SelectTrigger className="h-8 text-xs">
                        <SelectValue />
                      </SelectTrigger>
                      <SelectContent>
                        <SelectItem value="__NONE__">无分组（独立节点）</SelectItem>
                        {availableGroups.map((g) => (
                          <SelectItem key={g.id} value={g.id}>
                            {g.label}
                          </SelectItem>
                        ))}
                      </SelectContent>
                    </Select>
                  </div>
                )}

                {selectedBoardNode.nodeType === "item" &&
                  selectedBoardNode.itemId &&
                  itemsById[selectedBoardNode.itemId] && (
                    <Button
                      type="button"
                      variant="outline"
                      size="sm"
                      onClick={() =>
                        onOpenItemDetail(itemsById[selectedBoardNode.itemId!]!)
                      }
                      className="w-full text-xs"
                    >
                      打开完整条目详情
                    </Button>
                  )}
              </>
            )}

            {selectedBoardEdge && (
              <>
                <div className="flex items-center justify-between">
                  <span className="text-xs font-semibold text-foreground">
                    编辑关系连线
                  </span>
                  <Button
                    type="button"
                    variant="ghost"
                    size="icon"
                    onClick={() => void handleDeleteSelectedEdge()}
                    data-testid="map-delete-selected-edge-btn"
                    aria-label="删除连线"
                    className="h-7 w-7 text-muted-foreground hover:text-destructive"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </Button>
                </div>

                <div className="space-y-1.5">
                  <Label className="text-[11px]">预设关系类型</Label>
                  <Select
                    value={selectedBoardEdge.edgeType}
                    onValueChange={(v) =>
                      void handleUpdateSelectedEdge({
                        edgeType: v as BoardMapEdgeType,
                      })
                    }
                  >
                    <SelectTrigger className="h-8 text-xs">
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      {(
                        Object.entries(BOARD_MAP_EDGE_TYPE_LABELS) as Array<
                          [BoardMapEdgeType, string]
                        >
                      ).map(([k, label]) => (
                        <SelectItem key={k} value={k}>
                          {label}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                </div>

                <div className="space-y-1.5">
                  <Label className="text-[11px]">连线标签文案</Label>
                  <Input
                    value={selectedBoardEdge.label}
                    onChange={(e) =>
                      void handleUpdateSelectedEdge({ label: e.target.value })
                    }
                    className="h-8 text-xs"
                  />
                </div>

                <div className="flex items-center justify-between rounded-lg border border-border/80 bg-secondary/20 px-2.5 py-2">
                  <Label className="text-[11px]">流光动画线条</Label>
                  <Switch
                    checked={selectedBoardEdge.animated}
                    onCheckedChange={(checked) =>
                      void handleUpdateSelectedEdge({ animated: checked })
                    }
                  />
                </div>
              </>
            )}
          </aside>
        )}
      </div>

      {/* Create / Rename Map Dialog */}
      <Dialog
        open={Boolean(mapModalMode)}
        onOpenChange={(open) => !open && setMapModalMode(null)}
      >
        <DialogContent className="max-w-sm">
          <DialogHeader>
            <DialogTitle>
              {mapModalMode === "rename" ? "重命名系列导图" : "新建系列导图"}
            </DialogTitle>
          </DialogHeader>
          <form onSubmit={(e) => void handleSaveMapModal(e)} className="space-y-3">
            <div className="space-y-1.5">
              <Label htmlFor="board-map-name-input">导图名称</Label>
              <Input
                id="board-map-name-input"
                data-testid="board-map-name-input"
                value={mapNameDraft}
                onChange={(e) => setMapNameDraft(e.target.value)}
                required
                className="h-9 text-xs"
              />
            </div>
            <div className="space-y-1.5">
              <Label>默认排版方向</Label>
              <Select
                value={mapDirectionDraft}
                onValueChange={(v) =>
                  setMapDirectionDraft(v as BoardMapDirection)
                }
              >
                <SelectTrigger className="h-9 text-xs">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="LR">横向时间线（从左到右）</SelectItem>
                  <SelectItem value="TB">纵向树状（从上到下）</SelectItem>
                </SelectContent>
              </Select>
            </div>
            <DialogFooter>
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => setMapModalMode(null)}
              >
                取消
              </Button>
              <Button
                type="submit"
                size="sm"
                disabled={savingMapMeta || !mapNameDraft.trim()}
                data-testid="board-map-modal-submit-btn"
              >
                {savingMapMeta && (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                )}
                保存
              </Button>
            </DialogFooter>
          </form>
        </DialogContent>
      </Dialog>

      {/* AI Generate Series Map Dialog */}
      <AiGenerateMapDialog
        open={aiMapDialogOpen}
        onOpenChange={setAiMapDialogOpen}
        boardId={board.id}
        currentMapId={activeMapId}
        currentMapName={mapDetail?.map.name ?? null}
        existingTitles={existingTitleSet}
        onApplied={async (appliedDetail) => {
          await onBoardMapsChanged();
          setActiveMapId(appliedDetail.map.id);
          setMapDetail(appliedDetail);
          // Immediately run Dagre auto-layout & persist clean positions
          await runAutoLayout(appliedDetail.map.direction, appliedDetail);
        }}
      />
    </div>
  );
}

export function BoardMapCanvas(props: BoardMapCanvasProps) {
  return (
    <ReactFlowProvider>
      <BoardMapCanvasInner {...props} />
    </ReactFlowProvider>
  );
}
