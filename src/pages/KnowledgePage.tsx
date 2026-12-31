import * as React from "react";
import { useNavigate } from "react-router-dom";
import {
  Archive,
  CheckSquare,
  Download,
  FolderCog,
  Inbox,
  LayoutGrid,
  Layers,
  List,
  Loader2,
  Maximize2,
  Pin,
  Search,
  Sparkles,
  Star,
  Tag,
  Trash2,
  X,
} from "lucide-react";
import { BatchOrganizeDialog } from "@/components/knowledge/BatchOrganizeDialog";
import { CategoryManagerDialog } from "@/components/knowledge/CategoryManagerDialog";
import { ClipboardOrganizeDialog } from "@/components/knowledge/ClipboardOrganizeDialog";
import { ExportKnowledgeDialog } from "@/components/knowledge/ExportKnowledgeDialog";
import { KnowledgeCard } from "@/components/knowledge/KnowledgeCard";
import { KnowledgeDetailDrawer } from "@/components/knowledge/KnowledgeDetailDrawer";
import { KnowledgeQuickCaptureBar } from "@/components/knowledge/KnowledgeQuickCaptureBar";
import { SaveKnowledgeToProjectDialog } from "@/components/knowledge/SaveKnowledgeToProjectDialog";
import { TagManagerDialog } from "@/components/knowledge/TagManagerDialog";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Separator } from "@/components/ui/separator";
import { Skeleton } from "@/components/ui/skeleton";
import { useTauriEvent } from "@/hooks/use-tauri-event";
import { useToast } from "@/hooks/use-toast";
import { formatIpcError, ipc } from "@/lib/ipc";
import {
  computeDateFromForPreset,
  type TimeRangePreset,
} from "@/lib/knowledge";
import { cn, generateRequestId } from "@/lib/utils";
import { useAppStore } from "@/stores/app-store";
import {
  IPC_EVENTS,
  KNOWLEDGE_KIND_LABELS,
  type KnowledgeCategory,
  type KnowledgeItem,
  type KnowledgeItemKind,
  type KnowledgeItemStatus,
  type KnowledgeQuery,
  type KnowledgeSortBy,
  type KnowledgeTag,
} from "@/types";

type NavSection =
  | { type: "inbox" }
  | { type: "all" }
  | { type: "favorite" }
  | { type: "pinned" }
  | { type: "archived" }
  | { type: "uncat" }
  | { type: "category"; categoryId: string };

const PAGE_SIZE = 60;

