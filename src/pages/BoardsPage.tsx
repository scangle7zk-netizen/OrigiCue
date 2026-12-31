import * as React from "react";
import { Link, useNavigate } from "react-router-dom";
import {
  BookOpen,
  Compass,
  Film,
  Gamepad2,
  GitBranch,
  LayoutGrid,
  Loader2,
  Music,
  Plus,
  Search,
  Sparkles,
  Trash2,
  Tv,
} from "lucide-react";
import { CreateBoardDialog } from "@/components/boards/CreateBoardDialog";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Progress } from "@/components/ui/progress";
import { Skeleton } from "@/components/ui/skeleton";
import { useTauriEvent } from "@/hooks/use-tauri-event";
import { useToast } from "@/hooks/use-toast";
import { computeBoardStats } from "@/lib/boards";
import { formatIpcError, ipc } from "@/lib/ipc";
import { formatRelativeTime } from "@/lib/utils";
import {
  BOARD_TEMPLATE_LABELS,
  IPC_EVENTS,
  type BoardSummary,
} from "@/types";

function renderBoardIcon(icon: string): React.ReactNode {
  switch (icon) {
    case "film":
      return <Film className="h-4 w-4" />;
    case "tv":
      return <Tv className="h-4 w-4" />;
    case "book":
      return <BookOpen className="h-4 w-4" />;
    case "gamepad":
      return <Gamepad2 className="h-4 w-4" />;
    case "sparkles":
      return <Sparkles className="h-4 w-4" />;
    case "music":
      return <Music className="h-4 w-4" />;
    case "compass":
      return <Compass className="h-4 w-4" />;
    default:
      return <LayoutGrid className="h-4 w-4" />;
  }
}

interface BoardCompletionInfo {
  completedLabel: string;
  completedCount: number;
  totalItems: number;
  completionRate: number;
}

