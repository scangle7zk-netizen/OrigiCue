import * as React from "react";
import {
  BookmarkPlus,
  FolderPlus,
  GitBranchPlus,
  Loader2,
  Plus,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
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
import { useToast } from "@/hooks/use-toast";
import { formatIpcError, ipc } from "@/lib/ipc";
import { cn, parseCommaTags } from "@/lib/utils";
import type {
  ProjectSummary,
  PromptDetail,
  PromptSummary,
  ReverseResult,
} from "@/types";

export interface SaveToProjectDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  reverseResult: ReverseResult | null;
  defaultProjectId?: string | null;
  onSaved?: (savedPrompt: PromptDetail) => void;
}

export function SaveToProjectDialog({
  open,
  onOpenChange,
  reverseResult,
  defaultProjectId,
  onSaved,
}: SaveToProjectDialogProps) {
  const { toast } = useToast();

  const [projects, setProjects] = React.useState<ProjectSummary[]>([]);
  const [loadingProjects, setLoadingProjects] = React.useState(false);
  const [selectedProjectId, setSelectedProjectId] = React.useState<string>("");

  const [mode, setMode] = React.useState<"create" | "append">("create");
  const [promptsInProject, setPromptsInProject] = React.useState<PromptSummary[]>(
    []
  );
  const [loadingPrompts, setLoadingPrompts] = React.useState(false);
  const [targetPromptId, setTargetPromptId] = React.useState<string>("");

  const [title, setTitle] = React.useState("");
  const [targetModel, setTargetModel] = React.useState("");
  const [tagsInput, setTagsInput] = React.useState("");
  const [changelog, setChangelog] = React.useState("");

  // Quick create project inline
  const [creatingProject, setCreatingProject] = React.useState(false);
  const [newProjectName, setNewProjectName] = React.useState("");
  const [submittingProject, setSubmittingProject] = React.useState(false);

  const [saving, setSaving] = React.useState(false);

  // Initialize form from reverseResult when opening
  React.useEffect(() => {
    if (!open || !reverseResult) return;

    setMode("create");
    setTitle(reverseResult.title);
    setTargetModel(reverseResult.targetModel);
    setTagsInput(reverseResult.tags.join(", "));
    setChangelog(
      reverseResult.modality === "VIDEO"
        ? "来自视频反推初始版本"
        : "来自图片反推初始版本"
    );
    setCreatingProject(false);
    setNewProjectName("");

    let cancelled = false;
    setLoadingProjects(true);
    void ipc
      .listProjects()
      .then((list) => {
        if (cancelled) return;
        setProjects(list);
        const preferred =
          (defaultProjectId &&
            list.find((p) => p.id === defaultProjectId)?.id) ||
          list[0]?.id ||
          "";
        setSelectedProjectId(preferred);
      })
      .catch((err) => {
        if (!cancelled) {
          toast({
            title: "加载项目列表失败",
            description: formatIpcError(err),
            variant: "error",
          });
        }
      })
      .finally(() => {
        if (!cancelled) setLoadingProjects(false);
      });

    return () => {
      cancelled = true;
    };
  }, [open, reverseResult, defaultProjectId, toast]);

  // Load prompts for selected project when appending
  React.useEffect(() => {
    if (!open || !selectedProjectId) {
      setPromptsInProject([]);
      setTargetPromptId("");
      return;
    }

    let cancelled = false;
    setLoadingPrompts(true);
    void ipc
      .listPrompts({ projectId: selectedProjectId })
      .then((list) => {
        if (cancelled) return;
        setPromptsInProject(list);
        setTargetPromptId((prev) =>
          list.some((item) => item.id === prev) ? prev : (list[0]?.id ?? "")
        );
      })
      .catch(() => {
        if (!cancelled) {
          setPromptsInProject([]);
          setTargetPromptId("");
        }
      })
      .finally(() => {
        if (!cancelled) setLoadingPrompts(false);
      });

    return () => {
      cancelled = true;
    };
  }, [open, selectedProjectId]);

  const handleQuickCreateProject = async () => {
    const trimmed = newProjectName.trim();
    if (!trimmed) return;
    setSubmittingProject(true);
    try {
      const created = await ipc.createProject({
        name: trimmed,
        category:
          reverseResult?.modality === "VIDEO" ? "AI_VIDEO" : "AI_ART",
      });
      setProjects((prev) => [created, ...prev]);
      setSelectedProjectId(created.id);
      setCreatingProject(false);
      setNewProjectName("");
      toast({
        title: `已创建项目「${created.name}」`,
        variant: "success",
      });
    } catch (err) {
      toast({
        title: "创建项目失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setSubmittingProject(false);
    }
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!reverseResult) return;

    if (!selectedProjectId) {
      toast({
        title: "请先选择或新建一个项目",
        variant: "warning",
      });
      return;
    }

    if (mode === "append" && !targetPromptId) {
      toast({
        title: "请选择要追加版本的已有提示词",
        variant: "warning",
      });
      return;
    }

    setSaving(true);
    try {
      const saved = await ipc.saveReverseToProject({
        projectId: selectedProjectId,
        targetPromptId: mode === "append" ? targetPromptId : null,
        title: mode === "create" ? title.trim() || reverseResult.title : undefined,
        targetModel:
          mode === "create"
            ? targetModel.trim() || reverseResult.targetModel
            : undefined,
        tags: mode === "create" ? parseCommaTags(tagsInput) : undefined,
        changelog:
          changelog.trim() ||
          (mode === "append" ? "反推迭代追加新版本" : "反推创建 v1"),
        reverseResult,
      });

      toast({
        title:
          mode === "append"
            ? `已追加为「${saved.title}」v${saved.versionCount}`
            : `已存入项目并创建「${saved.title}」v1`,
        variant: "success",
      });
      onSaved?.(saved);
      onOpenChange(false);
    } catch (err) {
      toast({
        title: "存入项目失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setSaving(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        data-testid="save-to-project-dialog"
        className="max-w-lg"
      >
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <BookmarkPlus className="h-4 w-4 text-accent-foreground" />
            将反推结果存入项目库
          </DialogTitle>
          <DialogDescription>
            选择目标项目后，可新建提示词 v1，或将当前反推结果追加为已有提示词的新版本。
          </DialogDescription>
        </DialogHeader>

        <form onSubmit={(e) => void handleSubmit(e)} className="space-y-4">
          {/* Project Selection */}
          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <Label htmlFor="save-project-select">目标项目</Label>
              <Button
                type="button"
                variant="ghost"
                size="sm"
                onClick={() => setCreatingProject((v) => !v)}
                className="h-6 gap-1 px-2 text-xs text-muted-foreground hover:text-foreground"
              >
                <FolderPlus className="h-3 w-3" />
                {creatingProject ? "取消新建" : "快速新建项目"}
              </Button>
            </div>

            {creatingProject ? (
              <div className="flex gap-2">
                <Input
                  value={newProjectName}
                  onChange={(e) => setNewProjectName(e.target.value)}
                  placeholder="输入新项目名称，如：赛博霓虹分镜库"
                  className="h-9 text-xs"
                />
                <Button
                  type="button"
                  size="sm"
                  disabled={submittingProject || !newProjectName.trim()}
                  onClick={() => void handleQuickCreateProject()}
                  className="h-9 shrink-0 text-xs"
                >
                  {submittingProject ? (
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  ) : (
                    "创建"
                  )}
                </Button>
              </div>
            ) : (
              <Select
                value={selectedProjectId}
                onValueChange={setSelectedProjectId}
                disabled={loadingProjects || projects.length === 0}
              >
                <SelectTrigger
                  id="save-project-select"
                  data-testid="save-project-select"
                  className="h-9 text-xs"
                >
                  <SelectValue
                    placeholder={
                      loadingProjects ? "加载项目中..." : "请选择项目或先快速新建"
                    }
                  />
                </SelectTrigger>
                <SelectContent>
                  {projects.map((project) => (
                    <SelectItem key={project.id} value={project.id}>
                      {project.name}（{project.promptCount} 条提示词）
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            )}
          </div>

          {/* Save Mode Switch */}
          <div className="grid grid-cols-2 gap-2">
            <button
              type="button"
              data-testid="save-mode-create"
              onClick={() => {
                setMode("create");
                setChangelog("反推创建 v1");
              }}
              className={cn(
                "flex items-center gap-2 rounded-lg border px-3 py-2 text-left text-xs transition-colors",
                mode === "create"
                  ? "border-primary bg-accent/60 font-medium text-foreground"
                  : "border-border/80 text-muted-foreground hover:bg-secondary/40"
              )}
            >
              <Plus className="h-3.5 w-3.5 shrink-0" />
              <div>
                <div>新建提示词（v1）</div>
                <div className="text-[10px] font-normal opacity-80">
                  在项目中创建独立条目
                </div>
              </div>
            </button>

            <button
              type="button"
              data-testid="save-mode-append"
              onClick={() => {
                setMode("append");
                setChangelog("基于最新反推结果追加迭代版本");
              }}
              className={cn(
                "flex items-center gap-2 rounded-lg border px-3 py-2 text-left text-xs transition-colors",
                mode === "append"
                  ? "border-primary bg-accent/60 font-medium text-foreground"
                  : "border-border/80 text-muted-foreground hover:bg-secondary/40"
              )}
            >
              <GitBranchPlus className="h-3.5 w-3.5 shrink-0" />
              <div>
                <div>追加新版本</div>
                <div className="text-[10px] font-normal opacity-80">
                  在已有提示词上递增版本号
                </div>
              </div>
            </button>
          </div>

          {/* Mode-Specific Fields */}
          {mode === "create" ? (
            <div className="space-y-3">
              <div className="space-y-1.5">
                <Label htmlFor="save-prompt-title">提示词标题</Label>
                <Input
                  id="save-prompt-title"
                  data-testid="save-prompt-title-input"
                  value={title}
                  onChange={(e) => setTitle(e.target.value)}
                  placeholder="输入提示词名称"
                  className="h-9 text-xs"
                  required
                />
              </div>
              <div className="grid grid-cols-2 gap-3">
                <div className="space-y-1.5">
                  <Label htmlFor="save-target-model">目标生成模型</Label>
                  <Input
                    id="save-target-model"
                    value={targetModel}
                    onChange={(e) => setTargetModel(e.target.value)}
                    placeholder="如 Midjourney v6.1 / Sora"
                    className="h-9 text-xs"
                  />
                </div>
                <div className="space-y-1.5">
                  <Label htmlFor="save-tags-input">标签（逗号分隔）</Label>
                  <Input
                    id="save-tags-input"
                    value={tagsInput}
                    onChange={(e) => setTagsInput(e.target.value)}
                    placeholder="写实, 胶片, 逆光"
                    className="h-9 text-xs"
                  />
                </div>
              </div>
            </div>
          ) : (
            <div className="space-y-1.5">
              <Label htmlFor="save-target-prompt-select">选择已有提示词</Label>
              <Select
                value={targetPromptId}
                onValueChange={setTargetPromptId}
                disabled={loadingPrompts || promptsInProject.length === 0}
              >
                <SelectTrigger
                  id="save-target-prompt-select"
                  data-testid="save-target-prompt-select"
                  className="h-9 text-xs"
                >
                  <SelectValue
                    placeholder={
                      loadingPrompts
                        ? "加载提示词中..."
                        : "当前项目暂无提示词，请切换到「新建提示词」"
                    }
                  />
                </SelectTrigger>
                <SelectContent>
                  {promptsInProject.map((prompt) => (
                    <SelectItem key={prompt.id} value={prompt.id}>
                      {prompt.title}（当前 v{prompt.latestVersionNumber}）
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
          )}

          {/* Changelog */}
          <div className="space-y-1.5">
            <Label htmlFor="save-changelog-input">版本说明（Changelog）</Label>
            <Input
              id="save-changelog-input"
              data-testid="save-changelog-input"
              value={changelog}
              onChange={(e) => setChangelog(e.target.value)}
              placeholder="记录本次版本变更内容，例如：强化胶片颗粒感与运镜描述"
              className="h-9 text-xs"
            />
          </div>

          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={() => onOpenChange(false)}
              disabled={saving}
            >
              取消
            </Button>
            <Button
              type="submit"
              size="sm"
              disabled={
                saving ||
                !selectedProjectId ||
                (mode === "append" && !targetPromptId)
              }
              data-testid="confirm-save-to-project-btn"
              className="gap-1.5"
            >
              {saving ? (
                <>
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  保存中...
                </>
              ) : (
                "确认存入项目"
              )}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
