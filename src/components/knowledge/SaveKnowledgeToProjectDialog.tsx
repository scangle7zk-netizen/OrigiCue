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
import {
  PROMPT_MODALITY_LABELS,
  type KnowledgeItem,
  type ProjectSummary,
  type PromptDetail,
  type PromptModality,
  type PromptSummary,
} from "@/types";

export interface SaveKnowledgeToProjectDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  item: KnowledgeItem | null;
  defaultProjectId?: string | null;
  onSaved?: (prompt: PromptDetail) => void;
}

export function SaveKnowledgeToProjectDialog({
  open,
  onOpenChange,
  item,
  defaultProjectId,
  onSaved,
}: SaveKnowledgeToProjectDialogProps) {
  const { toast } = useToast();

  const [projects, setProjects] = React.useState<ProjectSummary[]>([]);
  const [loadingProjects, setLoadingProjects] = React.useState(false);
  const [selectedProjectId, setSelectedProjectId] = React.useState("");

  const [mode, setMode] = React.useState<"create" | "append">("create");
  const [promptsInProject, setPromptsInProject] = React.useState<PromptSummary[]>(
    []
  );
  const [targetPromptId, setTargetPromptId] = React.useState("");

  const [title, setTitle] = React.useState("");
  const [modality, setModality] = React.useState<PromptModality>("TEXT");
  const [targetModel, setTargetModel] = React.useState("通用模型");
  const [tagsText, setTagsText] = React.useState("");
  const [changelog, setChangelog] = React.useState("从个人知识库转存");

  const [creatingProject, setCreatingProject] = React.useState(false);
  const [newProjectName, setNewProjectName] = React.useState("");
  const [saving, setSaving] = React.useState(false);

  React.useEffect(() => {
    if (!open || !item) return;

    setMode("create");
    setTitle(item.title || "来自知识库的提示词");
    setModality(
      item.kind === "video"
        ? "VIDEO"
        : item.kind === "image"
          ? "IMAGE"
          : "TEXT"
    );
    setTargetModel("通用模型");
    setTagsText(item.tags.map((t) => t.name).join(", "));
    setChangelog("从个人知识库转存创建 v1");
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
  }, [open, item, defaultProjectId, toast]);

  React.useEffect(() => {
    if (!open || !selectedProjectId) {
      setPromptsInProject([]);
      setTargetPromptId("");
      return;
    }

    let cancelled = false;
    void ipc
      .listPrompts({ projectId: selectedProjectId })
      .then((list) => {
        if (cancelled) return;
        setPromptsInProject(list);
        setTargetPromptId((prev) =>
          list.some((p) => p.id === prev) ? prev : (list[0]?.id ?? "")
        );
      })
      .catch(() => {
        if (!cancelled) {
          setPromptsInProject([]);
          setTargetPromptId("");
        }
      });

    return () => {
      cancelled = true;
    };
  }, [open, selectedProjectId]);

  const handleQuickCreateProject = async () => {
    const trimmed = newProjectName.trim();
    if (!trimmed) return;
    try {
      const created = await ipc.createProject({ name: trimmed });
      setProjects((prev) => [created, ...prev]);
      setSelectedProjectId(created.id);
      setCreatingProject(false);
      setNewProjectName("");
      toast({ title: `已创建项目「${created.name}」`, variant: "success" });
    } catch (err) {
      toast({
        title: "创建项目失败",
        description: formatIpcError(err),
        variant: "error",
      });
    }
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!item || !selectedProjectId) return;
    if (mode === "append" && !targetPromptId) {
      toast({ title: "请选择已有提示词", variant: "warning" });
      return;
    }

    setSaving(true);
    try {
      const saved = await ipc.saveKnowledgeToProject({
        itemId: item.id,
        projectId: selectedProjectId,
        targetPromptId: mode === "append" ? targetPromptId : null,
        title: mode === "create" ? title.trim() || item.title : undefined,
        modality: mode === "create" ? modality : undefined,
        targetModel: mode === "create" ? targetModel.trim() : undefined,
        tags: mode === "create" ? parseCommaTags(tagsText) : undefined,
        changelog: changelog.trim() || "从个人知识库转存",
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
        data-testid="save-knowledge-to-project-dialog"
        className="max-w-lg"
      >
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <BookmarkPlus className="h-4 w-4 text-accent-foreground" />
            将知识条目转存到项目提示词库
          </DialogTitle>
          <DialogDescription>
            将当前灵感或提示词条目转为可版本管理、支持 Diff 与动态变量填空的正式提示词。
          </DialogDescription>
        </DialogHeader>

        <form onSubmit={(e) => void handleSubmit(e)} className="space-y-4">
          <div className="space-y-1.5">
            <div className="flex items-center justify-between">
              <Label htmlFor="k2p-project-select">目标项目</Label>
              <Button
                type="button"
                variant="ghost"
                size="sm"
                onClick={() => setCreatingProject((v) => !v)}
                className="h-6 gap-1 px-2 text-xs text-muted-foreground"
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
                  placeholder="输入新项目名称"
                  className="h-9 text-xs"
                />
                <Button
                  type="button"
                  size="sm"
                  disabled={!newProjectName.trim()}
                  onClick={() => void handleQuickCreateProject()}
                  className="h-9 shrink-0 text-xs"
                >
                  创建
                </Button>
              </div>
            ) : (
              <Select
                value={selectedProjectId}
                onValueChange={setSelectedProjectId}
                disabled={loadingProjects || projects.length === 0}
              >
                <SelectTrigger id="k2p-project-select" className="h-9 text-xs">
                  <SelectValue
                    placeholder={
                      loadingProjects ? "加载项目中..." : "请选择项目"
                    }
                  />
                </SelectTrigger>
                <SelectContent>
                  {projects.map((p) => (
                    <SelectItem key={p.id} value={p.id}>
                      {p.name}（{p.promptCount} 条）
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            )}
          </div>

          <div className="grid grid-cols-2 gap-2">
            <button
              type="button"
              onClick={() => {
                setMode("create");
                setChangelog("从个人知识库转存创建 v1");
              }}
              className={cn(
                "flex items-center gap-2 rounded-lg border px-3 py-2 text-left text-xs transition-colors",
                mode === "create"
                  ? "border-primary bg-accent/60 font-medium"
                  : "border-border/80 text-muted-foreground"
              )}
            >
              <Plus className="h-3.5 w-3.5" />
              新建提示词（v1）
            </button>
            <button
              type="button"
              onClick={() => {
                setMode("append");
                setChangelog("从个人知识库追加新版本");
              }}
              className={cn(
                "flex items-center gap-2 rounded-lg border px-3 py-2 text-left text-xs transition-colors",
                mode === "append"
                  ? "border-primary bg-accent/60 font-medium"
                  : "border-border/80 text-muted-foreground"
              )}
            >
              <GitBranchPlus className="h-3.5 w-3.5" />
              追加已有提示词版本
            </button>
          </div>

          {mode === "create" ? (
            <div className="space-y-3">
              <div className="space-y-1.5">
                <Label htmlFor="k2p-title">提示词标题</Label>
                <Input
                  id="k2p-title"
                  value={title}
                  onChange={(e) => setTitle(e.target.value)}
                  className="h-9 text-xs"
                  required
                />
              </div>
              <div className="grid grid-cols-2 gap-3">
                <div className="space-y-1.5">
                  <Label htmlFor="k2p-modality">模态类型</Label>
                  <Select
                    value={modality}
                    onValueChange={(v) => setModality(v as PromptModality)}
                  >
                    <SelectTrigger id="k2p-modality" className="h-9 text-xs">
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      {(
                        Object.entries(PROMPT_MODALITY_LABELS) as Array<
                          [PromptModality, string]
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
                  <Label htmlFor="k2p-model">目标模型</Label>
                  <Input
                    id="k2p-model"
                    value={targetModel}
                    onChange={(e) => setTargetModel(e.target.value)}
                    className="h-9 text-xs"
                  />
                </div>
              </div>
              <div className="space-y-1.5">
                <Label htmlFor="k2p-tags">标签（逗号分隔）</Label>
                <Input
                  id="k2p-tags"
                  value={tagsText}
                  onChange={(e) => setTagsText(e.target.value)}
                  className="h-9 text-xs"
                />
              </div>
            </div>
          ) : (
            <div className="space-y-1.5">
              <Label htmlFor="k2p-target-prompt">已有提示词</Label>
              <Select
                value={targetPromptId}
                onValueChange={setTargetPromptId}
                disabled={promptsInProject.length === 0}
              >
                <SelectTrigger id="k2p-target-prompt" className="h-9 text-xs">
                  <SelectValue placeholder="当前项目暂无提示词" />
                </SelectTrigger>
                <SelectContent>
                  {promptsInProject.map((p) => (
                    <SelectItem key={p.id} value={p.id}>
                      {p.title}（v{p.latestVersionNumber}）
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
          )}

          <div className="space-y-1.5">
            <Label htmlFor="k2p-changelog">版本说明</Label>
            <Input
              id="k2p-changelog"
              value={changelog}
              onChange={(e) => setChangelog(e.target.value)}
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
              data-testid="confirm-save-knowledge-to-project-btn"
              className="gap-1.5"
            >
              {saving && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
              确认存入项目
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
