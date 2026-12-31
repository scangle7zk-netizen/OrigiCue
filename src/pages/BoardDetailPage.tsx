import * as React from "react";
import { useNavigate, useParams } from "react-router-dom";
import {
  ArrowLeft,
  Download,
  GitBranch,
  LayoutGrid,
  Loader2,
  Minus,
  Pin,
  Plus,
  Search,
  Settings2,
  Star,
  Table2,
} from "lucide-react";
import { BoardExportDialog } from "@/components/boards/BoardExportDialog";
import { BoardItemDetailDrawer } from "@/components/boards/BoardItemDetailDrawer";
import { BoardMapCanvas } from "@/components/boards/BoardMapCanvas";
import { BoardSettingsDialog } from "@/components/boards/BoardSettingsDialog";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Progress } from "@/components/ui/progress";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";
import { Textarea } from "@/components/ui/textarea";
import { useTauriEvent } from "@/hooks/use-tauri-event";
import { useToast } from "@/hooks/use-toast";
import {
  computeBoardStats,
  formatFieldValuePreview,
  getCardVisibleFields,
  getSelectOptionMeta,
} from "@/lib/boards";
import { formatIpcError, ipc, toAssetSrc } from "@/lib/ipc";
import { cn, parseCommaTags } from "@/lib/utils";
import {
  BOARD_VIEW_MODE_LABELS,
  IPC_EVENTS,
  type BoardDetail,
  type BoardFieldDef,
  type BoardItem,
  type BoardItemSortBy,
  type BoardViewMode,
} from "@/types";

