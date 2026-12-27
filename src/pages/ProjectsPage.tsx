import * as React from "react";
import { Link } from "react-router-dom";
import {
  Download,
  FileText,
  FolderKanban,
  FolderPlus,
  Loader2,
  Pencil,
  Search,
  Trash2,
} from "lucide-react";
import { ExportProjectDialog } from "@/components/projects/ExportProjectDialog";
import { ProjectFormDialog } from "@/components/projects/ProjectFormDialog";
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
import { Skeleton } from "@/components/ui/skeleton";
import { useToast } from "@/hooks/use-toast";
import { formatIpcError, ipc, toAssetSrc } from "@/lib/ipc";
import { cn, formatRelativeTime } from "@/lib/utils";
import {
  PROJECT_CATEGORIES,
  type ProjectCategory,
  type ProjectSummary,
} from "@/types";

export function ProjectsPage() {
  const { toast } = useToast();

  const [projects, setProjects] = React.useState<ProjectSummary[]>([]);
  const [loading, setLoading] = React.useState(true);
  const [searchText, setSearchText] = React.useState("");
  const [categoryFilter, setCategoryFilter] = React.useState<
    ProjectCategory | "ALL"
  >("ALL");

  const [formOpen, setFormOpen] = React.useState(false);
  const [editingProject, setEditingProject] =
    React.useState<ProjectSummary | null>(null);
  const [exportTarget, setExportTarget] =
    React.useState<ProjectSummary | null>(null);
  const [deleteTarget, setDeleteTarget] =
    React.useState<ProjectSummary | null>(null);
  const [deleting, setDeleting] = React.useState(false);

  const loadProjects = React.useCallback(async () => {
    setLoading(true);
    try {
      const list = await ipc.listProjects({
        q: searchText.trim() || undefined,
        category: categoryFilter,
      });
      setProjects(list);
    } catch (err) {
      toast({
        title: "加载项目列表失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setLoading(false);
    }
  }, [searchText, categoryFilter, toast]);

  React.useEffect(() => {
    const timer = window.setTimeout(() => {
      void loadProjects();
    }, 180);
    return () => window.clearTimeout(timer);
  }, [loadProjects]);

  const handleConfirmDelete = async () => {
    if (!deleteTarget) return;
    setDeleting(true);
    try {
      await ipc.deleteProject(deleteTarget.id);
      setProjects((prev) => prev.filter((p) => p.id !== deleteTarget.id));
      toast({
        title: `已删除项目「${deleteTarget.name}」`,
        variant: "success",
      });
      setDeleteTarget(null);
    } catch (err) {
      toast({
        title: "删除项目失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setDeleting(false);
    }
  };

  const categoryLabelMap = React.useMemo(() => {
    const map: Record<string, string> = {};
    for (const item of PROJECT_CATEGORIES) {
      map[item.value] = item.label;
    }
    return map;
  }, []);

  return (
    <div className="space-y-6" data-testid="projects-page">
      {/* Header */}
      <div className="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <h1 className="text-xl font-semibold tracking-tight text-foreground">
            项目与提示词库
          </h1>
          <p className="mt-1 text-xs text-muted-foreground">
            按项目组织你的图片、视频与系统提示词资产，支持版本 Diff、回滚、动态变量填空与 Markdown / JSON 导出。
          </p>
        </div>

        <Button
          type="button"
          onClick={() => {
            setEditingProject(null);
            setFormOpen(true);
          }}
          data-testid="create-project-btn"
          className="gap-1.5 self-start sm:self-auto"
        >
          <FolderPlus className="h-4 w-4" />
          新建项目
        </Button>
      </div>

      {/* Filter & Search Bar */}
      <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
        <div className="flex flex-wrap items-center gap-1.5">
          <button
            type="button"
            onClick={() => setCategoryFilter("ALL")}
            className={cn(
              "rounded-full border px-3 py-1 text-xs font-medium transition-colors",
              categoryFilter === "ALL"
                ? "border-primary bg-primary text-primary-foreground"
                : "border-border/80 bg-card text-muted-foreground hover:text-foreground"
            )}
          >
            全部项目
          </button>
          {PROJECT_CATEGORIES.map((cat) => (
            <button
              key={cat.value}
              type="button"
              onClick={() => setCategoryFilter(cat.value)}
              className={cn(
                "rounded-full border px-3 py-1 text-xs font-medium transition-colors",
                categoryFilter === cat.value
                  ? "border-primary bg-primary text-primary-foreground"
                  : "border-border/80 bg-card text-muted-foreground hover:text-foreground"
              )}
            >
              {cat.label}
            </button>
          ))}
        </div>

        <div className="relative w-full sm:w-64">
          <Search className="pointer-events-none absolute left-2.5 top-2.5 h-4 w-4 text-muted-foreground" />
          <Input
            value={searchText}
            onChange={(e) => setSearchText(e.target.value)}
            placeholder="搜索项目名称、简介或标签..."
            data-testid="projects-search-input"
            className="h-9 pl-8 text-xs"
          />
        </div>
      </div>

      {/* Project Grid */}
      {loading ? (
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
          {[1, 2, 3].map((idx) => (
            <Card key={idx}>
              <CardHeader>
                <Skeleton className="h-5 w-40" />
                <Skeleton className="h-4 w-full" />
              </CardHeader>
              <CardContent>
                <Skeleton className="h-24 w-full rounded-lg" />
              </CardContent>
            </Card>
          ))}
        </div>
      ) : projects.length === 0 ? (
        <Card
          data-testid="projects-empty-state"
          className="flex flex-col items-center justify-center border-dashed p-12 text-center"
        >
          <div className="mb-3 flex h-12 w-12 items-center justify-center rounded-2xl border border-border bg-secondary/50 text-muted-foreground">
            <FolderKanban className="h-5 w-5" />
          </div>
          <h3 className="text-sm font-semibold text-foreground">
            {searchText || categoryFilter !== "ALL"
              ? "没有匹配筛选条件的项目"
              : "还没有创建任何项目"}
          </h3>
          <p className="mt-1 max-w-sm text-xs text-muted-foreground">
            {searchText || categoryFilter !== "ALL"
              ? "尝试清除关键词或切换分类查看全部项目。"
              : "点击右上角「新建项目」，或直接在反推工作台生成结果后一键归档。"}
          </p>
        </Card>
      ) : (
        <div
          data-testid="projects-grid"
          className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3"
        >
          {projects.map((project) => {
            const coverSrc = toAssetSrc(project.coverMediaAbsolutePath);
            return (
              <Card
                key={project.id}
                data-testid={`project-card-${project.id}`}
                className="group flex flex-col overflow-hidden transition-all hover:border-foreground/30 hover:shadow-sm"
              >
                {/* Cover Preview */}
                <Link
                  to={`/projects/${project.id}`}
                  className="block aspect-[16/8] w-full overflow-hidden border-b border-border/75 bg-secondary/35"
                >
                  {coverSrc ? (
                    <img
                      src={coverSrc}
                      alt={project.name}
                      className="h-full w-full object-cover transition-transform duration-300 group-hover:scale-[1.03]"
                    />
                  ) : (
                    <div className="flex h-full w-full items-center justify-center bg-gradient-to-br from-secondary/50 via-card to-accent/30 text-muted-foreground/60">
                      <FolderKanban className="h-8 w-8" />
                    </div>
                  )}
                </Link>

                <CardHeader className="pb-2.5">
                  <div className="flex items-start justify-between gap-2">
                    <Link
                      to={`/projects/${project.id}`}
                      className="min-w-0 flex-1 hover:underline"
                    >
                      <CardTitle className="truncate text-base">
                        {project.name}
                      </CardTitle>
                    </Link>
                    <Badge variant="secondary" className="shrink-0 text-[10px]">
                      {categoryLabelMap[project.category] ?? project.category}
                    </Badge>
                  </div>
                  <CardDescription className="line-clamp-2 min-h-[2.4rem] text-xs">
                    {project.description || "暂无项目简介"}
                  </CardDescription>
                </CardHeader>

                <CardContent className="flex-1 space-y-2.5 pb-3">
                  {project.tags.length > 0 && (
                    <div className="flex flex-wrap gap-1">
                      {project.tags.slice(0, 5).map((tag) => (
                        <Badge
                          key={tag}
                          variant="outline"
                          className="px-2 py-0 text-[10px] font-normal text-muted-foreground"
                        >
                          # {tag}
                        </Badge>
                      ))}
                    </div>
                  )}
                </CardContent>

                <CardFooter className="flex items-center justify-between border-t border-border/70 bg-secondary/20 px-4 py-2.5">
                  <div className="flex items-center gap-3 text-[11px] text-muted-foreground">
                    <span className="inline-flex items-center gap-1 font-medium text-foreground">
                      <FileText className="h-3 w-3 text-muted-foreground" />
                      {project.promptCount} 条提示词
                    </span>
                    <span>{formatRelativeTime(project.updatedAt)}</span>
                  </div>

                  <div className="flex items-center gap-0.5">
                    <Button
                      type="button"
                      variant="ghost"
                      size="icon"
                      onClick={() => setExportTarget(project)}
                      className="h-7 w-7 text-muted-foreground hover:text-foreground"
                      title="导出为 Markdown / JSON"
                      aria-label={`导出项目 ${project.name}`}
                    >
                      <Download className="h-3.5 w-3.5" />
                    </Button>
                    <Button
                      type="button"
                      variant="ghost"
                      size="icon"
                      onClick={() => {
                        setEditingProject(project);
                        setFormOpen(true);
                      }}
                      className="h-7 w-7 text-muted-foreground hover:text-foreground"
                      title="编辑项目"
                      aria-label={`编辑项目 ${project.name}`}
                    >
                      <Pencil className="h-3.5 w-3.5" />
                    </Button>
                    <Button
                      type="button"
                      variant="ghost"
                      size="icon"
                      onClick={() => setDeleteTarget(project)}
                      className="h-7 w-7 text-muted-foreground hover:text-destructive"
                      title="删除项目"
                      aria-label={`删除项目 ${project.name}`}
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </Button>
                  </div>
                </CardFooter>
              </Card>
            );
          })}
        </div>
      )}

      {/* Create / Edit Project Modal */}
      <ProjectFormDialog
        open={formOpen}
        onOpenChange={setFormOpen}
        editingProject={editingProject}
        onSaved={() => void loadProjects()}
      />

      {/* Export Project Modal */}
      <ExportProjectDialog
        open={Boolean(exportTarget)}
        onOpenChange={(open) => {
          if (!open) setExportTarget(null);
        }}
        projectId={exportTarget?.id ?? null}
        projectName={exportTarget?.name ?? ""}
        projectSlug={exportTarget?.slug ?? ""}
      />

      {/* Delete Confirmation Modal */}
      <Dialog
        open={Boolean(deleteTarget)}
        onOpenChange={(open) => {
          if (!open) setDeleteTarget(null);
        }}
      >
        <DialogContent className="max-w-md">
          <DialogHeader>
            <DialogTitle>确认删除项目「{deleteTarget?.name}」？</DialogTitle>
            <DialogDescription>
              删除项目将同时级联删除该项目下的全部提示词与历史版本记录，此操作不可撤销。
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
              data-testid="confirm-delete-project-btn"
              className="gap-1.5"
            >
              {deleting ? (
                <>
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  删除中...
                </>
              ) : (
                "确认删除"
              )}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}
