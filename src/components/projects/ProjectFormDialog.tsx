import * as React from "react";
import { FolderPlus, Loader2, Pencil } from "lucide-react";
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
import { Switch } from "@/components/ui/switch";
import { Textarea } from "@/components/ui/textarea";
import { useToast } from "@/hooks/use-toast";
import { formatIpcError, ipc } from "@/lib/ipc";
import { parseCommaTags } from "@/lib/utils";
import {
  PROJECT_CATEGORIES,
  PROJECT_LICENSES,
  type ProjectCategory,
  type ProjectDetail,
  type ProjectLicense,
  type ProjectSummary,
  type ProjectVisibility,
} from "@/types";

export interface ProjectFormDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  editingProject?: ProjectSummary | ProjectDetail | null;
  onSaved: (project: ProjectDetail) => void;
}

export function ProjectFormDialog({
  open,
  onOpenChange,
  editingProject = null,
  onSaved,
}: ProjectFormDialogProps) {
  const { toast } = useToast();
  const isEditing = Boolean(editingProject);

  const [name, setName] = React.useState("");
  const [description, setDescription] = React.useState("");
  const [category, setCategory] = React.useState<ProjectCategory>("AI_ART");
  const [tagsText, setTagsText] = React.useState("");
  const [visibility, setVisibility] =
    React.useState<ProjectVisibility>("PRIVATE");
  const [isOpenSource, setIsOpenSource] = React.useState(false);
  const [license, setLicense] = React.useState<ProjectLicense>("CC-BY-4.0");
  const [readme, setReadme] = React.useState("");
  const [saving, setSaving] = React.useState(false);

  React.useEffect(() => {
    if (!open) return;
    if (editingProject) {
      setName(editingProject.name);
      setDescription(editingProject.description);
      setCategory(editingProject.category);
      setTagsText(editingProject.tags.join(", "));
      setVisibility(editingProject.visibility);
      setIsOpenSource(editingProject.isOpenSource);
      setLicense(editingProject.license);
      setReadme("readme" in editingProject ? editingProject.readme : "");
    } else {
      setName("");
      setDescription("");
      setCategory("AI_ART");
      setTagsText("");
      setVisibility("PRIVATE");
      setIsOpenSource(false);
      setLicense("CC-BY-4.0");
      setReadme("");
    }
  }, [open, editingProject]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmedName = name.trim();
    if (!trimmedName) {
      toast({ title: "请输入项目名称", variant: "warning" });
      return;
    }

    setSaving(true);
    try {
      const tags = parseCommaTags(tagsText);
      const saved = editingProject
        ? await ipc.updateProject(editingProject.id, {
            name: trimmedName,
            description: description.trim(),
            category,
            tags,
            visibility,
            isOpenSource,
            license,
            readme: "readme" in editingProject ? readme : undefined,
          })
        : await ipc.createProject({
            name: trimmedName,
            description: description.trim(),
            category,
            tags,
            visibility,
            isOpenSource,
            license,
            readme,
          });

      toast({
        title: isEditing
          ? `已更新项目「${saved.name}」`
          : `已创建项目「${saved.name}」`,
        variant: "success",
      });
      onSaved(saved);
      onOpenChange(false);
    } catch (err) {
      toast({
        title: isEditing ? "更新项目失败" : "创建项目失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setSaving(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent data-testid="project-form-dialog" className="max-w-lg">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            {isEditing ? (
              <Pencil className="h-4 w-4 text-muted-foreground" />
            ) : (
              <FolderPlus className="h-4 w-4 text-muted-foreground" />
            )}
            {isEditing ? "编辑项目信息" : "新建提示词项目"}
          </DialogTitle>
          <DialogDescription>
            项目用于按主题归档图片/视频反推与手动编写的提示词，并支持版本演进与导出。
          </DialogDescription>
        </DialogHeader>

        <form onSubmit={(e) => void handleSubmit(e)} className="space-y-4">
          <div className="space-y-1.5">
            <Label htmlFor="project-name-input">项目名称</Label>
            <Input
              id="project-name-input"
              data-testid="project-name-input"
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="例如：电影感胶片人像提示词集"
              required
              className="h-9 text-xs"
            />
          </div>

          <div className="space-y-1.5">
            <Label htmlFor="project-desc-input">项目简介</Label>
            <Textarea
              id="project-desc-input"
              data-testid="project-desc-input"
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              placeholder="简要描述项目主题、风格方向或适用模型..."
              rows={2}
              className="text-xs"
            />
          </div>

          <div className="grid grid-cols-2 gap-3">
            <div className="space-y-1.5">
              <Label htmlFor="project-category-select">项目分类</Label>
              <Select
                value={category}
                onValueChange={(v) => setCategory(v as ProjectCategory)}
              >
                <SelectTrigger id="project-category-select" className="h-9 text-xs">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {PROJECT_CATEGORIES.map((item) => (
                    <SelectItem key={item.value} value={item.value}>
                      {item.label}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="project-license-select">导出协议标记</Label>
              <Select
                value={license}
                onValueChange={(v) => setLicense(v as ProjectLicense)}
              >
                <SelectTrigger id="project-license-select" className="h-9 text-xs">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {PROJECT_LICENSES.map((lic) => (
                    <SelectItem key={lic} value={lic}>
                      {lic}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
          </div>

          <div className="space-y-1.5">
            <Label htmlFor="project-tags-input">项目标签（逗号分隔）</Label>
            <Input
              id="project-tags-input"
              value={tagsText}
              onChange={(e) => setTagsText(e.target.value)}
              placeholder="摄影, 胶片, Midjourney, 分镜"
              className="h-9 text-xs"
            />
          </div>

          <div className="flex items-center justify-between rounded-lg border border-border/75 bg-secondary/25 px-3 py-2">
            <div>
              <Label htmlFor="project-opensource-switch" className="text-xs">
                标记为可分享/开源提示词集
              </Label>
              <p className="text-[11px] text-muted-foreground">
                仅作为本地元数据及导出文档协议标注，不上传云端。
              </p>
            </div>
            <Switch
              id="project-opensource-switch"
              checked={isOpenSource}
              onCheckedChange={(checked) => {
                setIsOpenSource(checked);
                setVisibility(checked ? "PUBLIC" : "PRIVATE");
              }}
            />
          </div>

          {(!editingProject || "readme" in editingProject) && (
            <div className="space-y-1.5">
              <Label htmlFor="project-readme-input">项目 README（Markdown）</Label>
              <Textarea
                id="project-readme-input"
                value={readme}
                onChange={(e) => setReadme(e.target.value)}
                placeholder="# 项目说明&#10;记录风格规范、模型参数建议或变量约定..."
                rows={4}
                className="font-mono text-xs"
              />
            </div>
          )}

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
              disabled={saving || !name.trim()}
              data-testid="project-form-submit-btn"
              className="gap-1.5"
            >
              {saving ? (
                <>
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  保存中...
                </>
              ) : isEditing ? (
                "保存修改"
              ) : (
                "创建项目"
              )}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
