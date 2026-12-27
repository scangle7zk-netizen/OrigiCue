import * as React from "react";
import { FilePlus2, Loader2 } from "lucide-react";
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
import { Textarea } from "@/components/ui/textarea";
import { useToast } from "@/hooks/use-toast";
import { formatIpcError, ipc } from "@/lib/ipc";
import { parseCommaTags } from "@/lib/utils";
import {
  PROMPT_MODALITY_LABELS,
  type PromptDetail,
  type PromptModality,
} from "@/types";

export interface CreatePromptDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  projectId: string;
  onCreated: (prompt: PromptDetail) => void;
}

export function CreatePromptDialog({
  open,
  onOpenChange,
  projectId,
  onCreated,
}: CreatePromptDialogProps) {
  const { toast } = useToast();
  const [title, setTitle] = React.useState("");
  const [modality, setModality] = React.useState<PromptModality>("IMAGE");
  const [targetModel, setTargetModel] = React.useState("Midjourney v6.1");
  const [tagsText, setTagsText] = React.useState("");
  const [promptEn, setPromptEn] = React.useState("");
  const [promptZh, setPromptZh] = React.useState("");
  const [negativePrompt, setNegativePrompt] = React.useState("");
  const [systemPrompt, setSystemPrompt] = React.useState("");
  const [changelog, setChangelog] = React.useState("手动创建初始版本 v1");
  const [saving, setSaving] = React.useState(false);

  React.useEffect(() => {
    if (!open) return;
    setTitle("");
    setModality("IMAGE");
    setTargetModel("Midjourney v6.1");
    setTagsText("");
    setPromptEn("");
    setPromptZh("");
    setNegativePrompt("");
    setSystemPrompt("");
    setChangelog("手动创建初始版本 v1");
  }, [open]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!title.trim()) {
      toast({ title: "请填写提示词标题", variant: "warning" });
      return;
    }

    setSaving(true);
    try {
      const created = await ipc.createPrompt({
        projectId,
        title: title.trim(),
        modality,
        targetModel: targetModel.trim() || "通用模型",
        tags: parseCommaTags(tagsText),
        sourceType: "MANUAL",
        promptEn: promptEn.trim(),
        promptZh: promptZh.trim(),
        negativePrompt: negativePrompt.trim(),
        systemPrompt: systemPrompt.trim(),
        changelog: changelog.trim() || "手动创建 v1",
      });
      toast({
        title: `已创建提示词「${created.title}」`,
        variant: "success",
      });
      onCreated(created);
      onOpenChange(false);
    } catch (err) {
      toast({
        title: "创建提示词失败",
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
        data-testid="create-prompt-dialog"
        className="max-h-[90vh] max-w-xl overflow-y-auto"
      >
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <FilePlus2 className="h-4 w-4 text-muted-foreground" />
            手动新建提示词（v1）
          </DialogTitle>
          <DialogDescription>
            支持使用{" "}
            <code className="rounded bg-secondary px-1 font-mono">
              {"{{变量名}}"}
            </code>{" "}
            语法定义动态变量，详情页将自动生成填空表单。
          </DialogDescription>
        </DialogHeader>

        <form onSubmit={(e) => void handleSubmit(e)} className="space-y-3.5">
          <div className="space-y-1.5">
            <Label htmlFor="create-prompt-title">提示词标题</Label>
            <Input
              id="create-prompt-title"
              data-testid="create-prompt-title-input"
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder="例如：霓虹雨夜电影感人像模板"
              required
              className="h-9 text-xs"
            />
          </div>

          <div className="grid grid-cols-2 gap-3">
            <div className="space-y-1.5">
              <Label htmlFor="create-prompt-modality">模态类型</Label>
              <Select
                value={modality}
                onValueChange={(v) => setModality(v as PromptModality)}
              >
                <SelectTrigger id="create-prompt-modality" className="h-9 text-xs">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {(
                    Object.entries(PROMPT_MODALITY_LABELS) as Array<
                      [PromptModality, string]
                    >
                  ).map(([key, label]) => (
                    <SelectItem key={key} value={key}>
                      {label}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="create-prompt-target-model">目标模型</Label>
              <Input
                id="create-prompt-target-model"
                value={targetModel}
                onChange={(e) => setTargetModel(e.target.value)}
                placeholder="Midjourney / Sora / Claude"
                className="h-9 text-xs"
              />
            </div>
          </div>

          <div className="space-y-1.5">
            <Label htmlFor="create-prompt-en">英文提示词（Prompt EN）</Label>
            <Textarea
              id="create-prompt-en"
              value={promptEn}
              onChange={(e) => setPromptEn(e.target.value)}
              placeholder="A cinematic portrait of {{subject}} in {{lighting}}..."
              rows={3}
              className="font-mono text-xs"
            />
          </div>

          <div className="space-y-1.5">
            <Label htmlFor="create-prompt-zh">中文提示词（Prompt ZH）</Label>
            <Textarea
              id="create-prompt-zh"
              value={promptZh}
              onChange={(e) => setPromptZh(e.target.value)}
              placeholder="一幅{{主体}}在{{光影}}中的电影感人像..."
              rows={3}
              className="text-xs"
            />
          </div>

          {modality === "SYSTEM" || modality === "TEXT" ? (
            <div className="space-y-1.5">
              <Label htmlFor="create-prompt-system">系统提示词（System Prompt）</Label>
              <Textarea
                id="create-prompt-system"
                value={systemPrompt}
                onChange={(e) => setSystemPrompt(e.target.value)}
                placeholder="你是一位专业的 {{角色}}，请严格遵循..."
                rows={3}
                className="font-mono text-xs"
              />
            </div>
          ) : (
            <div className="space-y-1.5">
              <Label htmlFor="create-prompt-neg">负面提示词（Negative Prompt）</Label>
              <Input
                id="create-prompt-neg"
                value={negativePrompt}
                onChange={(e) => setNegativePrompt(e.target.value)}
                placeholder="blurry, watermark, deformed hands, low quality"
                className="h-9 font-mono text-xs"
              />
            </div>
          )}

          <div className="grid grid-cols-2 gap-3">
            <div className="space-y-1.5">
              <Label htmlFor="create-prompt-tags">标签（逗号分隔）</Label>
              <Input
                id="create-prompt-tags"
                value={tagsText}
                onChange={(e) => setTagsText(e.target.value)}
                placeholder="模板, 赛博朋克, 变量"
                className="h-9 text-xs"
              />
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="create-prompt-changelog">初始版本说明</Label>
              <Input
                id="create-prompt-changelog"
                value={changelog}
                onChange={(e) => setChangelog(e.target.value)}
                className="h-9 text-xs"
              />
            </div>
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
              disabled={saving || !title.trim()}
              data-testid="create-prompt-submit-btn"
              className="gap-1.5"
            >
              {saving ? (
                <>
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  创建中...
                </>
              ) : (
                "创建提示词"
              )}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