export function BoardsPage() {
  const navigate = useNavigate();
  const { toast } = useToast();

  const [boards, setBoards] = React.useState<BoardSummary[]>([]);
  const [completionMap, setCompletionMap] = React.useState<
    Record<string, BoardCompletionInfo>
  >({});
  const [loading, setLoading] = React.useState(true);
  const [searchText, setSearchText] = React.useState("");

  const [createOpen, setCreateOpen] = React.useState(false);
  const [deleteTarget, setDeleteTarget] = React.useState<BoardSummary | null>(
    null
  );
  const [deleting, setDeleting] = React.useState(false);

  const loadBoards = React.useCallback(async () => {
    setLoading(true);
    try {
      const list = await ipc.listBoards({
        q: searchText.trim() || undefined,
      });
      setBoards(list);

      // Compute primary-status completion rate per board in parallel
      const entries = await Promise.allSettled(
        list.map(async (b) => {
          const res = await ipc.listBoardItems({ boardId: b.id, limit: 500 });
          const stats = computeBoardStats(b.fields, res.items);
          return [
            b.id,
            {
              completedLabel: stats.completedLabel,
              completedCount: stats.completedCount,
              totalItems: stats.totalItems,
              completionRate: stats.completionRate,
            },
          ] as const;
        })
      );

      const nextMap: Record<string, BoardCompletionInfo> = {};
      for (const e of entries) {
        if (e.status === "fulfilled") {
          nextMap[e.value[0]] = e.value[1];
        }
      }
      setCompletionMap(nextMap);
    } catch (err) {
      toast({
        title: "加载 DIY 面板失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setLoading(false);
    }
  }, [searchText, toast]);

  React.useEffect(() => {
    const timer = window.setTimeout(() => {
      void loadBoards();
    }, 160);
    return () => window.clearTimeout(timer);
  }, [loadBoards]);

  useTauriEvent(IPC_EVENTS.BOARD_CHANGED, () => {
    void loadBoards();
  });

  const handleConfirmDelete = async () => {
    if (!deleteTarget) return;
    setDeleting(true);
    try {
      await ipc.deleteBoard(deleteTarget.id);
      setBoards((prev) => prev.filter((b) => b.id !== deleteTarget.id));
      toast({ title: `已删除面板「${deleteTarget.name}」`, variant: "success" });
      setDeleteTarget(null);
    } catch (err) {
      toast({
        title: "删除面板失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setDeleting(false);
    }
  };

  return (
    <div className="space-y-6" data-testid="boards-page">
      {/* Header */}
      <div className="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <div className="flex items-center gap-2">
            <h1 className="text-xl font-semibold tracking-tight text-foreground">
              DIY 面板与系列导图
            </h1>
            <Badge variant="secondary" className="font-mono text-[11px]">
              {boards.length} 个面板
            </Badge>
          </div>
          <p className="mt-1 text-xs text-muted-foreground">
            自由定义电影、追番、书单、游戏或任意主题追踪面板，支持卡片/表格/系列关系导图三视图实时同步。
          </p>
        </div>

        <Button
          type="button"
          onClick={() => setCreateOpen(true)}
          data-testid="create-board-btn"
          className="gap-1.5 self-start sm:self-auto"
        >
          <Plus className="h-4 w-4" />
          新建面板
        </Button>
      </div>

      {/* Search Bar */}
      <div className="relative max-w-sm">
        <Search className="pointer-events-none absolute left-2.5 top-2.5 h-4 w-4 text-muted-foreground" />
        <Input
          value={searchText}
          onChange={(e) => setSearchText(e.target.value)}
          data-testid="boards-search-input"
          placeholder="搜索面板名称或简介..."
          className="h-9 pl-8 text-xs"
        />
      </div>

      {/* Boards Grid */}
      {loading ? (
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
          {[1, 2, 3].map((idx) => (
            <Card key={idx}>
              <CardHeader>
                <Skeleton className="h-5 w-36" />
                <Skeleton className="h-4 w-full" />
              </CardHeader>
              <CardContent>
                <Skeleton className="h-14 w-full rounded-lg" />
              </CardContent>
            </Card>
          ))}
        </div>
      ) : boards.length === 0 ? (
        <Card
          data-testid="boards-empty-state"
          className="flex flex-col items-center justify-center border-dashed p-12 text-center"
        >
          <div className="mb-3 flex h-12 w-12 items-center justify-center rounded-2xl border border-border bg-secondary/50 text-muted-foreground">
            <LayoutGrid className="h-5 w-5" />
          </div>
          <h3 className="text-sm font-semibold text-foreground">
            {searchText ? "未找到匹配的 DIY 面板" : "还没有创建任何 DIY 面板"}
          </h3>
          <p className="mt-1 max-w-sm text-xs text-muted-foreground">
            点击右上角「新建面板」，从电影/追番/书单/游戏模板起步，或用一句话让 AI
            为您定制专属追踪面板。
          </p>
        </Card>
      ) : (
        <div
          data-testid="boards-grid"
          className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3"
        >
          {boards.map((board) => {
            const comp = completionMap[board.id];
            const accent = board.color || "#6366f1";
            return (
              <Card
                key={board.id}
                data-testid={`board-card-${board.id}`}
                className="group flex flex-col overflow-hidden transition-all hover:border-foreground/30 hover:shadow-sm"
              >
                <div
                  className="h-1.5 w-full"
                  style={{ backgroundColor: accent }}
                />

                <CardHeader className="pb-2.5">
                  <div className="flex items-start justify-between gap-2">
                    <Link
                      to={`/boards/${board.id}`}
                      className="flex min-w-0 flex-1 items-center gap-2.5 hover:underline"
                    >
                      <div
                        className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl text-white shadow-sm"
                        style={{ backgroundColor: accent }}
                      >
                        {renderBoardIcon(board.icon)}
                      </div>
                      <div className="min-w-0">
                        <CardTitle className="truncate text-base">
                          {board.name}
                        </CardTitle>
                        {board.templateId && (
                          <span className="text-[10px] text-muted-foreground">
                            {BOARD_TEMPLATE_LABELS[board.templateId]}
                          </span>
                        )}
                      </div>
                    </Link>

                    <Button
                      type="button"
                      variant="ghost"
                      size="icon"
                      onClick={() => setDeleteTarget(board)}
                      data-testid={`delete-board-btn-${board.id}`}
                      aria-label={`删除面板 ${board.name}`}
                      className="h-7 w-7 shrink-0 text-muted-foreground hover:text-destructive"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </Button>
                  </div>

                  <CardDescription className="mt-1.5 line-clamp-2 min-h-[2.2rem] text-xs">
                    {board.description || "暂无面板简介"}
                  </CardDescription>
                </CardHeader>

                <CardContent className="flex-1 space-y-3 pb-3">
                  {/* Completion Progress */}
                  {comp && comp.totalItems > 0 && (
                    <div className="space-y-1">
                      <div className="flex items-center justify-between text-[11px]">
                        <span className="text-muted-foreground">
                          {comp.completedLabel}进度
                        </span>
                        <span className="font-mono font-medium text-foreground">
                          {comp.completedCount}/{comp.totalItems} ·{" "}
                          {comp.completionRate}%
                        </span>
                      </div>
                      <Progress value={comp.completionRate} className="h-1.5" />
                    </div>
                  )}

                  <div className="flex flex-wrap items-center gap-1.5 text-[11px] text-muted-foreground">
                    <Badge variant="secondary" className="font-mono text-[10px]">
                      {board.itemCount} 条目
                    </Badge>
                    <Badge variant="outline" className="gap-1 font-mono text-[10px]">
                      <GitBranch className="h-3 w-3" />
                      {board.mapCount} 张导图
                    </Badge>
                    <Badge variant="outline" className="font-mono text-[10px]">
                      {board.fields.length} 字段
                    </Badge>
                  </div>
                </CardContent>

                <CardFooter className="flex items-center justify-between border-t border-border/70 bg-secondary/20 px-4 py-2.5">
                  <span className="text-[11px] text-muted-foreground">
                    更新于 {formatRelativeTime(board.updatedAt)}
                  </span>
                  <Button
                    asChild
                    size="sm"
                    variant="outline"
                    className="h-7 px-2.5 text-xs"
                  >
                    <Link to={`/boards/${board.id}`}>进入面板</Link>
                  </Button>
                </CardFooter>
              </Card>
            );
          })}
        </div>
      )}

      {/* Create Board Dialog */}
      <CreateBoardDialog
        open={createOpen}
        onOpenChange={setCreateOpen}
        onCreated={(created) => {
          navigate(`/boards/${created.id}`);
        }}
      />

      {/* Delete Board Confirmation */}
      <Dialog
        open={Boolean(deleteTarget)}
        onOpenChange={(open) => !open && setDeleteTarget(null)}
      >
        <DialogContent className="max-w-md">
          <DialogHeader>
            <DialogTitle>确认删除面板「{deleteTarget?.name}」？</DialogTitle>
            <DialogDescription>
              删除面板将级联删除其下属的全部条目与系列导图（不会删除关联的知识库条目），且不可恢复。
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={() => setDeleteTarget(null)}
              disabled={deleting}
            >
              取消
            </Button>
            <Button
              type="button"
              variant="destructive"
              size="sm"
              disabled={deleting}
              onClick={() => void handleConfirmDelete()}
              data-testid="confirm-delete-board-btn"
              className="gap-1.5"
            >
              {deleting && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
              确认删除
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}