export function KnowledgePage() {
  const navigate = useNavigate();
  const { settings, providers, ffmpegStatus, setInboxCount, toggleUiMode } =
    useAppStore();
  const { toast } = useToast();
  const isMinimal = settings.uiMode === "minimal";

  // Secondary nav & filter state
  const [navSection, setNavSection] = React.useState<NavSection>({
    type: "inbox",
  });
  const [kindFilter, setKindFilter] = React.useState<KnowledgeItemKind | "ALL">(
    "ALL"
  );
  const [statusFilter, setStatusFilter] = React.useState<
    KnowledgeItemStatus | "ALL"
  >("ALL");
  const [selectedTagIds, setSelectedTagIds] = React.useState<string[]>([]);
  const [timePreset, setTimePreset] = React.useState<TimeRangePreset>("all");
  const [sortBy, setSortBy] = React.useState<KnowledgeSortBy>(
    "pinned_updated_desc"
  );
  const [searchInput, setSearchInput] = React.useState("");
  const [debouncedSearch, setDebouncedSearch] = React.useState("");
  const [viewMode, setViewMode] = React.useState<"grid" | "list">("grid");

  // Data state
  const [items, setItems] = React.useState<KnowledgeItem[]>([]);
  const [counts, setCounts] = React.useState({
    total: 0,
    inboxCount: 0,
    organizedCount: 0,
    archivedCount: 0,
    uncategorizedCount: 0,
    totalAll: 0,
  });
  const [categories, setCategories] = React.useState<KnowledgeCategory[]>([]);
  const [tags, setTags] = React.useState<KnowledgeTag[]>([]);
  const [loading, setLoading] = React.useState(true);
  const [loadingMore, setLoadingMore] = React.useState(false);

  // Selection, Ctrl rapid/drag-select state, optional quick-manage mode, active drawer, dialogs & organizing state
  const [selectedIds, setSelectedIds] = React.useState<string[]>([]);
  const [ctrlPressed, setCtrlPressed] = React.useState(false);
  const [quickManageMode, setQuickManageMode] = React.useState(false);
  const lastSelectedIdRef = React.useRef<string | null>(null);
  const dragSelectRef = React.useRef<{
    active: boolean;
    mode: "select" | "deselect";
    visited: Set<string>;
  }>({ active: false, mode: "select", visited: new Set() });
  const suppressNextClickRef = React.useRef(false);
  const [activeDetailItem, setActiveDetailItem] =
    React.useState<KnowledgeItem | null>(null);
  const [organizingIds, setOrganizingIds] = React.useState<Set<string>>(
    () => new Set()
  );

  const [categoryDialogOpen, setCategoryDialogOpen] = React.useState(false);
  const [tagDialogOpen, setTagDialogOpen] = React.useState(false);
  const [batchOrganizeOpen, setBatchOrganizeOpen] = React.useState(false);
  const [batchDeleteOpen, setBatchDeleteOpen] = React.useState(false);
  const [batchDeleting, setBatchDeleting] = React.useState(false);
  const [exportOpen, setExportOpen] = React.useState(false);
  const [clipboardOrganizeItem, setClipboardOrganizeItem] =
    React.useState<KnowledgeItem | null>(null);
  const [saveToProjectItem, setSaveToProjectItem] =
    React.useState<KnowledgeItem | null>(null);

  const defaultOrganizeProvider = React.useMemo(
    () =>
      providers.find((p) => p.id === settings.defaultOrganizeProviderId) ?? null,
    [providers, settings.defaultOrganizeProviderId]
  );
  const isClipboardOrganizeMode =
    defaultOrganizeProvider?.kind === "clipboard_bridge";

  // Debounce search input
  React.useEffect(() => {
    const timer = window.setTimeout(() => {
      setDebouncedSearch(searchInput.trim());
    }, 200);
    return () => window.clearTimeout(timer);
  }, [searchInput]);

  // Build effective KnowledgeQuery from navSection + filter controls
  const activeQuery = React.useMemo<KnowledgeQuery>(() => {
    const query: KnowledgeQuery = {
      kind: kindFilter,
      sort: sortBy,
      limit: PAGE_SIZE,
      offset: 0,
    };

    if (navSection.type === "inbox") {
      query.status = "inbox";
    } else if (navSection.type === "archived") {
      query.status = "archived";
    } else if (navSection.type === "favorite") {
      query.favorite = true;
      if (statusFilter !== "ALL") query.status = statusFilter;
    } else if (navSection.type === "pinned") {
      query.pinned = true;
      if (statusFilter !== "ALL") query.status = statusFilter;
    } else if (navSection.type === "uncat") {
      query.categoryId = "uncategorized";
      if (statusFilter !== "ALL") query.status = statusFilter;
    } else if (navSection.type === "category") {
      query.categoryId = navSection.categoryId;
      if (statusFilter !== "ALL") query.status = statusFilter;
    } else {
      query.status = statusFilter;
    }

    if (selectedTagIds.length > 0) {
      query.tagIds = selectedTagIds;
    }

    const dateFrom = computeDateFromForPreset(timePreset);
    if (dateFrom) {
      query.dateFrom = dateFrom;
    }

    if (debouncedSearch) {
      query.search = debouncedSearch;
    }

    return query;
  }, [
    navSection,
    kindFilter,
    statusFilter,
    selectedTagIds,
    timePreset,
    sortBy,
    debouncedSearch,
  ]);

  const loadMeta = React.useCallback(async () => {
    try {
      const [catRes, tagRes] = await Promise.all([
        ipc.listKnowledgeCategories(),
        ipc.listKnowledgeTags(),
      ]);
      setCategories(catRes);
      setTags(tagRes);
    } catch {
      // Handled gracefully if backend not yet initialized in isolated test
    }
  }, []);

  const loadItems = React.useCallback(async () => {
    setLoading(true);
    try {
      const res = await ipc.listKnowledgeItems(activeQuery);
      setItems(res.items);
      setCounts({
        total: res.total,
        inboxCount: res.inboxCount,
        organizedCount: res.organizedCount,
        archivedCount: res.archivedCount,
        uncategorizedCount: res.uncategorizedCount ?? 0,
        totalAll: res.totalAll,
      });
      setInboxCount(res.inboxCount);
    } catch (err) {
      toast({
        title: "加载知识库失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setLoading(false);
    }
  }, [activeQuery, setInboxCount, toast]);

  const handleLoadMore = async () => {
    if (loadingMore || items.length >= counts.total) return;
    setLoadingMore(true);
    try {
      const res = await ipc.listKnowledgeItems({
        ...activeQuery,
        limit: PAGE_SIZE,
        offset: items.length,
      });
      setItems((prev) => {
        const seen = new Set(prev.map((it) => it.id));
        const next = res.items.filter((it) => !seen.has(it.id));
        return [...prev, ...next];
      });
      setCounts({
        total: res.total,
        inboxCount: res.inboxCount,
        organizedCount: res.organizedCount,
        archivedCount: res.archivedCount,
        uncategorizedCount: res.uncategorizedCount ?? 0,
        totalAll: res.totalAll,
      });
    } catch (err) {
      toast({
        title: "加载更多条目失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setLoadingMore(false);
    }
  };

  const refreshAllData = React.useCallback(async () => {
    await Promise.all([loadItems(), loadMeta()]);
  }, [loadItems, loadMeta]);

  React.useEffect(() => {
    void loadMeta();
  }, [loadMeta]);

  React.useEffect(() => {
    void loadItems();
  }, [loadItems]);

  // Live sync with cross-window events
  useTauriEvent(IPC_EVENTS.KNOWLEDGE_CHANGED, () => {
    void refreshAllData();
  });

  useTauriEvent(IPC_EVENTS.DROPZONE_CAPTURED, (payload) => {
    toast({
      title: "悬浮投递窗已收录一条新灵感",
      description: payload.title,
      variant: "success",
    });
    void refreshAllData();
  });

  const categoryMap = React.useMemo(() => {
    const map = new Map<string, KnowledgeCategory>();
    for (const c of categories) map.set(c.id, c);
    return map;
  }, [categories]);

  const activeCategory =
    navSection.type === "category"
      ? (categoryMap.get(navSection.categoryId) ?? null)
      : null;

  const ctrlDragSelectEnabled = settings.knowledgeCtrlDragSelect ?? true;
  const shiftRangeSelectEnabled = settings.knowledgeShiftRangeSelect ?? true;
  const quickTrashVisible = settings.knowledgeQuickTrashVisible ?? false;

  React.useEffect(() => {
    if (!quickTrashVisible && quickManageMode) {
      setQuickManageMode(false);
    }
  }, [quickTrashVisible, quickManageMode]);

  const quickSelectActive = ctrlPressed || (quickTrashVisible && quickManageMode);

  const isEditableEventTarget = (target: EventTarget | null): boolean => {
    if (!(target instanceof HTMLElement)) return false;
    const tag = target.tagName;
    return (
      tag === "INPUT" ||
      tag === "TEXTAREA" ||
      tag === "SELECT" ||
      target.isContentEditable
    );
  };

  // Track Ctrl/Cmd key for rapid/drag multi-select + Ctrl+A select-all + Escape clear + Delete confirm
  React.useEffect(() => {
    const noOverlayOpen =
      !activeDetailItem &&
      !batchDeleteOpen &&
      !batchOrganizeOpen &&
      !categoryDialogOpen &&
      !tagDialogOpen &&
      !exportOpen;

    const onKeyDown = (e: KeyboardEvent) => {
      if (
        (e.key === "Control" || e.key === "Meta") &&
        !isEditableEventTarget(e.target)
      ) {
        setCtrlPressed(true);
        return;
      }

      if (
        (e.ctrlKey || e.metaKey) &&
        !e.shiftKey &&
        !e.altKey &&
        e.key.toLowerCase() === "a" &&
        noOverlayOpen &&
        !isEditableEventTarget(e.target) &&
        items.length > 0
      ) {
        e.preventDefault();
        setSelectedIds((prev) =>
          Array.from(new Set([...prev, ...items.map((item) => item.id)]))
        );
        return;
      }

      if (e.key === "Escape" && !isEditableEventTarget(e.target)) {
        if (noOverlayOpen && (selectedIds.length > 0 || quickManageMode)) {
          setSelectedIds([]);
          setQuickManageMode(false);
        }
        return;
      }

      if (
        e.key === "Delete" &&
        selectedIds.length > 0 &&
        !isEditableEventTarget(e.target) &&
        noOverlayOpen
      ) {
        e.preventDefault();
        setBatchDeleteOpen(true);
      }
    };

    const onKeyUp = (e: KeyboardEvent) => {
      if (e.key === "Control" || e.key === "Meta") {
        setCtrlPressed(false);
      }
    };

    const onMouseUp = () => {
      if (dragSelectRef.current.active) {
        dragSelectRef.current.active = false;
        dragSelectRef.current.visited.clear();
        window.setTimeout(() => {
          suppressNextClickRef.current = false;
        }, 0);
      }
    };

    const onWindowBlur = () => {
      setCtrlPressed(false);
      dragSelectRef.current.active = false;
      dragSelectRef.current.visited.clear();
      suppressNextClickRef.current = false;
    };

    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("keyup", onKeyUp);
    window.addEventListener("mouseup", onMouseUp);
    window.addEventListener("blur", onWindowBlur);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("keyup", onKeyUp);
      window.removeEventListener("mouseup", onMouseUp);
      window.removeEventListener("blur", onWindowBlur);
    };
  }, [
    activeDetailItem,
    batchDeleteOpen,
    batchOrganizeOpen,
    categoryDialogOpen,
    exportOpen,
    items,
    quickManageMode,
    selectedIds.length,
    tagDialogOpen,
  ]);

  const toggleSelectItem = (id: string, event?: React.MouseEvent) => {
    if (
      shiftRangeSelectEnabled &&
      event?.shiftKey &&
      lastSelectedIdRef.current
    ) {
      const anchorIdx = items.findIndex(
        (item) => item.id === lastSelectedIdRef.current
      );
      const targetIdx = items.findIndex((item) => item.id === id);
      if (anchorIdx !== -1 && targetIdx !== -1) {
        const start = Math.min(anchorIdx, targetIdx);
        const end = Math.max(anchorIdx, targetIdx);
        const rangeIds = items.slice(start, end + 1).map((item) => item.id);
        setSelectedIds((prev) => Array.from(new Set([...prev, ...rangeIds])));
        lastSelectedIdRef.current = id;
        return;
      }
    }

    setSelectedIds((prev) =>
      prev.includes(id) ? prev.filter((item) => item !== id) : [...prev, id]
    );
    lastSelectedIdRef.current = id;
  };

  const handleCardDragSelectStart = (id: string, event: React.MouseEvent) => {
    if (!ctrlDragSelectEnabled) return;
    if (event.button !== 0 || !(event.ctrlKey || event.metaKey)) return;
    if (
      event.target instanceof HTMLElement &&
      event.target.closest("button, a, input, textarea, select")
    ) {
      return;
    }

    event.preventDefault();
    const mode: "select" | "deselect" = selectedIds.includes(id)
      ? "deselect"
      : "select";
    dragSelectRef.current = {
      active: true,
      mode,
      visited: new Set([id]),
    };
    suppressNextClickRef.current = true;
    lastSelectedIdRef.current = id;
    setSelectedIds((prev) =>
      mode === "select"
        ? prev.includes(id)
          ? prev
          : [...prev, id]
        : prev.filter((item) => item !== id)
    );
  };

  const handleCardDragSelectEnter = (id: string) => {
    if (!dragSelectRef.current.active) return;
    if (dragSelectRef.current.visited.has(id)) return;

    dragSelectRef.current.visited.add(id);
    lastSelectedIdRef.current = id;
    const mode = dragSelectRef.current.mode;
    setSelectedIds((prev) =>
      mode === "select"
        ? prev.includes(id)
          ? prev
          : [...prev, id]
        : prev.filter((item) => item !== id)
    );
  };

  const shouldSuppressCardClick = () => {
    if (suppressNextClickRef.current) {
      suppressNextClickRef.current = false;
      return true;
    }
    return false;
  };

  const ctrlSelectionHint = React.useMemo(() => {
    const parts: string[] = [
      ctrlDragSelectEnabled
        ? "按住 Ctrl 单击跳选或按住左键扫选"
        : "按住 Ctrl 单击跳选",
    ];
    if (shiftRangeSelectEnabled) {
      parts.push("Shift 首尾连选");
    }
    parts.push("Ctrl+A 全选");
    return parts.join(" · ");
  }, [ctrlDragSelectEnabled, shiftRangeSelectEnabled]);

  const allVisibleSelected =
    items.length > 0 && items.every((item) => selectedIds.includes(item.id));

  const handleToggleSelectAllVisible = () => {
    if (items.length === 0) return;
    if (allVisibleSelected) {
      const visibleSet = new Set(items.map((item) => item.id));
      setSelectedIds((prev) => prev.filter((id) => !visibleSet.has(id)));
    } else {
      setSelectedIds((prev) =>
        Array.from(new Set([...prev, ...items.map((item) => item.id)]))
      );
    }
  };

  const handleQuickTrashClick = () => {
    if (selectedIds.length > 0) {
      setBatchDeleteOpen(true);
      return;
    }
    setQuickManageMode((prev) => !prev);
  };

  const renderQuickTrashButton = (compact = false) => (
    <Button
      type="button"
      size="sm"
      onClick={handleQuickTrashClick}
      data-testid="knowledge-quick-trash-btn"
      title={
        selectedIds.length > 0
          ? `删除已选的 ${selectedIds.length} 条灵感（也可按 Delete 键）`
          : quickManageMode
            ? "退出快捷多选模式（Esc）"
            : "快捷管理与删除（点击进入单手多选，或随时按住 Ctrl 勾选/扫选）"
      }
      aria-label={
        selectedIds.length > 0
          ? `删除已选的 ${selectedIds.length} 条灵感`
          : quickManageMode
            ? "退出快捷多选模式"
            : "快捷批量删除管理"
      }
      className={cn(
        compact ? "h-8" : "h-9",
        "shrink-0 gap-1.5 border font-medium transition-all",
        selectedIds.length > 0
          ? "border-red-600 bg-red-600 px-2.5 text-white shadow-sm shadow-red-600/30 hover:bg-red-700"
          : quickManageMode
            ? "border-red-500 bg-red-500/20 px-2.5 text-red-500 ring-1 ring-red-500/50 hover:bg-red-500/30 dark:text-red-400"
            : "border-red-500/45 bg-red-500/15 px-2.5 text-red-600 hover:border-red-500 hover:bg-red-600 hover:text-white dark:text-red-400 dark:hover:text-white"
      )}
    >
      <Trash2 className="h-4 w-4" />
      {selectedIds.length > 0 && (
        <span
          data-testid="knowledge-quick-trash-count"
          className="font-mono text-xs font-semibold"
        >
          {selectedIds.length}
        </span>
      )}
    </Button>
  );

  const toggleTagFilter = (tagId: string) => {
    setSelectedTagIds((prev) =>
      prev.includes(tagId)
        ? prev.filter((id) => id !== tagId)
        : [...prev, tagId]
    );
  };

  const syncUpdatedItemLocally = React.useCallback((updated: KnowledgeItem) => {
    setItems((prev) =>
      prev.map((item) => (item.id === updated.id ? updated : item))
    );
    setActiveDetailItem((prev) => (prev?.id === updated.id ? updated : prev));
  }, []);

  const handleTogglePin = async (item: KnowledgeItem) => {
    try {
      const updated = await ipc.updateKnowledgeItem(item.id, {
        pinned: !item.pinned,
      });
      syncUpdatedItemLocally(updated);
    } catch (err) {
      toast({
        title: "更新置顶状态失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleToggleFavorite = async (item: KnowledgeItem) => {
    try {
      const updated = await ipc.updateKnowledgeItem(item.id, {
        favorite: !item.favorite,
      });
      syncUpdatedItemLocally(updated);
    } catch (err) {
      toast({
        title: "更新收藏状态失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleOrganizeSingle = async (
    item: KnowledgeItem,
    options?: { allowOverwriteTitle?: boolean }
  ) => {
    if (isClipboardOrganizeMode) {
      setClipboardOrganizeItem(item);
      return;
    }

    setOrganizingIds((prev) => new Set(prev).add(item.id));
    try {
      const overwriteTitle = Boolean(options?.allowOverwriteTitle);
      const outcome = await ipc.organizeKnowledgeItem({
        requestId: generateRequestId("org"),
        itemId: item.id,
        providerId: settings.defaultOrganizeProviderId,
        model: settings.defaultOrganizeModel || undefined,
        overwriteTitle,
      });
      syncUpdatedItemLocally(outcome.item);
      await refreshAllData();
      toast({
        title: `已整理「${outcome.item.title || "灵感条目"}」`,
        description: `归类至「${outcome.organizeResult.categoryName}」，支持随时一键撤销。`,
        variant: "success",
      });
    } catch (err) {
      toast({
        title: "整理失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setOrganizingIds((prev) => {
        const next = new Set(prev);
        next.delete(item.id);
        return next;
      });
    }
  };

  const handleUndoOrganize = async (item: KnowledgeItem) => {
    try {
      const restored = await ipc.undoKnowledgeOrganize(item.id);
      syncUpdatedItemLocally(restored);
      await refreshAllData();
      toast({
        title: "已撤销本次整理",
        description: "已恢复整理前的标题、摘要、分类与标签。",
        variant: "success",
      });
    } catch (err) {
      toast({
        title: "撤销整理失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleBatchArchive = async () => {
    if (selectedIds.length === 0) return;
    try {
      const count = await ipc.batchUpdateKnowledgeItems({
        itemIds: selectedIds,
        status: "archived",
      });
      setSelectedIds([]);
      await refreshAllData();
      toast({ title: `已批量归档 ${count} 条灵感`, variant: "success" });
    } catch (err) {
      toast({
        title: "批量归档失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleBatchDelete = async () => {
    if (selectedIds.length === 0) return;
    setBatchDeleting(true);
    try {
      const count = await ipc.batchUpdateKnowledgeItems({
        itemIds: selectedIds,
        delete: true,
      });
      setSelectedIds([]);
      setQuickManageMode(false);
      setBatchDeleteOpen(false);
      await refreshAllData();
      toast({ title: `已批量删除 ${count} 条灵感`, variant: "success" });
    } catch (err) {
      toast({
        title: "批量删除失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setBatchDeleting(false);
    }
  };

  const handleOpenExternalUrl = async (url: string) => {
    try {
      await ipc.openExternalUrl(url);
    } catch (err) {
      toast({
        title: "无法打开链接",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleSendToReverse = (mediaPath: string) => {
    setActiveDetailItem(null);
    navigate("/reverse", { state: { preloadMediaPath: mediaPath } });
  };

  const sectionTitle = React.useMemo(() => {
    switch (navSection.type) {
      case "inbox":
        return "待整理灵感箱";
      case "all":
        return "全部知识条目";
      case "favorite":
        return "我的收藏";
      case "pinned":
        return "置顶条目";
      case "archived":
        return "已归档";
      case "uncat":
        return "未分类条目";
      case "category":
        return activeCategory?.name ?? "分类视图";
    }
  }, [navSection, activeCategory]);

  return (
    <div className="space-y-4" data-testid="knowledge-page">
      {isMinimal ? (
        <div
          data-testid="knowledge-minimal-view"
          className="mx-auto max-w-3xl space-y-4"
        >
          {/* Minimal Quick Capture Bar */}
          <KnowledgeQuickCaptureBar
            ffmpegStatus={ffmpegStatus}
            onCreated={() => {
              void refreshAllData();
            }}
            onMetadataUpdated={(updated) => {
              syncUpdatedItemLocally(updated);
            }}
          />

          {/* Compact Minimal Filter Strip */}
          <div className="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
            <div className="flex items-center gap-1 rounded-lg border border-border/75 bg-secondary/40 p-0.5">
              {(
                [
                  {
                    key: "inbox",
                    label: "待整理",
                    count: counts.inboxCount,
                    testId: "knav-inbox",
                  },
                  {
                    key: "all",
                    label: "全部",
                    count: counts.totalAll,
                    testId: "knav-all",
                  },
                  {
                    key: "favorite",
                    label: "收藏",
                    count: null,
                    testId: "knav-favorite",
                  },
                ] as const
              ).map((tab) => {
                const active = navSection.type === tab.key;
                return (
                  <button
                    key={tab.key}
                    type="button"
                    data-testid={tab.testId}
                    onClick={() => setNavSection({ type: tab.key })}
                    className={cn(
                      "inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium transition-colors",
                      active
                        ? "bg-background text-foreground shadow-sm"
                        : "text-muted-foreground hover:text-foreground"
                    )}
                  >
                    <span>{tab.label}</span>
                    {tab.count !== null && (
                      <span className="font-mono text-[10px] opacity-75">
                        {tab.count}
                      </span>
                    )}
                  </button>
                );
              })}
            </div>

            <div className="flex flex-1 items-center justify-end gap-2">
              <div className="relative flex-1 sm:max-w-xs">
                <Search className="pointer-events-none absolute left-2.5 top-2.5 h-3.5 w-3.5 text-muted-foreground" />
                <Input
                  value={searchInput}
                  onChange={(e) => setSearchInput(e.target.value)}
                  data-testid="knowledge-search-input"
                  placeholder="搜索灵感..."
                  className="h-8 pl-8 pr-7 text-xs"
                />
                {searchInput && (
                  <button
                    type="button"
                    onClick={() => setSearchInput("")}
                    aria-label="清空搜索词"
                    className="absolute right-2 top-2 text-muted-foreground hover:text-foreground"
                  >
                    <X className="h-3.5 w-3.5" />
                  </button>
                )}
              </div>

              {counts.inboxCount > 0 && (
                <Button
                  type="button"
                  size="sm"
                  onClick={() => setBatchOrganizeOpen(true)}
                  data-testid="knowledge-batch-organize-btn"
                  className="h-8 shrink-0 gap-1.5 text-xs"
                >
                  <Sparkles className="h-3.5 w-3.5" />
                  整理待整理
                </Button>
              )}

              {quickTrashVisible && renderQuickTrashButton(true)}
            </div>
          </div>

          {/* Minimal Multi-Select Action Bar (appears when selected, holding Ctrl, or in quick-manage mode) */}
          {(selectedIds.length > 0 ||
            ctrlPressed ||
            (quickTrashVisible && quickManageMode)) && (
            <div
              data-testid="knowledge-selection-bar"
              className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-border/80 bg-card/70 px-3 py-1.5 text-xs"
            >
              <div className="flex flex-wrap items-center gap-1.5">
                {selectedIds.length > 0 ? (
                  <Badge variant="default" className="gap-1 text-[11px]">
                    <CheckSquare className="h-3 w-3" />
                    已选 {selectedIds.length} 条
                  </Badge>
                ) : (
                  <span className="text-[11px] text-muted-foreground">
                    {quickManageMode
                      ? "快捷多选模式：直接点击卡片即可勾选"
                      : ctrlSelectionHint}
                  </span>
                )}
              </div>

              {(selectedIds.length > 0 || quickManageMode) && (
                <div className="flex items-center gap-1.5">
                  {items.length > 0 && (
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      data-testid="knowledge-select-all-btn"
                      onClick={handleToggleSelectAllVisible}
                      className="h-7 px-2 text-xs"
                    >
                      {allVisibleSelected ? "取消全选" : "全选当前"}
                    </Button>
                  )}
                  {selectedIds.length > 0 && (
                    <Button
                      type="button"
                      size="sm"
                      variant="destructive"
                      data-testid="knowledge-batch-delete-btn"
                      onClick={() => setBatchDeleteOpen(true)}
                      className="h-7 gap-1 px-2 text-xs"
                    >
                      <Trash2 className="h-3 w-3" />
                      删除
                    </Button>
                  )}
                  <Button
                    type="button"
                    size="sm"
                    variant="ghost"
                    onClick={() => {
                      setSelectedIds([]);
                      setQuickManageMode(false);
                    }}
                    className="h-7 px-2 text-xs"
                  >
                    {selectedIds.length > 0 ? "取消选择" : "退出"}
                  </Button>
                </div>
              )}
            </div>
          )}

          {/* Focused Vertical Stream */}
          {loading ? (
            <div className="space-y-2.5">
              {[1, 2, 3, 4].map((idx) => (
                <Card key={idx} className="space-y-2 p-3.5">
                  <Skeleton className="h-4 w-2/3" />
                  <Skeleton className="h-3 w-full" />
                </Card>
              ))}
            </div>
          ) : items.length === 0 ? (
            <Card
              data-testid="knowledge-empty-state"
              className="flex flex-col items-center justify-center border-dashed p-10 text-center"
            >
              <div className="mb-2.5 flex h-10 w-10 items-center justify-center rounded-xl border border-border bg-secondary/50 text-muted-foreground">
                <Inbox className="h-4 w-4" />
              </div>
              <h3 className="text-sm font-semibold text-foreground">
                {debouncedSearch
                  ? `未找到包含「${debouncedSearch}」的灵感`
                  : "这里很安静，随手记下第一条灵感吧"}
              </h3>
              <p className="mt-1 text-xs text-muted-foreground">
                在上方输入文字、粘贴链接或按 Ctrl+V 贴图，随时按{" "}
                <kbd className="rounded bg-secondary px-1.5 py-0.5 font-mono text-[10px]">
                  {settings.globalShortcut}
                </kbd>{" "}
                速记。
              </p>
            </Card>
          ) : (
            <>
              <div
                data-testid="knowledge-items-container"
                className="space-y-2"
              >
                {items.map((item) => (
                  <KnowledgeCard
                    key={item.id}
                    item={item}
                    category={
                      item.categoryId ? categoryMap.get(item.categoryId) : null
                    }
                    viewMode="list"
                    searchQuery={debouncedSearch}
                    selected={selectedIds.includes(item.id)}
                    quickSelectActive={quickSelectActive}
                    shiftRangeEnabled={shiftRangeSelectEnabled}
                    organizing={organizingIds.has(item.id)}
                    isClipboardMode={isClipboardOrganizeMode}
                    onToggleSelect={toggleSelectItem}
                    onDragSelectStart={handleCardDragSelectStart}
                    onDragSelectEnter={handleCardDragSelectEnter}
                    shouldSuppressClick={shouldSuppressCardClick}
                    onOpenDetail={setActiveDetailItem}
                    onTogglePin={(it) => void handleTogglePin(it)}
                    onToggleFavorite={(it) => void handleToggleFavorite(it)}
                    onOrganize={(it) => void handleOrganizeSingle(it)}
                    onUndoOrganize={(it) => void handleUndoOrganize(it)}
                    onOpenExternalUrl={(url) => void handleOpenExternalUrl(url)}
                  />
                ))}
              </div>

              {items.length < counts.total && (
                <div className="flex items-center justify-center pt-1">
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    disabled={loadingMore}
                    onClick={() => void handleLoadMore()}
                    data-testid="knowledge-load-more-btn"
                    className="h-8 gap-1.5 text-xs"
                  >
                    {loadingMore && (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    )}
                    加载更多（已显示 {items.length} / 共 {counts.total} 条）
                  </Button>
                </div>
              )}
            </>
          )}

          {/* Subtle Escape Hatch back to Standard Mode */}
          <div className="flex items-center justify-center gap-2 pt-2 text-[11px] text-muted-foreground">
            <span>需要分类树、标签管理、多维筛选或打包导出？</span>
            <button
              type="button"
              onClick={() => void toggleUiMode()}
              className="inline-flex items-center gap-1 font-medium text-foreground underline-offset-4 hover:underline"
            >
              <Maximize2 className="h-3 w-3" />
              切换回完整版
            </button>
          </div>
        </div>
      ) : (
        <>
          {/* Top Header + Global Actions */}
          <div className="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <div className="flex items-center gap-2">
            <h1 className="text-xl font-semibold tracking-tight text-foreground">
              {sectionTitle}
            </h1>
            <Badge variant="secondary" className="font-mono text-[11px]">
              {counts.total} 条
            </Badge>
          </div>
          <p className="mt-0.5 text-xs text-muted-foreground">
            随时收集文本、链接、图片、视频与提示词灵感；所有整理均由您手动触发并支持一键撤销。
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={() => setExportOpen(true)}
            data-testid="knowledge-export-btn"
            className="h-8 gap-1.5 text-xs"
          >
            <Download className="h-3.5 w-3.5" />
            导出知识库
          </Button>
          <Button
            type="button"
            size="sm"
            onClick={() => setBatchOrganizeOpen(true)}
            data-testid="knowledge-batch-organize-btn"
            className="h-8 gap-1.5 text-xs"
          >
            <Sparkles className="h-3.5 w-3.5" />
            批量整理待整理
            {counts.inboxCount > 0 && (
              <Badge
                variant="secondary"
                className="ml-0.5 bg-primary-foreground/20 px-1.5 py-0 font-mono text-[10px] text-primary-foreground"
              >
                {counts.inboxCount}
              </Badge>
            )}
          </Button>
        </div>
      </div>

      {/* Top Quick Capture Bar */}
      <KnowledgeQuickCaptureBar
        ffmpegStatus={ffmpegStatus}
        onCreated={() => {
          void refreshAllData();
        }}
        onMetadataUpdated={(updated) => {
          syncUpdatedItemLocally(updated);
        }}
      />

      {/* Split Layout: Secondary Knowledge Nav + Main Content */}
      <div className="grid grid-cols-1 items-start gap-5 lg:grid-cols-12">
        {/* Left Secondary Navigation */}
        <aside
          data-testid="knowledge-secondary-nav"
          className="space-y-4 rounded-xl border border-border/80 bg-card/70 p-3 lg:col-span-3"
        >
          {/* Core Smart Views */}
          <div className="space-y-0.5">
            {(
              [
                {
                  key: "inbox",
                  label: "待整理",
                  icon: Inbox,
                  count: counts.inboxCount,
                  testId: "knav-inbox",
                },
                {
                  key: "all",
                  label: "全部条目",
                  icon: Layers,
                  count: counts.totalAll,
                  testId: "knav-all",
                },
                {
                  key: "favorite",
                  label: "收藏",
                  icon: Star,
                  count: null,
                  testId: "knav-favorite",
                },
                {
                  key: "pinned",
                  label: "置顶",
                  icon: Pin,
                  count: null,
                  testId: "knav-pinned",
                },
                {
                  key: "archived",
                  label: "归档",
                  icon: Archive,
                  count: counts.archivedCount,
                  testId: "knav-archived",
                },
              ] as const
            ).map((entry) => {
              const Icon = entry.icon;
              const active = navSection.type === entry.key;
              return (
                <button
                  key={entry.key}
                  type="button"
                  data-testid={entry.testId}
                  onClick={() => setNavSection({ type: entry.key })}
                  className={cn(
                    "flex w-full items-center justify-between rounded-lg px-2.5 py-1.5 text-xs transition-colors",
                    active
                      ? "bg-secondary font-semibold text-foreground"
                      : "text-muted-foreground hover:bg-secondary/50 hover:text-foreground"
                  )}
                >
                  <span className="flex items-center gap-2">
                    <Icon className="h-3.5 w-3.5" />
                    {entry.label}
                  </span>
                  {entry.count !== null && (
                    <span className="font-mono text-[11px] opacity-80">
                      {entry.count}
                    </span>
                  )}
                </button>
              );
            })}
          </div>

          <Separator />

          {/* Categories */}
          <div className="space-y-1.5">
            <div className="flex items-center justify-between px-1">
              <span className="text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
                知识分类
              </span>
              <button
                type="button"
                onClick={() => setCategoryDialogOpen(true)}
                data-testid="open-category-manager-btn"
                className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[11px] text-muted-foreground hover:bg-secondary hover:text-foreground"
              >
                <FolderCog className="h-3 w-3" />
                管理分类
              </button>
            </div>

            <div className="space-y-0.5">
              {categories.map((cat) => {
                const active =
                  navSection.type === "category" &&
                  navSection.categoryId === cat.id;
                return (
                  <button
                    key={cat.id}
                    type="button"
                    data-testid={`knav-cat-${cat.id}`}
                    onClick={() =>
                      setNavSection({ type: "category", categoryId: cat.id })
                    }
                    className={cn(
                      "flex w-full items-center justify-between rounded-lg px-2.5 py-1.5 text-xs transition-colors",
                      active
                        ? "bg-secondary font-semibold text-foreground"
                        : "text-muted-foreground hover:bg-secondary/50 hover:text-foreground"
                    )}
                  >
                    <span className="flex min-w-0 items-center gap-2 truncate">
                      <span
                        className="h-2 w-2 shrink-0 rounded-full"
                        style={{ backgroundColor: cat.color || "#6366f1" }}
                      />
                      <span className="truncate">{cat.name}</span>
                    </span>
                    <span className="font-mono text-[11px] opacity-75">
                      {cat.itemCount}
                    </span>
                  </button>
                );
              })}

              <button
                type="button"
                data-testid="knav-uncat"
                onClick={() => setNavSection({ type: "uncat" })}
                className={cn(
                  "flex w-full items-center justify-between rounded-lg px-2.5 py-1.5 text-xs transition-colors",
                  navSection.type === "uncat"
                    ? "bg-secondary font-semibold text-foreground"
                    : "text-muted-foreground hover:bg-secondary/50 hover:text-foreground"
                )}
              >
                <span className="flex items-center gap-2">
                  <span className="h-2 w-2 rounded-full bg-muted-foreground/50" />
                  未分类
                </span>
                <span className="font-mono text-[11px] opacity-75">
                  {counts.uncategorizedCount}
                </span>
              </button>
            </div>
          </div>

          <Separator />

          {/* Popular Tags */}
          <div className="space-y-2">
            <div className="flex items-center justify-between px-1">
              <span className="text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
                热门标签
              </span>
              <button
                type="button"
                onClick={() => setTagDialogOpen(true)}
                data-testid="open-tag-manager-btn"
                className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[11px] text-muted-foreground hover:bg-secondary hover:text-foreground"
              >
                <Tag className="h-3 w-3" />
                管理标签
              </button>
            </div>

            {tags.length === 0 ? (
              <p className="px-1 text-[11px] text-muted-foreground">暂无标签</p>
            ) : (
              <div className="flex flex-wrap gap-1">
                {tags.slice(0, 18).map((tag) => {
                  const active = selectedTagIds.includes(tag.id);
                  return (
                    <button
                      key={tag.id}
                      type="button"
                      data-testid={`knav-tag-${tag.id}`}
                      onClick={() => toggleTagFilter(tag.id)}
                      className={cn(
                        "inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-[11px] transition-colors",
                        active
                          ? "border-primary bg-primary text-primary-foreground"
                          : "border-border/80 bg-background text-muted-foreground hover:text-foreground"
                      )}
                    >
                      <span>#{tag.name}</span>
                      <span className="font-mono text-[10px] opacity-75">
                        {tag.itemCount}
                      </span>
                    </button>
                  );
                })}
              </div>
            )}
          </div>
        </aside>

        {/* Right Browse & Search Column */}
        <div className="space-y-4 lg:col-span-9">
          {/* Search & Combined Filter Toolbar */}
          <div className="space-y-2.5 rounded-xl border border-border/80 bg-card/60 p-3">
            <div className="flex flex-col gap-2 md:flex-row md:items-center">
              <div className="relative flex-1">
                <Search className="pointer-events-none absolute left-2.5 top-2.5 h-4 w-4 text-muted-foreground" />
                <Input
                  value={searchInput}
                  onChange={(e) => setSearchInput(e.target.value)}
                  data-testid="knowledge-search-input"
                  placeholder="全文搜索标题、正文、摘要、链接或标签（支持中英文关键词高亮）..."
                  className="h-9 pl-8 pr-8 text-xs"
                />
                {searchInput && (
                  <button
                    type="button"
                    onClick={() => setSearchInput("")}
                    aria-label="清空搜索词"
                    className="absolute right-2.5 top-2.5 text-muted-foreground hover:text-foreground"
                  >
                    <X className="h-4 w-4" />
                  </button>
                )}
              </div>

              <div className="flex flex-wrap items-center gap-1.5">
                <Select
                  value={kindFilter}
                  onValueChange={(v) =>
                    setKindFilter(v as KnowledgeItemKind | "ALL")
                  }
                >
                  <SelectTrigger
                    data-testid="knowledge-kind-filter"
                    className="h-9 w-28 text-xs"
                  >
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="ALL">全部类型</SelectItem>
                    {(
                      Object.entries(KNOWLEDGE_KIND_LABELS) as Array<
                        [KnowledgeItemKind, string]
                      >
                    ).map(([k, label]) => (
                      <SelectItem key={k} value={k}>
                        {label}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>

                {navSection.type !== "inbox" && navSection.type !== "archived" && (
                  <Select
                    value={statusFilter}
                    onValueChange={(v) =>
                      setStatusFilter(v as KnowledgeItemStatus | "ALL")
                    }
                  >
                    <SelectTrigger className="h-9 w-28 text-xs">
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem value="ALL">全部状态</SelectItem>
                      <SelectItem value="inbox">待整理</SelectItem>
                      <SelectItem value="organized">已整理</SelectItem>
                      <SelectItem value="archived">已归档</SelectItem>
                    </SelectContent>
                  </Select>
                )}

                <Select
                  value={timePreset}
                  onValueChange={(v) => setTimePreset(v as TimeRangePreset)}
                >
                  <SelectTrigger className="h-9 w-28 text-xs">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="all">全部时间</SelectItem>
                    <SelectItem value="today">今天</SelectItem>
                    <SelectItem value="7d">近 7 天</SelectItem>
                    <SelectItem value="30d">近 30 天</SelectItem>
                  </SelectContent>
                </Select>

                <Select
                  value={sortBy}
                  onValueChange={(v) => setSortBy(v as KnowledgeSortBy)}
                >
                  <SelectTrigger className="h-9 w-32 text-xs">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="pinned_updated_desc">置顶优先</SelectItem>
                    <SelectItem value="updated_desc">最近更新</SelectItem>
                    <SelectItem value="created_desc">最新创建</SelectItem>
                    <SelectItem value="created_asc">最早创建</SelectItem>
                    <SelectItem value="title_asc">标题排序</SelectItem>
                  </SelectContent>
                </Select>

                <div className="inline-flex rounded-md border border-border bg-background p-0.5">
                  <button
                    type="button"
                    onClick={() => setViewMode("grid")}
                    data-testid="knowledge-view-grid-btn"
                    aria-label="卡片网格视图"
                    className={cn(
                      "rounded p-1.5 transition-colors",
                      viewMode === "grid"
                        ? "bg-secondary text-foreground"
                        : "text-muted-foreground hover:text-foreground"
                    )}
                  >
                    <LayoutGrid className="h-3.5 w-3.5" />
                  </button>
                  <button
                    type="button"
                    onClick={() => setViewMode("list")}
                    data-testid="knowledge-view-list-btn"
                    aria-label="紧凑列表视图"
                    className={cn(
                      "rounded p-1.5 transition-colors",
                      viewMode === "list"
                        ? "bg-secondary text-foreground"
                        : "text-muted-foreground hover:text-foreground"
                    )}
                  >
                    <List className="h-3.5 w-3.5" />
                  </button>
                </div>

                {quickTrashVisible && renderQuickTrashButton(false)}
              </div>
            </div>

            {/* Active Tag Filters, Ctrl Quick-Select Hint, or Multi-Select Action Bar */}
            {(selectedTagIds.length > 0 ||
              selectedIds.length > 0 ||
              ctrlPressed ||
              (quickTrashVisible && quickManageMode)) && (
              <div
                data-testid="knowledge-selection-bar"
                className="flex flex-wrap items-center justify-between gap-2 border-t border-border/70 pt-2"
              >
                <div className="flex flex-wrap items-center gap-1.5">
                  {selectedTagIds.map((tagId) => {
                    const found = tags.find((t) => t.id === tagId);
                    if (!found) return null;
                    return (
                      <Badge
                        key={tagId}
                        variant="accent"
                        className="cursor-pointer gap-1 text-[11px]"
                        onClick={() => toggleTagFilter(tagId)}
                      >
                        #{found.name}
                        <X className="h-3 w-3" />
                      </Badge>
                    );
                  })}
                  {selectedIds.length > 0 ? (
                    <Badge variant="default" className="gap-1 text-[11px]">
                      <CheckSquare className="h-3 w-3" />
                      已选 {selectedIds.length} 条
                    </Badge>
                  ) : (
                    (ctrlPressed || quickManageMode) && (
                      <Badge
                        variant="outline"
                        className="text-[11px] font-normal text-muted-foreground"
                      >
                        {quickManageMode
                          ? "快捷多选模式：直接点击卡片即可勾选"
                          : ctrlSelectionHint}
                      </Badge>
                    )
                  )}
                </div>

                {(selectedIds.length > 0 || quickManageMode) && (
                  <div className="flex flex-wrap items-center gap-1.5">
                    {items.length > 0 && (
                      <Button
                        type="button"
                        size="sm"
                        variant="outline"
                        data-testid="knowledge-select-all-btn"
                        onClick={handleToggleSelectAllVisible}
                        className="h-7 px-2 text-xs"
                      >
                        {allVisibleSelected ? "取消全选" : "全选当前"}
                      </Button>
                    )}
                    {selectedIds.length > 0 && (
                      <>
                        <Button
                          type="button"
                          size="sm"
                          variant="outline"
                          onClick={() => setBatchOrganizeOpen(true)}
                          className="h-7 gap-1 px-2 text-xs"
                        >
                          <Sparkles className="h-3 w-3" />
                          整理已选
                        </Button>
                        <Button
                          type="button"
                          size="sm"
                          variant="outline"
                          onClick={() => void handleBatchArchive()}
                          className="h-7 gap-1 px-2 text-xs"
                        >
                          <Archive className="h-3 w-3" />
                          归档
                        </Button>
                        <Button
                          type="button"
                          size="sm"
                          variant="destructive"
                          data-testid="knowledge-batch-delete-btn"
                          onClick={() => setBatchDeleteOpen(true)}
                          className="h-7 gap-1 px-2 text-xs"
                        >
                          <Trash2 className="h-3 w-3" />
                          删除
                        </Button>
                      </>
                    )}
                    <Button
                      type="button"
                      size="sm"
                      variant="ghost"
                      onClick={() => {
                        setSelectedIds([]);
                        setQuickManageMode(false);
                      }}
                      className="h-7 px-2 text-xs"
                    >
                      {selectedIds.length > 0 ? "取消选择" : "退出管理"}
                    </Button>
                  </div>
                )}
              </div>
            )}
          </div>

          {/* Items Grid / List */}
          {loading ? (
            <div className="grid grid-cols-1 gap-3.5 md:grid-cols-2 xl:grid-cols-3">
              {[1, 2, 3, 4, 5, 6].map((idx) => (
                <Card key={idx} className="p-4 space-y-3">
                  <Skeleton className="h-28 w-full rounded-lg" />
                  <Skeleton className="h-4 w-3/4" />
                  <Skeleton className="h-3 w-full" />
                </Card>
              ))}
            </div>
          ) : items.length === 0 ? (
            <Card
              data-testid="knowledge-empty-state"
              className="flex flex-col items-center justify-center border-dashed p-12 text-center"
            >
              <div className="mb-3 flex h-12 w-12 items-center justify-center rounded-2xl border border-border bg-secondary/50 text-muted-foreground">
                <Inbox className="h-5 w-5" />
              </div>
              <h3 className="text-sm font-semibold text-foreground">
                {debouncedSearch
                  ? `未找到包含「${debouncedSearch}」的知识条目`
                  : "当前视图暂无灵感条目"}
              </h3>
              <p className="mt-1 max-w-md text-xs text-muted-foreground">
                在上方快捷栏输入灵感、粘贴链接、按 Ctrl+V 贴图或直接拖入文件，也可以随时按{" "}
                <kbd className="rounded bg-secondary px-1.5 py-0.5 font-mono text-[10px]">
                  {settings.globalShortcut}
                </kbd>{" "}
                呼出速记小窗收集。
              </p>
            </Card>
          ) : (
            <>
              <div
                data-testid="knowledge-items-container"
                className={
                  viewMode === "grid"
                    ? "grid grid-cols-1 gap-3.5 md:grid-cols-2 xl:grid-cols-3"
                    : "space-y-2"
                }
              >
                {items.map((item) => (
                  <KnowledgeCard
                    key={item.id}
                    item={item}
                    category={
                      item.categoryId ? categoryMap.get(item.categoryId) : null
                    }
                    viewMode={viewMode}
                    searchQuery={debouncedSearch}
                    selected={selectedIds.includes(item.id)}
                    quickSelectActive={quickSelectActive}
                    shiftRangeEnabled={shiftRangeSelectEnabled}
                    organizing={organizingIds.has(item.id)}
                    isClipboardMode={isClipboardOrganizeMode}
                    onToggleSelect={toggleSelectItem}
                    onDragSelectStart={handleCardDragSelectStart}
                    onDragSelectEnter={handleCardDragSelectEnter}
                    shouldSuppressClick={shouldSuppressCardClick}
                    onOpenDetail={setActiveDetailItem}
                    onTogglePin={(it) => void handleTogglePin(it)}
                    onToggleFavorite={(it) => void handleToggleFavorite(it)}
                    onOrganize={(it) => void handleOrganizeSingle(it)}
                    onUndoOrganize={(it) => void handleUndoOrganize(it)}
                    onOpenExternalUrl={(url) => void handleOpenExternalUrl(url)}
                  />
                ))}
              </div>

              {items.length < counts.total && (
                <div className="flex items-center justify-center pt-2">
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    disabled={loadingMore}
                    onClick={() => void handleLoadMore()}
                    data-testid="knowledge-load-more-btn"
                    className="h-8 gap-1.5 text-xs"
                  >
                    {loadingMore && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
                    加载更多（已显示 {items.length} / 共 {counts.total} 条）
                  </Button>
                </div>
              )}
            </>
          )}
        </div>
      </div>
        </>
      )}

      {/* Right Slide-Over Detail Drawer */}
      <KnowledgeDetailDrawer
        item={activeDetailItem}
        categories={categories}
        ffmpegStatus={ffmpegStatus}
        organizing={
          activeDetailItem ? organizingIds.has(activeDetailItem.id) : false
        }
        isClipboardMode={isClipboardOrganizeMode}
        onClose={() => setActiveDetailItem(null)}
        onUpdated={(updated) => {
          syncUpdatedItemLocally(updated);
          void loadMeta();
        }}
        onDeleted={(deletedId) => {
          setItems((prev) => prev.filter((item) => item.id !== deletedId));
          setSelectedIds((prev) => prev.filter((id) => id !== deletedId));
          void refreshAllData();
        }}
        onOrganize={(it, opts) => handleOrganizeSingle(it, opts)}
        onOpenClipboardOrganize={(it) => setClipboardOrganizeItem(it)}
        onUndoOrganize={(it) => handleUndoOrganize(it)}
        onSendToReverse={handleSendToReverse}
        onOpenSaveToProject={(it) => setSaveToProjectItem(it)}
      />

      {/* Category & Tag Management Dialogs */}
      <CategoryManagerDialog
        open={categoryDialogOpen}
        onOpenChange={setCategoryDialogOpen}
        categories={categories}
        onChanged={refreshAllData}
      />

      <TagManagerDialog
        open={tagDialogOpen}
        onOpenChange={setTagDialogOpen}
        tags={tags}
        onChanged={refreshAllData}
      />

      {/* Batch Organize Dialog */}
      <BatchOrganizeDialog
        open={batchOrganizeOpen}
        onOpenChange={setBatchOrganizeOpen}
        selectedItemIds={selectedIds}
        inboxCount={counts.inboxCount}
        onCompleted={async () => {
          setSelectedIds([]);
          await refreshAllData();
        }}
      />

      {/* Clipboard Bridge Organize Dialog */}
      <ClipboardOrganizeDialog
        open={Boolean(clipboardOrganizeItem)}
        onOpenChange={(open) => {
          if (!open) setClipboardOrganizeItem(null);
        }}
        item={clipboardOrganizeItem}
        providerId={settings.defaultOrganizeProviderId}
        onOrganized={(outcome) => {
          syncUpdatedItemLocally(outcome.item);
          void refreshAllData();
        }}
      />

      {/* Save Knowledge Item to Project Dialog */}
      <SaveKnowledgeToProjectDialog
        open={Boolean(saveToProjectItem)}
        onOpenChange={(open) => {
          if (!open) setSaveToProjectItem(null);
        }}
        item={saveToProjectItem}
        defaultProjectId={settings.defaultProjectId}
        onSaved={(prompt) => {
          setActiveDetailItem(null);
          navigate(`/prompts/${prompt.id}`);
        }}
      />

      {/* Batch Delete Confirmation Dialog */}
      <Dialog
        open={batchDeleteOpen}
        onOpenChange={(open) => !batchDeleting && setBatchDeleteOpen(open)}
      >
        <DialogContent
          data-testid="batch-delete-confirm-dialog"
          className="max-w-sm"
        >
          <DialogHeader>
            <DialogTitle>确认批量删除 {selectedIds.length} 条灵感？</DialogTitle>
            <DialogDescription>
              删除后所选条目的正文、摘要和标签关联将被永久移除，此操作无法撤销。
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              disabled={batchDeleting}
              onClick={() => setBatchDeleteOpen(false)}
            >
              取消
            </Button>
            <Button
              type="button"
              variant="destructive"
              disabled={batchDeleting}
              onClick={() => void handleBatchDelete()}
              data-testid="confirm-batch-delete-btn"
            >
              {batchDeleting && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
              确认永久删除
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      {/* Export Knowledge Base Dialog */}
      <ExportKnowledgeDialog
        open={exportOpen}
        onOpenChange={setExportOpen}
        activeCategoryId={activeCategory?.id ?? null}
        activeCategoryName={activeCategory?.name ?? null}
        currentQuery={activeQuery}
      />
    </div>
  );
}
