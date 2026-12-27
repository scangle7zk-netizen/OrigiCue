import * as React from "react";
import { Link, useNavigate, useParams } from "react-router-dom";
import {
  ArrowLeft,
  Download,
  FilePlus2,
  FileText,
  Film,
  Image as ImageIcon,
  Loader2,
  Pencil,
  Search,
  Trash2,
} from "lucide-react";
import { ExportProjectDialog } from "@/components/projects/ExportProjectDialog";
import { ProjectFormDialog } from "@/components/projects/ProjectFormDialog";
import { CreatePromptDialog } from "@/components/prompts/CreatePromptDialog";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { CopyButton } from "@/components/ui/copy-button";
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
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { useToast } from "@/hooks/use-toast";
import { formatIpcError, ipc, toAssetSrc } from "@/lib/ipc";
import { cn, formatRelativeTime } from "@/lib/utils";
import {
  PROJECT_CATEGORIES,
  PROMPT_MODALITY_LABELS,
  PROMPT_SOURCE_LABELS,
  type ProjectDetail,
  type PromptModality,
} from "@/types";

export function ProjectDetailPage() {
  const { id } = useParams<{ id: string }>();
  const navigate = useNavigate();
  const { toast } = useToast();

  const [project, setProject] = React.useState<ProjectDetail | null>(null);
  const [loading, setLoading] = React.useState(true);
  const [searchText, setSearchText] = React.useState("");
  const [modalityFilter, setModalityFilter] = React.useState<
    PromptModality | "ALL"
  >("ALL");

  const [editOpen, setEditOpen] = React.useState(false);
  const [exportOpen, setExportOpen] = React.useState(false);
  const [createPromptOpen, setCreatePromptOpen] = React.useState(false);
  const [deleteTarget, setDeleteTarget] = React.useState<{
    id: string;
    title: string;
    versionCount: number;
  } | null>(null);
  const [deletingPrompt, setDeletingPrompt] = React.useState(false);

  const loadProject = React.useCallback(async () => {
    if (!id) return;
    setLoading(true);
    try {
      const detail = await ipc.getProject(id);
      setProject(detail);
    } catch (err) {
      toast({
        title: "加载项目详情失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setLoading(false);
    }
  }, [id, toast]);

  React.useEffect(() => {
    void loadProject();
  }, [loadProject]);

  const handleConfirmDeletePrompt = async () => {
    if (!deleteTarget) return;
    setDeletingPrompt(true);
    try {
      await ipc.deletePrompt(deleteTarget.id);
      setProject((prev) =>
        prev
          ? {
              ...prev,
              promptCount: Math.max(0, prev.promptCount - 1),
              prompts: prev.prompts.filter((item) => item.id !== deleteTarget.id),
            }
          : null
      );
      toast({
        title: `已删除提示词「${deleteTarget.title}」`,
        variant: "success",
      });
      setDeleteTarget(null);
    } catch (err) {
      toast({
        title: "删除提示词失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setDeletingPrompt(false);
    }
  };

  const filteredPrompts = React.useMemo(() => {
    if (!project) return [];
    const q = searchText.trim().toLowerCase();
    return project.prompts.filter((p) => {
      if (modalityFilter !== "ALL" && p.modality !== modalityFilter) {
        return false;
      }
      if (!q) return true;
      return (
        p.title.toLowerCase().includes(q) ||
        p.latestPromptPreview.toLowerCase().includes(q) ||
        p.targetModel.toLowerCase().includes(q) ||
        p.tags.some((t) => t.toLowerCase().includes(q))
      );
    });
  }, [project, searchText, modalityFilter]);

  if (loading) {
    return (
      <div className="space-y-4">
        <Skeleton className="h-8 w-48" />
        <Skeleton className="h-32 w-full rounded-xl" />
        <Skeleton className="h-64 w-full rounded-xl" />
      </div>
    );
  }

  if (!project) {
    return (
      <Card className="p-8 text-center">
        <p className="text-sm font-medium text-foreground">未找到该项目</p>
        <Button
          type="button"
          variant="outline"
          size="sm"
          onClick={() => navigate("/projects")}
          className="mt-4"
        >
          返回项目列表
        </Button>
      </Card>
    );
  }

  const categoryLabel =
    PROJECT_CATEGORIES.find((c) => c.value === project.category)?.label ??
    project.category;

  return (
    <div className="space-y-6" data-testid="project-detail-page">
      {/* Breadcrumb & Actions */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <Button
          type="button"
          variant="ghost"
          size="sm"
          onClick={() => navigate("/projects")}
          className="gap-1.5 px-2 text-xs text-muted-foreground hover:text-foreground"
        >
          <ArrowLeft className="h-3.5 w-3.5" />
          返回项目库
        </Button>

        <div className="flex flex-wrap items-center gap-2">
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={() => setExportOpen(true)}
            data-testid="project-detail-export-btn"
            className="gap-1.5 text-xs"
          >
            <Download className="h-3.5 w-3.5" />
            导出 MD / JSON
          </Button>
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={() => setEditOpen(true)}
            className="gap-1.5 text-xs"
          >
            <Pencil className="h-3.5 w-3.5" />
            编辑项目
          </Button>
          <Button
            type="button"
            size="sm"
            onClick={() => setCreatePromptOpen(true)}
            data-testid="project-create-prompt-btn"
            className="gap-1.5 text-xs"
          >
            <FilePlus2 className="h-3.5 w-3.5" />
            新建提示词
          </Button>
        </div>
      </div>

      {/* Project Overview Card */}
      <Card>
        <CardHeader className="pb-4">
          <div className="flex flex-wrap items-center gap-2">
            <Badge variant="secondary" className="text-[11px]">
              {categoryLabel}
            </Badge>
            <Badge variant="outline" className="font-mono text-[11px]">
              {project.license}
            </Badge>
            <Badge variant="outline" className="text-[11px]">
              共 {project.prompts.length} 条提示词
            </Badge>
          </div>
          <CardTitle className="mt-2 text-xl">{project.name}</CardTitle>
          <CardDescription className="text-xs">
            {project.description || "暂无项目简介"}
          </CardDescription>
          {project.tags.length > 0 && (
            <div className="flex flex-wrap gap-1.5 pt-2">
              {project.tags.map((tag) => (
                <Badge
                  key={tag}
                  variant="secondary"
                  className="px-2 py-0.5 text-[11px] font-normal"
                >
                  # {tag}
                </Badge>
              ))}
            </div>
          )}
        </CardHeader>
      </Card>

      {/* Tabs: Prompts vs README */}
      <Tabs defaultValue="prompts">
        <TabsList>
          <TabsTrigger value="prompts">
            提示词列表（{project.prompts.length}）
          </TabsTrigger>
          <TabsTrigger value="readme">项目 README</TabsTrigger>
        </TabsList>

        <TabsContent value="prompts" className="space-y-4">
          {/* Prompt Filter Bar */}
          <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
            <div className="flex flex-wrap items-center gap-1.5">
              {(["ALL", "IMAGE", "VIDEO", "TEXT", "SYSTEM"] as const).map(
                (mod) => (
                  <button
                    key={mod}
                    type="button"
                    onClick={() => setModalityFilter(mod)}
                    className={cn(
                      "rounded-full border px-2.5 py-1 text-xs font-medium transition-colors",
                      modalityFilter === mod
                        ? "border-primary bg-primary text-primary-foreground"
                        : "border-border/80 bg-card text-muted-foreground hover:text-foreground"
                    )}
                  >
                    {mod === "ALL" ? "全部模态" : PROMPT_MODALITY_LABELS[mod]}
                  </button>
                )
              )}
            </div>

            <div className="relative w-full sm:w-64">
              <Search className="pointer-events-none absolute left-2.5 top-2.5 h-4 w-4 text-muted-foreground" />
              <Input
                value={searchText}
                onChange={(e) => setSearchText(e.target.value)}
                placeholder="搜索提示词标题或内容..."
                className="h-9 pl-8 text-xs"
              />
            </div>
          </div>

          {filteredPrompts.length === 0 ? (
            <Card className="border-dashed p-10 text-center">
              <FileText className="mx-auto mb-2.5 h-8 w-8 text-muted-foreground/60" />
              <p className="text-sm font-medium text-foreground">
                当前项目下暂无符合条件的提示词
              </p>
              <p className="mt-1 text-xs text-muted-foreground">
                点击「新建提示词」手动编写，或在「反推工作台」生成结果后存入此项目。
              </p>
            </Card>
          ) : (
            <div className="space-y-3" data-testid="project-prompts-list">
              {filteredPrompts.map((prompt) => {
                const thumbSrc = toAssetSrc(
                  prompt.latestThumbnailAbsolutePath ??
                    prompt.latestMediaAbsolutePath
                );
                return (
                  <Card
                    key={prompt.id}
                    data-testid={`prompt-row-${prompt.id}`}
                    className="transition-colors hover:border-foreground/30"
                  >
                    <CardContent className="flex flex-col gap-4 p-4 sm:flex-row sm:items-start">
                      {/* Optional Thumbnail */}
                      {thumbSrc && (
                        <Link
                          to={`/prompts/${prompt.id}`}
                          className="block h-20 w-28 shrink-0 overflow-hidden rounded-lg border border-border/80 bg-muted/40"
                        >
                          <img
                            src={thumbSrc}
                            alt={prompt.title}
                            className="h-full w-full object-cover"
                          />
                        </Link>
                      )}

                      <div className="min-w-0 flex-1 space-y-2">
                        <div className="flex flex-wrap items-start justify-between gap-2">
                          <div className="min-w-0 space-y-1">
                            <div className="flex flex-wrap items-center gap-1.5">
                              <Badge
                                variant="secondary"
                                className="px-2 py-0 text-[10px]"
                              >
                                {prompt.modality === "VIDEO" ? (
                                  <Film className="h-3 w-3" />
                                ) : (
                                  <ImageIcon className="h-3 w-3" />
                                )}
                                {PROMPT_MODALITY_LABELS[prompt.modality]}
                              </Badge>
                              <Badge
                                variant="outline"
                                className="font-mono text-[10px]"
                              >
                                v{prompt.latestVersionNumber}
                              </Badge>
                              <Badge
                                variant="outline"
                                className="text-[10px] text-muted-foreground"
                              >
                                {PROMPT_SOURCE_LABELS[prompt.sourceType]}
                              </Badge>
                              {prompt.targetModel && (
                                <span className="font-mono text-[11px] text-muted-foreground">
                                  {prompt.targetModel}
                                </span>
                              )}
                            </div>

                            <Link
                              to={`/prompts/${prompt.id}`}
                              className="block text-sm font-semibold text-foreground hover:underline"
                            >
                              {prompt.title}
                            </Link>
                          </div>

                          <div className="flex shrink-0 items-center gap-1">
                            <CopyButton
                              text={prompt.latestCopyText}
                              label="复制最新"
                            />
                            <Button
                              asChild
                              variant="outline"
                              size="sm"
                              className="h-7 px-2.5 text-xs"
                            >
                              <Link to={`/prompts/${prompt.id}`}>
                                打开工作坊
                              </Link>
                            </Button>
                            <Button
                              type="button"
                              variant="ghost"
                              size="icon"
                              onClick={() =>
                                setDeleteTarget({
                                  id: prompt.id,
                                  title: prompt.title,
                                  versionCount: prompt.versionCount,
                                })
                              }
                              aria-label={`删除提示词 ${prompt.title}`}
                              className="h-7 w-7 text-muted-foreground hover:text-destructive"
                            >
                              <Trash2 className="h-3.5 w-3.5" />
                            </Button>
                          </div>
                        </div>

                        <p className="line-clamp-2 font-mono text-xs leading-relaxed text-muted-foreground">
                          {prompt.latestPromptPreview || "（暂无提示词文本）"}
                        </p>

                        <div className="flex flex-wrap items-center justify-between gap-2 text-[11px] text-muted-foreground">
                          <div className="flex flex-wrap gap-1">
                            {prompt.tags.map((tag) => (
                              <span
                                key={tag}
                                className="rounded bg-secondary/70 px-1.5 py-0.5 text-[10px]"
                              >
                                #{tag}
                              </span>
                            ))}
                          </div>
                          <span>
                            更新于 {formatRelativeTime(prompt.updatedAt)} · 共{" "}
                            {prompt.versionCount} 个版本
                          </span>
                        </div>
                      </div>
                    </CardContent>
                  </Card>
                );
              })}
            </div>
          )}
        </TabsContent>

        <TabsContent value="readme">
          <Card>
            <CardContent className="p-5">
              {project.readme.trim() ? (
                <pre className="whitespace-pre-wrap font-sans text-sm leading-relaxed text-foreground">
                  {project.readme}
                </pre>
              ) : (
                <p className="py-8 text-center text-xs text-muted-foreground">
                  尚未编写项目 README，点击右上角「编辑项目」即可添加说明文档。
                </p>
              )}
            </CardContent>
          </Card>
        </TabsContent>
      </Tabs>

      <ProjectFormDialog
        open={editOpen}
        onOpenChange={setEditOpen}
        editingProject={project}
        onSaved={(updated) => setProject(updated)}
      />

      <ExportProjectDialog
        open={exportOpen}
        onOpenChange={setExportOpen}
        projectId={project.id}
        projectName={project.name}
        projectSlug={project.slug}
      />

      <CreatePromptDialog
        open={createPromptOpen}
        onOpenChange={setCreatePromptOpen}
        projectId={project.id}
        onCreated={(created) => {
          navigate(`/prompts/${created.id}`);
        }}
      />

      <Dialog
        open={Boolean(deleteTarget)}
        onOpenChange={(open) => !open && !deletingPrompt && setDeleteTarget(null)}
      >
        <DialogContent className="max-w-sm">
          <DialogHeader>
            <DialogTitle>确认删除提示词？</DialogTitle>
            <DialogDescription>
              将永久删除提示词「{deleteTarget?.title}」及其全部{" "}
              {deleteTarget?.versionCount ?? 0} 个历史版本，此操作无法撤销。
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              disabled={deletingPrompt}
              onClick={() => setDeleteTarget(null)}
            >
              取消
            </Button>
            <Button
              type="button"
              variant="destructive"
              disabled={deletingPrompt}
              onClick={() => void handleConfirmDeletePrompt()}
            >
              {deletingPrompt && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
              确认永久删除
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}