export function BoardDetailPage() {
  const { id } = useParams<{ id: string }>();
  const navigate = useNavigate();
  const { toast } = useToast();

  const [board, setBoard] = React.useState<BoardDetail | null>(null);
  const [items, setItems] = React.useState<BoardItem[]>([]);
  const [loading, setLoading] = React.useState(true);
  const [viewMode, setViewMode] = React.useState<BoardViewMode>("cards");
  const viewInitializedRef = React.useRef(false);

  // Filters
  const [searchText, setSearchText] = React.useState("");
  const [statusFilter, setStatusFilter] = React.useState<string>("ALL");
  const [tagFilter, setTagFilter] = React.useState<string>("ALL");
  const [sortBy, setSortBy] = React.useState<BoardItemSortBy>(
    "pinned_updated_desc"
  );

  // Dialogs & Drawer
  const [activeItem, setActiveItem] = React.useState<BoardItem | null>(null);
  const [settingsOpen, setSettingsOpen] = React.useState(false);
  const [exportOpen, setExportOpen] = React.useState(false);
  const [createItemOpen, setCreateItemOpen] = React.useState(false);
  const [newItemTitle, setNewItemTitle] = React.useState("");
  const [newItemSubtitle, setNewItemSubtitle] = React.useState("");
  const [newItemSummary, setNewItemSummary] = React.useState("");
  const [newItemTags, setNewItemTags] = React.useState("");
  const [creatingItem, setCreatingItem] = React.useState(false);

  const loadBoardAndItems = React.useCallback(async () => {
    if (!id) return;
    try {
      const [boardRes, itemsRes] = await Promise.all([
        ipc.getBoard(id),
        ipc.listBoardItems({
          boardId: id,
          sort: sortBy,
          limit: 500,
        }),
      ]);
      setBoard(boardRes);
      setItems(itemsRes.items);
      if (!viewInitializedRef.current) {
        setViewMode(boardRes.defaultView ?? "cards");
        viewInitializedRef.current = true;
      }
      setActiveItem((prev) =>
        prev ? (itemsRes.items.find((i) => i.id === prev.id) ?? null) : null
      );
    } catch (err) {
      toast({
        title: "加载面板详情失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setLoading(false);
    }
  }, [id, sortBy, toast]);

  React.useEffect(() => {
    viewInitializedRef.current = false;
    setLoading(true);
    void loadBoardAndItems();
  }, [id, loadBoardAndItems]);

  // Live sync across views & windows via `origicue://board-changed`
  useTauriEvent(IPC_EVENTS.BOARD_CHANGED, (payload) => {
    if (!id || payload.boardId !== id) return;
    void loadBoardAndItems();
  });

  const stats = React.useMemo(
    () => (board ? computeBoardStats(board.fields, items) : null),
    [board, items]
  );

  const visibleCardFields = React.useMemo(
    () => (board ? getCardVisibleFields(board.fields) : []),
    [board]
  );

  const sortedFields = React.useMemo(
    () =>
      board ? [...board.fields].sort((a, b) => a.sortOrder - b.sortOrder) : [],
    [board]
  );

  const allTags = React.useMemo(() => {
    const set = new Set<string>();
    for (const it of items) {
      for (const t of it.tags) set.add(t);
    }
    return Array.from(set).sort((a, b) => a.localeCompare(b));
  }, [items]);

  const filteredItems = React.useMemo(() => {
    const q = searchText.trim().toLowerCase();
    const statusFieldId = stats?.primaryStatusField?.id ?? null;

    return items.filter((it) => {
      if (statusFilter !== "ALL" && statusFieldId) {
        if (it.fieldValues[statusFieldId] !== statusFilter) return false;
      }
      if (tagFilter !== "ALL" && !it.tags.includes(tagFilter)) {
        return false;
      }
      if (!q) return true;
      return (
        it.title.toLowerCase().includes(q) ||
        it.subtitle.toLowerCase().includes(q) ||
        it.summary.toLowerCase().includes(q) ||
        it.tags.some((t) => t.toLowerCase().includes(q))
      );
    });
  }, [items, searchText, statusFilter, tagFilter, stats?.primaryStatusField?.id]);

  const syncItemLocally = React.useCallback((updated: BoardItem) => {
    setItems((prev) =>
      prev.map((it) => (it.id === updated.id ? updated : it))
    );
    setActiveItem((prev) => (prev?.id === updated.id ? updated : prev));
  }, []);

  const handlePatchStatus = async (
    item: BoardItem,
    field: BoardFieldDef,
    nextValue: string
  ) => {
    try {
      const updated = await ipc.patchBoardItemField({
        itemId: item.id,
        fieldId: field.id,
        value: nextValue === "__NONE__" ? null : nextValue,
      });
      syncItemLocally(updated);
    } catch (err) {
      toast({
        title: "更新状态失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleDeltaCounter = async (
    item: BoardItem,
    field: BoardFieldDef,
    delta: number
  ) => {
    try {
      const updated = await ipc.patchBoardItemField({
        itemId: item.id,
        fieldId: field.id,
        counterDelta: delta,
      });
      syncItemLocally(updated);
    } catch (err) {
      toast({
        title: "更新计数失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleTogglePin = async (item: BoardItem) => {
    try {
      const updated = await ipc.updateBoardItem(item.id, {
        pinned: !item.pinned,
      });
      syncItemLocally(updated);
    } catch (err) {
      toast({
        title: "更新置顶失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleToggleFavorite = async (item: BoardItem) => {
    try {
      const updated = await ipc.updateBoardItem(item.id, {
        favorite: !item.favorite,
      });
      syncItemLocally(updated);
    } catch (err) {
      toast({
        title: "更新收藏失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleCreateItem = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!board || !newItemTitle.trim()) return;
    setCreatingItem(true);
    try {
      const initialFields: Record<string, string | number | string[] | null> =
        {};
      if (
        stats?.primaryStatusField &&
        stats.primaryStatusField.options.length > 0
      ) {
        initialFields[stats.primaryStatusField.id] =
          stats.primaryStatusField.options[0]?.value ?? null;
      }
      if (stats?.primaryCounterField) {
        initialFields[stats.primaryCounterField.id] = 0;
      }

      const created = await ipc.createBoardItem({
        boardId: board.id,
        title: newItemTitle.trim(),
        subtitle: newItemSubtitle.trim(),
        summary: newItemSummary.trim(),
        tags: parseCommaTags(newItemTags),
        fieldValues: initialFields,
      });
      setItems((prev) => [created, ...prev]);
      setNewItemTitle("");
      setNewItemSubtitle("");
      setNewItemSummary("");
      setNewItemTags("");
      setCreateItemOpen(false);
      toast({ title: `已添加条目「${created.title}」`, variant: "success" });
    } catch (err) {
      toast({
        title: "新建条目失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setCreatingItem(false);
    }
  };

  if (loading) {
    return (
      <div className="space-y-4">
        <Skeleton className="h-8 w-52" />
        <Skeleton className="h-24 w-full rounded-xl" />
        <Skeleton className="h-72 w-full rounded-xl" />
      </div>
    );
  }

  if (!board || !stats) {
    return (
      <Card className="p-8 text-center">
        <p className="text-sm font-medium text-foreground">未找到该 DIY 面板</p>
        <Button
          type="button"
          variant="outline"
          size="sm"
          onClick={() => navigate("/boards")}
          className="mt-4"
        >
          返回 DIY 面板列表
        </Button>
      </Card>
    );
  }

  const primaryStatusField = stats.primaryStatusField;
  const primaryCounterField = stats.primaryCounterField;

  return (
    <div className="space-y-5" data-testid="board-detail-page">
      {/* Top Breadcrumb & Actions */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-2">
          <Button
            type="button"
            variant="ghost"
            size="sm"
            onClick={() => navigate("/boards")}
            className="gap-1.5 px-2 text-xs text-muted-foreground hover:text-foreground"
          >
            <ArrowLeft className="h-3.5 w-3.5" />
            DIY 面板
          </Button>
          <span className="text-muted-foreground">/</span>
          <span
            className="h-2.5 w-2.5 rounded-full"
            style={{ backgroundColor: board.color || "#6366f1" }}
          />
          <h1 className="text-lg font-semibold tracking-tight text-foreground">
            {board.name}
          </h1>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={() => setExportOpen(true)}
            data-testid="board-export-btn"
            className="h-8 gap-1.5 text-xs"
          >
            <Download className="h-3.5 w-3.5" />
            导出 MD / JSON
          </Button>
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={() => setSettingsOpen(true)}
            data-testid="board-settings-btn"
            className="h-8 gap-1.5 text-xs"
          >
            <Settings2 className="h-3.5 w-3.5" />
            面板设置与字段
          </Button>
          <Button
            type="button"
            size="sm"
            onClick={() => setCreateItemOpen(true)}
            data-testid="board-create-item-btn"
            className="h-8 gap-1.5 text-xs"
          >
            <Plus className="h-3.5 w-3.5" />
            新建条目
          </Button>
        </div>
      </div>

      {/* Live Stats Summary Bar */}
      <Card data-testid="board-stats-bar">
        <CardContent className="space-y-3 p-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex flex-wrap items-center gap-3">
              <div>
                <div className="text-[11px] text-muted-foreground">总条目</div>
                <div
                  data-testid="board-stats-total"
                  className="font-mono text-base font-semibold text-foreground"
                >
                  {stats.totalItems}
                </div>
              </div>

              {primaryStatusField && (
                <div className="flex flex-wrap items-center gap-1.5 border-l border-border/80 pl-3">
                  {primaryStatusField.options.map((opt) => (
                    <Badge
                      key={opt.value}
                      variant="secondary"
                      className="gap-1 px-2 py-0.5 text-[11px]"
                    >
                      <span
                        className="h-2 w-2 rounded-full"
                        style={{ backgroundColor: opt.color || "#6366f1" }}
                      />
                      <span>{opt.label}</span>
                      <span className="font-mono font-semibold">
                        {stats.statusCounts[opt.value] ?? 0}
                      </span>
                    </Badge>
                  ))}
                </div>
              )}

              {primaryCounterField && (
                <div className="border-l border-border/80 pl-3">
                  <div className="text-[11px] text-muted-foreground">
                    累计{primaryCounterField.name}
                  </div>
                  <div
                    data-testid="board-stats-counter-total"
                    className="font-mono text-sm font-semibold text-foreground"
                  >
                    {stats.totalCounterValue}
                    {primaryCounterField.counterUnit
                      ? ` ${primaryCounterField.counterUnit}`
                      : ""}
                  </div>
                </div>
              )}
            </div>

            {primaryStatusField && (
              <div className="min-w-[180px] space-y-1">
                <div className="flex items-center justify-between text-[11px]">
                  <span className="text-muted-foreground">
                    {stats.completedLabel}进度
                  </span>
                  <span
                    data-testid="board-stats-completion"
                    className="font-mono font-semibold text-foreground"
                  >
                    {stats.completedCount}/{stats.totalItems} ·{" "}
                    {stats.completionRate}%
                  </span>
                </div>
                <Progress value={stats.completionRate} className="h-2" />
              </div>
            )}
          </div>
        </CardContent>
      </Card>

      {/* View Mode Switcher + Filter Toolbar */}
      <div className="flex flex-col gap-3 md:flex-row md:items-center md:justify-between">
        <div
          className="inline-flex rounded-lg border border-border/80 bg-muted/60 p-0.5"
          data-testid="board-view-switcher"
        >
          {(
            [
              { mode: "cards", icon: LayoutGrid },
              { mode: "table", icon: Table2 },
              { mode: "map", icon: GitBranch },
            ] as const
          ).map(({ mode, icon: Icon }) => (
            <button
              key={mode}
              type="button"
              data-testid={`board-view-${mode}-btn`}
              onClick={() => setViewMode(mode)}
              className={cn(
                "inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium transition-colors",
                viewMode === mode
                  ? "bg-background text-foreground shadow-sm"
                  : "text-muted-foreground hover:text-foreground"
              )}
            >
              <Icon className="h-3.5 w-3.5" />
              <span>{BOARD_VIEW_MODE_LABELS[mode]}</span>
            </button>
          ))}
        </div>

        {viewMode !== "map" && (
          <div className="flex flex-wrap items-center gap-2">
            <div className="relative w-48 sm:w-56">
              <Search className="pointer-events-none absolute left-2.5 top-2.5 h-3.5 w-3.5 text-muted-foreground" />
              <Input
                value={searchText}
                onChange={(e) => setSearchText(e.target.value)}
                data-testid="board-items-search-input"
                placeholder="筛选标题、简介或标签..."
                className="h-8 pl-8 text-xs"
              />
            </div>

            {primaryStatusField && (
              <Select value={statusFilter} onValueChange={setStatusFilter}>
                <SelectTrigger className="h-8 w-28 text-xs">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="ALL">全部状态</SelectItem>
                  {primaryStatusField.options.map((opt) => (
                    <SelectItem key={opt.value} value={opt.value}>
                      {opt.label}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            )}

            {allTags.length > 0 && (
              <Select value={tagFilter} onValueChange={setTagFilter}>
                <SelectTrigger className="h-8 w-28 text-xs">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="ALL">全部标签</SelectItem>
                  {allTags.map((t) => (
                    <SelectItem key={t} value={t}>
                      #{t}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            )}

            <Select
              value={sortBy}
              onValueChange={(v) => setSortBy(v as BoardItemSortBy)}
            >
              <SelectTrigger className="h-8 w-28 text-xs">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="pinned_updated_desc">置顶优先</SelectItem>
                <SelectItem value="updated_desc">最近更新</SelectItem>
                <SelectItem value="created_desc">最新创建</SelectItem>
                <SelectItem value="title_asc">标题排序</SelectItem>
              </SelectContent>
            </Select>
          </div>
        )}
      </div>

      {/* View 1: Cards Grid */}
      {viewMode === "cards" && (
        <>
          {filteredItems.length === 0 ? (
            <Card className="border-dashed p-10 text-center text-xs text-muted-foreground">
              暂无匹配条目，点击右上角「新建条目」开始记录。
            </Card>
          ) : (
            <div
              data-testid="board-cards-grid"
              className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4"
            >
              {filteredItems.map((item) => {
                const coverSrc = toAssetSrc(item.coverMediaAbsolutePath);
                const statusVal = primaryStatusField
                  ? item.fieldValues[primaryStatusField.id]
                  : undefined;
                const statusOpt = getSelectOptionMeta(
                  primaryStatusField,
                  statusVal
                );
                const rawCounter = primaryCounterField
                  ? item.fieldValues[primaryCounterField.id]
                  : undefined;
                const counterNum =
                  typeof rawCounter === "number" && Number.isFinite(rawCounter)
                    ? Math.max(0, Math.round(rawCounter))
                    : 0;

                const extraCardFields = visibleCardFields.filter(
                  (f) =>
                    f.id !== primaryStatusField?.id &&
                    f.id !== primaryCounterField?.id
                );

                return (
                  <Card
                    key={item.id}
                    data-testid={`board-item-card-${item.id}`}
                    onClick={() => setActiveItem(item)}
                    className="group flex cursor-pointer flex-col overflow-hidden transition-all hover:border-foreground/30 hover:shadow-sm"
                  >
                    {coverSrc && (
                      <div className="aspect-[16/10] w-full overflow-hidden border-b border-border/75 bg-muted/40">
                        <img
                          src={coverSrc}
                          alt={item.title}
                          className="h-full w-full object-cover transition-transform duration-300 group-hover:scale-[1.03]"
                        />
                      </div>
                    )}

                    <CardContent className="flex flex-1 flex-col gap-2.5 p-3.5">
                      <div className="flex items-start justify-between gap-2">
                        <div className="min-w-0">
                          <h3 className="line-clamp-2 text-sm font-semibold leading-snug text-foreground">
                            {item.title}
                          </h3>
                          {item.subtitle && (
                            <p className="mt-0.5 truncate text-[11px] text-muted-foreground">
                              {item.subtitle}
                            </p>
                          )}
                        </div>
                        <div
                          className="flex shrink-0 items-center gap-0.5"
                          onClick={(e) => e.stopPropagation()}
                        >
                          <button
                            type="button"
                            onClick={() => void handleTogglePin(item)}
                            aria-label="置顶"
                            className="rounded p-1 text-muted-foreground hover:bg-secondary"
                          >
                            <Pin
                              className={cn(
                                "h-3.5 w-3.5",
                                item.pinned && "fill-amber-500 text-amber-500"
                              )}
                            />
                          </button>
                          <button
                            type="button"
                            onClick={() => void handleToggleFavorite(item)}
                            aria-label="收藏"
                            className="rounded p-1 text-muted-foreground hover:bg-secondary"
                          >
                            <Star
                              className={cn(
                                "h-3.5 w-3.5",
                                item.favorite && "fill-amber-400 text-amber-500"
                              )}
                            />
                          </button>
                        </div>
                      </div>

                      {/* Quick Status + Counter Inline Bar */}
                      <div
                        className="flex flex-wrap items-center justify-between gap-2"
                        onClick={(e) => e.stopPropagation()}
                      >
                        {primaryStatusField && (
                          <Select
                            value={
                              typeof statusVal === "string" && statusVal
                                ? statusVal
                                : "__NONE__"
                            }
                            onValueChange={(v) =>
                              void handlePatchStatus(item, primaryStatusField, v)
                            }
                          >
                            <SelectTrigger
                              data-testid={`card-status-select-${item.id}`}
                              className="h-7 w-28 text-[11px]"
                            >
                              <span className="inline-flex items-center gap-1.5 truncate">
                                <span
                                  className="h-2 w-2 shrink-0 rounded-full"
                                  style={{
                                    backgroundColor:
                                      statusOpt?.color ?? "#64748b",
                                  }}
                                />
                                <span className="truncate">
                                  {statusOpt?.label ?? "未设置"}
                                </span>
                              </span>
                            </SelectTrigger>
                            <SelectContent>
                              <SelectItem value="__NONE__">未设置</SelectItem>
                              {primaryStatusField.options.map((opt) => (
                                <SelectItem key={opt.value} value={opt.value}>
                                  {opt.label}
                                </SelectItem>
                              ))}
                            </SelectContent>
                          </Select>
                        )}

                        {primaryCounterField && (
                          <div className="inline-flex items-center gap-1 rounded-md border border-border/80 bg-secondary/35 px-1.5 py-0.5">
                            <button
                              type="button"
                              disabled={counterNum <= 0}
                              onClick={() =>
                                void handleDeltaCounter(
                                  item,
                                  primaryCounterField,
                                  -1
                                )
                              }
                              data-testid={`card-counter-dec-${item.id}`}
                              aria-label="计数减一"
                              className="rounded p-0.5 text-muted-foreground hover:bg-background hover:text-foreground disabled:opacity-40"
                            >
                              <Minus className="h-3 w-3" />
                            </button>
                            <span
                              data-testid={`card-counter-val-${item.id}`}
                              className="min-w-[1.5rem] text-center font-mono text-[11px] font-semibold"
                            >
                              {counterNum}
                              {primaryCounterField.counterUnit ?? ""}
                            </span>
                            <button
                              type="button"
                              onClick={() =>
                                void handleDeltaCounter(
                                  item,
                                  primaryCounterField,
                                  1
                                )
                              }
                              data-testid={`card-counter-inc-${item.id}`}
                              aria-label="计数加一"
                              className="rounded p-0.5 text-muted-foreground hover:bg-background hover:text-foreground"
                            >
                              <Plus className="h-3 w-3" />
                            </button>
                          </div>
                        )}
                      </div>

                      {/* Visible Extra Custom Fields */}
                      {extraCardFields.length > 0 && (
                        <div className="space-y-1 text-[11px]">
                          {extraCardFields.slice(0, 4).map((f) => {
                            const formatted = formatFieldValuePreview(
                              f,
                              item.fieldValues[f.id]
                            );
                            if (!formatted) return null;
                            return (
                              <div
                                key={f.id}
                                className="flex items-center justify-between gap-2"
                              >
                                <span className="shrink-0 text-muted-foreground">
                                  {f.name}
                                </span>
                                <span className="truncate font-medium text-foreground">
                                  {formatted}
                                </span>
                              </div>
                            );
                          })}
                        </div>
                      )}

                      {item.tags.length > 0 && (
                        <div className="mt-auto flex flex-wrap gap-1 pt-1">
                          {item.tags.slice(0, 4).map((tag) => (
                            <Badge
                              key={tag}
                              variant="outline"
                              className="px-1.5 py-0 text-[10px] font-normal text-muted-foreground"
                            >
                              #{tag}
                            </Badge>
                          ))}
                        </div>
                      )}
                    </CardContent>
                  </Card>
                );
              })}
            </div>
          )}
        </>
      )}

      {/* View 2: Compact Table */}
      {viewMode === "table" && (
        <Card data-testid="board-table-view" className="overflow-hidden">
          <div className="overflow-x-auto">
            <table className="w-full border-collapse text-left text-xs">
              <thead>
                <tr className="border-b border-border/80 bg-muted/40 text-[11px] font-medium text-muted-foreground">
                  <th className="px-3.5 py-2.5">标题</th>
                  {sortedFields.map((f) => (
                    <th key={f.id} className="whitespace-nowrap px-3 py-2.5">
                      {f.name}
                    </th>
                  ))}
                  <th className="px-3 py-2.5">标签</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-border/60">
                {filteredItems.length === 0 ? (
                  <tr>
                    <td
                      colSpan={sortedFields.length + 2}
                      className="px-4 py-10 text-center text-muted-foreground"
                    >
                      暂无匹配条目
                    </td>
                  </tr>
                ) : (
                  filteredItems.map((item) => (
                    <tr
                      key={item.id}
                      onClick={() => setActiveItem(item)}
                      className="cursor-pointer transition-colors hover:bg-secondary/35"
                    >
                      <td className="max-w-[220px] px-3.5 py-2.5">
                        <div className="truncate font-medium text-foreground">
                          {item.title}
                        </div>
                        {item.subtitle && (
                          <div className="truncate text-[10px] text-muted-foreground">
                            {item.subtitle}
                          </div>
                        )}
                      </td>

                      {sortedFields.map((f) => {
                        const rawVal = item.fieldValues[f.id];
                        if (
                          primaryStatusField &&
                          f.id === primaryStatusField.id
                        ) {
                          const opt = getSelectOptionMeta(f, rawVal);
                          return (
                            <td
                              key={f.id}
                              className="px-3 py-2"
                              onClick={(e) => e.stopPropagation()}
                            >
                              <Select
                                value={
                                  typeof rawVal === "string" && rawVal
                                    ? rawVal
                                    : "__NONE__"
                                }
                                onValueChange={(v) =>
                                  void handlePatchStatus(item, f, v)
                                }
                              >
                                <SelectTrigger className="h-7 w-24 text-[11px]">
                                  <span className="truncate">
                                    {opt?.label ?? "未设置"}
                                  </span>
                                </SelectTrigger>
                                <SelectContent>
                                  <SelectItem value="__NONE__">未设置</SelectItem>
                                  {f.options.map((o) => (
                                    <SelectItem key={o.value} value={o.value}>
                                      {o.label}
                                    </SelectItem>
                                  ))}
                                </SelectContent>
                              </Select>
                            </td>
                          );
                        }

                        if (
                          primaryCounterField &&
                          f.id === primaryCounterField.id
                        ) {
                          const num =
                            typeof rawVal === "number" &&
                            Number.isFinite(rawVal)
                              ? Math.max(0, Math.round(rawVal))
                              : 0;
                          return (
                            <td
                              key={f.id}
                              className="whitespace-nowrap px-3 py-2"
                              onClick={(e) => e.stopPropagation()}
                            >
                              <div className="inline-flex items-center gap-1">
                                <button
                                  type="button"
                                  disabled={num <= 0}
                                  onClick={() =>
                                    void handleDeltaCounter(item, f, -1)
                                  }
                                  className="rounded border border-border p-0.5 hover:bg-secondary disabled:opacity-40"
                                >
                                  <Minus className="h-3 w-3" />
                                </button>
                                <span className="min-w-[1.5rem] text-center font-mono text-[11px]">
                                  {num}
                                </span>
                                <button
                                  type="button"
                                  onClick={() =>
                                    void handleDeltaCounter(item, f, 1)
                                  }
                                  className="rounded border border-border p-0.5 hover:bg-secondary"
                                >
                                  <Plus className="h-3 w-3" />
                                </button>
                              </div>
                            </td>
                          );
                        }

                        return (
                          <td
                            key={f.id}
                            className="max-w-[180px] truncate px-3 py-2 text-muted-foreground"
                          >
                            {formatFieldValuePreview(f, rawVal) || "—"}
                          </td>
                        );
                      })}

                      <td className="px-3 py-2">
                        <div className="flex flex-wrap gap-1">
                          {item.tags.slice(0, 3).map((t) => (
                            <Badge
                              key={t}
                              variant="outline"
                              className="px-1.5 py-0 text-[10px]"
                            >
                              #{t}
                            </Badge>
                          ))}
                        </div>
                      </td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>
        </Card>
      )}

      {/* View 3: Series Maps Canvas */}
      {viewMode === "map" && (
        <BoardMapCanvas
          board={board}
          allItems={items}
          onBoardMapsChanged={loadBoardAndItems}
          onItemPatched={syncItemLocally}
          onItemCreated={(created) => setItems((prev) => [created, ...prev])}
          onOpenItemDetail={setActiveItem}
        />
      )}

      {/* Item Detail Drawer */}
      <BoardItemDetailDrawer
        item={activeItem}
        fields={board.fields}
        onClose={() => setActiveItem(null)}
        onUpdated={syncItemLocally}
        onDeleted={(deletedId) => {
          setItems((prev) => prev.filter((it) => it.id !== deletedId));
        }}
      />

      {/* Board Settings & Custom Field Editor */}
      <BoardSettingsDialog
        open={settingsOpen}
        onOpenChange={setSettingsOpen}
        board={board}
        onSaved={(updated) => setBoard(updated)}
      />

      {/* Board Export Dialog */}
      <BoardExportDialog
        open={exportOpen}
        onOpenChange={setExportOpen}
        boardId={board.id}
        boardName={board.name}
      />

      {/* Quick Create Item Dialog */}
      <Dialog open={createItemOpen} onOpenChange={setCreateItemOpen}>
        <DialogContent
          data-testid="create-board-item-dialog"
          className="max-w-md"
        >
          <DialogHeader>
            <DialogTitle>新建面板条目</DialogTitle>
          </DialogHeader>
          <form onSubmit={(e) => void handleCreateItem(e)} className="space-y-3">
            <div className="space-y-1.5">
              <Label htmlFor="new-board-item-title">标题</Label>
              <Input
                id="new-board-item-title"
                data-testid="new-board-item-title-input"
                value={newItemTitle}
                onChange={(e) => setNewItemTitle(e.target.value)}
                placeholder="例如：星际穿越 / 葬送的芙莉莲"
                required
                className="h-9 text-xs"
              />
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="new-board-item-subtitle">副标题（可选）</Label>
              <Input
                id="new-board-item-subtitle"
                value={newItemSubtitle}
                onChange={(e) => setNewItemSubtitle(e.target.value)}
                placeholder="例如：2014 · 科幻"
                className="h-9 text-xs"
              />
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="new-board-item-summary">简介（可选）</Label>
              <Textarea
                id="new-board-item-summary"
                value={newItemSummary}
                onChange={(e) => setNewItemSummary(e.target.value)}
                rows={2}
                className="text-xs"
              />
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="new-board-item-tags">标签（逗号分隔）</Label>
              <Input
                id="new-board-item-tags"
                value={newItemTags}
                onChange={(e) => setNewItemTags(e.target.value)}
                placeholder="必看, 系列"
                className="h-9 text-xs"
              />
            </div>
            <DialogFooter>
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => setCreateItemOpen(false)}
                disabled={creatingItem}
              >
                取消
              </Button>
              <Button
                type="submit"
                size="sm"
                disabled={creatingItem || !newItemTitle.trim()}
                data-testid="confirm-create-board-item-btn"
                className="gap-1.5"
              >
                {creatingItem && (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                )}
                创建条目
              </Button>
            </DialogFooter>
          </form>
        </DialogContent>
      </Dialog>
    </div>
  );
}
